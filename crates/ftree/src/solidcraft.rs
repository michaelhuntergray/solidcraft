//! The Solidcraft target (FT-5): a feature tree becomes a command script, and the script rebuilds
//! through `Session::run_script_kept`. See `docs/scripts.md` for the script format.
//!
//! References go to Solidcraft as their hint points; names are not resolved here (FT-6). Nothing
//! is lowered (FT-7): what Solidcraft has no command for is an error that names the feature.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Serialize;
use serde_json::{Value, json};
use solidcraft_engine::Session;

use crate::{
    AngleUnit, Axis, DraftMode, DraftParams, Entity, Expr, ExprPair, Extent, ExtrudeParams, Feature, FeatureId, FeatureTree, LengthUnit, NeutralPlane, Op,
    ParamKind, ParamValues, Params, PatternParams, Plane, Profiles, Ref, RevolveParams, ShellParams, ShellSide, SketchParams, SnapParams, StandardAxis,
    StandardPlane, Vec3, evaluate_expr, evaluate_params,
};

/// Why a tree did not become a script, or a script did not rebuild.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildError {
    feature: Option<String>,
    message: String,
}

impl RebuildError {
    fn new(message: impl Into<String>) -> Self {
        Self { feature: None, message: message.into() }
    }

    fn at(feature: &Feature, message: impl fmt::Display) -> Self {
        let id = feature.id.as_str();
        let name = feature.effective_name();
        let label = if name == id { String::new() } else { format!(" ({name})") };
        Self { feature: Some(id.to_owned()), message: format!("{id}{label}: {message}") }
    }

    /// The id of the feature at fault; `None` when the fault is not in one feature.
    #[must_use]
    pub fn feature(&self) -> Option<&str> {
        self.feature.as_deref()
    }
}

impl fmt::Display for RebuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RebuildError {}

/// A rebuilt tree: the Solidcraft session that holds the design.
pub struct Model {
    session: Session,
}

impl Model {
    /// Solidcraft's `inspect.measure` reply for the model.
    ///
    /// # Errors
    /// The command's own failure.
    pub fn measure(&mut self) -> Result<Value, RebuildError> {
        self.session.execute("inspect.measure", &json!({})).map_err(|error| RebuildError::new(format!("inspect.measure: {error}")))
    }

    /// The session, for further commands.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }
}

/// One script step. The field and key order is fixed, so one tree gives one script.
#[derive(Serialize)]
struct Step {
    command: &'static str,
    params: BTreeMap<&'static str, Value>,
    /// The index of the feature that made the step; `None` for a parameter.
    #[serde(skip)]
    feature: Option<usize>,
}

struct Script<'a> {
    tree: &'a FeatureTree,
    values: ParamValues,
    /// The tree's default units are not Solidcraft's (mm, deg), so expressions go as numbers.
    literal: bool,
    header: Vec<String>,
    steps: Vec<Step>,
}

impl<'a> Script<'a> {
    fn build(tree: &'a FeatureTree) -> Result<Self, RebuildError> {
        let values = evaluate_params(tree).map_err(|error| RebuildError::new(error.message()))?;
        let literal = tree.units.length != LengthUnit::Mm || tree.units.angle != AngleUnit::Deg;
        let mut script = Self { tree, values, literal, header: Vec::new(), steps: Vec::new() };
        script.parameters()?;
        let mut names = BTreeSet::new();
        for (index, feature) in tree.features.iter().enumerate() {
            if !names.insert(feature.effective_name()) {
                return Err(RebuildError::at(feature, "another feature has the same name"));
            }
            script.feature(index, feature)?;
        }
        Ok(script)
    }

    fn text(&self) -> Result<String, RebuildError> {
        let line = |value: Result<String, serde_json::Error>| value.map_err(|error| RebuildError::new(format!("script JSON: {error}")));
        let mut out = String::from("{\n");
        if !self.header.is_empty() {
            let header = line(serde_json::to_string(&self.header))?;
            out.push_str(&format!("  \"header\": {header},\n"));
        }
        let steps = self.steps.iter().map(|step| line(serde_json::to_string(step))).collect::<Result<Vec<_>, _>>()?;
        out.push_str(&format!("  \"commands\": [\n    {}\n  ]\n}}\n", steps.join(",\n    ")));
        Ok(out)
    }

    fn push<const N: usize>(&mut self, command: &'static str, feature: Option<usize>, params: [(&'static str, Value); N]) {
        self.steps.push(Step { command, params: params.into_iter().collect(), feature });
    }

    fn last_param(&mut self, key: &'static str, value: Value) {
        if let Some(step) = self.steps.last_mut() {
            step.params.insert(key, value);
        }
    }

    /// The expression to write: its own text, or the evaluated number with a header line.
    fn translate(&mut self, expression: &str, kind: ParamKind, what: &str) -> Result<String, String> {
        let value = evaluate_expr(self.tree, &self.values, expression, kind).map_err(|error| error.message().to_owned())?;
        if !self.literal {
            return Ok(expression.to_owned());
        }
        self.header.push(format!("# ftree: literal for {what}"));
        Ok(literal_text(value.v, kind))
    }

    fn expr(&mut self, feature: &Feature, field: &str, expression: &Expr, kind: ParamKind) -> Result<Value, RebuildError> {
        let what = format!("{}.{field}", feature.id);
        self.translate(expression, kind, &what).map(Value::String).map_err(|why| RebuildError::at(feature, format!("{field}: {why}")))
    }

    fn parameters(&mut self) -> Result<(), RebuildError> {
        let tree = self.tree;
        for param in &tree.params {
            let kind = param.kind;
            let value = self.values.get(&param.name).map(|value| value.v);
            let expression = if self.literal {
                let value = value.ok_or_else(|| RebuildError::new(format!("parameter {}: no value", param.name)))?;
                self.header.push(format!("# ftree: literal for {}", param.name));
                literal_text(value, kind)
            } else {
                param.expr.clone()
            };
            let unit = match kind {
                ParamKind::Length => "mm",
                ParamKind::Angle if self.literal => "rad",
                ParamKind::Angle => "deg",
                ParamKind::Count | ParamKind::Ratio => "",
            };
            self.push("parameters.add", None, [("name", json!(param.name)), ("expression", json!(expression)), ("unit", json!(unit))]);
            if let Some(comment) = &param.comment {
                self.last_param("comment", json!(comment));
            }
        }
        Ok(())
    }

    fn feature(&mut self, index: usize, feature: &Feature) -> Result<(), RebuildError> {
        let at = Some(index);
        match &feature.params {
            Params::Sketch(params) => self.sketch(index, feature, params)?,
            Params::Extrude(params) => self.extrude(index, feature, params)?,
            Params::Revolve(params) => self.revolve(index, feature, params)?,
            Params::Fillet(params) => {
                let radius = self.expr(feature, "radius", &params.radius, ParamKind::Length)?;
                self.push("solid.fillet", at, [("edges", points(&params.edges)), ("radius", radius)]);
            }
            Params::Draft(params) => self.draft(index, feature, params)?,
            Params::Shell(params) => self.shell(index, feature, params)?,
            Params::Pattern(params) => self.pattern(index, feature, params)?,
            Params::Snap(params) => self.snap(index, feature, params)?,
        }
        let name = json!(feature.effective_name());
        if !matches!(feature.params, Params::Sketch(_)) {
            self.last_param("name", name.clone());
        }
        if feature.suppressed {
            self.push("timeline.suppress", at, [("feature", name), ("suppressed", json!(true))]);
        }
        Ok(())
    }

    fn sketch(&mut self, index: usize, feature: &Feature, params: &SketchParams) -> Result<(), RebuildError> {
        let at = Some(index);
        if params.constraints.as_ref().is_some_and(|list| !list.is_empty()) {
            return Err(RebuildError::at(feature, "sketch constraints are not translated"));
        }
        let mut mirrored = false;
        let mut offset = None;
        let plane = match &params.plane {
            Plane::Standard(plane) => json!(standard_plane(*plane)),
            Plane::Face(plane) => {
                mirrored = face_is_mirrored(plane.face.hint.normal.as_ref())
                    .ok_or_else(|| RebuildError::at(feature, "a sketch on a face needs a hint normal along +Z or -Z"))?;
                offset = Some(self.expr(feature, "plane.offset", &plane.offset, ParamKind::Length)?);
                json!({ "face": plane.face.hint.point })
            }
        };
        self.push("sketch.create", at, [("name", json!(feature.effective_name())), ("plane", plane), ("project_edges", json!(false))]);
        if let Some(offset) = offset {
            self.last_param("offset", offset);
        }
        for (number, entity) in params.entities.iter().enumerate() {
            let field = format!("entities[{number}]");
            match entity {
                Entity::Line(entity) => {
                    let p0 = self.point(feature, &field, &entity.line.p0, mirrored)?;
                    let p1 = self.point(feature, &field, &entity.line.p1, mirrored)?;
                    self.push("sketch.line", at, [("points", json!([p0, p1]))]);
                    if entity.construction {
                        self.last_param("construction", json!(true));
                    }
                }
                Entity::Circle(entity) => {
                    let center = self.point(feature, &field, &entity.circle.c, mirrored)?;
                    let radius = self.expr(feature, &field, &entity.circle.r, ParamKind::Length)?;
                    self.push("sketch.circle.center", at, [("center", center), ("radius", radius)]);
                    if entity.construction {
                        self.last_param("construction", json!(true));
                    }
                }
                Entity::Arc(_) => return Err(RebuildError::at(feature, "a sketch arc is not translated")),
                Entity::Point(_) => return Err(RebuildError::at(feature, "a sketch point is not translated")),
            }
        }
        self.push("sketch.finish", at, []);
        Ok(())
    }

    /// A tree point is in world-aligned sketch coordinates; a face that looks down has its
    /// Solidcraft y axis turned over, so `mirrored` negates y.
    fn point(&mut self, feature: &Feature, field: &str, pair: &ExprPair, mirrored: bool) -> Result<Value, RebuildError> {
        let [x, y] = pair;
        let x = self.expr(feature, field, x, ParamKind::Length)?;
        let mut y = self.expr(feature, field, y, ParamKind::Length)?;
        if mirrored {
            y = json!(format!("-({})", y.as_str().unwrap_or_default()));
        }
        Ok(json!([x, y]))
    }

    /// The name of the sketch feature `id`, which Solidcraft takes as the sketch.
    fn sketch_name(&self, feature: &Feature, id: &FeatureId) -> Result<Value, RebuildError> {
        self.tree
            .features
            .iter()
            .find(|other| other.id == *id && matches!(other.params, Params::Sketch(_)))
            .map(|sketch| json!(sketch.effective_name()))
            .ok_or_else(|| RebuildError::at(feature, format!("{id} is not a sketch")))
    }

    fn extrude(&mut self, index: usize, feature: &Feature, params: &ExtrudeParams) -> Result<(), RebuildError> {
        if params.taper.is_some() {
            return Err(RebuildError::at(feature, "an extrude taper is not translated"));
        }
        let sketch = self.sketch_name(feature, &params.sketch)?;
        let mut fields = vec![("sketch", sketch), ("operation", json!(operation(params.op)))];
        let mut direction = params.flip.unwrap_or(false).then_some("negative");
        match &params.extent {
            Extent::Distance(extent) => fields.push(("distance", self.expr(feature, "distance", &extent.distance, ParamKind::Length)?)),
            Extent::Symmetric(extent) => {
                direction = Some("symmetric");
                fields.push(("distance", self.expr(feature, "symmetric", &extent.symmetric, ParamKind::Length)?));
            }
            Extent::TwoSides(extent) => {
                let [first, second] = &extent.two_sides;
                fields.push(("distance", self.expr(feature, "two_sides[0]", first, ParamKind::Length)?));
                fields.push(("distance2", self.expr(feature, "two_sides[1]", second, ParamKind::Length)?));
            }
            Extent::ThroughAll(_) => fields.push(("through_all", json!(true))),
            Extent::ToFace(_) => return Err(RebuildError::at(feature, "the extent to_face is not translated")),
        }
        self.push("solid.extrude", Some(index), []);
        fields.extend(direction.map(|direction| ("direction", json!(direction))));
        fields.extend(profiles(&params.profiles).map(|profiles| ("profiles", profiles)));
        for (key, value) in fields {
            self.last_param(key, value);
        }
        Ok(())
    }

    fn revolve(&mut self, index: usize, feature: &Feature, params: &RevolveParams) -> Result<(), RebuildError> {
        let Axis::Standard(axis) = &params.axis else {
            return Err(RebuildError::at(feature, "a revolve axis that is not X, Y or Z is not translated"));
        };
        let sketch = self.sketch_name(feature, &params.sketch)?;
        let angle = self.expr(feature, "angle", &params.angle, ParamKind::Angle)?;
        self.push("solid.revolve", Some(index), [("sketch", sketch), ("axis", json!(axis_name(*axis))), ("angle", angle), ("operation", json!(operation(params.op)))]);
        if let Some(profiles) = profiles(&params.profiles) {
            self.last_param("profiles", profiles);
        }
        Ok(())
    }

    fn draft(&mut self, index: usize, feature: &Feature, params: &DraftParams) -> Result<(), RebuildError> {
        let angle = self.expr(feature, "angle", &params.angle, ParamKind::Angle)?;
        let NeutralPlane::Standard(neutral) = &params.neutral else {
            return Err(RebuildError::at(feature, "a draft neutral plane that is a face is not translated"));
        };
        let plane = json!(standard_plane(*neutral));
        match params.mode {
            DraftMode::Faces => {
                let faces = points(params.faces.as_deref().unwrap_or_default());
                self.push("solid.draft", Some(index), [("faces", faces), ("angle", angle), ("neutral", plane), ("pull", json!(params.pull))]);
            }
            DraftMode::AllWalls => {
                // Solidcraft takes the pull side from the plane and the body, not from a vector.
                if number(&params.pull) != [0.0, 0.0, 1.0] || *neutral != StandardPlane::Xy {
                    return Err(RebuildError::at(feature, "an all_walls draft is translated for neutral XY and pull +Z only"));
                }
                self.push("solid.parting_draft", Some(index), [("plane", plane), ("angle", angle)]);
                let exclude = params.exclude.as_deref().unwrap_or_default();
                if !exclude.is_empty() {
                    self.last_param("exclude", points(exclude));
                }
            }
        }
        Ok(())
    }

    fn shell(&mut self, index: usize, feature: &Feature, params: &ShellParams) -> Result<(), RebuildError> {
        let thickness = self.expr(feature, "thickness", &params.thickness, ParamKind::Length)?;
        let side = match params.side {
            ShellSide::Inside => "inside",
            ShellSide::Outside => "outside",
            ShellSide::Both => "both",
        };
        self.push("solid.shell", Some(index), [("faces", points(&params.remove)), ("thickness", thickness), ("direction", json!(side))]);
        Ok(())
    }

    fn pattern(&mut self, index: usize, feature: &Feature, params: &PatternParams) -> Result<(), RebuildError> {
        if params.skip.as_ref().is_some_and(|skip| !skip.is_empty()) {
            return Err(RebuildError::at(feature, "pattern skip is not translated"));
        }
        let mut seeds = Vec::new();
        for id in &params.seeds {
            let seed = self.tree.features.iter().find(|other| other.id == *id).ok_or_else(|| RebuildError::at(feature, format!("seed {id} is not a feature")))?;
            if matches!(seed.params, Params::Snap(_)) {
                return Err(RebuildError::at(feature, format!("Solidcraft cannot pattern the snap {id}; lowering is not part of this translator")));
            }
            seeds.push(json!(seed.effective_name()));
        }
        match (&params.linear, &params.circular) {
            (Some(linear), None) => {
                let dir1 = direction(feature, &linear.dir1)?;
                let count1 = self.expr(feature, "n1", &linear.n1, ParamKind::Count)?;
                let spacing1 = self.expr(feature, "d1", &linear.d1, ParamKind::Length)?;
                self.push("solid.pattern.rectangular", Some(index), [("features", json!(seeds)), ("dir1", dir1), ("count1", count1), ("spacing1", spacing1)]);
                match (&linear.dir2, &linear.n2, &linear.d2) {
                    (None, None, None) => {}
                    (Some(dir2), Some(n2), Some(d2)) => {
                        let dir2 = direction(feature, dir2)?;
                        let count2 = self.expr(feature, "n2", n2, ParamKind::Count)?;
                        let spacing2 = self.expr(feature, "d2", d2, ParamKind::Length)?;
                        self.last_param("dir2", dir2);
                        self.last_param("count2", count2);
                        self.last_param("spacing2", spacing2);
                    }
                    _ => return Err(RebuildError::at(feature, "dir2, n2 and d2 go together")),
                }
            }
            (None, Some(circular)) => {
                if !circular.equal {
                    return Err(RebuildError::at(feature, "a circular pattern that is not equal is not translated"));
                }
                let Axis::Standard(axis) = &circular.axis else {
                    return Err(RebuildError::at(feature, "a pattern axis that is not X, Y or Z is not translated"));
                };
                let count = self.expr(feature, "n", &circular.n, ParamKind::Count)?;
                let angle = self.expr(feature, "angle", &circular.angle, ParamKind::Angle)?;
                self.push("solid.pattern.circular", Some(index), [("features", json!(seeds)), ("axis", json!(axis_name(*axis))), ("count", count), ("angle", angle)]);
            }
            _ => return Err(RebuildError::at(feature, "a pattern is either linear or circular")),
        }
        Ok(())
    }

    fn snap(&mut self, index: usize, feature: &Feature, params: &SnapParams) -> Result<(), RebuildError> {
        let mut fields = vec![
            ("position", json!(params.at.hint.point)),
            ("direction", json!(params.direction)),
            ("hook", json!(params.hook)),
            ("new_body", json!(params.new_body)),
        ];
        for (key, value) in [
            ("length", &params.length),
            ("thickness", &params.thickness),
            ("width", &params.width),
            ("catch_depth", &params.catch_depth),
            ("catch_length", &params.catch_length),
        ] {
            fields.push((key, self.expr(feature, key, value, ParamKind::Length)?));
        }
        if let Some(height) = &params.base_height {
            fields.push(("base_height", self.expr(feature, "base_height", height, ParamKind::Length)?));
        }
        fields.extend(params.body.as_ref().map(|body| ("body", json!(body))));
        self.push("plastic.snap_fit", Some(index), []);
        for (key, value) in fields {
            self.last_param(key, value);
        }
        Ok(())
    }
}

/// An evaluated value (mm, rad or a plain number) as expression text.
fn literal_text(value: f64, kind: ParamKind) -> String {
    match kind {
        ParamKind::Length => format!("{value} mm"),
        ParamKind::Angle => format!("{value} rad"),
        ParamKind::Count | ParamKind::Ratio => format!("{value}"),
    }
}

fn standard_plane(plane: StandardPlane) -> &'static str {
    match plane {
        StandardPlane::Xy => "XY",
        StandardPlane::Xz => "XZ",
        StandardPlane::Yz => "YZ",
    }
}

fn axis_name(axis: StandardAxis) -> &'static str {
    match axis {
        StandardAxis::X => "X",
        StandardAxis::Y => "Y",
        StandardAxis::Z => "Z",
    }
}

fn operation(op: Op) -> &'static str {
    match op {
        Op::New => "new",
        Op::Join => "join",
        Op::Cut => "cut",
        Op::Intersect => "intersect",
    }
}

/// `None` for `all`, which is Solidcraft's default.
fn profiles(profiles: &Profiles) -> Option<Value> {
    match profiles {
        Profiles::All(_) => None,
        Profiles::Indices(indices) => Some(json!(indices)),
    }
}

fn points(references: &[Ref]) -> Value {
    Value::Array(references.iter().map(|reference| json!(reference.hint.point)).collect())
}

fn number(vector: &Vec3) -> [f64; 3] {
    let [x, y, z] = vector;
    [x, y, z].map(|part| part.as_f64().unwrap_or(f64::NAN))
}

/// Whether a face's sketch y axis is turned over against the world y axis; `None` when the hint
/// normal does not say. Solidcraft's face frame is measured for faces that look along Z only.
fn face_is_mirrored(normal: Option<&Vec3>) -> Option<bool> {
    match number(normal?) {
        [0.0, 0.0, 1.0] => Some(false),
        [0.0, 0.0, -1.0] => Some(true),
        _ => None,
    }
}

fn direction(feature: &Feature, axis: &Axis) -> Result<Value, RebuildError> {
    match axis {
        Axis::Standard(StandardAxis::X) => Ok(json!([1, 0, 0])),
        Axis::Standard(StandardAxis::Y) => Ok(json!([0, 1, 0])),
        Axis::Standard(StandardAxis::Z) => Ok(json!([0, 0, 1])),
        Axis::SketchLine(_) | Axis::Ref(_) => Err(RebuildError::at(feature, "a pattern direction that is not X, Y or Z is not translated")),
    }
}

impl Script<'_> {
    /// The error for the step at `index`, on the feature that made it.
    fn failed(&self, index: usize, why: &str) -> RebuildError {
        let step = self.steps.get(index);
        let command = step.map_or("the script", |step| step.command);
        let message = format!("{command}: {why}");
        match step.and_then(|step| step.feature).and_then(|feature| self.tree.features.get(feature)) {
            Some(feature) => RebuildError::at(feature, message),
            None => RebuildError::new(message),
        }
    }

    /// Checks what a script that ran can still have got wrong.
    fn check(&self, results: &[Value], session: &Session) -> Result<(), RebuildError> {
        for (index, (step, result)) in self.steps.iter().zip(results).enumerate() {
            let joins = step.command == "plastic.snap_fit" && step.params.get("new_body") == Some(&json!(false));
            if joins && result["created_bodies"].as_array().is_some_and(|bodies| !bodies.is_empty()) {
                return Err(self.failed(index, "the snap did not fuse with the body and became a separate body"));
            }
        }
        for result in &session.model.results {
            if let Some(why) = &result.error {
                let feature = self.tree.features.iter().find(|feature| feature.effective_name() == result.name);
                let message = format!("the feature did not compute: {why}");
                return Err(feature.map_or_else(|| RebuildError::new(format!("{}: {message}", result.name)), |feature| RebuildError::at(feature, &message)));
            }
        }
        Ok(())
    }
}

impl FeatureTree {
    /// The tree as a Solidcraft command script (`docs/scripts.md`). One tree gives one text.
    ///
    /// # Errors
    /// A parameter that does not evaluate, or a feature that is not translated, named by its id.
    pub fn to_solidcraft_script(&self) -> Result<String, RebuildError> {
        Script::build(self)?.text()
    }

    /// Runs the script of this tree in a new Solidcraft session.
    ///
    /// # Errors
    /// What [`FeatureTree::to_solidcraft_script`] refuses, or a command or feature that fails,
    /// named by the feature's id.
    pub fn rebuild(&self) -> Result<Model, RebuildError> {
        let script = Script::build(self)?;
        let value: Value = serde_json::from_str(&script.text()?).map_err(|error| RebuildError::new(format!("script JSON: {error}")))?;
        let mut session = solidcraft_engine_app::session();
        let run = session.run_script_kept(&value, None, &mut |_, _| {}).map_err(|error| RebuildError::new(error.to_string()))?;
        if let Some(failure) = run.failure {
            return Err(script.failed(failure.index, &failure.error.to_string()));
        }
        script.check(&run.results, &session)?;
        Ok(Model { session })
    }
}
