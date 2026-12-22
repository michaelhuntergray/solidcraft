//! Checks the maker data in `data/`: every required field is present, every known value has a
//! unit and a maker source (URL, page, table, evidence), every unknown value names the step that
//! obtains it, and each file says whom its values come from.

use serde_json::{Map, Value, json};
use std::path::PathBuf;

const SCHEMA: &str = "solidcraft-mold-data/1";
const UNITS: &[&str] = &["mm", "in", "kN", "size-code"];

struct Rules {
    file: &'static str,
    kind: &'static str,
    /// Required fields, each with the unit its value has when it is known.
    fields: &'static [(&'static str, &'static str)],
    maker_hosts: &'static [&'static str],
}

const MACHINE: Rules = Rules {
    file: "haitian-ma1200iii-400.json",
    kind: "machine",
    maker_hosts: &["haitian.co.uk", "haitianpm.com"],
    fields: &[
        ("tie_bar_spacing", "mm"),
        ("tie_bar_diameter", "mm"),
        ("mold_height_min", "mm"),
        ("mold_height_max", "mm"),
        ("platen_size", "mm"),
        ("opening_stroke", "mm"),
        ("ejector_stroke", "mm"),
        ("ejector_force", "kN"),
        ("moving_platen_holes", "mm"),
        ("ejector_hole_diameter", "mm"),
        ("ejector_pattern", "mm"),
        ("nozzle_radius", "mm"),
        ("locating_ring_diameter", "mm"),
    ],
};

const MOLD_BASE: Rules = Rules {
    file: "dme-a-series.json",
    kind: "mold-base",
    maker_hosts: &["dme.net"],
    fields: &[
        ("catalog_sizes", "in"),
        ("quick_ship_sizes", "size-code"),
        ("stocked_sizes", "size-code"),
        ("plate_thicknesses", "in"),
        ("rail_heights", "in"),
        ("locating_ring_diameter", "in"),
        ("sprue_radius", "in"),
        ("ejector_pattern", "in"),
    ],
};

fn load(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text<'a>(v: &'a Value, key: &str, ctx: &str) -> Result<&'a str, String> {
    match v.get(key).and_then(Value::as_str) {
        Some(s) if !s.trim().is_empty() => Ok(s),
        _ => Err(format!("{ctx}: `{key}` missing, empty or not text")),
    }
}

fn ensure(ok: bool, why: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(why()) }
}

fn fields(doc: &Value) -> &Map<String, Value> {
    doc.get("fields").and_then(Value::as_object).expect("`fields` object")
}

/// Every number in a value, at any depth, must be a real size, force or count.
fn positive(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64().is_some_and(|x| x > 0.0),
        Value::Array(a) => a.iter().all(positive),
        Value::Object(o) => o.values().all(positive),
        _ => true,
    }
}

/// The rules every data file keeps, whatever its kind.
fn validate(doc: &Value, rules: &Rules) -> Result<(), String> {
    let name = rules.file;
    ensure(doc["schema"] == SCHEMA, || format!("{name}: schema"))?;
    ensure(doc["kind"] == rules.kind, || format!("{name}: kind"))?;
    text(doc, "maker", name)?;
    text(doc, "model", name)?;

    // Attribution: whose facts these are, and that only the values are taken.
    text(&doc["attribution"], "publisher", name)?;
    text(&doc["attribution"], "note", name)?;

    // Sources: maker hosts only; an archived copy names the maker URL it copies.
    let sources = doc["sources"].as_array().ok_or_else(|| format!("{name}: `sources` array"))?;
    ensure(!sources.is_empty(), || format!("{name}: no sources"))?;
    let mut ids = Vec::new();
    for s in sources {
        let id = text(s, "id", name)?;
        let url = text(s, "url", name)?;
        let rest = url.strip_prefix("https://").ok_or_else(|| format!("{name}: {url}: not https"))?;
        let h = rest.split('/').next().unwrap_or("");
        let maker = rules.maker_hosts.iter().any(|m| h == *m || h.ends_with(&format!(".{m}")));
        ensure(maker, || format!("{name}: source {id} host {h} is not a maker host"))?;
        text(s, "title", name)?;
        let sha = text(s, "sha256", name)?;
        ensure(sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()), || format!("{name}: source {id} sha256"))?;
        if let Some(archived) = s["archived_url"].as_str() {
            ensure(archived.starts_with("https://web.archive.org/web/"), || format!("{name}: {id} archive host"))?;
            ensure(archived.ends_with(url), || format!("{name}: {id} archive is not of {url}"))?;
        }
        ensure(!ids.contains(&id), || format!("{name}: source id {id} twice"))?;
        ids.push(id);
    }

    let f = doc["fields"].as_object().ok_or_else(|| format!("{name}: `fields` object"))?;
    for (key, _) in rules.fields {
        ensure(f.contains_key(*key), || format!("{name}: required field `{key}` missing"))?;
    }
    let mut used = Vec::new();
    for (key, field) in f {
        let ctx = format!("{name}: {key}");
        match field["status"].as_str() {
            Some("known") => {
                ensure(!field["value"].is_null(), || format!("{ctx}: known without value"))?;
                ensure(positive(&field["value"]), || format!("{ctx}: a number is not above zero"))?;
                if let Some(list) = field["value"].as_array() {
                    let mut codes = Vec::new();
                    for code in list.iter().filter_map(|v| v.as_str().or_else(|| v["size"].as_str())) {
                        ensure(!codes.contains(&code), || format!("{ctx}: size {code} twice"))?;
                        codes.push(code);
                    }
                }
                let unit = text(field, "unit", &ctx)?;
                if let Some((_, want)) = rules.fields.iter().find(|(k, _)| k == key) {
                    ensure(unit == *want, || format!("{ctx}: unit {unit}, want {want}"))?;
                }
                ensure(UNITS.contains(&unit), || format!("{ctx}: unit {unit} not one of {UNITS:?}"))?;
                let source = text(field, "source", &ctx)?;
                ensure(ids.contains(&source), || format!("{ctx}: source {source} not in sources"))?;
                text(field, "page", &ctx)?;
                text(field, "table", &ctx)?;
                text(field, "evidence", &ctx)?;
                used.push(source);
            }
            Some("unknown") => {
                ensure(field.get("value").is_none(), || format!("{ctx}: unknown must carry no value"))?;
                let step = text(field, "obtain", &ctx)?;
                ensure(step.len() >= 30, || format!("{ctx}: `obtain` must name a concrete step"))?;
            }
            other => return Err(format!("{ctx}: status {other:?} is neither known nor unknown")),
        }
        ensure(field.get("derived_from").is_none(), || format!("{ctx}: values are read, never derived"))?;
    }
    for id in &ids {
        ensure(used.contains(id), || format!("{name}: source {id} is listed but no field uses it"))?;
    }
    Ok(())
}

fn known(doc: &Value, key: &str) -> (Value, String) {
    let field = &fields(doc)[key];
    assert_eq!(field["status"], "known", "{key} should be known");
    (field["value"].clone(), field["unit"].as_str().unwrap_or("").to_owned())
}

#[test]
fn haitian_ma1200iii_400_keeps_the_data_rules() {
    validate(&load(MACHINE.file), &MACHINE).unwrap();
}

#[test]
fn dme_a_series_keeps_the_data_rules() {
    validate(&load(MOLD_BASE.file), &MOLD_BASE).unwrap();
}

/// Breaks a copy of a real file in one way and returns what the validator says.
fn rejects(rules: &Rules, edit: impl FnOnce(&mut Value), why: &str) {
    let mut doc = load(rules.file);
    edit(&mut doc);
    let got = validate(&doc, rules);
    assert!(matches!(&got, Err(e) if e.contains(why)), "want an error with `{why}`, got {got:?}");
}

#[test]
fn a_zero_number_is_rejected() {
    rejects(&MACHINE, |d| d["fields"]["tie_bar_diameter"]["value"] = json!(0), "not above zero");
    rejects(&MOLD_BASE, |d| d["fields"]["plate_thicknesses"]["value"][0] = json!(0), "not above zero");
}

#[test]
fn a_negative_number_is_rejected() {
    rejects(&MACHINE, |d| d["fields"]["moving_platen_holes"]["value"]["diameter"] = json!(-28), "not above zero");
    rejects(&MOLD_BASE, |d| d["fields"]["sprue_radius"]["value"][1] = json!(-0.75), "not above zero");
}

#[test]
fn a_missing_source_is_rejected() {
    rejects(&MACHINE, |d| d["fields"]["ejector_stroke"]["source"] = Value::Null, "`source` missing");
    rejects(&MOLD_BASE, |d| d["fields"]["rail_heights"]["source"] = json!("forum"), "not in sources");
}

#[test]
fn a_wrong_unit_is_rejected() {
    rejects(&MACHINE, |d| d["fields"]["ejector_stroke"]["unit"] = json!("in"), "unit in, want mm");
    rejects(&MOLD_BASE, |d| d["fields"]["rail_heights"]["unit"] = json!("mm"), "unit mm, want in");
}

#[test]
fn a_duplicate_source_id_is_rejected() {
    let twice = |d: &mut Value| {
        let first = d["sources"][0].clone();
        d["sources"].as_array_mut().expect("sources").push(first);
    };
    rejects(&MOLD_BASE, twice, "twice");
}

#[test]
fn a_duplicate_size_code_is_rejected() {
    rejects(&MOLD_BASE, |d| d["fields"]["catalog_sizes"]["value"][1]["size"] = json!("88"), "size 88 twice");
    rejects(&MOLD_BASE, |d| d["fields"]["quick_ship_sizes"]["value"][1] = json!("88"), "size 88 twice");
}

#[test]
fn haitian_values_match_the_maker_table_and_units() {
    let doc = load("haitian-ma1200iii-400.json");
    assert_eq!(doc["model"], "MA1200III/400");
    assert_eq!(known(&doc, "tie_bar_spacing"), (json!([410, 410]), "mm".into()));
    assert_eq!(known(&doc, "mold_height_min"), (json!(150), "mm".into()));
    assert_eq!(known(&doc, "mold_height_max"), (json!(450), "mm".into()));
    assert_eq!(known(&doc, "opening_stroke"), (json!(360), "mm".into()));
    assert_eq!(known(&doc, "platen_size"), (json!([615, 615]), "mm".into()));
    assert_eq!(known(&doc, "tie_bar_diameter"), (json!(70), "mm".into()));
    assert_eq!(known(&doc, "ejector_stroke"), (json!(120), "mm".into()));
    assert_eq!(known(&doc, "nozzle_radius"), (json!(10), "mm".into()));
    assert_eq!(known(&doc, "locating_ring_diameter"), (json!(100), "mm".into()));
    assert_eq!(known(&doc, "ejector_force"), (json!(33), "kN".into()));
    let holes = json!({"count": 4, "diameter": 28, "spacing_horizontal": 200, "spacing_vertical": 200});
    assert_eq!(known(&doc, "moving_platen_holes"), (holes, "mm".into()));
    // The sheet labels no hole as an ejector hole, so neither field may claim one.
    assert_eq!(fields(&doc)["ejector_pattern"]["status"], "unknown");
    assert_eq!(fields(&doc)["ejector_hole_diameter"]["status"], "unknown");
}

/// The 43 A-series sizes of catalog page 30: size code, width and length in inches.
const CATALOG: &[(&str, f64, f64)] = &[
    ("88", 7.875, 7.875),
    ("812", 7.875, 11.875),
    ("108", 9.875, 8.0),
    ("1012", 9.875, 11.875),
    ("1016", 9.875, 16.0),
    ("1020", 9.875, 20.0),
    ("1112", 10.875, 12.0),
    ("1114", 10.875, 14.0),
    ("1118", 10.875, 18.0),
    ("1123", 10.875, 23.5),
    ("1212", 11.875, 12.0),
    ("1215", 11.875, 15.0),
    ("1220", 11.875, 20.0),
    ("1223", 11.875, 23.5),
    ("1315", 13.375, 15.0),
    ("1318", 13.375, 18.0),
    ("1321", 13.375, 20.75),
    ("1323", 13.375, 23.5),
    ("1326", 13.375, 26.0),
    ("1329", 13.375, 29.5),
    ("1518", 14.875, 17.875),
    ("1524", 14.875, 23.75),
    ("1529", 14.875, 29.5),
    ("1616", 15.875, 16.0),
    ("1620", 15.875, 20.0),
    ("1623", 15.875, 23.5),
    ("1626", 15.875, 26.0),
    ("1629", 15.875, 29.5),
    ("1635", 15.875, 35.5),
    ("1724", 16.5, 23.75),
    ("1729", 16.5, 29.5),
    ("1818", 17.875, 18.0),
    ("1820", 17.875, 20.0),
    ("1823", 17.875, 23.5),
    ("1826", 17.875, 26.0),
    ("1829", 17.875, 29.5),
    ("1835", 17.875, 35.5),
    ("1924", 19.5, 23.75),
    ("1929", 19.5, 29.5),
    ("1935", 19.5, 35.5),
    ("2424", 23.75, 23.75),
    ("2429", 23.75, 29.5),
    ("2435", 23.75, 35.5),
];

/// The 23 XPress sizes: bold on catalog page 31, listed on page 2 of the XPress sheet.
const QUICK_SHIP: &[&str] = &[
    "88", "812", "108", "1012", "1016", "1112", "1114", "1118", "1212", "1215", "1220", "1315", "1318", "1321", "1518", "1524", "1616", "1620",
    "1623", "1818", "1820", "1823", "1924",
];

#[test]
fn dme_values_match_the_maker_catalog_and_units() {
    let doc = load(MOLD_BASE.file);
    let sizes: Vec<Value> = CATALOG.iter().map(|(s, w, l)| json!({"size": s, "width": w, "length": l})).collect();
    assert_eq!(known(&doc, "catalog_sizes"), (Value::Array(sizes), "in".into()));
    assert_eq!(known(&doc, "quick_ship_sizes"), (json!(QUICK_SHIP), "size-code".into()));
    for q in QUICK_SHIP {
        assert!(CATALOG.iter().any(|(s, _, _)| s == q), "quick-ship size {q} is not a catalog size");
    }
    let plates = json!([0.875, 1.375, 1.875, 2.375, 2.875, 3.375, 3.875, 4.875, 5.875]);
    assert_eq!(known(&doc, "plate_thicknesses"), (plates, "in".into()));
    assert_eq!(known(&doc, "rail_heights"), (json!([2.5, 3.0, 3.5, 4.0, 4.5]), "in".into()));
    assert_eq!(known(&doc, "locating_ring_diameter"), (json!(3.99), "in".into()));
    assert_eq!(fields(&doc)["locating_ring_diameter"]["item"], "6501");
    assert_eq!(known(&doc, "sprue_radius"), (json!([0.5, 0.75]), "in".into()));
    assert_eq!(fields(&doc)["ejector_pattern"]["status"], "unknown");
    // Shipping fast is a maker promise, not stock on hand: stock stays unknown until checked.
    assert_eq!(fields(&doc)["stocked_sizes"]["status"], "unknown");
}
