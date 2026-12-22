mod common;

use dfm_rust::{draft, radius, rib, snap, wall, Verdict};

/// The input domain is that of the Rattle contracts: `u32`.
#[test]
fn inputs_are_u32() {
    let _: fn(u32) -> Verdict = wall;
    let _: fn(u32) -> Verdict = draft;
    let _: fn(u32, u32) -> Verdict = rib;
    let _: fn(u32, u32) -> Verdict = radius;
    let _: fn(Option<u32>, Option<u32>) -> Verdict = snap;
}

#[test]
fn all_vectors() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/dfm-vectors/vectors.jsonl");
    let data = std::fs::read_to_string(path).expect("read vectors");
    let mut n = 0;
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let (got, want) = common::verdicts(line);
        assert_eq!(got, want, "{line}");
        n += 1;
    }
    assert_eq!(n, 39);
}

const GOOD: &str = r#"{"check":"wall","in":{"wall_um":1500},"expect":"pass"}"#;

#[test]
#[should_panic(expected = "bad line")]
fn bad_line_with_trailing_text() {
    common::verdicts(&format!("{GOOD}garbage"));
}

#[test]
#[should_panic(expected = "bad line")]
fn bad_line_with_a_missing_field() {
    common::verdicts(r#"{"check":"wall","in":{},"expect":"pass"}"#);
}

#[test]
#[should_panic(expected = "bad line")]
fn bad_line_with_an_extra_field() {
    common::verdicts(&GOOD.replace("1500", r#"1500,"rib_um":1"#));
}
