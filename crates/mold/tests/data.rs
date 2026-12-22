//! Checks the maker data in `data/`: every required field is present, every known value has a
//! unit and a maker source (URL, page, table, evidence), every unknown value names the step that
//! obtains it, and each file says whom its values come from.

use serde_json::{Map, Value};
use std::path::PathBuf;

const SCHEMA: &str = "solidcraft-mold-data/1";
const UNITS: &[&str] = &["mm", "in", "kN", "size-code"];

const MACHINE_FIELDS: &[&str] = &[
    "tie_bar_spacing",
    "tie_bar_diameter",
    "mold_height_min",
    "mold_height_max",
    "platen_size",
    "opening_stroke",
    "ejector_stroke",
    "ejector_force",
    "moving_platen_holes",
    "ejector_hole_diameter",
    "ejector_pattern",
    "nozzle_radius",
    "locating_ring_diameter",
];

const MOLD_BASE_FIELDS: &[&str] = &[
    "catalog_sizes",
    "quick_ship_sizes",
    "stocked_sizes",
    "plate_thicknesses",
    "rail_heights",
    "locating_ring_diameter",
    "sprue_radius",
    "ejector_pattern",
];

fn load(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn str_of<'a>(v: &'a Value, key: &str, ctx: &str) -> &'a str {
    let s = v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("{ctx}: `{key}` missing or not text"));
    assert!(!s.trim().is_empty(), "{ctx}: `{key}` is empty");
    s
}

fn fields(doc: &Value) -> &Map<String, Value> {
    doc.get("fields").and_then(Value::as_object).expect("`fields` object")
}

fn host(url: &str) -> &str {
    let rest = url.strip_prefix("https://").unwrap_or_else(|| panic!("{url}: not https"));
    rest.split('/').next().unwrap_or("")
}

/// The rules every data file keeps, whatever its kind.
fn check_file(name: &str, kind: &str, required: &[&str], maker_hosts: &[&str]) {
    let doc = load(name);
    assert_eq!(doc.get("schema").and_then(Value::as_str), Some(SCHEMA), "{name}: schema");
    assert_eq!(doc.get("kind").and_then(Value::as_str), Some(kind), "{name}: kind");
    str_of(&doc, "maker", name);
    str_of(&doc, "model", name);

    // Attribution: whose facts these are, and that only the values are taken.
    let attribution = doc.get("attribution").unwrap_or_else(|| panic!("{name}: attribution missing"));
    str_of(attribution, "publisher", name);
    str_of(attribution, "note", name);

    // Sources: maker hosts only; an archived copy names the maker URL it copies.
    let sources = doc.get("sources").and_then(Value::as_array).expect("`sources` array");
    assert!(!sources.is_empty(), "{name}: no sources");
    let mut ids = Vec::new();
    for s in sources {
        let id = str_of(s, "id", name);
        let url = str_of(s, "url", name);
        let h = host(url);
        assert!(maker_hosts.iter().any(|m| h == *m || h.ends_with(&format!(".{m}"))), "{name}: source {id} host {h} is not a maker host");
        str_of(s, "title", name);
        let sha = str_of(s, "sha256", name);
        assert!(sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()), "{name}: source {id} sha256");
        if let Some(archived) = s.get("archived_url").and_then(Value::as_str) {
            assert!(archived.starts_with("https://web.archive.org/web/"), "{name}: {id} archive host");
            assert!(archived.ends_with(url), "{name}: {id} archive is not of {url}");
        }
        assert!(!ids.contains(&id), "{name}: source id {id} twice");
        ids.push(id);
    }

    let f = fields(&doc);
    for key in required {
        assert!(f.contains_key(*key), "{name}: required field `{key}` missing");
    }
    let mut used = Vec::new();
    for (key, field) in f {
        let ctx = format!("{name}: {key}");
        match field.get("status").and_then(Value::as_str) {
            Some("known") => {
                let value = field.get("value").unwrap_or_else(|| panic!("{ctx}: known without value"));
                assert!(!value.is_null(), "{ctx}: null value");
                let unit = str_of(field, "unit", &ctx);
                assert!(UNITS.contains(&unit), "{ctx}: unit {unit} not one of {UNITS:?}");
                let source = str_of(field, "source", &ctx);
                assert!(ids.contains(&source), "{ctx}: source {source} not in sources");
                str_of(field, "page", &ctx);
                str_of(field, "table", &ctx);
                str_of(field, "evidence", &ctx);
                used.push(source);
            }
            Some("unknown") => {
                assert!(field.get("value").is_none(), "{ctx}: unknown must carry no value");
                let step = str_of(field, "obtain", &ctx);
                assert!(step.len() >= 30, "{ctx}: `obtain` must name a concrete step");
            }
            other => panic!("{ctx}: status {other:?} is neither known nor unknown"),
        }
        assert!(field.get("derived_from").is_none(), "{ctx}: values are read, never derived");
    }
    for id in &ids {
        assert!(used.contains(id), "{name}: source {id} is listed but no field uses it");
    }
}

fn known(doc: &Value, key: &str) -> (Value, String) {
    let field = &fields(doc)[key];
    assert_eq!(field["status"], "known", "{key} should be known");
    (field["value"].clone(), field["unit"].as_str().unwrap_or("").to_owned())
}

#[test]
fn haitian_ma1200iii_400_keeps_the_data_rules() {
    check_file("haitian-ma1200iii-400.json", "machine", MACHINE_FIELDS, &["haitian.co.uk", "haitianpm.com"]);
}

#[test]
fn dme_a_series_keeps_the_data_rules() {
    check_file("dme-a-series.json", "mold-base", MOLD_BASE_FIELDS, &["dme.net"]);
}

#[test]
fn haitian_values_match_the_maker_table_and_units() {
    let doc = load("haitian-ma1200iii-400.json");
    assert_eq!(doc["model"], "MA1200III/400");
    assert_eq!(known(&doc, "tie_bar_spacing"), (serde_json::json!([410, 410]), "mm".into()));
    assert_eq!(known(&doc, "mold_height_min"), (serde_json::json!(150), "mm".into()));
    assert_eq!(known(&doc, "mold_height_max"), (serde_json::json!(450), "mm".into()));
    assert_eq!(known(&doc, "opening_stroke"), (serde_json::json!(360), "mm".into()));
    assert_eq!(known(&doc, "platen_size"), (serde_json::json!([615, 615]), "mm".into()));
    assert_eq!(known(&doc, "nozzle_radius"), (serde_json::json!(10), "mm".into()));
    assert_eq!(known(&doc, "locating_ring_diameter"), (serde_json::json!(100), "mm".into()));
    assert_eq!(known(&doc, "ejector_force"), (serde_json::json!(33), "kN".into()));
    let holes = serde_json::json!({"count": 4, "diameter": 28, "spacing_horizontal": 200, "spacing_vertical": 200});
    assert_eq!(known(&doc, "moving_platen_holes"), (holes, "mm".into()));
    // The sheet labels no hole as an ejector hole, so neither field may claim one.
    assert_eq!(fields(&doc)["ejector_pattern"]["status"], "unknown");
    assert_eq!(fields(&doc)["ejector_hole_diameter"]["status"], "unknown");
}

#[test]
fn dme_tells_catalog_sizes_from_quick_ship_and_stock() {
    let doc = load("dme-a-series.json");
    let (catalog, unit) = known(&doc, "catalog_sizes");
    assert_eq!(unit, "in");
    let catalog = catalog.as_array().expect("catalog list");
    assert_eq!(catalog.len(), 43, "the catalog lists 43 A-series sizes");
    let names: Vec<&str> = catalog.iter().filter_map(|s| s["size"].as_str()).collect();
    for s in catalog {
        let w = s["width"].as_f64().expect("width");
        let l = s["length"].as_f64().expect("length");
        assert!(w > 0.0 && l > 0.0, "{s}: width and length");
    }
    let (quick, _) = known(&doc, "quick_ship_sizes");
    let quick = quick.as_array().expect("quick-ship list");
    assert_eq!(quick.len(), 23, "23 XPress sizes");
    for q in quick {
        let q = q.as_str().expect("size name");
        assert!(names.contains(&q), "quick-ship size {q} is not a catalog size");
    }
    // Shipping fast is a maker promise, not stock on hand: stock stays unknown until checked.
    assert_eq!(fields(&doc)["stocked_sizes"]["status"], "unknown");
}
