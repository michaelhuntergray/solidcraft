//! Bounded ftree ZIP container with JCS tree bytes and uncompressed part hashes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use format::container::{self as zip_container, Limits, Reader, Writer};
use serde::{Deserialize, Serialize};

use crate::FeatureTree;

const MANIFEST_LIMIT: usize = 64 * 1024;
const PART_LIMIT: usize = 256 * 1024 * 1024;
const EXPANDED_LIMIT: usize = 512 * 1024 * 1024;

fn expanded_limit() -> usize {
    EXPANDED_LIMIT
}

fn part_limit(name: &str) -> usize {
    match name {
        "manifest.json" => MANIFEST_LIMIT,
        "tree.json" => 64 * 1024 * 1024,
        _ => PART_LIMIT,
    }
}

fn level(_: &str, _: usize) -> i64 {
    6
}

fn check_size(size: u64) -> Result<(), String> {
    if size > EXPANDED_LIMIT as u64 { Err("container too large".into()) } else { Ok(()) }
}

fn limits() -> Limits {
    Limits { max_entries: 10_000, max_expanded: expanded_limit, part_limit, level, check_size, cancelled: None }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Tree,
    Step,
    Native,
    Script,
    Thumbnail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Verified,
    Golden,
    DocsOnly,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestPart {
    pub path: String,
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub sha256: String,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_tree_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Generator {
    pub name: String,
    pub version: String,
    pub solidcraft_commit: String,
    pub solidcraft_kernel: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    pub bodies: u32,
    pub volume_mm3: f64,
    pub bbox_mm: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub target: String,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub container: String,
    pub schema: String,
    pub parts: Vec<ManifestPart>,
    pub tree_sha256: String,
    pub generator: Generator,
    pub measure: Measure,
    pub targets: Vec<Target>,
}

/// Metadata and optional generated parts supplied by the caller.
#[derive(Debug, Clone, Default)]
pub struct Scripts {
    pub parts: BTreeMap<String, Vec<u8>>,
    pub targets: Vec<Target>,
    pub measure: Option<Measure>,
    pub solidcraft_commit: String,
    pub solidcraft_kernel: String,
}

#[derive(Debug)]
pub struct Container {
    pub tree: FeatureTree,
    pub tree_json: Vec<u8>,
    pub step: Vec<u8>,
    pub scripts: BTreeMap<String, Vec<u8>>,
    pub manifest: Manifest,
    /// Generated parts with valid payloads that refer to an earlier tree.
    pub stale: Vec<String>,
    pub warnings: Vec<String>,
}

fn invalid(message: impl std::fmt::Display) -> format::FormatError {
    format::FormatError::Invalid(message.to_string())
}

const SCRIPTS: &[(&str, &str)] = &[
    ("scripts/solidcraft.json", "solidcraft"),
    ("scripts/fusion.py", "fusion"),
    ("scripts/freecad.py", "freecad"),
    ("scripts/onshape.fs", "onshape"),
    ("scripts/onshape.rest.json", "onshape"),
    ("scripts/nx.py", "nx"),
    ("scripts/solidworks.bas", "solidworks"),
];

fn identity(path: &str) -> Result<(Role, Option<&'static str>), format::FormatError> {
    match path {
        "tree.json" => Ok((Role::Tree, None)),
        "model.step" => Ok((Role::Step, None)),
        "native/design.sc" => Ok((Role::Native, None)),
        "cache/thumbnail.png" => Ok((Role::Thumbnail, None)),
        _ => SCRIPTS
            .iter()
            .find(|(file, _)| *file == path)
            .map(|(_, target)| (Role::Script, Some(*target)))
            .ok_or_else(|| invalid(format!("invalid part path: {path}"))),
    }
}

impl Manifest {
    fn validate(&self) -> Result<BTreeSet<&str>, format::FormatError> {
        let m = &self.measure;
        if m.bodies == 0 || m.bbox_mm.iter().chain([&m.volume_mm3]).any(|n| !n.is_finite() || *n < 0.0) {
            return Err(invalid("invalid measure"));
        }
        let mut names = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for p in &self.parts {
            if !names.insert(p.path.as_str()) {
                return Err(invalid(format!("duplicate manifest part: {}", p.path)));
            }
            let (role, target) = identity(&p.path)?;
            if p.role != role {
                return Err(invalid(format!("part role mismatch: {}", p.path)));
            }
            if p.target.as_deref() != target {
                return Err(invalid(format!("part target mismatch: {}", p.path)));
            }
            if let Some(id) = target {
                selected.insert(id);
            }
        }
        for name in ["tree.json", "model.step"] {
            if !names.contains(name) {
                return Err(invalid(format!("required part `{name}` missing from manifest")));
            }
        }
        let targets: BTreeSet<_> = self.targets.iter().map(|t| t.target.as_str()).collect();
        if targets.len() != self.targets.len() || targets != selected {
            return Err(invalid("target list mismatch"));
        }
        for &(path, id) in SCRIPTS {
            if targets.contains(id) && !names.contains(path) {
                return Err(invalid(format!("incomplete target: {id}")));
            }
        }
        Ok(names)
    }
}

/// Write an ftree container. STEP bytes and optional generated parts are supplied by the caller.
pub fn write(path: &Path, tree: &FeatureTree, step: &[u8], scripts: &Scripts) -> Result<(), format::FormatError> {
    fs::write(path, encode(tree, step, scripts, limits())?).map_err(invalid)
}

fn encode(tree: &FeatureTree, step: &[u8], scripts: &Scripts, budget: Limits) -> Result<Vec<u8>, format::FormatError> {
    let measure = scripts.measure.clone().ok_or_else(|| invalid("missing STEP measure"))?;
    if scripts.solidcraft_commit.is_empty() || scripts.solidcraft_kernel.is_empty() {
        return Err(invalid("missing SolidCraft generator metadata"));
    }
    let tree_json = serde_json_canonicalizer::to_vec(tree).map_err(invalid)?;
    let tree_sha256 = zip_container::digest(&tree_json);
    let mut parts = Vec::new();
    let mut writer = Writer::new(budget);
    for (name, bytes) in [("tree.json", tree_json.as_slice()), ("model.step", step)]
        .into_iter()
        .chain(scripts.parts.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())))
    {
        let (part_role, target) = identity(name)?;
        writer.part(name, bytes, true)?;
        parts.push(ManifestPart {
            path: name.into(),
            role: part_role,
            target: target.map(str::to_owned),
            sha256: zip_container::digest(bytes),
            bytes: bytes.len() as u64,
            from_tree_sha256: (name != "tree.json").then(|| tree_sha256.clone()),
        });
    }
    let manifest = Manifest {
        container: "ftree-container/1".into(),
        schema: "ftree-tree/1".into(),
        parts,
        tree_sha256,
        generator: Generator {
            name: "ftree".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            solidcraft_commit: scripts.solidcraft_commit.clone(),
            solidcraft_kernel: scripts.solidcraft_kernel.clone(),
        },
        measure,
        targets: scripts.targets.clone(),
    };
    manifest.validate()?;
    let manifest_json = serde_json::to_vec(&manifest).map_err(invalid)?;
    writer.part("manifest.json", &manifest_json, false)?;
    let bytes = writer.finish()?;
    (budget.check_size)(bytes.len() as u64).map_err(invalid)?;
    Ok(bytes)
}

/// Read and verify every part before returning the tree and payloads.
pub fn read(path: &Path) -> Result<Container, format::FormatError> {
    let file = fs::File::open(path).map_err(invalid)?;
    read_with(file, limits())
}

fn read_with(file: impl std::io::Read + std::io::Seek, budget: Limits) -> Result<Container, format::FormatError> {
    let mut reader = Reader::new(file, budget)?;
    let manifest_json = reader.limited_part("manifest.json", MANIFEST_LIMIT)?;
    let raw: serde_json::Value = serde_json::from_slice(&manifest_json).map_err(invalid)?;
    if raw["container"] != "ftree-container/1" {
        return Err(invalid("unsupported container version"));
    }
    if raw["schema"] != "ftree-tree/1" {
        return Err(invalid("unsupported tree schema"));
    }
    let manifest: Manifest = serde_json::from_slice(&manifest_json).map_err(invalid)?;
    let declared = manifest.validate()?;
    let mut warnings = Vec::new();
    unknown_fields(&raw, &serde_json::to_value(&manifest).map_err(invalid)?, "", &mut warnings);
    let names: BTreeSet<_> = reader.part_names().into_iter().collect();
    for &name in &declared {
        if !names.contains(name) {
            return Err(invalid(format!("required part `{name}` missing from archive")));
        }
    }
    if let Some(name) = names.iter().find(|n| n.as_str() != "manifest.json" && !declared.contains(n.as_str())) {
        return Err(invalid(format!("unlisted part: {name}")));
    }
    let mut stale = Vec::new();
    let mut tree_json = Vec::new();
    let mut step = Vec::new();
    let mut scripts = BTreeMap::new();
    for part in &manifest.parts {
        let bytes = reader.limited_part(&part.path, (budget.part_limit)(&part.path))?;
        if bytes.len() as u64 != part.bytes {
            return Err(invalid(format!("part size mismatch: {}", part.path)));
        }
        if zip_container::digest(&bytes) != part.sha256 {
            return Err(invalid(format!("part hash mismatch: {}", part.path)));
        }
        if part.role != Role::Tree {
            let source = part.from_tree_sha256.as_deref().ok_or_else(|| invalid(format!("missing from_tree_sha256: {}", part.path)))?;
            if source != manifest.tree_sha256 {
                stale.push(part.path.clone());
            }
        }
        match part.path.as_str() {
            "tree.json" => tree_json = bytes,
            "model.step" => step = bytes,
            _ => {
                scripts.insert(part.path.clone(), bytes);
            }
        }
    }
    if zip_container::digest(&tree_json) != manifest.tree_sha256 {
        return Err(invalid("tree hash mismatch"));
    }
    #[derive(Deserialize)]
    struct Header<'a> {
        schema: &'a str,
    }
    if serde_json::from_slice::<Header>(&tree_json).map_err(invalid)?.schema != manifest.schema {
        return Err(invalid("tree schema mismatch"));
    }
    let tree: FeatureTree = serde_json::from_slice(&tree_json).map_err(invalid)?;
    if serde_json_canonicalizer::to_vec(&tree).map_err(invalid)? != tree_json {
        return Err(invalid("tree JSON is not canonical"));
    }
    Ok(Container { tree, tree_json, step, scripts, manifest, warnings, stale })
}

// Compare only the fields represented by the typed manifest, including array elements.
fn unknown_fields(raw: &serde_json::Value, known: &serde_json::Value, path: &str, warnings: &mut Vec<String>) {
    use serde_json::Value;
    match (raw, known) {
        (Value::Object(input), Value::Object(fields)) => {
            for (key, item) in input {
                let child = format!("{path}/{key}");
                if let Some(field) = fields.get(key) {
                    unknown_fields(item, field, &child, warnings);
                } else {
                    warnings.push(format!("unknown manifest field: {child}"));
                }
            }
        }
        (Value::Array(input), Value::Array(fields)) => {
            for (i, (item, field)) in input.iter().zip(fields).enumerate() {
                unknown_fields(item, field, &format!("{path}/{i}"), warnings);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    type TestResult = Result<(), Box<dyn std::error::Error>>;
    fn archive(count: usize) -> Result<Vec<u8>, format::FormatError> {
        let mut writer = Writer::new(Limits { max_entries: 10001, ..limits() });
        for i in 0..count {
            writer.part(&format!("part{i}"), b"abc", false)?;
        }
        writer.finish()
    }
    #[test]
    fn directory_count() -> TestResult {
        let reader = Reader::new(Cursor::new(archive(10000)?), limits())?;
        assert_eq!(reader.part_names().len(), 10000);
        let err = Reader::new(Cursor::new(archive(10001)?), limits()).err().ok_or("accepted excess entries")?;
        assert!(err.to_string().contains("too many entries"));
        Ok(())
    }
    #[test]
    fn small_budgets() -> TestResult {
        let bytes = archive(2)?;
        let base = limits();
        for (budget, msg) in [
            (Limits { part_limit: |_| 2, ..base }, "3 bytes unpacked; the limit is 2 bytes"),
            (Limits { max_expanded: || 5, ..base }, "6 bytes unpacked; the limit is 5 bytes"),
            (Limits { check_size: tiny_file, ..base }, "container too large"),
        ] {
            let err = read_with(Cursor::new(&bytes), budget).unwrap_err().to_string();
            assert!(err.contains(msg), "{err}");
        }
        Ok(())
    }
    fn tiny_file(n: u64) -> Result<(), String> {
        if n > 100 { Err("container too large".into()) } else { Ok(()) }
    }
    #[test]
    fn complete_container_limits() -> TestResult {
        let tree = serde_json::from_str(include_str!("../../../fixtures/lid.tree.json"))?;
        let s = Scripts {
            measure: Some(Measure { bodies: 1, volume_mm3: 1., bbox_mm: [1.; 3] }),
            solidcraft_commit: "test".into(),
            solidcraft_kernel: "test".into(),
            ..Scripts::default()
        };
        let cap = Limits { max_entries: 3, ..limits() };
        let bytes = encode(&tree, b"step", &s, cap)?;
        read_with(Cursor::new(&bytes), cap)?;
        let err = read_with(Cursor::new(&bytes), Limits { max_entries: 2, ..cap }).unwrap_err();
        assert!(err.to_string().contains("too many entries"));
        let err = encode(&tree, b"step", &s, Limits { check_size: tiny_file, ..cap }).unwrap_err();
        assert!(err.to_string().contains("container too large"));
        Ok(())
    }
    #[test]
    fn production_budgets() {
        let budget = limits();
        assert_eq!(budget.max_entries, 10_000);
        assert_eq!((budget.part_limit)("manifest.json"), 64 << 10);
        assert_eq!((budget.part_limit)("tree.json"), 64 << 20);
        assert_eq!((budget.part_limit)("model.step"), 256 << 20);
        assert_eq!((budget.max_expanded)(), 512 << 20);
        assert!((budget.check_size)(512 << 20).is_ok());
        assert_eq!((budget.check_size)((512 << 20) + 1), Err("container too large".into()));
    }
}
