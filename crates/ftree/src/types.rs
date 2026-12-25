//! The public `ftree-tree/1` types. They mirror the JSON layout of `tree.json` in
//! `.agents/specs/ftree-schema.md` sections 2, 3, 4 and 5; [`crate::wire`] holds the serde and
//! JSON Schema representation that keeps `kind` and the per-kind fields together.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, IntoDeserializer as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One expression string, kept as written. Evaluation is FT-3.
pub type Expr = String;

/// A coordinate pair in an expression.
pub type ExprPair = [Expr; 2];

/// Three coordinates, each an expression.
pub type ExprTriple = [Expr; 3];

/// Three coordinates or a direction in model millimetres or a unit vector.
///
/// Kept as `serde_json::Number` so a parsed integer stays an integer on the way out.
pub type Vec3 = [serde_json::Number; 3];

/// The Solidcraft body name a `snap` targets.
pub type BodyName = String;

/// An advisory sketch constraint. The spec names the kinds but gives no JSON shape yet, so it is
/// kept as an object of plain JSON keys until that shape is settled.
pub type Constraint = serde_json::Map<String, serde_json::Value>;

/// A feature id in the `F<n>` text form (`F1`, `F12`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FeatureId(String);

impl FeatureId {
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn is_valid(text: &str) -> bool {
        let Some(rest) = text.strip_prefix('F') else {
            return false;
        };
        let mut bytes = rest.bytes();
        let Some(first) = bytes.next() else {
            return false;
        };
        first != b'0' && first.is_ascii_digit() && bytes.all(|byte| byte.is_ascii_digit()) && rest.parse::<u64>().is_ok()
    }
}

impl fmt::Display for FeatureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for FeatureId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Serialize for FeatureId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for FeatureId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if Self::is_valid(&text) {
            Ok(Self(text))
        } else {
            Err(D::Error::custom(format!("feature id `{text}` is not of the form F<n> with n a positive integer that fits u64")))
        }
    }
}

impl JsonSchema for FeatureId {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "FeatureId".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^F[1-9][0-9]*$",
            "description": "Feature id in the form F<n> where n is a positive integer that fits in u64 (1 to 18446744073709551615).",
        })
    }
}

pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

/// Deserializer for optional fields: an absent key falls back to `None`, but an explicit `null`
/// is rejected because the serializer omits default-valued keys.
pub(crate) fn deserialize_non_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// The `schema` field of `tree.json`: the format version tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SchemaVersion {
    #[serde(rename = "ftree-tree/1")]
    V1,
}

/// Length unit allowed at tree level and in expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum LengthUnit {
    #[serde(rename = "mm")]
    Mm,
    #[serde(rename = "cm")]
    Cm,
    #[serde(rename = "m")]
    M,
    #[serde(rename = "in")]
    In,
}

/// Angle unit allowed at tree level and in expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AngleUnit {
    #[serde(rename = "deg")]
    Deg,
    #[serde(rename = "rad")]
    Rad,
}

/// Tree-level default units for bare numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Units {
    pub length: LengthUnit,
    pub angle: AngleUnit,
}

impl Default for Units {
    fn default() -> Self {
        Self { length: LengthUnit::Mm, angle: AngleUnit::Deg }
    }
}

/// The part metadata in `tree.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    pub material: String,
    pub pull: Vec3,
}

/// A named parameter in `tree.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    pub expr: Expr,
    pub kind: ParamKind,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub comment: Option<String>,
}

/// The slot kind of a named parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParamKind {
    Length,
    Angle,
    Count,
    Ratio,
}

/// Optional `crates/dfm` intent tag on a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Wall,
    Boss,
    Rib,
    Latch,
    Plate,
    Cosmetic,
}

/// The eight feature kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Sketch,
    Extrude,
    Revolve,
    Fillet,
    Draft,
    Shell,
    Pattern,
    Snap,
}

/// The standard work planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum StandardPlane {
    #[serde(rename = "XY")]
    Xy,
    #[serde(rename = "XZ")]
    Xz,
    #[serde(rename = "YZ")]
    Yz,
}

impl StandardPlane {
    fn name(self) -> &'static str {
        match self {
            Self::Xy => "XY",
            Self::Xz => "XZ",
            Self::Yz => "YZ",
        }
    }
}

/// The standard coordinate axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum StandardAxis {
    #[serde(rename = "X")]
    X,
    #[serde(rename = "Y")]
    Y,
    #[serde(rename = "Z")]
    Z,
}

/// A sketch plane: a standard plane, a standard plane with an offset, or a face reference with an
/// offset.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Plane {
    Standard(StandardPlane),
    Offset(OffsetPlane),
    Face(Box<FacePlane>),
}

/// By hand, so that an error names the plane and the wrong field. An untagged derive only says
/// that no variant matched.
impl<'de> Deserialize<'de> for Plane {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(PlaneVisitor)
    }
}

struct PlaneVisitor;

impl<'de> Visitor<'de> for PlaneVisitor {
    type Value = Plane;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a sketch plane: `XY`, `XZ`, `YZ`, `{std, offset}` or `{face, offset}`")
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Plane, E> {
        let plane: Result<StandardPlane, serde::de::value::Error> = StandardPlane::deserialize(text.into_deserializer());
        plane.map(Plane::Standard).map_err(|error| E::custom(format!("bad plane `{text}`: {error}")))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Plane, A::Error> {
        let mut std: Option<StandardPlane> = None;
        let mut face: Option<Ref> = None;
        let mut offset: Option<Expr> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "std" => plane_field(&mut std, "std", &mut map)?,
                "face" => plane_field(&mut face, "face", &mut map)?,
                "offset" => plane_field(&mut offset, "offset", &mut map)?,
                other => return Err(A::Error::custom(format!("bad plane: unknown field `{other}`, expected `std` or `face`, and `offset`"))),
            }
        }
        let name = match (&std, &face) {
            (Some(std), None) => format!("{{std: {}}}", std.name()),
            (None, Some(face)) => format!("{{face: {}}}", face.name),
            (Some(_), Some(_)) => return Err(A::Error::custom("bad plane: fields `std` and `face` cannot both be present")),
            (None, None) => return Err(A::Error::custom("bad plane: missing field `std` or `face`")),
        };
        let Some(offset) = offset else {
            return Err(A::Error::custom(format!("bad plane `{name}`: missing field `offset`")));
        };
        match (std, face) {
            (Some(std), _) => Ok(Plane::Offset(OffsetPlane { std, offset })),
            (None, Some(face)) => Ok(Plane::Face(Box::new(FacePlane { face, offset }))),
            (None, None) => Err(A::Error::custom("bad plane: missing field `std` or `face`")),
        }
    }
}

/// Read one field of a plane object and name it in any error.
fn plane_field<'de, A: MapAccess<'de>, T: Deserialize<'de>>(slot: &mut Option<T>, field: &str, map: &mut A) -> Result<(), A::Error> {
    if slot.is_some() {
        return Err(A::Error::custom(format!("bad plane: duplicate field `{field}`")));
    }
    *slot = Some(map.next_value().map_err(|error| A::Error::custom(format!("bad plane: field `{field}`: {error}")))?);
    Ok(())
}

/// A standard plane moved along its normal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct OffsetPlane {
    pub std: StandardPlane,
    pub offset: Expr,
}

/// A plane on a face of an earlier feature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct FacePlane {
    pub face: Ref,
    pub offset: Expr,
}

/// The surface kind recorded in a reference hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Bspline,
    Line,
    Circle,
}

/// A topological reference: the persistent name plus the geometric hint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Ref {
    pub name: String,
    pub hint: RefHint,
}

/// The geometric hint stored beside every reference name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct RefHint {
    pub point: Vec3,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub normal: Option<Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub tangent: Option<Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub surface: Option<Surface>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub feature: Option<FeatureId>,
    /// `point` as expressions in the model frame, so it follows the parameters.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub pick: Option<ExprTriple>,
}

/// One sketch entity. The kind wrapper is the outer object key (`line`, `arc`, `circle`, `point`).
/// `construction` is an optional sibling flag (chosen shape; the fixture has no example).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Entity {
    Line(EntityLine),
    Arc(EntityArc),
    Circle(EntityCircle),
    Point(EntityPoint),
}

/// A `line` entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct EntityLine {
    pub line: Line,
    #[serde(default, skip_serializing_if = "is_false")]
    pub construction: bool,
}

/// A `line` shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Line {
    pub p0: ExprPair,
    pub p1: ExprPair,
}

/// An `arc` entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct EntityArc {
    pub arc: Arc,
    #[serde(default, skip_serializing_if = "is_false")]
    pub construction: bool,
}

/// An `arc` shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Arc {
    pub c: ExprPair,
    pub p0: ExprPair,
    pub p1: ExprPair,
    pub ccw: bool,
}

/// A `circle` entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct EntityCircle {
    pub circle: Circle,
    #[serde(default, skip_serializing_if = "is_false")]
    pub construction: bool,
}

/// A `circle` shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Circle {
    pub c: ExprPair,
    pub r: Expr,
}

/// A `point` entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct EntityPoint {
    pub point: Point,
    #[serde(default, skip_serializing_if = "is_false")]
    pub construction: bool,
}

/// A `point` shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct Point {
    pub p: ExprPair,
}

/// The sketch feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SketchParams {
    pub plane: Plane,
    pub entities: Vec<Entity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<Constraint>>,
}

/// The `"all"` profile selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProfilesAll {
    All,
}

/// Which profiles of the sketch a feature uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Profiles {
    All(ProfilesAll),
    Indices(Vec<u32>),
}

/// The boolean operation of an extrude or revolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    New,
    Join,
    Cut,
    Intersect,
}

/// The `through_all` extent literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThroughAll {
    ThroughAll,
}

/// An extrude extent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Extent {
    Distance(DistanceExtent),
    Symmetric(SymmetricExtent),
    TwoSides(TwoSidesExtent),
    ThroughAll(ThroughAll),
    ToFace(Box<ToFaceExtent>),
}

/// Extrude by a distance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct DistanceExtent {
    pub distance: Expr,
}

/// Extrude symmetrically by a distance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct SymmetricExtent {
    pub symmetric: Expr,
}

/// Extrude both ways by two distances.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct TwoSidesExtent {
    pub two_sides: ExprPair,
}

/// Extrude up to a face reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct ToFaceExtent {
    pub to_face: Ref,
}

/// The extrude feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtrudeParams {
    pub sketch: FeatureId,
    pub profiles: Profiles,
    pub op: Op,
    pub extent: Extent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taper: Option<Expr>,
}

/// A sketch line axis (`{sketch, entity}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct SketchLineAxis {
    pub sketch: FeatureId,
    pub entity: u32,
}

/// A revolve or pattern axis: a standard axis, a sketch line, or an edge reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Axis {
    Standard(StandardAxis),
    SketchLine(SketchLineAxis),
    Ref(Box<Ref>),
}

pub(crate) fn default_revolve_angle() -> Expr {
    "360 deg".to_owned()
}

/// The revolve feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RevolveParams {
    pub sketch: FeatureId,
    pub profiles: Profiles,
    pub axis: Axis,
    #[serde(default = "default_revolve_angle")]
    pub angle: Expr,
    pub op: Op,
}

/// The fillet feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilletParams {
    pub edges: Vec<Ref>,
    pub radius: Expr,
}

/// How a draft selects its faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DraftMode {
    Faces,
    AllWalls,
}

/// A draft neutral plane: a standard plane or a face reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum NeutralPlane {
    Standard(StandardPlane),
    Ref(Box<Ref>),
}

/// The draft feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftParams {
    pub mode: DraftMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<Vec<Ref>>,
    pub neutral: NeutralPlane,
    pub pull: Vec3,
    pub angle: Expr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Vec<Ref>>,
}

/// Which side of the faces a shell keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShellSide {
    Inside,
    Outside,
    Both,
}

/// The shell feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShellParams {
    pub remove: Vec<Ref>,
    pub thickness: Expr,
    pub side: ShellSide,
}

/// A rectangular pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct LinearPattern {
    pub dir1: Axis,
    pub n1: Expr,
    pub d1: Expr,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub dir2: Option<Axis>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub n2: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    pub d2: Option<Expr>,
}

/// A circular pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct CircularPattern {
    pub axis: Axis,
    pub n: Expr,
    pub angle: Expr,
    pub equal: bool,
}

/// The pattern feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PatternParams {
    pub seeds: Vec<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear: Option<LinearPattern>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circular: Option<CircularPattern>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<Vec<u32>>,
}

/// The snap feature fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SnapParams {
    pub at: Ref,
    pub direction: Vec3,
    pub hook: Vec3,
    pub length: Expr,
    pub thickness: Expr,
    pub width: Expr,
    pub catch_depth: Expr,
    pub catch_length: Expr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<Expr>,
    pub new_body: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<BodyName>,
}

/// The per-kind field set of a feature (`params` in the crate API).
#[derive(Debug, Clone, PartialEq)]
pub enum Params {
    Sketch(SketchParams),
    Extrude(ExtrudeParams),
    Revolve(RevolveParams),
    Fillet(FilletParams),
    Draft(DraftParams),
    Shell(ShellParams),
    Pattern(Box<PatternParams>),
    Snap(Box<SnapParams>),
}

impl Params {
    /// The kind this field set belongs to.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Sketch(_) => Kind::Sketch,
            Self::Extrude(_) => Kind::Extrude,
            Self::Revolve(_) => Kind::Revolve,
            Self::Fillet(_) => Kind::Fillet,
            Self::Draft(_) => Kind::Draft,
            Self::Shell(_) => Kind::Shell,
            Self::Pattern(_) => Kind::Pattern,
            Self::Snap(_) => Kind::Snap,
        }
    }
}

/// One feature in the timeline. Array order is timeline order.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    pub id: FeatureId,
    /// Display name; when absent the effective name is the `id`.
    pub name: Option<String>,
    /// Suppressed from the rebuild; default false.
    pub suppressed: bool,
    /// The feature whose result this feature edits.
    pub parent: Option<FeatureId>,
    /// Optional `crates/dfm` tag.
    pub intent: Option<Intent>,
    pub kind: Kind,
    pub params: Params,
}

impl Feature {
    /// The feature's name, or its id when no name is set.
    pub fn effective_name(&self) -> &str {
        self.name.as_deref().unwrap_or_else(|| self.id.as_str())
    }
}

/// The whole `tree.json` document.
#[derive(Debug, Clone, PartialEq)]
pub struct FeatureTree {
    pub schema: SchemaVersion,
    pub units: Units,
    pub part: Part,
    pub params: Vec<Param>,
    pub features: Vec<Feature>,
}
