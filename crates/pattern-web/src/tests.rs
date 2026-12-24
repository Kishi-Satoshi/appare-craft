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

const ALL: [&str; 8] = [
    "tight",
    "flare",
    "gather",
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
    assert_eq!(g.len(), 8);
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
    assert_eq!(
        names,
        [
            "FrontBodice",
            "BackBodice",
            "Sleeve",
            "Collar",
            "FrontFacing",
            "BackFacing"
        ]
    );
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
        // 長方形だけのギャザースカートは線が少ない
        assert!(ents.len() > if id == "gather" { 20 } else { 50 }, "{id}");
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
        // 半円のフレアは 1 枚が 110 cm 幅を超えるので 150 cm 幅で並べる
        let width = if id == "flare" { 1500.0 } else { 1100.0 };
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": width, "one_way": false}),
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

#[test]
fn gather_fields_and_tiers() {
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "gather")
        .unwrap();
    let f = g["fields"].as_array().unwrap();
    assert!(f.iter().all(|x| x["name"] != "bust"));
    let unit = |n: &str| f.iter().find(|x| x["name"] == n).unwrap()["unit"].clone();
    assert_eq!(unit("gather"), "ratio");
    assert_eq!(unit("tier_gather"), "ratio");
    assert_eq!(unit("tiers"), "count");
    assert_eq!(unit("waist"), "mm");
    assert!(g["sizes"][0]["values"].get("bust").is_none());
    for (t, n) in [(1.0, 3), (2.0, 5), (3.0, 7)] {
        let d = call_json(json!({"op": "draft", "garment": "gather", "values": {"tiers": t}}));
        assert_eq!(d["ok"], true, "{d}");
        assert_eq!(d["pieces"].as_array().unwrap().len(), n);
    }
    let r = call_json(json!({"op": "draft", "garment": "gather", "values": {"tiers": 2.5}}));
    assert_eq!(r["field"], "tiers");
}

#[test]
fn stitch_lines_split_into_measurable_segments() {
    let r = render_of(&draft_ok("gather"));
    let p = &r["parts"][0];
    let segs = p["curves"][0]["segs"].as_array().unwrap();
    assert_eq!(segs.len(), 4, "closed rectangle = 4 sides");
    let sum: f64 = segs.iter().map(|s| s["len"].as_f64().unwrap()).sum();
    assert!((sum - p["perimeter"].as_f64().unwrap()).abs() < 1e-6);
    let r = render_of(&draft_ok("flare"));
    let c = &r["parts"][0]["curves"][0];
    assert_eq!(c["segs"].as_array().unwrap().len(), 1);
    assert!((c["segs"][0]["len"].as_f64().unwrap() - c["len"].as_f64().unwrap()).abs() < 1e-9);
}

#[test]
fn bodice_items_get_neck_facings_last() {
    for id in ["bodice", "bodice_sleeve", "bodice_sleeve_collar"] {
        let d = draft_ok(id);
        let names: Vec<_> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect();
        let n = names.len();
        assert_eq!(names[n - 2..], ["FrontFacing", "BackFacing"], "{id}");
        let r = call_json(json!({"op": "draft", "garment": id, "values": {"facing_width": 0.0}}));
        assert_eq!(r["pieces"].as_array().unwrap().len(), n - 2, "{id}");
        let r = call_json(json!({"op": "draft", "garment": id, "values": {"facing_width": 100.0}}));
        assert_eq!(r["field"], "facing_width");
    }
}

#[test]
fn facings_do_not_overlap_other_pieces() {
    for id in ["bodice", "bodice_sleeve", "bodice_sleeve_collar"] {
        for size in [(780.0, 580.0), (830.0, 640.0), (880.0, 700.0)] {
            let d = call_json(
                json!({"op": "draft", "garment": id, "values": {"bust": size.0, "waist": size.1}}),
            );
            assert_eq!(d["ok"], true);
            let r = render_of(&d);
            let boxes: Vec<(String, [f64; 4])> = r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let c = p["cut"].as_array().unwrap();
                    let xs = c.iter().map(|q| q[0].as_f64().unwrap());
                    let ys = c.iter().map(|q| q[1].as_f64().unwrap());
                    (
                        p["name"].as_str().unwrap().to_string(),
                        [
                            xs.clone().fold(f64::MAX, f64::min),
                            ys.clone().fold(f64::MAX, f64::min),
                            xs.fold(f64::MIN, f64::max),
                            ys.fold(f64::MIN, f64::max),
                        ],
                    )
                })
                .collect();
            for (n, a) in boxes.iter().filter(|b| b.0.ends_with("Facing")) {
                for (m, b) in boxes.iter().filter(|b| &b.0 != n) {
                    let apart = a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
                    assert!(apart, "{id} {size:?}: {n} and {m}");
                }
            }
        }
    }
}
