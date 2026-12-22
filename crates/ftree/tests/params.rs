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
    assert!(err.contains("`R`"), "error must name the ratio param: {err}");
}

#[test]
fn bare_angle_uses_tree_angle_unit_in_every_slot_kind() {
    let tree = tree_from(
        json!({ "length": "mm", "angle": "rad" }),
        json!([
            { "name": "len", "expr": "10 mm * cos(0.5)", "kind": "length" },
            { "name": "ang", "expr": "1 rad * cos(0.5)", "kind": "angle" },
            { "name": "rat", "expr": "cos(0.5)", "kind": "ratio" }
        ]),
    );
    let values = ftree::evaluate_params(&tree).expect("rad-angle params evaluate");
    let c = 0.8775825618903728; // cos(0.5 rad)
    let len = values.get("len").expect("len exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
    assert!(close(len, 10.0 * c), "length slot bare trig argument must use rad: expected {}, got {len}", 10.0 * c);
    let ang = values.get("ang").expect("ang exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
    assert!(close(ang, c), "angle slot bare trig argument must use rad: expected {c}, got {ang}");
    let rat = values.get("rat").expect("rat exists").to_kind(solidcraft_doc::expr::Kind::Unitless).expect("unitless");
    assert!(close(rat, c), "ratio slot bare trig argument must use rad: expected {c}, got {rat}");

    let expr_len = ftree::evaluate_expr(&tree, &values, "10 mm * cos(0.5)", ParamKind::Length)
        .expect("length expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(expr_len, 10.0 * c), "evaluate_expr length slot: expected {}, got {expr_len}", 10.0 * c);
    let expr_ang = ftree::evaluate_expr(&tree, &values, "1 rad * cos(0.5)", ParamKind::Angle)
        .expect("angle expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Angle)
        .expect("angle");
    assert!(close(expr_ang, c), "evaluate_expr angle slot: expected {c}, got {expr_ang}");
    let expr_rat = ftree::evaluate_expr(&tree, &values, "cos(0.5)", ParamKind::Ratio)
        .expect("ratio expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Unitless)
        .expect("unitless");
    assert!(close(expr_rat, c), "evaluate_expr ratio slot: expected {c}, got {expr_rat}");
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
    assert!(err.contains("`a`") && err.contains("duplicate"), "duplicate error: {err}");

    for name in [
        "pi", "e", "PI", "mm", "cm", "m", "um", "in", "ft", "yd", "km", "mil", "nm", "deg", "rad", "g", "kg", "lb", "ml", "round", "sign", "mod",
        "exp", "log", "lt", "ge", "if", "sin",
    ] {
        let tree = default_tree(json!([
            { "name": name, "expr": "1 mm", "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("reserved name must fail").to_string();
        assert!(err.contains(&format!("`{name}`")) && err.contains("reserved"), "reserved name `{name}`: {err}");
    }

    for name in ["1L", "L-1", "L m", "Lé", "µm", ""] {
        let tree = default_tree(json!([
            { "name": name, "expr": "1 mm", "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("bad name must fail").to_string();
        assert!(err.contains(&format!("`{name}`")) && err.contains("not a valid name"), "bad name `{name}`: {err}");
    }
}

#[test]
fn a_parameter_may_name_only_earlier_parameters() {
    let tree = default_tree(json!([
        { "name": "a", "expr": "b", "kind": "length" },
        { "name": "b", "expr": "1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("later reference must fail").to_string();
    assert!(err.contains("`a`") && err.contains("`b`") && err.contains("later"), "later reference error: {err}");

    let unknown = default_tree(json!([
        { "name": "a", "expr": "nope + 1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&unknown).expect_err("unknown reference must fail").to_string();
    assert!(err.contains("`a`") && err.contains("`nope`"), "unknown reference error: {err}");
}

#[test]
fn a_cycle_is_an_error() {
    let tree = default_tree(json!([
        { "name": "a", "expr": "b", "kind": "length" },
        { "name": "b", "expr": "a", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("cycle must fail").to_string();
    assert!(err.contains("`a`") && err.contains("cycle a -> b -> a"), "cycle error: {err}");

    let self_cycle = default_tree(json!([
        { "name": "a", "expr": "a + 1 mm", "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&self_cycle).expect_err("self cycle must fail").to_string();
    assert!(err.contains("`a`") && err.contains("cycle a -> a"), "self cycle error: {err}");
}

#[test]
fn portable_grammar_rejects_violations_naming_the_parameter() {
    let cases = [
        ("p", "atan2(1 mm, 1 mm)", "atan2"),
        ("c", "if(1, 2 mm, 3 mm)", "if"),
        ("pct", "5 mm % 2 mm", "%"),
        ("u", "1 ft", "ft"),
        ("bare", "mm", "mm"),
        ("mul", "5 * mm", "mm"),
        ("arg", "min(mm, 1 mm)", "mm"),
    ];
    for (name, expr, outside) in cases {
        let tree = default_tree(json!([
            { "name": name, "expr": expr, "kind": "length" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("non-portable expression must fail").to_string();
        assert!(err.contains(&format!("`{name}`")), "error for `{expr}` must name {name}: {err}");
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
        assert!(err.contains("`n`"), "count error for `{expr}` must name n: {err}");
    }
}

#[test]
fn counts_are_rounded_bounded_and_non_negative() {
    let tree = default_tree(json!([
        { "name": "rounded", "expr": "0.29 * 100", "kind": "count" },
        { "name": "limit", "expr": "1000000", "kind": "count" },
        { "name": "zero", "expr": "0", "kind": "count" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("valid counts evaluate");
    let unitless = |name: &str| values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Unitless).expect("unitless value");
    assert_eq!(unitless("rounded"), 29.0, "0.29 * 100 stores the rounded count");
    assert_eq!(unitless("limit"), 1_000_000.0, "the upper bound is allowed");
    assert_eq!(unitless("zero"), 0.0, "zero is allowed");

    for (name, expr, reason) in [("neg", "-3", "negative"), ("big", "1000001", "1000000"), ("huge", "1e300", "1000000")] {
        let tree = default_tree(json!([
            { "name": name, "expr": expr, "kind": "count" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("invalid count must fail").to_string();
        assert!(err.contains(&format!("`{name}`")), "count error for `{expr}` must name `{name}`: {err}");
        assert!(err.contains(reason), "count error for `{expr}` must mention `{reason}`: {err}");
    }

    let empty = default_tree(json!([]));
    let values = ftree::evaluate_params(&empty).expect("empty params evaluate");
    let rounded = ftree::evaluate_expr(&empty, &values, "0.29 * 100", ParamKind::Count)
        .expect("evaluate_expr rounds a count")
        .to_kind(solidcraft_doc::expr::Kind::Unitless)
        .expect("unitless");
    assert_eq!(rounded, 29.0, "evaluate_expr stores the rounded count");
    for (expr, reason) in [("-3", "negative"), ("1000001", "1000000")] {
        let err = ftree::evaluate_expr(&empty, &values, expr, ParamKind::Count).expect_err("invalid count expression must fail").to_string();
        assert!(err.contains(expr) && err.contains(reason), "evaluate_expr count error for `{expr}`: {err}");
    }
}

#[test]
fn evaluate_expr_handles_all_slot_kinds_and_inch_rad_tree() {
    let tree = tree_from(
        json!({ "length": "in", "angle": "rad" }),
        json!([
            { "name": "w", "expr": "2", "kind": "length" },
            { "name": "a", "expr": "30", "kind": "angle" },
            { "name": "r", "expr": "0.25", "kind": "ratio" }
        ]),
    );
    let values = ftree::evaluate_params(&tree).expect("in/rad params evaluate");
    let w = values.get("w").expect("w exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
    assert!(close(w, 50.8), "bare 2 in: got {w} mm");
    let a = values.get("a").expect("a exists").to_kind(solidcraft_doc::expr::Kind::Angle).expect("angle");
    assert!(close(a, 30.0), "bare 30 rad: got {a} rad");

    let sum = ftree::evaluate_expr(&tree, &values, "w + 5", ParamKind::Length)
        .expect("length expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(sum, 177.8), "w + 5 in an inch tree: expected 177.8 mm, got {sum}");
    let angle_sum = ftree::evaluate_expr(&tree, &values, "a + 1", ParamKind::Angle)
        .expect("angle expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Angle)
        .expect("angle");
    assert!(close(angle_sum, 31.0), "a + 1 in a rad tree: expected 31 rad, got {angle_sum}");
    let ratio_ref = ftree::evaluate_expr(&tree, &values, "r", ParamKind::Ratio)
        .expect("ratio expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Unitless)
        .expect("unitless");
    assert!(close(ratio_ref, 0.25), "r: expected 0.25, got {ratio_ref}");

    let bare_length = ftree::evaluate_expr(&tree, &values, "2", ParamKind::Length)
        .expect("bare length expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(bare_length, 50.8), "bare length 2 in: got {bare_length} mm");
    let bare_angle = ftree::evaluate_expr(&tree, &values, "2", ParamKind::Angle)
        .expect("bare angle expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Angle)
        .expect("angle");
    assert!(close(bare_angle, 2.0), "bare angle 2 rad: got {bare_angle} rad");
    let bare_count = ftree::evaluate_expr(&tree, &values, "3", ParamKind::Count)
        .expect("bare count expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Unitless)
        .expect("unitless");
    assert_eq!(bare_count, 3.0, "bare count");
    let bare_ratio = ftree::evaluate_expr(&tree, &values, "0.5", ParamKind::Ratio)
        .expect("bare ratio expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Unitless)
        .expect("unitless");
    assert!(close(bare_ratio, 0.5), "bare ratio: got {bare_ratio}");
}

#[test]
fn a_bare_number_in_an_inch_tree_adds_in_inches() {
    let tree = tree_from(
        json!({ "length": "in", "angle": "deg" }),
        json!([
            { "name": "w", "expr": "2", "kind": "length" },
            { "name": "sum", "expr": "w + 5", "kind": "length" }
        ]),
    );
    let values = ftree::evaluate_params(&tree).expect("inch params evaluate");
    let sum = values.get("sum").expect("sum exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
    assert!(close(sum, 177.8), "w + 5 in an inch tree: expected 177.8 mm, got {sum}");
    let expr_sum = ftree::evaluate_expr(&tree, &values, "w + 5", ParamKind::Length)
        .expect("inch expression evaluates")
        .to_kind(solidcraft_doc::expr::Kind::Length)
        .expect("length");
    assert!(close(expr_sum, 177.8), "evaluate_expr w + 5 in an inch tree: got {expr_sum} mm");
}

#[test]
fn bad_expressions_are_errors_naming_the_parameter() {
    let cases =
        [("empty", "", "empty expression"), ("divzero", "1 / 0", "division by zero"), ("infinity", "0^-1", "finite"), ("nan", "(-1)^0.5", "finite")];
    for (name, expr, reason) in cases {
        let tree = default_tree(json!([
            { "name": name, "expr": expr, "kind": "ratio" }
        ]));
        let err = ftree::evaluate_params(&tree).expect_err("bad expression must fail").to_string();
        assert!(err.contains(&format!("`{name}`")), "bad expression error for `{expr}` must name `{name}`: {err}");
        assert!(err.contains(reason), "bad expression error for `{expr}` must mention `{reason}`: {err}");
    }

    let deep = format!("{}1 mm{}", "(".repeat(70), ")".repeat(70));
    let tree = default_tree(json!([
        { "name": "deep", "expr": deep, "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("deep expression must fail").to_string();
    assert!(err.contains("`deep`") && err.contains("nested too deeply"), "deep expression error: {err}");

    let mut long = String::from("1 mm");
    long.push_str(&" ".repeat(4100));
    let tree = default_tree(json!([
        { "name": "long", "expr": long, "kind": "length" }
    ]));
    let err = ftree::evaluate_params(&tree).expect_err("long expression must fail").to_string();
    assert!(err.contains("`long`") && err.contains("too long"), "long expression error: {err}");
}

#[test]
fn expression_reading_is_pinned_to_doc_expr() {
    let tree = default_tree(json!([
        { "name": "area_ratio", "expr": "3 mm^2 / (1 mm^2)", "kind": "ratio" },
        { "name": "root", "expr": "sqrt(4 mm^2)", "kind": "length" },
        { "name": "half_in", "expr": "1/2 in", "kind": "length" },
        { "name": "ratio_half", "expr": "1 in / 1/2 in", "kind": "ratio" },
        { "name": "power_unit", "expr": "2^3 mm", "kind": "length" },
        { "name": "right_assoc", "expr": "2^3^2", "kind": "ratio" },
        { "name": "minus_power", "expr": "-2^2", "kind": "ratio" }
    ]));
    let values = ftree::evaluate_params(&tree).expect("pinned expressions evaluate");
    let length = |name: &str| values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Length).expect("length");
    let ratio = |name: &str| values.get(name).expect("param exists").to_kind(solidcraft_doc::expr::Kind::Unitless).expect("unitless");
    assert!(close(ratio("area_ratio"), 3.0), "3 mm^2 is 3 mm^2, got {}", ratio("area_ratio"));
    assert!(close(length("root"), 2.0), "sqrt(4 mm^2) is 2 mm, got {}", length("root"));
    assert!(close(length("half_in"), 12.7), "1/2 in is 0.5 in, got {} mm", length("half_in"));
    assert!(close(ratio("ratio_half"), 2.0), "1 in / 1/2 in is 2, got {}", ratio("ratio_half"));
    assert!(close(length("power_unit"), 8.0), "2^3 mm is 8 mm, got {} mm", length("power_unit"));
    assert!(close(ratio("right_assoc"), 512.0), "2^3^2 is 512, got {}", ratio("right_assoc"));
    assert!(close(ratio("minus_power"), -4.0), "-2^2 is -4, got {}", ratio("minus_power"));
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
