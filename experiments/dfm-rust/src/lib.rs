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
pub fn wall(wall_um: u32) -> Verdict {
    pass_if((1500..=5080).contains(&wall_um))
}

/// Draft angle in millidegrees: Pass at 1000 or more.
pub fn draft(draft_mdeg: u32) -> Verdict {
    pass_if(draft_mdeg >= 1000)
}

/// Rib thickness at most 60 percent of wall; both must be positive.
pub fn rib(rib_um: u32, wall_um: u32) -> Verdict {
    pass_if(wall_um > 0 && rib_um > 0 && u64::from(rib_um) * 1000 <= u64::from(wall_um) * 600)
}

/// Corner radius positive and at least 50 percent of wall.
pub fn radius(radius_um: u32, wall_um: u32) -> Verdict {
    pass_if(radius_um > 0 && u64::from(radius_um) * 1000 >= u64::from(wall_um) * 500)
}

/// Snap-fit strain against a caller-supplied limit. Missing input gives Unknown.
pub fn snap(strain_ppm: Option<u32>, limit_ppm: Option<u32>) -> Verdict {
    match (strain_ppm, limit_ppm) {
        (Some(s), Some(l)) => pass_if(s <= l),
        _ => Verdict::Unknown,
    }
}
