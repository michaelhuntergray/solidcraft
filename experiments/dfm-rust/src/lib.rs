//! Five injection-molding DFM checks as pure integer functions.
//! Source: injection-molding-baseline spec, section 3.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    Unknown,
}

fn pass_if(ok: bool) -> Verdict {
    if ok {
        Verdict::Pass
    } else {
        Verdict::Fail
    }
}

/// Wall thickness in micrometres: Pass in 1500..=5080.
pub fn wall(wall_um: i64) -> Verdict {
    pass_if((1500..=5080).contains(&wall_um))
}

/// Draft angle in millidegrees: Pass at 1000 or more.
pub fn draft(draft_mdeg: i64) -> Verdict {
    pass_if(draft_mdeg >= 1000)
}

/// Rib thickness at most 60 percent of wall.
pub fn rib(rib_um: i64, wall_um: i64) -> Verdict {
    pass_if(wall_um > 0 && rib_um > 0 && rib_um.checked_mul(1000).zip(wall_um.checked_mul(600)).is_some_and(|(r, w)| r <= w))
}

/// Corner radius at least 50 percent of wall.
pub fn radius(radius_um: i64, wall_um: i64) -> Verdict {
    pass_if(radius_um > 0 && radius_um.checked_mul(1000).zip(wall_um.checked_mul(500)).is_some_and(|(r, w)| r >= w))
}

/// Snap-fit strain against a caller-supplied limit. Missing input gives Unknown.
pub fn snap(strain_ppm: Option<i64>, limit_ppm: Option<i64>) -> Verdict {
    match (strain_ppm, limit_ppm) {
        (Some(s), Some(l)) => pass_if(s <= l),
        _ => Verdict::Unknown,
    }
}
