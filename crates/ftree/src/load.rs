//! The checks of spec sections 2 and 4 that one tree can decide at load: each plane `offset` and
//! each `hint.pick` is a length expression, and `pick` is at `hint.point` with the parameter
//! values of the tree. What needs geometry is the duty of an exporter.

use solidcraft_doc::expr;

use crate::{Axis, Extent, FeatureTree, NeutralPlane, ParamKind, ParamValues, Params, Plane, Ref, evaluate_expr, evaluate_params};

/// The largest distance between `hint.pick` and `hint.point` at the write values.
const PICK_TOLERANCE_MM: f64 = 0.01;

/// Returns why `tree` must not load.
pub(crate) fn check(tree: &FeatureTree) -> Result<(), String> {
    let mut lengths = Lengths { tree, values: None };
    for feature in &tree.features {
        let id = &feature.id;
        if let Params::Sketch(sketch) = &feature.params {
            let offset = match &sketch.plane {
                Plane::Standard(_) => None,
                Plane::Offset(plane) => Some(&plane.offset),
                Plane::Face(plane) => Some(&plane.offset),
            };
            if let Some(offset) = offset {
                lengths.mm(offset).map_err(|error| format!("feature {id}: plane `offset`: {error}"))?;
            }
        }
        for reference in refs(&feature.params) {
            lengths.check_pick(reference).map_err(|error| format!("feature {id}: ref `{}`: `pick`: {error}", reference.name))?;
        }
    }
    Ok(())
}

/// Length expressions of one tree. The parameters are evaluated only when an expression names
/// one, so a tree with literals only does not depend on them.
struct Lengths<'a> {
    tree: &'a FeatureTree,
    values: Option<ParamValues>,
}

impl Lengths<'_> {
    fn mm(&mut self, expression: &str) -> Result<f64, String> {
        let none = ParamValues::default();
        let values = if expr::references(expression).is_empty() {
            &none
        } else if let Some(values) = &self.values {
            values
        } else {
            self.values.insert(evaluate_params(self.tree).map_err(|error| error.to_string())?)
        };
        let value = evaluate_expr(self.tree, values, expression, ParamKind::Length).map_err(|error| error.to_string())?;
        if !value.v.is_finite() {
            return Err(format!("expression `{expression}` is not a finite length"));
        }
        Ok(value.v)
    }

    fn check_pick(&mut self, reference: &Ref) -> Result<(), String> {
        let Some(pick) = &reference.hint.pick else {
            return Ok(());
        };
        let mut squared = 0.0;
        for (expression, point) in pick.iter().zip(&reference.hint.point) {
            let point = point.as_f64().ok_or_else(|| format!("`point` value {point} is out of range"))?;
            let gap = self.mm(expression)? - point;
            squared += gap * gap;
        }
        let distance = f64::sqrt(squared);
        if distance > PICK_TOLERANCE_MM {
            return Err(format!("it is {distance} mm from `point`; at the written parameter values the limit is {PICK_TOLERANCE_MM} mm"));
        }
        Ok(())
    }
}

/// Every face or edge reference of one feature.
fn refs(params: &Params) -> Vec<&Ref> {
    match params {
        Params::Sketch(sketch) => match &sketch.plane {
            Plane::Face(plane) => vec![&plane.face],
            Plane::Standard(_) | Plane::Offset(_) => Vec::new(),
        },
        Params::Extrude(extrude) => match &extrude.extent {
            Extent::ToFace(extent) => vec![&extent.to_face],
            Extent::Distance(_) | Extent::Symmetric(_) | Extent::TwoSides(_) | Extent::ThroughAll(_) => Vec::new(),
        },
        Params::Revolve(revolve) => axis_ref(&revolve.axis).into_iter().collect(),
        Params::Fillet(fillet) => fillet.edges.iter().collect(),
        Params::Draft(draft) => {
            let neutral = match &draft.neutral {
                NeutralPlane::Ref(reference) => Some(reference.as_ref()),
                NeutralPlane::Standard(_) => None,
            };
            draft.faces.iter().flatten().chain(draft.exclude.iter().flatten()).chain(neutral).collect()
        }
        Params::Shell(shell) => shell.remove.iter().collect(),
        Params::Pattern(pattern) => {
            let linear = pattern.linear.iter().flat_map(|linear| std::iter::once(&linear.dir1).chain(&linear.dir2));
            let circular = pattern.circular.iter().map(|circular| &circular.axis);
            linear.chain(circular).filter_map(axis_ref).collect()
        }
        Params::Snap(snap) => vec![&snap.at],
    }
}

fn axis_ref(axis: &Axis) -> Option<&Ref> {
    match axis {
        Axis::Ref(reference) => Some(reference),
        Axis::Standard(_) | Axis::SketchLine(_) => None,
    }
}
