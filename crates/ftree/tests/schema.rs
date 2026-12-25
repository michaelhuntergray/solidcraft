use ftree::{Axis, Entity, FeatureTree, ParamKind, Params, Plane, StandardAxis};
use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lid.tree.json");
const SCHEMA_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/ftree-tree-1.schema.json");

fn fixture_value() -> Value {
    let text = std::fs::read_to_string(FIXTURE).expect("read lid fixture");
    serde_json::from_str(&text).expect("parse lid fixture as JSON")
}

#[test]
fn lid_fixture_round_trips_to_the_same_json_value() {
    let original = fixture_value();
    let tree: FeatureTree = serde_json::from_value(original.clone()).expect("parse lid fixture");
    assert_eq!(tree.features.len(), 18);
    let roundtripped = serde_json::to_value(&tree).expect("serialize tree");
    assert_eq!(roundtripped, original);
}

#[test]
fn unknown_feature_kind_is_an_error() {
    let mut value = fixture_value();
    value["features"][1]["kind"] = json!("loft");
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    let error = result.expect_err("unknown feature kind must be rejected").to_string();
    assert!(error.contains("loft"), "error must name the unknown kind: {error}");
}

#[test]
fn unknown_field_is_an_error() {
    let mut value = fixture_value();
    value["features"][1]["bogus"] = json!(true);
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    let error = result.expect_err("unknown feature field must be rejected").to_string();
    assert!(error.contains("bogus"), "error must name the unknown field: {error}");
}

#[test]
fn unknown_top_level_field_is_an_error() {
    let mut value = fixture_value();
    value["bogus"] = json!(true);
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "unknown top-level field must be rejected");
}

#[test]
fn wrong_schema_value_is_an_error() {
    let mut value = fixture_value();
    value["schema"] = json!("ftree-tree/2");
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "wrong schema value must be rejected");
}

enum Mutation {
    AddField { path: &'static str, field: &'static str, value: Value },
    Replace { path: &'static str, value: Value },
    RemoveField { path: &'static str, field: &'static str },
}

fn apply_mutation(root: &mut Value, mutation: &Mutation) {
    match mutation {
        Mutation::AddField { path, field, value } => {
            let target = root.pointer_mut(path).expect("mutation path exists");
            target.as_object_mut().expect("mutation target is an object").insert((*field).to_owned(), value.clone());
        }
        Mutation::Replace { path, value } => {
            let target = root.pointer_mut(path).expect("mutation path exists");
            *target = value.clone();
        }
        Mutation::RemoveField { path, field } => {
            let target = root.pointer_mut(path).expect("mutation path exists");
            target.as_object_mut().expect("mutation target is an object").remove(*field);
        }
    }
}

#[test]
fn every_nesting_level_rejects_unknown_fields_and_bad_values() {
    let mutations: Vec<(&str, Mutation)> = vec![
        // Document level.
        ("unknown top-level field", Mutation::AddField { path: "", field: "bogus", value: json!(true) }),
        ("wrong schema version", Mutation::Replace { path: "/schema", value: json!("ftree-tree/2") }),
        // Units.
        ("unknown field in units", Mutation::AddField { path: "/units", field: "bogus", value: json!("mm") }),
        ("unknown angle unit", Mutation::Replace { path: "/units/angle", value: json!("grad") }),
        // Part.
        ("unknown field in part", Mutation::AddField { path: "/part", field: "bogus", value: json!(1) }),
        // Parameters.
        ("unknown field in param", Mutation::AddField { path: "/params/0", field: "bogus", value: json!(1) }),
        ("unknown param kind", Mutation::Replace { path: "/params/0/kind", value: json!("mass") }),
        // Common feature fields.
        ("unknown feature field", Mutation::AddField { path: "/features/1", field: "bogus", value: json!(true) }),
        ("unknown feature kind", Mutation::Replace { path: "/features/1/kind", value: json!("loft") }),
        ("bad feature id", Mutation::Replace { path: "/features/1/id", value: json!("X1") }),
        ("feature id above u64", Mutation::Replace { path: "/features/1/id", value: json!("F18446744073709551616") }),
        ("unknown intent", Mutation::Replace { path: "/features/1/intent", value: json!("gear") }),
        ("null optional name", Mutation::AddField { path: "/features/1", field: "name", value: Value::Null }),
        ("null optional comment", Mutation::AddField { path: "/params/0", field: "comment", value: Value::Null }),
        // References and hints.
        ("unknown field in ref", Mutation::AddField { path: "/features/2/remove/0", field: "bogus", value: json!(true) }),
        ("unknown field in hint", Mutation::AddField { path: "/features/2/remove/0/hint", field: "bogus", value: json!(true) }),
        ("unknown surface", Mutation::Replace { path: "/features/2/remove/0/hint/surface", value: json!("hyperbola") }),
        ("bad hint feature id", Mutation::Replace { path: "/features/2/remove/0/hint/feature", value: json!("F0") }),
        // Sketch entities.
        ("unknown field on entity", Mutation::AddField { path: "/features/0/entities/0", field: "bogus", value: json!(true) }),
        ("unknown field in line shape", Mutation::AddField { path: "/features/0/entities/0/line", field: "bogus", value: json!(1) }),
        ("unknown entity variant", Mutation::Replace { path: "/features/0/entities/0", value: json!({"trapezoid": {"p0": ["0", "0"]}}) }),
        // Plane and FacePlane.
        ("unknown field in face plane", Mutation::AddField { path: "/features/4/plane", field: "bogus", value: json!(1) }),
        ("unknown plane variant", Mutation::Replace { path: "/features/4/plane", value: json!({"cone": {"r": "1"}}) }),
        // Extrude profiles and extent.
        ("unknown profiles selector", Mutation::Replace { path: "/features/1/profiles", value: json!("some") }),
        ("unknown field in distance extent", Mutation::AddField { path: "/features/1/extent", field: "bogus", value: json!(1) }),
        ("unknown extent variant", Mutation::Replace { path: "/features/1/extent", value: json!({"chamfer": "1 mm"}) }),
        ("unknown op", Mutation::Replace { path: "/features/1/op", value: json!("subtract") }),
        // Draft.
        ("unknown field in draft", Mutation::AddField { path: "/features/3", field: "bogus", value: json!(true) }),
        ("unknown draft mode", Mutation::Replace { path: "/features/3/mode", value: json!("some_walls") }),
        ("unknown neutral plane", Mutation::Replace { path: "/features/3/neutral", value: json!("ZW") }),
        // Shell.
        ("unknown field in shell", Mutation::AddField { path: "/features/2", field: "bogus", value: json!(true) }),
        ("unknown shell side", Mutation::Replace { path: "/features/2/side", value: json!("centre") }),
        // Pattern.
        ("unknown field in linear pattern", Mutation::AddField { path: "/features/6/linear", field: "bogus", value: json!(1) }),
        ("bad linear axis", Mutation::Replace { path: "/features/6/linear/dir1", value: json!("W") }),
        ("unknown field in circular pattern", Mutation::AddField { path: "/features/15/circular", field: "bogus", value: json!(1) }),
        ("bad circular equal type", Mutation::Replace { path: "/features/15/circular/equal", value: json!("yes") }),
        // Fillet and snap.
        ("unknown field in fillet", Mutation::AddField { path: "/features/13", field: "bogus", value: json!(true) }),
        ("unknown field in snap", Mutation::AddField { path: "/features/14", field: "bogus", value: json!(true) }),
        ("missing required snap field", Mutation::RemoveField { path: "/features/14", field: "new_body" }),
        // Constraints must be objects.
        ("string constraint", Mutation::AddField { path: "/features/0", field: "constraints", value: json!(["coincident"]) }),
    ];

    for (name, mutation) in &mutations {
        let mut value = fixture_value();
        apply_mutation(&mut value, mutation);
        let result: Result<FeatureTree, _> = serde_json::from_value(value);
        assert!(result.is_err(), "mutation `{name}` must be rejected");
    }
}

/// Every feature kind and every variant the lid fixture does not use.
fn variants_value() -> Value {
    json!({
        "schema": "ftree-tree/1",
        "units": { "length": "in", "angle": "rad" },
        "part": { "name": "variants", "material": "PLA", "pull": [1, 0, 0] },
        "params": [
            { "name": "A", "expr": "1 in", "kind": "length", "comment": "c" },
            { "name": "B", "expr": "45 rad", "kind": "angle" },
            { "name": "C", "expr": "3", "kind": "count" },
            { "name": "D", "expr": "2", "kind": "ratio" }
        ],
        "features": [
            { "id": "F1", "kind": "sketch", "plane": "XZ", "entities": [
                { "arc": { "c": ["0", "0"], "p0": ["1", "0"], "p1": ["0", "1"], "ccw": true } },
                { "point": { "p": ["2", "2"] } },
                { "circle": { "c": ["3", "3"], "r": "4" }, "construction": true },
                { "line": { "p0": ["0", "0"], "p1": ["1", "1"] }, "construction": true }
            ], "constraints": [
                { "kind": "coincident", "a": 0, "b": 1 },
                { "horizontal": { "entity": 0 } }
            ] },
            { "id": "F2", "kind": "sketch", "plane": { "face": { "name": "F1:f", "hint": { "point": [0, 0, 0], "normal": [0, 0, 1], "tangent": [1, 0, 0], "surface": "cylinder", "feature": "F1", "pick": ["A-A", "0", "0 mm"] } }, "offset": "1 mm" }, "entities": [] },
            { "id": "F3", "kind": "extrude", "name": "Sym", "suppressed": true, "parent": "F1", "sketch": "F1", "profiles": [0, 1], "op": "intersect", "extent": { "symmetric": "10 mm" }, "taper": "2 deg" },
            { "id": "F4", "kind": "extrude", "sketch": "F1", "profiles": "all", "op": "new", "extent": { "two_sides": ["5", "7"] } },
            { "id": "F5", "kind": "extrude", "sketch": "F1", "profiles": "all", "op": "join", "extent": "through_all", "flip": true, "intent": "boss" },
            { "id": "F6", "kind": "extrude", "sketch": "F1", "profiles": "all", "op": "cut", "extent": { "to_face": { "name": "F5:top", "hint": { "point": [0, 0, 5], "surface": "cone" } } } },
            { "id": "F7", "kind": "revolve", "sketch": "F1", "profiles": [2], "axis": "Y", "angle": "180 deg", "op": "new" },
            { "id": "F8", "kind": "revolve", "sketch": "F1", "profiles": "all", "axis": { "sketch": "F1", "entity": 0 }, "angle": "360 deg", "op": "join" },
            { "id": "F9", "kind": "revolve", "sketch": "F1", "profiles": "all", "axis": { "name": "F1:f", "hint": { "point": [1, 0, 0], "surface": "sphere" } }, "angle": "360 deg", "op": "cut" },
            { "id": "F10", "kind": "draft", "mode": "faces", "faces": [{ "name": "F3:f", "hint": { "point": [1, 0, 0], "surface": "torus" } }], "neutral": { "name": "F3:top", "hint": { "point": [0, 0, 5], "surface": "bspline" } }, "pull": [0, 0, 1], "angle": "1 deg" },
            { "id": "F11", "kind": "shell", "remove": [{ "name": "F3:f", "hint": { "point": [1, 0, 0], "surface": "circle" } }], "thickness": "2 mm", "side": "outside" },
            { "id": "F12", "kind": "shell", "remove": [], "thickness": "2 mm", "side": "both" },
            { "id": "F13", "kind": "fillet", "edges": [{ "name": "F3:top|F3:f", "hint": { "point": [1, 0, 5], "surface": "line" } }], "radius": "1 mm" },
            { "id": "F15", "kind": "pattern", "seeds": ["F3"], "linear": { "dir1": "X", "n1": "2", "d1": "10", "dir2": { "sketch": "F1", "entity": 1 }, "n2": "3", "d2": "5" }, "skip": [1, 2] },
            { "id": "F16", "kind": "pattern", "seeds": ["F3"], "circular": { "axis": { "name": "F1:f", "hint": { "point": [0, 0, 0] } }, "n": "4", "angle": "360 deg", "equal": true } },
            { "id": "F17", "kind": "snap", "name": "Latch", "parent": "F3", "at": { "name": "F3:f", "hint": { "point": [1, 0, 0] } }, "direction": [0, 1, 0], "hook": [0, 0, -1], "length": "8 mm", "thickness": "1 mm", "width": "4 mm", "catch_depth": "1 mm", "catch_length": "2 mm", "base_height": "3 mm", "new_body": true, "body": "Body1" },
            { "id": "F18", "kind": "sketch", "plane": { "std": "YZ", "offset": "-A/2" }, "entities": [] }
        ]
    })
}

#[test]
fn variants_not_in_fixture_round_trip_to_the_same_json_value() {
    let original = variants_value();
    let tree: FeatureTree = serde_json::from_value(original.clone()).expect("parse variants document");
    assert_eq!(tree.features.len(), 17);
    let roundtripped = serde_json::to_value(&tree).expect("serialize variants tree");
    assert_eq!(roundtripped, original);
}

#[test]
fn offset_plane_accepts_each_standard_plane_and_rejects_bad_shapes() {
    let with_plane = |plane: Value| {
        let mut value = fixture_value();
        value["features"][0]["plane"] = plane;
        value
    };
    for std in ["XY", "XZ", "YZ"] {
        let original = with_plane(json!({ "std": std, "offset": "-L/2" }));
        let tree: FeatureTree = serde_json::from_value(original.clone()).expect("parse offset plane");
        assert_eq!(serde_json::to_value(&tree).expect("serialize offset plane"), original);
    }
    for (name, plane) in [
        ("unknown std", json!({ "std": "ZX", "offset": "1 mm" })),
        ("missing offset", json!({ "std": "XY" })),
        ("numeric offset", json!({ "std": "XY", "offset": 1 })),
        ("std and face together", json!({ "std": "XY", "offset": "1", "face": { "name": "F1:f", "hint": { "point": [0, 0, 0] } } })),
    ] {
        let result: Result<FeatureTree, _> = serde_json::from_value(with_plane(plane));
        assert!(result.is_err(), "{name} must be rejected");
    }
}

#[test]
fn hint_pick_is_optional_and_holds_three_expressions() {
    let with_pick = |pick: Value| {
        let mut value = fixture_value();
        value["features"][2]["remove"][0]["hint"]["pick"] = pick;
        value
    };
    let mut original = with_pick(json!(["0", "-W/2+t", "H"]));
    original["features"][2]["remove"][0]["hint"]["point"] = json!([0, -73, 20]);
    let tree: FeatureTree = serde_json::from_value(original.clone()).expect("parse hint pick");
    assert_eq!(serde_json::to_value(&tree).expect("serialize hint pick"), original);
    for (name, pick) in [("two items", json!(["0", "0"])), ("four items", json!(["0", "0", "0", "0"])), ("numbers", json!([0, 0, 0]))] {
        let result: Result<FeatureTree, _> = serde_json::from_value(with_pick(pick));
        assert!(result.is_err(), "pick with {name} must be rejected");
    }
}

fn load_error(value: Value) -> String {
    serde_json::from_value::<FeatureTree>(value).expect_err("the tree must not load").to_string()
}

#[test]
fn a_bad_plane_names_the_plane_and_the_wrong_field() {
    let hint = json!({ "name": "F1:f", "hint": { "point": [0, 0, 0], "surface": "hyperbola" } });
    for (plane, words) in [
        (json!("ZX"), ["plane", "ZX"]),
        (json!({ "std": "ZX", "offset": "1 mm" }), ["plane: field `std`", "ZX"]),
        (json!({ "std": "XY", "offset": 1 }), ["plane: field `offset`", "string"]),
        (json!({ "std": "XY" }), ["plane `{std: XY}`", "missing field `offset`"]),
        (json!({ "face": hint, "offset": "0" }), ["plane: field `face`", "hyperbola"]),
        (json!({ "std": "XY", "offset": "1", "flip": true }), ["plane", "unknown field `flip`"]),
        (json!({ "offset": "1" }), ["plane", "missing field `std` or `face`"]),
    ] {
        let mut value = fixture_value();
        value["features"][0]["plane"] = plane;
        let error = load_error(value);
        for word in words {
            assert!(error.contains(word), "error must hold `{word}`: {error}");
        }
    }
}

#[test]
fn load_refuses_an_offset_that_is_no_length_expression() {
    for offset in ["nope", "", "  ", "1 +", "1 deg", "floor(1)"] {
        for plane in [json!({ "std": "XY", "offset": offset }), {
            let mut face = fixture_value()["features"][4]["plane"].clone();
            face["offset"] = json!(offset);
            face
        }] {
            let mut value = fixture_value();
            value["features"][0]["plane"] = plane;
            let error = load_error(value);
            assert!(error.contains("F1") && error.contains("`offset`"), "offset `{offset}`: {error}");
        }
    }
}

#[test]
fn load_refuses_a_pick_that_is_not_the_hint_point() {
    // F15 `at` has its point at [0, -73, 10].
    let with_pick = |pick: [&str; 3]| {
        let mut value = fixture_value();
        value["features"][14]["at"]["hint"]["pick"] = json!(pick);
        value
    };
    serde_json::from_value::<FeatureTree>(with_pick(["0.005 mm", "-W/2+t", "H/2"])).expect("a pick within 0.01 mm loads");
    for pick in [["999", "0", "0"], ["0.02 mm", "-W/2+t", "H/2"], ["0", "nope", "10"], ["0", "", "10"]] {
        let error = load_error(with_pick(pick));
        assert!(error.contains("F15") && error.contains("`pick`"), "pick {pick:?}: {error}");
    }
}

/// The frame of a face plane (spec section 2): u is +X (or +Y) projected on the plane, v = normal x u.
fn face_frame(normal: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let [nx, ny, nz] = normal;
    let seed = if ny == 0.0 && nz == 0.0 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let along = seed[0] * nx + seed[1] * ny + seed[2] * nz;
    let raw = [seed[0] - along * nx, seed[1] - along * ny, seed[2] - along * nz];
    let size = raw.iter().map(|c| c * c).sum::<f64>().sqrt();
    let u = [raw[0] / size, raw[1] / size, raw[2] / size];
    let v = [ny * u[2] - nz * u[1], nz * u[0] - nx * u[2], nx * u[1] - ny * u[0]];
    (u, v)
}

#[test]
fn lid_bosses_stand_on_the_lid_in_the_model_frame() {
    let tree: FeatureTree = serde_json::from_value(fixture_value()).expect("parse lid fixture");
    let values = ftree::evaluate_params(&tree).expect("lid parameters evaluate");
    let length = |text: &str| ftree::evaluate_expr(&tree, &values, text, ParamKind::Length).expect("length").v;

    // The bosses (F5 to F7) and the boss bores (F8 to F10).
    for (sketch_id, extrude_id) in [("F5", "F6"), ("F8", "F9")] {
        let sketch = tree.features.iter().find(|f| f.id.as_str() == sketch_id).expect("sketch");
        let Params::Sketch(sketch) = &sketch.params else { panic!("{sketch_id} is a sketch") };
        let Plane::Face(plane) = &sketch.plane else { panic!("{sketch_id} is on a face") };
        let normal = plane.face.hint.normal.clone().expect("face normal").map(|n| n.as_f64().expect("number"));
        let (u, v) = face_frame(normal);

        let (step, count) = tree
            .features
            .iter()
            .find_map(|f| match &f.params {
                Params::Pattern(p) if p.seeds.iter().any(|seed| seed.as_str() == extrude_id) => {
                    let linear = p.linear.as_ref().expect("linear pattern");
                    assert_eq!(linear.dir1, Axis::Standard(StandardAxis::Y));
                    Some((length(&linear.d1), linear.n1.parse::<u32>().expect("count")))
                }
                _ => None,
            })
            .expect("pattern of the extrude");

        let mut centres = Vec::new();
        for entity in &sketch.entities {
            let Entity::Circle(entity) = entity else { panic!("{sketch_id} holds circles") };
            let [cu, cv] = entity.circle.c.each_ref().map(|text| length(text));
            for index in 0..count {
                // The model origin projected on the plane adds nothing to x or y on a Z face.
                let x = u[0] * cu + v[0] * cv;
                let y = u[1] * cu + v[1] * cv + f64::from(index) * step;
                centres.push((x.round() as i64, y.round() as i64));
            }
        }
        centres.sort_unstable();
        // L = 200, W = 150, each boss 15 mm in from two sides.
        assert_eq!(centres, [(-85, -60), (-85, 60), (85, -60), (85, 60)], "{sketch_id}");
    }
}

fn collect_object_paths(value: &Value, path: &str, in_constraints: bool, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if !in_constraints {
                out.push(path.to_owned());
            }
            for (key, child) in map {
                let escaped = key.replace('~', "~0").replace('/', "~1");
                collect_object_paths(child, &format!("{path}/{escaped}"), in_constraints || key == "constraints", out);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_object_paths(item, &format!("{path}/{index}"), in_constraints, out);
            }
        }
        _ => {}
    }
}

#[test]
fn every_object_rejects_unknown_fields_and_null_values() {
    for (name, original) in [("lid fixture", fixture_value()), ("variants", variants_value())] {
        let mut paths = Vec::new();
        collect_object_paths(&original, "", false, &mut paths);
        assert!(paths.len() > 20, "{name}: walker found too few objects ({})", paths.len());

        for path in &paths {
            let mut value = original.clone();
            value
                .pointer_mut(path)
                .expect("walker path exists")
                .as_object_mut()
                .expect("walker path is an object")
                .insert("__bogus__".to_owned(), json!(1));
            let result: Result<FeatureTree, _> = serde_json::from_value(value);
            assert!(result.is_err(), "{name}: unknown field accepted at /{path}");

            let keys: Vec<String> =
                original.pointer(path).expect("walker path exists").as_object().expect("walker path is an object").keys().cloned().collect();
            for key in keys {
                let mut value = original.clone();
                value
                    .pointer_mut(path)
                    .expect("walker path exists")
                    .as_object_mut()
                    .expect("walker path is an object")
                    .insert(key.clone(), Value::Null);
                let result: Result<FeatureTree, _> = serde_json::from_value(value);
                assert!(result.is_err(), "{name}: null accepted for `{key}` at /{path}");
            }
        }
    }
}

#[test]
fn json_schema_file_agrees_with_rust_types() {
    let generated = ftree::json_schema();
    if std::env::var("FTREE_BLESS").as_deref() == Ok("1") {
        let mut text = serde_json::to_string_pretty(&generated).expect("format JSON Schema");
        text.push('\n');
        std::fs::write(SCHEMA_FILE, text).expect("write JSON Schema file");
    }
    let text = std::fs::read_to_string(SCHEMA_FILE).expect("read JSON Schema file");
    let from_file: Value = serde_json::from_str(&text).expect("parse JSON Schema file");
    assert_eq!(from_file, generated, "schema file differs from ftree::json_schema(); run with FTREE_BLESS=1 to regenerate it");
}

fn assert_schema_is_strict(value: &Value, path: &str) {
    match value {
        Value::Object(map) => {
            assert!(!map.contains_key("format"), "schema at {path} has a `format` keyword");
            if let Some(kind) = map.get("type") {
                match kind {
                    Value::String(text) => assert_ne!(text, "null", "schema at {path} allows null"),
                    Value::Array(items) => {
                        for item in items {
                            assert_ne!(item.as_str(), Some("null"), "schema at {path} allows null");
                        }
                    }
                    _ => {}
                }
            }
            for (key, child) in map {
                assert_schema_is_strict(child, &format!("{path}/{key}"));
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                assert_schema_is_strict(item, &format!("{path}/{index}"));
            }
        }
        _ => {}
    }
}

#[test]
fn json_schema_has_no_null_types_or_formats() {
    let schema = ftree::json_schema();
    assert_schema_is_strict(&schema, "");
    let text = serde_json::to_string(&schema).expect("serialize JSON Schema");
    assert!(text.contains("\"maximum\":4294967295"), "schema must cap uint32 fields at u32::MAX");
    assert!(text.contains("18446744073709551615"), "schema must state the u64 feature id limit");
}
