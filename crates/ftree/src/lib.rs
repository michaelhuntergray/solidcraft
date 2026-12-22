//! Neutral feature-tree schema (`ftree-tree/1`) for the Solidcraft fork.
//!
//! The crate holds the serde types of `.agents/specs/ftree-schema.md` sections 2, 3, 4 and 5,
//! rejects unknown feature kinds and unknown fields, and generates the JSON Schema of the
//! `tree.json` document. Expression evaluation (FT-3), the container (FT-4), rebuild (FT-5) and
//! lowering (FT-7) belong to other tickets.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod types;
mod wire;

pub use types::*;

/// The JSON Schema (2020-12) of `tree.json` (`ftree-tree/1`), generated from the serde types.
pub fn json_schema() -> serde_json::Value {
    let schema = schemars::generate::SchemaSettings::draft2020_12().for_deserialize().into_generator().into_root_schema_for::<wire::TreeJson>();
    schema.to_value()
}
