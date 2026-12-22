use std::collections::HashSet;
use std::fs;

use dfm::judge::{Limit, Outcome, judge};
use dfm::{RuleSet, rule_limits, validate_rules};
use serde::Deserialize;

const RULES: &str = include_str!("../rules/hdpe-injection.json");

#[derive(Clone, Deserialize)]
struct Entry {
    id: String,
    #[serde(flatten)]
    requirement: Requirement,
}

#[test]
fn rule_adapter_converts_every_hdpe_limit() {
    let limits = rule_limits(RULES).unwrap();
    let expected = [
        ("wall-thickness-min", Some(1500), None),
        ("wall-thickness-max", None, Some(5080)),
        ("wall-uniformity", None, Some(100)),
        ("wall-transition-ratio", None, Some(3000)),
        ("draft-smooth", Some(1000), None),
        ("draft-textured-light", Some(3000), None),
        ("draft-textured-pm-t2", Some(5000), None),
        ("draft-rib", Some(500), Some(1500)),
        ("rib-thickness-ratio", None, Some(500)),
        ("rib-height-ratio", None, Some(3000)),
        ("rib-spacing", Some(2000), Some(3000)),
        ("rib-base-fillet", Some(250), Some(500)),
        ("boss-outer-diameter-ratio", None, None),
        ("boss-wall-ratio", None, Some(600)),
        ("corner-radius-inside", Some(500), None),
        ("corner-radius-outside", Some(1500), None),
        ("snap-fit-strain-single-assembly", None, Some(50)),
        ("shrinkage", Some(15), Some(40)),
        ("gate-land-length", None, Some(750)),
    ];
    assert_eq!(limits.len(), expected.len());
    for (id, min, max) in expected {
        let limit = limits[id];
        assert_eq!(limit, Limit { min, max, binding: false }, "{id}");
    }
}

#[test]
fn adapter_rejects_fractional_and_out_of_range_values() {
    let rules_with_escapes = RULES.replacen(r#""Minimum wall thickness""#, r#""Minimum wall thickness (disk D:\\, case \"1.5\")""#, 1);
    for exact in ["1.001", "1.001000", "1001e-3"] {
        let rules = rules_with_escapes.replacen("\"min\": 1.5", &format!("\"min\": {exact}"), 1);
        assert_eq!(rule_limits(&rules).unwrap()["wall-thickness-min"].min, Some(1001));
    }
    for invalid in ["1.0005", "1.50000000000000000001", "4294967.296"] {
        let rules = RULES.replacen("\"min\": 1.5", &format!("\"min\": {invalid}"), 1);
        assert!(rule_limits(&rules).is_err(), "{invalid}");
    }
    let rules = RULES.replacen("\"min\": 1.5", "\"min\": 1.5, \"nominal\": 1.5005", 1);
    assert!(rule_limits(&rules).is_err());
}

#[test]
fn only_confirmed_fail_rules_bind_and_nominal_targets_do_not_judge() {
    let limits = rule_limits(RULES).unwrap();
    assert_eq!(judge(Some(1000), limits["wall-thickness-min"]), Outcome::Warn);
    assert_eq!(judge(Some(2000), limits["boss-outer-diameter-ratio"]), Outcome::NotChecked);

    let rules = RULES
        .replacen("\"confidence\": \"low\"", "\"confidence\": \"confirmed\"", 1)
        .replacen("\"severity\": \"warn\"", "\"severity\": \"fail\"", 1)
        .replacen(
            "\"https://www.protolabs.com/materials/hdpe/\"",
            "\"https://www.protolabs.com/materials/hdpe/\", \"https://example.net/source\"",
            1,
        );
    let limits = rule_limits(&rules).unwrap();
    assert_eq!(judge(Some(1000), limits["wall-thickness-min"]), Outcome::Fail);
}

#[derive(Clone, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
enum Requirement {
    Required { reason: String },
    RequiredIf { condition: String, reason: String },
    NotRequired { reason: String },
}

fn validate_profile(rules: &RuleSet, entries: &[Entry]) -> Result<(), String> {
    let mut missing: HashSet<_> = rules.rules.iter().map(|rule| rule.id.as_str()).collect();
    let mut seen = HashSet::new();
    for entry in entries {
        let id = entry.id.as_str();
        if !seen.insert(id) {
            return Err(format!("duplicate rule id: {id}"));
        }
        if !missing.remove(id) {
            return Err(format!("unknown rule id: {id}"));
        }
        let reason = match &entry.requirement {
            Requirement::Required { reason } | Requirement::NotRequired { reason } => reason,
            Requirement::RequiredIf { condition, reason } => {
                if condition.trim().is_empty() {
                    return Err(format!("empty condition: {id}"));
                }
                reason
            }
        };
        if reason.trim().is_empty() {
            return Err(format!("empty reason: {id}"));
        }
    }
    let mut missing: Vec<_> = missing.into_iter().collect();
    missing.sort_unstable();
    if !missing.is_empty() {
        return Err(format!("missing rule ids: {}", missing.join(", ")));
    }
    Ok(())
}

#[test]
fn hdpe_profile_covers_every_rule_once_with_a_reason() {
    let rules = validate_rules(RULES).unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/profiles/hdpe-injection.json");
    let text = fs::read_to_string(path).expect("read the HDPE profile");
    let entries = serde_json::from_str::<Vec<Entry>>(&text).expect("parse the HDPE profile");
    assert_eq!(validate_profile(&rules, &entries), Ok(()));
}

#[test]
fn profile_rejects_missing_unknown_duplicate_and_empty_reason() {
    let rules = validate_rules(RULES).unwrap();
    let valid: Vec<_> = rules
        .rules
        .iter()
        .map(|rule| Entry { id: rule.id.clone(), requirement: Requirement::Required { reason: "Fixture reason".into() } })
        .collect();
    assert_eq!(validate_profile(&rules, &valid), Ok(()));
    let first = &valid[0].id;

    assert_eq!(validate_profile(&rules, &valid[1..]), Err(format!("missing rule ids: {first}")));

    let mut unknown = valid.clone();
    unknown[0].id = "unknown-rule".into();
    assert_eq!(validate_profile(&rules, &unknown), Err("unknown rule id: unknown-rule".into()));

    let mut duplicate = valid.clone();
    duplicate.push(valid[0].clone());
    assert_eq!(validate_profile(&rules, &duplicate), Err(format!("duplicate rule id: {first}")));

    let mut empty_reason = valid.clone();
    empty_reason[0].requirement = Requirement::Required { reason: " \t ".into() };
    assert_eq!(validate_profile(&rules, &empty_reason), Err(format!("empty reason: {first}")));
}
