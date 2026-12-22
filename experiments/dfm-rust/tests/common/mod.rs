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

fn text<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":\"");
    let rest = &line[line.find(&pat)? + pat.len()..];
    Some(&rest[..rest.find('"')?])
}

/// Verdict of the check on one line, and the verdict the line expects.
/// Panics unless the line is exactly the canonical form of the values read from it.
pub fn verdicts(line: &str) -> (Verdict, Verdict) {
    let bad = || -> ! { panic!("bad line: {line}") };
    let str_of = |k| text(line, k).unwrap_or_else(|| bad());
    let opt = |k| num(line, k).unwrap_or_else(|| bad());
    let req = |k| opt(k).unwrap_or_else(|| bad());
    let check = str_of("check");
    let expect = str_of("expect");
    let keys: &[&str] = match check {
        "wall" => &["wall_um"],
        "draft" => &["draft_mdeg"],
        "rib" => &["rib_um", "wall_um"],
        "radius" => &["radius_um", "wall_um"],
        "snap" => &["strain_ppm", "limit_ppm"],
        _ => bad(),
    };
    let fields: Vec<String> = keys
        .iter()
        .map(|&k| {
            let value = opt(k).map_or("null".to_string(), |v| v.to_string());
            format!("\"{k}\":{value}")
        })
        .collect();
    let canonical = format!("{{\"check\":\"{check}\",\"in\":{{{}}},\"expect\":\"{expect}\"}}", fields.join(","));
    if line != canonical {
        bad();
    }
    let got = match check {
        "wall" => wall(req("wall_um")),
        "draft" => draft(req("draft_mdeg")),
        "rib" => rib(req("rib_um"), req("wall_um")),
        "radius" => radius(req("radius_um"), req("wall_um")),
        "snap" => snap(opt("strain_ppm"), opt("limit_ppm")),
        _ => bad(),
    };
    let want = match expect {
        "pass" => Verdict::Pass,
        "fail" => Verdict::Fail,
        "unknown" => Verdict::Unknown,
        _ => bad(),
    };
    (got, want)
}
