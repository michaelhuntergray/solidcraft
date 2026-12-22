//! FT-5: the lid tree becomes a Solidcraft command script, and the script rebuilds.

use ftree::{FeatureTree, RebuildError};
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../../../fixtures/lid.tree.json");
const RANGE: &str = include_str!("../../../fixtures/lid.measure.json");
const GOLDEN: &str = include_str!("golden/lid.solidcraft.json");

fn lid_value() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture is JSON")
}

fn tree(value: Value) -> FeatureTree {
    serde_json::from_value(value).expect("test tree parses")
}

fn lid() -> FeatureTree {
    tree(lid_value())
}

/// The lid with one parameter's expression replaced.
fn lid_with(param: &str, expr: &str) -> FeatureTree {
    let mut value = lid_value();
    let found = value["params"].as_array_mut().expect("params").iter_mut().find(|p| p["name"] == param).expect("param");
    found["expr"] = json!(expr);
    tree(value)
}

/// The lid without the named features.
fn lid_without(ids: &[&str]) -> Value {
    let mut value = lid_value();
    value["features"].as_array_mut().expect("features").retain(|f| !ids.iter().any(|id| f["id"] == *id));
    value
}

/// The largest part of the lid that rebuilds as one body: no snaps (see the report for T-4358).
fn shell_lid() -> Value {
    lid_without(&["F15", "F16", "F17", "F18"])
}

/// The lid without the two snap patterns, which Solidcraft cannot make.
fn unpatterned_lid() -> FeatureTree {
    tree(lid_without(&["F16", "F18"]))
}

fn set_param(mut value: Value, name: &str, expr: &str) -> Value {
    let found = value["params"].as_array_mut().expect("params").iter_mut().find(|p| p["name"] == name).expect("param");
    found["expr"] = json!(expr);
    value
}

/// The body count, the volume in mm3 and the box edge lengths in mm.
fn measure(value: Value) -> (u64, f64, [f64; 3]) {
    let mut model = tree(value).rebuild().expect("the tree rebuilds");
    let got = model.measure().expect("the model measures");
    let bodies = got["body_count"].as_u64().expect("body count");
    let volume = got["total"]["volume_mm3"].as_f64().expect("volume");
    let bbox = &got["bodies"][0]["bbox"];
    let size = [0, 1, 2].map(|i| bbox["max"][i].as_f64().expect("max") - bbox["min"][i].as_f64().expect("min"));
    (bodies, volume, size)
}

fn error_of(value: Value) -> RebuildError {
    match tree(value).rebuild() {
        Ok(_) => panic!("the rebuild must fail"),
        Err(error) => error,
    }
}

#[test]
fn lid_without_snaps_rebuilds_to_one_body_inside_the_fixture_range() {
    let range: Value = serde_json::from_str(RANGE).expect("range is JSON");
    let (bodies, volume, size) = measure(shell_lid());
    assert_eq!(Some(bodies), range["bodies"].as_u64());
    let inside = |value: f64, limits: &Value, at: Option<usize>| {
        let pick = |key: &str| match at {
            Some(i) => limits[key][i].as_f64().expect("limit"),
            None => limits[key].as_f64().expect("limit"),
        };
        assert!(value >= pick("min") && value <= pick("max"), "{value} is outside {limits}");
    };
    inside(volume, &range["volume_mm3"], None);
    for (i, edge) in size.into_iter().enumerate() {
        inside(edge, &range["bbox_mm"], Some(i));
    }
}

#[test]
fn lid_script_matches_the_golden_commands() {
    let script = unpatterned_lid().to_solidcraft_script().expect("translates");
    assert_eq!(script, GOLDEN, "the lid script drifted from tests/golden/lid.solidcraft.json");
}

#[test]
fn same_tree_gives_the_same_script_bytes() {
    let first = unpatterned_lid().to_solidcraft_script().expect("translates");
    let second = unpatterned_lid().to_solidcraft_script().expect("translates");
    assert_eq!(first.as_bytes(), second.as_bytes());
}

#[test]
fn a_taller_rib_gives_more_volume() {
    let (_, low, _) = measure(shell_lid());
    let (_, high, _) = measure(set_param(shell_lid(), "rib_height", "9 mm"));
    // Two ribs, each 2 mm wide and 100 mm long, grow by 3 mm.
    assert!((high - low - 1200.0).abs() < 1.0, "rib_height 9 mm gives {high}, 6 mm gives {low}");
}

#[test]
fn a_suppressed_feature_is_not_in_the_model() {
    let mut value = shell_lid();
    let found = value["features"].as_array_mut().expect("features").iter_mut().find(|f| f["id"] == "F13").expect("F13");
    found["suppressed"] = json!(true);
    let (_, without, _) = measure(value);
    let (_, with, _) = measure(shell_lid());
    assert!((with - without - 1200.0).abs() < 1.0, "with the rib copy {with}, without it {without}");
}

#[test]
fn the_snap_patterns_are_refused_by_name() {
    let error = lid().to_solidcraft_script().expect_err("Solidcraft cannot pattern a snap fit");
    assert_eq!(error.feature(), Some("F16"), "{error}");
    assert!(error.to_string().contains("snap"), "{error}");
}

#[test]
fn a_snap_that_does_not_fuse_names_the_feature() {
    let error = error_of(lid_without(&["F16", "F17", "F18"]));
    assert_eq!(error.feature(), Some("F15"), "{error}");
}

#[test]
fn a_snap_on_an_upright_wall_is_part_of_the_one_body() {
    let mut value = block(json!({ "distance": "10" }));
    value["features"].as_array_mut().expect("features").push(json!(
        { "id": "F3", "kind": "snap", "at": { "name": "F2:side:l1", "hint": { "point": [10, 0, 5] } },
          "direction": [0, -1, 0], "hook": [0, 0, -1], "length": "8", "thickness": "1.6", "width": "6",
          "catch_depth": "0.8", "catch_length": "1.5", "new_body": false }
    ));
    let (bodies, volume, size) = measure(value);
    assert!(bodies == 1 && volume > 4000.0 && (size[1] - 28.0).abs() < 0.001, "{bodies} bodies, {volume} mm3, {size:?}");
}

#[test]
fn an_untranslated_extent_names_the_feature() {
    let to_face = block(json!({ "to_face": { "name": "F0:top", "hint": { "point": [0, 0, 5] } } }));
    let error = tree(to_face).to_solidcraft_script().expect_err("to_face is not translated");
    assert_eq!(error.feature(), Some("F2"), "{error}");
    assert!(error.to_string().contains("to_face"), "{error}");
}

#[test]
fn a_failed_command_names_the_feature() {
    // A wall thicker than the lid is high leaves no room for a cavity.
    let error = error_of(set_param(shell_lid(), "t", "90 mm"));
    assert_eq!(error.feature(), Some("F3"), "{error}");
}

#[test]
fn a_tree_in_another_unit_gives_literals_with_a_header_line() {
    let mut value = shell_lid();
    value["units"]["length"] = json!("cm");
    let script: Value = serde_json::from_str(&tree(value).to_solidcraft_script().expect("translates")).expect("script is JSON");
    let header = script["header"].as_array().expect("header lines");
    assert!(header.contains(&json!("# ftree: literal for F2.distance")), "{header:?}");
}

/// A tree with one parameter-free XY rectangle sketch (F1) followed by `features`.
fn small_tree(min: [f64; 2], max: [f64; 2], features: Value) -> Value {
    let corner = |x: f64, y: f64| json!([format!("{x}"), format!("{y}")]);
    let line = |from: Value, to: Value| json!({ "line": { "p0": from, "p1": to } });
    let mut all = vec![json!({ "id": "F1", "kind": "sketch", "plane": "XY", "entities": [
        line(corner(min[0], min[1]), corner(max[0], min[1])),
        line(corner(max[0], min[1]), corner(max[0], max[1])),
        line(corner(max[0], max[1]), corner(min[0], max[1])),
        line(corner(min[0], max[1]), corner(min[0], min[1])),
    ] })];
    all.extend(features.as_array().expect("feature list").iter().cloned());
    json!({
        "schema": "ftree-tree/1",
        "units": { "length": "mm", "angle": "deg" },
        "part": { "name": "block", "material": "HDPE", "pull": [0, 0, 1] },
        "params": [],
        "features": all
    })
}

fn block(extent: Value) -> Value {
    small_tree([0.0, 0.0], [20.0, 20.0], json!([
        { "id": "F2", "kind": "extrude", "sketch": "F1", "profiles": "all", "op": "new", "extent": extent }
    ]))
}

#[test]
fn symmetric_and_two_sided_extrudes_span_both_sides() {
    for extent in [json!({ "symmetric": "10" }), json!({ "two_sides": ["4", "6"] })] {
        let (_, volume, size) = measure(block(extent.clone()));
        assert!((volume - 4000.0).abs() < 0.1 && (size[2] - 10.0).abs() < 0.001, "{extent}: {volume}, {size:?}");
    }
}

#[test]
fn a_revolve_about_a_world_axis_makes_a_ring() {
    let ring = small_tree([10.0, 0.0], [20.0, 5.0], json!([
        { "id": "F2", "kind": "revolve", "sketch": "F1", "profiles": "all", "axis": "Y", "op": "new" }
    ]));
    let (bodies, volume, _) = measure(ring);
    let want = std::f64::consts::PI * (400.0 - 100.0) * 5.0;
    assert!(bodies == 1 && (volume - want).abs() < 1.0, "{bodies} bodies, {volume} mm3, want {want}");
}

#[test]
fn a_face_draft_tapers_one_wall() {
    let mut value = block(json!({ "distance": "10" }));
    value["features"].as_array_mut().expect("features").push(json!(
        { "id": "F3", "kind": "draft", "mode": "faces", "neutral": "XY", "pull": [0, 0, 1], "angle": "5",
          "faces": [{ "name": "F2:side:l1", "hint": { "point": [10, 0, 5] } }] }
    ));
    let (_, volume, _) = measure(value);
    let wedge = 0.5 * 10.0 * 10.0 * 5.0_f64.to_radians().tan() * 20.0;
    assert!(((volume - 4000.0).abs() - wedge).abs() < 0.1, "{volume} mm3, the wedge is {wedge} mm3");
}
