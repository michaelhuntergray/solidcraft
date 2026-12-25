//! The serde and JSON Schema representation of `tree.json`.
//!
//! Each feature is a flat object with the common fields, a literal `kind`, and the per-kind
//! fields of section 2 of the spec. The public [`crate::Feature`] keeps `kind` and `params`
//! separate; these wire types keep the JSON shape strict for serde and schemars.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::types::{
    Axis, BodyName, CircularPattern, Constraint, DraftMode, Entity, Expr, Extent, Feature, FeatureId, FeatureTree, Intent, Kind, LinearPattern,
    NeutralPlane, Op, Param, Params, Part, PatternParams, Plane, Profiles, Ref, RevolveParams, SchemaVersion, ShellParams, ShellSide, SketchParams,
    SnapParams, Units, Vec3, default_revolve_angle, deserialize_non_null, is_false,
};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
#[schemars(title = "ftree-tree/1")]
pub(crate) struct TreeJson {
    pub schema: SchemaVersion,
    #[serde(default)]
    pub units: Units,
    pub part: Part,
    pub params: Vec<Param>,
    pub features: Vec<FeatureJson>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind")]
pub(crate) enum FeatureJson {
    #[serde(rename = "sketch")]
    Sketch(SketchJson),
    #[serde(rename = "extrude")]
    Extrude(ExtrudeJson),
    #[serde(rename = "revolve")]
    Revolve(RevolveJson),
    #[serde(rename = "fillet")]
    Fillet(FilletJson),
    #[serde(rename = "draft")]
    Draft(DraftJson),
    #[serde(rename = "shell")]
    Shell(ShellJson),
    #[serde(rename = "pattern")]
    Pattern(Box<PatternJson>),
    #[serde(rename = "snap")]
    Snap(Box<SnapJson>),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct SketchJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    plane: Plane,
    entities: Vec<Entity>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    constraints: Option<Vec<Constraint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct ExtrudeJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    sketch: FeatureId,
    profiles: Profiles,
    op: Op,
    extent: Extent,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    flip: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    taper: Option<Expr>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct RevolveJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    sketch: FeatureId,
    profiles: Profiles,
    axis: Axis,
    #[serde(default = "default_revolve_angle")]
    angle: Expr,
    op: Op,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct FilletJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    edges: Vec<Ref>,
    radius: Expr,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct DraftJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    mode: DraftMode,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    faces: Option<Vec<Ref>>,
    neutral: NeutralPlane,
    pull: Vec3,
    angle: Expr,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    exclude: Option<Vec<Ref>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct ShellJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    remove: Vec<Ref>,
    thickness: Expr,
    side: ShellSide,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct PatternJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    seeds: Vec<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    linear: Option<LinearPattern>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    circular: Option<CircularPattern>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    skip: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub(crate) struct SnapJson {
    id: FeatureId,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    suppressed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    parent: Option<FeatureId>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    intent: Option<Intent>,
    at: Ref,
    direction: Vec3,
    hook: Vec3,
    length: Expr,
    thickness: Expr,
    width: Expr,
    catch_depth: Expr,
    catch_length: Expr,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    base_height: Option<Expr>,
    new_body: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_non_null")]
    body: Option<BodyName>,
}

impl From<FeatureJson> for Feature {
    fn from(json: FeatureJson) -> Self {
        match json {
            FeatureJson::Sketch(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Sketch,
                params: Params::Sketch(SketchParams { plane: wire.plane, entities: wire.entities, constraints: wire.constraints }),
            },
            FeatureJson::Extrude(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Extrude,
                params: Params::Extrude(crate::types::ExtrudeParams {
                    sketch: wire.sketch,
                    profiles: wire.profiles,
                    op: wire.op,
                    extent: wire.extent,
                    flip: wire.flip,
                    taper: wire.taper,
                }),
            },
            FeatureJson::Revolve(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Revolve,
                params: Params::Revolve(RevolveParams {
                    sketch: wire.sketch,
                    profiles: wire.profiles,
                    axis: wire.axis,
                    angle: wire.angle,
                    op: wire.op,
                }),
            },
            FeatureJson::Fillet(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Fillet,
                params: Params::Fillet(crate::types::FilletParams { edges: wire.edges, radius: wire.radius }),
            },
            FeatureJson::Draft(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Draft,
                params: Params::Draft(crate::types::DraftParams {
                    mode: wire.mode,
                    faces: wire.faces,
                    neutral: wire.neutral,
                    pull: wire.pull,
                    angle: wire.angle,
                    exclude: wire.exclude,
                }),
            },
            FeatureJson::Shell(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Shell,
                params: Params::Shell(ShellParams { remove: wire.remove, thickness: wire.thickness, side: wire.side }),
            },
            FeatureJson::Pattern(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Pattern,
                params: Params::Pattern(Box::new(PatternParams { seeds: wire.seeds, linear: wire.linear, circular: wire.circular, skip: wire.skip })),
            },
            FeatureJson::Snap(wire) => Feature {
                id: wire.id,
                name: wire.name,
                suppressed: wire.suppressed,
                parent: wire.parent,
                intent: wire.intent,
                kind: Kind::Snap,
                params: Params::Snap(Box::new(SnapParams {
                    at: wire.at,
                    direction: wire.direction,
                    hook: wire.hook,
                    length: wire.length,
                    thickness: wire.thickness,
                    width: wire.width,
                    catch_depth: wire.catch_depth,
                    catch_length: wire.catch_length,
                    base_height: wire.base_height,
                    new_body: wire.new_body,
                    body: wire.body,
                })),
            },
        }
    }
}

impl TryFrom<&Feature> for FeatureJson {
    type Error = String;

    fn try_from(feature: &Feature) -> Result<Self, Self::Error> {
        let actual = feature.params.kind();
        if feature.kind != actual {
            return Err(format!("feature {} has kind {:?} but its params are for {:?}", feature.id, feature.kind, actual));
        }
        let id = feature.id.clone();
        let name = feature.name.clone();
        let suppressed = feature.suppressed;
        let parent = feature.parent.clone();
        let intent = feature.intent;
        Ok(match &feature.params {
            Params::Sketch(params) => FeatureJson::Sketch(SketchJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                plane: params.plane.clone(),
                entities: params.entities.clone(),
                constraints: params.constraints.clone(),
            }),
            Params::Extrude(params) => FeatureJson::Extrude(ExtrudeJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                sketch: params.sketch.clone(),
                profiles: params.profiles.clone(),
                op: params.op,
                extent: params.extent.clone(),
                flip: params.flip,
                taper: params.taper.clone(),
            }),
            Params::Revolve(params) => FeatureJson::Revolve(RevolveJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                sketch: params.sketch.clone(),
                profiles: params.profiles.clone(),
                axis: params.axis.clone(),
                angle: params.angle.clone(),
                op: params.op,
            }),
            Params::Fillet(params) => {
                FeatureJson::Fillet(FilletJson { id, name, suppressed, parent, intent, edges: params.edges.clone(), radius: params.radius.clone() })
            }
            Params::Draft(params) => FeatureJson::Draft(DraftJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                mode: params.mode,
                faces: params.faces.clone(),
                neutral: params.neutral.clone(),
                pull: params.pull.clone(),
                angle: params.angle.clone(),
                exclude: params.exclude.clone(),
            }),
            Params::Shell(params) => FeatureJson::Shell(ShellJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                remove: params.remove.clone(),
                thickness: params.thickness.clone(),
                side: params.side,
            }),
            Params::Pattern(params) => FeatureJson::Pattern(Box::new(PatternJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                seeds: params.seeds.clone(),
                linear: params.linear.clone(),
                circular: params.circular.clone(),
                skip: params.skip.clone(),
            })),
            Params::Snap(params) => FeatureJson::Snap(Box::new(SnapJson {
                id,
                name,
                suppressed,
                parent,
                intent,
                at: params.at.clone(),
                direction: params.direction.clone(),
                hook: params.hook.clone(),
                length: params.length.clone(),
                thickness: params.thickness.clone(),
                width: params.width.clone(),
                catch_depth: params.catch_depth.clone(),
                catch_length: params.catch_length.clone(),
                base_height: params.base_height.clone(),
                new_body: params.new_body,
                body: params.body.clone(),
            })),
        })
    }
}

impl Serialize for Feature {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let json = FeatureJson::try_from(self).map_err(serde::ser::Error::custom)?;
        json.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Feature {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        FeatureJson::deserialize(deserializer).map(Feature::from)
    }
}

impl TryFrom<&FeatureTree> for TreeJson {
    type Error = String;

    fn try_from(tree: &FeatureTree) -> Result<Self, Self::Error> {
        let mut features = Vec::with_capacity(tree.features.len());
        for feature in &tree.features {
            features.push(FeatureJson::try_from(feature)?);
        }
        Ok(Self { schema: tree.schema, units: tree.units, part: tree.part.clone(), params: tree.params.clone(), features })
    }
}

impl From<TreeJson> for FeatureTree {
    fn from(json: TreeJson) -> Self {
        Self {
            schema: json.schema,
            units: json.units,
            part: json.part,
            params: json.params,
            features: json.features.into_iter().map(Feature::from).collect(),
        }
    }
}

impl Serialize for FeatureTree {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let json = TreeJson::try_from(self).map_err(serde::ser::Error::custom)?;
        json.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FeatureTree {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let tree = TreeJson::deserialize(deserializer).map(FeatureTree::from)?;
        crate::load::check(&tree).map_err(serde::de::Error::custom)?;
        Ok(tree)
    }
}
