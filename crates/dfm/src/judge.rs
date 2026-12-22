//! Integer verdicts that match the proved Rattle judge.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Warn,
    Fail,
    NotChecked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub binding: bool,
}

/// Judge a measurement in the same integer unit as the limit.
pub fn judge(measured: Option<u32>, limit: Limit) -> Outcome {
    compare(measured.map(u64::from), limit, 1)
}

/// Judge a ratio against permille bounds by cross multiplication.
pub fn judge_ratio(part: Option<u32>, whole: Option<u32>, permille: Limit) -> Outcome {
    match (part, whole) {
        (Some(part), Some(whole)) if whole > 0 => compare(Some(u64::from(part) * 1000), permille, u64::from(whole)),
        _ => Outcome::NotChecked,
    }
}

fn compare(measured: Option<u64>, limit: Limit, scale: u64) -> Outcome {
    let Some(value) = measured else {
        return Outcome::NotChecked;
    };
    match (limit.min, limit.max) {
        (None, None) => return Outcome::NotChecked,
        (Some(min), Some(max)) if min > max => return Outcome::NotChecked,
        _ => {}
    }

    let below = limit.min.is_some_and(|min| value < u64::from(min) * scale);
    let above = limit.max.is_some_and(|max| value > u64::from(max) * scale);
    match (below || above, limit.binding) {
        (false, _) => Outcome::Pass,
        (true, false) => Outcome::Warn,
        (true, true) => Outcome::Fail,
    }
}

/// Return the more severe outcome.
pub fn worst(a: Outcome, b: Outcome) -> Outcome {
    match (a, b) {
        (Outcome::Fail, _) | (_, Outcome::Fail) => Outcome::Fail,
        (Outcome::NotChecked, _) | (_, Outcome::NotChecked) => Outcome::NotChecked,
        (Outcome::Warn, _) | (_, Outcome::Warn) => Outcome::Warn,
        _ => Outcome::Pass,
    }
}
