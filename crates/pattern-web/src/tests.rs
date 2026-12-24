use super::*;

fn call_json(req: Value) -> Value {
    serde_json::from_str(&handle(&req.to_string())).unwrap()
}

fn draft_ok(id: &str) -> Value {
    let r = call_json(json!({"op": "draft", "garment": id, "values": {}}));
    assert_eq!(r["ok"], true, "{id}: {r}");
    r
}

fn render_of(d: &Value) -> Value {
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    assert_eq!(r["ok"], true, "{r}");
    r
}

const ALL: [&str; 6] = [
    "tight",
    "aline",
    "bodice",
    "bodice_sleeve",
    "bodice_sleeve_collar",
    "pants",
];

#[test]
fn meta_lists_every_garment_with_fields_and_sizes() {
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"].as_array().unwrap();
    assert_eq!(g.len(), 7);
    for x in g {
        assert!(!x["fields"].as_array().unwrap().is_empty());
        assert_eq!(x["sizes"].as_array().unwrap().len(), 3);
    }
}

#[test]
fn every_garment_drafts_and_renders() {
    for id in ALL {
        let d = draft_ok(id);
        let r = render_of(&d);
        for p in r["parts"].as_array().unwrap() {
            assert!(
                p["stitch"].as_array().unwrap().len() > 3,
                "{id} {}",
                p["name"]
            );
            assert!(p["cut"].as_array().unwrap().len() > 3, "{id} {}", p["name"]);
        }
    }
}

#[test]
fn sleeve_and_collar_are_fitted() {
    let d = draft_ok("bodice_sleeve_collar");
    let cap = d["fit"]["cap_ease_actual"].as_f64().unwrap();
    assert!(
        (cap - SleeveOptions::default().cap_ease).abs() <= 0.1,
        "cap {cap}"
    );
    assert!(d["fit"]["collar_residual"].as_f64().unwrap().abs() <= 0.1);
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["FrontBodice", "BackBodice", "Sleeve", "Collar"]);
}

#[test]
fn bad_value_names_the_field() {
    let r = call_json(json!({"op": "draft", "garment": "tight", "values": {"length": 300.0}}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["field"], "length");
    let r = call_json(json!({"op": "draft", "garment": "aline", "values": {"flare": 500.0}}));
    assert_eq!(r["field"], "flare");
}

#[test]
fn values_change_the_draft() {
    let a = draft_ok("tight");
    let b = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"hip": 950.0, "waist": 670.0}}),
    );
    assert_ne!(a["pieces"], b["pieces"]);
}

#[test]
fn dxf_reads_back() {
    for id in ALL {
        let r = render_of(&draft_ok(id));
        let d = call_json(json!({"op": "dxf", "parts": r["parts"]}));
        assert_eq!(d["ok"], true, "{d}");
        let ents = pattern_core::dxf::read_entities(d["dxf"].as_str().unwrap()).unwrap();
        assert!(ents.len() > 50, "{id}");
    }
}

#[test]
fn pdf_has_pages() {
    let r = render_of(&draft_ok("tight"));
    let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "SAMPLE"}));
    assert!(p["pages"].as_u64().unwrap() > 2);
    assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0")); // %PDF-
}

#[test]
fn marker_lays_out() {
    for id in ALL {
        let r = render_of(&draft_ok(id));
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
        );
        assert_eq!(m["ok"], true, "{id}: {m}");
        assert!(m["meters"].as_f64().unwrap() > 0.3, "{id}");
        assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
    }
    let r = render_of(&draft_ok("tight"));
    let m = call_json(json!({"op": "marker", "parts": r["parts"], "fabric_width": 300.0}));
    assert_eq!(m["field"], "fabric_width");
}

#[test]
fn base64() {
    assert_eq!(b64(b"Man"), "TWFu");
    assert_eq!(b64(b"Ma"), "TWE=");
    assert_eq!(b64(b"M"), "TQ==");
}

#[test]
fn sweep_is_in_degrees() {
    let m = call_json(json!({"op": "meta"}));
    let flare = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "flare")
        .unwrap();
    let sweep = flare["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "sweep")
        .unwrap();
    assert_eq!(sweep["unit"], "deg");
    let r = call_json(json!({"op": "draft", "garment": "flare", "values": {"sweep": 400.0}}));
    assert_eq!(r["field"], "sweep");
}
