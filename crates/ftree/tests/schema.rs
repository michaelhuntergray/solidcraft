use ftree::FeatureTree;
use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/lid.tree.json");
const SCHEMA_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/ftree-tree-1.schema.json");

fn fixture_value() -> Value {
    let text = std::fs::read_to_string(FIXTURE).expect("read lid fixture");
    serde_json::from_str(&text).expect("parse lid fixture as JSON")
}

#[test]
fn lid_fixture_round_trips_to_the_same_json_value() {
    let original = fixture_value();
    let tree: FeatureTree = serde_json::from_value(original.clone()).expect("parse lid fixture");
    assert_eq!(tree.features.len(), 18);
    let roundtripped = serde_json::to_value(&tree).expect("serialize tree");
    assert_eq!(roundtripped, original);
}

#[test]
fn unknown_feature_kind_is_an_error() {
    let mut value = fixture_value();
    value["features"][1]["kind"] = json!("loft");
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "unknown feature kind must be rejected");
}

#[test]
fn unknown_field_is_an_error() {
    let mut value = fixture_value();
    value["features"][1]["bogus"] = json!(true);
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "unknown feature field must be rejected");
}

#[test]
fn unknown_top_level_field_is_an_error() {
    let mut value = fixture_value();
    value["bogus"] = json!(true);
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "unknown top-level field must be rejected");
}

#[test]
fn wrong_schema_value_is_an_error() {
    let mut value = fixture_value();
    value["schema"] = json!("ftree-tree/2");
    let result: Result<FeatureTree, _> = serde_json::from_value(value);
    assert!(result.is_err(), "wrong schema value must be rejected");
}

#[test]
fn json_schema_file_agrees_with_rust_types() {
    let text = std::fs::read_to_string(SCHEMA_FILE).expect("read JSON Schema file");
    let from_file: Value = serde_json::from_str(&text).expect("parse JSON Schema file");
    assert_eq!(from_file, ftree::json_schema(), "schema file differs from ftree::json_schema(); regenerate it");
}
