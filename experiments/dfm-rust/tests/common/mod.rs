//! Reads the shared vectors. Used by `tests/vectors.rs` and `examples/vectors.rs`.

use dfm_rust::{draft, radius, rib, snap, wall, Verdict};

/// Value of `"key":` in a flat JSON line: Some(Some(n)) number, Some(None) null, None absent.
fn num(line: &str, key: &str) -> Option<Option<u32>> {
    let pat = format!("\"{key}\":");
    let rest = &line[line.find(&pat)? + pat.len()..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    let tok = rest[..end].trim();
    if tok == "null" {
        Some(None)
    } else {
        tok.parse().ok().map(Some)
    }
}

fn text<'a>(line: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\":\"");
    let start = line.find(&pat).expect("key") + pat.len();
    let end = line[start..].find('"').expect("quote");
    &line[start..start + end]
}

/// Verdict of the check on one line, and the verdict the line expects.
pub fn verdicts(line: &str) -> (Verdict, Verdict) {
    let req = |k| num(line, k).flatten().unwrap_or_else(|| panic!("{k} in {line}"));
    let opt = |k| num(line, k).unwrap_or_else(|| panic!("{k} in {line}"));
    let got = match text(line, "check") {
        "wall" => wall(req("wall_um")),
        "draft" => draft(req("draft_mdeg")),
        "rib" => rib(req("rib_um"), req("wall_um")),
        "radius" => radius(req("radius_um"), req("wall_um")),
        "snap" => snap(opt("strain_ppm"), opt("limit_ppm")),
        other => panic!("unknown check {other}"),
    };
    let want = match text(line, "expect") {
        "pass" => Verdict::Pass,
        "fail" => Verdict::Fail,
        "unknown" => Verdict::Unknown,
        other => panic!("unknown verdict {other}"),
    };
    (got, want)
}
