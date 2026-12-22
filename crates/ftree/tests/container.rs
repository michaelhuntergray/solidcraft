use ftree::{FeatureTree, Generator, ManifestPart, Measure, Role, Scripts, Status, Target, read, write};
use serde_json::{Value, json};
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
        parts: ["scripts/fusion.py", "scripts/onshape.fs", "scripts/onshape.rest.json", "native/design.sc", "cache/thumbnail.png"]
            .into_iter()
            .map(|n| (n.into(), n.as_bytes().to_vec()))
            .collect(),
        targets: ["fusion", "onshape"].map(|n| Target { target: n.into(), status: Status::Golden }).to_vec(),
    }
}

#[test]
fn round_trip_and_deterministic_tree() {
    let a = temp_path("round-a");
    let b = temp_path("round-b");
    let tree = tree();
    write(&a, &tree, b"placeholder STEP", &scripts()).expect("write a");
    write(&b, &tree, b"placeholder STEP", &scripts()).expect("write b");
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    let first = read(&a).expect("read a");
    let second = read(&b).expect("read b");
    assert_eq!(first.tree, tree);
    assert_eq!(first.tree_json, second.tree_json);
    assert_eq!(first.manifest.tree_sha256, second.manifest.tree_sha256);
}

type Entries = Vec<(String, Vec<u8>)>;

fn fixture(label: &str) -> (std::path::PathBuf, Entries) {
    let path = temp_path(label);
    write(&path, &tree(), b"placeholder STEP", &scripts()).unwrap();
    let parts = entries(&path);
    (path, parts)
}

fn payload<'a>(parts: &'a mut Entries, name: &str) -> &'a mut Vec<u8> {
    &mut parts.iter_mut().find(|p| p.0 == name).unwrap().1
}

fn edit(parts: &mut Entries, change: impl FnOnce(&mut Value)) {
    let bytes = payload(parts, "manifest.json");
    let mut m: Value = serde_json::from_slice(bytes).unwrap();
    change(&mut m);
    *bytes = serde_json::to_vec(&m).unwrap();
}

fn refused(path: &Path, expected: &str) {
    let err = read(path).unwrap_err().to_string();
    assert!(err.contains(expected), "expected {expected}, got {err}");
}

#[test]
fn optional_parts_and_targets_round_trip() {
    let (path, _) = fixture("optional");
    let c = read(&path).unwrap();
    let _: &Generator = &c.manifest.generator;
    assert_eq!(c.scripts, scripts().parts);
    assert_eq!(c.manifest.targets, scripts().targets);
    assert!(c.stale.is_empty());
    for (name, role, target) in [
        ("native/design.sc", Role::Native, None),
        ("cache/thumbnail.png", Role::Thumbnail, None),
        ("scripts/fusion.py", Role::Script, Some("fusion")),
        ("scripts/onshape.fs", Role::Script, Some("onshape")),
        ("scripts/onshape.rest.json", Role::Script, Some("onshape")),
    ] {
        let part: &ManifestPart = c.manifest.parts.iter().find(|p| p.path == name).unwrap();
        assert_eq!((part.role, part.target.as_deref()), (role, target));
        assert_eq!(part.from_tree_sha256.as_ref(), Some(&c.manifest.tree_sha256));
    }
}

#[test]
fn every_part_is_checked() {
    let (path, original) = fixture("tamper");
    for (i, (name, _)) in original.iter().enumerate() {
        let mut parts = original.clone();
        parts[i].1[0] ^= 1;
        replace(&path, &parts);
        if name == "manifest.json" {
            refused(&path, "expected value");
        } else {
            refused(&path, &format!("part hash mismatch: {name}"));
        }
    }
}

#[test]
fn stale_parts_are_available_but_still_checked() {
    let (path, mut parts) = fixture("stale");
    edit(&mut parts, |m| {
        for p in m["parts"].as_array_mut().unwrap() {
            if p["path"] == "model.step" || p["path"] == "scripts/fusion.py" {
                p["from_tree_sha256"] = "0".repeat(64).into();
            }
        }
    });
    replace(&path, &parts);
    let c = read(&path).unwrap();
    assert_eq!(c.stale, ["model.step", "scripts/fusion.py"]);
    assert_eq!(c.scripts, scripts().parts);
    payload(&mut parts, "scripts/fusion.py")[0] ^= 1;
    replace(&path, &parts);
    refused(&path, "part hash mismatch: scripts/fusion.py");
    payload(&mut parts, "model.step").push(1);
    replace(&path, &parts);
    refused(&path, "part size mismatch: model.step");
}

#[test]
fn missing_and_extra_parts() {
    let (path, original) = fixture("missing");
    for name in ["manifest.json", "tree.json", "model.step"] {
        let mut parts = original.clone();
        parts.retain(|p| p.0 != name);
        replace(&path, &parts);
        refused(&path, &format!("required part `{name}`"));
    }
    let mut parts = original.clone();
    parts.push(("extra".into(), vec![]));
    replace(&path, &parts);
    refused(&path, "unlisted part: extra");
    let mut parts = original;
    edit(&mut parts, |m| {
        let list = m["parts"].as_array_mut().unwrap();
        list.push(list[0].clone());
    });
    replace(&path, &parts);
    refused(&path, "duplicate manifest part: tree.json");
}

#[test]
fn duplicate_zip_name() {
    let (path, mut duplicate) = fixture("duplicate");
    duplicate.push(("tree.jsox".into(), vec![]));
    replace(&path, &duplicate);
    let mut raw = std::fs::read(&path).unwrap();
    let mut count = 0;
    for index in 0..raw.len().saturating_sub(8) {
        if raw.get(index..index + 9) == Some(b"tree.jsox") {
            raw[index..index + 9].copy_from_slice(b"tree.json");
            count += 1;
        }
    }
    assert_eq!(count, 2);
    std::fs::write(&path, raw).unwrap();
    refused(&path, "duplicate entries");
}

const BAD_NAMES: &[&str] = &[
    "../bad",
    "scripts/../x",
    "/etc/x",
    "scripts\\x",
    "scripts//x",
    "scripts/./x",
    "TREE.JSON",
    "Scripts/fusion.py",
    "scripts/Fusion.py",
    "scripts/CON",
    "scripts/x:y",
    "scripts/other.py",
];

#[test]
fn reject_listed_bad_paths() {
    let (path, original) = fixture("paths");
    for &name in BAD_NAMES {
        let mut parts = original.clone();
        let fusion = "scripts/fusion.py";
        parts.iter_mut().find(|p| p.0 == fusion).unwrap().0 = name.into();
        edit(&mut parts, |m| m["parts"].as_array_mut().unwrap().iter_mut().find(|p| p["path"] == fusion).unwrap()["path"] = name.into());
        replace(&path, &parts);
        refused(
            &path,
            if name.contains('\\') || name.split('/').any(|s| matches!(s, "" | "." | "..")) { "invalid archive entry" } else { "invalid part path" },
        );
    }
}

#[test]
fn reject_bad_write_paths() {
    for &name in BAD_NAMES {
        let mut s = scripts();
        s.parts.insert(name.into(), vec![1]);
        let err = write(&temp_path("bad-write"), &tree(), b"step", &s).unwrap_err();
        assert!(err.to_string().contains("invalid part path"), "{name}: {err}");
    }
}

#[test]
fn valid_manifest_boundary() {
    let (path, mut parts) = fixture("boundary");
    payload(&mut parts, "manifest.json").resize(65536, b' ');
    replace(&path, &parts);
    read(&path).unwrap();
    payload(&mut parts, "manifest.json").push(b' ');
    replace(&path, &parts);
    refused(&path, "65537 bytes unpacked; the limit is 65536 bytes");
}

#[test]
fn versions_precede_shape() {
    let (path, original) = fixture("versions");
    for (key, tag, error) in
        [("container", "ftree-container/2", "unsupported container version"), ("schema", "ftree-tree/2", "unsupported tree schema")]
    {
        let mut parts = original.clone();
        edit(&mut parts, |m| {
            m[key] = tag.into();
            m["parts"] = json!({});
        });
        replace(&path, &parts);
        refused(&path, error);
    }
}

#[test]
fn nested_unknown_fields_warn() {
    let (path, mut parts) = fixture("warnings");
    let paths = ["", "/generator", "/measure", "/parts/0", "/targets/0"];
    edit(&mut parts, |m| {
        for p in paths {
            m.pointer_mut(p).unwrap()["future"] = true.into();
        }
    });
    replace(&path, &parts);
    let warnings = read(&path).unwrap().warnings;
    for p in paths {
        assert!(warnings.contains(&format!("unknown manifest field: {p}/future")), "{warnings:?}");
    }
}

#[test]
fn measure_must_be_valid() {
    for v in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        for bbox in [true, false] {
            let mut s = scripts();
            let m = s.measure.as_mut().unwrap();
            if v == 0.0 {
                m.bodies = 0;
            } else if bbox {
                m.bbox_mm[2] = v;
            } else {
                m.volume_mm3 = v;
            }
            assert!(write(&temp_path("measure"), &tree(), b"step", &s).unwrap_err().to_string().contains("invalid measure"));
        }
    }
}

#[test]
fn target_and_role_checks() {
    let (path, original) = fixture("targets");
    for (pointer, v, error) in [
        ("/targets", json!([]), "target list mismatch"),
        ("/targets/0/status", json!("banana"), "unknown variant `banana`"),
        ("/parts/0/role", json!("bad"), "unknown variant `bad`"),
        ("/parts/0/role", json!("step"), "part role mismatch"),
    ] {
        let mut parts = original.clone();
        edit(&mut parts, |m| *m.pointer_mut(pointer).unwrap() = v);
        replace(&path, &parts);
        refused(&path, error);
    }
    let mut parts = original.clone();
    edit(&mut parts, |m| m["parts"][0]["target"] = json!("fusion"));
    replace(&path, &parts);
    refused(&path, "part target mismatch: tree.json");
    let mut parts = original;
    edit(&mut parts, |m| {
        m["parts"].as_array_mut().unwrap().iter_mut().find(|p| p["path"] == "scripts/fusion.py").unwrap()["target"] = "fusion.py".into()
    });
    replace(&path, &parts);
    refused(&path, "part target mismatch: scripts/fusion.py");
}

#[test]
fn writer_requires_matching_targets() {
    let mut s = scripts();
    s.targets.clear();
    assert!(write(&temp_path("missing-target"), &tree(), b"step", &s).unwrap_err().to_string().contains("target list mismatch"));
    let mut s = scripts();
    s.parts.remove("scripts/onshape.fs");
    assert!(write(&temp_path("incomplete"), &tree(), b"step", &s).unwrap_err().to_string().contains("incomplete target"));
}

#[test]
fn jcs_bytes_and_independent_tree_hash() {
    let (path, original) = fixture("jcs");
    let text = String::from_utf8(read(&path).unwrap().tree_json).unwrap();
    assert!(text.starts_with(r#"{"features":["#));
    assert!(text.contains(r#""part":{"material":"HDPE","name":"lid","pull":[0,0,1]}"#));
    for (bytes, error) in [
        (format!(" {text}"), "tree JSON is not canonical"),
        (text.replace("ftree-tree/1", "ftree-tree/2"), "tree schema mismatch"),
        (text.replace("lid", "cap"), "tree hash mismatch"),
    ] {
        assert_ne!(bytes, text);
        let mut parts = original.clone();
        *payload(&mut parts, "tree.json") = bytes.as_bytes().to_vec();
        let hash = format::container::digest(bytes.as_bytes());
        edit(&mut parts, |m| {
            m["parts"][0]["sha256"] = hash.clone().into();
            m["parts"][0]["bytes"] = bytes.len().into();
            if error != "tree hash mismatch" {
                m["tree_sha256"] = hash.clone().into();
                for p in m["parts"].as_array_mut().unwrap().iter_mut().skip(1) {
                    p["from_tree_sha256"] = hash.clone().into();
                }
            }
        });
        replace(&path, &parts);
        refused(&path, error);
    }
}

#[test]
fn streamed_size_overrun() {
    let (path, _) = fixture("overrun");
    let mut raw = std::fs::read(&path).unwrap();
    let pos = raw.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    raw[pos + 24..pos + 28].copy_from_slice(&4u32.to_le_bytes());
    std::fs::write(&path, raw).unwrap();
    refused(&path, "File is larger than its declared uncompressed size");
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
