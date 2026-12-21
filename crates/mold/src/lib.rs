//! Injection mold data, data only for now.
//!
//! `data/` holds one JSON file for each machine and each mold base family. Every value comes from
//! a maker document, with its URL, page and table; a value no maker document states is marked
//! `unknown`, with the step that obtains it. No value is guessed or derived (no tie-bar rule of
//! thumb). `tests/data.rs` checks these rules.
