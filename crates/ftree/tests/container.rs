use ftree::{FeatureTree, Measure, Scripts, read, write};
use std::path::Path;

fn tree() -> FeatureTree {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lid.tree.json");
    serde_json::from_slice(&std::fs::read(path).expect("fixture")).expect("tree")
}

fn scripts() -> Scripts {
    Scripts {
        measure: Some(Measure { bodies: 1, volume_mm3: 1.0, bbox_mm: [1.0; 3] }),
        solidcraft_commit: "test-commit".into(),
        solidcraft_kernel: "test-kernel".into(),
        ..Scripts::default()
    }
}

#[test]
fn round_trip_and_deterministic_tree() {
    let a = temp_path("round-a");
    let b = temp_path("round-b");
    let tree = tree();
    write(&a, &tree, b"placeholder STEP", &scripts()).expect("write a");
    write(&b, &tree, b"placeholder STEP", &scripts()).expect("write b");
    let first = read(&a).expect("read a");
    let second = read(&b).expect("read b");
    assert_eq!(first.tree, tree);
    assert_eq!(first.tree_json, second.tree_json);
    assert_eq!(first.manifest.tree_sha256, second.manifest.tree_sha256);
}

#[test]
fn tamper_and_stale_parts_fail() {
    let path = temp_path("tamper");
    write(&path, &tree(), b"placeholder STEP", &scripts()).expect("write");
    let original = entries(&path);
    for index in 0..original.len() {
        let mut parts = original.clone();
        parts[index].1[0] ^= 1;
        replace(&path, &parts);
        assert!(read(&path).is_err(), "tampered part {}", parts[index].0);
    }

    write(&path, &tree(), b"placeholder STEP", &scripts()).expect("write");
    let mut entries = entries(&path);
    let manifest = entries.iter_mut().find(|(name, _)| name == "manifest.json").expect("manifest");
    let mut value: serde_json::Value = serde_json::from_slice(&manifest.1).expect("manifest JSON");
    value["parts"][1]["from_tree_sha256"] = serde_json::Value::String("0".repeat(64));
    manifest.1 = serde_json::to_vec(&value).expect("JSON");
    replace(&path, &entries);
    assert!(read(&path).unwrap_err().to_string().contains("stale"));
}

#[test]
fn malformed_archives_fail_and_unknown_field_warns() {
    let path = temp_path("malformed");
    write(&path, &tree(), b"placeholder STEP", &scripts()).expect("write");
    let original = entries(&path);
    let mut missing = original.clone();
    missing.retain(|(name, _)| name != "model.step");
    replace(&path, &missing);
    assert!(read(&path).is_err());
    let mut traversal = original.clone();
    traversal.push(("../bad".into(), vec![1]));
    replace(&path, &traversal);
    assert!(read(&path).is_err());
    let mut duplicate = original.clone();
    duplicate.push(("tree.jsox".into(), original[0].1.clone()));
    replace(&path, &duplicate);
    let mut raw = std::fs::read(&path).expect("read ZIP");
    for index in 0..raw.len().saturating_sub(8) {
        if raw.get(index..index + 9) == Some(b"tree.jsox") {
            raw[index..index + 9].copy_from_slice(b"tree.json");
        }
    }
    std::fs::write(&path, raw).expect("write duplicate ZIP");
    assert!(read(&path).is_err());
    let mut excessive = original.clone();
    excessive.extend((0..10_001).map(|n| (format!("extra/{n}"), vec![])));
    replace(&path, &excessive);
    assert!(read(&path).is_err());
    let mut oversized = original.clone();
    oversized.iter_mut().find(|(name, _)| name == "manifest.json").expect("manifest").1 = vec![b' '; 65_537];
    replace(&path, &oversized);
    assert!(read(&path).is_err());
    for (key, value) in [("container", "ftree-container/2"), ("extra", "ignored")] {
        let mut changed = original.clone();
        let manifest = changed.iter_mut().find(|(name, _)| name == "manifest.json").expect("manifest");
        let mut json: serde_json::Value = serde_json::from_slice(&manifest.1).expect("JSON");
        json[key] = value.into();
        manifest.1 = serde_json::to_vec(&json).expect("JSON");
        replace(&path, &changed);
        if key == "container" {
            assert!(read(&path).is_err());
        } else {
            assert!(!read(&path).expect("read").warnings.is_empty());
        }
    }
}

fn entries(path: &Path) -> Vec<(String, Vec<u8>)> {
    let file = std::fs::File::open(path).expect("open");
    let mut archive = zip::ZipArchive::new(file).expect("ZIP");
    (0..archive.len())
        .map(|n| {
            let mut part = archive.by_index(n).expect("part");
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut part, &mut bytes).expect("bytes");
            (part.name().expect("name").to_string(), bytes)
        })
        .collect()
}

fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ftree-container-{label}-{}.zip", std::process::id()))
}

fn replace(path: &Path, parts: &[(String, Vec<u8>)]) {
    let file = std::fs::File::create(path).expect("create");
    let mut zip = zip::ZipWriter::new(file);
    for (name, bytes) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        std::io::Write::write_all(&mut zip, bytes).expect("write");
    }
    zip.finish().expect("finish");
}
