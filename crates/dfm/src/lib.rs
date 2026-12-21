//! Design for manufacturing rules stored as source-linked data.

use std::collections::HashSet;

use serde::Deserialize;
use url::Url;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    pub material: String,
    pub process: String,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub title: String,
    pub value: RuleValue,
    pub unit: Unit,
    pub applies_to: Vec<String>,
    pub sources: Vec<String>,
    pub confidence: Confidence,
    pub severity: Severity,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleValue {
    pub min: Option<f64>,
    pub nominal: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Mm,
    Percent,
    Ratio,
    Deg,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Confirmed,
    Low,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Fail,
    Warn,
}

/// Parse a rule file and reject incomplete or contradictory source claims.
pub fn validate_rules(text: &str) -> Result<RuleSet, String> {
    let rule_set: RuleSet = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if rule_set.material.trim().is_empty() || rule_set.process.trim().is_empty() {
        return Err("material and process must be nonempty".into());
    }
    if rule_set.rules.is_empty() {
        return Err("rules must be nonempty".into());
    }

    let mut ids = HashSet::new();
    for rule in &rule_set.rules {
        let id = rule.id.as_str();
        if id.is_empty()
            || id.starts_with('-')
            || id.ends_with('-')
            || id.contains("--")
            || !id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(format!("invalid rule id: {id}"));
        }
        if !ids.insert(id) {
            return Err(format!("duplicate rule id: {id}"));
        }
        if rule.title.trim().is_empty()
            || rule.applies_to.is_empty()
            || rule.applies_to.iter().any(|part| part.trim().is_empty())
            || rule.note.as_ref().is_some_and(|note| note.trim().is_empty())
        {
            return Err(format!("{id}: title, applies_to and note must be nonempty"));
        }
        let bounds = [rule.value.min, rule.value.nominal, rule.value.max];
        if bounds.iter().all(Option::is_none)
            || bounds.into_iter().flatten().any(|value| !value.is_finite() || value <= 0.0)
            || rule.value.min.zip(rule.value.max).is_some_and(|(min, max)| min > max)
            || rule.value.min.zip(rule.value.nominal).is_some_and(|(min, nominal)| min > nominal)
            || rule.value.nominal.zip(rule.value.max).is_some_and(|(nominal, max)| nominal > max)
        {
            return Err(format!("{id}: invalid value range"));
        }
        if rule.sources.is_empty() {
            return Err(format!("{id}: sources must be nonempty"));
        }
        let mut sources = HashSet::new();
        for source in &rule.sources {
            let url = Url::parse(source).map_err(|_| format!("{id}: invalid source URL"))?;
            if url.scheme() != "https"
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || !sources.insert(source)
            {
                return Err(format!("{id}: source URLs must be distinct public HTTPS pages"));
            }
        }
        if rule.confidence == Confidence::Confirmed && sources.len() < 2 {
            return Err(format!("{id}: confirmed rules need two sources"));
        }
        if rule.confidence == Confidence::Low && rule.severity != Severity::Warn {
            return Err(format!("{id}: low-confidence rules may only warn"));
        }
    }
    Ok(rule_set)
}

#[cfg(test)]
mod tests {
    use super::validate_rules;
    use serde_json::{Value, json};

    const HDPE: &str = include_str!("../rules/hdpe-injection.json");

    fn sample() -> Value {
        json!({
            "material": "HDPE",
            "process": "injection-molding",
            "rules": [{
                "id": "wall-thickness",
                "title": "Wall thickness",
                "value": {"min": 1.5, "nominal": 2.5, "max": 5.08},
                "unit": "mm",
                "applies_to": ["wall"],
                "sources": ["https://example.org/a", "https://example.net/b"],
                "confidence": "confirmed",
                "severity": "warn"
            }]
        })
    }

    fn check(value: Value) -> Result<(), String> {
        validate_rules(&value.to_string()).map(|_| ())
    }

    #[test]
    fn hdpe_rules_are_complete_and_valid() {
        let rules = validate_rules(HDPE).expect("HDPE rules must satisfy the schema");
        assert_eq!(rules.material, "HDPE");
        assert_eq!(rules.process, "injection-molding");
        assert!(rules.rules.len() >= 12);
        for id in [
            "wall-thickness-nominal",
            "wall-uniformity",
            "draft-smooth",
            "rib-thickness-ratio",
            "boss-wall-ratio",
            "corner-radius-inside",
            "snap-fit-strain-single-assembly",
            "shrinkage",
        ] {
            assert!(rules.rules.iter().any(|rule| rule.id == id), "missing {id}");
        }
    }

    #[test]
    fn confirmed_rules_need_two_distinct_sources() {
        let mut one = sample();
        one["rules"][0]["sources"] = json!(["https://example.org/a"]);
        assert!(check(one.clone()).is_err());
        one["rules"][0]["confidence"] = json!("low");
        one["rules"][0]["severity"] = json!("fail");
        assert!(check(one.clone()).is_err());
        one["rules"][0]["severity"] = json!("warn");
        assert!(check(one).is_ok());

        let mut repeated = sample();
        repeated["rules"][0]["sources"] = json!(["https://example.org/a", "https://example.org/a"]);
        assert!(check(repeated).is_err());
    }

    #[test]
    fn malformed_rules_are_rejected() {
        let mut duplicate = sample();
        let repeated_rule = duplicate["rules"][0].clone();
        duplicate["rules"].as_array_mut().expect("fixture rules").push(repeated_rule);
        assert!(check(duplicate).is_err());

        let mut invalid_url = sample();
        invalid_url["rules"][0]["sources"][0] = json!("http://example.org/a");
        assert!(check(invalid_url).is_err());

        let mut reversed = sample();
        reversed["rules"][0]["value"] = json!({"min": 5, "max": 2});
        assert!(check(reversed).is_err());

        let mut missing_unit = sample();
        missing_unit["rules"][0].as_object_mut().expect("fixture rule").remove("unit");
        assert!(check(missing_unit).is_err());

        let mut unknown_value = sample();
        unknown_value["rules"][0]["value"] = json!({"average": 2});
        assert!(check(unknown_value).is_err());
    }
}
