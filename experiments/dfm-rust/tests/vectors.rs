use dfm_rust::{draft, radius, rib, snap, wall, Verdict};

/// Value of `"key":` in a flat JSON line: Some(Some(n)) number, Some(None) null, None absent.
fn num(line: &str, key: &str) -> Option<Option<i64>> {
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

#[test]
fn all_vectors() {
    let data = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors.jsonl")).expect("read vectors");
    let mut n = 0;
    for line in data.lines().filter(|l| !l.trim().is_empty()) {
        let req = |k| num(line, k).flatten().unwrap_or_else(|| panic!("{k} in {line}"));
        let got = match text(line, "check") {
            "wall" => wall(req("wall_um")),
            "draft" => draft(req("draft_mdeg")),
            "rib" => rib(req("rib_um"), req("wall_um")),
            "radius" => radius(req("radius_um"), req("wall_um")),
            "snap" => snap(num(line, "strain_ppm").expect("strain key"), num(line, "limit_ppm").expect("limit key")),
            other => panic!("unknown check {other}"),
        };
        let want = match text(line, "expect") {
            "pass" => Verdict::Pass,
            "fail" => Verdict::Fail,
            "unknown" => Verdict::Unknown,
            other => panic!("unknown verdict {other}"),
        };
        assert_eq!(got, want, "{line}");
        n += 1;
    }
    assert_eq!(n, 19);
}
