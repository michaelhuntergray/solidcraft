//! Design for manufacturing rules stored as source-linked data.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;
use url::Url;

pub mod judge;
pub mod measure;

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
            || (rule.unit == Unit::Percent && bounds.into_iter().flatten().any(|value| value > 100.0))
            || (rule.unit == Unit::Deg && bounds.into_iter().flatten().any(|value| value >= 90.0))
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
        let mut hosts = HashSet::new();
        for source in &rule.sources {
            let url = Url::parse(source).map_err(|_| format!("{id}: invalid source URL"))?;
            let host = url.host_str().ok_or_else(|| format!("{id}: invalid source URL"))?;
            let host = host.strip_prefix("www.").unwrap_or(host).to_ascii_lowercase();
            let page = format!("{}{}?{}", host, url.path().trim_end_matches('/'), url.query().unwrap_or(""));
            if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() || !sources.insert(page) {
                return Err(format!("{id}: source URLs must be distinct public HTTPS pages"));
            }
            hosts.insert(host);
        }
        if rule.confidence == Confidence::Confirmed && hosts.len() < 2 {
            return Err(format!("{id}: confirmed rules need two distinct hosts"));
        }
        if rule.confidence == Confidence::Low && rule.severity != Severity::Warn {
            return Err(format!("{id}: low-confidence rules may only warn"));
        }
    }
    Ok(rule_set)
}

/// Read a validated rule file and convert its bounds to micrometers,
/// millidegrees or permille. Reject values outside the exact u32 units,
/// including nominal targets. Only min and max become verdict bounds.
pub fn rule_limits(text: &str) -> Result<BTreeMap<String, judge::Limit>, String> {
    let rules = validate_rules(text)?;
    let exact: DecimalRuleSet = serde_json::from_str(&quote_json_numbers(text)).map_err(|error| error.to_string())?;
    rules
        .rules
        .into_iter()
        .zip(exact.rules)
        .map(|(rule, exact)| {
            let places = match rule.unit {
                Unit::Mm | Unit::Deg | Unit::Ratio => 3,
                Unit::Percent => 1,
            };
            let convert = |name, value: Option<String>| {
                value
                    .map(|value| integer_units(&value, places).ok_or_else(|| format!("{}: {name} is outside the exact u32 units", rule.id)))
                    .transpose()
            };
            let min = convert("min", exact.value.min)?;
            let max = convert("max", exact.value.max)?;
            convert("nominal", exact.value.nominal)?;
            Ok((rule.id, judge::Limit { min, max, binding: rule.confidence == Confidence::Confirmed && rule.severity == Severity::Fail }))
        })
        .collect()
}

#[derive(Deserialize)]
struct DecimalRuleSet {
    rules: Vec<DecimalRule>,
}

#[derive(Deserialize)]
struct DecimalRule {
    value: DecimalBounds,
}

#[derive(Deserialize)]
struct DecimalBounds {
    min: Option<String>,
    nominal: Option<String>,
    max: Option<String>,
}

// The original JSON has already passed validation. Quote only number tokens
// so serde can read the original decimals without an intermediate f64.
fn quote_json_numbers(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut in_number = false;
    for ch in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            quoted.push(ch);
            continue;
        }
        if in_number && !matches!(ch, '0'..='9' | '-' | '+' | '.' | 'e' | 'E') {
            quoted.push('"');
            in_number = false;
        }
        if !in_number {
            match ch {
                '"' => in_string = true,
                '-' | '0'..='9' => {
                    quoted.push('"');
                    in_number = true;
                }
                _ => {}
            }
        }
        quoted.push(ch);
    }
    if in_number {
        quoted.push('"');
    }
    quoted
}

fn integer_units(decimal: &str, places: i64) -> Option<u32> {
    let (mantissa, exponent) = match decimal.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
        None => (decimal, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_end_matches('0');
    let trailing = i64::try_from(digits.len() - significant.len()).ok()?;
    let fractional = i64::try_from(fraction.len()).ok()?;
    let power = exponent.checked_add(places)?.checked_sub(fractional)?.checked_add(trailing)?;
    let factor = 10_u32.checked_pow(u32::try_from(power).ok()?)?;
    significant.parse::<u32>().ok()?.checked_mul(factor)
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
            "wall-thickness-min",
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
    fn real_rule_values_and_units_are_pinned() {
        let document: Value = serde_json::from_str(HDPE).expect("real rules JSON");
        let actual = document["rules"].as_array().expect("real rules array");
        let expected = json!([
            ["wall-thickness-min", {"min": 1.5}, "mm"],
            ["wall-thickness-max", {"max": 5.08}, "mm"],
            ["wall-uniformity", {"max": 10}, "percent"],
            ["wall-transition-ratio", {"max": 3}, "ratio"],
            ["draft-smooth", {"min": 1}, "deg"],
            ["draft-textured-light", {"min": 3}, "deg"],
            ["draft-textured-pm-t2", {"min": 5}, "deg"],
            ["draft-rib", {"min": 0.5, "max": 1.5}, "deg"],
            ["rib-thickness-ratio", {"max": 50}, "percent"],
            ["rib-height-ratio", {"max": 3}, "ratio"],
            ["rib-spacing", {"min": 2, "max": 3}, "ratio"],
            ["rib-base-fillet", {"min": 0.25, "max": 0.5}, "ratio"],
            ["boss-outer-diameter-ratio", {"nominal": 2}, "ratio"],
            ["boss-wall-ratio", {"max": 60}, "percent"],
            ["corner-radius-inside", {"min": 0.5}, "ratio"],
            ["corner-radius-outside", {"min": 1.5}, "ratio"],
            ["snap-fit-strain-single-assembly", {"max": 5}, "percent"],
            ["shrinkage", {"min": 1.5, "nominal": 2, "max": 4}, "percent"],
            ["gate-land-length", {"max": 0.75}, "mm"]
        ]);
        let expected = expected.as_array().expect("expected rules array");
        assert_eq!(actual.len(), expected.len());
        for (rule, reference) in actual.iter().zip(expected) {
            assert_eq!(&rule["id"], &reference[0]);
            assert_eq!(&rule["value"], &reference[1], "{} value", rule["id"]);
            assert_eq!(&rule["unit"], &reference[2], "{} unit", rule["id"]);
        }
    }

    #[test]
    fn confirmed_rules_need_two_distinct_sources() {
        let mut same_host = sample();
        same_host["rules"][0]["sources"] = json!(["https://EXAMPLE.org/a", "https://www.example.org/b#section"]);
        assert!(check(same_host).is_err());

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

        let mut normalized_duplicate = sample();
        normalized_duplicate["rules"][0]["sources"] = json!(["https://EXAMPLE.org/a/", "https://www.example.org/a#note"]);
        assert!(check(normalized_duplicate).is_err());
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

        for value in [json!({"min": 0}), json!({"min": -1})] {
            let mut invalid = sample();
            invalid["rules"][0]["value"] = value;
            assert!(check(invalid).is_err());
        }

        let mut percent = sample();
        percent["rules"][0]["unit"] = json!("percent");
        percent["rules"][0]["value"] = json!({"max": 101});
        assert!(check(percent).is_err());

        let mut empty_sources = sample();
        empty_sources["rules"][0]["sources"] = json!([]);
        assert!(check(empty_sources).is_err());

        let mut outside = sample();
        outside["rules"][0]["value"] = json!({"min": 1, "nominal": 3, "max": 2});
        assert!(check(outside).is_err());

        for id in ["Invalid", "bad--id", "-bad"] {
            let mut invalid = sample();
            invalid["rules"][0]["id"] = json!(id);
            assert!(check(invalid).is_err());
        }
    }
}
