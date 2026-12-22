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
    if name == "manifest.json" { MANIFEST_LIMIT } else { PART_LIMIT }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub path: String,
    pub role: String,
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
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub container: String,
    pub schema: String,
    pub parts: Vec<Part>,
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
    pub warnings: Vec<String>,
}

fn invalid(message: impl std::fmt::Display) -> format::FormatError {
    format::FormatError::Invalid(message.to_string())
}

fn role(path: &str) -> Option<&'static str> {
    match path {
        "tree.json" => Some("tree"),
        "model.step" => Some("step"),
        "native/design.sc" => Some("native"),
        "cache/thumbnail.png" => Some("thumbnail"),
        p if p.starts_with("scripts/") => Some("script"),
        _ => None,
    }
}

/// Write an ftree container. STEP bytes and optional generated parts are supplied by the caller.
pub fn write(path: &Path, tree: &FeatureTree, step: &[u8], scripts: &Scripts) -> Result<(), format::FormatError> {
    let measure = scripts.measure.clone().ok_or_else(|| invalid("missing STEP measure"))?;
    if scripts.solidcraft_commit.is_empty() || scripts.solidcraft_kernel.is_empty() {
        return Err(invalid("missing SolidCraft generator metadata"));
    }
    let tree_json = serde_json_canonicalizer::to_vec(tree).map_err(invalid)?;
    let tree_sha256 = zip_container::digest(&tree_json);
    let mut parts = Vec::new();
    let mut writer = Writer::new(limits());
    for (name, bytes, target) in std::iter::once(("tree.json", tree_json.as_slice(), None))
        .chain(std::iter::once(("model.step", step, None)))
        .chain(scripts.parts.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice(), name.strip_prefix("scripts/").map(str::to_owned))))
    {
        let part_role = role(name).ok_or_else(|| invalid(format!("invalid part: {name}")))?;
        if name.split('/').any(|s| s.is_empty() || s == "." || s == "..") || name.contains('\\') {
            return Err(invalid("invalid part path"));
        }
        if name == "manifest.json" || parts.iter().any(|p: &Part| p.path == name) {
            return Err(invalid("duplicate part"));
        }
        writer.part(name, bytes, true)?;
        parts.push(Part {
            path: name.into(),
            role: part_role.into(),
            target,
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
    let manifest_json = serde_json::to_vec(&manifest).map_err(invalid)?;
    writer.part("manifest.json", &manifest_json, false)?;
    fs::write(path, writer.finish()?).map_err(invalid)
}

/// Read and verify every part before returning the tree and payloads.
pub fn read(path: &Path) -> Result<Container, format::FormatError> {
    let file = fs::File::open(path).map_err(invalid)?;
    let mut reader = Reader::new(file, limits())?;
    let manifest_json = reader.limited_part("manifest.json", MANIFEST_LIMIT)?;
    let raw: serde_json::Value = serde_json::from_slice(&manifest_json).map_err(invalid)?;
    let known = ["container", "schema", "parts", "tree_sha256", "generator", "measure", "targets"];
    let warnings = raw
        .as_object()
        .ok_or_else(|| invalid("manifest is not an object"))?
        .keys()
        .filter(|key| !known.contains(&key.as_str()))
        .map(|key| format!("unknown manifest field: {key}"))
        .collect();
    let manifest: Manifest = serde_json::from_value(raw).map_err(invalid)?;
    if manifest.container != "ftree-container/1" || manifest.schema != "ftree-tree/1" {
        return Err(invalid("unsupported container or tree schema version"));
    }
    let names: BTreeSet<_> = reader.part_names().into_iter().collect();
    let declared: BTreeSet<_> = manifest.parts.iter().map(|p| p.path.as_str()).collect();
    if declared.len() != manifest.parts.len()
        || !declared.contains("tree.json")
        || !declared.contains("model.step")
        || names.len() != declared.len() + 1
        || !names.contains("manifest.json")
        || declared.iter().any(|p| !names.contains(*p))
    {
        return Err(invalid("missing, duplicate, or unlisted part"));
    }
    let mut tree_json = Vec::new();
    let mut step = Vec::new();
    let mut scripts = BTreeMap::new();
    for part in &manifest.parts {
        if role(&part.path) != Some(part.role.as_str()) {
            return Err(invalid("part role mismatch"));
        }
        if part.path != "tree.json" && part.from_tree_sha256.as_deref() != Some(&manifest.tree_sha256) {
            return Err(invalid(format!("stale part: {}", part.path)));
        }
        let bytes = reader.limited_part(&part.path, PART_LIMIT)?;
        if bytes.len() as u64 != part.bytes || zip_container::digest(&bytes) != part.sha256 {
            return Err(invalid(format!("part hash or size mismatch: {}", part.path)));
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
    let tree: FeatureTree = serde_json::from_slice(&tree_json).map_err(invalid)?;
    if serde_json_canonicalizer::to_vec(&tree).map_err(invalid)? != tree_json {
        return Err(invalid("tree JSON is not canonical"));
    }
    Ok(Container { tree, tree_json, step, scripts, manifest, warnings })
}
