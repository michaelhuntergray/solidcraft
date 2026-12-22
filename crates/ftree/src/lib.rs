//! Neutral feature-tree schema (`ftree-tree/1`) for the Solidcraft fork.
//!
//! The crate holds the serde types of `.agents/specs/ftree-schema.md` sections 2, 3, 4 and 5,
//! rejects unknown feature kinds and unknown fields, and generates the JSON Schema of the
//! `tree.json` document. Expression evaluation (FT-3), the container (FT-4), rebuild (FT-5) and
//! lowering (FT-7) belong to other tickets.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod container;
mod params;
mod types;
mod wire;

pub use container::{Container, Generator, Manifest, ManifestPart, Measure, Role, Scripts, Status, Target, read, write};
pub use params::{ParamError, ParamValues, evaluate_expr, evaluate_params};
pub use types::*;

/// The JSON Schema (2020-12) of `tree.json` (`ftree-tree/1`), generated from the serde types.
pub fn json_schema() -> serde_json::Value {
    let schema = schemars::generate::SchemaSettings::draft2020_12().for_deserialize().into_generator().into_root_schema_for::<wire::TreeJson>();
    let mut value = schema.to_value();
    normalize(&mut value);
    value
}

/// Remove schema hints the Rust types do not accept on the wire: `null` for optional fields
/// (an absent key is allowed, `null` is rejected) and the `uint32` format (unknown to strict
/// validators).
fn normalize(value: &mut serde_json::Value) {
    let serde_json::Value::Object(map) = value else {
        if let serde_json::Value::Array(items) = value {
            for item in items {
                normalize(item);
            }
        }
        return;
    };

    if map.len() == 1
        && let Some(serde_json::Value::Array(items)) = map.get("anyOf")
    {
        let non_null: Vec<&serde_json::Value> = items.iter().filter(|item| !is_null_schema(item)).collect();
        if items.len() == 2 && non_null.len() == 1 {
            let replacement = non_null[0].clone();
            *value = replacement;
            normalize(value);
            return;
        }
    }

    if map.get("format").and_then(serde_json::Value::as_str) == Some("uint32") {
        map.remove("format");
        map.insert("maximum".to_owned(), serde_json::Value::from(u32::MAX));
    }

    let new_type = match map.get("type") {
        Some(serde_json::Value::Array(types)) => {
            let kept: Vec<serde_json::Value> = types.iter().filter(|item| item.as_str() != Some("null")).cloned().collect();
            if kept.len() == types.len() {
                None
            } else if kept.len() == 1 {
                Some(kept[0].clone())
            } else {
                Some(serde_json::Value::Array(kept))
            }
        }
        _ => None,
    };
    if let Some(new_type) = new_type {
        map.insert("type".to_owned(), new_type);
    }

    for child in map.values_mut() {
        normalize(child);
    }
}

fn is_null_schema(value: &serde_json::Value) -> bool {
    let serde_json::Value::Object(map) = value else {
        return false;
    };
    map.len() == 1 && map.get("type").and_then(serde_json::Value::as_str) == Some("null")
}
