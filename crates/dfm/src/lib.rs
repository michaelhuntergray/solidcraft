//! Design for manufacturing rules stored as source-linked data.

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
            "wall-thickness-nominal", "wall-uniformity", "draft-smooth",
            "rib-thickness-ratio", "boss-wall-ratio", "corner-radius-inside",
            "snap-fit-strain-single-assembly", "shrinkage",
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
