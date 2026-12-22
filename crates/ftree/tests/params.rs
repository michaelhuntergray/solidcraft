use ftree::{FeatureTree, ParamKind};
use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lid.tree.json");

fn tree_from(units: Value, params: Value) -> FeatureTree {
    serde_json::from_value(json!({
        "schema": "ftree-tree/1",
        "units": units,
        "part": { "name": "test", "material": "HDPE", "pull": [0, 0, 1] },
        "params": params,
        "features": []
    }))
    .expect("test tree must parse")
}

fn default_tree(params: Value) -> FeatureTree {
    tree_from(json!({ "length": "mm", "angle": "deg" }), params)
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0)
}

#[test]
fn length_uses_tree_default_unit_and_each_permitted_unit() {
    for (unit, scale) in [("mm", 1.0), ("cm", 10.0), ("m", 1000.0), ("in", 25.4)] {
        let tree = tree_from(
            json!({ "length": unit, "angle": "deg" }),
            json!([
                { "name": "L", "expr": "2.5", "kind": "length" }
            ]),
        );
        let values = ftree::evaluate_params(&tree).expect("bare length evaluates");
        let got = values.get("L").expect("L exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
        assert!(close(got, 2.5 * scale), "default unit {unit}: expected {}, got {got}", 2.5 * scale);
    }

    let tree = default_tree(json!([
        { "name": "L_mm", "expr": "7 mm", "kind": "length" },
        { "name": "L_cm", "expr": "7 cm", "kind": "length" },
        { "name": "L_m", "expr": "7 m", "kind": "length" },
        { "name": "L_in", "expr": "7 in", "kind": "length" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("explicit lengths evaluate");
    for (name, mm) in [("L_mm", 7.0), ("L_cm", 70.0), ("L_m", 7000.0), ("L_in", 177.8)] {
        let got = values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
        assert!(close(got, mm), "{name}: expected {mm} mm, got {got}");
    }
}

#[test]
fn angle_uses_tree_default_unit_and_each_permitted_unit() {
    for (unit, rad) in [("deg", 30.0_f64.to_radians()), ("rad", 30.0)] {
        let tree = tree_from(
            json!({ "length": "mm", "angle": unit }),
            json!([
                { "name": "A", "expr": "30", "kind": "angle" }
            ]),
        );
        let values = ftree::evaluate_params(&tree).expect("bare angle evaluates");
        let got = values.get("A").expect("A exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
        assert!(close(got, rad), "default unit {unit}: expected {rad} rad, got {got}");
    }

    let tree = default_tree(json!([
        { "name": "A_deg", "expr": "30 deg", "kind": "angle" },
        { "name": "A_rad", "expr": "0.5 rad", "kind": "angle" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("explicit angles evaluate");
    let deg = values.get("A_deg").expect("A_deg exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
    assert!(close(deg, 30.0_f64.to_radians()), "30 deg: got {deg} rad");
    let rad = values.get("A_rad").expect("A_rad exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
    assert!(close(rad, 0.5), "0.5 rad: got {rad} rad");
}

#[test]
fn count_and_ratio_are_unitless() {
    let tree = default_tree(json!([
        { "name": "L", "expr": "10 mm", "kind": "length" },
        { "name": "N", "expr": "3", "kind": "count" },
        { "name": "N_from_lengths", "expr": "L / (2 mm)", "kind": "count" },
        { "name": "R", "expr": "0.25", "kind": "ratio" },
        { "name": "R_from_units", "expr": "1 in / 1 mm", "kind": "ratio" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("counts and ratios evaluate");
    let unitless = |name: &str| values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Unitless).expect("unitless value");
    assert!(close(unitless("N"), 3.0), "N");
    assert!(close(unitless("N_from_lengths"), 5.0), "N_from_lengths");
    assert!(close(unitless("R"), 0.25), "R");
    assert!(close(unitless("R_from_units"), 25.4), "R_from_units");

    let bad = default_tree(json!([
        { "name": "R", "expr": "2 mm", "kind": "ratio" }
    ]));
    let err = ftree::evaluate_params(&bad).expect_err("ratio with a unit must fail").to_string();
    assert!(err.contains("R"), "error must name the ratio param: {err}");
}

#[test]
fn feature_field_can_name_a_parameter_or_be_a_literal() {
    let text = std::fs::read_to_string(FIXTURE).expect("read lid fixture");
    let tree: FeatureTree = serde_json::from_str(&text).expect("parse lid fixture");
    let values = ftree::evaluate_params(&tree).expect("lid parameters evaluate");

    let ftree::Params::Extrude(extrude) = &tree.features[1].params else {
        panic!("F2 is extrude");
    };
    let ftree::Extent::Distance(distance) = &extrude.extent else {
        panic!("F2 extent is distance");
    };
    assert_eq!(distance.distance, "H");
    let got = ftree::evaluate_expr(&tree, &values, &distance.distance, ParamKind::Length)
        .expect("feature field evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(got, 20.0), "F2 distance H: expected 20 mm, got {got}");

    let literal = ftree::evaluate_expr(&tree, &values, "15 mm", ParamKind::Length)
        .expect("literal feature field evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(literal, 15.0), "literal: got {literal}");

    let defaulted = tree_from(json!({ "length": "in", "angle": "rad" }), json!([]));
    let bare = ftree::evaluate_expr(&defaulted, &ftree::evaluate_params(&defaulted).expect("empty params"), "2", ParamKind::Length)
        .expect("bare feature field evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(bare, 50.8), "bare 2 in default unit: got {bare} mm");
}

#[test]
fn duplicate_reserved_and_bad_names_are_errors() {
    let duplicate = default_tree(json!([
        { "name": "a", "expr": "1 mm", "kind": "length" },
        { "name": "a", "expr": "2 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&duplicate).expect_err("duplicate name must fail").to_string();
    assert!(err.contains("a") && err.contains("duplicate"), "duplicate error: {err}");

    for name in ["pi", "e", "PI", "mm", "sin"] {
        let tree = default_tree(json!([
            { "name": name, "expr": "1 mm", "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("reserved name must fail").to_string();
        assert!(err.contains(name) && err.contains("reserved"), "reserved name `{name}`: {err}");
    }

    for name in ["1L", "L-1", "L m", "Lé", ""] {
        let tree = default_tree(json!([
            { "name": name, "expr": "1 mm", "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("bad name must fail").to_string();
        assert!(err.contains("name"), "bad name `{name}`: {err}");
    }
}

#[test]
fn a_parameter_may_name_only_earlier_parameters() {
    let tree = default_tree(json!([
        { "name": "a", "expr": "b", "kind": "length" },
        { "name": "b", "expr": "1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("later reference must fail").to_string();
    assert!(err.contains("a") && err.contains("b") && err.contains("later"), "later reference error: {err}");

    let unknown = default_tree(json!([
        { "name": "a", "expr": "nope + 1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&unknown).expect_err("unknown reference must fail").to_string();
    assert!(err.contains("a") && err.contains("nope"), "unknown reference error: {err}");
}

#[test]
fn a_cycle_is_an_error() {
    let tree = default_tree(json!([
        { "name": "a", "expr": "b", "kind": "length" },
        { "name": "b", "expr": "a", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("cycle must fail").to_string();
    assert!(err.contains("cycle") && err.contains("a") && err.contains("b"), "cycle error: {err}");

    let self_cycle = default_tree(json!([
        { "name": "a", "expr": "a + 1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&self_cycle).expect_err("self cycle must fail").to_string();
    assert!(err.contains("cycle") && err.contains("a"), "self cycle error: {err}");
}

#[test]
fn portable_grammar_rejects_violations_naming_the_parameter() {
    let cases = [("p", "atan2(1 mm, 1 mm)", "atan2"), ("c", "if(1, 2 mm, 3 mm)", "if"), ("pct", "5 mm % 2 mm", "%"), ("u", "1 ft", "ft")];
    for (name, expr, outside) in cases {
        let tree = default_tree(json!([
            { "name": name, "expr": expr, "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("non-portable expression must fail").to_string();
        assert!(err.contains(name), "error for `{expr}` must name {name}: {err}");
        assert!(err.contains(outside), "error for `{expr}` must name `{outside}`: {err}");
    }
}

#[test]
fn portable_functions_evaluate() {
    let tree = default_tree(json!([
        { "name": "a", "expr": "sqrt(16 mm^2)", "kind": "length" },
        { "name": "b", "expr": "abs(-2 mm)", "kind": "length" },
        { "name": "c", "expr": "min(1 mm, 2 mm)", "kind": "length" },
        { "name": "d", "expr": "max(1 mm, 2 mm)", "kind": "length" },
        { "name": "t", "expr": "tan(45 deg)", "kind": "ratio" },
        { "name": "s", "expr": "sin(90 deg)", "kind": "ratio" },
        { "name": "co", "expr": "cos(0 deg)", "kind": "ratio" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("portable functions evaluate");
    for (name, mm) in [("a", 4.0), ("b", 2.0), ("c", 1.0), ("d", 2.0)] {
        let got = values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
        assert!(close(got, mm), "{name}: expected {mm}, got {got}");
    }
    for (name, value) in [("t", 1.0), ("s", 1.0), ("co", 1.0)] {
        let got = values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Unitless).expect("unitless");
        assert!(close(got, value), "{name}: expected {value}, got {got}");
    }
}

#[test]
fn a_non_integer_count_is_an_error() {
    for expr in ["2.5", "7 / 2", "2 mm"] {
        let tree = default_tree(json!([
            { "name": "n", "expr": expr, "kind": "count" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("non-integer count must fail").to_string();
        assert!(err.contains("n"), "count error for `{expr}` must name n: {err}");
    }
}

#[test]
fn lid_fixture_parameters_evaluate_to_hand_worked_values() {
    let text = std::fs::read_to_string(FIXTURE).expect("read lid fixture");
    let tree: FeatureTree = serde_json::from_str(&text).expect("parse lid fixture");
    let values = ftree::evaluate_params(&tree).expect("lid parameters evaluate");
    assert_eq!(values.len(), 16);

    // Worked out by hand from fixtures/lid.tree.json: every parameter is a literal.
    let lengths = [
        ("L", 200.0),
        ("W", 150.0),
        ("H", 20.0),
        ("t", 2.0),
        ("inner_radius", 1.0),
        ("snap_length", 14.0),
        ("snap_thickness", 1.6),
        ("snap_width", 8.0),
        ("snap_undercut", 1.2),
        ("boss_outer_radius", 4.0),
        ("boss_inner_radius", 2.0),
        ("boss_height", 8.0),
        ("rib_width", 2.0),
        ("rib_height", 6.0),
        ("catch_length", 2.0),
    ];
    for (name, mm) in lengths {
        let got = values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
        assert!(close(got, mm), "{name}: expected {mm} mm, got {got}");
    }

    let draft = values.get("draft_angle").expect("draft_angle exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
    assert!(close(draft, 1.0_f64.to_radians()), "draft_angle: expected 1 deg, got {draft} rad");
}
