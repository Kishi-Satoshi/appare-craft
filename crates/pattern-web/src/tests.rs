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

const ALL: [&str; 33] = [
    "babyhat",
    "babyvest",
    "tulip",
    "stai",
    "bloomers",
    "hat",
    "leggings",
    "smock",
    "apron",
    "french",
    "camisole",
    "wrap",
    "sweat",
    "salopette",
    "cardigan",
    "jogger",
    "hoodie",
    "jacket",
    "coat",
    "vest",
    "tight",
    "flare",
    "gather",
    "pleat",
    "aline",
    "bodice",
    "bodice_sleeve",
    "bodice_sleeve_collar",
    "bodice_sleeve_flat",
    "bodice_sleeve_shirt",
    "pants",
    "dress",
    "tee",
];

#[test]
fn meta_lists_every_garment_with_fields_and_sizes() {
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"].as_array().unwrap();
    assert_eq!(g.len(), 33);
    for x in g {
        assert!(!x["fields"].as_array().unwrap().is_empty());
        let n = if [
            "tee",
            "pants",
            "bodice_sleeve_shirt",
            "hoodie",
            "jogger",
            "cardigan",
            "sweat",
        ]
        .contains(&x["id"].as_str().unwrap())
        {
            17
        } else if [
            "dress",
            "gather",
            "flare",
            "pleat",
            "aline",
            "bodice",
            "bodice_sleeve",
            "bodice_sleeve_flat",
            "bodice_sleeve_collar",
            "salopette",
            "wrap",
            "camisole",
            "french",
            "apron",
            "smock",
            "leggings",
            // 帽子（Z-12）: 頭まわりの表 6 + 子ども 6（婦人の号の行はない）
            "hat",
            // かぼちゃパンツ（BL-12）: ベビー 6 + 子ども 6（婦人の号の行はない）
            "bloomers",
            // チューリップハット（TH-12）: 頭まわりの表 6 + 子ども 6（バケットハットと同じ表）
            "tulip",
            // ベビーベスト（BV-12）: ベビー 6 + 子ども 6（婦人の号の行はない）
            "babyvest",
        ]
        .contains(&x["id"].as_str().unwrap())
        {
            12
        } else if jacket_like(x["id"].as_str().unwrap()) || is_vest(x["id"].as_str().unwrap()) {
            // 婦人 6 + 紳士 5（J-20、ベストは W-11）+ 子ども 6（S-17〜S-19）
            17
        } else {
            6
        };
        assert_eq!(x["sizes"].as_array().unwrap().len(), n, "{}", x["id"]);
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
fn pdf_japanese_texts_and_images() {
    let r = render_of(&draft_ok("pants"));
    let q = json!({"op": "pdf_texts", "parts": r["parts"], "counts": true, "note_ja": "見本 9号"});
    let l = call_json(q);
    assert_eq!(l["ok"], true, "{l}");
    let texts: Vec<String> = l["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    assert!(
        texts
            .iter()
            .any(|s| s.starts_with("裁断 2 枚（左右 1 組）")),
        "{texts:?}"
    );
    assert_eq!(texts.last().unwrap(), "見本 9号");
    assert!(texts.iter().all(|s| !s.is_ascii()));
    assert!(l["ui"]["map_help"].as_str().unwrap().contains("100%"));
    assert!(l["ui"].get("overlap_help").is_none());
    let lo = call_json(json!({"op": "pdf_texts", "parts": r["parts"], "overlap": 10.0}));
    assert!(lo["ui"]["overlap_help"].as_str().unwrap().contains("10 mm"));
    let mut images = serde_json::Map::new();
    for s in &texts {
        images.insert(
            s.clone(),
            json!({"cols": 8, "rows": 1, "hex": "FF", "w": 10.0, "h": 4.0, "descent": 1.0}),
        );
    }
    images.insert(
        "bad".into(),
        json!({"cols": 8, "rows": 2, "hex": "FF", "w": 10.0, "h": 4.0}),
    );
    for paper in ["a4", "single"] {
        let p = call_json(
            json!({"op": "pdf", "parts": r["parts"], "counts": true, "paper": paper,
            "note": "SAMPLE", "note_ja": "見本 9号", "images": images}),
        );
        assert_eq!(p["ok"], true, "{p}");
        assert_eq!(p["images"].as_u64().unwrap() as usize, texts.len());
    }
}

#[test]
fn pdf_paper_options() {
    let r = render_of(&draft_ok("pants"));
    let n = |paper: &str, overlap: f64| {
        let p = call_json(
            json!({"op": "pdf", "parts": r["parts"], "paper": paper, "overlap": overlap}),
        );
        assert_eq!(p["ok"], true, "{p}");
        p
    };
    let a4 = n("a4", 0.0)["pages"].as_u64().unwrap();
    let a4o = n("a4", 10.0)["pages"].as_u64().unwrap();
    let a3 = n("a3", 0.0)["pages"].as_u64().unwrap();
    assert!(a4o >= a4 && a3 < a4, "{a4} {a4o} {a3}");
    let s = n("single", 0.0);
    assert_eq!(s["pages"], 1);
    assert!(
        s["width"].as_f64().unwrap() >= 210.0 && s["height"].as_f64().unwrap() > 950.0,
        "{s}"
    );
    for bad in [
        json!({"paper": "b5"}),
        json!({"overlap": 25.0}),
        json!({"overlap": -1.0}),
    ] {
        let mut q = json!({"op": "pdf", "parts": r["parts"]});
        for (k, v) in bad.as_object().unwrap() {
            q[k] = v.clone();
        }
        assert_eq!(call_json(q)["ok"], false);
    }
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
        let extra = if id == "bodice" { 4 } else { 2 };
        if id == "bodice" {
            assert_eq!(
                names[n - 4..],
                [
                    "FrontFacing",
                    "BackFacing",
                    "FrontArmFacing",
                    "BackArmFacing"
                ]
            );
        } else {
            assert_eq!(names[n - 2..], ["FrontFacing", "BackFacing"], "{id}");
        }
        let r = call_json(json!({"op": "draft", "garment": id, "values": {"facing_width": 0.0}}));
        assert_eq!(r["pieces"].as_array().unwrap().len(), n - extra, "{id}");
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
            for (n, a) in boxes.iter().filter(|b| b.0.contains("Facing")) {
                for (m, b) in boxes.iter().filter(|b| &b.0 != n) {
                    let apart = a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
                    assert!(apart, "{id} {size:?}: {n} and {m}");
                }
            }
        }
    }
}

fn render_with(d: &Value, edges: Value) -> Value {
    let r = call_json(
        json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "seam_edges": edges}),
    );
    assert_eq!(r["ok"], true, "{r}");
    r
}

fn pts(v: &Value) -> Vec<(f64, f64)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
        .collect()
}

/// 区間の点列から裁ち線までの最短距離の、区間の中ほどでの値。
fn gap(part: &Value, ci: usize, si: usize) -> f64 {
    let seg = pts(&part["curves"][ci]["segs"][si]["pts"]);
    let cut = pts(&part["cut"]);
    let mut c = cut.clone();
    c.push(cut[0]);
    let q = if seg.len() == 2 {
        ((seg[0].0 + seg[1].0) / 2.0, (seg[0].1 + seg[1].1) / 2.0)
    } else {
        seg[seg.len() / 2]
    };
    pattern_core::geom::nearest_on(&c, q).0
}

#[test]
fn no_specs_keep_the_old_cut_line() {
    for id in ALL {
        let d = draft_ok(id);
        let a = render_of(&d);
        let b = render_with(&d, json!({}));
        for (x, y) in a["parts"]
            .as_array()
            .unwrap()
            .iter()
            .zip(b["parts"].as_array().unwrap())
        {
            assert_eq!(x["cut"], y["cut"], "{id}");
        }
        // 一律の縫い代の辺は allow = 縫い代
        let p = &a["parts"][0];
        let allows: Vec<f64> = p["curves"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| {
                c["segs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|s| s["allow"].as_f64())
            })
            .collect();
        assert!(
            allows.iter().any(|a| (a - 10.0).abs() < 0.5),
            "{id} {allows:?}"
        );
    }
}

#[test]
fn a_spec_moves_only_its_edge() {
    let d = draft_ok("tight");
    let r0 = render_of(&d);
    let p0 = &r0["parts"][0];
    let segs: Vec<(usize, usize, f64)> = p0["curves"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .flat_map(|(ci, c)| {
            c["segs"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(move |(si, s)| (ci, si, s["allow"].as_f64().unwrap_or(-1.0)))
        })
        .collect();
    for &(ci, si, base_allow) in &segs {
        for mm in [0.0, 15.0, 30.0, 60.0] {
            let r = render_with(&d, json!({"FrontSkirt": [[ci, si, mm]]}));
            let p = &r["parts"][0];
            let cut = pts(&p["cut"]);
            assert!(!pattern_core::geom::self_intersects(&cut), "{ci} {si} {mm}");
            let a = p["curves"][ci]["segs"][si]["allow"].as_f64().unwrap();
            assert!((a - mm).abs() < 0.5, "{ci} {si}: allow {a} want {mm}");
            let g = gap(p, ci, si);
            assert!((g - mm).abs() < 1.0, "{ci} {si}: gap {g} want {mm}");
            for &(cj, sj, other) in &segs {
                if (cj, sj) != (ci, si) && other > 0.0 && mm >= 15.0 {
                    let g2 = gap(p, cj, sj);
                    assert!(
                        (g2 - other).abs() < 1.0 || g2 < other,
                        "{ci} {si} -> {cj} {sj}: {g2} vs {other}"
                    );
                }
            }
            let _ = base_allow;
        }
    }
}

#[test]
fn every_item_takes_extreme_specs_without_loops() {
    for id in ALL {
        let d = draft_ok(id);
        let r0 = render_of(&d);
        for (pi, p) in r0["parts"].as_array().unwrap().iter().enumerate() {
            let name = p["name"].as_str().unwrap();
            let mut all = Vec::new();
            for (ci, c) in p["curves"].as_array().unwrap().iter().enumerate() {
                for si in 0..c["segs"].as_array().unwrap().len() {
                    all.push(json!([ci, si, if (ci + si) % 2 == 0 { 0.0 } else { 40.0 }]));
                }
            }
            let r = render_with(&d, json!({ name: all }));
            let cut = pts(&r["parts"][pi]["cut"]);
            assert!(cut.len() > 3, "{id} {name}");
            if pattern_core::geom::self_intersects(&cut) {
                let n = cut.len();
                for i in 0..n {
                    for j in i + 2..n {
                        if i == 0 && j == n - 1 {
                            continue;
                        }
                        let (a, b, c, e) = (cut[i], cut[(i + 1) % n], cut[j], cut[(j + 1) % n]);
                        let cr = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
                            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
                        };
                        if cr(a, b, c) * cr(a, b, e) < 0.0 && cr(c, e, a) * cr(c, e, b) < 0.0 {
                            eprintln!("cross {i} {j}: {a:?} {b:?} / {c:?} {e:?}");
                        }
                    }
                }
                panic!("{id} {name} {all:?}");
            }
        }
    }
}

#[test]
fn hem_spec_below_the_fold_and_bad_specs() {
    for (id, part) in [
        ("tight", "FrontSkirt"),
        ("flare", "FrontFlare"),
        ("pants", "FrontPants"),
        ("bodice_sleeve", "Sleeve"),
        ("gather", "FrontTier1"),
    ] {
        let d = draft_ok(id);
        let r0 = render_of(&d);
        // 裾 = allow がいちばん大きい区間
        let p0 = &r0["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == part)
            .unwrap()
            .clone();
        let name = p0["name"].as_str().unwrap();
        let pi = r0["parts"]
            .as_array()
            .unwrap()
            .iter()
            .position(|p| p["name"] == name)
            .unwrap();
        let mut hem = (0, 0, 0.0);
        for (ci, c) in p0["curves"].as_array().unwrap().iter().enumerate() {
            for (si, s) in c["segs"].as_array().unwrap().iter().enumerate() {
                let a = s["allow"].as_f64().unwrap_or(0.0);
                if a > hem.2 {
                    hem = (ci, si, a);
                }
            }
        }
        assert!(hem.2 > 12.0, "{id} hem {hem:?}");
        for mm in [0.0, 5.0] {
            let r = render_with(&d, json!({ name: [[hem.0, hem.1, mm]] }));
            let g = gap(&r["parts"][pi], hem.0, hem.1);
            assert!((g - mm).abs() < 1.0, "{id} {mm}: {g}");
        }
    }
    let d = draft_ok("tight");
    for bad in [json!(-1.0), json!(70.0), json!("x")] {
        let r = call_json(
            json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "seam_edges": {"FrontSkirt": [[0, 0, bad]]}}),
        );
        assert_eq!(r["field"], "seam_edge");
    }
    // 無い番号は無視
    let r = render_with(&d, json!({"FrontSkirt": [[99, 0, 20.0]]}));
    assert_eq!(r["parts"][0]["cut"], render_of(&d)["parts"][0]["cut"]);
}

#[test]
fn sleeveless_overlap_warns() {
    let r =
        call_json(json!({"op": "draft", "garment": "bodice", "values": {"facing_width": 70.0}}));
    assert_eq!(r["ok"], true, "{r}");
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "facing_width")
    );
    let r = call_json(json!({"op": "draft", "garment": "bodice"}));
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["field"] != "facing_width")
    );
}

fn draft_with(id: &str, v: Value) -> Value {
    let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
    assert_eq!(d["ok"], true, "{id}: {d}");
    d
}

fn marks(d: &Value, name: &str) -> usize {
    d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap()["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == "Notch")
        .count()
}

#[test]
fn pockets_off_by_default_and_on_with_width() {
    for (id, front, n) in [
        ("tight", "FrontSkirt", 1),
        ("aline", "FrontSkirt", 1),
        ("gather", "FrontTier1", 2),
        ("pants", "FrontPants", 1),
    ] {
        let d0 = draft_ok(id);
        assert!(
            d0["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["name"] != "Pocket")
        );
        let d = draft_with(id, json!({"pocket_width": 140.0}));
        let ps = d["pieces"].as_array().unwrap();
        assert_eq!(ps.last().unwrap()["name"], "Pocket", "{id}");
        assert_eq!(marks(&d, front) - marks(&d0, front), 3 * n, "{id} marks");
        assert!(
            d["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .all(|w| w["field"] != "pocket_width"),
            "{id}"
        );
        // ポケットは他のパーツ（ベルト含む）と重ならない、用尺に入る
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let bb = |p: &Value| {
            let c = p["cut"].as_array().unwrap();
            let ys: Vec<f64> = c.iter().map(|q| q[1].as_f64().unwrap()).collect();
            (
                ys.iter().cloned().fold(f64::MAX, f64::min),
                ys.iter().cloned().fold(f64::MIN, f64::max),
            )
        };
        let pk = bb(parts.last().unwrap());
        for p in &parts[..parts.len() - 1] {
            assert!(pk.1 < bb(p).0, "{id}: pocket below {}", p["name"]);
        }
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0, "one_way": false}),
        );
        assert_eq!(m["ok"], true, "{id} {m}");
    }
}

#[test]
fn pocket_marks_clear_darts_and_mirror() {
    // ダーツの点から 15 mm 以上
    for id in ["tight", "aline", "pants"] {
        let d = draft_with(id, json!({"pocket_width": 140.0}));
        let front = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"].as_str().unwrap().starts_with("Front"))
            .unwrap();
        let pts = |role: &str| -> Vec<(f64, f64)> {
            front["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["role"] == role)
                .flat_map(|p| {
                    p["pts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        let notch = pts("Notch");
        let n = notch.len();
        let marks = &notch[n - 8..];
        let (x0, x1) = (
            marks.iter().map(|q| q.0).fold(f64::MAX, f64::min),
            marks.iter().map(|q| q.0).fold(f64::MIN, f64::max),
        );
        let (y0, y1) = (
            marks.iter().map(|q| q.1).fold(f64::MAX, f64::min),
            marks.iter().map(|q| q.1).fold(f64::MIN, f64::max),
        );
        assert!((x1 - x0 - 134.0).abs() < 1e-6, "{id} width {}", x1 - x0);
        for dp in pts("Dart") {
            let out = dp.0 < x0 - 3.0 - 15.0
                || dp.0 > x1 + 3.0 + 15.0
                || dp.1 > y1 + 3.0 + 15.0
                || dp.1 < y0 - 3.0 - 15.0;
            assert!(out, "{id}: dart {dp:?} near pocket");
        }
    }
    // A ラインとタイトで同じ位置
    let a = draft_with("aline", json!({"pocket_width": 140.0}));
    let t = draft_with("tight", json!({"pocket_width": 140.0}));
    let last =
        |d: &Value| d["pieces"][0]["paths"].as_array().unwrap().last().unwrap()["pts"].clone();
    assert_eq!(last(&a), last(&t));
    // ギャザーは左右対称
    let g = draft_with("gather", json!({"pocket_width": 140.0}));
    let ps = g["pieces"][0]["paths"].as_array().unwrap();
    let n = ps.len();
    let xm = |p: &Value| p["pts"][0][0].as_f64().unwrap();
    let w = gather_width();
    assert!(
        (xm(&ps[n - 1]) + xm(&ps[n - 4]) - w).abs() < 1e-6,
        "mirrored about CF"
    );
}

fn gather_width() -> f64 {
    let d = draft_ok("gather");
    let pts = d["pieces"][0]["paths"][0]["pts"].as_array().unwrap();
    let xs: Vec<f64> = pts.iter().map(|q| q[0].as_f64().unwrap()).collect();
    xs.iter().cloned().fold(f64::MIN, f64::max) + xs.iter().cloned().fold(f64::MAX, f64::min)
}

#[test]
fn pocket_too_big_warns_and_bad_values() {
    let d = draft_with(
        "tight",
        json!({"pocket_width": 250.0, "pocket_depth": 300.0}),
    );
    assert!(
        d["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "pocket_width")
    );
    assert_eq!(
        d["pieces"].as_array().unwrap().last().unwrap()["name"],
        "Pocket"
    );
    let r = call_json(json!({"op": "draft", "garment": "pants", "values": {"pocket_width": 30.0}}));
    assert_eq!(r["field"], "pocket_width");
    let m = call_json(json!({"op": "meta"}));
    let fl = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "flare")
        .unwrap();
    assert!(
        fl["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "pocket_width")
    );
}

#[test]
fn sample_matches_the_render_curve() {
    let d = draft_ok("bodice_sleeve");
    let r = render_of(&d);
    let sl = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Sleeve")
        .unwrap();
    let ci = sl["curves"]
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["n"] == 7)
        .unwrap();
    let dp = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Sleeve")
        .unwrap();
    let stitch: Vec<&Value> = dp["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == "Stitch")
        .collect();
    let s = call_json(json!({"op": "sample", "pts": stitch[ci]["pts"], "per": 24}));
    assert_eq!(s["pts"], sl["curves"][ci]["segs"][0]["pts"]);
}

#[test]
fn armhole_raise_only_for_sleeveless() {
    let has = |id: &str| {
        let m = call_json(json!({"op": "meta"}));
        m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap()["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "armhole_raise")
    };
    assert!(has("bodice"));
    assert!(!has("bodice_sleeve"));
    let side = |id: &str, r: f64, name: &str| {
        let d = call_json(json!({"op": "draft", "garment": id, "values": {"armhole_raise": r}}));
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()
            .clone();
        // 身頃は袖ぐりの終点の高さ、袖ぐり見返しは袖ぐりの始点（肩先）と終点（脇）の高さの差
        if name.ends_with("Facing") {
            let a = p["paths"][1]["pts"].as_array().unwrap().clone();
            a[0][1].as_f64().unwrap() - a[a.len() - 1][1].as_f64().unwrap()
        } else {
            p["paths"][3]["pts"][3][1].as_f64().unwrap()
        }
    };
    let y0 = side("bodice", 0.0, "FrontBodice");
    assert!((side("bodice", 15.0, "FrontBodice") - y0 - 15.0).abs() < 1e-9);
    assert!(
        (side("bodice", 15.0, "FrontArmFacing") - side("bodice", 0.0, "FrontArmFacing") + 15.0)
            .abs()
            < 1.0
    );
    // 袖つきでは使わない
    assert_eq!(
        side("bodice_sleeve", 15.0, "FrontBodice"),
        side("bodice_sleeve", 0.0, "FrontBodice")
    );
    let e =
        call_json(json!({"op": "draft", "garment": "bodice", "values": {"armhole_raise": 40.0}}));
    assert_eq!(e["field"], "armhole_raise");
    let w =
        call_json(json!({"op": "draft", "garment": "bodice", "values": {"armhole_raise": 25.0}}));
    assert!(
        w["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["field"] == "armhole_raise")
    );
}

#[test]
fn shoulder_narrow_for_sleeveless_and_facing_limit() {
    let d = |vals: Value| call_json(json!({"op": "draft", "garment": "bodice", "values": vals}));
    let tip = |r: &Value, name: &str| {
        let p = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()
            .clone();
        p["paths"][2]["pts"][1].clone()
    };
    let a = d(json!({}));
    let b = d(json!({"shoulder_narrow": 20.0}));
    assert_ne!(tip(&a, "FrontBodice"), tip(&b, "FrontBodice"));
    assert!(b.get("field").is_none(), "{b}");
    // 袖ぐりの見返しは狭めた肩先から（肩の線の長さ = 肩先の点から）
    let fa = b["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "FrontArmFacing")
        .unwrap()
        .clone();
    assert!(fa["paths"].as_array().unwrap().len() > 2);
    // 見返し幅の上限は狭めた肩線で決まる: 既定で通る幅が、肩を狭めると通らない
    let w = 80.0; // 肩幅 34 cm で肩線約 105 mm: 狭める前は通り、3 cm 狭めると通らない
    assert!(
        d(json!({"facing_width": w, "shoulder_width": 340.0}))
            .get("field")
            .is_none()
    );
    assert_eq!(
        d(json!({"facing_width": w, "shoulder_width": 340.0, "shoulder_narrow": 30.0}))["field"],
        "facing_width"
    );
    assert_eq!(
        d(json!({"shoulder_narrow": 31.0}))["field"],
        "shoulder_narrow"
    );
    // 袖つきでは無視
    let s0 = call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {}}));
    let s1 = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"shoulder_narrow": 20.0}}),
    );
    assert_eq!(tip(&s0, "FrontBodice"), tip(&s1, "FrontBodice"));
}

#[test]
fn combined_facing_replaces_neck_and_armhole_facings() {
    let names = |vals: Value| {
        let d = call_json(json!({"op": "draft", "garment": "bodice", "values": vals}));
        assert!(d.get("field").is_none(), "{d}");
        let n: Vec<String> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect();
        (n, d["warnings"].clone())
    };
    let (a, _) = names(json!({}));
    assert!(a.iter().any(|n| n == "FrontArmFacing") && a.iter().any(|n| n == "FrontFacing"));
    let (b, w) = names(json!({"facing_combined": 1.0, "shoulder_narrow": 25.0}));
    assert!(b.iter().any(|n| n == "FrontAllFacing") && b.iter().any(|n| n == "BackAllFacing"));
    assert!(
        !b.iter()
            .any(|n| n.ends_with("ArmFacing") || n == "FrontFacing")
    );
    assert!(
        w.as_array()
            .unwrap()
            .iter()
            .all(|x| x["field"] != "facing_width")
    );
    let m = call_json(json!({"op": "meta"}));
    let has = |id: &str| {
        m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap()["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "facing_combined" && f["unit"] == "flag")
    };
    assert!(has("bodice") && !has("bodice_sleeve"));
}

#[test]
fn short_sleeve_and_fit_info() {
    let d = call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {}}));
    let ch = d["fit"]["sleeve_cap_height"].as_f64().unwrap();
    let cm = d["fit"]["sleeve_cuff_max"].as_f64().unwrap();
    assert!(ch > 80.0 && cm > 240.0);
    let ok = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"sleeve_length": ch + 80.5, "cuff_width": cm - 30.0}}),
    );
    assert!(ok.get("field").is_none(), "{ok}");
    let bad = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"sleeve_length": ch + 79.0}}),
    );
    assert_eq!(bad["field"], "sleeve_length");
}

#[test]
fn flat_collar_item() {
    let d = draft_ok("bodice_sleeve_flat");
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"FlatCollar") && names.contains(&"Sleeve") && !names.contains(&"Collar"),
        "{names:?}"
    );
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_flat", "values": {"flat_collar_width": 20.0}}),
    );
    assert_eq!(e["field"], "flat_collar_width");
    // 描画もできる
    let r = render_of(&d);
    assert!(
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "FlatCollar")
    );
}

#[test]
fn front_opening_items() {
    for id in [
        "bodice",
        "bodice_sleeve",
        "bodice_sleeve_collar",
        "bodice_sleeve_flat",
    ] {
        let d = call_json(
            json!({"op": "draft", "garment": id, "values": {"front_extension": 20.0, "buttons": 5.0}}),
        );
        assert!(d.get("field").is_none(), "{id} {d}");
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(
            names.contains(&"FrontFacingLong")
                && !names.contains(&"FrontFacing")
                && names.contains(&"BackFacing"),
            "{names:?}"
        );
        let r = render_of(&d);
        assert!(
            r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "FrontFacingLong")
        );
    }
    let e = call_json(
        json!({"op": "draft", "garment": "bodice", "values": {"front_extension": 20.0, "facing_combined": 1.0}}),
    );
    assert_eq!(e["field"], "facing_combined");
    let e =
        call_json(json!({"op": "draft", "garment": "bodice", "values": {"front_extension": 40.0}}));
    assert_eq!(e["field"], "front_extension");
}

#[test]
fn shirt_collar_item() {
    let d = draft_ok("bodice_sleeve_shirt");
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    for n in ["CollarStand", "ShirtCollar", "FrontFacingLong", "Sleeve"] {
        assert!(names.contains(&n), "{names:?}");
    }
    assert!(!names.contains(&"BackFacing") && !names.contains(&"Collar"));
    let r = render_of(&d);
    assert!(
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "CollarStand")
    );
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"front_extension": 0.0}}),
    );
    assert_eq!(e["field"], "front_extension");
}

#[test]
fn cuffs_shorten_sleeve_and_add_cuff_piece() {
    let sleeve = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Sleeve")
            .unwrap()
            .clone()
    };
    let a = draft_ok("bodice_sleeve");
    let b = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"cuff_height": 60.0}}),
    );
    assert!(b.get("field").is_none(), "{b}");
    let hem_y = |s: &Value| s["paths"][0]["pts"][0][1].as_f64().unwrap();
    let hem_w = |s: &Value| {
        s["paths"][3]["pts"][0][0].as_f64().unwrap() - s["paths"][3]["pts"][1][0].as_f64().unwrap()
    };
    // 袖下の上端からの長さが 60 短い
    let under = |s: &Value| s["paths"][0]["pts"][1][1].as_f64().unwrap() - hem_y(s);
    assert!((under(&sleeve(&a)) - under(&sleeve(&b)) - 60.0).abs() < 1e-6);
    assert!((hem_w(&sleeve(&b)) - 270.0).abs() < 1e-6);
    let cuff = b["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Cuff")
        .unwrap();
    let cw = cuff["paths"][0]["pts"][1][0].as_f64().unwrap()
        - cuff["paths"][0]["pts"][0][0].as_f64().unwrap();
    assert!((cw - 260.0).abs() < 1e-6);
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"cuff_height": 60.0, "sleeve_flare": 50.0}}),
    );
    assert_eq!(e["field"], "sleeve_flare");
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"cuff_height": 30.0}}),
    );
    assert_eq!(e["field"], "cuff_height");
    let ch = a["fit"]["sleeve_cap_height"].as_f64().unwrap();
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"cuff_height": 60.0, "sleeve_length": ch + 100.0}}),
    );
    assert_eq!(e["field"], "sleeve_length");
    let ok = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"cuff_height": 60.0, "sleeve_length": ch + 160.0, "cuff_width": 240.0}}),
    );
    assert!(ok.get("field").is_none(), "{ok}");
}

#[test]
fn yoke_splits_skirts() {
    for g in ["tight", "aline"] {
        let d = call_json(
            json!({"op": "draft", "garment": g, "values": {"yoke_depth": 80.0, "pocket_width": 140.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "FrontSkirt",
                "BackSkirt",
                "Waistband",
                "FrontYoke",
                "BackYoke",
                "Pocket"
            ]
        );
        assert!(
            d["warnings"]
                .as_array()
                .is_none_or(|w| w.iter().all(|x| x["field"] != "pocket_width")),
            "{d}"
        );
        let e = call_json(json!({"op": "draft", "garment": g, "values": {"yoke_depth": 40.0}}));
        assert_eq!(e["field"], "yoke_depth");
        let e = call_json(json!({"op": "draft", "garment": g, "values": {"yoke_depth": 160.0}}));
        assert_eq!(e["field"], "yoke_depth");
    }
}

#[test]
fn elastic_waist_gather_and_pants() {
    let belt = |d: &Value| {
        let b = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Waistband")
            .unwrap()
            .clone();
        let p = &b["paths"][0]["pts"];
        (
            p[1][0].as_f64().unwrap() - p[0][0].as_f64().unwrap(),
            b["labels"].as_array().unwrap().len(),
        )
    };
    let g =
        call_json(json!({"op": "draft", "garment": "gather", "values": {"elastic_waist": 1.0}}));
    assert!(g.get("field").is_none(), "{g}");
    let (l, n) = belt(&g);
    assert!((l - 2.0 * 650.0 * 1.8 / 2.0).abs() < 1e-6, "{l}");
    assert_eq!(n, 2);
    let p = call_json(json!({"op": "draft", "garment": "pants", "values": {"elastic_waist": 1.0}}));
    assert!(p.get("field").is_none(), "{p}");
    for pc in p["pieces"].as_array().unwrap() {
        assert!(
            pc["paths"]
                .as_array()
                .unwrap()
                .iter()
                .all(|q| q["role"] != "Dart"),
            "{}",
            pc["name"]
        );
    }
    let (l, _) = belt(&p);
    assert!(l > 910.0 && l < 1050.0, "{l}");
    // ウエストがヒップに近くてもゴム入りなら作れる
    let p = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"elastic_waist": 1.0, "waist": 850.0}}),
    );
    assert!(p.get("field").is_none(), "{p}");
    let e = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"elastic_waist": 1.0, "hip_ease": 5.0}}),
    );
    assert_eq!(e["field"], "hip_ease");
}

#[test]
fn back_slit_and_zip_stop() {
    let back = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "BackSkirt")
            .unwrap()
            .clone()
    };
    let last_stitch = |b: &Value| {
        b["paths"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|q| q["role"] == "Stitch")
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .len()
    };
    let a = draft_ok("tight");
    assert_eq!(last_stitch(&back(&a)), 2);
    for v in [
        json!({"slit_length": 150.0}),
        json!({"slit_length": 150.0, "yoke_depth": 150.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "tight", "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        let b = back(&d);
        assert_eq!(last_stitch(&b), 5);
        let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
        assert!(r.get("field").is_none(), "{r}");
    }
    for bad in [50.0, 400.0] {
        let e =
            call_json(json!({"op": "draft", "garment": "tight", "values": {"slit_length": bad}}));
        assert_eq!(e["field"], "slit_length");
    }
    let e = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"slit_length": 150.0, "length": 350.0}}),
    );
    assert_eq!(e["field"], "slit_length");
}

#[test]
fn pants_side_pocket() {
    for el in [0.0, 1.0] {
        let d = call_json(
            json!({"op": "draft", "garment": "pants", "values": {"side_pocket": 1.0, "elastic_waist": el, "pocket_width": 140.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "FrontPants",
                "BackPants",
                "Waistband",
                "PocketBag",
                "SidePocketFacing",
                "Pocket"
            ]
        );
        let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
        assert!(r.get("field").is_none(), "{r}");
    }
}

#[test]
fn dress_skirt_matches_bodice_waist() {
    let d = call_json(json!({"op": "draft", "garment": "dress", "values": {}}));
    assert!(d.get("field").is_none(), "{d}");
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"DressFrontSkirt")
            && names.contains(&"DressBackSkirt")
            && names.contains(&"Sleeve"),
        "{names:?}"
    );
    assert!(!names.contains(&"FrontFacingLong"));
    let (fh, bh) = (
        d["fit"]["waist_seam_front"].as_f64().unwrap(),
        d["fit"]["waist_seam_back"].as_f64().unwrap(),
    );
    // 半身のウエスト ≒ (640 + 30) / 4
    assert!(
        (fh - 167.5).abs() < 5.0 && (bh - 167.5).abs() < 5.0,
        "{fh} {bh}"
    );
    let w = |n: &str| {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        let q = &p["paths"][0]["pts"];
        q[1][0].as_f64().unwrap() - q[0][0].as_f64().unwrap()
    };
    assert!((w("DressFrontSkirt") - 2.0 * fh * 1.8).abs() < 1e-6);
    assert!((w("DressBackSkirt") - bh * 1.8).abs() < 1e-6);
    for (f, v) in [
        ("skirt_gather", 4.0),
        ("skirt_length", 100.0),
        ("skirt_hem", 5.0),
    ] {
        let e = call_json(json!({"op": "draft", "garment": "dress", "values": {f: v}}));
        assert_eq!(e["field"], f);
    }
}

#[test]
fn dress_flared_skirt() {
    let d = call_json(
        json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": 150.0, "skirt_gather": 1.0}}),
    );
    assert!(d.get("field").is_none(), "{d}");
    let fh = d["fit"]["waist_seam_front"].as_f64().unwrap();
    let front = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "DressFrontSkirt")
        .unwrap();
    let hem = &front["paths"][0]["pts"];
    let hw = hem[2][0].as_f64().unwrap() - hem[0][0].as_f64().unwrap();
    assert!((hw - (2.0 * fh + 300.0)).abs() < 1e-6, "{hw}");
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    assert!(r.get("field").is_none(), "{r}");
    let e = call_json(
        json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": 50.0, "skirt_gather": 1.0}}),
    );
    assert_eq!(e["field"], "skirt_gather");
    let e = call_json(json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": 190.0}}));
    assert_eq!(e["field"], "skirt_flare");
}

#[test]
fn wide_pants_hem() {
    let d = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"hem_width": 700.0, "side_pocket": 1.0}}),
    );
    assert!(d.get("field").is_none(), "{d}");
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    assert!(r.get("field").is_none(), "{r}");
    // 前後のパンツの裁ち線が重ならない
    let xs = |n: &str| {
        let p = r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        let c = p["cut"].as_array().unwrap();
        let v: Vec<f64> = c.iter().map(|q| q[0].as_f64().unwrap()).collect();
        (
            v.iter().cloned().fold(f64::MAX, f64::min),
            v.iter().cloned().fold(f64::MIN, f64::max),
        )
    };
    assert!(
        xs("FrontPants").1 < xs("BackPants").0,
        "{:?} {:?}",
        xs("FrontPants"),
        xs("BackPants")
    );
    let e = call_json(json!({"op": "draft", "garment": "pants", "values": {"hem_width": 1010.0}}));
    assert_eq!(e["field"], "hem_width");
}

#[test]
fn pants_front_tuck() {
    let a = draft_ok("pants");
    let d = call_json(json!({"op": "draft", "garment": "pants", "values": {"front_tuck": 30.0}}));
    assert!(d.get("field").is_none(), "{d}");
    let front = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontPants")
            .unwrap()
            .clone()
    };
    let (f0, f1) = (front(&a), front(&d));
    let darts = |f: &Value| {
        f["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Dart" && q["pts"].as_array().unwrap().len() == 3)
            .count()
    };
    assert_eq!(darts(&f1), 0);
    let wl = |f: &Value| {
        let p = &f["paths"][2]["pts"];
        let (a, b) = (&p[0], &p[2]);
        (a[0].as_f64().unwrap() - b[0].as_f64().unwrap())
            .hypot(a[1].as_f64().unwrap() - b[1].as_f64().unwrap())
    };
    assert!(
        (wl(&f1) - wl(&f0) - 30.0).abs() < 1.5,
        "{} {}",
        wl(&f1),
        wl(&f0)
    );
    // 裾と膝の点は動かない
    assert_eq!(f0["paths"][1]["pts"][0], f1["paths"][1]["pts"][0]);
    assert_eq!(f0["paths"][1]["pts"][1], f1["paths"][1]["pts"][1]);
    for v in [
        json!({"front_tuck": 30.0, "elastic_waist": 1.0}),
        json!({"front_tuck": 60.0}),
    ] {
        let e = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(e["field"], "front_tuck");
    }
}

#[test]
fn tuck_with_side_pocket() {
    // 7〜11 号、タック 1.5〜4 cm
    for (w, hip) in [(610.0, 870.0), (640.0, 910.0), (670.0, 950.0)] {
        for t in [15.0, 40.0] {
            let d = call_json(
                json!({"op": "draft", "garment": "pants", "values": {"front_tuck": t, "side_pocket": 1.0, "waist": w, "hip": hip}}),
            );
            assert!(d.get("field").is_none(), "{w} {t} {d}");
            let bag = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "PocketBag")
                .unwrap();
            let lines = bag["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["role"] == "Dart" && q["pts"].as_array().unwrap().len() == 2)
                .count();
            assert_eq!(lines, 3, "口の線 + タックの線 2 本");
        }
    }
}

#[test]
fn pants_back_pocket() {
    for v in [
        json!({"back_pocket": 1.0}),
        json!({"back_pocket": 1.0, "pocket_width": 140.0}),
        json!({"back_pocket": 1.0, "elastic_waist": 1.0}),
        json!({"back_pocket": 1.0, "front_tuck": 30.0, "side_pocket": 1.0}),
        json!({"back_pocket": 1.0, "crotch_depth": 245.0, "hip_depth": 155.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        assert!(
            d["warnings"]
                .as_array()
                .is_none_or(|w| w.iter().all(|x| x["field"] != "back_pocket")),
            "{v} {d}"
        );
        let ps = d["pieces"].as_array().unwrap();
        assert!(ps.iter().any(|p| p["name"] == "BackPocket"));
        let back = ps.iter().find(|p| p["name"] == "BackPants").unwrap();
        let marks = back["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count();
        assert!(marks >= 6, "{marks}");
        let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
        assert!(r.get("field").is_none(), "{r}");
    }
}

#[test]
fn pants_front_fly() {
    for v in [
        json!({"front_fly": 1.0}),
        json!({"front_fly": 1.0, "pocket_width": 150.0, "back_pocket": 1.0}),
        json!({"front_fly": 1.0, "front_tuck": 30.0, "side_pocket": 1.0}),
        json!({"front_fly": 1.0, "waist": 610.0, "hip": 870.0}),
        json!({"front_fly": 1.0, "waist": 670.0, "hip": 950.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert!(d.get("field").is_none(), "{v} {d}");
        assert!(
            d["warnings"]
                .as_array()
                .is_none_or(|w| w.iter().all(|x| x["field"] != "pocket_width")),
            "{v} {d}"
        );
        let ps = d["pieces"].as_array().unwrap();
        assert!(
            ps.iter().any(|p| p["name"] == "FlyFacing")
                && ps.iter().any(|p| p["name"] == "FlyShield")
        );
        let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
        assert!(r.get("field").is_none(), "{r}");
    }
    let e = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"front_fly": 1.0, "elastic_waist": 1.0}}),
    );
    assert_eq!(e["field"], "front_fly");
}

#[test]
fn pants_waistband_notches_and_loops() {
    let belt = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Waistband")
            .unwrap()
            .clone()
    };
    let len = |b: &Value| {
        b["paths"][0]["pts"][1][0].as_f64().unwrap() - b["paths"][0]["pts"][0][0].as_f64().unwrap()
    };
    for (v, ov) in [
        (json!({}), 30.0),
        (json!({"front_fly": 1.0, "belt_loops": 1.0}), 40.0),
        (
            json!({"front_tuck": 30.0, "side_pocket": 1.0, "belt_loops": 1.0, "front_fly": 1.0}),
            40.0,
        ),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        let (f, b) = (
            d["fit"]["waist_seam_front"].as_f64().unwrap(),
            d["fit"]["waist_seam_back"].as_f64().unwrap(),
        );
        let bl = belt(&d);
        assert!((len(&bl) - (2.0 * (f + b) + ov)).abs() < 1e-6);
        let notches = bl["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count();
        assert_eq!(notches, 4);
        let has_loops = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "BeltLoop");
        assert_eq!(has_loops, v.get("belt_loops").is_some());
    }
    let e = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"belt_loops": 1.0, "elastic_waist": 1.0}}),
    );
    assert_eq!(e["field"], "belt_loops");
}

#[test]
fn skirt_waistband_matches_waist_seams() {
    for (g, v) in [
        ("tight", json!({})),
        ("aline", json!({})),
        ("tight", json!({"yoke_depth": 80.0, "slit_length": 150.0})),
    ] {
        let d = call_json(json!({"op": "draft", "garment": g, "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        let (f, b) = (
            d["fit"]["waist_seam_front"].as_f64().unwrap(),
            d["fit"]["waist_seam_back"].as_f64().unwrap(),
        );
        assert!((2.0 * (f + b) - 650.0).abs() < 25.0, "{g} {f} {b}");
        let bl = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Waistband")
            .unwrap();
        let x = |i: usize| bl["paths"][0]["pts"][i][0].as_f64().unwrap();
        assert!((x(1) - x(0) - (2.0 * (f + b) + 30.0)).abs() < 1e-6);
        assert_eq!(
            bl["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["role"] == "Notch")
                .count(),
            4
        );
    }
}

#[test]
fn render_gives_cut_counts() {
    let d = call_json(json!({"op": "draft", "garment": "pants", "values": {"side_pocket": 1.0}}));
    let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
    let cut = |n: &str| {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["cutn"]
            .clone()
    };
    assert_eq!(cut("FrontPants"), json!([2, true, false]));
    assert_eq!(cut("PocketBag"), json!([4, true, false]));
    assert_eq!(cut("Waistband"), json!([1, false, false]));
}

#[test]
fn flare_and_gather_belt_notches() {
    let notches = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let f = call_json(json!({"op": "draft", "garment": "flare", "values": {}}));
    assert_eq!(notches(&f, "Waistband"), 4);
    assert_eq!(notches(&f, "FrontFlare"), 1);
    assert_eq!(notches(&f, "BackFlare"), 1);
    let g = call_json(json!({"op": "draft", "garment": "gather", "values": {}}));
    assert_eq!(notches(&g, "Waistband"), 8);
    let e =
        call_json(json!({"op": "draft", "garment": "gather", "values": {"elastic_waist": 1.0}}));
    assert_eq!(notches(&e, "Waistband"), 0);
}

#[test]
fn dress_bodice_waist_notches() {
    let count = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let plain = call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {}}));
    let d = call_json(json!({"op": "draft", "garment": "dress", "values": {}}));
    assert!(d.get("field").is_none(), "{d}");
    assert_eq!(count(&d, "BackBodice"), count(&plain, "BackBodice") + 3);
    let extra = count(&d, "FrontBodice") - count(&plain, "FrontBodice");
    assert_eq!(extra, 1);
}

#[test]
fn exports_write_cut_counts() {
    assert_eq!(cut_line_en("FrontPants"), "CUT 2 (1 PAIR)");
    assert_eq!(cut_line_en("PocketBag"), "CUT 4 (2 PAIRS)");
    assert_eq!(cut_line_en("Collar"), "CUT 2");
    assert_eq!(cut_line_en("Waistband"), "CUT 1");
    let d = call_json(json!({"op": "draft", "garment": "pants", "values": {}}));
    let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
    let on = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
    let off = call_json(json!({"op": "dxf", "parts": r["parts"]}));
    assert!(on["dxf"].as_str().unwrap().contains("CUT 2 (1 PAIR)"));
    assert!(!off["dxf"].as_str().unwrap().contains("CUT 2"));
    let pdf = call_json(json!({"op": "pdf", "parts": r["parts"], "counts": true}));
    assert!(pdf["pdf"].as_str().is_some());
}

#[test]
fn grain_heads_scale_with_short_lines() {
    let long = grain_heads(&[(0.0, 0.0), (0.0, 300.0)]);
    assert_eq!(long.len(), 4);
    let len = |s: &Vec<P>| (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1);
    assert!((len(&long[0]) - 10.0 * (1.0f64 + 0.45 * 0.45).sqrt()).abs() < 1e-9);
    let short = grain_heads(&[(0.0, 0.0), (15.0, 0.0)]);
    assert!(short.iter().all(|s| len(s) < 6.0));
    assert!(grain_heads(&[(0.0, 0.0), (0.5, 0.0)]).is_empty());
}

#[test]
fn pants_back_yoke() {
    let pc = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let plain = call_json(json!({"op": "draft", "garment": "pants", "values": {}}));
    let d = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"back_yoke": 80.0, "belt_loops": 1.0}}),
    );
    assert!(d.get("field").is_none(), "{d}");
    let back = pc(&d, "BackPants").unwrap();
    assert!(
        !back["paths"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q["role"] == "Dart")
    );
    assert!(pc(&d, "BackYoke").is_some());
    // ヨークの上の辺 ≈ 元の後ろのウエストの縫い目
    let (b0, b1) = (
        plain["fit"]["waist_seam_back"].as_f64().unwrap(),
        d["fit"]["waist_seam_back"].as_f64().unwrap(),
    );
    assert!((b0 - b1).abs() < 3.0, "{b0} {b1}");
    // ヨーク線の長さが上下で同じ（±2 mm）
    let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
    let part = |n: &str| {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()
            .clone()
    };
    let len = |p: &Value, i: usize| p["curves"][i]["len"].as_f64().unwrap();
    let (lo, yo) = (part("BackPants"), part("BackYoke"));
    assert!(
        (len(&lo, 2) - len(&yo, 0)).abs() < 2.0,
        "{} {}",
        len(&lo, 2),
        len(&yo, 0)
    );
    for (v, f) in [
        (json!({"back_yoke": 40.0}), "back_yoke"),
        (
            json!({"back_yoke": 80.0, "elastic_waist": 1.0}),
            "back_yoke",
        ),
    ] {
        let e = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(e["field"], f, "{e}");
    }
}

#[test]
fn pants_back_yoke_with_back_pocket() {
    let marks = |d: &Value| {
        let b = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "BackPants")
            .unwrap()
            .clone();
        b["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 3)
            .map(|q| q["pts"].clone())
            .collect::<Vec<_>>()
    };
    let plain =
        call_json(json!({"op": "draft", "garment": "pants", "values": {"back_pocket": 1.0}}));
    let cx = |m: &Vec<Value>| {
        let xs: Vec<f64> = m
            .iter()
            .flat_map(|p| {
                p.as_array()
                    .unwrap()
                    .iter()
                    .map(|q| q[0].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        0.5 * (xs.iter().cloned().fold(f64::MAX, f64::min)
            + xs.iter().cloned().fold(f64::MIN, f64::max))
    };
    let c0 = cx(&marks(&plain));
    for yk in [60.0, 80.0, 100.0] {
        let d = call_json(
            json!({"op": "draft", "garment": "pants", "values": {"back_yoke": yk, "back_pocket": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        assert!(
            d["warnings"]
                .as_array()
                .is_none_or(|w| w.iter().all(|x| x["field"] != "back_pocket")),
            "{d}"
        );
        let m = marks(&d);
        assert!(!m.is_empty());
        assert!((cx(&m) - c0).abs() < 5.0, "{yk} {} {c0}", cx(&m));
    }
}

#[test]
fn pants_turn_up() {
    for v in [
        json!({"turn_up": 40.0}),
        json!({"turn_up": 50.0, "back_yoke": 80.0, "belt_loops": 1.0, "pocket_width": 140.0}),
        json!({"turn_up": 30.0, "elastic_waist": 1.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        let t = v["turn_up"].as_f64().unwrap();
        let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
        let parts = r["parts"].as_array().unwrap();
        let fp = parts.iter().find(|p| p["name"] == "FrontPants").unwrap();
        let low = fp["cut"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q[1].as_f64().unwrap())
            .fold(f64::MAX, f64::min);
        assert!((low + 2.0 * t + 30.0).abs() < 3.0, "{low}");
        let folds = fp["darts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| {
                q.as_array().unwrap().len() == 2
                    && (q[0][1].as_f64().unwrap() - q[1][1].as_f64().unwrap()).abs() < 1e-6
                    && q[0][1].as_f64().unwrap() < 0.0
            })
            .count();
        assert_eq!(folds, 2);
        // パーツの外枠（裁ち線）がたがいに重ならない
        let bb = |p: &Value| {
            let c = p["cut"].as_array().unwrap();
            let xs = c.iter().map(|q| q[0].as_f64().unwrap());
            let ys = c.iter().map(|q| q[1].as_f64().unwrap());
            (
                xs.clone().fold(f64::MAX, f64::min),
                xs.fold(f64::MIN, f64::max),
                ys.clone().fold(f64::MAX, f64::min),
                ys.fold(f64::MIN, f64::max),
            )
        };
        let pants: Vec<_> = parts
            .iter()
            .filter(|p| p["name"] == "FrontPants" || p["name"] == "BackPants")
            .map(bb)
            .collect();
        for p in parts.iter().filter(|p| {
            p["name"] != "FrontPants" && p["name"] != "BackPants" && p["name"] != "BackYoke"
        }) {
            let b = bb(p);
            for a in &pants {
                assert!(
                    b.1 < a.0 || b.0 > a.1 || b.3 < a.2 || b.2 > a.3,
                    "{} {b:?} {a:?}",
                    p["name"]
                );
            }
        }
    }
    let e = call_json(json!({"op": "draft", "garment": "pants", "values": {"turn_up": 20.0}}));
    assert_eq!(e["field"], "turn_up");
}

#[test]
fn armhole_notches_match_sleeve() {
    let count = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let plain = call_json(json!({"op": "draft", "garment": "bodice", "values": {}}));
    for (g, v) in [
        ("bodice_sleeve", json!({})),
        ("bodice_sleeve", json!({"cuff_height": 50.0})),
        ("dress", json!({})),
    ] {
        let d = call_json(json!({"op": "draft", "garment": g, "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        assert_eq!(
            count(&d, "FrontBodice"),
            count(&plain, "FrontBodice")
                + 1
                + if g == "dress" {
                    count(&d, "FrontBodice") - count(&plain, "FrontBodice") - 1
                } else {
                    0
                },
            "{g}"
        );
        let back_extra = count(&d, "BackBodice") - count(&plain, "BackBodice");
        assert!(back_extra >= 2, "{g} {back_extra}");
    }
}

#[test]
fn back_pocket_flap() {
    for v in [
        json!({"back_pocket": 1.0, "pocket_flap": 1.0}),
        json!({"back_pocket": 1.0, "pocket_flap": 1.0, "back_yoke": 100.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert!(d.get("field").is_none(), "{d}");
        let ps = d["pieces"].as_array().unwrap();
        assert!(ps.iter().any(|p| p["name"] == "PocketFlap"));
        let w = d["warnings"].as_array().cloned().unwrap_or_default();
        assert!(w.iter().all(|x| x["field"] != "back_pocket"), "{d}");
    }
    assert_eq!(pattern_core::marker::cut_counts("PocketFlap"), (4, false));
    let e = call_json(json!({"op": "draft", "garment": "pants", "values": {"pocket_flap": 1.0}}));
    assert_eq!(e["field"], "pocket_flap");
}

#[test]
fn skirt_lining() {
    for g in ["tight", "aline"] {
        let d = call_json(json!({"op": "draft", "garment": g, "values": {"lining": 1.0}}));
        assert!(d.get("field").is_none(), "{d}");
        let ps = d["pieces"].as_array().unwrap();
        for n in ["FrontLining", "BackLining"] {
            assert!(ps.iter().any(|p| p["name"] == n), "{g} {n}");
        }
    }
    let d = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"lining": 1.0, "slit_length": 150.0}}),
    );
    assert!(d.get("field").is_none(), "{d}");
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    let bl = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "BackLining")
        .unwrap()
        .clone();
    let ys: Vec<f64> = bl["notch"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n[0][1].as_f64().unwrap())
        .collect();
    assert!(ys.iter().any(|y| (y - 160.0).abs() < 0.01), "{ys:?}");
    assert_eq!(pattern_core::marker::cut_counts("BackLining"), (2, true));
}

#[test]
fn skirt_seam_pocket() {
    for g in ["tight", "aline"] {
        let base =
            call_json(json!({"op": "draft", "garment": g, "values": {"pocket_width": 120.0}}));
        let d = call_json(
            json!({"op": "draft", "garment": g, "values": {"seam_pocket": 1.0, "lining": 1.0, "pocket_width": 120.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        let ps = d["pieces"].as_array().unwrap();
        let notches = |v: &Value, n: &str| {
            v["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .map(|p| {
                    p["paths"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|q| q["role"] == "Notch")
                        .count()
                })
        };
        for n in ["FrontSkirt", "BackSkirt"] {
            assert_eq!(
                notches(&d, n).unwrap(),
                notches(&base, n).unwrap() + 2,
                "{g} {n}"
            );
        }
        assert!(ps.iter().any(|p| p["name"] == "SeamPocketBag"));
    }
    // ヨーク付き: 下のスカートに合印、裏地の合印は表地と同じ高さ
    let last_notch_y = |v: &Value, name: &str| -> Vec<f64> {
        let p = v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap();
        let ys: Vec<f64> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect();
        ys[ys.len() - 2..].to_vec()
    };
    for (g, depth) in [("tight", 60.0), ("tight", 140.0), ("aline", 100.0)] {
        let d = call_json(
            json!({"op": "draft", "garment": g, "values": {"seam_pocket": 1.0, "yoke_depth": depth, "lining": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        for (s, l) in [("FrontSkirt", "FrontLining"), ("BackSkirt", "BackLining")] {
            let (a, b) = (last_notch_y(&d, s), last_notch_y(&d, l));
            for k in 0..2 {
                assert!((a[k] - b[k]).abs() < 1.0, "{g} {depth} {s} {a:?} {b:?}");
            }
        }
    }
    assert_eq!(pattern_core::marker::cut_counts("SeamPocketBag"), (4, true));
}

#[test]
fn gather_seam_pocket() {
    let n = |v: &Value, name: &str| {
        v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let base =
        call_json(json!({"op": "draft", "garment": "gather", "values": {"elastic_waist": 1.0}}));
    let d = call_json(
        json!({"op": "draft", "garment": "gather", "values": {"elastic_waist": 1.0, "seam_pocket": 1.0}}),
    );
    assert!(d.get("field").is_none(), "{d}");
    for t in ["FrontTier1", "BackTier1"] {
        assert_eq!(n(&d, t), n(&base, t) + 4);
    }
    assert!(
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "SeamPocketBag")
    );
    // ゴムなし: 右脇だけ（前は図の左の端、後ろは右の端）、袋布は 1 組
    let base = call_json(json!({"op": "draft", "garment": "gather", "values": {}}));
    let d = call_json(json!({"op": "draft", "garment": "gather", "values": {"seam_pocket": 1.0}}));
    assert!(d.get("field").is_none(), "{d}");
    let xs = |v: &Value, name: &str| -> Vec<f64> {
        v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| q["pts"][0][0].as_f64().unwrap())
            .collect()
    };
    for (t, left) in [("FrontTier1", true), ("BackTier1", false)] {
        let (a, b) = (xs(&base, t), xs(&d, t));
        assert_eq!(b.len(), a.len() + 2, "{t}");
        let lo = a.iter().cloned().fold(f64::MAX, f64::min);
        let hi = a.iter().cloned().fold(f64::MIN, f64::max);
        for x in &b[a.len()..] {
            assert!(if left { *x < lo } else { *x > hi }, "{t} {x}");
        }
    }
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"SeamPocketBagOne") && !names.contains(&"SeamPocketBag"));
    let e = call_json(
        json!({"op": "draft", "garment": "gather", "values": {"elastic_waist": 1.0, "seam_pocket": 1.0, "tiers": 3.0}}),
    );
    assert_eq!(e["field"], "seam_pocket", "{e}");
}

#[test]
fn dress_seam_pocket() {
    let n = |v: &Value, name: &str| {
        v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    for fl in [0.0, 150.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": fl}}));
        let d = call_json(
            json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": fl, "seam_pocket": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        assert_eq!(n(&d, "DressFrontSkirt"), n(&base, "DressFrontSkirt") + 4);
        assert_eq!(n(&d, "DressBackSkirt"), n(&base, "DressBackSkirt") + 2);
        assert!(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "SeamPocketBag")
        );
    }
}

#[test]
fn pants_seam_pocket() {
    let n = |v: &Value, name: &str| {
        v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    for el in [0.0, 1.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "pants", "values": {"elastic_waist": el}}));
        let d = call_json(
            json!({"op": "draft", "garment": "pants", "values": {"elastic_waist": el, "seam_pocket": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        for t in ["FrontPants", "BackPants"] {
            assert_eq!(n(&d, t), n(&base, t) + 2, "{t}");
        }
        assert!(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "SeamPocketBag")
        );
    }
    let e = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"seam_pocket": 1.0, "side_pocket": 1.0}}),
    );
    assert_eq!(e["field"], "seam_pocket", "{e}");
    // 後ろヨーク付き: 後ろの合印は下の後ろパンツとヨークに合わせて 2 つ
    for yk in [60.0, 100.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "pants", "values": {"back_yoke": yk}}));
        let d = call_json(
            json!({"op": "draft", "garment": "pants", "values": {"back_yoke": yk, "seam_pocket": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        let added =
            n(&d, "BackPants") + n(&d, "BackYoke") - n(&base, "BackPants") - n(&base, "BackYoke");
        assert_eq!(added, 2, "{yk}");
        assert_eq!(n(&d, "FrontPants"), n(&base, "FrontPants") + 2);
    }
}

#[test]
fn flare_seam_pocket() {
    let marks = |v: &Value, name: &str| -> Vec<f64> {
        v["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| q["pts"][0][0].as_f64().unwrap())
            .collect()
    };
    for sweep in [90.0, 180.0, 360.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "flare", "values": {"sweep": sweep}}));
        let d = call_json(
            json!({"op": "draft", "garment": "flare", "values": {"sweep": sweep, "seam_pocket": 1.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        for n in ["FrontFlare", "BackFlare"] {
            assert_eq!(marks(&d, n).len(), marks(&base, n).len() + 2, "{sweep} {n}");
        }
        // 前は図の左側（中心の合印より x が小さい）、後ろは図の右側
        let f = marks(&d, "FrontFlare");
        let b = marks(&d, "BackFlare");
        assert!(f[f.len() - 1] < f[0], "{f:?}");
        assert!(b[b.len() - 1] > b[0], "{b:?}");
        assert!(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "SeamPocketBagOne")
        );
    }
    assert_eq!(
        pattern_core::marker::cut_counts("SeamPocketBagOne"),
        (2, true)
    );
    let e = call_json(
        json!({"op": "draft", "garment": "flare", "values": {"seam_pocket": 1.0, "length": 250.0}}),
    );
    assert_eq!(e["field"], "seam_pocket");
}

#[test]
fn dress_patch_pocket() {
    for fl in [0.0, 150.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": fl}}));
        let d = call_json(
            json!({"op": "draft", "garment": "dress", "values": {"skirt_flare": fl, "pocket_width": 120.0}}),
        );
        assert!(d.get("field").is_none(), "{d}");
        let n = |v: &Value| {
            v["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "DressFrontSkirt")
                .unwrap()["paths"]
                .as_array()
                .unwrap()
                .len()
        };
        assert!(n(&d) > n(&base), "{fl}");
        assert!(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "Pocket")
        );
        let w = d["warnings"].as_array().cloned().unwrap_or_default();
        assert!(w.iter().all(|x| x["field"] != "pocket_width"), "{w:?}");
    }
}

#[test]
fn flare_patch_pocket() {
    let notches = |r: &Value| {
        let f = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontFlare")
            .unwrap();
        f["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .cloned()
            .collect::<Vec<_>>()
    };
    for sweep in [90.0, 180.0, 270.0, 360.0] {
        let base =
            call_json(json!({"op": "draft", "garment": "flare", "values": {"sweep": sweep}}));
        let r = call_json(
            json!({"op": "draft", "garment": "flare", "values": {"pocket_width": 140.0, "sweep": sweep}}),
        );
        assert!(r["error"].is_null(), "{sweep}: {}", r["error"]);
        let (n0, n) = (notches(&base).len(), notches(&r));
        assert_eq!(n.len(), n0 + 6, "{sweep}");
        // 左右の印は前中心について対称
        let cx = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontFlare")
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Grain")
            .unwrap()["pts"][0][0]
            .as_f64()
            .unwrap();
        let a = n[n0]["pts"][1][0].as_f64().unwrap() - cx;
        let b = n[n0 + 4]["pts"][1][0].as_f64().unwrap() - cx;
        assert!((a + b).abs() < 0.01, "{sweep}: {a} {b}");
        assert!(
            r["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "Pocket")
        );
    }
    // 丈が短いと収まらない（警告だけで印は付けない）
    let r = call_json(
        json!({"op": "draft", "garment": "flare", "values": {"pocket_width": 140.0, "pocket_depth": 150.0, "length": 280.0}}),
    );
    assert!(r["warnings"].to_string().contains("pocket_width"));
    let base = call_json(json!({"op": "draft", "garment": "flare", "values": {"length": 280.0}}));
    assert_eq!(notches(&r).len(), notches(&base).len());
}

#[test]
fn flare_lining() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let notches = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let lowest = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v[1].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .fold(f64::MAX, f64::min)
    };
    let r = call_json(json!({"op": "draft", "garment": "flare", "values": {"lining": 1.0}}));
    assert!(r["error"].is_null(), "{}", r["error"]);
    let (f, fl) = (
        piece(&r, "FrontFlare").unwrap(),
        piece(&r, "FrontFlareLining").unwrap(),
    );
    assert!(piece(&r, "BackFlareLining").is_some());
    // 裏地は扇の中心から測って 25 mm 短い（いちばん下の点の高さで比べる。中心の高さは丈で変わる）
    let fb = lowest(&f);
    let lb = lowest(&fl);
    let cy = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Grain")
            .unwrap()["pts"][0][1]
            .as_f64()
            .unwrap()
    };
    assert!(
        ((cy(&f) - fb) - (cy(&fl) - lb) - 25.0).abs() < 0.5,
        "{} {}",
        cy(&f) - fb,
        cy(&fl) - lb
    );
    // 脇ポケット付きで裏地にも合印
    let r2 = call_json(
        json!({"op": "draft", "garment": "flare", "values": {"lining": 1.0, "seam_pocket": 1.0}}),
    );
    assert!(notches(&piece(&r2, "FrontFlareLining").unwrap()) > notches(&fl));
    // 用尺に裏地は入らない
    let rr = render_of(&r);
    let m = call_json(
        json!({"op": "marker", "parts": rr["parts"], "fabric_width": 1500.0, "one_way": false}),
    );
    assert_eq!(m["ok"], true, "{m}");
    assert!(!m.to_string().contains("Lining"), "{m}");
    let short = call_json(
        json!({"op": "draft", "garment": "flare", "values": {"lining": 1.0, "length": 210.0}}),
    );
    assert_eq!(short["field"], "lining");
}

#[test]
fn pleat_zip_and_seam_pocket() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap()
    };
    // 縦の辺に付いた横向きの合印（5 mm）の x と高さ
    let side_marks = |p: &Value| -> Vec<(f64, f64)> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| {
                q["role"] == "Notch"
                    && (q["pts"][0][1].as_f64().unwrap() - q["pts"][1][1].as_f64().unwrap()).abs()
                        < 1e-6
            })
            .map(|q| {
                (
                    q["pts"][0][0].as_f64().unwrap(),
                    q["pts"][0][1].as_f64().unwrap(),
                )
            })
            .collect()
    };
    let r = call_json(json!({"op": "draft", "garment": "pleat", "values": {}}));
    let (f, b) = (piece(&r, "FrontPleat"), piece(&r, "BackPleat"));
    let (fm, bm) = (side_marks(&f), side_marks(&b));
    assert_eq!((fm.len(), bm.len()), (1, 1));
    // あき止まりはウエストから 20 cm、前は右の端、後ろは左の端
    assert!((fm[0].1 - 400.0).abs() < 1e-6 && (bm[0].1 - 400.0).abs() < 1e-6);
    assert!(fm[0].0 > bm[0].0 - 1000.0 && fm[0].0 > 900.0);
    // 腰丈が深いとあき止まりも下がる
    let r3 = call_json(json!({"op": "draft", "garment": "pleat", "values": {"hip_depth": 300.0}}));
    assert!((side_marks(&piece(&r3, "FrontPleat"))[0].1 - 300.0).abs() < 1e-6);
    let r2 = call_json(json!({"op": "draft", "garment": "pleat", "values": {"seam_pocket": 1.0}}));
    assert_eq!(side_marks(&piece(&r2, "FrontPleat")).len(), 3);
    assert_eq!(side_marks(&piece(&r2, "BackPleat")).len(), 3);
    assert!(
        r2["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "SeamPocketBagOne")
    );
}

#[test]
fn web_sizes_draft_everywhere() {
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let rows = g["sizes"].as_array().unwrap();
        for row in rows {
            let r = call_json(json!({"op": "draft", "garment": g["id"], "values": row["values"]}));
            assert_eq!(r["ok"], true, "{} {}: {}", g["id"], row["name"], r);
            // 紳士・子どもの行は警告なしで作れる
            if row["table"] != "w" {
                assert_eq!(
                    r["warnings"].as_array().map_or(0, |w| w.len()),
                    0,
                    "{} {}: {}",
                    g["id"],
                    row["name"],
                    r["warnings"]
                );
            }
        }
        // 紳士・子どもの行は形を変えても作れる（ラグラン・フード、ゴム入りウエスト）
        let extra = match g["id"].as_str().unwrap() {
            "tee" => json!({"raglan": 1, "hood": 1}),
            "pants" => json!({"elastic_waist": 1}),
            _ => continue,
        };
        for row in rows.iter().filter(|r| r["table"] != "w") {
            let mut v = row["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let r = call_json(json!({"op": "draft", "garment": g["id"], "values": v}));
            assert_eq!(
                r["ok"], true,
                "{} {} +{}: {}",
                g["id"], row["name"], extra, r
            );
        }
    }
    // 7・9・11 号は pattern-core の表と同じ
    for ((n, w, h), (_, b)) in pattern_core::sizes::SIZES
        .iter()
        .zip(pattern_core::sizes::BUST_SIZES)
    {
        let row = WEB_SIZES.iter().find(|r| r.0 == *n).unwrap();
        assert_eq!((row.1, row.2, row.3), (*w, *h, b));
    }
}

#[test]
fn aline_wrap_skirt() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let xs = |p: &Value, role: &str| -> Vec<f64> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == role)
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v[0].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let r = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"wrap_overlap": 150.0, "pocket_width": 120.0}}),
    );
    assert!(r["error"].is_null(), "{}", r["error"]);
    let f = piece(&r, "FrontSkirt").unwrap();
    let min = xs(&f, "Stitch").into_iter().fold(f64::MAX, f64::min);
    assert!((min + 150.0).abs() < 1e-6);
    // ポケットの印は前中心より内側
    let marks_min = f["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["role"] == "Notch")
        .flat_map(|q| {
            q["pts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v[0].as_f64().unwrap())
                .collect::<Vec<_>>()
        })
        .fold(f64::MAX, f64::min);
    assert!(marks_min >= -0.01, "{marks_min}");
    let (wf, wb) = (
        r["fit"]["waist_seam_front"].as_f64().unwrap(),
        r["fit"]["waist_seam_back"].as_f64().unwrap(),
    );
    let belt = piece(&r, "Waistband").unwrap();
    let bx = xs(&belt, "Stitch");
    let len =
        bx.iter().cloned().fold(f64::MIN, f64::max) - bx.iter().cloned().fold(f64::MAX, f64::min);
    assert!((len - (2.0 * (wf + wb) + 300.0)).abs() < 0.01, "{len}");
    assert!(piece(&r, "Tie").is_some());
    // 後ろ中心のあき止まりの合印がない（ファスナーなし）
    let base = call_json(json!({"op": "draft", "garment": "aline", "values": {}}));
    let notches = |r: &Value| {
        piece(r, "BackSkirt").unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    assert_eq!(notches(&r), notches(&base) - 1);
    let e = call_json(json!({"op": "draft", "garment": "aline", "values": {"wrap_overlap": 50.0}}));
    assert_eq!(e["field"], "wrap_overlap");
}

#[test]
fn pleat_lining() {
    let names = |r: &Value| -> Vec<String> {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let r = call_json(json!({"op": "draft", "garment": "pleat", "values": {"lining": 1}}));
    assert_eq!(r["ok"], true, "{r}");
    let n = names(&r);
    assert!(
        n.contains(&"FrontLining".into()) && n.contains(&"BackLining".into()),
        "{n:?}"
    );
    let ys = |p: &Value| -> (f64, f64) {
        let v: Vec<f64> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t[1].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        (
            v.iter().cloned().fold(f64::MAX, f64::min),
            v.iter().cloned().fold(f64::MIN, f64::max),
        )
    };
    let piece = |n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap()
    };
    let (a, b) = ys(&piece("FrontPleat"));
    let (c, d) = ys(&piece("FrontLining"));
    assert!(
        // 裏地の脇の上端は中心より 10 mm 高い（タイトと同じ形）ので、全体の高さの差は 25 − 10 mm
        ((b - a) - (d - c) - 15.0).abs() < 2.0,
        "{} {}",
        b - a,
        d - c
    );
    let notches = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let l0 = notches(&piece("FrontLining"));
    assert!(l0 >= 1);
    let r2 = call_json(
        json!({"op": "draft", "garment": "pleat", "values": {"lining": 1, "seam_pocket": 1}}),
    );
    assert_eq!(r2["ok"], true, "{r2}");
    let fl = r2["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "FrontLining")
        .cloned()
        .unwrap();
    assert_eq!(notches(&fl), l0 + 2);
    assert!(
        fl["labels"][0]["ja"]
            .as_str()
            .unwrap()
            .contains("ポケット口")
    );
    let r3 = call_json(
        json!({"op": "draft", "garment": "pleat", "values": {"lining": 1, "length": 300}}),
    );
    assert_eq!(r3["ok"], false, "{r3}");
    assert_eq!(r3["field"], "lining");
}

#[test]
fn gather_lining() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let ext = |p: &Value| -> (f64, f64) {
        let v: Vec<(f64, f64)> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let w = v.iter().map(|q| q.0).fold(f64::MIN, f64::max)
            - v.iter().map(|q| q.0).fold(f64::MAX, f64::min);
        let h = v.iter().map(|q| q.1).fold(f64::MIN, f64::max)
            - v.iter().map(|q| q.1).fold(f64::MAX, f64::min);
        (w, h)
    };
    let r =
        call_json(json!({"op": "draft", "garment": "gather", "values": {"lining": 1, "tiers": 2}}));
    assert_eq!(r["ok"], true, "{r}");
    let fl = piece(&r, "FrontGatherLining").unwrap();
    assert!(piece(&r, "BackGatherLining").is_some());
    let (w, h) = ext(&fl);
    assert!((w - 650.0 * 1.5 / 2.0).abs() < 1.0, "{w}");
    assert!((h - 575.0).abs() < 1.0, "{h}");
    assert_eq!(
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == "Waistband")
            .count(),
        1
    );
    // ゴム入りは表と同じ倍率
    let r = call_json(
        json!({"op": "draft", "garment": "gather", "values": {"lining": 1, "elastic_waist": 1, "gather": 2.0, "seam_pocket": 1}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let fl = piece(&r, "FrontGatherLining").unwrap();
    assert!((ext(&fl).0 - 650.0).abs() < 1.0);
    let notches = fl["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["role"] == "Notch")
        .count();
    assert!(notches >= 4, "{notches}");
    let r = call_json(
        json!({"op": "draft", "garment": "gather", "values": {"lining": 1, "length": 210}}),
    );
    assert_eq!(r["ok"], false);
    assert_eq!(r["field"], "lining");
}

#[test]
fn dress_lining() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let ext = |p: &Value| -> (f64, f64) {
        let v: Vec<(f64, f64)> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let w = v.iter().map(|q| q.0).fold(f64::MIN, f64::max)
            - v.iter().map(|q| q.0).fold(f64::MAX, f64::min);
        let h = v.iter().map(|q| q.1).fold(f64::MIN, f64::max)
            - v.iter().map(|q| q.1).fold(f64::MAX, f64::min);
        (w, h)
    };
    let r = call_json(json!({"op": "draft", "garment": "dress", "values": {"lining": 1}}));
    assert_eq!(r["ok"], true, "{r}");
    let fh = r["fit"]["waist_seam_front"].as_f64().unwrap();
    let (fs, fl) = (
        piece(&r, "DressFrontSkirt").unwrap(),
        piece(&r, "DressFrontLining").unwrap(),
    );
    assert!(piece(&r, "DressBackLining").is_some());
    assert!((ext(&fl).0 - 2.0 * fh * 1.5).abs() < 1.0, "{}", ext(&fl).0);
    assert!((ext(&fs).1 - ext(&fl).1 - 25.0).abs() < 1.0);
    assert_eq!(
        pattern_core::marker::cut_counts("DressBackLining"),
        (2, true)
    );
    // 広がり 15 cm・ギャザー 1 倍、短めの丈でも表が通れば裏地も作れる
    let r = call_json(
        json!({"op": "draft", "garment": "dress", "values": {"lining": 1, "skirt_length": 500, "skirt_flare": 150, "skirt_gather": 1.0, "seam_pocket": 1}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let notches = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    assert_eq!(
        notches(&piece(&r, "DressFrontLining").unwrap()),
        notches(&piece(&r, "DressFrontSkirt").unwrap())
    );
    let r = call_json(
        json!({"op": "draft", "garment": "dress", "values": {"lining": 1, "skirt_length": 300}}),
    );
    assert_eq!(r["ok"], true, "{r}");
}

#[test]
fn aline_wrap_seam_pocket_lining() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap()
    };
    let notches = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let width = |p: &Value| -> f64 {
        let v: Vec<f64> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t[0].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
    };
    let plain = call_json(json!({"op": "draft", "garment": "aline", "values": {"lining": 1.0}}));
    let r = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"wrap_overlap": 150.0, "lining": 1.0}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let (a, b) = (piece(&plain, "FrontLining"), piece(&r, "FrontLining"));
    assert!(
        (width(&b) - width(&a) - 150.0).abs() < 1.0,
        "{} {}",
        width(&a),
        width(&b)
    );
    assert_eq!(notches(&b), notches(&a) + 2);
    // 後ろの裏地にはファスナーのあき止まりがない
    assert_eq!(
        notches(&piece(&r, "BackLining")),
        notches(&piece(&plain, "BackLining")) - 1
    );
    let r2 = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"wrap_overlap": 150.0, "lining": 1.0, "seam_pocket": 1.0}}),
    );
    assert_eq!(r2["ok"], true, "{r2}");
    assert_eq!(notches(&piece(&r2, "FrontLining")), notches(&b) + 2);
    assert_eq!(
        notches(&piece(&r2, "FrontSkirt")),
        notches(&piece(&r, "FrontSkirt")) + 2
    );
    assert!(
        r2["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "SeamPocketBag")
    );
}

#[test]
fn aline_wrap_yoke() {
    let piece = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap()
    };
    let notches = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let width = |p: &Value| -> f64 {
        let v: Vec<f64> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t[0].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
    };
    let base =
        call_json(json!({"op": "draft", "garment": "aline", "values": {"yoke_depth": 60.0}}));
    let r = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"yoke_depth": 60.0, "wrap_overlap": 150.0}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    for n in ["FrontYoke", "FrontSkirt"] {
        let (a, b) = (piece(&base, n), piece(&r, n));
        assert!((width(&b) - width(&a) - 150.0).abs() < 1.0, "{n}");
        assert!(notches(&b) >= notches(&a) + 2, "{n}");
    }
    assert!(
        piece(&r, "FrontYoke")["labels"][0]["ja"]
            .as_str()
            .unwrap()
            .contains("重ねる")
    );
    let (f, b) = (
        r["fit"]["waist_seam_front"].as_f64().unwrap(),
        r["fit"]["waist_seam_back"].as_f64().unwrap(),
    );
    assert!((width(&piece(&r, "Waistband")) - (2.0 * (f + b) + 300.0)).abs() < 1.0);
    let r2 = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"yoke_depth": 60.0, "wrap_overlap": 150.0, "lining": 1.0, "seam_pocket": 1.0, "pocket_width": 120.0}}),
    );
    assert_eq!(r2["ok"], true, "{r2}");
}

#[test]
fn marker_lining() {
    let mk = |garment: &str, values: Value, lining: bool, width: f64| {
        let d = call_json(json!({"op": "draft", "garment": garment, "values": values}));
        let r = render_of(&d);
        call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": width, "one_way": false, "lining": lining}),
        )
    };
    let names = |m: &Value| -> Vec<String> {
        m["placed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let m = mk("tight", json!({"lining": 1}), true, 1100.0);
    assert_eq!(m["ok"], true, "{m}");
    let n = names(&m);
    assert_eq!(n.len(), 4, "{n:?}");
    assert!(n.iter().all(|x| x.ends_with("Lining")));
    assert!(m["pdf"].as_str().is_some_and(|x| !x.is_empty()));
    let shell = mk("tight", json!({"lining": 1}), false, 1100.0);
    assert!(names(&shell).iter().all(|x| !x.ends_with("Lining")));
    let e = mk("tight", json!({}), true, 1100.0);
    assert_eq!(e["ok"], false);
    let f = mk("flare", json!({"lining": 1, "sweep": 180}), true, 1500.0);
    assert_eq!(f["ok"], true, "{f}");
    assert_eq!(names(&f).len(), 2);
}

#[test]
fn marker_fusible() {
    let mk = |garment: &str, values: Value, extra: Value| {
        let d = call_json(json!({"op": "draft", "garment": garment, "values": values}));
        let r = render_of(&d);
        let mut req =
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "one_way": false});
        for (k, v) in extra.as_object().unwrap() {
            req[k] = v.clone();
        }
        (r, call_json(req))
    };
    let names = |m: &Value| -> Vec<String> {
        m["placed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let (r, m) = mk("tight", json!({}), json!({"fusible": true}));
    assert_eq!(m["ok"], true, "{m}");
    assert_eq!(names(&m), vec!["Waistband".to_string()]);
    let wb = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Waistband")
        .unwrap();
    assert_eq!(wb["fusn"], json!([1, false]));
    let fs = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "FrontSkirt")
        .unwrap();
    assert!(fs["fusn"].is_null());
    let (_, m) = mk(
        "bodice_sleeve_shirt",
        json!({"cuff_height": 60}),
        json!({"fusible": true}),
    );
    assert_eq!(m["ok"], true, "{m}");
    let n = names(&m);
    for want in ["ShirtCollar", "CollarStand", "Cuff"] {
        assert!(n.iter().any(|x| x == want), "{want} {n:?}");
    }
    assert_eq!(n.iter().filter(|x| *x == "Cuff").count(), 2);
    // ゴム通しのベルトには貼らない
    let (r, m) = mk(
        "gather",
        json!({"elastic_waist": 1}),
        json!({"fusible": true}),
    );
    assert_eq!(m["ok"], false, "{m}");
    let wb = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Waistband")
        .unwrap();
    assert!(wb["fusn"].is_null());
    let (_, m) = mk(
        "tight",
        json!({"lining": 1}),
        json!({"fusible": true, "lining": true}),
    );
    assert_eq!(m["ok"], false);
}

#[test]
fn fuse_count_on_saved_pattern() {
    let dxf = |garment: &str, values: Value| {
        let d = call_json(json!({"op": "draft", "garment": garment, "values": values}));
        let r = render_of(&d);
        let o = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
        o["dxf"].as_str().unwrap().to_string()
    };
    let t = dxf("tight", json!({}));
    assert!(t.contains("CUT 1 / FUSE 1"), "tight");
    let g = dxf("gather", json!({"elastic_waist": 1}));
    assert!(!g.contains("FUSE"), "elastic");
    let s = dxf("bodice_sleeve_shirt", json!({"cuff_height": 60}));
    assert!(s.contains("CUT 2 / FUSE 2"), "cuff");
}

#[test]
fn pants_knee_lining() {
    let ys = |p: &Value| -> (f64, f64) {
        let v: Vec<f64> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t[1].as_f64().unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        (
            v.iter().cloned().fold(f64::MAX, f64::min),
            v.iter().cloned().fold(f64::MIN, f64::max),
        )
    };
    let m = pattern_core::PantsMeasurements::default();
    let yk = 0.55 * (m.length - m.crotch_depth - m.crotch_ease);
    for extra in [
        json!({}),
        json!({"front_tuck": 25.0}),
        json!({"front_fly": 1, "side_pocket": 1, "turn_up": 40.0}),
        json!({"elastic_waist": 1, "hem": 600.0}),
    ] {
        let mut v = json!({"knee_lining": 1});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let r = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(r["ok"], true, "{extra} {r}");
        let ps = r["pieces"].as_array().unwrap();
        let k = ps
            .iter()
            .find(|p| p["name"] == "FrontKneeLining")
            .expect("knee lining");
        let f = ps.iter().find(|p| p["name"] == "FrontPants").unwrap();
        let (lo, hi) = ys(k);
        assert!((lo - (yk - 100.0)).abs() < 1.0, "{extra} {lo}");
        assert!((hi - ys(f).1).abs() < 1.0, "{extra}");
        // 曲線が細かい区間に分かれていない
        let n = k["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .count();
        assert!(n <= 12, "{n}");
        let rd = render_of(&r);
        let mk = call_json(
            json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "lining": true}),
        );
        assert_eq!(mk["ok"], true, "{mk}");
        assert_eq!(mk["placed"].as_array().unwrap().len(), 2);
    }
    assert_eq!(
        pattern_core::marker::cut_counts("FrontKneeLining"),
        (2, true)
    );
}

#[test]
fn bodice_lining() {
    let stitch = |p: &Value| -> Vec<Vec<f64>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| vec![t[0].as_f64().unwrap(), t[1].as_f64().unwrap()])
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    for extra in [
        json!({}),
        json!({"armhole_raise": 15.0, "shoulder_narrow": 20.0}),
        json!({"facing_combined": 1}),
    ] {
        let mut v = json!({"bodice_lining": 1});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let r = call_json(json!({"op": "draft", "garment": "bodice", "values": v}));
        assert_eq!(r["ok"], true, "{extra} {r}");
        let ps = r["pieces"].as_array().unwrap();
        assert!(
            !ps.iter()
                .any(|p| p["name"].as_str().unwrap().contains("Facing")),
            "{extra}"
        );
        for (s, l) in [
            ("FrontBodice", "FrontBodiceLining"),
            ("BackBodice", "BackBodiceLining"),
        ] {
            let a = ps.iter().find(|p| p["name"] == s).unwrap();
            let b = ps.iter().find(|p| p["name"] == l).expect(l);
            assert_eq!(
                a["paths"].as_array().unwrap().len(),
                b["paths"].as_array().unwrap().len()
            );
            let (sa, sb) = (stitch(a), stitch(b));
            let dy = sb[0][1] - sa[0][1];
            assert!(dy < -100.0, "{dy}");
            for (p, q) in sa.iter().zip(&sb) {
                assert!((p[0] - q[0]).abs() < 1e-6 && (p[1] + dy - q[1]).abs() < 1e-6);
            }
        }
        let rd = render_of(&r);
        let mk = call_json(
            json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "lining": true}),
        );
        assert_eq!(mk["ok"], true, "{mk}");
        assert_eq!(mk["placed"].as_array().unwrap().len(), 4);
    }
    let r = call_json(
        json!({"op": "draft", "garment": "bodice", "values": {"bodice_lining": 1, "front_extension": 15.0}}),
    );
    assert_eq!(r["ok"], false);
    assert_eq!(r["field"], "bodice_lining");
    assert_eq!(
        pattern_core::marker::cut_counts("BackBodiceLining"),
        (2, true)
    );
}

fn size_values(g: &str, size: &str) -> Value {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == g)
        .unwrap();
    let row = gm["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == size)
        .unwrap();
    row["values"].clone()
}

#[test]
fn chest_pocket() {
    let marks = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    for g in [
        "bodice",
        "bodice_sleeve",
        "bodice_sleeve_collar",
        "bodice_sleeve_flat",
        "bodice_sleeve_shirt",
        "dress",
    ] {
        for size in ["5", "9", "15"] {
            for extra in [
                json!({}),
                json!({"shoulder_narrow": 30.0, "armhole_raise": 20.0}),
                json!({"bodice_lining": 1}),
                json!({"front_extension": 20.0}),
            ] {
                if g != "bodice"
                    && extra
                        .as_object()
                        .unwrap()
                        .keys()
                        .any(|k| k != "front_extension")
                {
                    continue;
                }
                if g == "dress" && !extra.as_object().unwrap().is_empty() {
                    continue;
                }
                let mut v = size_values(g, size);
                for (k, x) in extra.as_object().unwrap() {
                    v[k] = x.clone();
                }
                let base = call_json(json!({"op": "draft", "garment": g, "values": v.clone()}));
                v["chest_pocket"] = json!(1);
                let mut v2 = v.clone();
                let r = call_json(json!({"op": "draft", "garment": g, "values": v}));
                assert_eq!(r["ok"], true, "{g} {size} {extra} {r}");
                assert!(
                    r["warnings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|w| w["field"] != "chest_pocket"),
                    "{g} {size} {extra} {}",
                    r["warnings"]
                );
                let ps = r["pieces"].as_array().unwrap();
                assert_eq!(ps.iter().filter(|p| p["name"] == "ChestPocket").count(), 1);
                let f = |d: &Value| {
                    marks(
                        d["pieces"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|p| p["name"] == "FrontBodice")
                            .unwrap(),
                    )
                };
                assert_eq!(f(&r), f(&base) + 3, "{g} {size}");
                assert_eq!(base["pieces"].as_array().unwrap().len() + 1, ps.len());
                v2["chest_flap"] = json!(1);
                let r2 = call_json(json!({"op": "draft", "garment": g, "values": v2}));
                assert_eq!(r2["ok"], true, "{g} {size} {extra} {r2}");
                assert!(
                    r2["warnings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|w| w["field"] != "chest_pocket"),
                    "flap {g} {size} {extra}"
                );
                assert_eq!(f(&r2), f(&base) + 6, "{g} {size}");
                assert_eq!(
                    r2["pieces"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|p| p["name"] == "ChestFlap")
                        .count(),
                    1
                );
            }
        }
    }
}

#[test]
fn chest_flap_needs_pocket() {
    let r = call_json(json!({"op": "draft", "garment": "bodice", "values": {"chest_flap": 1}}));
    assert_eq!(r["field"], "chest_flap");
    assert_eq!(pattern_core::marker::cut_counts("ChestFlap"), (2, false));
    assert_eq!(
        pattern_core::marker::fusible_counts("ChestFlap"),
        Some((1, false))
    );
}

#[test]
fn aline_slit() {
    for extra in [
        json!({}),
        json!({"flare": 0.0}),
        json!({"flare": 105.0}),
        json!({"yoke_depth": 80.0, "seam_pocket": 1}),
        json!({"wrap_overlap": 150.0, "lining": 1}),
        json!({"lining": 1, "seam_pocket": 1}),
    ] {
        let mut v = json!({"slit_length": 150.0});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let r = call_json(json!({"op": "draft", "garment": "aline", "values": v}));
        assert_eq!(r["ok"], true, "{extra} {r}");
        let back = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "BackSkirt")
            .unwrap();
        let st: Vec<&Value> = back["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .collect();
        assert_eq!(
            st.last().unwrap()["pts"].as_array().unwrap().len(),
            5,
            "{extra}"
        );
    }
    let r = call_json(json!({"op": "draft", "garment": "aline", "values": {"slit_length": 50.0}}));
    assert_eq!(r["field"], "slit_length");
}

#[test]
fn skirt_belt_loops() {
    for g in ["tight", "aline"] {
        for extra in [
            json!({}),
            json!({"yoke_depth": 80.0}),
            json!({"lining": 1, "slit_length": 150.0}),
            json!({"seam_pocket": 1, "pocket_width": 140.0}),
        ] {
            if g == "aline" && extra.get("slit_length").is_some() {
                continue;
            }
            let mut v = json!({"belt_loops": 1});
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let r = call_json(json!({"op": "draft", "garment": g, "values": v}));
            assert_eq!(r["ok"], true, "{g} {extra} {r}");
            let ps = r["pieces"].as_array().unwrap();
            assert_eq!(ps.iter().filter(|p| p["name"] == "BeltLoop").count(), 1);
            let wb = ps.iter().find(|p| p["name"] == "Waistband").unwrap();
            assert_eq!(
                wb["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|q| q["role"] == "Dart")
                    .count(),
                5
            );
        }
    }
    let r = call_json(
        json!({"op": "draft", "garment": "aline", "values": {"belt_loops": 1, "wrap_overlap": 150.0}}),
    );
    assert_eq!(r["field"], "belt_loops");
}

#[test]
fn even_skirt_belt_loops() {
    for g in ["flare", "gather", "pleat"] {
        for extra in [json!({}), json!({"lining": 1}), json!({"seam_pocket": 1})] {
            if g == "gather" && extra.get("seam_pocket").is_some() {
                continue;
            }
            let mut v = json!({"belt_loops": 1});
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let r = call_json(json!({"op": "draft", "garment": g, "values": v}));
            assert_eq!(r["ok"], true, "{g} {extra} {r}");
            let ps = r["pieces"].as_array().unwrap();
            assert_eq!(
                ps.iter().filter(|p| p["name"] == "BeltLoop").count(),
                1,
                "{g}"
            );
            let wb = ps.iter().find(|p| p["name"] == "Waistband").unwrap();
            assert_eq!(
                wb["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|q| q["role"] == "Dart")
                    .count(),
                5
            );
        }
    }
    let r = call_json(
        json!({"op": "draft", "garment": "gather", "values": {"belt_loops": 1, "elastic_waist": 1}}),
    );
    assert_eq!(r["field"], "belt_loops");
}

#[test]
fn round_pockets() {
    let cases = [
        ("tight", json!({"pocket_width": 140.0})),
        (
            "pants",
            json!({"pocket_width": 140.0, "back_pocket": 1, "pocket_flap": 1}),
        ),
        (
            "bodice_sleeve_shirt",
            json!({"chest_pocket": 1, "chest_flap": 1}),
        ),
        ("dress", json!({"pocket_width": 140.0, "chest_pocket": 1})),
    ];
    for (g, v) in cases {
        let mut v2 = v.clone();
        v2["pocket_round"] = json!(1);
        let r = call_json(json!({"op": "draft", "garment": g, "values": v2}));
        assert_eq!(r["ok"], true, "{g} {r}");
        let mut n = 0;
        for p in r["pieces"].as_array().unwrap() {
            let name = p["name"].as_str().unwrap();
            let st = p["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["role"] == "Stitch")
                .count();
            if ["Pocket", "BackPocket", "ChestPocket"].contains(&name) {
                assert_eq!(st, 6, "{g} {name}");
                n += 1;
            }
            if name.ends_with("Flap") {
                assert_eq!(st, 1);
            }
        }
        assert!(n >= 1, "{g}");
        let rd = render_of(&r);
        assert_eq!(rd["ok"], true, "{g}");
    }
}

#[test]
fn dress_sash() {
    for extra in [
        json!({}),
        json!({"lining": 1, "pocket_width": 140.0, "seam_pocket": 1, "chest_pocket": 1}),
    ] {
        let mut v = json!({"sash": 1});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let r = call_json(json!({"op": "draft", "garment": "dress", "values": v}));
        assert_eq!(r["ok"], true, "{extra} {r}");
        let rd = render_of(&r);
        let parts = rd["parts"].as_array().unwrap();
        let bb = |p: &Value| {
            let c = p["cut"].as_array().unwrap();
            let xs: Vec<f64> = c.iter().map(|q| q[0].as_f64().unwrap()).collect();
            let ys: Vec<f64> = c.iter().map(|q| q[1].as_f64().unwrap()).collect();
            (
                xs.iter().cloned().fold(f64::MAX, f64::min),
                xs.iter().cloned().fold(f64::MIN, f64::max),
                ys.iter().cloned().fold(f64::MAX, f64::min),
                ys.iter().cloned().fold(f64::MIN, f64::max),
            )
        };
        let s = parts.iter().find(|p| p["name"] == "Sash").expect("sash");
        let a = bb(s);
        let m = pattern_core::BodiceMeasurements::default();
        assert!(
            (a.1 - a.0 - (m.waist + 1200.0) / 2.0 - 20.0).abs() < 1.0,
            "{a:?}"
        );
        // 結んだ先を 30 cm にすると、半分の長さは 25 cm 短くなる
        let mut v2 = v.clone();
        v2["sash_tail"] = json!(300.0);
        let r2 = call_json(json!({"op": "draft", "garment": "dress", "values": v2}));
        let rd2 = render_of(&r2);
        let s2 = rd2["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Sash")
            .unwrap()
            .clone();
        let a2 = bb(&s2);
        assert!(
            ((a.1 - a.0) - (a2.1 - a2.0) - 250.0).abs() < 1.0,
            "{a:?} {a2:?}"
        );
        v2["sash_tail"] = json!(100.0);
        let r3 = call_json(json!({"op": "draft", "garment": "dress", "values": v2}));
        assert_eq!(r3["field"], "sash_tail", "{r3}");
        for p in parts.iter().filter(|p| p["name"] != "Sash") {
            let b = bb(p);
            assert!(
                a.1 < b.0 || b.1 < a.0 || a.3 < b.2 || b.3 < a.2,
                "overlap {}",
                p["name"]
            );
        }
    }
    assert_eq!(pattern_core::marker::cut_counts("Sash"), (2, false));
}

#[test]
fn pants_hem_slit() {
    let notches = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    for extra in [
        json!({}),
        json!({"hem": 600.0}),
        json!({"back_yoke": 80.0, "side_pocket": 1}),
        json!({"elastic_waist": 1}),
        json!({"seam_pocket": 1, "front_tuck": 25.0}),
    ] {
        let base = call_json(json!({"op": "draft", "garment": "pants", "values": extra.clone()}));
        assert_eq!(base["ok"], true, "{extra} {base}");
        let mut v = extra.clone();
        v["hem_slit"] = json!(80.0);
        let r = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(r["ok"], true, "{extra} {r}");
        for n in ["FrontPants", "BackPants"] {
            assert_eq!(notches(&r, n), notches(&base, n) + 1, "{extra} {n}");
        }
    }
    for (v, f) in [
        (json!({"hem_slit": 80.0, "turn_up": 40.0}), "hem_slit"),
        (json!({"hem_slit": 30.0}), "hem_slit"),
        (json!({"hem_slit": 400.0}), "hem_slit"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(r["field"], f, "{v}");
    }
}

#[test]
fn skirt_side_slit() {
    let notches = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .map(|p| {
                p["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|q| q["role"] == "Notch")
                    .count()
            })
    };
    for g in ["tight", "aline"] {
        for extra in [
            json!({}),
            json!({"lining": 1}),
            json!({"yoke_depth": 80.0, "lining": 1}),
            json!({"slit_length": 150.0, "lining": 1}),
            json!({"seam_pocket": 1}),
            json!({"wrap_overlap": 150.0}),
            json!({"flare": 105.0}),
        ] {
            if g == "tight" && (extra.get("wrap_overlap").is_some() || extra.get("flare").is_some())
            {
                continue;
            }
            let base = call_json(json!({"op": "draft", "garment": g, "values": extra.clone()}));
            assert_eq!(base["ok"], true, "{g} {extra} {base}");
            let mut v = extra.clone();
            v["side_slit"] = json!(150.0);
            let r = call_json(json!({"op": "draft", "garment": g, "values": v}));
            assert_eq!(r["ok"], true, "{g} {extra} {r}");
            for n in ["FrontSkirt", "BackSkirt", "FrontLining", "BackLining"] {
                if let Some(c) = notches(&base, n) {
                    assert_eq!(notches(&r, n).unwrap(), c + 1, "{g} {extra} {n}");
                }
            }
        }
    }
    let r = call_json(json!({"op": "draft", "garment": "tight", "values": {"side_slit": 30.0}}));
    assert_eq!(r["field"], "side_slit");
    let r = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"side_slit": 400.0, "length": 600.0}}),
    );
    assert_eq!(r["field"], "side_slit");
}

#[test]
fn back_opening() {
    let notches = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .map(|p| {
                p["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|q| q["role"] == "Notch")
                    .count()
            })
    };
    for (g, extra) in [
        ("bodice", json!({})),
        ("bodice", json!({"bodice_lining": 1})),
        ("bodice", json!({"facing_width": 0.0})),
        ("bodice_sleeve", json!({})),
    ] {
        let base = call_json(json!({"op": "draft", "garment": g, "values": extra.clone()}));
        let mut v = extra.clone();
        v["back_opening"] = json!(1);
        let r = call_json(json!({"op": "draft", "garment": g, "values": v}));
        assert_eq!(r["ok"], true, "{g} {extra} {r}");
        for n in ["BackBodice", "BackBodiceLining"] {
            if let Some(c) = notches(&base, n) {
                assert_eq!(notches(&r, n).unwrap(), c + 2, "{g} {extra} {n}");
            }
        }
    }
    let r = call_json(
        json!({"op": "draft", "garment": "bodice", "values": {"back_opening": 1, "front_extension": 15.0}}),
    );
    assert_eq!(r["field"], "back_opening");
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let has = g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "back_opening");
        assert_eq!(
            has,
            g["id"] == "bodice" || g["id"] == "bodice_sleeve",
            "{}",
            g["id"]
        );
    }
}

/// 組み合わせの総当たり: チェックボックスと「よく使う値」の欄を 0〜2 つ同時に入れ、落ちない・おかしな答えを返さないことを確かめる。
fn combos(id: &str) {
    combos_with(id, &json!({}), true);
    field_sweep(id);
    // 全部の号で、欄を 1 つずつ入れても落ちない
    let meta = call_json(json!({"op": "meta"}));
    let g = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == id)
        .unwrap();
    for row in g["sizes"].as_array().unwrap() {
        combos_with(id, &row["values"], false);
    }
}

/// 数の欄を 1 つずつ、既定の 0・0.5・1.5・2 倍（既定が 0 なら 5・30・100・−20 mm、数える欄は既定 −1・+1・+3）にして製図する。エラーならその欄か関わる欄の名前と理由、
/// 製図できたら組み合わせのテストと同じ確かめ。
fn field_sweep(id: &str) {
    let meta = call_json(json!({"op": "meta"}));
    let g = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == id)
        .unwrap();
    let fields = g["fields"].as_array().unwrap();
    for f in fields.iter().filter(|f| f["unit"] != "flag") {
        let n = f["name"].as_str().unwrap();
        let d = f["default"].as_f64().unwrap();
        let tries: Vec<f64> = if f["unit"] != "mm" {
            vec![d - 1.0, d + 1.0, d + 3.0]
        } else if d == 0.0 {
            vec![5.0, 30.0, 100.0, -20.0]
        } else {
            [0.0, 0.5, 1.5, 2.0].iter().map(|k| k * d).collect()
        };
        for v in tries {
            check_case(
                id,
                fields,
                &json!({n: v}),
                &format!("{n}={v}"),
                if id == "flare" { 1500.0 } else { 1100.0 },
                v > d,
            );
        }
    }
}

fn check_case(id: &str, fields: &[Value], vals: &Value, key: &str, width: f64, too_wide_ok: bool) {
    let names: Vec<&str> = fields.iter().map(|f| f["name"].as_str().unwrap()).collect();
    let d = call_json(json!({"op": "draft", "garment": id, "values": vals}));
    if d["ok"] != true {
        let f = d["field"].as_str().unwrap_or("");
        assert!(names.contains(&f), "{id} {key}: field {f:?} {d}");
        assert!(!d["reason"].as_str().unwrap_or("").is_empty(), "{id} {key}");
        return;
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in d["pieces"].as_array().unwrap() {
        assert!(
            seen.insert(p["name"].as_str().unwrap()),
            "{id} {key}: dup {}",
            p["name"]
        );
    }
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    assert_eq!(r["ok"], true, "{id} {key}: {r}");
    assert_eq!(
        r["parts"].as_array().unwrap().len(),
        d["pieces"].as_array().unwrap().len(),
        "{id} {key}"
    );
    let pts = |v: &Value| -> Vec<(f64, f64)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
            .collect()
    };
    for p in r["parts"].as_array().unwrap() {
        for k in ["cut", "stitch"] {
            assert!(
                !geom::self_intersects(&pts(&p[k])),
                "{id} {key}: {k} of {} crosses itself",
                p["name"]
            );
        }
    }
    let m = call_json(json!({"op": "marker", "fabric_width": width, "parts": r["parts"]}));
    // 値を大きくしたときだけ、パーツが生地幅に入らないことがある（そのときは理由つきで断る）
    if m["ok"] != true {
        assert!(
            too_wide_ok && m["reason"].as_str().unwrap_or("").contains("入りません"),
            "{id} {key}: marker {m}"
        );
    }
}

fn combos_with(id: &str, base: &Value, pairs: bool) {
    let tab: std::collections::BTreeMap<&str, f64> = [
        ("pocket_width", 140.0),
        ("bias_drop", 20.0),
        ("yoke_depth", 80.0),
        ("slit_length", 150.0),
        ("side_slit", 150.0),
        ("hem_slit", 80.0),
        ("turn_up", 40.0),
        ("front_tuck", 25.0),
        ("back_yoke", 80.0),
        ("wrap_overlap", 150.0),
        ("front_extension", 15.0),
        ("cuff_height", 50.0),
        ("sleeve_flare", 40.0),
        ("skirt_flare", 100.0),
        ("armhole_raise", 15.0),
        ("shoulder_narrow", 20.0),
        ("side_curve_adj", 5.0),
        ("waist_curve_adj", 5.0),
        ("puff_amount", 60.0),
        ("neck_v", 60.0),
        ("neck_wide", 30.0),
        ("neck_v_back", 100.0),
        ("below_waist", 250.0),
        ("neck_square", 60.0),
        ("peplum", 120.0),
        ("bow_tie", 500.0),
    ]
    .into_iter()
    .collect();
    // 親の欄がないと使えない欄は、親も一緒にオンにする。
    let needs: [(&str, &str, f64); 11] = [
        ("chest_welt", "chest_pocket", 1.0),
        ("sash_tail", "sash", 1.0),
        ("peplum_sweep", "peplum", 120.0),
        ("bow_width", "bow_tie", 500.0),
        ("hip", "below_waist", 250.0),
        ("hip_ease", "below_waist", 250.0),
        ("top_hem", "below_waist", 250.0),
        ("puff_amount", "puff_sleeve", 1.0),
        ("chest_flap", "chest_pocket", 1.0),
        ("pocket_flap", "back_pocket", 1.0),
        ("pocket_round", "pocket_width", 140.0),
    ];
    let meta = call_json(json!({"op": "meta"}));
    let g = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == id)
        .unwrap();
    let fields = g["fields"].as_array().unwrap();
    let names: Vec<&str> = fields.iter().map(|f| f["name"].as_str().unwrap()).collect();
    let opts: Vec<(&str, f64)> = fields
        .iter()
        .filter_map(|f| {
            let n = f["name"].as_str().unwrap();
            if f["unit"] == "flag" {
                Some((n, 1.0))
            } else {
                tab.get(n).map(|v| (n, *v))
            }
        })
        .collect();
    let mut cases: Vec<Vec<usize>> = vec![vec![]];
    for i in 0..opts.len() {
        cases.push(vec![i]);
        for j in (i + 1..opts.len()).filter(|_| pairs) {
            cases.push(vec![i, j]);
        }
    }
    let width = if id == "flare" { 1500.0 } else { 1100.0 };
    for c in cases {
        let mut vals = base.as_object().unwrap().clone();
        for &i in &c {
            vals.insert(opts[i].0.into(), json!(opts[i].1));
        }
        for (k, parent, v) in needs {
            if vals.contains_key(k) && names.contains(&parent) {
                vals.entry(parent).or_insert(json!(v));
            }
        }
        let key: Vec<&str> = c.iter().map(|&i| opts[i].0).collect();
        let d = call_json(json!({"op": "draft", "garment": id, "values": vals}));
        if c.is_empty() {
            assert_eq!(d["ok"], true, "{id} {base}: {d}");
        }
        if d["ok"] != true {
            let f = d["field"].as_str().unwrap_or("");
            assert!(names.contains(&f), "{id} {base} {key:?}: field {f:?} {d}");
            assert!(
                !d["reason"].as_str().unwrap_or("").is_empty(),
                "{id} {key:?}"
            );
            continue;
        }
        let mut seen = std::collections::BTreeSet::new();
        for p in d["pieces"].as_array().unwrap() {
            assert!(
                seen.insert(p["name"].as_str().unwrap()),
                "{id} {base} {key:?}: dup {}",
                p["name"]
            );
        }
        let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
        assert_eq!(r["ok"], true, "{id} {base} {key:?}: {r}");
        let pts = |v: &Value| -> Vec<(f64, f64)> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
                .collect()
        };
        for p in r["parts"].as_array().unwrap() {
            for k in ["cut", "stitch"] {
                assert!(
                    !geom::self_intersects(&pts(&p[k])),
                    "{id} {key:?}: {k} of {} crosses itself",
                    p["name"]
                );
            }
        }
        let m = call_json(json!({"op": "marker", "fabric_width": width, "parts": r["parts"]}));
        assert_eq!(m["ok"], true, "{id} {base} {key:?}: marker {m}");
    }
}

macro_rules! combo_tests {
    ($($t:ident => $g:literal),*) => { $( #[test] fn $t() { combos($g); } )* };
}
combo_tests!(combos_tight => "tight", combos_flare => "flare", combos_gather => "gather", combos_pleat => "pleat",
    combos_aline => "aline", combos_bodice => "bodice", combos_bodice_sleeve => "bodice_sleeve",
    combos_collar => "bodice_sleeve_collar", combos_flat => "bodice_sleeve_flat", combos_shirt => "bodice_sleeve_shirt",
    combos_pants => "pants", combos_dress => "dress", combos_tee => "tee");

#[test]
fn sleeve_elastic() {
    for g in [
        "bodice_sleeve",
        "bodice_sleeve_collar",
        "bodice_sleeve_flat",
        "bodice_sleeve_shirt",
        "dress",
    ] {
        let r = call_json(json!({"op": "draft", "garment": g, "values": {"sleeve_elastic": 1}}));
        assert_eq!(r["ok"], true, "{g} {r}");
    }
    let e = |v: Value| {
        call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": v}))["field"].clone()
    };
    assert_eq!(
        e(json!({"sleeve_elastic": 1, "sleeve_flare": 40.0})),
        "sleeve_elastic"
    );
    assert_eq!(
        e(json!({"sleeve_elastic": 1, "cuff_height": 50.0})),
        "sleeve_elastic"
    );
    assert_eq!(
        e(json!({"sleeve_elastic": 1, "sleeve_hem_allowance": 20.0})),
        "sleeve_hem_allowance"
    );
    let r = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"sleeve_elastic": 1, "cuff_width": 200.0}}),
    );
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "cuff_width"),
        "{r}"
    );
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let f = g["fields"].as_array().unwrap();
        assert_eq!(
            f.iter().any(|x| x["name"] == "sleeve_elastic"),
            f.iter().any(|x| x["name"] == "cuff_height"),
            "{}",
            g["id"]
        );
    }
}

#[test]
fn hem_elastic() {
    let d = |v: Value| call_json(json!({"op": "draft", "garment": "pants", "values": v}));
    let r = d(json!({"hem_elastic": 1}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(d(json!({"hem_elastic": 1, "elastic_waist": 1}))["ok"], true);
    assert_eq!(
        d(json!({"hem_elastic": 1, "turn_up": 40.0}))["field"],
        "hem_elastic"
    );
    assert_eq!(
        d(json!({"hem_elastic": 1, "hem_slit": 80.0}))["field"],
        "hem_elastic"
    );
    assert_eq!(
        d(json!({"hem_elastic": 1, "hem_allowance": 20.0}))["field"],
        "hem_allowance"
    );
    let r = d(json!({"hem_elastic": 1, "hem_width": 300.0}));
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "hem_width"),
        "{r}"
    );
}

#[test]
fn puff_sleeve() {
    let d = |v: Value| call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": v}));
    let (a, b) = (d(json!({})), d(json!({"puff_sleeve": 1})));
    assert_eq!(b["ok"], true, "{b}");
    let sleeve = |r: &Value| -> Value {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Sleeve")
            .unwrap()
            .clone()
    };
    let st = |p: &Value| -> Vec<Vec<(f64, f64)>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
                    .collect()
            })
            .collect()
    };
    let (sa, sb) = (st(&sleeve(&a)), st(&sleeve(&b)));
    assert_eq!(sa.len(), sb.len());
    let cap = |s: &Vec<Vec<(f64, f64)>>| s.iter().find(|v| v.len() == 7).unwrap().clone();
    let (ca, cb) = (cap(&sa), cap(&sb));
    assert!(
        (ca[3].0 - cb[3].0).abs() < 1e-9 && (cb[3].1 - ca[3].1 - 25.0).abs() < 1e-6,
        "{ca:?} {cb:?}"
    );
    assert!((cb[6].0 - cb[0].0 - (ca[6].0 - ca[0].0) - 60.0).abs() < 1e-6);
    assert!((cb[0].1 - ca[0].1).abs() < 1e-9);
    // 身頃の合印は同じ
    let notch = |r: &Value, n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()["paths"]
            .to_string()
    };
    assert_eq!(notch(&a, "FrontBodice"), notch(&b, "FrontBodice"));
    assert!(
        b["fit"]["cap_ease_actual"].as_f64().unwrap()
            > a["fit"]["cap_ease_actual"].as_f64().unwrap() + 30.0,
        "{}",
        b["fit"]
    );
    let r = render_of(&b);
    assert_eq!(r["ok"], true);
    assert_eq!(
        d(json!({"puff_sleeve": 1, "cuff_height": 50.0}))["field"],
        "puff_sleeve"
    );
    assert_eq!(
        d(json!({"puff_sleeve": 1, "sleeve_flare": 40.0}))["field"],
        "puff_sleeve"
    );
    assert_eq!(
        d(json!({"puff_sleeve": 1, "sleeve_elastic": 1}))["ok"],
        true
    );
    for g in [
        "bodice_sleeve_collar",
        "bodice_sleeve_flat",
        "bodice_sleeve_shirt",
        "dress",
    ] {
        let r = call_json(json!({"op": "draft", "garment": g, "values": {"puff_sleeve": 1}}));
        assert_eq!(r["ok"], true, "{g} {r}");
    }
}

#[test]
fn dress_sleeveless() {
    let d = |v: Value| call_json(json!({"op": "draft", "garment": "dress", "values": v}));
    let names = |r: &Value| -> Vec<String> {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let a = d(json!({}));
    let b = d(json!({"dress_sleeveless": 1}));
    assert_eq!(b["ok"], true, "{b}");
    let (na, nb) = (names(&a), names(&b));
    assert!(
        na.contains(&"Sleeve".to_string()) && !nb.contains(&"Sleeve".to_string()),
        "{nb:?}"
    );
    assert!(
        nb.contains(&"FrontArmFacing".to_string()) && nb.contains(&"BackArmFacing".to_string()),
        "{nb:?}"
    );
    assert!(nb.iter().any(|n| n == "DressFrontSkirt"));
    assert!(b["fit"].get("sleeve_cap_height").is_none());
    let c = d(json!({"dress_sleeveless": 1, "armhole_raise": 15.0, "shoulder_narrow": 20.0}));
    assert_eq!(c["ok"], true, "{c}");
    assert_ne!(
        c["pieces"][0]["paths"].to_string(),
        b["pieces"][0]["paths"].to_string()
    );
    // 袖つきのときは脇の高さを変えない（読まない）
    let e = d(json!({"armhole_raise": 15.0}));
    assert_eq!(
        e["pieces"][0]["paths"].to_string(),
        a["pieces"][0]["paths"].to_string()
    );
    assert_eq!(render_of(&b)["ok"], true);
    let f = d(json!({"dress_sleeveless": 1, "facing_width": 0.0}));
    assert!(!names(&f).iter().any(|n| n.contains("Facing")));
}

#[test]
fn dress_sleeveless_combined_facing() {
    let d = |v: Value| call_json(json!({"op": "draft", "garment": "dress", "values": v}));
    let names = |r: &Value| -> Vec<String> {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let r = d(json!({"dress_sleeveless": 1, "facing_combined": 1}));
    assert_eq!(r["ok"], true, "{r}");
    let n = names(&r);
    assert!(
        n.contains(&"FrontAllFacing".into()) && n.contains(&"BackAllFacing".into()),
        "{n:?}"
    );
    assert!(
        !n.iter()
            .any(|x| x == "FrontFacing" || x == "FrontArmFacing"),
        "{n:?}"
    );
    let s = names(&d(json!({"facing_combined": 1})));
    assert!(
        s.contains(&"FrontFacing".into()) && !s.contains(&"FrontAllFacing".into()),
        "{s:?}"
    );
    let z = names(&d(
        json!({"dress_sleeveless": 1, "facing_combined": 1, "facing_width": 0.0}),
    ));
    assert!(!z.iter().any(|x| x.contains("Facing")), "{z:?}");
    assert_eq!(render_of(&r)["ok"], true);
}

#[test]
fn puff_amount() {
    let d = |v: Value| call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": v}));
    let cap = |r: &Value| -> Vec<(f64, f64)> {
        let sl = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Sleeve")
            .unwrap();
        sl["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Stitch" && q["pts"].as_array().unwrap().len() == 7)
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
            .collect()
    };
    let (a, b) = (
        cap(&d(json!({}))),
        cap(&d(json!({"puff_sleeve": 1, "puff_amount": 60.0}))),
    );
    assert!((b[3].1 - a[3].1 - 50.0).abs() < 1e-6);
    assert!((b[6].0 - b[0].0 - (a[6].0 - a[0].0) - 120.0).abs() < 1e-6);
    assert_eq!(
        d(json!({"puff_sleeve": 1, "puff_amount": 10.0}))["field"],
        "puff_amount"
    );
    assert_eq!(d(json!({"puff_amount": 10.0}))["ok"], true);
}

#[test]
fn neck_v() {
    let d = |g: &str, v: Value| call_json(json!({"op": "draft", "garment": g, "values": v}));
    let neck = |r: &Value, n: &str| -> Vec<(f64, f64)> {
        let p = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Stitch" && q["pts"].as_array().unwrap().len() == 3)
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
            .collect()
    };
    for g in ["bodice", "bodice_sleeve", "dress"] {
        let a = d(g, json!({}));
        let b = d(g, json!({"neck_v": 60.0}));
        assert_eq!(b["ok"], true, "{g} {b}");
        let (na, nb) = (neck(&a, "FrontBodice"), neck(&b, "FrontBodice"));
        assert!((na[0].1 - nb[0].1 - 60.0).abs() < 1e-6, "{na:?} {nb:?}");
        assert!((na[2].0 - nb[2].0).abs() < 1e-9 && (na[2].1 - nb[2].1).abs() < 1e-9);
        // 通過点は前中心と首の横を結ぶ直線の上
        let (p0, p1, p2) = (nb[0], nb[1], nb[2]);
        let cross = (p1.0 - p0.0) * (p2.1 - p0.1) - (p1.1 - p0.1) * (p2.0 - p0.0);
        assert!(cross.abs() < 1e-6, "{nb:?}");
        // 見返しの外側は身頃の衿ぐりと同じ形（縦にずらしただけ）
        let f = neck(&b, "FrontFacing");
        let dy = f[0].1 - nb[0].1;
        for i in 0..3 {
            assert!(
                (f[i].0 - nb[i].0).abs() < 1e-6 && (f[i].1 - nb[i].1 - dy).abs() < 1e-6,
                "{g} {f:?} {nb:?}"
            );
        }
        assert_eq!(render_of(&b)["ok"], true);
    }
    assert_eq!(d("bodice", json!({"neck_v": 10.0}))["field"], "neck_v");
    assert_eq!(d("bodice", json!({"neck_v": 300.0}))["field"], "neck_v");
    assert_eq!(
        d(
            "bodice",
            json!({"neck_v": 60.0, "front_extension": 15.0, "buttons": 4})
        )["ok"],
        true
    );
    assert_eq!(
        d("bodice", json!({"neck_v": 60.0, "facing_combined": 1}))["ok"],
        true
    );
    // 衿つきでは読まない
    let c = d("bodice_sleeve_collar", json!({"neck_v": 60.0}));
    assert_eq!(c["ok"], true);
    assert_eq!(
        neck(&c, "FrontBodice"),
        neck(&d("bodice_sleeve_collar", json!({})), "FrontBodice")
    );
}

#[test]
fn neck_wide() {
    let d = |g: &str, v: Value| call_json(json!({"op": "draft", "garment": g, "values": v}));
    let path = |r: &Value, n: &str, k: usize| -> Vec<(f64, f64)> {
        let p = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        let st: Vec<&Value> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .collect();
        st[k]["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
            .collect()
    };
    let neck = |r: &Value, n: &str| -> Vec<(f64, f64)> {
        let p = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Stitch" && q["pts"].as_array().unwrap().len() == 3)
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
            .collect()
    };
    let len = |v: &[(f64, f64)]| (v[1].0 - v[0].0).hypot(v[1].1 - v[0].1);
    for g in ["bodice", "bodice_sleeve", "dress"] {
        let (a, b) = (d(g, json!({})), d(g, json!({"neck_wide": 30.0})));
        assert_eq!(b["ok"], true, "{g} {b}");
        // 肩線（出来上がり線の 3 本目）は前後とも 30 mm 短く、いせ分は同じ
        let sh = |r: &Value, n: &str| len(&path(r, n, 2));
        for n in ["FrontBodice", "BackBodice"] {
            assert!((sh(&a, n) - sh(&b, n) - 30.0).abs() < 1e-6, "{g} {n}");
        }
        // 後ろの衿ぐりの深さ（首の横の点の高さ − 後ろ中心の高さ）は同じ
        let depth = |r: &Value| {
            let k = neck(r, "BackBodice");
            k[2].1 - k[0].1
        };
        assert!((depth(&a) - depth(&b)).abs() < 1e-6);
        let f = neck(&b, "FrontFacing");
        let nb = neck(&b, "FrontBodice");
        let dy = f[0].1 - nb[0].1;
        assert!((f[2].0 - nb[2].0).abs() < 1e-6 && (f[2].1 - nb[2].1 - dy).abs() < 1e-6);
        assert_eq!(render_of(&b)["ok"], true);
    }
    assert_eq!(d("bodice", json!({"neck_wide": 5.0}))["field"], "neck_wide");
    assert_eq!(
        d("bodice", json!({"neck_wide": 70.0}))["field"],
        "neck_wide"
    );
    assert_eq!(
        d(
            "bodice",
            json!({"neck_wide": 30.0, "neck_v": 60.0, "facing_combined": 1})
        )["ok"],
        true
    );
    let c = d("bodice_sleeve_collar", json!({"neck_wide": 30.0}));
    assert_eq!(
        neck(&c, "FrontBodice"),
        neck(&d("bodice_sleeve_collar", json!({})), "FrontBodice")
    );
}

#[test]
fn neck_v_back() {
    let d = |g: &str, v: Value| call_json(json!({"op": "draft", "garment": g, "values": v}));
    let neck = |r: &Value, n: &str| -> Vec<(f64, f64)> {
        let p = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Stitch" && q["pts"].as_array().unwrap().len() == 3)
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t[0].as_f64().unwrap(), t[1].as_f64().unwrap()))
            .collect()
    };
    for g in ["bodice", "bodice_sleeve", "dress"] {
        let (a, b) = (d(g, json!({})), d(g, json!({"neck_v_back": 100.0})));
        assert_eq!(b["ok"], true, "{g} {b}");
        let (na, nb) = (neck(&a, "BackBodice"), neck(&b, "BackBodice"));
        assert!((na[0].1 - nb[0].1 - 100.0).abs() < 1e-6, "{na:?} {nb:?}");
        let (p0, p1, p2) = (nb[0], nb[1], nb[2]);
        assert!(((p1.0 - p0.0) * (p2.1 - p0.1) - (p1.1 - p0.1) * (p2.0 - p0.0)).abs() < 1e-6);
        let f = neck(&b, "BackFacing");
        let dy = f[0].1 - nb[0].1;
        let dx = f[0].0 - nb[0].0;
        for i in 0..3 {
            assert!(
                (f[i].0 - nb[i].0 - dx).abs() < 1e-6 && (f[i].1 - nb[i].1 - dy).abs() < 1e-6,
                "{g}"
            );
        }
        assert_eq!(neck(&a, "FrontBodice"), neck(&b, "FrontBodice"));
        assert_eq!(render_of(&b)["ok"], true);
    }
    assert_eq!(
        d("bodice", json!({"neck_v_back": 10.0}))["field"],
        "neck_v_back"
    );
    assert_eq!(
        d("bodice", json!({"neck_v_back": 400.0}))["field"],
        "neck_v_back"
    );
    assert_eq!(
        d(
            "bodice",
            json!({"neck_v_back": 100.0, "back_opening": 1, "neck_wide": 40.0})
        )["ok"],
        true
    );
    // 一枚見返しは深さと見返し幅によっては細くなりすぎて断る（そのときは見返しの欄の理由つき）
    for (dep, fw) in [(110.0, 30.0), (160.0, 40.0), (60.0, 50.0)] {
        let r = d(
            "bodice",
            json!({"neck_v_back": dep, "facing_combined": 1, "facing_width": fw}),
        );
        assert!(
            r["ok"] == true || r["field"].as_str().unwrap().starts_with("facing"),
            "{dep} {fw} {r}"
        );
    }
    let c = d("bodice_sleeve_collar", json!({"neck_v_back": 100.0}));
    assert_eq!(
        neck(&c, "BackBodice"),
        neck(&d("bodice_sleeve_collar", json!({})), "BackBodice")
    );
}

#[test]
fn below_waist_lengthens_tops() {
    let d = |id: &str, v: Value| call_json(json!({"op": "draft", "garment": id, "values": v}));
    for id in ["bodice", "bodice_sleeve", "bodice_sleeve_shirt"] {
        let a = d(id, json!({}));
        let b = d(id, json!({"below_waist": 200.0}));
        assert_eq!(a["ok"], true, "{id} {a}");
        assert_eq!(b["ok"], true, "{id} {b}");
        assert_ne!(a.to_string(), b.to_string());
    }
    // シャツ（前あき）＋丈: 前見返しも裾まで
    let s = d(
        "bodice_sleeve_shirt",
        json!({"below_waist": 250.0, "buttons": 7}),
    );
    assert_eq!(s["ok"], true, "{s}");
    let r = render_of(&s);
    // 高さ（首の横の点から裾まで）が身頃と見返しで同じ
    let height = |name: &str| {
        let ys: Vec<f64> = r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == name)
            .flat_map(|p| p["stitch"].as_array().unwrap().iter())
            .map(|q| q[1].as_f64().unwrap())
            .collect();
        ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min)
    };
    let (body, facing) = (height("FrontBodice"), height("FrontFacingLong"));
    assert!(
        body > 600.0 && (body - facing).abs() < 1.0,
        "{body} {facing}"
    );
    // ワンピースは丈の欄を読まない
    assert_eq!(
        d("dress", json!({"below_waist": 200.0})).to_string(),
        d("dress", json!({})).to_string()
    );
    // 範囲外と、ボタンの間隔の警告
    assert_eq!(
        d("bodice", json!({"below_waist": 20.0}))["field"],
        "below_waist"
    );
    let w = d(
        "bodice_sleeve_shirt",
        json!({"below_waist": 400.0, "buttons": 3}),
    );
    assert_eq!(w["ok"], true);
    assert!(
        w["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["field"] == "buttons"),
        "{w}"
    );
}

#[test]
fn square_neck_on_collarless_items() {
    let d = |id: &str, v: Value| call_json(json!({"op": "draft", "garment": id, "values": v}));
    for id in ["bodice", "bodice_sleeve", "dress"] {
        let r = d(id, json!({"neck_square": 60.0}));
        assert_eq!(r["ok"], true, "{id} {r}");
        assert!(
            r["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "FrontFacing"),
            "{id}"
        );
        assert_ne!(r.to_string(), d(id, json!({})).to_string());
    }
    // 衿つきは読まない
    assert_eq!(
        d("bodice_sleeve_collar", json!({"neck_square": 60.0})).to_string(),
        d("bodice_sleeve_collar", json!({})).to_string()
    );
    assert_eq!(
        d("bodice", json!({"neck_square": 60.0, "neck_v": 60.0}))["field"],
        "neck_square"
    );
    assert_eq!(
        d(
            "bodice_sleeve",
            json!({"neck_square": 60.0, "front_extension": 15.0})
        )["field"],
        "neck_square"
    );
    assert_eq!(
        d(
            "bodice",
            json!({"neck_square": 60.0, "facing_combined": 1.0})
        )["field"],
        "facing_combined"
    );
    // 袖なしで裏地をつけると見返しはなく、裏地に角が写る
    let l = d("bodice", json!({"neck_square": 60.0, "bodice_lining": 1.0}));
    assert_eq!(l["ok"], true, "{l}");
}

#[test]
fn peplum_on_waist_length_tops() {
    let d = |id: &str, v: Value| call_json(json!({"op": "draft", "garment": id, "values": v}));
    for id in ["bodice", "bodice_sleeve", "bodice_sleeve_shirt"] {
        let r = d(id, json!({"peplum": 120.0}));
        assert_eq!(r["ok"], true, "{id} {r}");
        let names: Vec<&str> = r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(
            names.contains(&"PeplumFront") && names.contains(&"PeplumBack"),
            "{id} {names:?}"
        );
        let fh = r["fit"]["peplum_front_waist"].as_f64().unwrap();
        // シャツは前端まで（持ち出し 1.5 cm 分長い）
        let plain = d(id, json!({"peplum": 120.0, "front_extension": 0.0}));
        if id == "bodice_sleeve_shirt" {
            assert_eq!(plain["field"], "front_extension");
        } else {
            assert!(fh > 100.0);
        }
    }
    assert_eq!(
        d("bodice", json!({"peplum": 120.0, "below_waist": 100.0}))["field"],
        "peplum"
    );
    assert_eq!(d("bodice", json!({"peplum": 20.0}))["field"], "peplum");
    assert_eq!(
        d("bodice", json!({"peplum": 120.0, "peplum_sweep": 500.0}))["field"],
        "peplum_sweep"
    );
    assert_eq!(d("bodice", json!({"peplum_sweep": 500.0}))["ok"], true);
    assert_eq!(
        d("dress", json!({"peplum": 120.0})).to_string(),
        d("dress", json!({})).to_string()
    );
    let r = render_of(&d(
        "bodice",
        json!({"peplum": 120.0, "peplum_sweep": 360.0}),
    ));
    assert!(
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "PeplumBack")
    );
}

/// 号を変えても、パーツの並びと各線の点の数が変わらない（グレーディングで点の編集をほかの号に当てられる）。
#[test]
fn shapes_keep_their_structure_across_sizes() {
    let meta = call_json(json!({"op": "meta"}));
    let shape = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                format!(
                    "{}:{}",
                    p["name"].as_str().unwrap(),
                    p["paths"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|q| q["pts"].as_array().unwrap().len().to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect()
    };
    let extra: [(&str, Value); 3] = [
        (
            "dress",
            json!({"dress_sleeveless": 1, "skirt_flare": 100, "seam_pocket": 1, "sash": 1}),
        ),
        ("tight", json!({"slit_length": 150, "lining": 1})),
        (
            "pants",
            json!({"front_fly": 1, "back_yoke": 80, "back_pocket": 1, "seam_pocket": 1, "belt_loops": 1}),
        ),
    ];
    let mut cases: Vec<(String, Value)> = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| (g["id"].as_str().unwrap().to_string(), json!({})))
        .collect();
    cases.extend(extra.iter().map(|(i, v)| (i.to_string(), v.clone())));
    for (id, style) in cases {
        let g = meta["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id.as_str())
            .unwrap();
        // グレーディングは同じ表（婦人・紳士・子ども）の号だけを重ねるので、表ごとに比べる
        let mut base: std::collections::HashMap<String, Vec<String>> = Default::default();
        for row in g["sizes"].as_array().unwrap() {
            // 前あきなど大人の形の組み合わせは子どもの表では試さない（股上が浅く前あきが作れない）
            if !style.as_object().unwrap().is_empty() && row["table"] == "k" {
                continue;
            }
            let mut v = row["values"].clone();
            for (k, x) in style.as_object().unwrap() {
                v[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert_eq!(d["ok"], true, "{id} {}: {d}", row["name"]);
            let s = shape(&d);
            match base.get(row["table"].as_str().unwrap()) {
                None => {
                    base.insert(row["table"].as_str().unwrap().into(), s);
                }
                Some(b) => assert_eq!(b, &s, "{id} {style} size {}", row["name"]),
            }
        }
    }
}

#[test]
fn marker_with_pattern_repeat() {
    let d = call_json(json!({"op": "draft", "garment": "tight", "values": {}}));
    let r = call_json(json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"]}));
    let m = |rep: Value| {
        call_json(
            json!({"op": "marker", "fabric_width": 1100.0, "parts": r["parts"], "repeat": rep}),
        )
    };
    let plain = m(json!([0, 0]));
    assert_eq!(plain["ok"], true);
    assert!(plain["plain_meters"].is_null());
    let matched = m(json!([100.0, 80.0]));
    assert_eq!(matched["ok"], true, "{matched}");
    assert!(matched["meters"].as_f64().unwrap() >= matched["plain_meters"].as_f64().unwrap());
    assert_eq!(m(json!([5.0, 0]))["field"], "repeat");
    assert_eq!(m(json!([0, 1100.0]))["field"], "repeat");
}

#[test]
fn dartless_bodices() {
    let darts = |d: &Value, n: &str| -> usize {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == n)
            .flat_map(|p| p["paths"].as_array().unwrap().clone())
            .filter(|q| q["role"] == "Dart")
            .count()
    };
    let combos = [
        json!({}),
        json!({"below_waist": 250.0}),
        json!({"front_extension": 20.0, "buttons": 5.0}),
        json!({"front_extension": 20.0, "buttons": 5.0, "below_waist": 250.0}),
        json!({"chest_pocket": 1}),
        json!({"peplum": 150.0}),
    ];
    for id in [
        "bodice",
        "bodice_sleeve",
        "bodice_sleeve_collar",
        "bodice_sleeve_flat",
        "bodice_sleeve_shirt",
    ] {
        for c in &combos {
            let mut v = c.clone();
            v["dartless"] = json!(1);
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert!(d.get("field").is_none(), "{id} {c} {d}");
            assert_eq!(
                darts(&d, "FrontBodice") + darts(&d, "BackBodice"),
                0,
                "{id} {c}"
            );
            // ダーツなしでも、ありでも、ペプラムの付け寸法は身頃のウエストの長さに合う
            if c.get("peplum").is_some() {
                let mut w = c.clone();
                w["dartless"] = json!(0);
                let with = call_json(json!({"op": "draft", "garment": id, "values": w}));
                let (f0, f1) = (
                    with["fit"]["peplum_front_waist"].as_f64().unwrap(),
                    d["fit"]["peplum_front_waist"].as_f64().unwrap(),
                );
                // 前のダーツの分（余りの 2/3）だけ長い
                let m = pattern_core::bodice::BodiceMeasurements::default();
                let ex = (m.bust + m.bust_ease) / 4.0 + 5.0 - (m.waist + m.waist_ease) / 4.0;
                assert!(
                    (f1 - f0 - 2.0 * ex / 3.0).abs() < 1.0,
                    "{id} {f0} {f1} {ex}"
                );
            }
        }
        // 袖なしの身頃原型は総裏も
        if id == "bodice" {
            let d = call_json(
                json!({"op": "draft", "garment": id, "values": {"dartless": 1, "bodice_lining": 1}}),
            );
            assert!(d.get("field").is_none(), "{d}");
            assert_eq!(darts(&d, "FrontBodiceLining"), 0);
        }
    }
    // ワンピースは読まない（ダーツあり）、キーのない古い値もダーツあり
    let d = call_json(json!({"op": "draft", "garment": "dress", "values": {"dartless": 1}}));
    assert!(darts(&d, "FrontBodice") > 0);
    let d = call_json(json!({"op": "draft", "garment": "bodice", "values": {}}));
    assert!(darts(&d, "FrontBodice") > 0);
    // 紳士・子どものシャツの行はダーツなし
    let meta = call_json(json!({"op": "meta"}));
    let g = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "bodice_sleeve_shirt")
        .unwrap();
    for r in g["sizes"].as_array().unwrap() {
        assert_eq!(
            r["values"]["dartless"].as_f64().unwrap_or(0.0) >= 0.5,
            r["table"] != "w",
            "{r}"
        );
    }
}

#[test]
fn sleeves_match_the_body_stripes() {
    let mut ybs = Vec::new();
    for (id, extra) in [
        ("bodice_sleeve", json!({})),
        ("bodice_sleeve", json!({"puff_sleeve": 1})),
        ("bodice_sleeve", json!({"sleeve_flare": 60.0})),
        ("bodice_sleeve_shirt", json!({})),
        (
            "bodice_sleeve_collar",
            json!({"dartless": 1, "front_extension": 20.0}),
        ),
        ("dress", json!({})),
    ] {
        let d = call_json(json!({"op": "draft", "garment": id, "values": extra}));
        assert!(d.get("field").is_none(), "{id} {d}");
        let m = &d["fit"]["match"]["Sleeve"];
        let (mx, my) = (m[0].as_f64().unwrap(), m[1].as_f64().unwrap());
        let sleeve = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Sleeve")
            .unwrap();
        // x は袖山の頂点（いちばん高い点）
        let top = sleeve["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .flat_map(|q| q["pts"].as_array().unwrap().clone())
            .max_by(|a, b| a[1].as_f64().unwrap().total_cmp(&b[1].as_f64().unwrap()))
            .unwrap();
        assert!((top[0].as_f64().unwrap() - mx).abs() < 1e-6, "{id} {extra}");
        assert!(my.is_finite(), "{id}");
        // 前の合印で合わせる: 袖の合印の高さ − my = 身頃の袖ぐりの合印の高さ。袖下で合わせたときとの差は小さい
        let cap: Vec<(f64, f64)> = sleeve["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| {
                q["role"] == "Stitch"
                    && q["kind"] == "spline"
                    && q["pts"].as_array().unwrap().len() == 7
            })
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
            .collect();
        let yb = cap[1].1 - my;
        let front = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontBodice")
            .unwrap();
        let notch_ys: Vec<f64> = front["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect();
        assert!(
            notch_ys.iter().any(|y| (y - yb).abs() < 0.2),
            "{id} {extra} {yb} {notch_ys:?}"
        );
        ybs.push((id, extra.clone(), yb));
    }
    // パフでも身頃の点は同じ
    let plain = ybs
        .iter()
        .find(|x| x.0 == "bodice_sleeve" && x.1 == json!({}))
        .unwrap()
        .2;
    let puff = ybs
        .iter()
        .find(|x| x.1 == json!({"puff_sleeve": 1}))
        .unwrap()
        .2;
    assert!((plain - puff).abs() < 1e-6, "{plain} {puff}");
    // 袖なしは出さない
    for (id, v) in [
        ("bodice", json!({})),
        ("dress", json!({"dress_sleeveless": 1})),
    ] {
        let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
        assert!(d["fit"].get("match").is_none(), "{id}");
    }
}

#[test]
fn tee_stripes_match() {
    let meta = call_json(json!({"op": "meta"}));
    let kids: Vec<Value> = meta["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "tee")
        .unwrap()["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "k")
        .map(|r| r["values"].clone())
        .collect();
    let mut cases = vec![
        json!({}),
        json!({"raglan": 1}),
        json!({"raglan": 1, "hood": 1}),
        json!({"below_waist": 160.0}),
        json!({"below_waist": 160.0, "raglan": 1}),
    ];
    cases.extend(kids);
    for v in cases {
        let d = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
        assert!(d.get("field").is_none(), "{v} {d}");
        let m = &d["fit"]["match"];
        let piece = |n: &str| {
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap()
                .clone()
        };
        let grain = |n: &str| {
            piece(n)["paths"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["role"] == "Grain")
                .unwrap()["pts"]
                .clone()
        };
        for n in ["FrontTee", "BackTee", "TeeSleeve"] {
            assert!(
                (m[n][0].as_f64().unwrap() - grain(n)[0][0].as_f64().unwrap()).abs() < 1e-6,
                "{n} {v}"
            );
        }
        assert_eq!(m["FrontTee"][1].as_f64(), Some(0.0));
        // 袖下 − 脇の上
        let armpit = grain("FrontTee")[1][1].as_f64().unwrap();
        let under = piece("TeeSleeve")["paths"][0]["pts"][1][1]
            .as_f64()
            .unwrap();
        assert!(
            (m["TeeSleeve"][1].as_f64().unwrap() - (under - armpit)).abs() < 1e-6,
            "{v}"
        );
        assert!(m.get("Hood").is_none() && m.get("NeckRib").is_none());
    }
}

#[test]
fn shirt_back_yoke() {
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let plain = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {}}));
    let zero = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirt_yoke": 0.0}}),
    );
    assert_eq!(plain, zero);
    for extra in [
        json!({}),
        json!({"dartless": 1}),
        json!({"dartless": 0, "below_waist": 250.0}),
        json!({"chest_pocket": 1, "chest_flap": 1}),
        json!({"peplum": 150.0}),
    ] {
        let mut v = extra.clone();
        v["shirt_yoke"] = json!(70.0);
        let d = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": v}));
        assert!(d.get("field").is_none(), "{extra} {d}");
        let n = names(&d);
        assert!(
            n.contains(&"ShirtYoke".to_string()) && n.contains(&"BackBodice".to_string()),
            "{n:?}"
        );
        // 袖の合わせ（いせ分）はヨークなしと同じ
        let mut w = extra.clone();
        w["shirt_yoke"] = json!(0.0);
        let p = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": w}));
        assert_eq!(
            d["fit"]["cap_ease_actual"], p["fit"]["cap_ease_actual"],
            "{extra}"
        );
    }
    // 範囲の外
    for bad in [10.0, 250.0] {
        let d = call_json(
            json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirt_yoke": bad}}),
        );
        assert_eq!(d["field"], "shirt_yoke", "{bad} {d}");
    }
    // 用尺に入る（表・裏ヨーク 各 2 枚）
    assert_eq!(pattern_core::marker::cut_counts("ShirtYoke"), (4, true));
}

#[test]
fn shirt_back_pleat() {
    let d =
        |v: Value| call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": v}));
    assert_eq!(
        d(json!({"shirt_yoke": 70.0})),
        d(json!({"shirt_yoke": 70.0, "back_pleat": 0.0}))
    );
    let r = d(json!({"shirt_yoke": 70.0, "back_pleat": 20.0, "dartless": 0}));
    assert!(r.get("field").is_none(), "{r}");
    assert_eq!(d(json!({"back_pleat": 20.0}))["field"], "back_pleat");
    assert_eq!(
        d(json!({"shirt_yoke": 70.0, "back_pleat": 5.0}))["field"],
        "back_pleat"
    );
    assert_eq!(
        d(json!({"shirt_yoke": 70.0, "back_pleat": 20.0, "below_waist": 0.0, "peplum": 150.0}))["field"],
        "back_pleat"
    );
}

#[test]
fn shirt_sleeve_placket() {
    let d =
        |v: Value| call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": v}));
    let base = json!({"cuff_height": 60.0});
    assert_eq!(d(base.clone()), {
        let mut v = base.clone();
        v["sleeve_placket"] = json!(0);
        d(v)
    });
    let mut v = base.clone();
    v["sleeve_placket"] = json!(1);
    let r = d(v);
    assert!(r.get("field").is_none(), "{r}");
    let piece = |n: &str| {
        r["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap_or_else(|| panic!("{n}"))
    };
    let pts = |p: &Value, role: &str| -> Vec<(f64, f64)> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == role)
            .flat_map(|q| q["pts"].as_array().unwrap().clone())
            .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
            .collect()
    };
    // あきは 120 mm（剣ボロのとき）
    let slit: Vec<(f64, f64)> = piece("Sleeve")["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["role"] == "Dart")
        .map(|q| q["pts"].as_array().unwrap().clone())
        .map(|v| (v[0][1].as_f64().unwrap(), v[1][1].as_f64().unwrap()))
        .collect();
    assert!(
        slit.iter().any(|s| (s.1 - s.0 - 120.0).abs() < 1e-6),
        "{slit:?}"
    );
    // 剣ボロ: 幅 50、表側の半分だけ先がとがり、高さ あき + 37
    let over = pts(&piece("PlacketOver"), "Stitch");
    let (x0, x1) = over
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = over
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    assert!((x1 - x0 - 50.0).abs() < 1e-6 && (y1 - y0 - 157.0).abs() < 1e-6);
    let top = over.iter().find(|p| (p.1 - y1).abs() < 1e-6).unwrap();
    assert!((top.0 - x0 - 37.5).abs() < 1e-6);
    let under = pts(&piece("PlacketUnder"), "Stitch");
    let uy = under
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    assert!((uy.1 - uy.0 - 130.0).abs() < 1e-6);
    // カフスなしでは使えない、半袖では袖下が短い
    assert_eq!(
        d(json!({"cuff_height": 0.0, "sleeve_placket": 1}))["field"],
        "sleeve_placket"
    );
    let short = d(json!({"cuff_height": 40.0, "sleeve_placket": 1, "sleeve_length": 200.0}));
    assert!(
        short["field"] == "sleeve_placket" || short["field"] == "sleeve_length",
        "{short}"
    );
    assert_eq!(pattern_core::marker::cut_counts("PlacketOver"), (2, true));
    assert_eq!(
        pattern_core::marker::fusible_counts("PlacketOver"),
        Some((2, true))
    );
}

#[test]
fn shirt_back_on_fold() {
    let vals = json!({"shirt_yoke": 70.0, "back_pleat": 20.0, "back_fold": 1});
    let d = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
    assert!(d.get("field").is_none(), "{d}");
    let pieces: Vec<Value> = d["pieces"].as_array().unwrap().clone();
    let r = call_json(
        json!({"op": "render", "seam": 10.0, "seam_edges": {"BackBodice": [[0, 0, 30.0]]}, "pieces": pieces}),
    );
    let parts = r["parts"].as_array().unwrap();
    let part = |n: &str| parts.iter().find(|p| p["name"] == n).unwrap().clone();
    for (n, count) in [("BackBodice", 1), ("ShirtYoke", 2)] {
        let p = part(n);
        assert_eq!(p["cutn"], json!([count, false, true]), "{n}");
        assert!(
            !p["foldmark"].as_array().unwrap().is_empty() || n == "ShirtYoke",
            "{n}"
        );
        // 輪の辺は縫い代 0（辺の指定 3 cm より優先）: 裁ち線のいちばん左 = 仕上がり線のいちばん左
        let minx = |k: &str| {
            p[k].as_array()
                .unwrap()
                .iter()
                .map(|q| q[0].as_f64().unwrap())
                .fold(f64::MAX, f64::min)
        };
        assert!((minx("cut") - minx("stitch")).abs() < 1e-6, "{n}");
    }
    // 用尺: 輪のパーツは全身にして並べる（後ろ身頃 1 枚の幅は半身の約 2 倍）
    let m = call_json(
        json!({"op": "marker", "parts": parts, "fabric_width": 1500.0, "one_way": false}),
    );
    assert!(m.get("field").is_none(), "{m}");
    let placed = m["placed"].as_array().unwrap();
    assert_eq!(
        placed.iter().filter(|p| p["name"] == "BackBodice").count(),
        1
    );
    assert_eq!(
        placed.iter().filter(|p| p["name"] == "ShirtYoke").count(),
        2
    );
    // ヨークなしでは使えない、旗 0 で今と同じ
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"back_fold": 1}}),
    );
    assert_eq!(e["field"], "back_fold");
    let a = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirt_yoke": 70.0}}),
    );
    let b = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirt_yoke": 70.0, "back_fold": 0}}),
    );
    assert_eq!(a, b);
    // PDF の枚数の行
    assert_eq!(cut_line_en_fold("BackBodice", true), "CUT 1 ON FOLD");
}

#[test]
fn shirt_front_yoke() {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "bodice_sleeve_shirt")
        .unwrap()
        .clone();
    let stitch = |d: &Value, n: &str| -> Vec<Vec<(f64, f64)>> {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()))
                    .collect()
            })
            .collect()
    };
    let len = |v: &Vec<(f64, f64)>| {
        let s = if v.len() > 2 {
            pattern_core::geom::spline_points(v, pattern_core::geom::PER)
        } else {
            v.clone()
        };
        pattern_core::geom::length(&s)
    };
    let ang = |a: (f64, f64), b: (f64, f64)| {
        let d = (a.0 * b.0 + a.1 * b.1) / (a.0.hypot(a.1) * b.0.hypot(b.1));
        d.clamp(-1.0, 1.0).acos().to_degrees()
    };
    let mut worst = 0.0f64;
    for row in gm["sizes"].as_array().unwrap() {
        let mut vals = row["values"].clone();
        for d in [15.0, 25.0, 40.0] {
            vals["shirt_yoke"] = json!(
                vals["shirt_yoke"]
                    .as_f64()
                    .filter(|&v| v > 0.0)
                    .unwrap_or(60.0)
            );
            vals["front_yoke"] = json!(0.0);
            let a =
                call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
            vals["front_yoke"] = json!(d);
            let b =
                call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
            assert!(b.get("field").is_none(), "{} {d}: {b}", row["name"]);
            let (fa, ya) = (stitch(&a, "FrontBodice"), stitch(&a, "ShirtYoke"));
            let (fb, yb) = (stitch(&b, "FrontBodice"), stitch(&b, "ShirtYoke"));
            assert_eq!(fb.len(), 6);
            assert_eq!(yb.len(), 7);
            assert_eq!((fb[1].len(), fb[3].len()), (3, 4));
            // 輪郭がつながっている
            for (i, w) in yb.iter().enumerate() {
                let nx = &yb[(i + 1) % yb.len()];
                let (p, q) = (*w.last().unwrap(), nx[0]);
                assert!(
                    (p.0 - q.0).hypot(p.1 - q.1) < 1e-6,
                    "{} {d} yoke {i}",
                    row["name"]
                );
            }
            // 衿ぐり・袖ぐりの合計は同じ（0.5 mm 以内）
            let neck_a = len(&fa[1]) + len(&ya[1]);
            let neck_b = len(&fb[1]) + len(&yb[1]) + len(&yb[2]);
            assert!(
                (neck_a - neck_b).abs() < 0.5,
                "{} {d} neck {neck_a} {neck_b}",
                row["name"]
            );
            let arm_a = len(&fa[3]) + len(&ya[3]);
            let arm_b = len(&fb[3]) + len(&yb[4]) + len(&yb[5]);
            assert!(
                (arm_a - arm_b).abs() < 0.5,
                "{} {d} arm {arm_a} {arm_b}",
                row["name"]
            );
            // 前ヨーク線: ヨーク側は前身頃側より 0〜4 mm 長い（後ろの肩のいせ分が移る）
            let ease = len(&yb[3]) - len(&fb[2]);
            assert!(
                (-0.01..4.0).contains(&ease),
                "{} {d} ease {ease}",
                row["name"]
            );
            // 引き直した袖ぐりは、もとの袖ぐりから 0.3 mm 以内
            let orig = pattern_core::geom::spline_points(&fa[3], pattern_core::geom::PER);
            for q in pattern_core::geom::spline_points(&fb[3], pattern_core::geom::PER) {
                let e = pattern_core::geom::nearest_on(&orig, q).0;
                assert!(e < 0.3, "{} {d} arm dev {e}", row["name"]);
            }
            let orig = pattern_core::geom::spline_points(&fa[1], pattern_core::geom::PER);
            for q in pattern_core::geom::spline_points(&fb[1], pattern_core::geom::PER) {
                let e = pattern_core::geom::nearest_on(&orig, q).0;
                assert!(e < 0.3, "{} {d} neck dev {e}", row["name"]);
            }
            // 袖の柄合わせは変わらない
            for k in 0..2 {
                let (x, y) = (
                    a["fit"]["match"]["Sleeve"][k].as_f64().unwrap(),
                    b["fit"]["match"]["Sleeve"][k].as_f64().unwrap(),
                );
                assert!((x - y).abs() < 0.2, "{} {d} match {x} {y}", row["name"]);
            }
            // SNP・SP のつながりの角度（前の衿ぐりの帯 ↔ 後ろの衿ぐり、前の袖ぐりの帯 ↔ 後ろの袖ぐり）
            let tan_end = |v: &Vec<(f64, f64)>| {
                let s = pattern_core::geom::spline_points(v, pattern_core::geom::PER);
                let n = s.len();
                (s[n - 1].0 - s[n - 2].0, s[n - 1].1 - s[n - 2].1)
            };
            let tan_start = |v: &Vec<(f64, f64)>| {
                let s = pattern_core::geom::spline_points(v, pattern_core::geom::PER);
                (s[1].0 - s[0].0, s[1].1 - s[0].1)
            };
            worst = worst.max(ang(tan_end(&yb[1]), tan_start(&yb[2])));
            worst = worst.max(ang(tan_end(&yb[4]), tan_start(&yb[5])));
        }
    }
    eprintln!("worst kink at SNP/SP: {worst:.1} deg");
    // ヨークなしでは使えない、範囲外もエラー
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"front_yoke": 25.0}}),
    );
    assert_eq!(e["field"], "front_yoke");
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirt_yoke": 70.0, "front_yoke": 50.0}}),
    );
    assert_eq!(e["field"], "front_yoke");
}

#[test]
fn shirt_shirttail() {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "bodice_sleeve_shirt")
        .unwrap()
        .clone();
    type V = Vec<Vec<(f64, f64)>>;
    let stitch = |d: &Value, n: &str| -> (V, Vec<String>) {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap();
        let st: Vec<&Value> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .collect();
        (
            st.iter()
                .map(|q| {
                    q["pts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()))
                        .collect()
                })
                .collect(),
            st.iter()
                .map(|q| q["kind"].as_str().unwrap().to_string())
                .collect(),
        )
    };
    let plen = |v: &Vec<(f64, f64)>| pattern_core::geom::length(v);
    let mut shapes: std::collections::HashMap<String, String> = Default::default();
    let mut worst_side = 0.0f64;
    for row in gm["sizes"].as_array().unwrap() {
        let mut vals = row["values"].clone();
        if vals["below_waist"].as_f64().unwrap_or(0.0) == 0.0 {
            vals["below_waist"] = json!(250.0);
            vals["dartless"] = json!(1);
        }
        for r in [20.0, 40.0, 60.0, 100.0] {
            vals["shirttail"] = json!(0.0);
            let a =
                call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
            assert!(a.get("field").is_none(), "{} {a}", row["name"]);
            vals["shirttail"] = json!(r);
            let b =
                call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
            if b.get("field").is_some() {
                // 幅の 0.35 倍を超えるときだけエラーでよい
                assert_eq!(b["field"], "shirttail");
                assert!(r > 50.0, "{} {r}: {b}", row["name"]);
                continue;
            }
            let back_si = if vals["shirt_yoke"].as_f64().unwrap_or(0.0) > 0.0 {
                3
            } else {
                4
            };
            for (n, si) in [("FrontBodice", 4usize), ("BackBodice", back_si)] {
                let (pa, _) = stitch(&a, n);
                let (pb, kinds) = stitch(&b, n);
                assert_eq!(pa.len(), pb.len());
                let key = format!("{n} {r} {}", row["table"]);
                let shape = format!(
                    "{:?} {:?}",
                    pb.iter().map(|v| v.len()).collect::<Vec<_>>(),
                    kinds
                );
                if let Some(old) = shapes.insert(key.clone(), shape.clone()) {
                    assert_eq!(old, shape, "{key} {}", row["name"]);
                }
                assert_eq!(kinds[si + 1], "spline");
                assert_ne!(pb[si + 1].len(), 4);
                // 脇線は r 短く（ほぼ縦）、裾の中心の点は同じ
                let dl = plen(&pa[si]) - plen(&pb[si]);
                assert!((dl - r).abs() < 3.0, "{key} side {dl}");
                assert_eq!(
                    pa[si + 1][1],
                    *pb[si + 1].iter().rev().nth(pa[si + 1].len() - 2).unwrap(),
                    "{key}"
                );
                // 輪郭がつながる
                for (i, w) in pb.iter().enumerate() {
                    let nx = &pb[(i + 1) % pb.len()];
                    let (p, q) = (*w.last().unwrap(), nx[0]);
                    assert!((p.0 - q.0).hypot(p.1 - q.1) < 1e-6, "{key} {i}");
                }
                // 裾は脇でほぼ直角（脇線の向きと裾の始まりの向き）
                let hs = pattern_core::geom::spline_points(&pb[si + 1], pattern_core::geom::PER);
                let sv = &pb[si];
                let ds = (
                    sv[sv.len() - 1].0 - sv[sv.len() - 2].0,
                    sv[sv.len() - 1].1 - sv[sv.len() - 2].1,
                );
                let dh = (hs[1].0 - hs[0].0, hs[1].1 - hs[0].1);
                let cos = (ds.0 * dh.0 + ds.1 * dh.1) / (ds.0.hypot(ds.1) * dh.0.hypot(dh.1));
                worst_side = worst_side.max((cos.acos().to_degrees() - 90.0).abs());
                // 中心から 0.25 W までは、もとの裾の直線から 0.5 mm 以内（前見返しが合う）
                let (s0, c0) = (pa[si + 1][0], pa[si + 1][1]);
                let w = (c0.0 - s0.0).abs();
                for q in &hs {
                    let u = (q.0 - c0.0) / (s0.0 - c0.0);
                    if (0.0..0.25).contains(&u) {
                        let base = c0.1 + u * (s0.1 - c0.1);
                        assert!(
                            (q.1 - base).abs() < 0.5,
                            "{key} flat {} at {}",
                            q.1 - base,
                            u * w
                        );
                    }
                }
            }
            // 前後の脇線の差は同じ
            let side = |d: &Value, n: &str, si: usize| plen(&stitch(d, n).0[si]);
            let da = side(&a, "FrontBodice", 4) - side(&a, "BackBodice", back_si);
            let db = side(&b, "FrontBodice", 4) - side(&b, "BackBodice", back_si);
            assert!(
                (da - db).abs() < 1.0,
                "{} {r} side diff {da} {db}",
                row["name"]
            );
        }
    }
    assert!(worst_side < 20.0, "{worst_side}");
    // ウエスト丈ではエラー、0 で今と同じ
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"shirttail": 40.0}}),
    );
    assert_eq!(e["field"], "shirttail");
    let a = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"below_waist": 250.0}}),
    );
    let b = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"below_waist": 250.0, "shirttail": 0.0}}),
    );
    assert_eq!(a, b);
}

#[test]
fn shirt_front_placket() {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "bodice_sleeve_shirt")
        .unwrap()
        .clone();
    let piece = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let pts = |q: &Value| -> Vec<(f64, f64)> {
        q["pts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()))
            .collect()
    };
    for row in gm["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "m")
    {
        let vals = row["values"].clone();
        assert_eq!(vals["front_placket"], json!(1.0));
        let d = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
        assert!(d.get("field").is_none(), "{d}");
        assert!(piece(&d, "FrontFacingLong").is_none());
        let fr = piece(&d, "FrontFacingRight").unwrap();
        assert!(fr["labels"][0]["ja"].as_str().unwrap().contains("右前"));
        let pl = piece(&d, "FrontPlacket").unwrap();
        let front = piece(&d, "FrontBodice").unwrap();
        let fst: Vec<Vec<(f64, f64)>> = front["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(pts)
            .collect();
        let pst: Vec<Vec<(f64, f64)>> = pl["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(pts)
            .collect();
        assert_eq!(pst.len(), 4);
        // 外の端の長さ = 前身頃の前端（持ち出しの端）の長さ
        let fe = (fst[0][1].1 - fst[0][0].1).abs();
        let pe = (pst[0][1].1 - pst[0][0].1).abs();
        assert!((fe - pe).abs() < 0.5, "{} {fe} {pe}", row["name"]);
        // 幅 = 4 × 持ち出し、輪郭がつながる
        let w = pst[2][0].0 - pst[0][0].0;
        assert!((w - 60.0).abs() < 1e-6, "{w}");
        for (i, s) in pst.iter().enumerate() {
            let nx = &pst[(i + 1) % 4];
            let (a, b) = (*s.last().unwrap(), nx[0]);
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{i}");
        }
        // 上は衿ぐりに沿う（前中心より身頃側は上がる）: 折り山の上端 > 外の端の上端
        assert!(pst[1][8].1 > pst[1][0].1 + 2.0);
        // ボタンホール = ボタンの数 − 1（いちばん上は台衿）以上
        let holes = pl["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Dart")
            .count()
            - 1;
        let nb = vals["buttons"].as_f64().unwrap() as usize;
        assert!(holes >= nb - 1 && holes <= nb, "{holes} {nb}");
        // 前身頃に前立て線 2 本（Dart）、ラベル 2 つ
        assert_eq!(
            front["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["role"] == "Dart")
                .count(),
            2
        );
        assert_eq!(front["labels"].as_array().unwrap().len(), 2);
    }
    assert_eq!(
        pattern_core::marker::cut_counts("FrontFacingRight"),
        (1, false)
    );
    assert_eq!(pattern_core::marker::cut_counts("FrontPlacket"), (1, false));
    assert_eq!(
        pattern_core::marker::fusible_counts("FrontPlacket"),
        Some((1, false))
    );
    // 見返しがないとエラー、旗 0 で今と同じ
    let e = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"front_placket": 1, "facing_width": 0.0}}),
    );
    assert!(
        e["field"] == "front_placket" || e["field"] == "facing_width",
        "{e}"
    );
    let a = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {}}));
    let b = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"front_placket": 0}}),
    );
    assert_eq!(a, b);
    // 用尺: 前見返し 1 枚、表前立て 1 枚
    let vals = size_values("bodice_sleeve_shirt", "L");
    let d = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": vals}));
    let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
    let mk = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0, "one_way": false}),
    );
    let placed = mk["placed"].as_array().unwrap();
    for n in ["FrontFacingRight", "FrontPlacket"] {
        assert_eq!(placed.iter().filter(|p| p["name"] == n).count(), 1, "{n}");
    }
}

#[test]
fn shirt_collar_buttons() {
    let notches = |p: &Value| -> Vec<Vec<(f64, f64)>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()))
                    .collect()
            })
            .collect()
    };
    let grain_x = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["role"] == "Grain")
            .unwrap()["pts"][0][0]
            .as_f64()
            .unwrap()
    };
    let piece = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()
            .clone()
    };
    let a = call_json(json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {}}));
    let b = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"button_down": 1}}),
    );
    let st = piece(&a, "CollarStand");
    let cb = grain_x(&st);
    let ns = notches(&st);
    // ボタンホール（12 mm の横線）は着る人の左 = −x 側、十字は +x 側で、後ろ中心について対称
    let hole = ns
        .iter()
        .find(|v| ((v[1].0 - v[0].0).abs() - 12.0).abs() < 0.5)
        .unwrap();
    assert!(hole[0].0 < cb && hole[1].0 < cb);
    let cross: Vec<&Vec<(f64, f64)>> = ns.iter().rev().take(2).collect();
    let c = (
        (cross[1][0].0 + cross[1][1].0) / 2.0,
        (cross[1][0].1 + cross[1][1].1) / 2.0,
    );
    assert!(c.0 > cb);
    let hole_cf = (
        hole[0].0 + (hole[1].0 - hole[0].0) * 2.0 / 12.0,
        hole[0].1 + (hole[1].1 - hole[0].1) * 2.0 / 12.0,
    );
    assert!(
        ((c.0 - cb) - (cb - hole_cf.0)).abs() < 0.3,
        "{c:?} {hole_cf:?} {cb}"
    );
    assert!((c.1 - hole_cf.1).abs() < 0.3);
    // ボタンダウン: 上衿に 10 mm の線が 2 本増え、ほかは同じ
    let (fa, fb) = (piece(&a, "ShirtCollar"), piece(&b, "ShirtCollar"));
    let (na, nb) = (notches(&fa), notches(&fb));
    assert_eq!(nb.len(), na.len() + 2);
    for v in &nb[na.len()..] {
        let l = (v[1].0 - v[0].0).hypot(v[1].1 - v[0].1);
        assert!((l - 10.0).abs() < 1e-6);
    }
    assert_eq!(
        fa["paths"].as_array().unwrap()[..4],
        fb["paths"].as_array().unwrap()[..4]
    );
    assert_eq!(piece(&a, "CollarStand"), piece(&b, "CollarStand"));
}

#[test]
fn bow_tie_strip() {
    let piece = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let stitch = |p: &Value| -> Vec<Vec<(f64, f64)>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(|q| {
                q["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()))
                    .collect()
            })
            .collect()
    };
    for (id, extra) in [
        ("bodice", json!({})),
        ("bodice_sleeve", json!({"back_opening": 1})),
        ("dress", json!({})),
        ("bodice_sleeve", json!({"neck_v": 80.0})),
        (
            "bodice_sleeve",
            json!({"neck_wide": 30.0, "neck_v_back": 60.0}),
        ),
    ] {
        let mut vals = extra.clone();
        vals["bow_tie"] = json!(500.0);
        let d = call_json(json!({"op": "draft", "garment": id, "values": vals}));
        assert!(d.get("field").is_none(), "{id} {d}");
        assert!(
            piece(&d, "FrontFacing").is_none() && piece(&d, "BackFacing").is_none(),
            "{id}"
        );
        let bt = piece(&d, "BowTie").unwrap();
        // 衿ぐりの長さは描いた身頃（render）の衿ぐりの線から
        let r = call_json(json!({"op": "render", "seam": 10.0, "pieces": d["pieces"]}));
        let part = |n: &str| {
            r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap()
                .clone()
        };
        let neck = |n: &str| part(n)["curves"][1]["len"].as_f64().unwrap();
        let (f, b) = (neck("FrontBodice"), neck("BackBodice"));
        let st = stitch(&bt);
        let l = st[0][1].0 - st[0][0].0;
        let h = st[1][1].1 - st[1][0].1;
        assert!((l - (b + f + 500.0)).abs() < 0.5, "{id} {l} {b} {f}");
        assert!((h - 60.0).abs() < 1e-6);
        // 合印は 肩（b）と前中心（b + f）
        let xs: Vec<f64> = bt["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .map(|q| q["pts"][0][0].as_f64().unwrap() - st[0][0].0)
            .collect();
        assert!(
            xs.iter().any(|x| (x - b).abs() < 0.5) && xs.iter().any(|x| (x - b - f).abs() < 0.5),
            "{id} {xs:?}"
        );
        assert_eq!(part("BowTie")["cutn"], json!([2, false, false]));
        // ほかのパーツより下
        let top = st.iter().flatten().map(|q| q.1).fold(f64::MIN, f64::max);
        for p in d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] != "BowTie")
        {
            let lo = stitch(p)
                .iter()
                .flatten()
                .map(|q| q.1)
                .fold(f64::MAX, f64::min);
            assert!(lo > top + 20.0, "{id} {}", p["name"]);
        }
    }
    for (id, v, field) in [
        (
            "bodice",
            json!({"bow_tie": 500.0, "neck_square": 60.0}),
            "bow_tie",
        ),
        (
            "bodice",
            json!({"bow_tie": 500.0, "bodice_lining": 1}),
            "bow_tie",
        ),
        (
            "bodice",
            json!({"bow_tie": 500.0, "facing_combined": 1}),
            "bow_tie",
        ),
        (
            "bodice_sleeve",
            json!({"bow_tie": 500.0, "front_extension": 15.0}),
            "bow_tie",
        ),
        ("bodice_sleeve", json!({"bow_tie": 100.0}), "bow_tie"),
        (
            "bodice_sleeve",
            json!({"bow_tie": 500.0, "bow_width": 90.0}),
            "bow_width",
        ),
    ] {
        let e = call_json(json!({"op": "draft", "garment": id, "values": v}));
        assert_eq!(e["field"], field, "{id} {v}");
    }
    // 後ろあきがないと頭が通らない注意（標準の衿ぐり）
    let d =
        call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {"bow_tie": 500.0}}));
    let ws = d["warnings"]
        .as_array()
        .map(|w| w.iter().any(|x| x["field"] == "bow_tie"))
        .unwrap_or(false);
    let wide = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve", "values": {"bow_tie": 500.0, "back_opening": 1}}),
    );
    let ws2 = wide["warnings"]
        .as_array()
        .map(|w| w.iter().any(|x| x["field"] == "bow_tie"))
        .unwrap_or(false);
    assert!(ws && !ws2, "{d}");
    // 0 で今と同じ
    let a = call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {}}));
    let b =
        call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {"bow_tie": 0.0}}));
    assert_eq!(a, b);
}

#[test]
fn kids_dress_rows() {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "dress")
        .unwrap()
        .clone();
    let kids: Vec<Value> = gm["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "k")
        .cloned()
        .collect();
    assert_eq!(kids.len(), 6);
    let mut last = (0.0, 0.0);
    for row in &kids {
        let v = row["values"].clone();
        let (sk, sl) = (
            v["skirt_length"].as_f64().unwrap(),
            v["sleeve_length"].as_f64().unwrap(),
        );
        assert!(sk > last.0 && sl > last.1, "{}", row["name"]);
        last = (sk, sl);
        for extra in [json!({}), json!({"dress_sleeveless": 1})] {
            let mut vals = v.clone();
            for (k, x) in extra.as_object().unwrap() {
                vals[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "dress", "values": vals}));
            assert!(d.get("field").is_none(), "{} {extra}: {d}", row["name"]);
            let w = d["warnings"].as_array().map(|w| w.len()).unwrap_or(0);
            assert_eq!(w, 0, "{} {extra}: {}", row["name"], d["warnings"]);
        }
    }
}

#[test]
fn tee_tank() {
    let r = call_json(json!({"op": "draft", "garment": "tee", "values": {"tank": 1}}));
    assert_eq!(r["ok"], true, "{r}");
    let rd = render_of(&r);
    let parts = rd["parts"].as_array().unwrap();
    assert!(parts.iter().all(|p| p["name"] != "TeeSleeve"));
    assert!(parts.iter().any(|p| p["name"] == "ArmholeRib"));
    let f = &r["fit"];
    let want = ((f["armhole_front"].as_f64().unwrap() + f["armhole_back"].as_f64().unwrap())
        * pattern_core::tee::TeeMeasurements::default().rib_ratio)
        .round();
    assert_eq!(f["armhole_rib"].as_f64().unwrap(), want);
    assert_eq!(pattern_core::marker::cut_counts("ArmholeRib"), (2, false));
    let e = call_json(json!({"op": "draft", "garment": "tee", "values": {"tank": 1, "raglan": 1}}));
    assert_eq!(e["field"], "tank", "{e}");
    let h = call_json(json!({"op": "draft", "garment": "tee", "values": {"tank": 1, "hood": 1}}));
    assert_eq!(h["ok"], true, "{h}");
    // 袖の欄（灰色）が範囲外でも止まらない
    let g = call_json(
        json!({"op": "draft", "garment": "tee", "values": {"tank": 1, "sleeve_length": 120.0, "armhole_drop": 50.0, "cuff_width": 900.0}}),
    );
    assert_eq!(g["ok"], true, "{g}");
    // 全部の号で描け、袖ぐりは袖つきより長い（肩を細く・脇を下げた分）
    let m = call_json(json!({"op": "meta"}));
    let tee = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "tee")
        .unwrap()
        .clone();
    for row in tee["sizes"].as_array().unwrap() {
        let mut v = row["values"].clone();
        let a = call_json(json!({"op": "draft", "garment": "tee", "values": v.clone()}));
        v["tank"] = json!(1);
        let b = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
        assert_eq!(b["ok"], true, "{} {b}", row["name"]);
        let ah = |r: &Value| {
            r["fit"]["armhole_front"].as_f64().unwrap() + r["fit"]["armhole_back"].as_f64().unwrap()
        };
        assert!(ah(&b) > ah(&a), "{}", row["name"]);
    }
}

#[test]
fn tee_kangaroo() {
    let m = call_json(json!({"op": "meta"}));
    let tee = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "tee")
        .unwrap()
        .clone();
    for row in tee["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"hood": 1}),
            json!({"tank": 1}),
            json!({"raglan": 1, "hood": 1}),
        ] {
            let mut v = row["values"].clone();
            v["kangaroo"] = json!(1);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let r = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
            assert_eq!(r["ok"], true, "{} {extra} {r}", row["name"]);
            let rd = render_of(&r);
            let parts = rd["parts"].as_array().unwrap();
            assert!(
                parts.iter().any(|p| p["name"] == "KangarooPocket"),
                "{}",
                row["name"]
            );
        }
    }
    // 裾の折り代を 5 cm にしても描ける（ポケットは折り代のステッチより上）
    let r =
        call_json(json!({"op": "draft", "garment": "tee", "values": {"kangaroo": 1, "hem": 50.0}}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        pattern_core::marker::cut_counts("KangarooPocket"),
        (1, false)
    );
}

#[test]
fn kids_aline_rows() {
    let m = call_json(json!({"op": "meta"}));
    let gm = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "aline")
        .unwrap()
        .clone();
    let kids: Vec<Value> = gm["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "k")
        .cloned()
        .collect();
    assert_eq!(kids.len(), 6);
    let mut last = 0.0;
    for row in &kids {
        let v = row["values"].clone();
        let len = v["length"].as_f64().unwrap();
        assert!(len >= last && len >= 350.0, "{}", row["name"]);
        last = len;
        // 子どもの値で: 既定・巻き（10 cm）・ヨーク・ベルト通し・脇ポケット・パッチポケット・後ろスリット・裏地
        for extra in [
            json!({}),
            json!({"wrap_overlap": 100.0}),
            json!({"yoke_depth": 60.0}),
            json!({"belt_loops": 1}),
            json!({"seam_pocket": 1}),
            json!({"pocket_width": 120.0}),
            json!({"slit_length": 100.0}),
            json!({"lining": 1}),
        ] {
            let mut vals = v.clone();
            for (k, x) in extra.as_object().unwrap() {
                vals[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "aline", "values": vals}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            let w = d["warnings"].as_array().map(|w| w.len()).unwrap_or(0);
            assert_eq!(w, 0, "{} {extra}: {}", row["name"], d["warnings"]);
        }
    }
    assert!(last > 350.0);
}

/// ダーツの長さは腰丈の 0.75 倍まで（仮の決め B-25: 腰丈が短いとダーツも短く）。表も裏地も。
#[test]
fn darts_fit_short_hip_depth() {
    let longest = |d: &Value| -> (usize, f64) {
        let mut n = 0;
        let mut worst: f64 = 0.0;
        for p in d["pieces"].as_array().unwrap() {
            for q in p["paths"].as_array().unwrap() {
                let pts = q["pts"].as_array().unwrap();
                if q["role"] == "Dart" && pts.len() == 3 {
                    n += 1;
                    let l = (pts[0][1].as_f64().unwrap() - pts[1][1].as_f64().unwrap()).abs();
                    worst = worst.max(l);
                }
            }
        }
        (n, worst)
    };
    let m = call_json(json!({"op": "meta"}));
    for id in ["aline", "pleat"] {
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone();
        for row in g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["table"] == "k")
        {
            let mut v = row["values"].clone();
            v["lining"] = json!(1);
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert_eq!(d["ok"], true, "{id} {}: {d}", row["name"]);
            let hd = v["hip_depth"].as_f64().unwrap();
            let (n, worst) = longest(&d);
            assert!(n >= 4, "{id} {}", row["name"]);
            assert!(worst <= 0.75 * hd, "{id} {} {worst} {hd}", row["name"]);
        }
    }
    let d = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"hip_depth": 120.0, "lining": 1}}),
    );
    assert_eq!(d["ok"], true, "{d}");
    let (n, worst) = longest(&d);
    assert!(n >= 8 && worst <= 90.0, "{n} {worst}");
    // 既定の腰丈（18 cm）ではいままで通り（後ろ 13 cm）
    let (_, w0) = longest(&call_json(
        json!({"op": "draft", "garment": "tight", "values": {}}),
    ));
    assert!((w0 - 130.0).abs() < 0.01, "{w0}");
}

/// 子どもの袖なし身頃とスタンドカラーのブラウス（仮の決め S-15）: 全号で描け、注意が出ない。
#[test]
fn kids_bodice_collar_rows() {
    let m = call_json(json!({"op": "meta"}));
    for (id, extras) in [
        (
            "bodice",
            vec![
                json!({}),
                json!({"bodice_lining": 1}),
                json!({"facing_combined": 1}),
                json!({"below_waist": 0.0, "peplum": 100.0}),
                json!({"below_waist": 0.0, "peplum": 120.0, "bodice_lining": 1}),
                json!({"below_waist": 0.0, "peplum": 120.0, "facing_combined": 1}),
            ],
        ),
        (
            "bodice_sleeve_collar",
            vec![json!({}), json!({"collar_rise": 0.0})],
        ),
    ] {
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone();
        let kids: Vec<Value> = g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["table"] == "k")
            .cloned()
            .collect();
        assert_eq!(kids.len(), 6, "{id}");
        for row in &kids {
            for extra in &extras {
                let mut vals = row["values"].clone();
                for (k, x) in extra.as_object().unwrap() {
                    vals[k] = x.clone();
                }
                let d = call_json(json!({"op": "draft", "garment": id, "values": vals}));
                assert_eq!(d["ok"], true, "{id} {} {extra}: {d}", row["name"]);
                let w = d["warnings"].as_array().map(|w| w.len()).unwrap_or(0);
                assert_eq!(w, 0, "{id} {} {extra}: {}", row["name"], d["warnings"]);
                if extra.get("peplum").is_some() {
                    assert!(
                        d["pieces"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|p| p["name"] == "PeplumFront"),
                        "{id} {} {extra}",
                        row["name"]
                    );
                }
            }
        }
    }
}

/// 胸ポケットは胸囲が 77 cm より小さいと比例して小さく（仮の決め B-26）、子どもの号の身頃にも収まる。
#[test]
fn chest_pocket_scales_for_kids() {
    let size = |d: &Value| -> f64 {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "ChestPocket")
            .unwrap()
            .clone();
        let r = render_of(&json!({"seam": d["seam"], "pieces": [p]}));
        let st = &r["parts"][0]["stitch"];
        let xs: Vec<f64> = st
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q[0].as_f64().unwrap())
            .collect();
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min)
    };
    let adult = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"chest_pocket": 1}}),
    );
    assert!((size(&adult) - 100.0).abs() < 0.5, "{}", size(&adult));
    let m = call_json(json!({"op": "meta"}));
    for id in [
        "bodice_sleeve_shirt",
        "bodice_sleeve",
        "bodice_sleeve_flat",
        "bodice_sleeve_collar",
        "bodice",
        "dress",
    ] {
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone();
        for row in g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["table"] != "m")
        {
            for flap in [0, 1] {
                let mut v = row["values"].clone();
                v["chest_pocket"] = json!(1);
                v["chest_flap"] = json!(flap);
                let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
                assert_eq!(d["ok"], true, "{id} {} {d}", row["name"]);
                let w = d["warnings"].as_array().map(|w| w.len()).unwrap_or(0);
                assert_eq!(w, 0, "{id} {} flap {flap}: {}", row["name"], d["warnings"]);
                let s = size(&d);
                // 胸囲で比例（5 mm 単位）、前身頃に入らなければさらに 5 mm 単位で狭く（5 cm まで）。婦人の号は 10 cm のまま
                let want = (100.0 * (v["bust"].as_f64().unwrap_or(830.0) / 770.0).min(1.0) / 5.0)
                    .round()
                    * 5.0;
                assert!(
                    s <= want + 0.5 && s >= 49.5,
                    "{id} {} {s} {want}",
                    row["name"]
                );
                if row["table"] == "w" {
                    assert!((s - 100.0).abs() < 0.5, "{id} {} {s}", row["name"]);
                }
            }
        }
    }
}

#[test]
fn back_pocket_scales_for_small_hips() {
    // 幅と高さ（出来上がり線の外接矩形）
    let size = |d: &Value, name: &str| -> (f64, f64) {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap_or_else(|| panic!("{name} {d}"))
            .clone();
        let r = render_of(&json!({"seam": d["seam"], "pieces": [p]}));
        let st = r["parts"][0]["stitch"].as_array().unwrap().clone();
        let span = |i: usize| {
            let v: Vec<f64> = st.iter().map(|q| q[i].as_f64().unwrap()).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        (span(0), span(1))
    };
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "pants")
        .unwrap()
        .clone();
    let mut kids = 0;
    for row in g["sizes"].as_array().unwrap() {
        let hip = row["values"]["hip"].as_f64().unwrap();
        // 幅 = 13 cm × ヒップ / 84 cm（5 mm 単位、大人は 13 cm）、高さ = 14 cm × 幅 / 13 cm（5 mm 単位）
        let w = ((130.0 * (hip / 840.0).min(1.0)) / 5.0).round() * 5.0;
        let h = (140.0 * w / 130.0 / 5.0).round() * 5.0;
        if row["table"] == "k" {
            kids += 1;
            assert!(w < 130.0, "{}", row["name"]);
        } else {
            assert_eq!((w, h), (130.0, 140.0), "{}", row["name"]);
        }
        for extra in [
            json!({"back_pocket": 1}),
            json!({"back_pocket": 1, "elastic_waist": 1}),
            json!({"back_pocket": 1, "pocket_flap": 1, "elastic_waist": 1}),
            json!({"back_pocket": 1, "back_yoke": 60}),
            json!({"back_pocket": 1, "back_yoke": 60, "pocket_flap": 1}),
            json!({"back_pocket": 1, "pocket_flap": 1, "pocket_width": 100, "pocket_round": 1}),
        ] {
            let mut v = row["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra} {d}", row["name"]);
            let warns: Vec<&Value> = d["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|x| x["field"] == "back_pocket" || x["field"] == "pocket_flap")
                .collect();
            assert!(warns.is_empty(), "{} {extra} {warns:?}", row["name"]);
            let (sw, sh) = size(&d, "BackPocket");
            assert!(
                (sw - w).abs() < 0.5 && (sh - h).abs() < 0.5,
                "{} {extra} {sw} {sh} {w} {h}",
                row["name"]
            );
            if extra.get("pocket_flap").is_some() {
                // フラップの幅 = ポケット + 6 mm、高さ = 55 mm × 倍率
                let (fw, fh) = size(&d, "PocketFlap");
                assert!((fw - w - 6.0).abs() < 0.5, "{} {fw}", row["name"]);
                assert!((fh - 55.0 * w / 130.0).abs() < 0.5, "{} {fh}", row["name"]);
            }
        }
    }
    assert_eq!(kids, 6);
    // とても小さいヒップでも 6 cm より小さくしない
    let d = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"back_pocket": 1, "hip": 300.0, "waist": 280.0}}),
    );
    if d["ok"] == true {
        assert!(size(&d, "BackPocket").0 >= 59.5);
    }
}

#[test]
fn front_pocket_fits_kids() {
    let m = call_json(json!({"op": "meta"}));
    let warn = |d: &Value| -> Option<String> {
        d["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["field"] == "pocket_width")
            .map(|x| x["reason"].as_str().unwrap().to_string())
    };
    let mut hinted = 0;
    for id in ["aline", "gather", "dress", "pants"] {
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone();
        let kids: Vec<Value> = g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["table"] == "k")
            .cloned()
            .collect();
        assert!(!kids.is_empty(), "{id}");
        for row in &kids {
            let mut v = row["values"].clone();
            // 子どものパンツの行のポケット深さの既定（B-29）なら、幅 8〜14 cm で注意なし
            for pw in [80.0, 100.0, 120.0, 140.0] {
                let mut v = v.clone();
                v["pocket_width"] = json!(pw);
                let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
                assert_eq!(d["ok"], true, "{id} {}", row["name"]);
                assert!(
                    warn(&d).is_none(),
                    "{id} {} {pw} {}",
                    row["name"],
                    v["pocket_depth"]
                );
            }
            if id == "pants" && v["hip"].as_f64().unwrap() < 800.0 {
                assert!(
                    v["pocket_depth"].as_f64().unwrap() >= 80.0,
                    "{}",
                    row["name"]
                );
            }
            // 深さ 15 cm（大人の既定）では、パンツは収まる深さを知らせる
            v["pocket_width"] = json!(100.0);
            v["pocket_depth"] = json!(150.0);
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert_eq!(d["ok"], true, "{id} {}", row["name"]);
            let Some(r) = warn(&d) else { continue };
            // スカートは子どもの号でも収まる。パンツは収まる深さを知らせ、その深さなら注意なし
            assert_eq!(id, "pants", "{} {r}", row["name"]);
            let cm: f64 = r
                .split("深さを ")
                .nth(1)
                .and_then(|t| t.split(" cm").next())
                .and_then(|t| t.parse().ok())
                .unwrap_or_else(|| panic!("{} {r}", row["name"]));
            hinted += 1;
            v["pocket_depth"] = json!(cm * 10.0);
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert!(warn(&d).is_none(), "{} {cm}", row["name"]);
            v["pocket_depth"] = json!(cm * 10.0 + 5.0);
            let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert!(warn(&d).is_some(), "{} {cm}", row["name"]);
        }
    }
    assert!(hinted > 0);
    // タイトスカートは子どもの表がないので、ヒップを直接入れて確かめる
    let d = call_json(
        json!({"op": "draft", "garment": "tight", "values": {"waist": 520.0, "hip": 600.0, "hip_depth": 150.0, "length": 350.0, "pocket_width": 100.0}}),
    );
    assert_eq!(d["ok"], true, "{d}");
    assert!(warn(&d).is_none(), "{d}");
    // 幅が大きすぎて深さでは収まらないときは、元の文
    let d =
        call_json(json!({"op": "draft", "garment": "pants", "values": {"pocket_width": 250.0}}));
    if let Some(r) = warn(&d) {
        assert!(r.contains("幅か深さを小さく"), "{r}");
    }
}

#[test]
fn flare_bias_drop_with_lining_and_pockets() {
    for sweep in [90.0, 180.0, 270.0, 360.0] {
        for extra in [
            json!({}),
            json!({"lining": 1}),
            json!({"seam_pocket": 1}),
            json!({"pocket_width": 140.0}),
            json!({"lining": 1, "length": 300.0}),
        ] {
            let mut v = json!({"sweep": sweep, "bias_drop": 30.0});
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "flare", "values": v}));
            assert_eq!(d["ok"], true, "{sweep} {extra} {d}");
            assert_eq!(
                d["warnings"].as_array().map(|w| w.len()),
                Some(0),
                "{sweep} {extra} {}",
                d["warnings"]
            );
        }
    }
    // 丈の 1/10 を超える下がりは欄の名前つきで製図できない
    let d = call_json(
        json!({"op": "draft", "garment": "flare", "values": {"bias_drop": 25.0, "length": 240.0}}),
    );
    assert_eq!(d["ok"], false);
    assert_eq!(d["field"], "bias_drop");
}

#[test]
fn aline_folded_hem_allowance_keeps_side_spec() {
    // 裾の下で脇の線を折り返した元線の辺（B-31）は、脇の縫い代の幅でずらす
    let d = call_json(json!({"op": "draft", "garment": "aline", "values": {"flare": 100.0}}));
    assert_eq!(d["ok"], true);
    let piece = &d["pieces"][0];
    let ab: Vec<&Value> = piece["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == "AllowanceBase")
        .collect();
    let sp = pts(&ab[1]["pts"]);
    assert_eq!(sp.len(), 3);
    // 折り返した辺の中点
    let fm = ((sp[0].0 + sp[1].0) / 2.0, (sp[0].1 + sp[1].1) / 2.0);
    assert!(sp[0].0 < sp[1].0, "内へすぼまる {sp:?}");
    let r0 = render_of(&d);
    let segs = r0["parts"][0]["curves"][1]["segs"]
        .as_array()
        .unwrap()
        .len();
    // 30 mm 以上では、折り返した辺（長さ 3 cm）の中点にいちばん近いのが裾の裁ち線になるので 20 mm まで
    for mm in [5.0, 10.0, 15.0, 20.0] {
        let specs: Vec<Value> = (0..segs).map(|si| json!([1, si, mm])).collect();
        let r = render_with(&d, json!({ "FrontSkirt": specs }));
        let p = &r["parts"][0];
        let cut = pts(&p["cut"]);
        assert!(!pattern_core::geom::self_intersects(&cut), "{mm}");
        let g = gap(p, 1, 0);
        assert!((g - mm).abs() < 1.0, "side gap {g} want {mm}");
        let mut c = cut.clone();
        c.push(cut[0]);
        let gf = pattern_core::geom::nearest_on(&c, fm).0;
        assert!((gf - mm).abs() < 1.0, "fold gap {gf} want {mm}");
    }
}

#[test]
fn folded_marker_cuts_every_piece() {
    let run = |d: &Value, folded: bool| {
        let r = render_of(d);
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0, "one_way": false, "folded": folded}),
        );
        (r, m)
    };
    let mut drafts: Vec<(String, Value)> = ALL
        .iter()
        .map(|id| (id.to_string(), draft_ok(id)))
        .collect();
    // 輪のパーツ（後ろ身頃を輪で）
    let d = call_json(
        json!({"op": "draft", "garment": "bodice_sleeve_shirt", "values": {"back_fold": 1, "shirt_yoke": 70.0}}),
    );
    assert_eq!(d["ok"], true, "{d}");
    drafts.push(("back_fold".into(), d));
    let mut too_wide = 0;
    for (id, d) in &drafts {
        let (r, m) = run(d, true);
        if m["ok"] != true {
            // 半円のフレア・プリーツスカートの前は 1 枚が二つ折りの幅（74 cm）より広い
            assert!(
                id != "back_fold" && m["reason"].as_str().unwrap().contains("入りません"),
                "{id}: {m}"
            );
            too_wide += 1;
            continue;
        }
        assert_eq!(m["folded"], true);
        assert!((m["usable"].as_f64().unwrap() - 740.0).abs() < 1e-6);
        let flat = run(d, false).1;
        for p in r["parts"].as_array().unwrap() {
            let name = p["name"].as_str().unwrap();
            if name.ends_with("Lining") {
                continue;
            }
            // 広げたときの枚数（輪は全身 1 回 = 1 枚）
            let need = flat["placed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["name"] == name)
                .count();
            let placed: Vec<&Value> = m["placed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["name"] == name)
                .collect();
            let got: usize = placed
                .iter()
                .map(|q| if q["fold"] == true { 1 } else { 2 })
                .sum();
            assert!(
                got >= need && got <= need + 1,
                "{id} {name}: {got} vs {need}"
            );
            let spare = m["spare"].as_array().unwrap().iter().any(|s| s == name);
            assert_eq!(spare, got == need + 1, "{id} {name}");
            for q in &placed {
                if q["fold"] == true {
                    // 輪の線が折り山 y = 0 に付く
                    let on = q["outline"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|v| v[1].as_f64().unwrap().abs() < 1e-6)
                        .count();
                    assert!(on >= 2, "{id} {name}");
                }
            }
        }
        if id == "back_fold" {
            assert!(
                m["placed"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|q| q["fold"] == true)
            );
        }
        // 裏地・芯は二つ折りにしない
        let l = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "fusible": true, "folded": true}),
        );
        if l["ok"] == true {
            assert_eq!(l["folded"], false);
        }
    }
    // パーカーの裾のリブ（85.6 cm）も、地の目が幅の向きの長い帯なので二つ折りには入らない。
    // ジョガーパンツのウエストベルトは脇ではぐ前・後ろの 2 枚なので入る（仮の決め G-14）
    assert!(too_wide <= 3, "{too_wide}");
}

#[test]
fn side_pocket_scales_for_kids() {
    // 脇ポケットの口の脇側の下端（前パンツの脇線の上端）がヒップの線より 1 cm 以上上（B-32）
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "pants")
        .unwrap()
        .clone();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({"side_pocket": 1}),
            json!({"side_pocket": 1, "elastic_waist": 1}),
            json!({"side_pocket": 1, "front_tuck": 20}),
        ] {
            let mut v = row["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
            // 婦人 5 号の細いウエストでも付く（B-33）
            assert_eq!(d["ok"], true, "{} {extra} {d}", row["name"]);
            let f = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "FrontPants")
                .unwrap();
            let side: Vec<&Value> = f["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["role"] == "Stitch")
                .collect();
            let top = side[1]["pts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| q[1].as_f64().unwrap())
                .fold(f64::MIN, f64::max);
            let val = |n: &str| {
                v[n].as_f64().unwrap_or_else(|| {
                    g["fields"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|f| f["name"] == n)
                        .unwrap()["default"]
                        .as_f64()
                        .unwrap()
                })
            };
            let hip_y = val("length") - val("hip_depth");
            assert!(
                top >= hip_y + 10.0,
                "{} {extra} top {top} hip {hip_y}",
                row["name"]
            );
        }
    }
}

#[test]
fn front_fly_fits_every_kids_row() {
    // 子どもの全号で前あきが付き、警告なし。あきの長さは 10〜18 cm（B-34）
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "pants")
        .unwrap()
        .clone();
    for row in g["sizes"].as_array().unwrap() {
        let mut v = row["values"].clone();
        v["front_fly"] = json!(1);
        v["elastic_waist"] = json!(0);
        let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
        assert_eq!(d["ok"], true, "{} {d}", row["name"]);
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{} {}",
            row["name"],
            d["warnings"]
        );
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(
            names.contains(&"FlyFacing") && names.contains(&"FlyShield"),
            "{} {names:?}",
            row["name"]
        );
    }
}

#[test]
fn front_pocket_clears_fly_stitch() {
    // 前あき + 前のパッチポケット: 付け位置の印があればポケットの端はステッチから 10 mm 以上、
    // なければ前あきの注意。大人の号は前あきなしと同じ位置（B-35）
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "pants")
        .unwrap()
        .clone();
    let marks = |d: &Value| -> Vec<Vec<(f64, f64)>> {
        let f = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontPants")
            .unwrap();
        f["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["role"] == "Notch" && p["pts"].as_array().unwrap().len() == 3)
            .map(|p| {
                p["pts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
                    .collect()
            })
            .collect()
    };
    let mut seen = std::collections::BTreeMap::new();
    for extra in [
        json!({}),
        json!({"side_pocket": 1}),
        json!({"seam_pocket": 1}),
    ] {
        for row in g["sizes"].as_array().unwrap() {
            let name = format!(
                "{}{} {extra}",
                row["table"].as_str().unwrap(),
                row["name"].as_str().unwrap()
            );
            let mut v = row["values"].clone();
            v["elastic_waist"] = json!(0);
            v["pocket_width"] = json!(100.0);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let off = call_json(json!({"op": "draft", "garment": "pants", "values": v.clone()}));
            v["front_fly"] = json!(1);
            let d = call_json(json!({"op": "draft", "garment": "pants", "values": v}));
            assert_eq!(d["ok"], true, "{name} {d}");
            let w = d["warnings"].to_string();
            if w.contains("前あきのステッチ") {
                seen.insert(name, "warn");
                continue;
            }
            assert!(d["warnings"].as_array().unwrap().is_empty(), "{name} {w}");
            let (mk, mk0) = (marks(&d), marks(&off));
            assert!(!mk.is_empty(), "{name}");
            if row["table"] != "k" {
                assert_eq!(mk, mk0, "{name}");
            }
            if mk != mk0 {
                seen.insert(name.clone(), "shift");
            }
            // 角の印は端から 3 mm 内側: 端 = いちばん左の印 − 3。前中心（口の高さ）から 45 mm 以上
            let x0 = mk.iter().flatten().map(|q| q.0).fold(f64::MAX, f64::min) - 3.0;
            let top = mk.iter().flatten().map(|q| q.1).fold(f64::MIN, f64::max) + 3.0;
            let r = render_of(&d);
            let f = r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "FrontPants")
                .unwrap();
            let st: Vec<(f64, f64)> = f["stitch"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
                .collect();
            let cf = st
                .windows(2)
                .filter_map(|s| {
                    let ((ax, ay), (bx, by)) = (s[0], s[1]);
                    ((ay - top) * (by - top) <= 0.0 && ay != by)
                        .then(|| ax + (bx - ax) * (top - ay) / (by - ay))
                })
                .fold(f64::MAX, f64::min);
            assert!(x0 - cf >= 45.0 - 0.5, "{name} {}", x0 - cf);
        }
    }
    assert_eq!(seen.get("k100 {}"), Some(&"warn"), "{seen:?}");
    assert_eq!(seen.get("k110 {}"), Some(&"warn"), "{seen:?}");
    assert_eq!(seen.get("k120 {}"), Some(&"shift"), "{seen:?}");
}

#[test]
fn jacket_drafts_every_size_without_warnings() {
    // ジャケット: 既定（J-01〜J-05）で婦人の全号、警告なし。空の値でも既定が当たる
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "jacket")
        .unwrap()
        .clone();
    let defaults: serde_json::Map<String, Value> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_string(),
                f["default"].clone(),
            )
        })
        .collect();
    assert_eq!(defaults["bust_ease"], json!(140.0));
    assert!(!defaults.contains_key("peplum"));
    for row in g["sizes"].as_array().unwrap() {
        let mut v = Value::Object(defaults.clone());
        for (k, x) in row["values"].as_object().unwrap() {
            v[k] = x.clone();
        }
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
        assert_eq!(d["ok"], true, "{} {d}", row["name"]);
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{} {}",
            row["name"],
            d["warnings"]
        );
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        for n in [
            "FrontBodice",
            "BackBodice",
            "Sleeve",
            "BackFacing",
            "FrontFacingLong",
        ] {
            assert!(names.contains(&n), "{} {names:?}", row["name"]);
        }
    }
    let e = call_json(json!({"op": "draft", "garment": "jacket", "values": {}}));
    let b =
        call_json(json!({"op": "draft", "garment": "jacket", "values": Value::Object(defaults)}));
    assert_eq!(e["pieces"], b["pieces"]);
}

#[test]
fn jacket_hip_pockets_fit_every_size() {
    // 腰のポケット 13 × 14 cm（J-06）: 大人の全号で印が 3 本増え、警告なし。右の角の印はダーツの幅だけ脇へ
    let g = jacket_meta().0;
    let front = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontBodice")
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .len()
    };
    for row in g["sizes"].as_array().unwrap() {
        let mut v = row["values"].clone();
        let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        v["pocket_width"] = json!(130.0);
        v["pocket_depth"] = json!(140.0);
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(d["ok"], true, "{} {d}", row["name"]);
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{} {}",
            row["name"],
            d["warnings"]
        );
        assert_eq!(front(&d), front(&off) + 3, "{}", row["name"]);
        assert!(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "Pocket"),
            "{}",
            row["name"]
        );
        v["pocket_depth"] = json!(300.0);
        let deep = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
        assert!(
            deep["warnings"].to_string().contains("深さを"),
            "{} {}",
            row["name"],
            deep["warnings"]
        );
    }
}

/// 子どもの号（S-17〜S-19）を除いた号だけにする。大人の号の検査（大人の大きさの値を当てる）で使う。
/// 子どもの号は `kid_*` の検査で確かめる
fn adult_sizes(mut g: Value) -> Value {
    g["sizes"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r["table"] != "k");
    g
}

fn jacket_meta() -> (Value, serde_json::Map<String, Value>) {
    let m = call_json(json!({"op": "meta"}));
    let g = adult_sizes(
        m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "jacket")
            .unwrap()
            .clone(),
    );
    let defaults = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_string(),
                f["default"].clone(),
            )
        })
        .collect();
    (g, defaults)
}

#[test]
fn jacket_lining_every_size() {
    // ジャケットの裏地（J-07〜J-12）: 全号で 3 枚できて警告なし。表のパーツは裏地なしと同じ
    let (g, defaults) = jacket_meta();
    let lf = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "lining")
        .unwrap();
    assert_eq!(lf["default"], json!(0.0));
    assert_eq!(lf["unit"], "flag");
    assert_eq!(lf["group"], "facing");
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let st = |p: &Piece| -> Vec<Vec<P>> {
        p.paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .map(geom::control_points)
            .collect()
    };
    for row in g["sizes"].as_array().unwrap() {
        let name = &row["name"];
        let mut v = Value::Object(defaults.clone());
        for (k, x) in row["values"].as_object().unwrap() {
            v[k] = x.clone();
        }
        let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        v["lining"] = json!(0.0);
        let zero = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(off, zero, "{name}");
        v["lining"] = json!(1.0);
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(d["ok"], true, "{name} {d}");
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{name} {}",
            d["warnings"]
        );
        // 表のパーツと見返しはそのまま、裏地 3 枚が後ろに足される
        let (a, b) = (
            off["pieces"].as_array().unwrap(),
            d["pieces"].as_array().unwrap(),
        );
        assert_eq!(b.len(), a.len() + 3, "{name}");
        assert_eq!(&b[..a.len()], &a[..], "{name}");
        let names: Vec<&str> = b[a.len()..]
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["FrontJacketLining", "BackJacketLining", "SleeveLining"],
            "{name}"
        );
        let (front, back, sleeve) = (
            find(&d, "FrontBodice"),
            find(&d, "BackBodice"),
            find(&d, "Sleeve"),
        );
        let (fl, bl, sl) = (
            find(&d, "FrontJacketLining"),
            find(&d, "BackJacketLining"),
            find(&d, "SleeveLining"),
        );
        for p in [&fl, &bl, &sl] {
            // ダーツはタックの印（合印）に。地の目とラベルは 1 つずつ
            assert!(p.paths.iter().all(|q| q.role != Role::Dart), "{name}");
            assert_eq!(
                p.paths.iter().filter(|q| q.role == Role::Grain).count(),
                1,
                "{name}"
            );
            assert_eq!(p.labels.len(), 1, "{name}");
        }
        // 前: 見返し幅（6 cm）から脇まで。後ろ: 後ろ中心からきせ 1 cm 外へ
        let min_x = |p: &Piece| st(p).iter().flatten().map(|q| q.0).fold(f64::MAX, f64::min);
        assert!((min_x(&fl) - 60.0).abs() < 1e-6, "{name}");
        assert!((min_x(&back) - min_x(&bl) - 10.0).abs() < 1e-6, "{name}");
        // 後ろ中心の長さ: 表 = 見返し幅 + 裏地 + 縫い代（裏地の裁ち線が表の出来上がりの裾線）
        let (cb, lcb) = (&st(&back)[0], &st(&bl)[0]);
        let len = (cb[1].1 - cb[0].1) - (lcb[1].1 - lcb[0].1);
        assert!((len - 60.0 - 10.0).abs() < 1e-6, "{name} {len}");
        // 脇: 上が 1 cm 上がり、下が縫い代の分だけ短い（長さは同じ）
        for (s, l) in [(&front, &fl), (&back, &bl)] {
            let (a, b) = (&st(s)[4], &st(l)[4]);
            let h = |v: &Vec<P>| v[0].1 - v[v.len() - 1].1;
            assert!((h(a) - h(b)).abs() < 1e-6, "{name}");
            // 袖ぐりの底は脇の点（上げても、底が脇より下へ出ない）
            let arm = l
                .paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .nth(3)
                .unwrap();
            let lo = geom::sample(arm, geom::PER)
                .iter()
                .map(|q| q.1)
                .fold(f64::MAX, f64::min);
            assert!(lo > b[0].1 - 0.5, "{name} {lo} {}", b[0].1);
        }
        // 袖山のいせ（袖山 − 袖ぐり）は表より多くならず、少なくても 8 mm 以内（裏地はいせにくい）
        let ease = |f: &Piece, b: &Piece, s: &Piece| {
            let arm = |p: &Piece| {
                let q = p
                    .paths
                    .iter()
                    .filter(|q| q.role == Role::Stitch)
                    .nth(3)
                    .unwrap();
                geom::length(&geom::sample(q, geom::PER))
            };
            spline_len(s, 7).unwrap() - arm(f) - arm(b)
        };
        let (e0, e1) = (ease(&front, &back, &sleeve), ease(&fl, &bl, &sl));
        eprintln!("{name}: cap ease shell {e0:.1} lining {e1:.1}");
        assert!(e1 < e0 + 0.5 && e1 > e0 - 8.0, "{name} {e0} {e1}");
        // 袖: 袖下が 1.5 cm、袖山が 1 cm 上がり、袖口は縫い代の分だけ上
        let (c0, c1) = (&st(&sleeve)[1], &st(&sl)[1]);
        let dy = st(&sl)[3][0].1 - 10.0 - st(&sleeve)[3][0].1;
        assert!((c1[0].1 - c0[0].1 - dy - 15.0).abs() < 1e-6, "{name}");
        assert!((c1[3].1 - c0[3].1 - dy - 10.0).abs() < 1e-6, "{name}");
        // 裏地の用尺: 3 種類 × 左右 2 枚
        let r = render_of(&d);
        let mk = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false, "lining": true}),
        );
        assert_eq!(mk["ok"], true, "{name} {mk}");
        assert_eq!(mk["placed"].as_array().unwrap().len(), 6, "{name}");
        // 裁ち線の裾 = 出来上がり線の裾 − 縫い代（折り代なし）
        for n in ["BackJacketLining", "SleeveLining"] {
            let part = r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap();
            let low = |k: &str| {
                pts_of(&part[k])
                    .iter()
                    .map(|q| q.1)
                    .fold(f64::MAX, f64::min)
            };
            assert!(
                (low("stitch") - low("cut") - 10.0).abs() < 0.05,
                "{name} {n}"
            );
        }
    }
    // ポケットは裏地の下に置かれ、裏地にポケットの印は写らない
    let with = |pocket: f64| {
        call_json(json!({"op": "draft", "garment": "jacket",
            "values": {"lining": 1.0, "pocket_width": pocket, "pocket_depth": 140.0}}))
    };
    let (a, b) = (with(0.0), with(130.0));
    assert!(
        b["warnings"].as_array().unwrap().is_empty(),
        "{}",
        b["warnings"]
    );
    let lin = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"].as_str().unwrap().ends_with("Lining"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(lin(&a), lin(&b));
    assert_eq!(lin(&a).len(), 3);
}

#[test]
fn jacket_lining_needs_facing_plain_sleeve_and_hem() {
    let draft = |extra: Value| {
        let mut v = json!({"lining": 1.0});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        call_json(json!({"op": "draft", "garment": "jacket", "values": v}))
    };
    for (extra, field) in [
        (json!({"front_extension": 0.0}), "lining"),
        (json!({"facing_width": 0.0}), "lining"),
        (json!({"sleeve_flare": 60.0}), "lining"),
        (json!({"top_hem": 20.0}), "top_hem"),
        (json!({"below_waist": 0.0}), "top_hem"),
        (json!({"puff_sleeve": 1.0}), "lining"),
        (
            json!({"sleeve_hem_allowance": 20.0}),
            "sleeve_hem_allowance",
        ),
    ] {
        let d = draft(extra.clone());
        assert_eq!(d["ok"], false, "{extra}");
        assert_eq!(d["field"], field, "{extra} {d}");
    }
    // ダーツなしでもできる（タックの印がないだけ）。丈や折り代を変えてもできる
    for extra in [
        json!({"dartless": 1.0}),
        json!({"below_waist": 205.0, "top_hem": 30.0}),
        json!({"sleeve_length": 300.0, "cuff_width": 300.0}),
    ] {
        let d = draft(extra.clone());
        assert_eq!(d["ok"], true, "{extra} {d}");
        assert_eq!(render_of(&d)["ok"], true, "{extra}");
    }
    // ほかのアイテムの lining 欄には関係しない（身頃＋袖は lining を読まない）
    let a = call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {}}));
    let b =
        call_json(json!({"op": "draft", "garment": "bodice_sleeve", "values": {"lining": 1.0}}));
    assert_eq!(a, b);
}

#[test]
fn jacket_shoulder_pad_every_size() {
    // 肩パッドの分（J-13）: 前後の肩先だけが厚さの分上がり、袖山は長くなった袖ぐりに合い（袖幅はほぼそのまま）、
    // 見返しと裏地も付いてくる。0 では今までと同じ。ジャケット以外は読まない
    let (g, defaults) = jacket_meta();
    let pf = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "shoulder_pad")
        .unwrap();
    assert_eq!(pf["default"], json!(0.0));
    assert_eq!(pf["unit"], "mm");
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        let has = x["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "shoulder_pad");
        assert_eq!(has, jacket_like(x["id"].as_str().unwrap()), "{}", x["id"]);
    }
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let st = |p: &Piece| -> Vec<Vec<P>> {
        p.paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .map(geom::control_points)
            .collect()
    };
    // 点の数で線を探す（袖ぐりは 4 点、袖山は 7 点のスプライン）
    let curve = |p: &Piece, n: usize| -> f64 {
        let q = p
            .paths
            .iter()
            .find(|q| q.role == Role::Stitch && geom::control_points(q).len() == n)
            .unwrap();
        geom::length(&geom::sample(q, geom::PER))
    };
    for row in g["sizes"].as_array().unwrap() {
        let name = &row["name"];
        let mut v = Value::Object(defaults.clone());
        for (k, x) in row["values"].as_object().unwrap() {
            v[k] = x.clone();
        }
        v["lining"] = json!(1.0);
        v["pocket_width"] = json!(130.0);
        v["pocket_depth"] = json!(140.0);
        let mut none = v.clone();
        none.as_object_mut().unwrap().remove("shoulder_pad");
        let base = call_json(json!({"op": "draft", "garment": "jacket", "values": none}));
        v["shoulder_pad"] = json!(0.0);
        let zero = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(base, zero, "{name}");
        assert_eq!(base["ok"], true, "{name} {base}");
        let ease = v["cap_ease"].as_f64().unwrap();
        for pad in [5.0, 10.0, 20.0] {
            v["shoulder_pad"] = json!(pad);
            let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
            assert_eq!(d["ok"], true, "{name} {pad} {d}");
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{name} {pad} {}",
                d["warnings"]
            );
            for part in ["FrontBodice", "BackBodice"] {
                let (a, b) = (st(&find(&base, part)), st(&find(&d, part)));
                // 肩線（首の横 → 肩先）: 首の横はそのまま、肩先は真上へ厚さの分
                let (s0, s1) = (&a[2], &b[2]);
                assert_eq!(s0[0], s1[0], "{name} {part}");
                let (p0, p1) = (s0.last().unwrap(), s1.last().unwrap());
                assert!((p1.0 - p0.0).abs() < 1e-9, "{name} {part}");
                assert!((p1.1 - p0.1 - pad).abs() < 1e-9, "{name} {part}");
                // 脇・裾・前中心（後ろ中心）は動かない
                for i in [0, 4, 5] {
                    assert_eq!(a[i], b[i], "{name} {part} {i}");
                }
            }
            // 袖山 − 袖ぐり = いせ分（±1 mm）。長くなった袖ぐりに合わせ直してある
            let arm =
                |d: &Value| curve(&find(d, "FrontBodice"), 4) + curve(&find(d, "BackBodice"), 4);
            let cap = curve(&find(&d, "Sleeve"), 7);
            assert!(arm(&d) > arm(&base) + pad, "{name} {pad}");
            assert!(
                (cap - arm(&d) - ease).abs() < 1.0,
                "{name} {pad}: {cap} {}",
                arm(&d)
            );
            assert!(
                (d["fit"]["cap_ease_actual"].as_f64().unwrap() - ease).abs() < 1.0,
                "{name} {pad}"
            );
            // 袖山は厚さの分より高くなり、袖幅（袖口幅の上限で見る）は 5 mm も変わらない
            let f = |d: &Value, k: &str| d["fit"][k].as_f64().unwrap();
            assert!(
                f(&d, "sleeve_cap_height") > f(&base, "sleeve_cap_height") + pad,
                "{name} {pad}"
            );
            assert!(
                (f(&d, "sleeve_cuff_max") - f(&base, "sleeve_cuff_max")).abs() < 5.0,
                "{name} {pad}"
            );
            // 裏地も付いてくる（裏地は下へずらして置くので、高さの差で見る）: 前後の裏地の肩先（袖ぐりの最初の点）は
            // 裾から厚さの分だけ高くなる
            let span = |d: &Value, n: &str| -> f64 {
                let s = st(&find(d, n));
                let low = s.iter().flatten().map(|q| q.1).fold(f64::MAX, f64::min);
                s.iter().find(|c| c.len() == 4).unwrap()[0].1 - low
            };
            for lin in ["FrontJacketLining", "BackJacketLining"] {
                let rise = span(&d, lin) - span(&base, lin);
                assert!((rise - pad).abs() < 1e-6, "{name} {pad} {lin} {rise}");
            }
            // 袖の裏地の袖山は、表の袖山と同じだけ長くなる（±1.5 mm）
            let over =
                |d: &Value| curve(&find(d, "SleeveLining"), 7) - curve(&find(d, "Sleeve"), 7);
            assert!((over(&d) - over(&base)).abs() < 1.5, "{name} {pad}");
        }
    }
    // 範囲の外は欄の名前つきで断る
    for bad in [-1.0, 25.0] {
        let r =
            call_json(json!({"op": "draft", "garment": "jacket", "values": {"shoulder_pad": bad}}));
        assert_eq!(r["ok"], false, "{bad}");
        assert_eq!(r["field"], "shoulder_pad", "{r}");
    }
    // ジャケット以外は読まない
    for id in ["bodice", "bodice_sleeve", "bodice_sleeve_shirt", "dress"] {
        let a = call_json(json!({"op": "draft", "garment": id, "values": {}}));
        let b = call_json(json!({"op": "draft", "garment": id, "values": {"shoulder_pad": 10.0}}));
        assert_eq!(a, b, "{id}");
    }
}

#[test]
fn jacket_fusible_front_and_hems() {
    // ジャケットの接着芯（J-14）: 見返しに加えて、前身頃は全体、後ろ身頃の裾と袖口は折り代 + 1 cm の帯
    let fusn = |r: &Value, n: &str| -> Value {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap_or_else(|| panic!("{n} がありません"))["fusn"]
            .clone()
    };
    let d = draft_with("jacket", json!({"lining": 1.0}));
    let r = render_of(&d);
    for n in [
        "FrontBodice",
        "BackBodice",
        "Sleeve",
        "FrontFacingLong",
        "BackFacing",
    ] {
        assert_eq!(fusn(&r, n), json!([2, true]), "{n}");
    }
    for n in ["FrontJacketLining", "BackJacketLining", "SleeveLining"] {
        assert!(fusn(&r, n).is_null(), "{n}");
    }
    let m = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "one_way": false, "fusible": true}),
    );
    assert_eq!(m["ok"], true, "{m}");
    let placed = m["placed"].as_array().unwrap();
    assert_eq!(placed.len(), 10);
    // 帯: 既定の折り代 40 + 10 = 50 mm の高さ（向きは自由なので、短い方の辺で見る）。前身頃は全体
    let short = |placed: &[Value], n: &str| -> Vec<f64> {
        placed
            .iter()
            .filter(|p| p["name"] == n)
            .map(|p| {
                let o = pts_of(&p["outline"]);
                let ext = |f: fn(&P) -> f64| {
                    let (lo, hi) = o
                        .iter()
                        .map(f)
                        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x), a.1.max(x)));
                    hi - lo
                };
                ext(|q| q.0).min(ext(|q| q.1))
            })
            .collect()
    };
    for n in ["BackBodice", "Sleeve"] {
        let s = short(placed, n);
        assert_eq!(s.len(), 2, "{n}");
        assert!(s.iter().all(|h| (h - 50.0).abs() < 1e-6), "{n} {s:?}");
    }
    assert!(short(placed, "FrontBodice").iter().all(|h| *h > 200.0));
    // 表地の用尺では、後ろ身頃と袖は全体のまま
    let m = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
    );
    assert_eq!(m["ok"], true, "{m}");
    let placed = m["placed"].as_array().unwrap();
    assert!(short(placed, "BackBodice").iter().all(|h| *h > 200.0));
    // 裁つ枚数の行と芯の範囲の行が DXF・PDF に出る
    let dxf = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
    let dxf = dxf["dxf"].as_str().unwrap();
    for t in ["CUT 2 (1 PAIR) / FUSE 2", "FUSE ALL", "FUSE HEM 50 MM"] {
        assert!(dxf.contains(t), "{t}");
    }
    let l = call_json(json!({"op": "pdf_texts", "parts": r["parts"], "counts": true}));
    let texts: Vec<&str> = l["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    for t in [
        "芯: 全体",
        "芯: 裾の端から 5.0 cm",
        "芯: 袖口の端から 5.0 cm",
    ] {
        assert!(texts.contains(&t), "{t} {texts:?}");
    }
    // 折り代が短い（ウエスト丈）・カフスつきの袖口には帯を貼らない
    let r = render_of(&draft_with(
        "jacket",
        json!({"below_waist": 0.0, "cuff_height": 50.0}),
    ));
    assert_eq!(fusn(&r, "FrontBodice"), json!([2, true]));
    assert!(fusn(&r, "BackBodice").is_null());
    assert!(fusn(&r, "Sleeve").is_null());
    // ほかのアイテムの身頃・袖には貼らない
    for id in ["bodice_sleeve", "bodice_sleeve_shirt", "dress"] {
        let r = render_of(&draft_ok(id));
        for n in ["FrontBodice", "BackBodice", "Sleeve"] {
            assert!(fusn(&r, n).is_null(), "{id} {n}");
        }
    }
}

#[test]
fn jacket_back_vent_every_size() {
    // ジャケットの後ろのベンツ（J-16〜J-19）: 全号で警告なし。0 では今と同じ。後ろ身頃と後ろの裏地だけが変わる
    let (g, defaults) = jacket_meta();
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        let has = x["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "back_vent");
        assert_eq!(has, jacket_like(x["id"].as_str().unwrap()), "{}", x["id"]);
    }
    let fields = g["fields"].as_array().unwrap();
    let i = fields
        .iter()
        .position(|f| f["name"] == "back_vent")
        .unwrap();
    assert_eq!(fields[i]["default"], json!(0.0));
    assert_eq!(fields[i]["unit"], "mm");
    assert_eq!(fields[i]["group"], "length");
    assert_eq!(fields[i - 1]["name"], "top_hem");
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let first = |p: &Piece, role: Role| -> Vec<P> {
        geom::control_points(p.paths.iter().find(|q| q.role == role).unwrap())
    };
    let area = |o: &[P]| -> f64 {
        (0..o.len())
            .map(|i| {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let part = |r: &Value, n: &str, key: &str| -> Vec<P> {
        pts_of(
            &r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap()[key],
        )
    };
    let (vent, e, seam) = (180.0, VENT_EXT, 10.0);
    for row in g["sizes"].as_array().unwrap() {
        let name = &row["name"];
        let mut v = Value::Object(defaults.clone());
        for (k, x) in row["values"].as_object().unwrap() {
            v[k] = x.clone();
        }
        v["lining"] = json!(1.0);
        v.as_object_mut().unwrap().remove("back_vent");
        let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        v["back_vent"] = json!(0.0);
        let zero = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(off, zero, "{name}");
        v["back_vent"] = json!(vent);
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(d["ok"], true, "{name} {d}");
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{name} {}",
            d["warnings"]
        );
        assert_eq!(d["fit"], off["fit"], "{name}");
        // パーツの数と名前は同じ。後ろ身頃と後ろの裏地のほかはそのまま
        let (po, pd) = (
            off["pieces"].as_array().unwrap(),
            d["pieces"].as_array().unwrap(),
        );
        assert_eq!(po.len(), pd.len(), "{name}");
        for (a, b) in po.iter().zip(pd) {
            assert_eq!(a["name"], b["name"], "{name}");
            let changed = a != b;
            let want = a["name"] == "BackBodice" || a["name"] == "BackJacketLining";
            assert_eq!(changed, want, "{name} {}", a["name"]);
        }
        // 後ろ身頃: 後ろ中心の線は 裾 → 持ち出しの下 → 上 → ベンツ止まり（45°）→ 衿ぐり
        let (b0, b1) = (find(&off, "BackBodice"), find(&d, "BackBodice"));
        let (c0, c1) = (first(&b0, Role::Stitch), first(&b1, Role::Stitch));
        let (hem, top) = (c0[0], c0[1]);
        assert_eq!(c1.len(), 5, "{name}");
        assert_eq!(c1[0], hem, "{name}");
        assert_eq!(c1[4], top, "{name}");
        assert_eq!(c1[1], (hem.0 - e, hem.1), "{name}");
        assert_eq!(c1[2], (hem.0 - e, hem.1 + vent - e), "{name}");
        assert_eq!(c1[3], (hem.0, hem.1 + vent), "{name}");
        // ベンツ止まりはウエスト（y = 0）より 2 cm 以上下
        assert!(c1[3].1 <= -20.0 + 1e-9, "{name} {}", c1[3].1);
        // 縫い代の元線は同じ形で、裾は折り代の分だけ下
        let (a0, a1) = (
            first(&b0, Role::AllowanceBase),
            first(&b1, Role::AllowanceBase),
        );
        assert_eq!(a1.len(), 5, "{name}");
        assert_eq!(a1[0], a0[0], "{name}");
        assert_eq!(a1[1], (hem.0 - e, a0[0].1), "{name}");
        assert_eq!(a1[2..], c1[2..], "{name}");
        // ほかの線はそのまま。足したのは合印 1 本と折り山 1 本
        assert_eq!(b1.paths.len(), b0.paths.len() + 2, "{name}");
        let fold = geom::control_points(b1.paths.last().unwrap());
        assert_eq!(b1.paths.last().unwrap().role, Role::Dart);
        assert_eq!(fold, vec![c1[3], hem], "{name}");
        // 重なり: 後ろ中心で折った見返し（左後ろ）の端は後ろ中心から持ち出しと同じ幅で、いちばん近いダーツより手前
        let folded_x = 2.0 * hem.0 - c1[1].0;
        let dart_min = b0
            .paths
            .iter()
            .filter(|q| q.role == Role::Dart)
            .flat_map(geom::control_points)
            .filter(|q| q.1 <= c1[3].1 + 10.0)
            .map(|q| q.0)
            .fold(f64::MAX, f64::min);
        assert!(folded_x + 10.0 < dart_min, "{name} {folded_x} {dart_min}");
        // 後ろの裏地: 持ち出しの端まで出る右後ろの形と、左後ろの縫い線（折った見返しの端）
        let l1 = find(&d, "BackJacketLining");
        let lc = first(&l1, Role::Stitch);
        assert_eq!(lc.len(), 5, "{name}");
        let px = hem.0 - JACKET_LINING_PLEAT;
        assert!((lc[0].0 - (hem.0 - e)).abs() < 1e-9, "{name}");
        assert!((lc[1].0 - (hem.0 - e)).abs() < 1e-9, "{name}");
        assert!((lc[2].0 - px).abs() < 1e-9 && (lc[3].0 - px).abs() < 1e-9);
        // 高さ: 裏地の裾の線は表の裾より縫い代の分だけ上なので、裾からの高さは縫い代の分だけ短い
        assert!(
            (lc[1].1 - lc[0].1 - (vent - e - seam)).abs() < 1e-9,
            "{name}"
        );
        assert!((lc[2].1 - lc[0].1 - (vent - seam)).abs() < 1e-9, "{name}");
        let trim: Vec<Vec<P>> = l1
            .paths
            .iter()
            .filter(|q| q.role == Role::Dart)
            .map(geom::control_points)
            .collect();
        assert_eq!(trim.len(), 1, "{name}");
        let t = &trim[0];
        assert_eq!(t[0], lc[2], "{name}");
        assert!((t[1].0 - folded_x).abs() < 1e-9 && (t[1].1 - lc[1].1).abs() < 1e-9);
        assert!((t[2].0 - folded_x).abs() < 1e-9 && (t[2].1 - lc[0].1).abs() < 1e-9);
        // 描画: 裁ち線は持ち出しの分だけ広い（前身頃の裁ち線とは重ならない）
        let (r0, r1) = (render_of(&off), render_of(&d));
        let (cut0, cut1) = (
            part(&r0, "BackBodice", "cut"),
            part(&r1, "BackBodice", "cut"),
        );
        let grow = area(&cut1) - area(&cut0);
        let hem_fold = c0[0].1 - a0[0].1;
        assert!(
            grow > e * (vent - e + hem_fold) && grow < e * (vent + hem_fold + seam) + 1.0,
            "{name} {grow}"
        );
        let min_x = cut1.iter().map(|q| q.0).fold(f64::MAX, f64::min);
        // 描画の座標は小数 4 桁（紳士の号は後ろ中心の x が割り切れない）
        assert!((min_x - (hem.0 - e - seam)).abs() < 1e-3, "{name} {min_x}");
        let front_max = part(&r1, "FrontBodice", "cut")
            .iter()
            .map(|q| q.0)
            .fold(f64::MIN, f64::max);
        assert!(front_max + 20.0 < min_x, "{name} {front_max} {min_x}");
        for n in ["BackBodice", "BackJacketLining"] {
            let fusn = |r: &Value| {
                r["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["name"] == n)
                    .unwrap()["fusn"]
                    .clone()
            };
            assert_eq!(fusn(&r0), fusn(&r1), "{name} {n}");
        }
        // 芯: 裾の帯（高さ 50）と持ち出しの四角（幅 60・高さ 230）を合わせた L 字
        let fus = |r: &Value| -> Vec<f64> {
            let m = call_json(
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "one_way": false, "fusible": true}),
            );
            assert_eq!(m["ok"], true, "{name} {m}");
            let placed = m["placed"].as_array().unwrap();
            assert_eq!(placed.len(), 10, "{name}");
            placed
                .iter()
                .filter(|p| p["name"] == "BackBodice")
                .map(|p| area(&pts_of(&p["outline"])))
                .collect()
        };
        let (f0, f1) = (fus(&r0), fus(&r1));
        assert_eq!((f0.len(), f1.len()), (2, 2), "{name}");
        let (w, h, band) = (
            e + seam + 10.0,
            hem_fold + seam + vent + 10.0,
            hem_fold + seam + 10.0,
        );
        for (x0, x1) in f0.iter().zip(&f1) {
            // 帯は持ち出しの分だけ長くなり、その上に四角（上の角は 45° で欠ける）
            let extra = x1 - x0 - (e * band);
            assert!(
                extra > 0.6 * w * (h - band) && extra < w * (h - band) + 1.0,
                "{name} {extra}"
            );
        }
    }
    // ラベル: 芯の範囲の行
    let d = draft_with("jacket", json!({"back_vent": vent}));
    let r = render_of(&d);
    let l = call_json(json!({"op": "pdf_texts", "parts": r["parts"], "counts": true}));
    let texts: Vec<&str> = l["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    for t in [
        "芯: 裾の端から 5.0 cm",
        "芯: ベンツの持ち出し",
        "裁断 2 枚（左右 1 組）・芯 2 枚",
    ] {
        assert!(texts.contains(&t), "{t} {texts:?}");
    }
    let dxf = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
    assert!(dxf["dxf"].as_str().unwrap().contains("FUSE VENT 60 230 MM"));
    // 裏地なしでもできる。ダーツなし・肩パッドとも合わせられる
    for extra in [
        json!({"back_vent": 100.0}),
        json!({"back_vent": 200.0, "dartless": 1.0, "lining": 1.0}),
        json!({"back_vent": 150.0, "shoulder_pad": 10.0, "lining": 1.0, "top_hem": 30.0}),
        json!({"back_vent": 250.0, "below_waist": 300.0, "top_hem": 10.0, "buttons": 5.0}),
    ] {
        let d = draft_with("jacket", extra.clone());
        assert!(d["warnings"].as_array().unwrap().is_empty(), "{extra}");
        let r = render_of(&d);
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "one_way": false, "fusible": true}),
        );
        assert_eq!(m["ok"], true, "{extra} {m}");
    }
    // 範囲: 10 cm から、ウエストの 2 cm 下まで。ウエスト丈では作れない
    for bad in [
        json!({"back_vent": 90.0}),
        json!({"back_vent": 201.0}),
        json!({"back_vent": -50.0}),
        json!({"back_vent": 150.0, "below_waist": 0.0, "top_hem": 10.0}),
        json!({"back_vent": 100.0, "below_waist": 110.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": bad}));
        assert_eq!(d["ok"], false, "{bad}");
        assert_eq!(d["field"], "back_vent", "{bad} {d}");
    }
    // ほかのアイテムは back_vent を読まない
    for id in ["bodice_sleeve", "bodice_sleeve_shirt", "dress", "tight"] {
        assert_eq!(
            draft_with(id, json!({"back_vent": vent})),
            draft_ok(id),
            "{id}"
        );
    }
}

#[test]
fn clip_out_quadrant_makes_an_l_shape() {
    let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let area = |o: &[P]| -> f64 {
        (0..o.len())
            .map(|i| {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    // どの点から回しても、右上の 6 × 7 を除いた L 字（面積 100 − 42）
    for k in 0..4 {
        let rot: Vec<P> = (0..4).map(|i| sq[(i + k) % 4]).collect();
        let l = clip_out_quadrant(&rot, 4.0, 3.0);
        assert_eq!(l.len(), 6, "{k} {l:?}");
        assert!((area(&l) - 58.0).abs() < 1e-9, "{k} {l:?}");
        let rev: Vec<P> = rot.iter().rev().copied().collect();
        let l = clip_out_quadrant(&rev, 4.0, 3.0);
        assert!((area(&l) - 58.0).abs() < 1e-9, "{k} rev {l:?}");
    }
    // 四半分にかからなければそのまま
    assert_eq!(clip_out_quadrant(&sq, 10.0, 3.0), sq.to_vec());
}

#[test]
fn jacket_men_rows() {
    // 紳士のジャケット（J-20〜J-23）: 婦人 6 号はそのまま、紳士 S〜XXL の 5 号が増える（子どもはなし）。
    // どの号も、既定と完成形（ポケット・裏地・肩パッド・ベンツ）で警告なし、用尺（表地・裏地・芯）も並ぶ
    let (g, defaults) = jacket_meta();
    let rows = g["sizes"].as_array().unwrap();
    let of = |t: &str| -> Vec<&Value> { rows.iter().filter(|r| r["table"] == t).collect() };
    assert_eq!(
        (of("w").len(), of("m").len(), of("k").len()),
        (6, 5, 0),
        "{rows:?}"
    );
    // 婦人の行は今までと同じ項目だけ（ジャケットの既定は欄の既定から）
    for r in of("w") {
        let mut keys: Vec<&String> = r["values"].as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            ["bust", "hip", "shoulder_width", "waist"],
            "{}",
            r["name"]
        );
    }
    let names: Vec<&str> = of("m")
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["S", "M", "L", "XL", "XXL"]);
    let stitch_x = |d: &Value, n: &str, y: f64| -> (f64, f64) {
        // 仕上がり線の制御点のうち、高さ y にある点の x の最小・最大
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap_or_else(|| panic!("{n} がありません"));
        let p = piece_of(p).unwrap();
        let xs: Vec<f64> = p
            .paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .flat_map(geom::control_points)
            .filter(|c| (c.1 - y).abs() < 1e-6)
            .map(|c| c.0)
            .collect();
        assert!(!xs.is_empty(), "{n} y = {y}");
        (
            xs.iter().copied().fold(f64::MAX, f64::min),
            xs.iter().copied().fold(f64::MIN, f64::max),
        )
    };
    let mut last: Option<(f64, f64, f64)> = None;
    for r in of("m") {
        let name = r["name"].as_str().unwrap();
        let rv = r["values"].as_object().unwrap();
        // 行の項目はどれもジャケットの欄にある
        for k in rv.keys() {
            assert!(defaults.contains_key(k), "{name} {k}");
        }
        let num = |k: &str| rv[k].as_f64().unwrap();
        assert_eq!(num("bust_ease"), 160.0, "{name}");
        assert_eq!(num("below_waist"), 280.0, "{name}");
        assert_eq!(num("buttons"), 5.0, "{name}");
        assert_eq!(num("dartless"), 1.0, "{name}");
        // ウエスト（ゆとり込み）は胸（ゆとり込み）より 5.6 cm 小さいだけ、腰は胸以上
        assert_eq!(
            num("waist") + num("waist_ease"),
            num("bust") + 160.0 - 56.0,
            "{name}"
        );
        assert!(
            num("hip") + num("hip_ease") >= num("bust") + 160.0,
            "{name}"
        );
        // 行にない欄（持ち出し・見返し・折り代・いせ）は婦人と同じジャケットの既定
        for k in [
            "front_extension",
            "facing_width",
            "top_hem",
            "cap_ease",
            "sleeve_hem_allowance",
        ] {
            assert!(!rv.contains_key(k), "{name} {k}");
        }
        let with = |extra: Value| -> Value {
            let mut v = Value::Object(defaults.clone());
            for (k, x) in rv.iter().chain(extra.as_object().unwrap().iter()) {
                v[k] = x.clone();
            }
            let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
            assert_eq!(d["ok"], true, "{name} {extra} {d}");
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{name} {extra} {}",
                d["warnings"]
            );
            d
        };
        let d = with(json!({}));
        // 行の値だけ（欄の既定を送らない）でも同じ形
        let bare = call_json(json!({"op": "draft", "garment": "jacket", "values": r["values"]}));
        assert_eq!(bare["pieces"], d["pieces"], "{name}");
        // 形: 脇の上（袖ぐりの下）の高さで、前 + 後ろ = （胸囲 + 16 cm）/ 2。前端は持ち出し 2 cm
        let arm = |n: &str| -> f64 {
            let p = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap();
            let p = piece_of(p).unwrap();
            // 脇線（裾まで下りる線）の始点 = 袖ぐりの下
            p.paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .map(geom::control_points)
                .find(|c| c.len() == 4 && (c[3].1 + 280.0).abs() < 1e-6 && c[1].1 == 0.0)
                .unwrap_or_else(|| panic!("{name} {n}: 脇線がありません"))[0]
                .1
        };
        let (ya, yb) = (arm("FrontBodice"), arm("BackBodice"));
        assert!((ya - yb).abs() < 1e-6, "{name} {ya} {yb}");
        let (f, b) = (
            stitch_x(&d, "FrontBodice", ya),
            stitch_x(&d, "BackBodice", yb),
        );
        let hem_b = stitch_x(&d, "BackBodice", -280.0);
        let half = f.1 + (b.1 - hem_b.0);
        assert!(
            (half - (num("bust") + 160.0) / 2.0).abs() < 0.5,
            "{name} {half}"
        );
        // 後ろ中心の丈 = 背丈 + 28 cm（裾はまっすぐ）、裾の幅は脇の上の幅以上（裾へすぼまらない）
        let cb = stitch_x(&d, "BackBodice", num("back_length"));
        assert!((cb.0 - hem_b.0).abs() < 1e-6, "{name} {cb:?} {hem_b:?}");
        assert!(hem_b.1 - hem_b.0 >= b.1 - hem_b.0 - 1e-6, "{name}");
        // 袖: 袖口の幅と袖丈は行の値、袖口は袖幅より狭い
        let cuff = stitch_x(&d, "Sleeve", 0.0);
        assert!(
            (cuff.1 - cuff.0 - num("cuff_width")).abs() < 1e-6,
            "{name} {cuff:?}"
        );
        assert!(
            num("cuff_width") < d["fit"]["sleeve_cuff_max"].as_f64().unwrap(),
            "{name}"
        );
        assert!(
            (d["fit"]["cap_ease_actual"].as_f64().unwrap() - 25.0).abs() < 0.1,
            "{name}"
        );
        // ダーツなし: 前後の身頃にダーツの線はない。ボタンの印は 5 本
        let front = piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "FrontBodice")
                .unwrap(),
        )
        .unwrap();
        assert!(front.paths.iter().all(|q| q.role != Role::Dart), "{name}");
        let buttons = front
            .paths
            .iter()
            .filter(|q| q.role == Role::Notch)
            .map(geom::control_points)
            .filter(|c| c.len() == 2 && (c[0].0 + 2.0).abs() < 1e-6 && (c[1].0 - 10.0).abs() < 1e-6)
            .count();
        assert_eq!(buttons, 5, "{name}");
        // 号が上がると、胸の半身・袖丈・袖口が大きくなる
        let now = (half, num("sleeve_length"), num("cuff_width"));
        if let Some(prev) = last {
            assert!(
                now.0 > prev.0 && now.1 > prev.1 && now.2 > prev.2,
                "{name} {prev:?} {now:?}"
            );
        }
        last = Some(now);
        // 完成形（腰のポケット・裏地・肩パッド・ベンツ）と、少し大きいポケット、ダーツありに戻しても警告なし
        let full = with(json!({
            "pocket_width": 130.0, "pocket_depth": 140.0, "lining": 1.0,
            "shoulder_pad": 10.0, "back_vent": 180.0,
        }));
        with(json!({"pocket_width": 150.0, "pocket_depth": 160.0}));
        with(json!({"dartless": 0.0, "lining": 1.0}));
        let names: Vec<&str> = full["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        for n in [
            "FrontBodice",
            "BackBodice",
            "Sleeve",
            "BackFacing",
            "FrontFacingLong",
            "Pocket",
            "FrontJacketLining",
            "BackJacketLining",
            "SleeveLining",
        ] {
            assert!(names.contains(&n), "{name} {names:?}");
        }
        // 用尺: 表地・裏地・接着芯とも 150 cm 幅に並ぶ
        let r = call_json(
            json!({"op": "render", "seam": full["seam"], "pieces": full["pieces"], "counts": true}),
        );
        assert_eq!(r["ok"], true, "{name} {r}");
        for (lining, fusible) in [(false, false), (true, false), (false, true)] {
            let mk = call_json(json!({
                "op": "marker", "parts": r["parts"], "fabric_width": 1500.0,
                "one_way": false, "lining": lining, "fusible": fusible,
            }));
            assert_eq!(mk["ok"], true, "{name} {lining} {fusible} {mk}");
        }
    }
}

/// 2 枚袖の確かめ（J-24〜J-27）: `off`（1 枚袖）と `on`（2 枚袖）の製図を比べる。
/// 袖山の長さ・縫い目の長さ・幅・合印・芯の印・ほかのパーツが同じこと。
fn check_two_piece(off: &Value, on: &Value, what: &str) {
    let piece = |d: &Value, n: &str| -> Option<Piece> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .map(|p| piece_of(p).unwrap())
    };
    let roles = |p: &Piece, r: Role| -> Vec<Vec<(f64, f64)>> {
        p.paths
            .iter()
            .filter(|q| q.role == r)
            .map(|q| geom::sample(q, geom::PER))
            .collect()
    };
    let xs = |v: &[(f64, f64)]| {
        (
            v.iter().map(|q| q.0).fold(f64::MAX, f64::min),
            v.iter().map(|q| q.0).fold(f64::MIN, f64::max),
        )
    };
    // ほかのパーツと、いせ・袖幅などの値は 1 枚袖と同じ
    let rest = |d: &Value| -> Vec<Value> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| !p["name"].as_str().unwrap().contains("Sleeve"))
            .cloned()
            .collect()
    };
    assert_eq!(rest(off), rest(on), "{what}");
    let mut fit = (off["fit"].clone(), on["fit"].clone());
    assert_eq!(
        fit.0["match"]["Sleeve"], fit.1["match"]["UpperSleeve"],
        "{what}"
    );
    for f in [&mut fit.0, &mut fit.1] {
        f.as_object_mut().unwrap().remove("match");
    }
    assert_eq!(fit.0, fit.1, "{what}");
    for (one, up, un, hem_up) in [
        ("Sleeve", "UpperSleeve", "UnderSleeve", 0.0),
        (
            "SleeveLining",
            "UpperSleeveLining",
            "UnderSleeveLining",
            1.0,
        ),
    ] {
        let Some(one_p) = piece(off, one) else {
            assert!(
                piece(on, up).is_none() && piece(on, un).is_none(),
                "{what} {one}"
            );
            continue;
        };
        assert!(piece(on, one).is_none(), "{what} {one}");
        let (up_p, un_p) = (piece(on, up).unwrap(), piece(on, un).unwrap());
        let (s1, su, sn) = (
            roles(&one_p, Role::Stitch),
            roles(&up_p, Role::Stitch),
            roles(&un_p, Role::Stitch),
        );
        assert_eq!((s1.len(), su.len(), sn.len()), (4, 4, 5), "{what} {one}");
        // 袖山の長さ（いせ）: 外袖の袖山 + 内袖の上の線 2 本 = 1 枚袖の袖山
        let cap = geom::length(&s1[1]);
        let split = geom::length(&su[1]) + geom::length(&sn[1]) + geom::length(&sn[2]);
        assert!((cap - split).abs() < 0.2, "{what} {one}: {cap} {split}");
        // 縫い目: 前（線 0）・後ろ（外袖は線 2、内袖は線 3）の長さが外袖と内袖で同じ
        let (f, b) = (
            geom::length(&su[0]) - geom::length(&sn[0]),
            geom::length(&su[2]) - geom::length(&sn[3]),
        );
        assert!(f.abs() < 1e-6 && b.abs() < 1e-6, "{what} {one}: {f} {b}");
        // 線がつながり、交わらない（出来上がり線・縫い代の元線）
        for p in [&up_p, &un_p] {
            for r in [Role::Stitch, Role::AllowanceBase] {
                let v = roles(p, r);
                for i in 0..v.len() {
                    let (a, z) = (*v[i].last().unwrap(), v[(i + 1) % v.len()][0]);
                    assert!(
                        (a.0 - z.0).hypot(a.1 - z.1) < 1e-6,
                        "{what} {} {r:?} {i}",
                        p.name
                    );
                }
                assert!(
                    !geom::self_intersects(&geom::contour(p, r, geom::PER)),
                    "{what} {}",
                    p.name
                );
            }
            // 通過点の数はどの号・寸法でも同じ（グレーディングで同じ点どうしを結ぶ）
            let counts: Vec<usize> = p
                .paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .map(|q| geom::control_points(q).len())
                .collect();
            let want: &[usize] = if p.name.starts_with("Upper") {
                &[6, 17, 6, 2]
            } else {
                &[6, 6, 6, 6, 2]
            };
            assert_eq!(counts, want, "{what} {}", p.name);
            // 点の数で探す線（袖ぐり 4 点・袖山 7 点）と取り違えない
            for q in p.paths.iter().filter(|q| q.role == Role::Stitch) {
                if let Curve::Spline { pts } = &q.curve {
                    assert!(!matches!(pts.len(), 4 | 7), "{what} {}", p.name);
                }
            }
        }
        // 幅: 袖口は 外袖 + 内袖 = 1 枚袖（外袖が 4 cm 広い）、袖下の高さでも同じ
        let w = |v: &[(f64, f64)]| {
            let (a, z) = xs(v);
            z - a
        };
        let (c1, cu, cn) = (w(&s1[3]), w(&su[3]), w(&sn[4]));
        assert!((cu + cn - c1).abs() < 1e-6, "{what} {one}: {cu} {cn} {c1}");
        assert!(
            (cu - cn - 80.0).abs() < 1e-6 && cn >= 40.0 - 1e-6,
            "{what} {one}: {cu} {cn}"
        );
        let (fu, bu) = (s1[1][0], *s1[1].last().unwrap());
        let at = |v: &[(f64, f64)], y: f64| -> f64 {
            v.windows(2)
                .find(|w| (w[0].1 - y) * (w[1].1 - y) <= 0.0 && w[0].1 != w[1].1)
                .map(|w| w[0].0 + (w[1].0 - w[0].0) * (y - w[0].1) / (w[1].1 - w[0].1))
                .unwrap_or_else(|| panic!("{what} {one} y = {y}"))
        };
        let hem = s1[3][0].1;
        // 袖口（と下のひじの高さ）ではぴったり、その間は曲線の通り方の分だけ（5 mm 以内）
        for k in [0.0, 0.25, 0.5, 0.75, 0.999] {
            let y = hem + (fu.1 - hem) * k;
            let one_w = at(&s1[2], y) - at(&s1[0], y);
            let two_w = at(&su[2], y) - at(&su[0], y) + at(&sn[3], y) - at(&sn[0], y);
            assert!(
                (one_w - two_w).abs() < if k == 0.0 { 1e-6 } else { 5.0 },
                "{what} {one} {k}: {one_w} {two_w}"
            );
        }
        assert!(
            (bu.0 - fu.0 - w(&su[1]) - (xs(&sn[2]).1 - xs(&sn[1]).0)).abs() < 1e-6,
            "{what}"
        );
        // ひじ: 前後の縫い目が、袖下と袖口を結ぶ線より 1 cm 後ろ（+x）へ出る
        let ye = up_p
            .paths
            .iter()
            .filter(|q| q.role == Role::Notch)
            .map(geom::control_points)
            .find(|c| (c[0].1 - c[1].1).abs() < 1e-9)
            .unwrap()[0]
            .1;
        let elbow = ye - hem + hem_up * off["seam"].as_f64().unwrap();
        let shell = piece(off, "Sleeve").unwrap();
        let ss = roles(&shell, Role::Stitch);
        let len = ss[1][3 * geom::PER].1 - ss[3][0].1;
        let under = ss[1][0].1 - ss[3][0].1;
        let want = (len / 2.0 - 25.0).clamp(0.3 * under, 0.7 * under);
        assert!((elbow - want).abs() < 1e-6, "{what} {one}: {elbow} {want}");
        let one_w = at(&s1[2], ye) - at(&s1[0], ye);
        let two_w = at(&su[2], ye) - at(&su[0], ye) + at(&sn[3], ye) - at(&sn[0], ye);
        assert!(
            (one_w - two_w).abs() < 1e-6,
            "{what} {one}: {one_w} {two_w}"
        );
        for (v, top) in [(&su[0], su[0].last().unwrap().0), (&su[2], su[2][0].0)] {
            let (h, k) = (at(v, hem), (fu.1 - ye) / (fu.1 - hem));
            assert!(
                (at(v, ye) - (top + (h - top) * k) - 10.0).abs() < 1e-6,
                "{what} {one}"
            );
        }
        // 合印: もとの 4 本（頂点・前 1・後ろ 2）+ 内袖の袖下 1 + ひじ（前 1・後ろ 2）× 2 枚
        let notches = |p: &Piece| roles(p, Role::Notch);
        let (n1, nu, nn) = (notches(&one_p), notches(&up_p), notches(&un_p));
        assert_eq!((n1.len(), nu.len() + nn.len()), (4, 11), "{what} {one}");
        // 合印はどれも出来上がり線の 0.2 mm 内から始まり、5 mm
        for (p, ns) in [(&up_p, &nu), (&un_p, &nn)] {
            let c = geom::contour(p, Role::Stitch, geom::PER);
            let mut closed = c.clone();
            closed.push(c[0]);
            for n in ns {
                assert!(geom::nearest_on(&closed, n[0]).0 < 0.3, "{what} {}", p.name);
                assert!((geom::length(n) - 5.0).abs() < 1e-6, "{what} {}", p.name);
            }
        }
        // 袖山の合印は袖下からの道のりが 1 枚袖と同じ（前 = 1 枚袖の前の合印、後ろ = 下の合印）
        let along = |line: &[(f64, f64)], q: (f64, f64)| -> f64 {
            let mut best = (f64::MAX, 0.0);
            let mut s = 0.0;
            for w in line.windows(2) {
                let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
                let t = (((q.0 - w[0].0) * (w[1].0 - w[0].0) + (q.1 - w[0].1) * (w[1].1 - w[0].1))
                    / (l * l).max(1e-12))
                .clamp(0.0, 1.0);
                let d = (w[0].0 + t * (w[1].0 - w[0].0) - q.0)
                    .hypot(w[0].1 + t * (w[1].1 - w[0].1) - q.1);
                if d < best.0 {
                    best = (d, s + t * l);
                }
                s += l;
            }
            best.1
        };
        let rev = |v: &[(f64, f64)]| -> Vec<(f64, f64)> { v.iter().rev().copied().collect() };
        let cap_notch = |ns: &[Vec<(f64, f64)>], line: &[(f64, f64)]| -> Vec<f64> {
            ns.iter()
                .filter(|n| (n[0].1 - n[1].1).abs() > 1e-9 && (n[0].0 - n[1].0).abs() > 1e-9)
                .filter(|n| geom::nearest_on(line, n[0]).0 < 0.3)
                .map(|n| along(line, n[0]))
                .collect()
        };
        let front1 = cap_notch(&n1[1..2], &s1[1]);
        let front2 = cap_notch(&nn, &rev(&sn[1]));
        assert_eq!((front1.len(), front2.len()), (1, 1), "{what} {one}");
        assert!(
            (front1[0] - front2[0]).abs() < 0.3,
            "{what} {one}: {front1:?} {front2:?}"
        );
        let back1 = cap_notch(&n1[2..3], &rev(&s1[1]));
        let back2 = cap_notch(&nn, &sn[2]);
        assert_eq!((back1.len(), back2.len()), (1, 1), "{what} {one}");
        assert!(
            (back1[0] - back2[0]).abs() < 0.3,
            "{what} {one}: {back1:?} {back2:?}"
        );
        // ラベル: 名前を替え、芯の印（袖口の帯）は表の 2 枚に同じものが付く
        let tags = |p: &Piece| -> Vec<String> {
            p.labels.iter().skip(1).map(|l| l.text_en.clone()).collect()
        };
        assert_eq!(tags(&one_p), tags(&up_p), "{what} {one}");
        assert_eq!(tags(&one_p), tags(&un_p), "{what} {one}");
        // 地の目線は縦で、パーツの中
        for p in [&up_p, &un_p] {
            let g = roles(p, Role::Grain);
            assert_eq!(g.len(), 1, "{what} {}", p.name);
            assert!((g[0][0].0 - g[0][1].0).abs() < 1e-9, "{what} {}", p.name);
            let s = roles(p, Role::Stitch);
            let (l, r) = (&s[0], &s[s.len() - 2]);
            // 縫い目より上（袖山の中）へ出る所は、縫い目の上端の高さで見る
            let top = l.last().unwrap().1.min(r[0].1) - 1.0;
            for q in &g[0] {
                let y = q.1.min(top);
                assert!(
                    at(l, y) + 10.0 < q.0 && q.0 < at(r, y) - 10.0,
                    "{what} {}",
                    p.name
                );
            }
        }
    }
}

#[test]
fn jacket_two_piece_sleeve() {
    // ジャケットの 2 枚袖（J-24〜J-27）: 欄は既定 0。婦人・紳士の全号、既定と完成形（ポケット・裏地・肩パッド・ベンツ）で
    // 警告なし。0 のときは欄がないときと同じ。用尺（表地・裏地・芯）は外袖・内袖を 2 枚ずつ並べる
    let (g, defaults) = jacket_meta();
    assert_eq!(defaults["two_piece_sleeve"], 0.0);
    let f = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "two_piece_sleeve")
        .unwrap();
    assert_eq!(
        (f["unit"].as_str(), f["group"].as_str()),
        (Some("flag"), Some("sleeve"))
    );
    let rows = g["sizes"].as_array().unwrap();
    assert_eq!(rows.len(), 11);
    let full = json!({"pocket_width": 130.0, "pocket_depth": 140.0, "lining": 1.0, "shoulder_pad": 10.0, "back_vent": 180.0});
    for r in rows {
        for (vi, extra) in [json!({}), full.clone()].iter().enumerate() {
            let name = format!("{} {vi}", r["label"]);
            let mut v = r["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let base = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
            assert_eq!(base["ok"], true, "{name}");
            v["two_piece_sleeve"] = json!(0.0);
            let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
            assert_eq!(base, off, "{name}");
            v["two_piece_sleeve"] = json!(1.0);
            let on = draft_with("jacket", v);
            assert_eq!(on["warnings"], json!([]), "{name}");
            check_two_piece(&off, &on, &name);
            let rn = call_json(
                json!({"op": "render", "seam": on["seam"], "pieces": on["pieces"], "counts": true}),
            );
            assert_eq!(rn["ok"], true, "{name} {rn}");
            for p in rn["parts"].as_array().unwrap() {
                let n = p["name"].as_str().unwrap();
                if n.contains("Sleeve") {
                    assert!(!geom::self_intersects(&pts(&p["cut"])), "{name} {n}");
                }
            }
            let ro = call_json(
                json!({"op": "render", "seam": off["seam"], "pieces": off["pieces"], "counts": true}),
            );
            for (lining, fusible) in [(false, false), (true, false), (false, true)] {
                if lining && vi == 0 {
                    continue;
                }
                let mk = |r: &Value| {
                    call_json(json!({
                        "op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
                        "one_way": false, "lining": lining, "fusible": fusible,
                    }))
                };
                let (m1, m2) = (mk(&ro), mk(&rn));
                assert_eq!(m2["ok"], true, "{name} {lining} {fusible} {m2}");
                let count = |m: &Value, n: &str| {
                    m["placed"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|q| q["name"] == n)
                        .count()
                };
                let (a, b) = if lining {
                    ("UpperSleeveLining", "UnderSleeveLining")
                } else {
                    ("UpperSleeve", "UnderSleeve")
                };
                assert_eq!(
                    (count(&m2, a), count(&m2, b)),
                    (2, 2),
                    "{name} {lining} {fusible}"
                );
                // ほかのパーツの枚数は 1 枚袖のときと同じ（袖 2 枚 → 外袖 2 + 内袖 2）
                assert_eq!(
                    m2["placed"].as_array().unwrap().len(),
                    m1["placed"].as_array().unwrap().len() + 2,
                    "{name} {lining} {fusible}"
                );
            }
        }
    }
}

#[test]
fn jacket_two_piece_sleeve_limits() {
    // 2 枚袖はふつうの袖だけ。細い袖口は欄の名前つきで断る。袖丈・袖口・折り代・いせ・肩パッドを振っても、
    // できた形は 1 枚袖と同じ袖山の長さ・幅で、縫い目の長さが合う
    for (k, x) in [
        ("sleeve_flare", 40.0),
        ("cuff_height", 50.0),
        ("puff_sleeve", 1.0),
        ("sleeve_elastic", 1.0),
    ] {
        let r = call_json(
            json!({"op": "draft", "garment": "jacket", "values": {"two_piece_sleeve": 1.0, k: x}}),
        );
        assert_eq!(
            (r["ok"].as_bool(), r["field"].as_str()),
            (Some(false), Some("two_piece_sleeve")),
            "{k} {r}"
        );
    }
    let r = call_json(
        json!({"op": "draft", "garment": "jacket", "values": {"two_piece_sleeve": 1.0, "cuff_width": 150.0}}),
    );
    assert_eq!(
        (r["ok"].as_bool(), r["field"].as_str()),
        (Some(false), Some("two_piece_sleeve")),
        "{r}"
    );
    assert!(r["reason"].as_str().unwrap().contains("16.0 cm"), "{r}");
    let (mut ok, mut ng) = (0, 0);
    for bust in [770.0, 830.0, 950.0, 1020.0] {
        for len in [215.0, 260.0, 450.0, 580.0, 700.0] {
            for cuff in [160.0, 200.0, 260.0, 330.0] {
                for (hem, lining) in [(15.0, 0.0), (30.0, 1.0), (60.0, 1.0)] {
                    for (ease, pad) in [(0.0, 0.0), (25.0, 10.0), (30.0, 20.0)] {
                        let v = json!({
                            "bust": bust, "sleeve_length": len, "cuff_width": cuff,
                            "sleeve_hem_allowance": hem, "lining": lining, "cap_ease": ease,
                            "shoulder_pad": pad, "two_piece_sleeve": 0.0,
                        });
                        let what = v.to_string();
                        let off =
                            call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
                        let mut v = v;
                        v["two_piece_sleeve"] = json!(1.0);
                        let on =
                            call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
                        if off["ok"] != true {
                            // 1 枚袖で断られる値は、2 枚袖でも同じ理由で断られる
                            assert_eq!(off, on, "{what}");
                            continue;
                        }
                        if on["ok"] == true {
                            assert_eq!(off["warnings"], on["warnings"], "{what}");
                            check_two_piece(&off, &on, &what);
                            ok += 1;
                        } else {
                            assert_eq!(on["field"], "two_piece_sleeve", "{what} {on}");
                            ng += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(ok > 200 && ng < ok / 4, "{ok} {ng}");
    // ほかのアイテムには効かない（欄がない）
    for id in ["bodice_sleeve", "bodice_sleeve_shirt", "dress"] {
        let a = call_json(json!({"op": "draft", "garment": id, "values": {}}));
        let b =
            call_json(json!({"op": "draft", "garment": id, "values": {"two_piece_sleeve": 1.0}}));
        assert_eq!(a, b, "{id}");
    }
}

/// 袖口のあき（J-28〜J-31）の形を確かめる。`off` は 2 枚袖であきなし、`on` はあきの長さ `len`。
fn check_sleeve_vent(off: &Value, on: &Value, len: f64, what: &str) {
    use pattern_core::twopiece::{VENT_BUTTON_IN, VENT_EXT, vent_buttons};
    let piece = |d: &Value, n: &str| -> Piece {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .map(|p| piece_of(p).unwrap())
            .unwrap_or_else(|| panic!("{what} {n}"))
    };
    let ctl = |p: &Piece, r: Role| -> Vec<Vec<(f64, f64)>> {
        p.paths
            .iter()
            .filter(|q| q.role == r)
            .map(geom::control_points)
            .collect()
    };
    let len_of = |p: &Piece, i: usize| -> f64 {
        let q = p.paths.iter().filter(|q| q.role == Role::Stitch).nth(i);
        geom::length(&geom::sample(q.unwrap(), geom::PER))
    };
    // 外袖・内袖のほかは、あきなしと同じ（袖の裏地もあきのない形のまま）
    let rest = |d: &Value| -> Vec<Value> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] != "UpperSleeve" && p["name"] != "UnderSleeve")
            .cloned()
            .collect()
    };
    assert_eq!(rest(off), rest(on), "{what}");
    assert_eq!(off["fit"], on["fit"], "{what}");
    let n_btn = vent_buttons(len);
    let mut ring0: Option<Vec<(f64, f64)>> = None;
    let mut seams = Vec::new();
    for (name, back) in [("UpperSleeve", 2usize), ("UnderSleeve", 3usize)] {
        let (mut p0, p1) = (piece(off, name), piece(on, name));
        // 内袖は持ち出しの分だけ右に置かれる（外袖はもとの位置）。置き場所をそろえて比べる
        let first = |p: &Piece| ctl(p, Role::Stitch)[0][0].0;
        let moved = first(&p1) - first(&p0);
        assert!(
            if name == "UpperSleeve" {
                moved == 0.0
            } else {
                (0.0..40.0).contains(&moved)
            },
            "{what} {name}: {moved}"
        );
        shift_x(&mut p0, moved);
        let same = |a: &[Vec<(f64, f64)>], b: &[Vec<(f64, f64)>], tol: f64| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(v, w)| {
                    v.len() == w.len()
                        && v.iter()
                            .zip(w)
                            .all(|(q, r)| (q.0 - r.0).hypot(q.1 - r.1) < tol)
                })
        };
        let (s0, s1) = (ctl(&p0, Role::Stitch), ctl(&p1, Role::Stitch));
        // 出来上がり線: 後ろの縫い目のあとに持ち出しの線（4 点）が 1 本増える。前の縫い目と袖山はそのまま
        assert_eq!(s1.len(), s0.len() + 1, "{what} {name}");
        assert!(same(&s1[..back], &s0[..back], 1e-6), "{what} {name}");
        let counts: Vec<usize> = s1.iter().map(Vec::len).collect();
        let want: &[usize] = if name == "UpperSleeve" {
            &[6, 17, 6, 4, 2]
        } else {
            &[6, 6, 6, 6, 4, 2]
        };
        assert_eq!(counts, want, "{what} {name}");
        let (seam, ring, cuff) = (&s1[back], &s1[back + 1], &s1[back + 2]);
        let (t, q1, q2, h) = (ring[0], ring[1], ring[2], ring[3]);
        let hem = cuff[1].1;
        // 袖口の線とあきなしの後ろの縫い目の袖口の点はそのまま。あき止まりは袖口から len の高さで、縫い目の下の端
        assert!(
            same(std::slice::from_ref(cuff), &s0[back + 1..], 1e-6),
            "{what} {name}"
        );
        let h0 = *s0[back].last().unwrap();
        assert!(
            (h.0 - h0.0).hypot(h.1 - h0.1) < 1e-6 && (h.1 - hem).abs() < 1e-9,
            "{what} {name}"
        );
        assert!((t.1 - hem - len).abs() < 1e-6, "{what} {name}: {t:?} {hem}");
        assert_eq!(*seam.last().unwrap(), t, "{what} {name}");
        // ひじから上の通過点はあきなしと同じ（袖口の側の 2 点だけ動く）
        assert!(
            same(&[seam[..4].to_vec()], &[s0[back][..4].to_vec()], 1e-6),
            "{what} {name}"
        );
        // 縫い合わせる長さ: 縫い目（あき止まりまで）+ 折り山 = あきなしの後ろの縫い目（1 mm 以内）
        let fold = (t.0 - h.0).hypot(t.1 - h.1);
        let (l1, l0) = (len_of(&p1, back) + fold, len_of(&p0, back));
        assert!((l1 - l0).abs() < 1.0, "{what} {name}: {l1} {l0}");
        seams.push(len_of(&p1, back));
        // 折り山で折り返すと: 45° の角は縫い目から幅だけ内、下の角は袖口の線の上（幅も同じ）
        let u = ((t.0 - h.0) / fold, (t.1 - h.1) / fold);
        let dist = |q: (f64, f64)| (q.0 - h.0) * u.1 - (q.1 - h.1) * u.0;
        let refl = |q: (f64, f64)| {
            let a = (q.0 - h.0) * u.0 + (q.1 - h.1) * u.1;
            (2.0 * (h.0 + a * u.0) - q.0, 2.0 * (h.1 + a * u.1) - q.1)
        };
        assert!(
            (dist(q1) - VENT_EXT).abs() < 1e-6 && (dist(q2) - VENT_EXT).abs() < 1e-6,
            "{what} {name}: {} {}",
            dist(q1),
            dist(q2)
        );
        let (r1, r2) = (refl(q1), refl(q2));
        assert!((r2.1 - hem).abs() < 1e-6 && r2.0 < h.0, "{what} {name}");
        let along = (q1.0 - t.0) * u.0 + (q1.1 - t.1) * u.1;
        assert!((along + VENT_EXT).abs() < 1e-6, "{what} {name}: {along}");
        let st = geom::contour(&p0, Role::Stitch, geom::PER);
        assert!(
            inside(&st, r1) && inside(&st, (r2.0, r2.1 + 0.5)),
            "{what} {name}"
        );
        // 外袖と内袖の持ち出しは同じ形（平行移動）
        let rel: Vec<(f64, f64)> = ring.iter().map(|q| (q.0 - t.0, q.1 - t.1)).collect();
        match &ring0 {
            None => ring0 = Some(rel),
            Some(r0) => {
                for (a, b) in r0.iter().zip(&rel) {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{what} {name}");
                }
            }
        }
        // 線がつながり、交わらない（出来上がり線・縫い代の元線）。縫い代の元線も持ち出しの形は同じで、折り代の分だけ下へ
        for r in [Role::Stitch, Role::AllowanceBase] {
            let v: Vec<Vec<(f64, f64)>> = p1
                .paths
                .iter()
                .filter(|q| q.role == r)
                .map(|q| geom::sample(q, geom::PER))
                .collect();
            for i in 0..v.len() {
                let (a, z) = (*v[i].last().unwrap(), v[(i + 1) % v.len()][0]);
                assert!(
                    (a.0 - z.0).hypot(a.1 - z.1) < 1e-6,
                    "{what} {name} {r:?} {i}"
                );
            }
            assert!(
                !geom::self_intersects(&geom::contour(&p1, r, geom::PER)),
                "{what} {name} {r:?}"
            );
        }
        let (a0, a1) = (ctl(&p0, Role::AllowanceBase), ctl(&p1, Role::AllowanceBase));
        let ar = a1
            .iter()
            .find(|v| v[0] == t && v.len() >= 4)
            .unwrap_or_else(|| panic!("{what} {name}"));
        assert_eq!(ar[..3], ring[..3], "{what} {name}");
        let low = |v: &[Vec<(f64, f64)>]| v.iter().flatten().map(|q| q.1).fold(f64::MAX, f64::min);
        // 持ち出しの下の角は、袖口の線より 2 × 幅 × 傾き だけ下がる（細い袖口でも 2.5 cm まで）。折り代は同じ深さで平行に付く
        let dip = low(&a0) - low(&a1);
        assert!(
            (0.0..25.0).contains(&dip) && (dip - (hem - q2.1)).abs() < 1e-6,
            "{what} {name}: {dip}"
        );
        let (q3, eb) = (ar[ar.len() - 2], ar[ar.len() - 1]);
        assert!(
            ((q3.0 - q2.0) - (eb.0 - h.0)).abs() < 1e-6
                && ((q3.1 - q2.1) - (eb.1 - h.1)).abs() < 1e-6,
            "{what} {name}"
        );
        // 合印: あき止まり 1 本（+ 外袖は飾りボタンの十字）。折り山の線は 1 本（あき止まり → 袖口）
        let (n0, n1) = (ctl(&p0, Role::Notch), ctl(&p1, Role::Notch));
        let extra = if name == "UpperSleeve" { 2 * n_btn } else { 0 };
        assert_eq!(n1.len(), n0.len() + 1 + extra, "{what} {name}");
        // もとの合印はそのまま（ひじの下の 1 本だけ、縫い目の通り方の分だけ動く。号の値では 0.1 mm、細い袖口でも 2 mm まで）
        assert!(same(&n1[..n0.len()], &n0, 2.0), "{what} {name}");
        let stop = &n1[n0.len()];
        assert!(
            (stop[0].0 - t.0).hypot(stop[0].1 - t.1) < 0.2 && dist(stop[1]) < 0.0,
            "{what} {name}"
        );
        assert!(ctl(&p0, Role::Dart).is_empty(), "{what} {name}");
        assert_eq!(ctl(&p1, Role::Dart), vec![vec![t, h]], "{what} {name}");
        let st1 = geom::contour(&p1, Role::Stitch, geom::PER);
        for c in n1[n0.len() + 1..].chunks(2) {
            // 十字の中心: 折り山から 1.5 cm 内、袖口とあき止まりの間、パーツの中
            let m = ((c[0][0].0 + c[0][1].0) / 2.0, (c[0][0].1 + c[0][1].1) / 2.0);
            let m2 = ((c[1][0].0 + c[1][1].0) / 2.0, (c[1][0].1 + c[1][1].1) / 2.0);
            assert!((m.0 - m2.0).hypot(m.1 - m2.1) < 1e-6, "{what} {name}");
            assert!((dist(m) + VENT_BUTTON_IN).abs() < 1e-6, "{what} {name}");
            assert!(
                m.1 > hem + 30.0 && m.1 < t.1 - 10.0 && inside(&st1, m),
                "{what} {name}"
            );
        }
        // 芯: 袖口の帯をあき止まりの 1 cm 上まで（折り代 + 1 cm + あきの長さ）
        let tag = |p: &Piece| -> Option<f64> {
            fuse_hem_height(p.labels.iter().map(|l| l.text_en.as_str()))
        };
        match (tag(&p0), tag(&p1)) {
            (Some(a), Some(b)) => assert!((b - a - len).abs() < 0.51, "{what} {name}: {a} {b}"),
            (a, b) => assert_eq!(a, b, "{what} {name}"),
        }
        assert_eq!(p0.labels.len(), p1.labels.len(), "{what} {name}");
        // 地の目線はそのまま
        assert!(
            same(&ctl(&p1, Role::Grain), &ctl(&p0, Role::Grain), 1e-6),
            "{what} {name}"
        );
    }
    // 外袖と内袖の後ろの縫い目（あき止まりまで）は同じ長さ
    assert!((seams[0] - seams[1]).abs() < 1e-6, "{what}: {seams:?}");
}

#[test]
fn jacket_sleeve_vent() {
    // ジャケットの袖口のあき（J-28〜J-31）: 欄は 2 枚袖のすぐ下、既定 0。婦人・紳士の全号、既定と完成形で警告なし。
    // 0 のときは欄がないときと同じ。用尺（表地・裏地・芯）も並ぶ
    let (g, defaults) = jacket_meta();
    assert_eq!(defaults["sleeve_vent"], 0.0);
    let fields = g["fields"].as_array().unwrap();
    let i = fields
        .iter()
        .position(|f| f["name"] == "sleeve_vent")
        .unwrap();
    assert_eq!(fields[i - 1]["name"], "two_piece_sleeve");
    assert_eq!(
        (fields[i]["unit"].as_str(), fields[i]["group"].as_str()),
        (Some("mm"), Some("sleeve"))
    );
    let rows = g["sizes"].as_array().unwrap();
    assert_eq!(rows.len(), 11);
    let full = json!({"pocket_width": 130.0, "pocket_depth": 140.0, "lining": 1.0, "shoulder_pad": 10.0, "back_vent": 180.0});
    for r in rows {
        for (vi, extra) in [json!({}), full.clone()].iter().enumerate() {
            let mut v = r["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            v["two_piece_sleeve"] = json!(1.0);
            let base = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
            assert_eq!(base["ok"], true, "{} {vi}", r["label"]);
            v["sleeve_vent"] = json!(0.0);
            let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
            assert_eq!(base, off, "{} {vi}", r["label"]);
            for len in [60.0, 90.0, 120.0] {
                let name = format!("{} {vi} {len}", r["label"]);
                v["sleeve_vent"] = json!(len);
                let on = draft_with("jacket", v.clone());
                assert_eq!(on["warnings"], json!([]), "{name}");
                check_sleeve_vent(&off, &on, len, &name);
                let rn = call_json(
                    json!({"op": "render", "seam": on["seam"], "pieces": on["pieces"], "counts": true}),
                );
                assert_eq!(rn["ok"], true, "{name} {rn}");
                for p in rn["parts"].as_array().unwrap() {
                    let n = p["name"].as_str().unwrap();
                    if n == "UpperSleeve" || n == "UnderSleeve" {
                        assert!(!geom::self_intersects(&pts(&p["cut"])), "{name} {n}");
                        assert_eq!(p["cutn"][0], 2, "{name} {n}");
                        assert_eq!(p["fusn"][0], 2, "{name} {n}");
                    }
                }
                if len != 90.0 {
                    continue;
                }
                for (lining, fusible) in [(false, false), (true, false), (false, true)] {
                    if lining && vi == 0 {
                        continue;
                    }
                    let m = call_json(json!({
                        "op": "marker", "parts": rn["parts"], "fabric_width": 1100.0,
                        "one_way": false, "lining": lining, "fusible": fusible,
                    }));
                    assert_eq!(m["ok"], true, "{name} {lining} {fusible} {m}");
                    let count = |n: &str| {
                        m["placed"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter(|q| q["name"] == n)
                            .count()
                    };
                    let (a, b) = if lining {
                        ("UpperSleeveLining", "UnderSleeveLining")
                    } else {
                        ("UpperSleeve", "UnderSleeve")
                    };
                    assert_eq!((count(a), count(b)), (2, 2), "{name} {lining} {fusible}");
                }
            }
        }
    }
}

#[test]
fn jacket_sleeve_vent_limits() {
    use pattern_core::twopiece::vent_buttons;
    // 飾りボタンの数: 袖口から 3.5 cm、1.8 cm おき、あき止まりの 1.5 cm 下まで、4 個まで
    assert_eq!(
        [0.0, 60.0, 68.0, 86.0, 90.0, 104.0, 120.0].map(vent_buttons),
        [0, 1, 2, 3, 3, 4, 4]
    );
    let draft = |v: Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let refused = |r: &Value, what: &str| {
        assert_eq!(
            (r["ok"].as_bool(), r["field"].as_str()),
            (Some(false), Some("sleeve_vent")),
            "{what} {}",
            r["reason"]
        );
    };
    // 2 枚袖のときだけ
    let r = draft(json!({"sleeve_vent": 90.0}));
    refused(&r, "1 枚袖");
    assert!(r["reason"].as_str().unwrap().contains("2 枚袖"), "{r}");
    // 範囲: 6〜12 cm（ひじの合印の 2 cm 下まで）
    for x in [-10.0, 30.0, 59.0, 121.0, 300.0] {
        let r = draft(json!({"two_piece_sleeve": 1.0, "sleeve_vent": x}));
        refused(&r, &x.to_string());
        assert!(r["reason"].as_str().unwrap().contains("6〜12.0 cm"), "{r}");
    }
    // 短い袖: ひじが低いので上限が下がる（袖が短すぎれば作れない）
    let r = draft(json!({"two_piece_sleeve": 1.0, "sleeve_vent": 111.0, "sleeve_length": 330.0}));
    refused(&r, "短い袖");
    let r = draft(json!({"two_piece_sleeve": 1.0, "sleeve_vent": 60.0, "sleeve_length": 250.0}));
    refused(&r, "とても短い袖");
    assert!(r["reason"].as_str().unwrap().contains("袖が短い"), "{r}");
    // 袖丈・袖口・折り代・いせ・肩パッドを振っても、2 枚袖が作れる値ではあきも作れて形が合う
    let (mut ok, mut ng) = (0, 0);
    for bust in [770.0, 830.0, 950.0, 1020.0] {
        for len in [450.0, 580.0, 700.0] {
            for cuff in [160.0, 200.0, 260.0, 330.0] {
                for (hem, lining) in [(10.0, 0.0), (30.0, 1.0), (60.0, 1.0)] {
                    for (ease, pad) in [(25.0, 10.0)] {
                        for vent in [60.0, 90.0, 120.0] {
                            let mut v = json!({
                                "bust": bust, "sleeve_length": len, "cuff_width": cuff,
                                "sleeve_hem_allowance": hem, "lining": lining, "cap_ease": ease,
                                "shoulder_pad": pad, "two_piece_sleeve": 1.0,
                            });
                            let off = draft(v.clone());
                            v["sleeve_vent"] = json!(vent);
                            let what = v.to_string();
                            let on = draft(v);
                            if off["ok"] != true {
                                assert_eq!(off, on, "{what}");
                                ng += 1;
                                continue;
                            }
                            assert_eq!(on["ok"], true, "{what} {on}");
                            assert_eq!(off["warnings"], on["warnings"], "{what}");
                            check_sleeve_vent(&off, &on, vent, &what);
                            ok += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(ok > 200 && ng < ok, "{ok} {ng}");
    // ほかのアイテムには効かない（欄がない）
    for id in ["bodice_sleeve", "bodice_sleeve_shirt", "dress", "tee"] {
        let a = call_json(json!({"op": "draft", "garment": id, "values": {}}));
        let b = call_json(json!({"op": "draft", "garment": id, "values": {"sleeve_vent": 90.0}}));
        assert_eq!(a, b, "{id}");
    }
}

/// 役割 `role` の `slot` 本目の線の、点 `i` と `i + 1` の間に点を足す（`q` がなければ中点）。
fn insert_point(piece: &mut Piece, role: Role, slot: usize, i: usize, q: Option<P>) {
    let p = piece
        .paths
        .iter_mut()
        .filter(|p| p.role == role)
        .nth(slot)
        .unwrap();
    let c = geom::control_points(p);
    let q = q.unwrap_or(((c[i].0 + c[i + 1].0) / 2.0, (c[i].1 + c[i + 1].1) / 2.0));
    let (Curve::Polyline { pts, .. } | Curve::Spline { pts }) = &mut p.curve;
    pts.insert(
        i + 1,
        Pt {
            x: Expr::mm(q.0),
            y: Expr::mm(q.1),
        },
    );
}

/// 前端線（輪郭の 0 本目）の縦の辺と上の辺に同じ直線上の点を足し（3 → 5 点、形は同じ）、`neck` なら衿ぐり
/// （1 本目）にも曲線の上の点を足す（通過点 3 → 4 個 = 袖ぐりと同じ数）。前身頃と長い前見返しのどちらにも使える。
fn lapel_like(piece: &Piece, neck: bool) -> Piece {
    let mut f = piece.clone();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let o: Vec<&Path> = piece.paths.iter().filter(|p| p.role == role).collect();
        assert_eq!(geom::control_points(o[0]).len(), 3, "{}", piece.name);
        let on = geom::sample(o[1], 8)[4];
        if neck {
            insert_point(&mut f, role, 1, 0, Some(on));
        }
        insert_point(&mut f, role, 0, 1, None);
        insert_point(&mut f, role, 0, 0, None);
    }
    f
}

#[test]
fn jacket_consumers_ignore_front_edge_and_neck_point_counts() {
    // テーラードカラーの下準備（193）: ジャケットの前端・衿ぐりの点の数が変わっても（ラペルで増える）、
    // 前端・衿ぐりを使わない所は同じ答えを返し、袖ぐりを衿ぐりと取り違えない。
    let (_, mut v) = jacket_meta();
    for (k, x) in [
        ("lining", 1.0),
        ("pocket_width", 130.0),
        ("pocket_depth", 140.0),
        ("back_vent", 180.0),
        ("shoulder_pad", 10.0),
    ] {
        v.insert(k.into(), json!(x));
    }
    let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    assert_eq!(d["ok"], true, "{d}");
    let seam = d["seam"].as_f64().unwrap();
    let all: Vec<Piece> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| piece_of(p).unwrap())
        .collect();
    let names = [
        "FrontBodice",
        "BackBodice",
        "Sleeve",
        "FrontFacingLong",
        "BackFacing",
    ];
    let base: Vec<Piece> = names
        .iter()
        .map(|n| all.iter().find(|p| p.name == *n).unwrap().clone())
        .collect();
    let front = &base[0];
    for neck in [false, true] {
        let what = if neck { "edge + neck" } else { "edge" };
        let mut odd = base.clone();
        odd[0] = lapel_like(&base[0], neck);
        odd[3] = lapel_like(&base[3], neck);
        let of = &odd[0];
        // 形は同じ（前端）か、衿ぐりがわずかに違うだけ
        let area = |p: &Piece| geom::signed_area(&geom::contour(p, Role::Stitch, geom::PER));
        assert!((area(front) - area(of)).abs() < if neck { 200.0 } else { 1e-6 });
        if neck {
            // 点の数で探すと 2 本当たって止まる（これまでの探し方）
            assert!(spline_len(of, 4).is_err());
        }
        // 袖ぐりの長さ（袖山の合わせ込みに使う）
        assert_eq!(
            armhole_len(of).unwrap(),
            spline_len(front, 4).unwrap(),
            "{what}"
        );
        // 袖ぐりの合印: 合印を外した身頃と袖に付け直すと、足される線が同じ
        let renotch = |ps: &[Piece]| -> Vec<Vec<Path>> {
            let mut w: Vec<Piece> = ps[..3].to_vec();
            for p in &mut w {
                p.paths.retain(|q| q.role != Role::Notch);
            }
            armhole_notches(&mut w);
            w.iter()
                .map(|p| {
                    p.paths
                        .iter()
                        .filter(|q| q.role == Role::Notch)
                        .cloned()
                        .collect()
                })
                .collect()
        };
        let (na, nb) = (renotch(&base), renotch(&odd));
        assert_eq!(na[0].len(), 1, "{what}");
        assert_eq!(na[1].len(), 2, "{what}");
        assert_eq!(na, nb, "{what}");
        // 裏地 3 枚（前は見返しの内側の線・肩・袖ぐり・脇・裾から作る）
        let la = jacket_linings(&base, -900.0, seam, 0.0).unwrap();
        let lb = jacket_linings(&odd, -900.0, seam, 0.0).unwrap();
        assert_eq!(la.len(), 3);
        assert_eq!(la, lb, "{what}");
        // そのままにした所: 腰のポケットの位置、柄合わせの基準点、芯の印、ボタンの線
        assert!(jacket_pocket_spot(front, 130.0, 140.0, None).is_some());
        assert_eq!(
            jacket_pocket_spot(front, 130.0, 140.0, None),
            jacket_pocket_spot(of, 130.0, 140.0, None),
            "{what}"
        );
        assert!(sleeve_match(&base).is_some());
        assert_eq!(sleeve_match(&base), sleeve_match(&odd), "{what}");
        let tags = |ps: &[Piece]| -> Vec<Vec<Label>> {
            let mut w = ps.to_vec();
            jacket_fuse_tags(&mut w, seam, 180.0, 0.0, 0.0, 0.0);
            w.into_iter().map(|p| p.labels).collect()
        };
        assert_eq!(tags(&base), tags(&odd), "{what}");
        // 描画（縫い代・裁ち線）も通り、前身頃の出来上がり線の長さは同じ（衿ぐりを変えたときは 1 mm 以内）
        let render = |p: &Piece| {
            let r = call_json(json!({"op": "render", "seam": seam, "pieces": [piece_json(p)]}));
            assert_eq!(r["ok"], true, "{what}: {r}");
            r["parts"][0]["curves"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["len"].as_f64().unwrap())
                .collect::<Vec<f64>>()
        };
        let (ra, rb) = (render(front), render(of));
        assert_eq!(ra.len(), rb.len());
        for (i, (a, b)) in ra.iter().zip(&rb).enumerate() {
            let tol = if neck && i == 1 { 1.0 } else { 1e-3 };
            assert!((a - b).abs() < tol, "{what}: curve {i} {a} {b}");
        }
    }
}

/// ジャケットの全号（婦人 6・紳士 5）の値: 欄の既定に号の値を重ねたもの。
fn jacket_rows() -> Vec<(String, Value)> {
    let (g, defaults) = jacket_meta();
    g["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let mut v = Value::Object(defaults.clone());
            for (k, x) in row["values"].as_object().unwrap() {
                v[k] = x.clone();
            }
            (
                format!("{} {}", row["table"].as_str().unwrap(), row["name"]),
                v,
            )
        })
        .collect()
}

#[test]
fn jacket_tailored_collar_every_size() {
    // テーラードカラー（J-32〜J-42）: 欄は既定 0（オフでは今までと同じ）。オンでは婦人・紳士の全号で警告なし、
    // 衿（表衿・裏衿）が増え、前端・衿ぐり・見返し・衿の付け線の長さが合う
    let (g, _) = jacket_meta();
    let fields = g["fields"].as_array().unwrap();
    let at = fields
        .iter()
        .position(|f| f["name"] == "tailored_collar")
        .unwrap();
    assert_eq!(fields[at]["default"], json!(0.0));
    assert_eq!(fields[at]["unit"], "flag");
    assert_eq!(fields[at]["group"], "collar");
    // ボタンの型とラペルの幅（J-43・J-44）がすぐ下、その下が前あき
    assert_eq!(fields[at + 1]["name"], "lapel_buttons");
    assert_eq!(fields[at + 2]["name"], "lapel_width");
    // その下にラペルの型とゴージの高さ（J-47・J-48）
    assert_eq!(fields[at + 3]["name"], "lapel_peaked");
    assert_eq!(fields[at + 4]["name"], "gorge_depth");
    // ダブルの前合わせ（J-55）がその下、前あきはその下
    assert_eq!(fields[at + 5]["name"], "double_breasted");
    assert_eq!(fields[at + 6]["name"], "front_extension");
    // ほかのアイテムには出ない
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        let has = x["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "tailored_collar");
        assert_eq!(has, jacket_like(x["id"].as_str().unwrap()), "{}", x["id"]);
    }
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let rows = jacket_rows();
    assert_eq!(rows.len(), 11);
    for (name, v) in rows {
        let mut v = v;
        let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        v["tailored_collar"] = json!(0.0);
        let zero = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(off, zero, "{name}");
        v["tailored_collar"] = json!(1.0);
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(d["ok"], true, "{name} {d}");
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{name} {}",
            d["warnings"]
        );
        let names = |d: &Value| -> Vec<String> {
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["name"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            names(&d),
            [
                "FrontBodice",
                "BackBodice",
                "Sleeve",
                "TailoredCollar",
                "TailoredUnderCollar",
                "BackFacing",
                "FrontFacingLong"
            ],
            "{name}"
        );
        // 後ろ身頃・袖・後ろ見返しはオフと同じ
        for n in ["BackBodice", "Sleeve", "BackFacing"] {
            assert_eq!(find(&d, n), find(&off, n), "{name} {n}");
        }
        let (front, plain, back) = (
            find(&d, "FrontBodice"),
            find(&off, "FrontBodice"),
            find(&d, "BackBodice"),
        );
        let upper = find(&d, "TailoredCollar");
        let (collar, fac, fac0) = (
            find(&d, "TailoredUnderCollar"),
            find(&d, "FrontFacingLong"),
            find(&off, "FrontFacingLong"),
        );
        // 前身頃: 輪郭の 6 本の並びのまま。前端線の終わり = 衿ぐりの始まり、衿ぐりは 衿の終わり → ゴージの角 → 首の横
        let (o, p) = (
            outline::body_outline(&front, Role::Stitch).unwrap(),
            outline::body_outline(&plain, Role::Stitch).unwrap(),
        );
        assert_eq!(
            front
                .paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .count(),
            6,
            "{name}"
        );
        let (edge, neck) = (geom::control_points(o.center), geom::control_points(o.neck));
        let (edge0, neck0) = (geom::control_points(p.center), geom::control_points(p.neck));
        assert_eq!(neck.len(), 3, "{name}");
        assert_eq!(edge[edge.len() - 1], neck[0], "{name}");
        assert_eq!(neck[2], neck0[2], "{name}: 首の横は動かない");
        assert_eq!(edge[0], edge0[0], "{name}: 前端の裾は動かない");
        for (a, b) in [
            (o.shoulder, p.shoulder),
            (o.armhole, p.armhole),
            (o.side, p.side),
            (o.hem, p.hem),
        ] {
            assert_eq!(a, b, "{name}");
        }
        // 折り返り止まり: 前端の上、胸の線の高さ。1 個目のボタンはその 1.5 cm 下で、ボタンの間は 4〜15 cm
        let brk = edge[1];
        let bust_y = v["back_length"].as_f64().unwrap() - v["bust"].as_f64().unwrap() / 4.0;
        assert!(
            (brk.0 - edge[0].0).abs() < 1e-9 && (brk.1 - bust_y).abs() < 1e-6,
            "{name}"
        );
        let buttons = |f: &Piece| -> Vec<f64> {
            let mut ys: Vec<f64> = f
                .paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .map(geom::control_points)
                .filter(|c| {
                    c.len() == 2 && (c[0].0 + 2.0).abs() < 1e-6 && (c[1].0 - 10.0).abs() < 1e-6
                })
                .map(|c| c[0].1)
                .collect();
            ys.sort_by(|a, b| b.total_cmp(a));
            ys
        };
        let (ys, ys0) = (buttons(&front), buttons(&plain));
        assert_eq!(ys.len(), ys0.len(), "{name}");
        assert!((ys[0] - (brk.1 - 15.0)).abs() < 1e-6, "{name}");
        assert!(
            (ys[ys.len() - 1] - ys0[ys0.len() - 1]).abs() < 1e-9,
            "{name}"
        );
        for w in ys.windows(2) {
            assert!(
                (40.0..=JACKET_BUTTON_GAP).contains(&(w[0] - w[1])),
                "{name} {ys:?}"
            );
        }
        // 折り返り線: 折り返り止まりからゴージ線の上の点へ。身頃と見返しの両方に描く
        let roll = |f: &Piece| -> Vec<P> {
            f.paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .map(geom::control_points)
                .find(|c| c.len() == 2 && dist(c[0], c[1]) > 100.0)
                .unwrap_or_else(|| panic!("{name}: 折り返り線がありません"))
        };
        let r = roll(&front);
        assert_eq!(r[0], brk, "{name}");
        let peak = edge[edge.len() - 2];
        let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        assert!(cross(peak, neck[1], r[1]).abs() < 1e-6, "{name}");
        assert!(
            (cross(r[0], r[1], peak).abs() / dist(r[0], r[1]) - lapel::LAPEL_WIDTH).abs() < 1e-6,
            "{name}"
        );
        // 衿の付け線と衿ぐり: 衿の終わり → ゴージの角 → 首の横 → 後ろ中心 が 1 mm 以内（辺ごとにも）
        let bn = geom::length(&geom::sample(
            outline::body_outline(&back, Role::Stitch).unwrap().neck,
            200,
        ));
        // 裏衿（身頃に付ける）も表衿（見返しに付ける）も同じ付け線
        let neckline = bn + geom::length(&neck);
        for c in [&collar, &upper] {
            let (cb, sg, gn) = lapel::collar_attach_lengths(c).unwrap();
            assert!((cb - bn).abs() < 1.0, "{name}: 後ろ {cb} {bn}");
            assert!((sg - dist(neck[2], neck[1])).abs() < 1e-6, "{name}");
            assert!((gn - dist(neck[1], neck[0])).abs() < 1e-6, "{name}");
            assert!((cb + sg + gn - neckline).abs() < 1.0, "{name}");
        }
        // 返りの分（J-38）: 表衿の外回りは裏衿の外回りから 3 mm（±0.15）外。後ろ中心の幅も 3 mm 広い
        let org = |c: &Piece| {
            let st: Vec<&Path> = c.paths.iter().filter(|q| q.role == Role::Stitch).collect();
            let v = geom::control_points(st[0]);
            (v[1], dist(v[0], v[1]))
        };
        let ((ou, wu), (on, wn)) = (org(&upper), org(&collar));
        assert!((wn - lapel::STAND - lapel::FALL).abs() < 1e-9, "{name}");
        assert!((wu - wn - lapel::TURN_COLLAR).abs() < 1e-9, "{name}");
        let under_outer: Vec<P> = lapel::collar_outer(&collar)
            .unwrap()
            .iter()
            .map(|q| (q.0 - on.0, q.1 - on.1))
            .collect();
        for q in lapel::collar_outer(&upper).unwrap() {
            let off = geom::nearest_on(&under_outer, (q.0 - ou.0, q.1 - ou.1)).0;
            assert!((off - lapel::TURN_COLLAR).abs() < 0.15, "{name}: {off}");
        }
        // 裏衿は後ろ中心ではぐ半身でバイアス（地の目線 45°）、表衿は輪（地の目線は輪に平行）
        let grain_deg = |c: &Piece| {
            let g = c.paths.iter().find(|q| q.role == Role::Grain).unwrap();
            let v = geom::control_points(g);
            (v[1].1 - v[0].1).atan2(v[1].0 - v[0].0).to_degrees()
        };
        assert!((grain_deg(&collar) - 45.0).abs() < 1e-6, "{name}");
        assert!((grain_deg(&upper) - 90.0).abs() < 1e-6, "{name}");
        assert_eq!(collar.labels[0].text_ja, "裏衿（バイアス）", "{name}");
        assert_eq!(upper.labels[0].text_ja, "表衿（わ）", "{name}");
        assert!(d["fit"].get("collar_residual").is_none());
        // 前見返し: 前端線（ラペルの外回り・刻みまで）と衿ぐり（ゴージ線）は身頃と同じ点。内側・縦線・裾はオフと同じ
        let (fo, fo0) = (
            outline::long_facing_outline(&fac, Role::Stitch).unwrap(),
            outline::long_facing_outline(&fac0, Role::Stitch).unwrap(),
        );
        let dy = geom::control_points(fo.shoulder)[0].1 - neck[2].1;
        let moved = |v: &[P]| -> Vec<P> { v.iter().map(|q| (q.0, q.1 + dy)).collect() };
        let same = |a: &[P], b: &[P]| {
            a.len() == b.len() && a.iter().zip(b).all(|(p, q)| dist(*p, *q) < 1e-6)
        };
        // 前端線: 裾・折り返り止まり・衿の終わりは身頃と同じ点。ラペルの外回りは返りの分（J-40）0 → 2 mm 外
        let (be, fe) = (moved(&edge), geom::control_points(fo.edge));
        let n = be.len();
        assert_eq!(fe.len(), n, "{name}");
        for i in [0, 1, n - 1] {
            assert!(dist(be[i], fe[i]) < 1e-6, "{name} {i}");
        }
        let mut along = 0.0;
        for i in 2..n - 1 {
            along += dist(be[i], be[i - 1]);
            let off = geom::nearest_on(&be[1..n - 1], fe[i]).0;
            assert!(
                off <= lapel::TURN_LAPEL + 0.02 && fe[i].0 < be[i].0,
                "{name} {i}: {off}"
            );
            if along >= lapel::TURN_RAMP {
                assert!((off - lapel::TURN_LAPEL).abs() < 0.02, "{name} {i}: {off}");
            }
        }
        assert!(
            cross(be[n - 1], be[n - 2], fe[n - 2]).abs() < 1e-6,
            "{name}"
        );
        assert!(
            same(&moved(&neck), &geom::control_points(fo.neck)),
            "{name}"
        );
        assert!(matches!(fo.neck.curve, Curve::Polyline { .. }), "{name}");
        assert_eq!(fo.shoulder, fo0.shoulder, "{name}");
        assert_eq!(fo.drop, fo0.drop, "{name}");
        assert_eq!(fo.hem, fo0.hem, "{name}");
        let fr = roll(&fac);
        assert!(same(&moved(&r), &fr), "{name}");
        // 見返しの内側の線は衿ぐり（ゴージ線）から 0.7 × 見返し幅 以上離れる
        let fw = v["facing_width"].as_f64().unwrap();
        let fneck = geom::control_points(fo.neck);
        for q in geom::sample(fo.inner, 24) {
            assert!(geom::nearest_on(&fneck, q).0 > 0.7 * fw - 1e-6, "{name}");
        }
        // 描画: 輪郭は交わらず、縫い代も付く。裁断は衿 2 枚（表衿・裏衿）、芯も 2 枚。用尺も並ぶ
        let rd = call_json(
            json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
        );
        assert_eq!(rd["ok"], true, "{name} {rd}");
        let parts = rd["parts"].as_array().unwrap();
        let part = |n: &str| parts.iter().find(|p| p["name"] == n).unwrap();
        assert_eq!(
            part("TailoredCollar")["cutn"],
            json!([1, false, true]),
            "{name}"
        );
        assert_eq!(part("TailoredCollar")["fusn"], json!([2, true]), "{name}");
        assert_eq!(
            part("TailoredUnderCollar")["cutn"],
            json!([2, true, false]),
            "{name}"
        );
        assert_eq!(
            part("TailoredUnderCollar")["fusn"],
            json!([2, true]),
            "{name}"
        );
        // 表衿の輪の辺（後ろ中心）は縫い代なし、裏衿の後ろ中心は縫い代あり
        let left = |n: &str, k: &str| {
            pts_of(&part(n)[k])
                .iter()
                .map(|q| q.0)
                .fold(f64::MAX, f64::min)
        };
        let seam = d["seam"].as_f64().unwrap();
        assert!((left("TailoredCollar", "cut") - left("TailoredCollar", "stitch")).abs() < 1e-6);
        assert!(
            (left("TailoredUnderCollar", "stitch") - left("TailoredUnderCollar", "cut") - seam)
                .abs()
                < 1e-6,
            "{name}"
        );
        assert_eq!(part("FrontBodice")["fusn"][0], json!(2), "{name}");
        assert_eq!(part("FrontFacingLong")["fusn"][0], json!(2), "{name}");
        for p in [&front, &fac, &collar, &upper] {
            let ring = geom::contour(p, Role::Stitch, geom::PER);
            assert!(!geom::self_intersects(&ring), "{name} {}", p.name);
        }
        // 並べる: 表衿は輪で開いた全身 1 枚（二つ折りでは折り山に半身）、裏衿は 45° 回して左右の対。芯は表衿・裏衿とも半身 2 枚
        for (fus, folded) in [(false, false), (true, false), (false, true)] {
            let mk = call_json(
                json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": false, "fusible": fus, "folded": folded}),
            );
            assert_eq!(mk["ok"], true, "{name} {fus} {folded}: {}", mk["reason"]);
            let placed = mk["placed"].as_array().unwrap();
            let of =
                |n: &str| -> Vec<&Value> { placed.iter().filter(|p| p["name"] == n).collect() };
            let (pu, pn) = (of("TailoredCollar"), of("TailoredUnderCollar"));
            assert_eq!(pu.len(), if fus { 2 } else { 1 }, "{name} {fus} {folded}");
            assert_eq!(
                pn.len(),
                if folded { 1 } else { 2 },
                "{name} {fus} {folded}"
            );
            if !folded {
                assert!(pn[0]["mirrored"] != pn[1]["mirrored"], "{name}");
            }
            assert_eq!(pu[0]["fold"], json!(folded), "{name}");
            // 裏衿は 45° 回る: 並べた外形の縦横は、型紙の外形の縦横と違う
            let ext = |v: &[P]| {
                let (lo, hi) =
                    v.iter()
                        .fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |a, q| {
                            (
                                (a.0.0.min(q.0), a.0.1.min(q.1)),
                                (a.1.0.max(q.0), a.1.1.max(q.1)),
                            )
                        });
                (hi.0 - lo.0, hi.1 - lo.1)
            };
            let (a, b) = (
                ext(&pts_of(&pn[0]["outline"])),
                ext(&pts_of(&part("TailoredUnderCollar")["cut"])),
            );
            assert!(
                (a.0 - b.0).abs() > 5.0 && (a.0 - b.1).abs() > 5.0,
                "{name} {a:?} {b:?}"
            );
        }
    }
}

#[test]
fn jacket_tailored_collar_with_lining_and_options() {
    // テーラードカラーと、裏地・2 枚袖・袖口のあき・ベンツ・肩パッド・ポケットの組み合わせ: 全号で警告なし。
    // 裏地・袖・後ろ身頃・ポケットはテーラードカラーなしと同じ形。前の裏地と見返しの縫い合わせる辺の長さも同じ
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    for (name, v) in jacket_rows() {
        let mut v = v;
        for (k, x) in [
            ("lining", 1.0),
            ("pocket_width", 130.0),
            ("pocket_depth", 140.0),
            ("back_vent", 180.0),
            ("shoulder_pad", 10.0),
            ("two_piece_sleeve", 1.0),
            ("sleeve_vent", 90.0),
        ] {
            v[k] = json!(x);
        }
        let off = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        v["tailored_collar"] = json!(1.0);
        let d = call_json(json!({"op": "draft", "garment": "jacket", "values": v.clone()}));
        assert_eq!(d["ok"], true, "{name} {d}");
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{name} {}",
            d["warnings"]
        );
        let (a, b) = (
            off["pieces"].as_array().unwrap(),
            d["pieces"].as_array().unwrap(),
        );
        assert_eq!(b.len(), a.len() + 2, "{name}");
        for p in a {
            let n = p["name"].as_str().unwrap();
            // 前の裏地は見返しの内側の線から作るので、見返しと一緒に変わる（下で長さを確かめる）
            if n == "FrontBodice" || n == "FrontFacingLong" || n == "FrontJacketLining" {
                continue;
            }
            // 衿が右に入った分だけ、あとから置くパーツ（見返し・裏地）は下へずれるので、形（線の長さ）で比べる
            let (pa, pb) = (find(&off, n), find(&d, n));
            assert_eq!(pa.paths.len(), pb.paths.len(), "{name} {n}");
            for (qa, qb) in pa.paths.iter().zip(&pb.paths) {
                let (la, lb) = (
                    geom::length(&geom::sample(qa, 24)),
                    geom::length(&geom::sample(qb, 24)),
                );
                assert!((la - lb).abs() < 1e-6, "{name} {n}: {la} {lb}");
            }
        }
        // 前の裏地と前見返し: 縫い合わせる辺（内側の曲線 + 縦線）の長さが同じ
        let (fl, fac) = (find(&d, "FrontJacketLining"), find(&d, "FrontFacingLong"));
        let fo = outline::long_facing_outline(&fac, Role::Stitch).unwrap();
        let seam = d["seam"].as_f64().unwrap();
        let st: Vec<&Path> = fl.paths.iter().filter(|q| q.role == Role::Stitch).collect();
        let len = |q: &Path| geom::length(&geom::sample(q, 24));
        assert!((len(st[1]) - len(fo.inner)).abs() < 1e-6, "{name}");
        // 裏地の縦線は裾の縫い代の分だけ短い（見返しは裾まで）
        assert!(
            (len(st[0]) + seam - len(fo.drop)).abs() < 1e-6,
            "{name}: {} {}",
            len(st[0]),
            len(fo.drop)
        );
        // 腰のポケットの印と芯の印はテーラードカラーなしと同じ
        let (fa, fb) = (find(&off, "FrontBodice"), find(&d, "FrontBodice"));
        assert_eq!(
            jacket_pocket_spot(&fa, 130.0, 140.0, None),
            jacket_pocket_spot(&fb, 130.0, 140.0, None),
            "{name}"
        );
        assert!(
            fb.labels.iter().any(|l| l.text_en == FUSE_ALL_TAG),
            "{name}"
        );
        assert_eq!(fb.labels[0], fa.labels[0], "{name}");
        let rd = call_json(
            json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
        );
        assert_eq!(rd["ok"], true, "{name} {rd}");
        for (lining, fus) in [(false, false), (true, false), (false, true)] {
            let mk = call_json(
                json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": lining, "fusible": fus}),
            );
            assert_eq!(mk["ok"], true, "{name} {lining} {fus}: {}", mk["reason"]);
        }
    }
}

#[test]
fn jacket_tailored_button_style_and_lapel_width() {
    // ボタンの型・ラペルの幅（J-43〜J-45）: 既定（型 0・幅 7.5 cm）は欄を送らないときと同じ、オフでは欄を変えても同じ。
    // 婦人・紳士の全号 × 型 0〜3 × 幅 5.5〜9.5 cm で警告なし、衿の付け線と衿ぐりは 1 mm 以内、見返しの前端は身頃と同じ点
    let (g, _) = jacket_meta();
    let fields = g["fields"].as_array().unwrap();
    let field = |n: &str| fields.iter().find(|f| f["name"] == n).unwrap();
    let (fb, fw) = (field("lapel_buttons"), field("lapel_width"));
    assert_eq!(
        (&fb["default"], &fb["unit"], &fb["group"]),
        (&json!(0.0), &json!("pieces"), &json!("collar"))
    );
    assert_eq!(
        (&fw["default"], &fw["unit"], &fw["group"]),
        (&json!(lapel::LAPEL_WIDTH), &json!("mm"), &json!("collar"))
    );
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        for n in ["lapel_buttons", "lapel_width"] {
            let has = x["fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["name"] == n);
            assert_eq!(
                has,
                jacket_like(x["id"].as_str().unwrap()),
                "{} {n}",
                x["id"]
            );
        }
    }
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let buttons = |f: &Piece| -> Vec<f64> {
        f.paths
            .iter()
            .filter(|q| q.role == Role::Notch)
            .map(geom::control_points)
            .filter(|c| c.len() == 2 && (c[0].0 + 2.0).abs() < 1e-6 && (c[1].0 - 10.0).abs() < 1e-6)
            .map(|c| c[0].1)
            .collect()
    };
    let full = [
        ("lining", 1.0),
        ("pocket_width", 130.0),
        ("pocket_depth", 140.0),
        ("back_vent", 180.0),
        ("shoulder_pad", 10.0),
        ("two_piece_sleeve", 1.0),
        ("sleeve_vent", 90.0),
    ];
    for (name, row) in jacket_rows() {
        // オフ: 欄を変えても同じ
        let mut v = row.clone();
        v["tailored_collar"] = json!(0.0);
        let off = draft(&v);
        v["lapel_buttons"] = json!(2.0);
        v["lapel_width"] = json!(999.0);
        assert_eq!(draft(&v), off, "{name}");
        // オン: 既定の値を送っても、欄を送らなくても同じ
        let mut v = row.clone();
        v["tailored_collar"] = json!(1.0);
        let base = draft(&v);
        let o = v.as_object_mut().unwrap();
        o.remove("lapel_buttons");
        o.remove("lapel_width");
        assert_eq!(draft(&v), base, "{name}");
        let plain_buttons = buttons(&find(&base, "FrontBodice"));
        for style in 0..=lapel::STYLE_BUTTONS_MAX {
            for width in [55.0, 65.0, 75.0, 85.0, 95.0] {
                for opts in [false, true] {
                    let mut v = row.clone();
                    v["tailored_collar"] = json!(1.0);
                    v["lapel_buttons"] = json!(style as f64);
                    v["lapel_width"] = json!(width);
                    if opts {
                        for (k, x) in full {
                            v[k] = json!(x);
                        }
                    }
                    let tag = format!("{name} 型 {style} 幅 {width} {opts}");
                    let d = draft(&v);
                    assert_eq!(d["ok"], true, "{tag} {d}");
                    assert!(
                        d["warnings"].as_array().unwrap().is_empty(),
                        "{tag} {}",
                        d["warnings"]
                    );
                    let (front, back, fac) = (
                        find(&d, "FrontBodice"),
                        find(&d, "BackBodice"),
                        find(&d, "FrontFacingLong"),
                    );
                    let o = outline::body_outline(&front, Role::Stitch).unwrap();
                    let (edge, neck) =
                        (geom::control_points(o.center), geom::control_points(o.neck));
                    let brk = edge[1];
                    // ボタン: 型 0 は今までどおり（「ボタンの数」）、型 1〜3 はその数をウエストをまん中に 10 cm おき
                    let ys = buttons(&front);
                    let waist = edge[0].1 + v["below_waist"].as_f64().unwrap();
                    if style == 0 {
                        assert_eq!(ys, plain_buttons, "{tag}");
                    } else {
                        assert_eq!(ys.len(), style, "{tag}");
                        for w in ys.windows(2) {
                            assert!((w[0] - w[1] - lapel::BUTTON_PITCH).abs() < 1e-9, "{tag}");
                        }
                        let mid = (ys[0] + ys[ys.len() - 1]) / 2.0;
                        assert!((mid - waist).abs() < 1e-9, "{tag}");
                        assert!(
                            ys[ys.len() - 1] >= edge[0].1 + lapel::BUTTON_ABOVE_HEM,
                            "{tag}"
                        );
                        // 「ボタンの数」は使わない
                        let mut v8 = v.clone();
                        v8["buttons"] = json!(8.0);
                        assert_eq!(draft(&v8), d, "{tag}");
                    }
                    assert!(
                        (brk.0 - edge[0].0).abs() < 1e-9
                            && (brk.1 - ys[0] - lapel::BREAK_ABOVE_BUTTON).abs() < 1e-6,
                        "{tag}"
                    );
                    // 折り返り線とラペルの幅
                    let r = front
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Notch)
                        .map(geom::control_points)
                        .find(|c| c.len() == 2 && dist(c[0], c[1]) > 100.0)
                        .unwrap_or_else(|| panic!("{tag}: 折り返り線がありません"));
                    assert_eq!(r[0], brk, "{tag}");
                    let peak = edge[edge.len() - 2];
                    let cross =
                        |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                    assert!(
                        (cross(r[0], r[1], peak).abs() / dist(r[0], r[1]) - width).abs() < 1e-6,
                        "{tag}"
                    );
                    // 衿の付け線と衿ぐり: 1 mm 以内（表衿・裏衿とも、辺ごとにも）
                    let bn = geom::length(&geom::sample(
                        outline::body_outline(&back, Role::Stitch).unwrap().neck,
                        200,
                    ));
                    let neckline = bn + geom::length(&neck);
                    for c in ["TailoredCollar", "TailoredUnderCollar"] {
                        let (cb, sg, gn) = lapel::collar_attach_lengths(&find(&d, c)).unwrap();
                        assert!((cb - bn).abs() < 1.0, "{tag}: 後ろ {cb} {bn}");
                        assert!((sg - dist(neck[2], neck[1])).abs() < 1e-6, "{tag}");
                        assert!((gn - dist(neck[1], neck[0])).abs() < 1e-6, "{tag}");
                        assert!((cb + sg + gn - neckline).abs() < 1.0, "{tag}");
                    }
                    // 見返し: 裾・折り返り止まり・衿の終わり・衿ぐりは身頃と同じ点、ラペルの外回りは返りの分 2 mm まで外
                    let fo = outline::long_facing_outline(&fac, Role::Stitch).unwrap();
                    let dy = geom::control_points(fo.shoulder)[0].1 - neck[2].1;
                    let moved = |v: &[P]| -> Vec<P> { v.iter().map(|q| (q.0, q.1 + dy)).collect() };
                    let (be, fe) = (moved(&edge), geom::control_points(fo.edge));
                    let n = be.len();
                    assert_eq!(fe.len(), n, "{tag}");
                    for i in [0, 1, n - 1] {
                        assert!(dist(be[i], fe[i]) < 1e-6, "{tag} {i}");
                    }
                    for (i, q) in fe.iter().enumerate().take(n - 1).skip(2) {
                        let off = geom::nearest_on(&be[1..n - 1], *q).0;
                        // ラペルの先はゴージ線の向きに延ばすので、外回りから測ると少し長い（幅が広いほど。2 割まで）
                        let lim = if i == n - 2 { 1.2 } else { 1.01 } * lapel::TURN_LAPEL;
                        assert!(off <= lim, "{tag} {i}: {off}");
                    }
                    for (a, b) in moved(&neck).iter().zip(geom::control_points(fo.neck)) {
                        assert!(dist(*a, b) < 1e-6, "{tag}");
                    }
                    // 前の裏地と前見返しの縫い合わせる辺（内側の曲線）の長さが同じ
                    if opts {
                        let fl = find(&d, "FrontJacketLining");
                        let st: Vec<&Path> =
                            fl.paths.iter().filter(|q| q.role == Role::Stitch).collect();
                        let len = |q: &Path| geom::length(&geom::sample(q, 24));
                        assert!((len(st[1]) - len(fo.inner)).abs() < 1e-6, "{tag}");
                    }
                    // 描画と用尺（表・裏地・芯）。芯の枚数は型・幅で変わらない
                    if width != 75.0 && !(opts && style == 2) {
                        continue;
                    }
                    let rd = call_json(
                        json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                    );
                    assert_eq!(rd["ok"], true, "{tag} {rd}");
                    let part = |n: &str| {
                        rd["parts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|p| p["name"] == n)
                            .unwrap()
                            .clone()
                    };
                    assert_eq!(part("TailoredCollar")["fusn"], json!([2, true]), "{tag}");
                    assert!(
                        front.labels.iter().any(|l| l.text_en == FUSE_ALL_TAG),
                        "{tag}"
                    );
                    for (lining, fus) in [(false, false), (true, false), (false, true)] {
                        if lining && !opts {
                            continue;
                        }
                        let mk = call_json(
                            json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": lining, "fusible": fus}),
                        );
                        assert_eq!(mk["ok"], true, "{tag} {lining} {fus}: {}", mk["reason"]);
                    }
                }
            }
        }
    }
}

#[test]
fn jacket_lapel_style_and_gorge_height() {
    // ラペルの型・ゴージの高さ（J-47・J-48）: 既定（刻みつき・4 cm）は欄を送らないときと同じ、オフでは欄を変えても同じ。
    // 婦人・紳士の全号 × 刻みつき／ピークド × ゴージ 3〜5 cm × 型 0〜3 × 幅 5.5〜9.5 cm で警告なし、
    // 衿の付け線と衿ぐりは 1 mm 以内、ピークドラペルは衿とラペルが重ならず、ラペルの先が衿先より上、見返しの返りの分は保つ
    let (g, _) = jacket_meta();
    let fields = g["fields"].as_array().unwrap();
    let field = |n: &str| fields.iter().find(|f| f["name"] == n).unwrap();
    let (fp, fg) = (field("lapel_peaked"), field("gorge_depth"));
    assert_eq!(
        (&fp["default"], &fp["unit"], &fp["group"]),
        (&json!(0.0), &json!("flag"), &json!("collar"))
    );
    assert_eq!(
        (&fg["default"], &fg["unit"], &fg["group"]),
        (&json!(lapel::GORGE_DEPTH), &json!("mm"), &json!("collar"))
    );
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        for n in ["lapel_peaked", "gorge_depth"] {
            let has = x["fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["name"] == n);
            assert_eq!(
                has,
                jacket_like(x["id"].as_str().unwrap()),
                "{} {n}",
                x["id"]
            );
        }
    }
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let inside = |ring: &[P], q: P| -> bool {
        let mut c = false;
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) {
                c = !c;
            }
        }
        c
    };
    let full = [
        ("lining", 1.0),
        ("pocket_width", 130.0),
        ("pocket_depth", 140.0),
        ("back_vent", 180.0),
        ("shoulder_pad", 10.0),
        ("two_piece_sleeve", 1.0),
        ("sleeve_vent", 90.0),
    ];
    let (g0, g1) = lapel::GORGE_DEPTH_RANGE;
    assert!(g0 < lapel::GORGE_DEPTH && lapel::GORGE_DEPTH < g1);
    let mut shortest = f64::MAX;
    for (name, row) in jacket_rows() {
        // オフ: 欄を変えても同じ
        let mut v = row.clone();
        v["tailored_collar"] = json!(0.0);
        let off = draft(&v);
        v["lapel_peaked"] = json!(1.0);
        v["gorge_depth"] = json!(999.0);
        assert_eq!(draft(&v), off, "{name}");
        // オン: 既定の値を送っても、欄を送らなくても同じ
        let mut v = row.clone();
        v["tailored_collar"] = json!(1.0);
        let base = draft(&v);
        let o = v.as_object_mut().unwrap();
        o.remove("lapel_peaked");
        o.remove("gorge_depth");
        assert_eq!(draft(&v), base, "{name}");
        for peaked in [false, true] {
            for gorge in [g0, lapel::GORGE_DEPTH, g1] {
                for style in 0..=lapel::STYLE_BUTTONS_MAX {
                    for (width, opts) in [(55.0, false), (75.0, false), (75.0, true), (95.0, false)]
                    {
                        let mut v = row.clone();
                        v["tailored_collar"] = json!(1.0);
                        v["lapel_peaked"] = json!(if peaked { 1.0 } else { 0.0 });
                        v["gorge_depth"] = json!(gorge);
                        v["lapel_buttons"] = json!(style as f64);
                        v["lapel_width"] = json!(width);
                        if opts {
                            for (k, x) in full {
                                v[k] = json!(x);
                            }
                        }
                        let tag = format!(
                            "{name} ピークド {peaked} ゴージ {gorge} 型 {style} 幅 {width} {opts}"
                        );
                        let d = draft(&v);
                        assert_eq!(d["ok"], true, "{tag} {d}");
                        assert!(
                            d["warnings"].as_array().unwrap().is_empty(),
                            "{tag} {}",
                            d["warnings"]
                        );
                        let (front, back, fac) = (
                            find(&d, "FrontBodice"),
                            find(&d, "BackBodice"),
                            find(&d, "FrontFacingLong"),
                        );
                        let o = outline::body_outline(&front, Role::Stitch).unwrap();
                        let (edge, neck) =
                            (geom::control_points(o.center), geom::control_points(o.neck));
                        let n = edge.len();
                        let (brk, peak, notch, gorge_pt, snp) =
                            (edge[1], edge[n - 2], neck[0], neck[1], neck[2]);
                        assert_eq!(edge[n - 1], notch, "{tag}");
                        // ゴージの高さ: 首の横からゴージの角まで（折り返り線に平行）
                        assert!((dist(snp, gorge_pt) - gorge).abs() < 1e-6, "{tag}");
                        let r = front
                            .paths
                            .iter()
                            .filter(|q| q.role == Role::Notch)
                            .map(geom::control_points)
                            .find(|c| c.len() == 2 && dist(c[0], c[1]) > 100.0)
                            .unwrap_or_else(|| panic!("{tag}: 折り返り線がありません"));
                        assert_eq!(r[0], brk, "{tag}");
                        let rl = dist(r[0], r[1]);
                        // 折り返り線に沿って（肩の側が正）
                        let up = ((r[1].0 - r[0].0) / rl, (r[1].1 - r[0].1) / rl);
                        let along = |q: P| (q.0 - r[0].0) * up.0 + (q.1 - r[0].1) * up.1;
                        assert!(
                            (cross(r[0], r[1], peak).abs() / rl - width).abs() < 1e-6,
                            "{tag}"
                        );
                        assert!(
                            ((along(gorge_pt) - along(snp)).abs() - gorge).abs() < 1e-6,
                            "{tag}: ゴージの角は折り返り線に平行に下がる"
                        );
                        // 衿の終わりはゴージ線（ゴージの角 → 折り返り線の上の端）の先にある
                        assert!(
                            cross(gorge_pt, r[1], notch).abs() / dist(gorge_pt, r[1]) < 1e-6,
                            "{tag}"
                        );
                        // 刻みつきはラペルの先もゴージ線の上（衿の終わりから 3.5 cm）。ピークドは肩の側へ上がる
                        let off_gorge = cross(gorge_pt, notch, peak).abs() / dist(gorge_pt, notch);
                        if peaked {
                            assert!(off_gorge > 20.0, "{tag}: {off_gorge}");
                            assert!(along(peak) > along(notch) + 15.0, "{tag}");
                        } else {
                            assert!(off_gorge < 1e-6, "{tag}");
                            assert!((dist(notch, peak) - lapel::NOTCH).abs() < 1e-6, "{tag}");
                        }
                        // 折り返したラペルは前身頃の中（肩や袖ぐりにかからない）
                        let ring = geom::contour(&front, Role::Stitch, geom::PER);
                        let fl = lapel::folded_lapel(&front).unwrap();
                        for q in &fl[1..fl.len() - 1] {
                            assert!(
                                inside(&ring, *q) && geom::nearest_on(&ring, *q).0 > 8.0,
                                "{tag}: 折り返したラペルが身頃の外 {q:?}"
                            );
                        }
                        // 衿の付け線と衿ぐり: 1 mm 以内（表衿・裏衿とも、辺ごとにも）
                        let bn = geom::length(&geom::sample(
                            outline::body_outline(&back, Role::Stitch).unwrap().neck,
                            200,
                        ));
                        let neckline = bn + geom::length(&neck);
                        for c in ["TailoredCollar", "TailoredUnderCollar"] {
                            let collar = find(&d, c);
                            let (cb, sg, gn) = lapel::collar_attach_lengths(&collar).unwrap();
                            assert!((cb - bn).abs() < 1.0, "{tag}: 後ろ {cb} {bn}");
                            assert!((sg - dist(snp, gorge_pt)).abs() < 1e-6, "{tag}");
                            assert!((gn - dist(gorge_pt, notch)).abs() < 1e-6, "{tag}");
                            assert!((cb + sg + gn - neckline).abs() < 1.0, "{tag}");
                            // 衿とラペルの重なり: 身頃のラペルの上の辺を衿の型紙の上へ写す（ゴージの角と衿の終わりを合わせる）。
                            // 衿の型紙は身頃と裏返しの向きなので、ゴージ線に沿った成分はそのまま、直角の成分の符号を変える
                            let st: Vec<&Path> = collar
                                .paths
                                .iter()
                                .filter(|q| q.role == Role::Stitch)
                                .collect();
                            let cf = geom::control_points(st[2]);
                            let (cg, cn, tip) = (cf[1], cf[2], cf[3]);
                            let gl = dist(gorge_pt, notch);
                            let eb = ((notch.0 - gorge_pt.0) / gl, (notch.1 - gorge_pt.1) / gl);
                            let ec = ((cn.0 - cg.0) / gl, (cn.1 - cg.1) / gl);
                            let to = |q: P| {
                                let (x, y) = (q.0 - notch.0, q.1 - notch.1);
                                let (s, t) = (x * eb.0 + y * eb.1, -x * eb.1 + y * eb.0);
                                (cn.0 + s * ec.0 + t * ec.1, cn.1 + s * ec.1 - t * ec.0)
                            };
                            assert!(dist(to(gorge_pt), cg) < 1e-6, "{tag}");
                            assert!(dist(to(snp), cf[0]) < 1e-6, "{tag}");
                            let pk = to(peak);
                            let len = dist(cn, pk);
                            let e = ((pk.0 - cn.0) / len, (pk.1 - cn.1) / len);
                            // 衿の側が正
                            let sgn = cross(cn, pk, tip).signum();
                            let end = dist(cn, tip);
                            let angle = cross(cn, pk, tip)
                                .abs()
                                .atan2(
                                    (pk.0 - cn.0) * (tip.0 - cn.0) + (pk.1 - cn.1) * (tip.1 - cn.1),
                                )
                                .to_degrees();
                            if peaked {
                                // 衿の前の端はラペルの上の辺より短く、細いすき間で並ぶ。ラペルの先は衿先より肩の側
                                assert!(end + 8.0 < len, "{tag} {c}: {end} {len}");
                                assert!(
                                    (lapel::PEAK_COLLAR_END_MIN..=lapel::PEAK_COLLAR_END + 3.5)
                                        .contains(&end),
                                    "{tag} {c}: {end}"
                                );
                                shortest = shortest.min(end);
                                assert!((8.0..35.0).contains(&angle), "{tag} {c}: {angle}");
                                let (top, bot) = (to(r[1]), to(r[0]));
                                let rd = dist(top, bot);
                                let down = ((bot.0 - top.0) / rd, (bot.1 - top.1) / rd);
                                let t = |q: P| q.0 * down.0 + q.1 * down.1;
                                // 裏衿（返りの分なし）で 6 mm 以上、表衿（衿先が返りの分だけ外）でも 2 mm 以上
                                let need = if c == "TailoredCollar" {
                                    2.0
                                } else {
                                    lapel::PEAK_ABOVE_TIP - 1e-6
                                };
                                assert!(
                                    t(pk) + need <= t(tip),
                                    "{tag} {c}: ラペルの先が衿先より下 {} {}",
                                    t(pk),
                                    t(tip)
                                );
                                let ring = geom::contour(&collar, Role::Stitch, geom::PER);
                                let mut seen = 0;
                                for q in &ring {
                                    let s = (q.0 - cn.0) * e.0 + (q.1 - cn.1) * e.1;
                                    if s > 8.0 && s <= len {
                                        seen += 1;
                                        let gap = sgn * cross(cn, pk, *q) / len;
                                        assert!(
                                            gap >= lapel::PEAK_CLEAR - 1e-6,
                                            "{tag} {c}: 衿がラペルにかかる {gap}"
                                        );
                                    }
                                }
                                assert!(seen > 0, "{tag} {c}");
                            } else {
                                assert!((end - lapel::COLLAR_END).abs() < 3.5, "{tag} {c}: {end}");
                                assert!(angle > 60.0, "{tag} {c}: {angle}");
                            }
                        }
                        // 見返し: 裾・折り返り止まり・衿の終わり・衿ぐりは身頃と同じ点、ラペルの外回りは返りの分 2 mm 外
                        let fo = outline::long_facing_outline(&fac, Role::Stitch).unwrap();
                        let dy = geom::control_points(fo.shoulder)[0].1 - snp.1;
                        let moved =
                            |v: &[P]| -> Vec<P> { v.iter().map(|q| (q.0, q.1 + dy)).collect() };
                        let (be, fe) = (moved(&edge), geom::control_points(fo.edge));
                        assert_eq!(fe.len(), n, "{tag}");
                        for i in [0, 1, n - 1] {
                            assert!(dist(be[i], fe[i]) < 1e-6, "{tag} {i}");
                        }
                        let mut most: f64 = 0.0;
                        for (i, q) in fe.iter().enumerate().take(n - 1).skip(2) {
                            let off = geom::nearest_on(&be[1..n - 1], *q).0;
                            // ラペルの先はラペルの上の辺の向きに延ばす。刻みつきは、外回りを返りの分だけ外へ出した線と上の辺を
                            // 延ばした線の角（外回りの線からは返りの分のまま、点どうしで測ると少し長い。2 割まで）。
                            // ピークド（J-61）は先がとがっているので手前で止める（外回りの線からは 0.3 mm 以上、返りの分まで）
                            if i == n - 2 {
                                let line = cross(be[n - 3], be[n - 2], *q).abs()
                                    / dist(be[n - 3], be[n - 2]);
                                if peaked {
                                    assert!(
                                        (0.3..lapel::TURN_LAPEL).contains(&line),
                                        "{tag}: ラペルの先の返りの分 {line}"
                                    );
                                } else {
                                    assert!(
                                        (line - lapel::TURN_LAPEL).abs() < 0.25,
                                        "{tag}: ラペルの先の返りの分 {line}"
                                    );
                                }
                            }
                            let k = if i == n - 2 { 1.2 } else { 1.01 };
                            assert!(off <= k * lapel::TURN_LAPEL, "{tag} {i}: {off}");
                            most = most.max(off);
                        }
                        assert!(most >= lapel::TURN_LAPEL - 0.02, "{tag}: 返りの分 {most}");
                        // 見返しのラペルの先は、身頃のラペルの上の辺（衿の終わり → ラペルの先）を延ばした線の上
                        let fpk = fe[n - 2];
                        assert!(
                            cross(be[n - 1], be[n - 2], fpk).abs() / dist(be[n - 1], be[n - 2])
                                < 1e-6,
                            "{tag}"
                        );
                        assert!(dist(be[n - 1], fpk) > dist(be[n - 1], be[n - 2]), "{tag}");
                        // 前端の縫い目（外回り + 上の辺）: 見返しは身頃より返りの分 ± 1 mm 長い（J-40・J-61）
                        let ease = geom::length(&fe) - geom::length(&be);
                        assert!((ease - lapel::TURN_LAPEL).abs() < 1.0, "{tag}: 前端 {ease}");
                        for (a, b) in moved(&neck).iter().zip(geom::control_points(fo.neck)) {
                            assert!(dist(*a, b) < 1e-6, "{tag}");
                        }
                        // 前の裏地と前見返しの縫い合わせる辺（内側の曲線）の長さが同じ
                        if opts {
                            let fl = find(&d, "FrontJacketLining");
                            let st: Vec<&Path> =
                                fl.paths.iter().filter(|q| q.role == Role::Stitch).collect();
                            let len = |q: &Path| geom::length(&geom::sample(q, 24));
                            assert!((len(st[1]) - len(fo.inner)).abs() < 1e-6, "{tag}");
                        }
                        // 既定の組み合わせは、欄を送らないときと同じ
                        if !peaked
                            && gorge == lapel::GORGE_DEPTH
                            && style == 0
                            && width == 75.0
                            && !opts
                        {
                            assert_eq!(d, base, "{tag}");
                        }
                        // 描画と用尺（表・裏地・芯）。芯の枚数は型・ゴージで変わらない
                        if !(width == 75.0 && style == 2) {
                            continue;
                        }
                        let rd = call_json(
                            json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                        );
                        assert_eq!(rd["ok"], true, "{tag} {rd}");
                        let part = |n: &str| {
                            rd["parts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .find(|p| p["name"] == n)
                                .unwrap()
                                .clone()
                        };
                        assert_eq!(part("TailoredCollar")["cutn"][0], json!(1), "{tag}");
                        assert_eq!(part("TailoredCollar")["fusn"], json!([2, true]), "{tag}");
                        assert_eq!(part("TailoredUnderCollar")["cutn"][0], json!(2), "{tag}");
                        assert!(
                            front.labels.iter().any(|l| l.text_en == FUSE_ALL_TAG),
                            "{tag}"
                        );
                        for (lining, fus) in [(false, false), (true, false), (false, true)] {
                            if lining && !opts {
                                continue;
                            }
                            let mk = call_json(
                                json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": lining, "fusible": fus}),
                            );
                            assert_eq!(mk["ok"], true, "{tag} {lining} {fus}: {}", mk["reason"]);
                        }
                    }
                }
            }
        }
        // 胸ポケット（J-45）: ピークドラペルで、かぶる知らせが刻みつきより増えない
        for style in 0..=lapel::STYLE_BUTTONS_MAX {
            let warns = |peaked: f64| {
                let mut v = row.clone();
                v["tailored_collar"] = json!(1.0);
                v["chest_pocket"] = json!(1.0);
                v["lapel_buttons"] = json!(style as f64);
                v["lapel_peaked"] = json!(peaked);
                let d = draft(&v);
                assert_eq!(d["ok"], true, "{name} {style} {d}");
                d["warnings"].as_array().unwrap().len()
            };
            assert!(warns(1.0) <= warns(0.0), "{name} 型 {style}");
        }
    }
    // 衿の前の端は 1.5 cm より短くならない（どこかの組み合わせでは 2.5 cm より短くしている）
    assert!((lapel::PEAK_COLLAR_END_MIN..lapel::PEAK_COLLAR_END).contains(&shortest));
    // 完成形「テーラードジャケット」（197 で 2 つボタンにした）の値は全号で警告なし
    for (name, row) in jacket_rows() {
        let mut v = row.clone();
        v["tailored_collar"] = json!(1.0);
        v["lapel_buttons"] = json!(2.0);
        for (k, x) in full {
            v[k] = json!(x);
        }
        let d = draft(&v);
        assert_eq!(d["ok"], true, "{name} {d}");
        assert!(d["warnings"].as_array().unwrap().is_empty(), "{name}");
    }
    // 範囲の外は知らせる（テーラードカラーのときだけ）
    let (_, defaults) = jacket_meta();
    for x in [g0 - 1.0, g1 + 1.0] {
        let mut v = Value::Object(defaults.clone());
        v["tailored_collar"] = json!(1.0);
        v["gorge_depth"] = json!(x);
        let e = draft(&v);
        assert_eq!(
            (e["ok"].clone(), e["field"].clone()),
            (json!(false), json!("gorge_depth")),
            "{x} {e}"
        );
    }
}

#[test]
fn jacket_tailored_collar_limits() {
    let (_, defaults) = jacket_meta();
    let draft = |extra: &[(&str, f64)]| {
        let mut v = Value::Object(defaults.clone());
        v["tailored_collar"] = json!(1.0);
        for (k, x) in extra {
            v[k] = json!(x);
        }
        call_json(json!({"op": "draft", "garment": "jacket", "values": v}))
    };
    // 前あきと見返しが要る
    let e = draft(&[("front_extension", 0.0)]);
    assert_eq!(
        (e["ok"].clone(), e["field"].clone()),
        (json!(false), json!("tailored_collar")),
        "{e}"
    );
    let e = draft(&[("facing_width", 0.0)]);
    assert_eq!(
        (e["ok"].clone(), e["field"].clone()),
        (json!(false), json!("facing_width")),
        "{e}"
    );
    // ボタンは 2〜8 個。1 個目が胸の高さまで下がるので、少ないと間が 15 cm を超えて知らせが出る
    for n in 2..=8 {
        let r = draft(&[("buttons", n as f64)]);
        assert_eq!(r["ok"], true, "{n} {r}");
        let w = r["warnings"].as_array().unwrap();
        assert_eq!(w.len(), usize::from(n <= 3), "{n} {w:?}");
        assert!(w.iter().all(|x| x["field"] == "buttons"), "{n} {w:?}");
    }
    // 持ち出し 1〜3 cm、見返し幅 3〜8 cm（ダーツにかからない幅まで）、ウエスト丈でも作れる
    for (k, x) in [
        ("front_extension", 10.0),
        ("front_extension", 30.0),
        ("facing_width", 30.0),
        ("dartless", 1.0),
        ("shoulder_pad", 20.0),
    ] {
        let r = draft(&[(k, x)]);
        assert_eq!(r["ok"], true, "{k} {x} {r}");
    }
    // ボタンの型は 0〜3 の整数、ラペルの幅は 5.5〜9.5 cm（J-43・J-44）
    for (k, x) in [
        ("lapel_buttons", 4.0),
        ("lapel_buttons", -1.0),
        ("lapel_buttons", 1.5),
        ("lapel_width", 54.0),
        ("lapel_width", 96.0),
    ] {
        let e = draft(&[(k, x)]);
        assert_eq!(
            (e["ok"].clone(), e["field"].clone()),
            (json!(false), json!(k)),
            "{k} {x} {e}"
        );
    }
    // ボタンの型では、いちばん下のボタンから裾まで 6 cm 要る（1 個 = 丈 6 cm、2 個 = 11 cm、3 個 = 16 cm から）
    for (k, need) in [(1.0, 60.0), (2.0, 110.0), (3.0, 160.0)] {
        let e = draft(&[("lapel_buttons", k), ("below_waist", need - 10.0)]);
        assert_eq!(
            (e["ok"].clone(), e["field"].clone()),
            (json!(false), json!("lapel_buttons")),
            "{k} {e}"
        );
        assert!(
            e["reason"]
                .as_str()
                .unwrap()
                .contains(&format!("{:.0} cm 以上", need / 10.0)),
            "{k} {e}"
        );
        let r = draft(&[("lapel_buttons", k), ("below_waist", need)]);
        assert_eq!(r["ok"], true, "{k} {r}");
        // 丈を伸ばしてもボタンの間は 10 cm のままなので、間隔の知らせは出ない
        let r = draft(&[("lapel_buttons", k), ("below_waist", 400.0)]);
        assert_eq!(r["ok"], true, "{k} {r}");
        assert!(r["warnings"].as_array().unwrap().is_empty(), "{k} {r}");
    }
    // 持ち出し・見返し幅・ダーツなし・肩パッドとも組み合わせられる
    for k in 1..=3 {
        for (n, x) in [
            ("front_extension", 10.0),
            ("front_extension", 30.0),
            ("facing_width", 30.0),
            ("dartless", 1.0),
            ("shoulder_pad", 20.0),
        ] {
            for w in [55.0, 95.0] {
                let r = draft(&[("lapel_buttons", k as f64), ("lapel_width", w), (n, x)]);
                assert_eq!(r["ok"], true, "{k} {n} {x} {w} {r}");
                assert!(r["warnings"].as_array().unwrap().is_empty(), "{k} {n} {r}");
            }
        }
    }
    // 胸ポケット（J-45）: 折り返したラペルがポケットの半分より多くかぶると知らせる。既定（胸の高さ・7.5 cm）では出ない
    let r = draft(&[("chest_pocket", 1.0)]);
    assert!(r["warnings"].as_array().unwrap().is_empty(), "{r}");
    let r = draft(&[
        ("chest_pocket", 1.0),
        ("lapel_buttons", 1.0),
        ("lapel_width", 95.0),
    ]);
    let w = r["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{r}");
    assert_eq!(w[0]["field"], "chest_pocket");
    assert!(w[0]["reason"].as_str().unwrap().contains("ラペル"), "{r}");
    // ほかのアイテムでは欄を送っても何も変わらない
    for id in [
        "bodice_sleeve",
        "bodice_sleeve_shirt",
        "bodice_sleeve_collar",
    ] {
        let a =
            call_json(json!({"op": "draft", "garment": id, "values": {"front_extension": 20.0}}));
        let b = call_json(
            json!({"op": "draft", "garment": id, "values": {"front_extension": 20.0, "tailored_collar": 1.0}}),
        );
        assert_eq!(a, b, "{id}");
    }
}

#[test]
fn jacket_chest_welt_every_size() {
    // 胸の箱ポケット（J-51〜J-54）: 欄は既定 0（オフでは今までと同じ）。オンでは婦人・紳士の全号で警告なし、
    // パッチの布の代わりに口布（芯つき）と袋布ができ、口の印が前身頃に収まり、口布・袋布の辺の長さが口と合う
    let (g, _) = jacket_meta();
    let fields = g["fields"].as_array().unwrap();
    let at = fields
        .iter()
        .position(|f| f["name"] == "chest_welt")
        .unwrap();
    assert_eq!(fields[at]["default"], json!(0.0));
    assert_eq!(fields[at]["unit"], "flag");
    assert_eq!(fields[at]["group"], "pocket");
    assert_eq!(fields[at - 1]["name"], "chest_flap");
    let meta = call_json(json!({"op": "meta"}));
    for x in meta["garments"].as_array().unwrap() {
        let has = x["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "chest_welt");
        assert_eq!(has, jacket_like(x["id"].as_str().unwrap()), "{}", x["id"]);
    }
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let has = |d: &Value, n: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == n)
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let inside = |ring: &[P], q: P| -> bool {
        let mut c = false;
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) {
                c = !c;
            }
        }
        c
    };
    let poly = |p: &Path| -> Vec<P> {
        match &p.curve {
            Curve::Polyline { pts, .. } => pts.iter().map(|q| (q.x.value, q.y.value)).collect(),
            Curve::Spline { .. } => panic!("折れ線ではありません"),
        }
    };
    // 完成形「テーラードジャケット」の値（2 つボタン）
    let full = [
        ("tailored_collar", 1.0),
        ("lapel_buttons", 2.0),
        ("pocket_width", 130.0),
        ("pocket_depth", 140.0),
        ("lining", 1.0),
        ("shoulder_pad", 10.0),
        ("back_vent", 180.0),
        ("two_piece_sleeve", 1.0),
        ("sleeve_vent", 90.0),
    ];
    for (name, row) in jacket_rows() {
        for opts in [false, true] {
            let tag = format!("{name} {opts}");
            let mut v = row.clone();
            if opts {
                for (k, x) in full {
                    v[k] = json!(x);
                }
            }
            // 既定（オフ）は欄を送らないときと同じ。胸ポケットなし・パッチの両方
            let mut v0 = v.clone();
            v0.as_object_mut().unwrap().remove("chest_welt");
            assert_eq!(draft(&v), draft(&v0), "{tag}");
            v["chest_pocket"] = json!(1.0);
            v0["chest_pocket"] = json!(1.0);
            let patch = draft(&v);
            assert_eq!(patch, draft(&v0), "{tag}");
            assert_eq!(patch["ok"], true, "{tag}");
            v["chest_welt"] = json!(1.0);
            let d = draft(&v);
            assert_eq!(d["ok"], true, "{tag} {d}");
            assert!(d["warnings"].as_array().unwrap().is_empty(), "{tag} {d}");
            // パーツ: パッチの布がなくなり、口布と袋布が増える。前身頃のほかは同じ
            assert!(
                has(&patch, "ChestPocket") && !has(&d, "ChestPocket"),
                "{tag}"
            );
            let n = d["pieces"].as_array().unwrap().len();
            assert_eq!(n, patch["pieces"].as_array().unwrap().len() + 1, "{tag}");
            for p in patch["pieces"].as_array().unwrap() {
                let pn = p["name"].as_str().unwrap();
                if pn != "ChestPocket" && pn != "FrontBodice" {
                    assert_eq!(
                        Some(p),
                        d["pieces"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|q| q["name"] == pn),
                        "{tag} {pn}"
                    );
                }
            }
            // 前身頃: パッチの印 3 本の代わりに口の印 1 本（線の最後）。ほかの線は同じ
            let (front, pf) = (find(&d, "FrontBodice"), find(&patch, "FrontBodice"));
            assert_eq!(front.paths.len() + 2, pf.paths.len(), "{tag}");
            let k = front.paths.len() - 1;
            assert_eq!(front.paths[..k], pf.paths[..k], "{tag}");
            assert_eq!(front.labels, pf.labels, "{tag}");
            let mk = poly(&front.paths[k]);
            assert_eq!(front.paths[k].role, Role::Notch);
            assert_eq!(mk.len(), 4, "{tag}");
            // 口の線: 幅 10 cm（大人の号）、袖ぐりの側が幅の 1/10 上がる。両端の短い線は前中心に平行
            let (w, rise) = (mk[2].0 - mk[1].0, mk[2].1 - mk[1].1);
            assert!(
                (w - 100.0).abs() < 1e-9 && (rise - 10.0).abs() < 1e-9,
                "{tag} {w} {rise}"
            );
            assert!((mk[0].0 - mk[1].0).abs() < 1e-9 && (mk[3].0 - mk[2].0).abs() < 1e-9);
            let mouth = dist(mk[1], mk[2]);
            // 口の線のまん中は胸の線（背丈 − 胸囲/4）の 5 cm 上
            let yc = v["back_length"].as_f64().unwrap() - v["bust"].as_f64().unwrap() / 4.0;
            assert!(
                ((mk[1].1 + mk[2].1) / 2.0 - (yc + 50.0)).abs() < 1e-9,
                "{tag}"
            );
            // 口布の出来上がり（高さ 2.5 cm）と袋布（両側 1 cm、深さ 11 cm）が前身頃の出来上がり線の中に収まり、
            // 口布は袖ぐり・前端から 1 cm 以上離れる
            let ring = geom::contour(&front, Role::Stitch, geom::PER);
            for (x, y) in [
                (mk[1].0 - 10.0, mk[1].1),
                (mk[1].0 - 10.0, mk[1].1 + 25.0),
                (mk[2].0 + 10.0, mk[2].1),
                (mk[2].0 + 10.0, mk[2].1 + 25.0),
                (mk[1].0 - 10.0, mk[1].1 - 1.0 - 110.0),
                (mk[2].0 + 10.0, mk[1].1 - 1.0 - 110.0),
            ] {
                assert!(inside(&ring, (x, y)), "{tag} ({x}, {y})");
            }
            // 口布: くの字の 6 角形。下の辺 = 口の線の長さ、両端 = 2.5 cm、折り山（合印の線）で折ると上半分が下半分に重なる
            let welt = find(&d, "ChestWelt");
            let wp = poly(&welt.paths[0]);
            assert_eq!(wp.len(), 6, "{tag}");
            assert_eq!(welt.paths[0].curve, welt.paths[1].curve, "{tag}");
            assert!((dist(wp[0], wp[1]) - mouth).abs() < 1e-6, "{tag}");
            assert!((dist(wp[3], wp[4]) - mouth).abs() < 1e-6, "{tag}");
            assert!((dist(wp[5], wp[2]) - mouth).abs() < 1e-6, "{tag}");
            for (a, b) in [(0, 5), (5, 4), (1, 2), (2, 3)] {
                assert!((dist(wp[a], wp[b]) - 25.0).abs() < 1e-6, "{tag} {a} {b}");
            }
            // 折り山の上で、下の点と上の点が同じ距離（折り返し）
            assert!(
                (dist(wp[0], wp[2]) - dist(wp[4], wp[2])).abs() < 1e-6,
                "{tag}"
            );
            assert!(
                (dist(wp[1], wp[5]) - dist(wp[3], wp[5])).abs() < 1e-6,
                "{tag}"
            );
            // 両端は地の目（縦）に平行
            assert!((wp[0].0 - wp[5].0).abs() < 1e-9 && (wp[1].0 - wp[2].0).abs() < 1e-9);
            // 袋布: 上の辺の合印の間が口の線と同じ長さ、上の辺は口と同じ傾き
            let bag = find(&d, "ChestWeltBag");
            let bp = poly(&bag.paths[0]);
            assert_eq!(bp.len(), 4, "{tag}");
            let nt: Vec<Vec<P>> = bag
                .paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .map(poly)
                .collect();
            assert_eq!(nt.len(), 2, "{tag}");
            assert!((dist(nt[0][0], nt[1][0]) - mouth).abs() < 1e-6, "{tag}");
            assert!((bp[3].0 - bp[0].0 - 120.0).abs() < 1e-9, "{tag}");
            assert!(
                ((bp[3].1 - bp[0].1) / (bp[3].0 - bp[0].0) - 0.1).abs() < 1e-9,
                "{tag}"
            );
            assert!((bp[0].1 - bp[1].1 - 110.0).abs() < 1e-9, "{tag}");
            // 合印は上の辺の上
            for q in &nt {
                let y = bp[0].1 + 0.1 * (q[0].0 - bp[0].0);
                assert!((q[0].1 - y).abs() < 1e-9, "{tag}");
            }
            // パーツどうしは重ならない（口布・袋布の外枠が、ほかのパーツの外枠より下）
            let low = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["name"] != "ChestWelt" && p["name"] != "ChestWeltBag")
                .flat_map(|p| geom::contour(&piece_of(p).unwrap(), Role::AllowanceBase, geom::PER))
                .map(|q| q.1)
                .fold(f64::MAX, f64::min);
            let seam = d["seam"].as_f64().unwrap();
            assert!(
                wp.iter()
                    .chain(&bp)
                    .all(|q| q.1 + seam < low - seam - 100.0),
                "{tag}"
            );
            assert!(wp.iter().map(|q| q.0).fold(f64::MIN, f64::max) + 2.0 * seam + 50.0 < bp[0].0);
            // 描画と用尺: 口布は 1 枚で芯も 1 枚、袋布は左右 2 枚で芯なし。表・裏地・芯の用尺が出る
            let rd = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(rd["ok"], true, "{tag} {rd}");
            let part = |n: &str| {
                rd["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["name"] == n)
                    .unwrap()
                    .clone()
            };
            assert_eq!(part("ChestWelt")["cutn"], json!([1, false, false]), "{tag}");
            assert_eq!(part("ChestWelt")["fusn"], json!([1, false]), "{tag}");
            assert_eq!(
                part("ChestWeltBag")["cutn"],
                json!([2, true, false]),
                "{tag}"
            );
            assert!(part("ChestWeltBag")["fusn"].is_null(), "{tag}");
            for (lining, fus) in [(false, false), (true, false), (false, true)] {
                if lining && !opts {
                    continue;
                }
                let mk = call_json(
                    json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": lining, "fusible": fus}),
                );
                assert_eq!(mk["ok"], true, "{tag} {lining} {fus}: {}", mk["reason"]);
            }
            // 丸い底（パッチ用）は箱ポケットの布を変えない
            let mut vr = v.clone();
            vr["pocket_round"] = json!(1.0);
            let dr = draft(&vr);
            assert_eq!(dr["ok"], true, "{tag}");
            assert_eq!(find(&dr, "ChestWelt"), welt, "{tag}");
            assert_eq!(find(&dr, "ChestWeltBag"), bag, "{tag}");
        }
        // ラペル（J-45）: 箱ポケットは、どのボタンの型・ラペルの幅・型でも、かぶる知らせがパッチより増えない
        for style in 0..=lapel::STYLE_BUTTONS_MAX {
            for width in [55.0, 75.0, 95.0] {
                for peaked in [0.0, 1.0] {
                    let warns = |welt: f64| {
                        let mut v = row.clone();
                        v["tailored_collar"] = json!(1.0);
                        v["chest_pocket"] = json!(1.0);
                        v["chest_welt"] = json!(welt);
                        v["lapel_buttons"] = json!(style as f64);
                        v["lapel_width"] = json!(width);
                        v["lapel_peaked"] = json!(peaked);
                        let d = draft(&v);
                        assert_eq!(d["ok"], true, "{name} {style} {width} {d}");
                        d["warnings"].as_array().unwrap().len()
                    };
                    assert!(
                        warns(1.0) <= warns(0.0),
                        "{name} 型 {style} 幅 {width} {peaked}"
                    );
                }
            }
        }
    }
    // 胸ポケットなし・フラップつきでは断る
    let (_, defaults) = jacket_meta();
    for (extra, field) in [
        (json!({"chest_welt": 1.0}), "chest_welt"),
        (
            json!({"chest_welt": 1.0, "chest_pocket": 1.0, "chest_flap": 1.0}),
            "chest_flap",
        ),
    ] {
        let mut v = Value::Object(defaults.clone());
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let d = draft(&v);
        assert_eq!(d["ok"], false, "{d}");
        assert_eq!(d["field"], field, "{d}");
    }
    // ほかのアイテムでは欄を送っても何も変わらない
    for id in ["bodice_sleeve", "bodice_sleeve_shirt", "dress"] {
        let a = call_json(json!({"op": "draft", "garment": id, "values": {"chest_pocket": 1.0}}));
        let b = call_json(
            json!({"op": "draft", "garment": id, "values": {"chest_pocket": 1.0, "chest_welt": 1.0}}),
        );
        assert_eq!(a["ok"], true, "{id}");
        assert_eq!(a, b, "{id}");
    }
}

#[test]
fn jacket_double_breasted_every_size() {
    // ダブルの前合わせ（J-55〜J-60）: 欄は既定 0（オフでは今までと同じ）。オンでは婦人・紳士の全号 × ボタンの型 ×
    // ラペルの型・幅・ゴージで警告なし。持ち出し 6 cm、ボタンは 2 列、見返しが内の列を覆い、縫い合わせる辺が合う
    let (g, _) = jacket_meta();
    let fields = g["fields"].as_array().unwrap();
    let f = fields
        .iter()
        .find(|f| f["name"] == "double_breasted")
        .unwrap();
    assert_eq!(f["default"], json!(0.0));
    assert_eq!(f["unit"], "flag");
    assert_eq!(f["group"], "collar");
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        let has = x["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "double_breasted");
        assert_eq!(has, jacket_like(x["id"].as_str().unwrap()), "{}", x["id"]);
    }
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let find = |d: &Value, n: &str| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap()
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let len = |q: &Path| geom::length(&geom::sample(q, 24));
    let full = [
        ("lining", 1.0),
        ("pocket_width", 100.0),
        ("pocket_depth", 140.0),
        ("back_vent", 180.0),
        ("shoulder_pad", 10.0),
        ("two_piece_sleeve", 1.0),
        ("sleeve_vent", 90.0),
    ];
    let ext = lapel::DB_EXTENSION;
    let off = lapel::double_button_offset(ext);
    assert!(off > 0.0 && off < ext);
    // 既定の見返し幅（6 cm）で内の列を覆える
    let fw0 = JACKET_DEFAULTS
        .iter()
        .find(|(k, _)| *k == "facing_width")
        .unwrap()
        .1;
    assert!(fw0 >= off + lapel::DB_BUTTON_CLEAR);
    for (name, row) in jacket_rows() {
        // オフ: 0 を送っても送らなくても同じ（テーラードカラーのあり・なしとも）
        for tc in [0.0, 1.0] {
            let mut v = row.clone();
            v["tailored_collar"] = json!(tc);
            let base = draft(&v);
            assert_eq!(base["ok"], true, "{name}");
            v["double_breasted"] = json!(0.0);
            assert_eq!(draft(&v), base, "{name} {tc}");
        }
        // テーラードカラーでなければ使えない。前あきなし・狭い見返しも理由を返す
        let mut v = row.clone();
        v["double_breasted"] = json!(1.0);
        let e = draft(&v);
        assert_eq!(e["ok"], false, "{name}");
        assert_eq!(e["field"], "double_breasted", "{name} {e}");
        v["tailored_collar"] = json!(1.0);
        let on = draft(&v);
        assert_eq!(on["ok"], true, "{name} {on}");
        let mut z = v.clone();
        z["front_extension"] = json!(0.0);
        let e = draft(&z);
        assert_eq!(e["field"], "tailored_collar", "{name} {e}");
        let mut z = v.clone();
        z["facing_width"] = json!(off + lapel::DB_BUTTON_CLEAR - 5.0);
        let e = draft(&z);
        assert_eq!(e["ok"], false, "{name}");
        assert_eq!(e["field"], "facing_width", "{name} {e}");
        // 持ち出しの欄の値は使わない（決まった幅）
        let mut z = v.clone();
        z["front_extension"] = json!(15.0);
        assert_eq!(draft(&z), on, "{name}");
        // ボタンの型 0 は 2 段と同じ
        let mut z = v.clone();
        z["lapel_buttons"] = json!(lapel::DB_ROWS as f64);
        assert_eq!(draft(&z), on, "{name}");
        for peaked in [0.0, 1.0] {
            for gorge in [
                lapel::GORGE_DEPTH_RANGE.0,
                lapel::GORGE_DEPTH,
                lapel::GORGE_DEPTH_RANGE.1,
            ] {
                for style in 0..=lapel::STYLE_BUTTONS_MAX {
                    for (width, opts) in [(55.0, false), (75.0, false), (75.0, true), (95.0, false)]
                    {
                        let mut v = row.clone();
                        v["tailored_collar"] = json!(1.0);
                        v["lapel_peaked"] = json!(peaked);
                        v["gorge_depth"] = json!(gorge);
                        v["lapel_buttons"] = json!(style as f64);
                        v["lapel_width"] = json!(width);
                        if opts {
                            for (k, x) in full {
                                v[k] = json!(x);
                            }
                        }
                        let tag = format!(
                            "{name} ピークド {peaked} ゴージ {gorge} 型 {style} 幅 {width} {opts}"
                        );
                        let single = draft(&v);
                        v["double_breasted"] = json!(1.0);
                        let d = draft(&v);
                        assert_eq!(d["ok"], true, "{tag} {d}");
                        assert!(
                            d["warnings"].as_array().unwrap().is_empty(),
                            "{tag} {}",
                            d["warnings"]
                        );
                        // パーツの並びはシングルと同じ。後ろ身頃・袖・衿ではない所はシングルと同じ形
                        let names = |d: &Value| -> Vec<String> {
                            d["pieces"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| p["name"].as_str().unwrap().to_string())
                                .collect()
                        };
                        assert_eq!(names(&d), names(&single), "{tag}");
                        for n in ["BackBodice", "BackFacing"] {
                            assert_eq!(find(&d, n), find(&single, n), "{tag} {n}");
                        }
                        let (front, front1, fac) = (
                            find(&d, "FrontBodice"),
                            find(&single, "FrontBodice"),
                            find(&d, "FrontFacingLong"),
                        );
                        let (o, o1) = (
                            outline::body_outline(&front, Role::Stitch).unwrap(),
                            outline::body_outline(&front1, Role::Stitch).unwrap(),
                        );
                        // 前端: 前中心から 6 cm 外。肩・袖ぐり・脇はシングルと同じ、首の横も同じ
                        let (edge, neck) =
                            (geom::control_points(o.center), geom::control_points(o.neck));
                        let edge1 = geom::control_points(o1.center);
                        assert!((edge[0].0 + ext).abs() < 1e-9, "{tag}");
                        assert!((edge[1].0 + ext).abs() < 1e-9, "{tag}");
                        assert!((edge[0].1 - edge1[0].1).abs() < 1e-9, "{tag}");
                        for (a, b) in [
                            (o.shoulder, o1.shoulder),
                            (o.armhole, o1.armhole),
                            (o.side, o1.side),
                        ] {
                            assert_eq!(a, b, "{tag}");
                        }
                        assert_eq!(edge[edge.len() - 1], neck[0], "{tag}");
                        // ボタン: 段の数はボタンの型（0 は 2 段）、高さはシングルのボタンの型と同じ。
                        // 外の列（ボタン穴）は前端から 2 cm、内の列は前中心をはさんで左右対称
                        let rows = if style == 0 { lapel::DB_ROWS } else { style };
                        let waist = edge[0].1 + v["below_waist"].as_f64().unwrap();
                        let want = lapel::style_button_heights(rows, waist);
                        let (holes, inner) = lapel::double_buttons(&front, off);
                        assert_eq!(holes.len(), rows, "{tag}");
                        assert_eq!(inner.len(), rows, "{tag}");
                        for k in 0..rows {
                            assert!((holes[k].1 - want[k]).abs() < 1e-9, "{tag}");
                            assert!((inner[k].1 - want[k]).abs() < 1e-9, "{tag}");
                            assert!((holes[k].0 - edge[0].0 - lapel::DB_BUTTON_IN).abs() < 1e-9);
                            assert!((holes[k].0 + inner[k].0).abs() < 1e-9, "{tag}");
                        }
                        // シングルのボタンの印（前中心の上）は残らない
                        assert!(
                            !front.paths.iter().any(|q| {
                                let c = geom::control_points(q);
                                q.role == Role::Notch
                                    && c.len() == 2
                                    && (c[0].0 + 2.0).abs() < 1e-6
                                    && (c[1].0 - 10.0).abs() < 1e-6
                            }),
                            "{tag}"
                        );
                        // 折り返り止まりは 1 段目の 1.5 cm 上、前端の上
                        assert!(
                            (edge[1].1 - want[0] - lapel::BREAK_ABOVE_BUTTON).abs() < 1e-9,
                            "{tag}"
                        );
                        // 折り返したラペルは身頃の中（前端より内）に収まる
                        let fl = lapel::folded_lapel(&front).unwrap();
                        assert!(fl.iter().all(|q| q.0 > -ext - 1e-6), "{tag}");
                        // 見返し: 前端線の裾・折り返り止まり・衿の終わりは身頃と同じ点（裾 → 折り返り止まりは同じ長さ）、
                        // ラペルの外回りは返りの分（2 mm）まで。衿ぐりは身頃と同じ
                        let fo = outline::long_facing_outline(&fac, Role::Stitch).unwrap();
                        let dy = geom::control_points(fo.shoulder)[0].1 - neck[2].1;
                        let moved = |q: P| (q.0, q.1 + dy);
                        let fe = geom::control_points(fo.edge);
                        let n = edge.len();
                        assert_eq!(fe.len(), n, "{tag}");
                        for i in [0, 1, n - 1] {
                            assert!(dist(moved(edge[i]), fe[i]) < 1e-6, "{tag} {i}");
                        }
                        let be: Vec<P> = edge.iter().map(|&q| moved(q)).collect();
                        for (i, q) in fe.iter().enumerate().take(n - 1).skip(2) {
                            // ラペルの先は外回りの終わりより先へ出るので、点どうしで測ると少し多い（2 割まで）
                            let lim = if i == n - 2 { 1.2 } else { 1.0 } * lapel::TURN_LAPEL;
                            assert!(geom::nearest_on(&be, *q).0 <= lim + 0.02, "{tag} {i}");
                        }
                        // 前端の縫い目: 見返しは返りの分だけ長い（J-40・J-61。いせて縫う）。刻みつきもピークドも 2 ± 1 mm
                        let ease = geom::length(&fe) - geom::length(&be);
                        assert!((ease - lapel::TURN_LAPEL).abs() < 1.0, "{tag}: 前端 {ease}");
                        for (a, b) in geom::control_points(fo.neck).iter().zip(&neck) {
                            assert!(dist(*a, moved(*b)) < 1e-6, "{tag}");
                        }
                        // 見返しはボタン穴の列も内の列も覆う: 内側の縦線は内の列の 2 cm 以上内、ボタンの点は見返しの中
                        let drop = geom::control_points(fo.drop);
                        for q in &drop {
                            assert!(q.0 >= off + lapel::DB_BUTTON_CLEAR - 1e-6, "{tag}");
                        }
                        let ring = geom::contour(&fac, Role::Stitch, geom::PER);
                        for q in holes.iter().chain(&inner) {
                            let q = moved(*q);
                            assert!(inside(&ring, q), "{tag} {q:?}");
                            assert!(
                                geom::nearest_on(&ring, q).0 >= lapel::DB_BUTTON_IN - 1e-6,
                                "{tag}"
                            );
                        }
                        // 衿の付け線と衿ぐり（衿の終わり → ゴージの角 → 首の横 → 後ろ中心）は 1 mm 以内
                        let bn = geom::length(&geom::sample(
                            outline::body_outline(&find(&d, "BackBodice"), Role::Stitch)
                                .unwrap()
                                .neck,
                            200,
                        ));
                        for c in ["TailoredCollar", "TailoredUnderCollar"] {
                            let (cb, sg, gn) = lapel::collar_attach_lengths(&find(&d, c)).unwrap();
                            assert!(
                                (cb + sg + gn - bn - geom::length(&neck)).abs() < 1.0,
                                "{tag} {c}"
                            );
                        }
                        if opts {
                            // 裏地は見返しに付く: 縫い合わせる辺（内側の曲線 + 縦線）の長さが同じ
                            let fl = find(&d, "FrontJacketLining");
                            let seam = d["seam"].as_f64().unwrap();
                            let st: Vec<&Path> =
                                fl.paths.iter().filter(|q| q.role == Role::Stitch).collect();
                            assert!((len(st[1]) - len(fo.inner)).abs() < 1e-6, "{tag}");
                            assert!((len(st[0]) + seam - len(fo.drop)).abs() < 1e-6, "{tag}");
                            // 後ろと袖の裏地はシングルと同じ形（前の裏地は見返しの内側の線と一緒に変わる。上で長さを確かめた）
                            for n in names(&d)
                                .iter()
                                .filter(|n| n.contains("Lining") && *n != "FrontJacketLining")
                            {
                                let (pa, pb) = (find(&single, n), find(&d, n));
                                assert_eq!(pa.paths.len(), pb.paths.len(), "{tag} {n}");
                                for (qa, qb) in pa.paths.iter().zip(&pb.paths) {
                                    assert!((len(qa) - len(qb)).abs() < 1e-6, "{tag} {n}");
                                }
                            }
                            // 腰のポケット（幅 10 cm）は重なり（前中心から 6 cm）より脇の側
                            let (x0, _, _) =
                                jacket_pocket_spot(&front, 100.0, 140.0, Some(ext)).unwrap();
                            assert!(x0 >= ext, "{tag} {x0}");
                            // 前身頃は全体に芯
                            assert!(
                                front.labels.iter().any(|l| l.text_en == FUSE_ALL_TAG),
                                "{tag}"
                            );
                        }
                        // 描画と用尺（表・裏・芯）: 既定のラペルの幅だけ見る
                        if width == 75.0 && gorge == lapel::GORGE_DEPTH {
                            let rd = call_json(
                                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                            );
                            assert_eq!(rd["ok"], true, "{tag} {rd}");
                            for (lining, fus) in [(false, false), (true, false), (false, true)] {
                                if lining && !opts {
                                    continue;
                                }
                                let mk = call_json(
                                    json!({"op": "marker", "parts": rd["parts"], "fabric_width": 1100.0, "one_way": false, "lining": lining, "fusible": fus}),
                                );
                                assert_eq!(
                                    mk["ok"], true,
                                    "{tag} {lining} {fus}: {}",
                                    mk["reason"]
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn jacket_facing_front_edge_is_turn_of_cloth_longer() {
    // 見返しの前端の縫い目（裾 → 折り返り止まり → ラペルの外回り → ラペルの先 → 衿の終わり）は、身頃より
    // 返りの分（2 mm）± 1 mm だけ長い（J-40・J-61）。刻みつき・ピークド、シングル・ダブル、婦人・紳士の全号 ×
    // ボタンの型 × ラペルの幅 × ゴージの高さ。裾から折り返り止まりまでは同じ長さ
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let edge = |d: &Value, n: &str| -> Vec<P> {
        let p = piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == n)
                .unwrap_or_else(|| panic!("{n} がありません")),
        )
        .unwrap();
        geom::control_points(p.paths.iter().find(|q| q.role == Role::Stitch).unwrap())
    };
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let mut seen = [0usize; 2];
    for (name, row) in jacket_rows() {
        for peaked in [0usize, 1] {
            for double in [0.0, 1.0] {
                for gorge in [
                    lapel::GORGE_DEPTH_RANGE.0,
                    lapel::GORGE_DEPTH,
                    lapel::GORGE_DEPTH_RANGE.1,
                ] {
                    for style in 0..=lapel::STYLE_BUTTONS_MAX {
                        for width in [55.0, 65.0, 75.0, 85.0, 95.0] {
                            let mut v = row.clone();
                            v["tailored_collar"] = json!(1.0);
                            v["lapel_peaked"] = json!(peaked as f64);
                            v["double_breasted"] = json!(double);
                            v["gorge_depth"] = json!(gorge);
                            v["lapel_buttons"] = json!(style as f64);
                            v["lapel_width"] = json!(width);
                            let tag = format!(
                                "{name} ピークド {peaked} ダブル {double} ゴージ {gorge} 型 {style} 幅 {width}"
                            );
                            let d = draft(&v);
                            assert_eq!(d["ok"], true, "{tag} {d}");
                            let (be, fe) = (edge(&d, "FrontBodice"), edge(&d, "FrontFacingLong"));
                            let n = be.len();
                            assert_eq!(fe.len(), n, "{tag}");
                            assert!(
                                (dist(be[0], be[1]) - dist(fe[0], fe[1])).abs() < 1e-6,
                                "{tag}"
                            );
                            let ease = geom::length(&fe) - geom::length(&be);
                            assert!((ease - lapel::TURN_LAPEL).abs() < 1.0, "{tag}: 前端 {ease}");
                            // ラペルの上の辺（ラペルの先 → 衿の終わり）は見返しのほうが長く、返りの分 + 0.2 mm まで
                            let top = dist(fe[n - 2], fe[n - 1]) - dist(be[n - 2], be[n - 1]);
                            assert!(
                                top > 0.9 && top <= lapel::TURN_LAPEL + 0.2,
                                "{tag}: 上の辺 {top}"
                            );
                            seen[peaked] += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(seen[0] > 1000 && seen[0] == seen[1], "{seen:?}");
}

#[test]
fn jacket_double_breasted_pockets() {
    // ダブルの前合わせとポケット（J-58）: 腰のポケットは重なりより脇の側に置き、収まらない号は幅の目安を付けて知らせる。
    // 胸ポケットはシングルのテーラードカラーと同じ所（重なりは折り返り止まりより下）
    let draft = |v: &Value| call_json(json!({"op": "draft", "garment": "jacket", "values": v}));
    let front = |d: &Value| -> Piece {
        piece_of(
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "FrontBodice")
                .unwrap(),
        )
        .unwrap()
    };
    let ext = lapel::DB_EXTENSION;
    let mut warned = 0;
    for (name, row) in jacket_rows() {
        let mut v = row.clone();
        v["tailored_collar"] = json!(1.0);
        v["pocket_width"] = json!(130.0);
        v["pocket_depth"] = json!(140.0);
        let single = draft(&v);
        v["double_breasted"] = json!(1.0);
        let d = draft(&v);
        assert_eq!(d["ok"], true, "{name} {d}");
        let f = front(&d);
        let marks = |f: &Piece| f.paths.iter().filter(|q| q.role == Role::Notch).count();
        let rows = lapel::DB_ROWS;
        // ボタンの印: シングルは仮の 4〜5 個の線、ダブルは 1 段 3 本
        let buttons1 = v["buttons"].as_f64().unwrap() as usize;
        match jacket_pocket_spot(&f, 130.0, 140.0, Some(ext)) {
            Some((x0, _, _)) => {
                assert!(x0 >= ext, "{name}");
                assert!(d["warnings"].as_array().unwrap().is_empty(), "{name}");
                assert_eq!(
                    marks(&f) + buttons1,
                    marks(&front(&single)) + 3 * rows,
                    "{name}"
                );
            }
            None => {
                warned += 1;
                let w = d["warnings"].as_array().unwrap();
                assert_eq!(w.len(), 1, "{name}");
                assert_eq!(w[0]["field"], "pocket_width", "{name}");
                assert!(
                    w[0]["reason"]
                        .as_str()
                        .unwrap()
                        .contains("以下にすると収まります"),
                    "{name} {}",
                    w[0]
                );
                // シングルでは収まる
                assert!(single["warnings"].as_array().unwrap().is_empty(), "{name}");
            }
        }
        // 胸ポケット（パッチ・箱）: 警告なしで、付け位置の印はシングルと同じ線
        for welt in [0.0, 1.0] {
            let mut v = row.clone();
            v["tailored_collar"] = json!(1.0);
            v["chest_pocket"] = json!(1.0);
            v["chest_welt"] = json!(welt);
            let single = draft(&v);
            v["double_breasted"] = json!(1.0);
            let d = draft(&v);
            assert_eq!(d["ok"], true, "{name} {d}");
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{name} {welt} {}",
                d["warnings"]
            );
            let (a, b) = (front(&single), front(&d));
            assert_eq!(a.paths.last(), b.paths.last(), "{name} {welt}");
        }
    }
    // 婦人の小さい号（5・7・9 号）だけ、幅 13 cm の腰のポケットが収まらない
    assert_eq!(warned, 3);
}

/// コートの meta（欄と号）。
fn coat_meta() -> (Value, Value) {
    let m = call_json(json!({"op": "meta"}));
    let find = |id: &str| {
        adult_sizes(
            m["garments"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == id)
                .unwrap()
                .clone(),
        )
    };
    (find("coat"), find("jacket"))
}

/// 号の値に欄の既定を足した値（ブラウザ版が送る形）。
fn coat_row_values(g: &Value, row: &Value, extra: &Value) -> Value {
    let mut v = json!({});
    for f in g["fields"].as_array().unwrap() {
        v[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    for (k, x) in row["values"].as_object().unwrap() {
        v[k] = x.clone();
    }
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

fn piece_pts(d: &Value, name: &str, role: &str) -> Vec<(f64, f64)> {
    d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap()["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == role)
        .flat_map(|p| p["pts"].as_array().unwrap().clone())
        .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
        .collect()
}

#[test]
fn coat_meta_is_the_jacket_with_coat_defaults() {
    // コート（C-01・C-03〜）: 欄はジャケットと同じ（名前・順・グループ）で、既定だけコートの値。号は婦人 6 + 紳士 5。
    // コートだけの欄は裾広がり（C-14）で、後ろのベンツのすぐ下・既定は 0
    let (c, j) = coat_meta();
    let at = c["fields"]
        .as_array()
        .unwrap()
        .iter()
        .position(|f| f["name"] == "hem_flare")
        .unwrap();
    let own = &c["fields"][at];
    assert_eq!(c["fields"][at - 1]["name"], "back_vent");
    assert_eq!(
        (&own["default"], &own["group"], &own["unit"]),
        (&json!(0.0), &json!("length"), &json!("mm"))
    );
    assert!(
        j["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["name"] != "hem_flare")
    );
    let cf: Vec<Value> = c["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["name"] != "hem_flare" && f["name"] != "coat_side_slit")
        .cloned()
        .collect();
    let (cf, jf) = (&cf, j["fields"].as_array().unwrap());
    assert_eq!(cf.len(), jf.len());
    let mut changed = Vec::new();
    for (a, b) in cf.iter().zip(jf) {
        assert_eq!(a["name"], b["name"]);
        assert_eq!(a["group"], b["group"]);
        assert_eq!(a["unit"], b["unit"]);
        if a["default"] != b["default"] {
            changed.push(a["name"].as_str().unwrap().to_string());
        }
    }
    let mut want: Vec<String> = COAT_DEFAULTS.iter().map(|(k, _)| k.to_string()).collect();
    changed.sort();
    want.sort();
    assert_eq!(changed, want);
    for (k, d) in COAT_DEFAULTS {
        let f = cf.iter().find(|f| f["name"] == k).unwrap();
        assert_eq!(f["default"], json!(d), "{k}");
    }
    assert_eq!(c["sizes"].as_array().unwrap().len(), 11);
    // 送られなかった欄には既定が当たる（空の値 = 既定をすべて送ったとき）
    let mut all = json!({});
    for f in cf {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("coat", json!({})), draft_with("coat", all));
    // 紳士の号（C-11）: ゆとり 22 cm・ウエストから下 68 cm・ダーツなし。袖は紳士のジャケットより 3 cm 長く、袖口は 4 cm 広い
    let rows = |g: &Value| -> Vec<Value> {
        g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["table"] == "m")
            .cloned()
            .collect()
    };
    for (a, b) in rows(&c).iter().zip(rows(&j)) {
        let (a, b) = (&a["values"], &b["values"]);
        assert_eq!(a["bust_ease"], json!(220.0));
        assert_eq!(a["below_waist"], json!(680.0));
        assert_eq!(a["dartless"], json!(1.0));
        assert!(a.get("buttons").is_none());
        assert!(a["hip_ease"].as_f64().unwrap() >= 180.0);
        assert_eq!(
            a["sleeve_length"].as_f64().unwrap(),
            b["sleeve_length"].as_f64().unwrap() + 30.0
        );
        assert_eq!(
            a["cuff_width"].as_f64().unwrap(),
            b["cuff_width"].as_f64().unwrap() + 40.0
        );
        for k in [
            "bust",
            "waist",
            "hip",
            "shoulder_width",
            "back_length",
            "neck",
        ] {
            assert_eq!(a[k], b[k], "{k}");
        }
    }
}

#[test]
fn coat_drafts_every_size_without_warnings() {
    // 既定と、完成形「チェスターコート」の作り・衿なし・ダブルで、婦人・紳士の全号が警告なし。
    // 布幅 110 cm・140 cm の配置図と、裏地・芯の配置図も作れる
    let (g, _) = coat_meta();
    let chester = json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0, "lining": 1.0,
        "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    let plain =
        json!({"tailored_collar": 0.0, "lapel_buttons": 0.0, "pocket_width": 160.0, "lining": 1.0});
    let double =
        json!({"double_breasted": 1.0, "lapel_peaked": 1.0, "lapel_buttons": 0.0, "lining": 1.0});
    for row in g["sizes"].as_array().unwrap() {
        for (i, extra) in [json!({}), chester.clone(), plain.clone(), double.clone()]
            .iter()
            .enumerate()
        {
            let v = coat_row_values(&g, row, extra);
            let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
            assert_eq!(d["ok"], true, "{} {i} {d}", row["name"]);
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{} {i} {}",
                row["name"],
                d["warnings"]
            );
            let has = |n: &str| {
                d["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["name"] == n)
            };
            assert_eq!(has("TailoredCollar"), i != 2, "{} {i}", row["name"]);
            assert_eq!(has("FrontJacketLining"), i != 0, "{} {i}", row["name"]);
            assert_eq!(has("UpperSleeve"), i == 1, "{} {i}", row["name"]);
            if i > 1 {
                continue;
            }
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true);
            for (w, lining, fus) in [
                (1100.0, false, false),
                (1400.0, false, false),
                (1100.0, true, false),
                (900.0, false, true),
            ] {
                if lining && i == 0 {
                    continue;
                }
                let mk = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": w,
                    "one_way": true, "lining": lining, "fusible": fus}),
                );
                assert_eq!(mk["ok"], true, "{} {i} {w} {mk}", row["name"]);
                let len = mk["length"].as_f64().unwrap();
                assert!(
                    len > 1000.0 && len < 4500.0,
                    "{} {i} {w} {len}",
                    row["name"]
                );
            }
        }
    }
}

#[test]
fn coat_length_buttons_pocket_and_vent_rules() {
    let (g, _) = coat_meta();
    let row = g["sizes"].as_array().unwrap()[2].clone();
    assert_eq!(row["name"], "9");
    let draft = |extra: Value| {
        call_json(
            json!({"op": "draft", "garment": "coat", "values": coat_row_values(&g, &row, &extra)}),
        )
    };
    // 丈（C-03）: 後ろ中心・脇の裾はウエストから 60 cm 下。脇は腰の高さから下がまっすぐ
    let d = draft(json!({"pocket_width": 160.0}));
    assert_eq!(d["ok"], true, "{d}");
    let st = piece_pts(&d, "FrontBodice", "Stitch");
    let side: Vec<&(f64, f64)> = st
        .iter()
        .filter(|q| q.1 == -200.0 || q.1 == -600.0)
        .collect();
    assert!(side.len() >= 3 && side.iter().all(|q| (q.0 - side[0].0).abs() < 1e-9));
    // ボタン（C-07）: 3 つボタンはウエストの前中心をまん中に 10 cm おき
    let ys = |d: &Value| -> Vec<f64> {
        let mut ys: Vec<f64> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "FrontBodice")
            .unwrap()["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["role"] == "Notch" && p["pts"][0][0] == json!(-2.0))
            .map(|p| p["pts"][0][1].as_f64().unwrap())
            .collect();
        ys.sort_by(f64::total_cmp);
        ys
    };
    let b = ys(&d);
    assert_eq!(b.len(), 3);
    assert!((b[2] - b[1] - 100.0).abs() < 1e-6 && (b[1] - b[0] - 100.0).abs() < 1e-6);
    // 衿なし・胸の高さから折り返す型（C-06）: 最後のボタンは腰の高さ（ウエストから 20 cm 下）で止まり、間隔は 15 cm 以下
    for extra in [
        json!({"tailored_collar": 0.0, "lapel_buttons": 0.0}),
        json!({"lapel_buttons": 0.0}),
    ] {
        let d = draft(extra);
        assert_eq!(d["ok"], true, "{d}");
        assert!(d["warnings"].as_array().unwrap().is_empty());
        let b = ys(&d);
        assert_eq!(b.len(), 5);
        assert!((b[0] + 200.0).abs() < 1e-6, "{b:?}");
        assert!(b.windows(2).all(|w| w[1] - w[0] <= 150.0), "{b:?}");
    }
    // 丈が短いときは今までどおり裾の 8 cm 上
    let d = draft(
        json!({"tailored_collar": 0.0, "lapel_buttons": 0.0, "below_waist": 200.0, "back_vent": 0.0}),
    );
    assert!(ys(&d)[0] > -200.0 + 50.0);
    // 腰のポケット（C-09）: 口はウエストから 10 cm 下（角の印は口の 3 mm 下から）
    let d = draft(json!({"pocket_width": 160.0}));
    let n = piece_pts(&d, "FrontBodice", "Notch");
    assert!(n.iter().any(|q| (q.1 + 103.0).abs() < 1e-6));
    assert!(!n.iter().any(|q| (q.1 + 63.0).abs() < 1e-6));
    let j = draft_with(
        "jacket",
        json!({"pocket_width": 130.0, "pocket_depth": 140.0}),
    );
    assert!(
        piece_pts(&j, "FrontBodice", "Notch")
            .iter()
            .any(|q| (q.1 + 63.0).abs() < 1e-6)
    );
    // ベンツ（C-10）: 腰の高さまで（丈 60 cm なら 40 cm まで）
    assert_eq!(draft(json!({"back_vent": 400.0}))["ok"], true);
    let e = draft(json!({"back_vent": 410.0}));
    assert_eq!(e["field"], "back_vent");
    assert!(
        e["reason"]
            .as_str()
            .unwrap()
            .contains("40.0 cm まで。ベンツ止まりはウエストの 20 cm 下まで"),
        "{e}"
    );
    // 207: 丈を短くして既定のベンツ（35 cm）が入らなくなったときは、丈のせいだと分かる文にして、直し方を両方書く
    let e = draft(json!({"below_waist": 500.0}));
    assert_eq!(e["field"], "back_vent");
    assert_eq!(
        e["reason"],
        "ベンツが今の丈には長すぎます（ウエストから下の丈 50.0 cm では 30.0 cm まで。ベンツ止まりはウエストの 20 cm 下まで）。ベンツの長さを 30.0 cm 以下か 0（なし）にするか、ウエストから下の丈を 55.0 cm 以上にしてください"
    );
    assert_eq!(
        draft(json!({"below_waist": 550.0}))["ok"],
        true,
        "文に書いた丈にすれば製図できる"
    );
    // 短すぎるベンツは今までどおり範囲の文
    assert!(
        draft(json!({"back_vent": 50.0}))["reason"]
            .as_str()
            .unwrap()
            .starts_with("ベンツの長さは 0（なし）か 10〜40.0 cm")
    );
    // 脇のスリットも同じ（丈 40 cm では 11 cm まで → 範囲の中の 20 cm は丈のせい）
    let e = draft(json!({"below_waist": 400.0, "back_vent": 0.0, "coat_side_slit": 200.0}));
    assert_eq!(e["field"], "coat_side_slit");
    let r = e["reason"].as_str().unwrap();
    assert!(
        r.starts_with(
            "脇のスリットが今の丈には長すぎます（ウエストから下の丈 40.0 cm では 11.0 cm まで"
        ) && r.ends_with("ウエストから下の丈を 49.0 cm 以上にしてください"),
        "{e}"
    );
    assert_eq!(draft(json!({"below_waist": 250.0}))["field"], "back_vent");
    // 丈と腰囲のゆとりの範囲（C-02）: コートは 90 cm・30 cm まで。ジャケットは今までどおり 40 cm・20 cm まで
    assert_eq!(
        draft(json!({"below_waist": 900.0, "back_vent": 700.0, "lining": 1.0}))["ok"],
        true
    );
    let e = draft(json!({"below_waist": 910.0}));
    assert_eq!(e["field"], "below_waist");
    assert!(e["reason"].as_str().unwrap().contains("5〜90 cm"), "{e}");
    assert_eq!(draft(json!({"hip_ease": 300.0}))["ok"], true);
    assert_eq!(draft(json!({"hip_ease": 310.0}))["field"], "hip_ease");
    for (k, x, msg) in [
        ("below_waist", 410.0, "5〜40 cm"),
        ("hip_ease", 210.0, "0〜20 cm"),
    ] {
        let e = call_json(json!({"op": "draft", "garment": "jacket", "values": {k: x}}));
        assert_eq!(e["field"], k);
        assert!(e["reason"].as_str().unwrap().contains(msg), "{e}");
    }
    // ジャケットのベンツの上限は今までどおり（ウエストの 2 cm 下まで）
    let e = call_json(json!({"op": "draft", "garment": "jacket", "values": {"back_vent": 210.0}}));
    assert!(
        e["reason"]
            .as_str()
            .unwrap()
            .contains("20.0 cm まで。ベンツ止まりはウエストの 2 cm 下まで"),
        "{e}"
    );
}

#[test]
fn coat_lining_and_fusing_follow_the_long_hem() {
    // 裏地（J-07〜 と同じ作り）: 前・後ろの裏地の裾は表の出来上がりの裾（ウエストから 60 cm 下）まで届き、
    // ベンツ 35 cm の芯の印（FUSE VENT）と裾の帯の印（FUSE HEM）が付く
    let (g, _) = coat_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({"lining": 1.0}));
        let below = v["below_waist"].as_f64().unwrap();
        let d = draft_with("coat", v);
        let low = |n: &str, role: &str| {
            piece_pts(&d, n, role)
                .iter()
                .map(|q| q.1)
                .fold(f64::MAX, f64::min)
        };
        let top = |n: &str, role: &str| {
            piece_pts(&d, n, role)
                .iter()
                .map(|q| q.1)
                .fold(f64::MIN, f64::max)
        };
        for (shell, lin) in [
            ("FrontBodice", "FrontJacketLining"),
            ("BackBodice", "BackJacketLining"),
        ] {
            let h = top(lin, "Stitch") - low(lin, "Stitch");
            assert!(h > below + 200.0, "{} {lin} {h}", row["name"]);
            let hs = top(shell, "Stitch") - low(shell, "Stitch");
            assert!(h <= hs + 1.0, "{} {lin} {h} {hs}", row["name"]);
        }
        let labels: Vec<String> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p["labels"].as_array().cloned().unwrap_or_default())
            .map(|l| {
                l["en"]
                    .as_str()
                    .or(l["text_en"].as_str())
                    .unwrap_or("")
                    .to_string()
            })
            .collect();
        assert!(
            labels.iter().any(|l| l.starts_with("FUSE VENT ")),
            "{} {labels:?}",
            row["name"]
        );
        assert!(
            labels.iter().any(|l| l.starts_with("FUSE HEM ")),
            "{} {labels:?}",
            row["name"]
        );
    }
}

/// パーツ `name` の役割 `role` の線を、線ごとの点の並びで。
fn piece_paths(d: &Value, name: &str, role: &str) -> Vec<Vec<(f64, f64)>> {
    d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no piece {name}"))["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == role)
        .map(|p| pts(&p["pts"]))
        .collect()
}

fn poly_len(v: &[(f64, f64)]) -> f64 {
    v.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

#[test]
fn coat_hem_flare_default_is_unchanged_and_jacket_refuses_it() {
    // 裾広がり（C-14）: 0（既定）は送らないときと同じ。ジャケットには欄がなく、送っても何も変わらない。
    // 範囲は 1〜10 cm、ウエストから下の丈は 45 cm 以上
    let chester = json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0, "lining": 1.0,
        "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    for base in [json!({}), chester] {
        let mut zero = base.clone();
        zero["hem_flare"] = json!(0.0);
        assert_eq!(draft_with("coat", base.clone()), draft_with("coat", zero));
        let mut j = base.clone();
        j["hem_flare"] = json!(60.0);
        assert_eq!(draft_with("jacket", base), draft_with("jacket", j));
    }
    for (v, field) in [
        (json!({"hem_flare": 5.0}), "hem_flare"),
        (json!({"hem_flare": 101.0}), "hem_flare"),
        (json!({"hem_flare": -20.0}), "hem_flare"),
        (
            json!({"hem_flare": 50.0, "below_waist": 440.0, "back_vent": 0.0}),
            "hem_flare",
        ),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
        assert_eq!(d["ok"], false, "{v}");
        assert_eq!(d["field"], field, "{v}");
    }
    let d = call_json(
        json!({"op": "draft", "garment": "coat", "values": {"hem_flare": 100.0, "below_waist": 450.0, "back_vent": 0.0}}),
    );
    assert_eq!(d["ok"], true, "{d}");
}

#[test]
fn coat_hem_flare_every_size_keeps_the_side_seams_matched() {
    // 裾広がり（C-14〜C-18）を婦人・紳士の全号 × 1・3・6・10 cm で、既定の作りと「チェスターコート」の作り（裏地つき）:
    // - 警告なし
    // - 前後の脇線は腰の高さまで元のまま、腰から下は「腰から裾まで」と同じ長さで外へ傾き、前後で 1 mm 以内に合う
    //   （出来上がり線も縫い代の元線も）
    // - 裾は脇で脇線に直角（±3°）に出て、中心へ向かって上がらず、後ろでは裾の高さより下がらない
    // - 裏地の脇・裾も付いてくる（脇は同じ傾き、裾は表の裾の 1 cm 上）。後ろの裾の芯の帯は脇の上がりの分だけ高い
    // - 腰のポケット・ベンツ・見返し・衿・袖は形が変わらない（製図の並びで右へずれるだけ）
    const N: usize = pattern_core::bodice::HEM_FLARE_STEPS;
    let (g, _) = coat_meta();
    let chester = json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0, "lining": 1.0,
        "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    // 線の形（左下の角を原点にした点の並び）
    let shape = |d: &Value, name: &str| -> Vec<Vec<(i64, i64)>> {
        let p = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap();
        let all: Vec<Vec<(f64, f64)>> = p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| pts(&q["pts"]))
            .collect();
        let x0 = all.iter().flatten().map(|q| q.0).fold(f64::MAX, f64::min);
        let y0 = all.iter().flatten().map(|q| q.1).fold(f64::MAX, f64::min);
        all.iter()
            .map(|v| {
                v.iter()
                    .map(|q| {
                        (
                            ((q.0 - x0) * 1e4).round() as i64,
                            ((q.1 - y0) * 1e4).round() as i64,
                        )
                    })
                    .collect()
            })
            .collect()
    };
    for row in g["sizes"].as_array().unwrap() {
        for (i, extra) in [json!({}), chester.clone()].iter().enumerate() {
            let v0 = coat_row_values(&g, row, extra);
            let below = v0["below_waist"].as_f64().unwrap();
            let seam = v0["seam_allowance"].as_f64().unwrap();
            let d0 = draft_with("coat", v0.clone());
            for flare in [10.0, 30.0, 60.0, 100.0] {
                let tag = format!("{} {i} {flare}", row["name"]);
                let mut v = v0.clone();
                v["hem_flare"] = json!(flare);
                let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
                assert_eq!(d["ok"], true, "{tag} {d}");
                assert!(
                    d["warnings"].as_array().unwrap().is_empty(),
                    "{tag} {}",
                    d["warnings"]
                );
                let drop = below - 200.0;
                let mut lens = Vec::new();
                for role in ["Stitch", "AllowanceBase"] {
                    for name in ["FrontBodice", "BackBodice"] {
                        let (a, b) = (piece_paths(&d, name, role), piece_paths(&d0, name, role));
                        let (side, side0) = (&a[4], &b[4]);
                        let n = side.len();
                        assert_eq!(n, side0.len(), "{tag}");
                        // 腰の高さまでは同じ形（後ろは右へずれているので、脇の上からの差で比べる）
                        for k in 0..n - 1 {
                            let (p, q) = (side[k], side0[k]);
                            assert!(
                                ((p.0 - side[0].0) - (q.0 - side0[0].0)).abs() < 1e-6
                                    && (p.1 - q.1).abs() < 1e-6,
                                "{tag} {name} {k}"
                            );
                        }
                        let (hip, end) = (side[n - 2], side[n - 1]);
                        assert!((hip.1 + 200.0).abs() < 1e-6, "{tag}");
                        assert!((end.0 - hip.0 - flare).abs() < 1e-6, "{tag} {name}");
                        let e = if role == "Stitch" {
                            0.0
                        } else {
                            v0["top_hem"].as_f64().unwrap() - seam
                        };
                        let l = (end.0 - hip.0).hypot(end.1 - hip.1);
                        assert!((l - (drop + e)).abs() < 1e-6, "{tag} {name} {l}");
                        assert!(
                            (poly_len(side) - poly_len(side0)).abs() < 1e-6,
                            "{tag} {name}"
                        );
                        lens.push(poly_len(side));
                        // 裾: 脇で直角、中心へ向かって上がらない
                        let hem = &a[5];
                        assert!((hem[0].0 - end.0).abs() < 1e-9 && (hem[0].1 - end.1).abs() < 1e-9);
                        if role == "Stitch" {
                            let (ux, uy) = ((end.0 - hip.0) / l, (end.1 - hip.1) / l);
                            let (hx, hy) = (hem[1].0 - hem[0].0, hem[1].1 - hem[0].1);
                            let cos = (ux * hx + uy * hy) / hx.hypot(hy);
                            assert!(cos.abs() < 3f64.to_radians().sin(), "{tag} {name} {cos}");
                            // カーブは脇から裾広がりの 2 倍ほどの幅で終わる
                            let back_to = hem.iter().rposition(|q| q.0 > end.0 - 2.0 * flare - 1.0);
                            assert!(back_to.is_some_and(|k| k >= N), "{tag} {name}");
                        }
                        let curve = &hem[..=N];
                        assert!(
                            curve
                                .windows(2)
                                .all(|w| w[1].0 < w[0].0 && w[1].1 <= w[0].1 + 1e-9),
                            "{tag} {name} {curve:?}"
                        );
                        if name == "BackBodice" {
                            let floor = -(below + e);
                            assert!(hem.iter().all(|q| q.1 >= floor - 1e-6), "{tag} {hem:?}");
                            assert!((curve[N].1 - floor).abs() < 1e-6, "{tag}");
                        }
                    }
                }
                assert!((lens[0] - lens[1]).abs() < 1.0, "{tag} {lens:?}");
                assert!((lens[2] - lens[3]).abs() < 1.0, "{tag} {lens:?}");
                // 形が変わるのは前後の身頃（と裏地）だけ
                for p in d["pieces"].as_array().unwrap() {
                    let name = p["name"].as_str().unwrap();
                    let same = shape(&d, name) == shape(&d0, name);
                    let body = matches!(
                        name,
                        "FrontBodice" | "BackBodice" | "FrontJacketLining" | "BackJacketLining"
                    );
                    assert_eq!(same, !body, "{tag} {name}");
                }
                // 前身頃のポケット・ダーツ・ボタン・合印と、後ろ中心（ベンツ）は元のまま
                for name in ["FrontBodice", "BackBodice"] {
                    for role in ["Dart", "Notch", "Grain"] {
                        let (a, b) = (piece_paths(&d, name, role), piece_paths(&d0, name, role));
                        let dx = if name == "BackBodice" { flare } else { 0.0 };
                        assert_eq!(a.len(), b.len(), "{tag} {name} {role}");
                        for (p, q) in a.iter().flatten().zip(b.iter().flatten()) {
                            assert!(
                                (p.0 - dx - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6,
                                "{tag} {name} {role}"
                            );
                        }
                    }
                    for k in 0..4 {
                        let (a, b) = (
                            &piece_paths(&d, name, "Stitch")[k],
                            &piece_paths(&d0, name, "Stitch")[k],
                        );
                        let dx = if name == "BackBodice" { flare } else { 0.0 };
                        assert!(
                            a.len() == b.len()
                                && a.iter().zip(b).all(|(p, q)| (p.0 - dx - q.0).abs() < 1e-6
                                    && (p.1 - q.1).abs() < 1e-6),
                            "{tag} {name} {k}"
                        );
                    }
                }
                let labels = |d: &Value, name: &str| -> Vec<String> {
                    d["pieces"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|p| p["name"] == name)
                        .unwrap()["labels"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|l| l["en"].as_str().unwrap_or("").to_string())
                        .collect()
                };
                // 後ろの裾の芯の帯: 脇の上がり（mm に切り上げ）の分だけ高い
                let rise = (drop - (drop * drop - flare * flare).sqrt()).ceil();
                let band = |d: &Value| -> f64 {
                    labels(d, "BackBodice")
                        .iter()
                        .find_map(|l| {
                            l.strip_prefix("FUSE HEM ")?
                                .strip_suffix(" MM")?
                                .parse()
                                .ok()
                        })
                        .unwrap()
                };
                assert_eq!(band(&d), band(&d0) + rise, "{tag}");
                if i == 0 {
                    continue;
                }
                // 裏地: 脇は表と同じ傾きで、裾は表の出来上がりの裾の 1 cm（縫い代）上。前後の脇の長さも合う
                let mut lin_len = Vec::new();
                for (shell, lin) in [
                    ("FrontBodice", "FrontJacketLining"),
                    ("BackBodice", "BackJacketLining"),
                ] {
                    let (s, l) = (
                        piece_paths(&d, shell, "Stitch"),
                        piece_paths(&d, lin, "Stitch"),
                    );
                    let (ss, ls) = (&s[4], &l[4]);
                    let (n, k) = (ss.len(), ls.len());
                    let slope = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) / (b.1 - a.1);
                    assert!(
                        (slope(ss[n - 2], ss[n - 1]) - slope(ls[k - 2], ls[k - 1])).abs() < 1e-6,
                        "{tag} {lin}"
                    );
                    assert!(
                        ((ss[n - 1].1 - ss[n - 2].1) - (ls[k - 1].1 - ls[k - 2].1) + seam).abs()
                            < 1e-6,
                        "{tag} {lin}"
                    );
                    lin_len.push(poly_len(ls));
                    // 裾のカーブの点は表の裾の点を縫い代の分だけ上げたもの（脇の端だけ脇線の上へ寄る）
                    let (sh, lh) = (&s[5], &l[5]);
                    let dy = lh[1].1 - sh[1].1;
                    for j in 1..=N {
                        assert!(
                            (lh[j].0 - sh[j].0).abs() < 1e-6
                                && (lh[j].1 - sh[j].1 - dy).abs() < 1e-6,
                            "{tag} {lin} {j}"
                        );
                    }
                    assert!(lh[0].0 > lh[1].0 && lh[0].1 >= lh[1].1, "{tag} {lin}");
                }
                assert!((lin_len[0] - lin_len[1]).abs() < 1.0, "{tag} {lin_len:?}");
                // 配置図（布幅 110・140 cm、裏地、芯）は 10 cm だけ確かめる
                if flare < 100.0 {
                    continue;
                }
                let r = call_json(
                    json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                );
                assert_eq!(r["ok"], true);
                for (w, lining, fus) in [
                    (1100.0, false, false),
                    (1400.0, false, false),
                    (1100.0, true, false),
                    (900.0, false, true),
                ] {
                    let mk = call_json(
                        json!({"op": "marker", "parts": r["parts"], "fabric_width": w,
                        "one_way": true, "lining": lining, "fusible": fus}),
                    );
                    assert_eq!(mk["ok"], true, "{tag} {w} {mk}");
                }
            }
        }
    }
}

#[test]
fn coat_hem_flare_does_not_add_overlaps_in_the_draft_layout() {
    // 裾広がり（C-18）: 製図の並びで、後ろ身頃の列を裾広がりの分、袖・衿の列をその 2 倍だけ右へずらすので、
    // 裁ち線の外枠どうしの重なりは、まっすぐなときより増えない（3 mm まで）
    let (g, _) = coat_meta();
    let overlaps = |v: &Value| -> Vec<(String, String, f64)> {
        let d = draft_with("coat", v.clone());
        let r = render_of(&d);
        let bb: Vec<(String, [f64; 4])> = r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let c = pts(&p["cut"]);
                let f = |i: usize, lo: bool| {
                    c.iter().map(|q| if i == 0 { q.0 } else { q.1 }).fold(
                        if lo { f64::MAX } else { f64::MIN },
                        |a, b| {
                            if lo { a.min(b) } else { a.max(b) }
                        },
                    )
                };
                (
                    p["name"].as_str().unwrap().to_string(),
                    [f(0, true), f(1, true), f(0, false), f(1, false)],
                )
            })
            .collect();
        let mut out = Vec::new();
        for i in 0..bb.len() {
            for j in i + 1..bb.len() {
                let (a, b) = (bb[i].1, bb[j].1);
                let (w, h) = (
                    a[2].min(b[2]) - a[0].max(b[0]),
                    a[3].min(b[3]) - a[1].max(b[1]),
                );
                if w > 0.0 && h > 0.0 {
                    out.push((bb[i].0.clone(), bb[j].0.clone(), w));
                }
            }
        }
        out
    };
    let rows = g["sizes"].as_array().unwrap();
    for row in [&rows[0], &rows[2], &rows[5], &rows[6], &rows[10]] {
        for extra in [
            json!({}),
            json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0, "lining": 1.0,
                "two_piece_sleeve": 1.0, "sleeve_vent": 90.0}),
            json!({"tailored_collar": 0.0, "lapel_buttons": 0.0, "pocket_width": 160.0, "pocket_flap": 1.0, "lining": 1.0}),
            json!({"double_breasted": 1.0, "lining": 1.0, "hip_ease": 300.0, "below_waist": 900.0}),
        ] {
            let v0 = coat_row_values(&g, row, &extra);
            let base = overlaps(&v0);
            let mut v = v0.clone();
            v["hem_flare"] = json!(100.0);
            for (a, b, w) in overlaps(&v) {
                let was = base
                    .iter()
                    .find(|x| x.0 == a && x.1 == b)
                    .map_or(0.0, |x| x.2);
                // まっすぐなときに袖の列が身頃に重なる組み合わせ（腰のゆとり 30 cm）は、205 から
                // まっすぐな側だけ右へずれる（J-66）ので、外枠ではなく裁ち線そのものが交わらないことを見る
                let ok = w <= was + 3.0 || {
                    let r = render_of(&draft_with("coat", v.clone()));
                    let cut = |n: &str| {
                        let p = r["parts"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|p| p["name"] == n);
                        pts(&p.unwrap()["cut"])
                    };
                    !cuts_cross(&cut(&a), &cut(&b))
                };
                assert!(ok, "{} {extra}: {a} {b} {w} {was}", row["name"]);
            }
        }
    }
}

/// 腰のポケットのフラップ（J-63・J-64）を試す作り: (アイテム, 足す値, ダブルか)。
fn hip_flap_cases() -> Vec<(&'static str, Value, bool)> {
    let full =
        json!({"lining": 1.0, "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    let with = |extra: Value| {
        let mut v = full.clone();
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    vec![
        (
            "jacket",
            json!({"pocket_width": 130.0, "pocket_depth": 140.0}),
            false,
        ),
        (
            "jacket",
            with(
                json!({"pocket_width": 130.0, "pocket_depth": 140.0, "back_vent": 180.0,
                "tailored_collar": 1.0, "lapel_buttons": 2.0, "pocket_round": 1.0, "chest_pocket": 1.0}),
            ),
            false,
        ),
        (
            "jacket",
            with(
                json!({"pocket_width": 100.0, "pocket_depth": 140.0, "back_vent": 180.0,
                "tailored_collar": 1.0, "lapel_peaked": 1.0, "double_breasted": 1.0}),
            ),
            true,
        ),
        ("coat", json!({"pocket_width": 130.0}), false),
        (
            "coat",
            with(json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0})),
            false,
        ),
        (
            "coat",
            with(json!({"pocket_width": 160.0, "hem_flare": 60.0, "pocket_round": 1.0})),
            false,
        ),
        (
            "coat",
            with(json!({"pocket_width": 130.0, "double_breasted": 1.0, "hem_flare": 100.0})),
            true,
        ),
    ]
}

#[test]
fn hip_flap_default_is_unchanged_and_needs_the_pocket() {
    // 腰のポケットのフラップ（J-63）: 欄はジャケットとコートだけ（ポケット深さのすぐ下、既定 0）。0 は送らないときと同じ。
    // ポケット幅が 0 のままでは使えない。ほかのアイテムは値を送っても変わらない
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let id = g["id"].as_str().unwrap();
        let names: Vec<&str> = g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        let at = names.iter().position(|n| *n == "hip_flap");
        if id == "jacket" || id == "coat" {
            let at = at.unwrap_or_else(|| panic!("{id}"));
            assert_eq!(names[at - 1], "pocket_depth", "{id}");
            let f = &g["fields"][at];
            assert_eq!(f["default"], 0.0, "{id}");
            assert_eq!(f["unit"], "flag", "{id}");
            assert_eq!(f["group"], "pocket", "{id}");
        } else {
            assert!(at.is_none(), "{id}");
            let d = call_json(json!({"op": "draft", "garment": id, "values": {}}));
            let d1 = call_json(json!({"op": "draft", "garment": id, "values": {"hip_flap": 1.0}}));
            assert_eq!(d, d1, "{id}");
        }
    }
    for (id, extra, _) in hip_flap_cases() {
        let mut zero = extra.clone();
        zero["hip_flap"] = json!(0.0);
        assert_eq!(
            draft_with(id, extra.clone()),
            draft_with(id, zero),
            "{id} {extra}"
        );
    }
    for id in ["jacket", "coat"] {
        let d = call_json(json!({"op": "draft", "garment": id, "values": {"hip_flap": 1.0}}));
        assert_eq!(d["ok"], false, "{id}");
        assert_eq!(d["field"], "hip_flap", "{id}");
    }
    assert_eq!(pattern_core::marker::cut_counts("HipFlap"), (4, false));
    assert_eq!(
        pattern_core::marker::fusible_counts("HipFlap"),
        Some((2, false))
    );
}

#[test]
fn hip_flap_every_size() {
    // 腰のポケットのフラップ（J-63・J-64）を婦人・紳士の全号 × ジャケットとコートの作り（完成形の値・ダブル・裾広がり）で:
    // - 警告なし（フラップなしでも、ありでも）
    // - フラップのパーツは 1 つ（裁つのは 4 枚、芯は 2 枚）で、幅 = ポケット幅 + 6 mm、高さ = 5.5 cm × 倍率
    // - 前身頃には付け線の印が 2 本だけ増える（ポケットの印のすぐ後）。高さは口から 1.5 cm × 倍率 上、
    //   端はポケットの口の端の 3 mm 外（脇の側は、付け線でのダーツの幅の分だけ脇へ）で、脇の縫い目から 8 mm 以上
    // - ほかのパーツと、シングルの前身頃のほかの線は変わらない（ダブルはポケットが 3 mm まで脇へ寄る）
    // - 製図・ネスト図（表地・芯）まで通る
    let (coat, jacket) = coat_meta();
    let mut n = 0;
    for (id, extra, double) in hip_flap_cases() {
        let g = if id == "coat" { &coat } else { &jacket };
        for row in g["sizes"].as_array().unwrap() {
            let tag = format!("{id} {} {} {extra}", row["table"], row["name"]);
            let v0 = coat_row_values(g, row, &extra);
            let w = v0["pocket_width"].as_f64().unwrap();
            let k = (w / 130.0).clamp(0.8, 1.2);
            let d0 = draft_with(id, v0.clone());
            assert!(
                d0["warnings"].as_array().unwrap().is_empty(),
                "{tag} {}",
                d0["warnings"]
            );
            let mut v = v0.clone();
            v["hip_flap"] = json!(1.0);
            let d = draft_with(id, v);
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{tag} {}",
                d["warnings"]
            );
            let (p0, p) = (
                d0["pieces"].as_array().unwrap(),
                d["pieces"].as_array().unwrap(),
            );
            assert_eq!(p.len(), p0.len() + 1, "{tag}");
            // フラップのパーツ
            let fs = piece_paths(&d, "HipFlap", "Stitch");
            assert_eq!(fs.len(), 1, "{tag}");
            let span = |v: &[(f64, f64)], i: usize| {
                let c = |q: &(f64, f64)| if i == 0 { q.0 } else { q.1 };
                v.iter().map(c).fold(f64::MIN, f64::max) - v.iter().map(c).fold(f64::MAX, f64::min)
            };
            assert!((span(&fs[0], 0) - (w + 6.0)).abs() < 1e-6, "{tag}");
            assert!((span(&fs[0], 1) - 55.0 * k).abs() < 1e-6, "{tag}");
            // ポケットのパーツの出来上がりの幅はポケット幅のまま
            let pk: Vec<(f64, f64)> = piece_paths(&d, "Pocket", "Stitch")
                .into_iter()
                .flatten()
                .collect();
            assert!((span(&pk, 0) - w).abs() < 1e-6, "{tag}");
            // ほかのパーツは同じ（前身頃は別に見る）
            for q0 in p0 {
                let name = q0["name"].as_str().unwrap();
                let q = p.iter().find(|q| q["name"] == name).unwrap();
                if name != "FrontBodice" {
                    assert_eq!(q, q0, "{tag} {name}");
                }
            }
            // 前身頃: 合印が 2 本増える
            let (m0, m1) = (
                piece_paths(&d0, "FrontBodice", "Notch"),
                piece_paths(&d, "FrontBodice", "Notch"),
            );
            assert_eq!(m1.len(), m0.len() + 2, "{tag}");
            let front = |d: &Value| {
                d["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|q| q["name"] == "FrontBodice")
                    .unwrap()
                    .clone()
            };
            let (f0, f1) = (front(&d0), front(&d));
            let (a0, a1) = (
                f0["paths"].as_array().unwrap(),
                f1["paths"].as_array().unwrap(),
            );
            // ポケットの印（口の左の角・右の角・底のまん中の 3 本）は、ポケットなしの前身頃と違い始める所から
            let mut nv = v0.clone();
            nv["pocket_width"] = json!(0.0);
            let base = front(&draft_with(id, nv));
            let b0 = base["paths"].as_array().unwrap();
            assert_eq!(a0.len(), b0.len() + 3, "{tag}");
            let first = (0..b0.len()).find(|&i| a0[i] != b0[i]).unwrap_or(b0.len());
            let chest = b0.len() - first;
            let line = |a: &Vec<Value>, i: usize| pts(&a[i]["pts"]);
            let (pl, pr) = (line(a1, first), line(a1, first + 1));
            let (fl, fr) = (line(a1, first + 3), line(a1, first + 4));
            // その後の線（胸ポケットの印）はそのまま後ろへ
            for i in 0..chest {
                assert_eq!(a1[first + 5 + i], a0[first + 3 + i], "{tag}");
            }
            if double {
                // ダブル: ポケットは 3 mm まで脇へ寄る
                let dx = pl[1].0 - line(a0, first)[1].0;
                assert!((-1e-9..=3.0 + 1e-9).contains(&dx), "{tag} {dx}");
                // フラップの前中心の側の端は重なり（前中心から 6 cm）の外
                assert!(fl[0].0 >= 60.0 - 1e-9, "{tag} {}", fl[0].0);
            } else {
                for i in 0..first + 3 {
                    assert_eq!(a1[i], a0[i], "{tag} {i}");
                }
            }
            // 印の形: 付け線の高さから下へ 6 mm の縦の線
            let mouth = pl[1].1 + 3.0;
            for t in [&fl, &fr] {
                assert_eq!(t.len(), 2, "{tag}");
                assert!((t[0].1 - (mouth + 15.0 * k)).abs() < 1e-6, "{tag}");
                assert!(
                    (t[0].0 - t[1].0).abs() < 1e-9 && (t[0].1 - t[1].1 - 6.0).abs() < 1e-9,
                    "{tag}"
                );
            }
            // 端: 左はポケットの口の左端の 3 mm 外、右は口の右端の 3 mm 外（付け線のほうがダーツが広い分、3 mm まで脇へ）
            assert!((fl[0].0 - (pl[1].0 - 3.0 - 3.0)).abs() < 1e-6, "{tag}");
            let over = fr[0].0 - (pr[1].0 + 3.0 + 3.0);
            assert!((-1e-6..=15.0).contains(&over), "{tag} {over}");
            // 縫ったあとのフラップの幅（印の間 − 付け線でのダーツの幅）= フラップのパーツの幅 = ポケット幅 + 6 mm
            let dart: Vec<(f64, f64)> = piece_paths(&d, "FrontBodice", "Dart")
                .into_iter()
                .flatten()
                .collect();
            let tip = dart.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
            let wide = dart.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0));
            let dwf = match (tip, wide) {
                (Some(t), Some(m)) if fr[0].1 > t.1 && m.1 > t.1 => {
                    2.0 * (m.0 - t.0) * ((fr[0].1 - t.1) / (m.1 - t.1)).min(1.0)
                }
                _ => 0.0,
            };
            let gap = fr[0].0 - fl[0].0;
            assert!((gap - dwf - (w + 6.0)).abs() < 1e-6, "{tag} {gap} {dwf}");
            assert!((gap - dwf - span(&fs[0], 0)).abs() < 1e-6, "{tag}");
            // 脇の縫い目から 8 mm 以上（付け線の高さの、出来上がり線のいちばん脇の側）
            let st: Vec<(f64, f64)> = pts(&render_of(&d)["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["name"] == "FrontBodice")
                .unwrap()["stitch"]);
            let fy = fr[0].1;
            let side = (0..st.len())
                .filter_map(|i| {
                    let (a, b) = (st[i], st[(i + 1) % st.len()]);
                    ((a.1 > fy) != (b.1 > fy)).then(|| a.0 + (fy - a.1) / (b.1 - a.1) * (b.0 - a.0))
                })
                .fold(f64::MIN, f64::max);
            assert!(side - fr[0].0 >= 8.0 - 1e-6, "{tag} {}", side - fr[0].0);
            // ネスト図（表地 4 枚・芯 2 枚）
            if n % 4 == 0 {
                let r = call_json(
                    json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                );
                assert_eq!(r["ok"], true, "{tag}");
                for (fus, count) in [(false, 4), (true, 2)] {
                    let mk = call_json(
                        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1400.0,
                        "one_way": false, "lining": false, "fusible": fus}),
                    );
                    assert_eq!(mk["ok"], true, "{tag} {fus} {}", mk["reason"]);
                    let c = mk["placed"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|q| q["name"] == "HipFlap")
                        .count();
                    assert_eq!(c, count, "{tag} {fus}");
                }
            }
            n += 1;
        }
    }
    assert!(n >= 7 * 11, "{n}");
}

#[test]
fn hip_flap_that_does_not_fit_warns_with_a_width_hint() {
    // フラップ（J-64）で収まらなくなる所: ダブルで幅 13 cm の婦人 11 号は、フラップなしなら収まり、フラップつきは
    // 印を付けずに収まる幅を知らせる（フラップのパーツは作る）
    let (_, jacket) = coat_meta();
    let row = jacket["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "11")
        .unwrap();
    let extra = json!({"pocket_width": 130.0, "pocket_depth": 140.0, "tailored_collar": 1.0, "double_breasted": 1.0});
    let v0 = coat_row_values(&jacket, row, &extra);
    let d0 = draft_with("jacket", v0.clone());
    assert!(
        d0["warnings"].as_array().unwrap().is_empty(),
        "{}",
        d0["warnings"]
    );
    let mut v = v0.clone();
    v["hip_flap"] = json!(1.0);
    let d = draft_with("jacket", v.clone());
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0]["field"], "pocket_width");
    let reason = w[0]["reason"].as_str().unwrap();
    assert!(
        reason.contains("腰のポケットとフラップ") && reason.contains("幅を 12 cm 以下"),
        "{reason}"
    );
    assert_eq!(marks(&d, "FrontBodice"), marks(&d0, "FrontBodice") - 3);
    assert!(
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "HipFlap")
    );
    v["pocket_width"] = json!(120.0);
    assert!(
        draft_with("jacket", v)["warnings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn coat_side_slit_default_is_unchanged_and_the_rules_refuse_bad_values() {
    // 脇のスリット（C-21）: コートだけの欄で、裾広がりのすぐ下・既定は 0。0 は送らないときと同じで、
    // ジャケットには欄がなく、送っても何も変わらない
    let (c, j) = coat_meta();
    let fields = c["fields"].as_array().unwrap();
    let at = fields
        .iter()
        .position(|f| f["name"] == "coat_side_slit")
        .unwrap();
    assert_eq!(fields[at - 1]["name"], "hem_flare");
    assert_eq!(
        (
            &fields[at]["default"],
            &fields[at]["group"],
            &fields[at]["unit"]
        ),
        (&json!(0.0), &json!("length"), &json!("mm"))
    );
    assert!(
        j["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["name"] != "coat_side_slit")
    );
    let chester = json!({"pocket_width": 160.0, "chest_pocket": 1.0, "chest_welt": 1.0, "lining": 1.0,
        "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    for base in [json!({}), chester] {
        let mut zero = base.clone();
        zero["coat_side_slit"] = json!(0.0);
        assert_eq!(draft_with("coat", base.clone()), draft_with("coat", zero));
        let mut jv = base.clone();
        jv["coat_side_slit"] = json!(250.0);
        assert_eq!(draft_with("jacket", base), draft_with("jacket", jv));
    }
    // 範囲は 10〜40 cm で、見返しの上の端（止まりの 4 cm 上）は腰の高さの 5 cm 下まで（丈 60 cm なら 31 cm まで）。
    // 裾広がりとは一緒に使えない。腰のポケット（口は 10 cm 下、深さ 18 cm）の底の 2 cm 下まで（26 cm まで）
    for v in [
        json!({"coat_side_slit": 90.0}),
        json!({"coat_side_slit": 311.0}),
        json!({"coat_side_slit": -100.0}),
        json!({"coat_side_slit": 401.0, "below_waist": 900.0}),
        json!({"coat_side_slit": 200.0, "hem_flare": 60.0}),
        json!({"coat_side_slit": 100.0, "below_waist": 380.0, "back_vent": 0.0}),
        json!({"coat_side_slit": 261.0, "pocket_width": 160.0}),
        json!({"coat_side_slit": 150.0, "pocket_width": 130.0, "pocket_depth": 300.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
        assert_eq!(d["ok"], false, "{v}");
        assert_eq!(d["field"], "coat_side_slit", "{v} {d}");
    }
    for v in [
        json!({"coat_side_slit": 100.0}),
        json!({"coat_side_slit": 310.0}),
        json!({"coat_side_slit": 400.0, "below_waist": 900.0}),
        json!({"coat_side_slit": 100.0, "below_waist": 390.0, "back_vent": 0.0}),
        json!({"coat_side_slit": 260.0, "pocket_width": 160.0, "hip_flap": 1.0}),
    ] {
        let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
        assert_eq!(d["ok"], true, "{v} {d}");
        assert!(d["warnings"].as_array().unwrap().is_empty(), "{v} {d}");
    }
}

#[test]
fn coat_side_slit_every_size_matches_front_and_back_and_the_lining_clears_it() {
    // 脇のスリット（C-21〜C-25）を婦人・紳士の全号 × 10・20・26 cm（ポケットなしは 31 cm も）で、
    // 既定の作りと「チェスターコート」の作り（腰のポケット・フラップ・裏地・ベンツつき）:
    // - 警告なし。出来上がり線はどのパーツも変わらない（製図の並びで右へずれるだけ）
    // - スリット止まりの合印は前後とも裾から同じ長さ（1 mm 以内。実際は同じ値）
    // - 見返しは縫い代の元線だけに付き、脇線で折り返すと自分の身頃の裾の折り代に重なる（前後・左右で鏡の形）
    // - 裏地の脇は、見返しを折り返した形に切り欠いてあり、スリット止まりより下では脇から 4 cm 以上内にある
    // - 見返しは腰のポケットの底の 2 cm 下より下、ベンツの持ち出しから 10 cm 以上離れる
    // - 後ろ身頃に芯の印（FUSE SLIT）が付き、芯の配置図も作れる
    const E: f64 = SIDE_SLIT_EXT;
    let (g, _) = coat_meta();
    let chester = json!({"pocket_width": 160.0, "hip_flap": 1.0, "chest_pocket": 1.0, "chest_welt": 1.0,
        "lining": 1.0, "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0});
    let rel = |d: &Value, name: &str| -> Vec<Vec<(i64, i64)>> {
        let all = piece_paths(d, name, "Stitch");
        let x0 = all.iter().flatten().map(|q| q.0).fold(f64::MAX, f64::min);
        let y0 = all.iter().flatten().map(|q| q.1).fold(f64::MAX, f64::min);
        all.iter()
            .map(|v| {
                v.iter()
                    .map(|q| {
                        (
                            ((q.0 - x0) * 1e4).round() as i64,
                            ((q.1 - y0) * 1e4).round() as i64,
                        )
                    })
                    .collect()
            })
            .collect()
    };
    let area = |v: &[(f64, f64)]| -> f64 {
        (0..v.len())
            .map(|i| {
                let (a, b) = (v[i], v[(i + 1) % v.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let mut drafted = 0;
    for row in g["sizes"].as_array().unwrap() {
        for (i, extra) in [json!({}), chester.clone()].iter().enumerate() {
            let v0 = coat_row_values(&g, row, extra);
            let seam = v0["seam_allowance"].as_f64().unwrap();
            let top_hem = v0["top_hem"].as_f64().unwrap();
            let below = v0["below_waist"].as_f64().unwrap();
            let d0 = draft_with("coat", v0.clone());
            let lens: &[f64] = if i == 0 {
                &[100.0, 200.0, 260.0, 310.0]
            } else {
                &[100.0, 200.0, 260.0]
            };
            for &slit in lens {
                let tag = format!("{} {i} {slit}", row["name"]);
                let mut v = v0.clone();
                v["coat_side_slit"] = json!(slit);
                let d = call_json(json!({"op": "draft", "garment": "coat", "values": v}));
                assert_eq!(d["ok"], true, "{tag} {d}");
                assert!(
                    d["warnings"].as_array().unwrap().is_empty(),
                    "{tag} {}",
                    d["warnings"]
                );
                drafted += 1;
                // 出来上がり線は、裏地の前後を除いてどのパーツも同じ形
                let names = |d: &Value| -> Vec<String> {
                    d["pieces"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p["name"].as_str().unwrap().to_string())
                        .collect()
                };
                assert_eq!(names(&d), names(&d0), "{tag}");
                for n in names(&d) {
                    if n != "FrontJacketLining" && n != "BackJacketLining" {
                        assert_eq!(rel(&d, &n), rel(&d0, &n), "{tag} {n}");
                    }
                }
                let stop_y = -below + slit;
                let mut measured = Vec::new();
                for name in ["FrontBodice", "BackBodice"] {
                    let (st, ab) = (
                        piece_paths(&d, name, "Stitch"),
                        piece_paths(&d, name, "AllowanceBase"),
                    );
                    let ab0 = piece_paths(&d0, name, "AllowanceBase");
                    let side = &st[4];
                    let end = side[side.len() - 1];
                    // スリット止まりの合印（最後の合印。脇線から内へ 5 mm）
                    let found: Vec<Vec<(f64, f64)>> = piece_paths(&d, name, "Notch")
                        .into_iter()
                        .filter(|q| {
                            q.len() == 2 && (q[0].0 - (end.0 - 0.1)).abs() < 1e-6 && q[0].1 < -200.0
                        })
                        .collect();
                    assert_eq!(found.len(), 1, "{tag} {name}");
                    let notch = &found[0];
                    assert!((notch[1].0 - (end.0 - 5.1)).abs() < 1e-6, "{tag} {name}");
                    assert!((notch[0].1 - stop_y).abs() < 1e-6, "{tag} {name}");
                    measured.push(notch[0].1 - end.1);
                    // 見返し: 止まりの 4 cm 上で脇線を離れ、45° で 4 cm 外へ出て、裾の折り代の下端まで
                    let (a, a0) = (&ab[4], &ab0[4]);
                    let n = a.len();
                    assert_eq!(n, a0.len() + 3, "{tag} {name}");
                    let low = a[n - 1];
                    assert!((low.0 - end.0).abs() < 1e-6, "{tag} {name}");
                    assert!((low.1 - (end.1 - (top_hem - seam))).abs() < 1e-6);
                    let want = [(end.0, stop_y + E), (end.0 + E, stop_y)];
                    for (p, q) in a[n - 4..n - 2].iter().zip(want) {
                        assert!(
                            (p.0 - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6,
                            "{tag} {name}"
                        );
                    }
                    // 下の角は、裾の折り代の線（縫い代の元線の裾）を脇線で折り返した所
                    let hem = &ab[5];
                    let shift = end.0 - a0[a0.len() - 1].0;
                    assert_eq!(hem.len(), ab0[5].len(), "{tag} {name}");
                    for (p, q) in hem.iter().zip(&ab0[5]) {
                        assert!(
                            (p.0 - q.0 - shift).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6,
                            "{tag} {name}"
                        );
                    }
                    let t = E / (hem[0].0 - hem[1].0);
                    let on_hem = hem[0].1 + t * (hem[1].1 - hem[0].1);
                    let corner = a[n - 2];
                    assert!((corner.0 - (end.0 + E)).abs() < 1e-6, "{tag} {name}");
                    assert!((corner.1 - on_hem).abs() < 1e-6, "{tag} {name}");
                    // 見返しの上の端は腰の高さ（−200）の 5 cm 下より下（脇がまっすぐな所）
                    assert!(stop_y + E <= -250.0 + 1e-6, "{tag}");
                    assert!((side[side.len() - 2].0 - end.0).abs() < 1e-6, "{tag}");
                }
                assert!(
                    (measured[0] - measured[1]).abs() < 1.0,
                    "{tag} {measured:?}"
                );
                assert!((measured[0] - slit).abs() < 1e-6, "{tag} {measured:?}");
                // 腰のポケットの底（口は 10 cm 下）の 2 cm 下より下
                let (pw, pd) = (
                    v0["pocket_width"].as_f64().unwrap(),
                    v0["pocket_depth"].as_f64().unwrap(),
                );
                if pw > 0.0 {
                    assert!(stop_y + E <= -100.0 - pd - 20.0 + 1e-6, "{tag}");
                }
                // ベンツの持ち出し（後ろ中心から外へ）と、折り返した見返し（脇から 4 cm + 縫い代 内）は 10 cm 以上離れる
                let back = piece_paths(&d, "BackBodice", "Stitch");
                let (cbx, sx) = (back[0][back[0].len() - 1].0, back[4][back[4].len() - 1].0);
                assert!(sx - E - seam - cbx > 100.0, "{tag}");
                // 後ろ身頃の芯の印（幅は見返し + 縫い代 + 1 cm、高さは折り代 + 長さ + 見返し + 1 cm）
                let labels: Vec<String> = d["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["name"] == "BackBodice")
                    .flat_map(|p| p["labels"].as_array().cloned().unwrap_or_default())
                    .map(|l| l["en"].as_str().unwrap_or("").to_string())
                    .collect();
                let want = format!(
                    "FUSE SLIT {:.0} {:.0} MM",
                    E + seam + 10.0,
                    top_hem + slit + E + 10.0
                );
                assert!(labels.contains(&want), "{tag} {labels:?}");
                // 裏地: 脇を見返しの形に切り欠く
                if i == 1 {
                    for (shell, lin) in [
                        ("FrontBodice", "FrontJacketLining"),
                        ("BackBodice", "BackJacketLining"),
                    ] {
                        let (l, l0, s) = (
                            piece_paths(&d, lin, "Stitch"),
                            piece_paths(&d0, lin, "Stitch"),
                            piece_paths(&d, shell, "Stitch"),
                        );
                        let (side, side0) = (&l[4], &l0[4]);
                        let n = side.len();
                        assert_eq!(n, side0.len() + 2, "{tag} {lin}");
                        let dy = side[1].1 - s[4][1].1; // ウエストの脇の点どうしの差（裏地は下に置く）
                        let x = side[n - 4].0;
                        assert!(
                            (x - side0[side0.len() - 1].0 - (side[1].0 - side0[1].0)).abs() < 1e-6
                        );
                        let want = [(x, stop_y + E + dy), (x - E, stop_y + dy)];
                        for (p, q) in side[n - 3..n - 1].iter().zip(want) {
                            assert!(
                                (p.0 - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6,
                                "{tag} {lin} {p:?} {q:?}"
                            );
                        }
                        // 裾の線は表の出来上がりの裾の 1 cm（縫い代）上のまま、脇の端だけ 4 cm 内から始まる
                        let (hem, hem0) = (&l[5], &l0[5]);
                        assert_eq!(hem[0], side[n - 1], "{tag} {lin}");
                        assert!((hem[0].0 - (x - E)).abs() < 1e-6, "{tag} {lin}");
                        let (p, q) = (hem0[0], hem0[1]);
                        let k = (q.1 - p.1) / (q.0 - p.0);
                        let dx = side[1].0 - side0[1].0;
                        assert!(
                            (hem[0].1 - (p.1 + k * (hem[0].0 - dx - p.0))).abs() < 1e-6,
                            "{tag} {lin}"
                        );
                        // スリット止まりより下では、裏地の出来上がり線はどこも脇から 4 cm 以上内
                        for q in l.iter().flatten() {
                            assert!(
                                q.1 >= stop_y + dy - 1e-6 || q.0 <= x - E + 1e-6,
                                "{tag} {lin} {q:?}"
                            );
                        }
                        // 切り欠いた分だけ裏地は小さくなる（三角 + 帯）
                        let r = render_of(&d);
                        let r0 = render_of(&d0);
                        let cut = |r: &Value| {
                            let p = r["parts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .find(|p| p["name"] == lin)
                                .unwrap();
                            pts(&p["cut"])
                        };
                        let (c, c0) = (cut(&r), cut(&r0));
                        let less = area(&c0) - area(&c);
                        let band = E * (slit - seam);
                        assert!(
                            less > band && less < band + E * E + 400.0,
                            "{tag} {lin} {less} {band}"
                        );
                        // 裁ち線も、スリット止まりより下では脇から 3 cm（4 cm − 縫い代）以上内
                        let cx = c.iter().map(|q| q.0).fold(f64::MIN, f64::max);
                        let cx0 = c0.iter().map(|q| q.0).fold(f64::MIN, f64::max);
                        assert!((cx - cx0 - dx).abs() < 1e-3 || cx - dx < cx0, "{tag} {lin}");
                        for q in &c {
                            assert!(
                                q.1 >= stop_y + dy - 1e-6 || q.0 <= x - E + seam + 1e-3,
                                "{tag} {lin} cut {q:?}"
                            );
                        }
                    }
                }
                // 芯・裏地・表の配置図が作れる（幅 26 cm のいちばん長いスリットと、既定の作りの 1 つで）
                if slit == 260.0 {
                    let r = call_json(
                        json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
                    );
                    assert_eq!(r["ok"], true, "{tag}");
                    for (w, lining, fus) in [
                        (1400.0, false, false),
                        (1100.0, true, false),
                        (900.0, false, true),
                    ] {
                        if lining && i == 0 {
                            continue;
                        }
                        let mk = call_json(
                            json!({"op": "marker", "parts": r["parts"], "fabric_width": w,
                            "one_way": true, "lining": lining, "fusible": fus}),
                        );
                        assert_eq!(mk["ok"], true, "{tag} {w} {mk}");
                        if fus {
                            // 後ろ身頃の芯: 裾の帯 + ベンツの四角 + 脇の見返しの四角（裁ち線の全体よりずっと小さい）
                            let whole = r["parts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .find(|p| p["name"] == "BackBodice")
                                .map(|p| area(&pts(&p["cut"])))
                                .unwrap();
                            for pl in mk["placed"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .filter(|p| p["name"] == "BackBodice")
                            {
                                let a = area(&pts(&pl["outline"]));
                                let col = (E + seam + 10.0) * (slit + E + 10.0);
                                assert!(a > col && a < whole * 0.45, "{tag} {a} {whole}");
                            }
                        }
                    }
                }
            }
        }
    }
    // 11 号 ×（既定 4 通り + チェスター 3 通り）
    assert_eq!(drafted, 11 * 7);
}

#[test]
fn coat_side_slit_does_not_add_overlaps_in_the_draft_layout() {
    // 脇のスリット（C-25）: 見返しの分、後ろ身頃の列と袖・衿の列を右へずらすので、裁ち線の外枠どうしの重なりは増えない
    let (g, _) = coat_meta();
    let overlaps = |v: &Value| -> f64 {
        let d = draft_with("coat", v.clone());
        let r = render_of(&d);
        let bb: Vec<[f64; 4]> = r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let c = pts(&p["cut"]);
                let lo = |f: fn(&(f64, f64)) -> f64| c.iter().map(f).fold(f64::MAX, f64::min);
                let hi = |f: fn(&(f64, f64)) -> f64| c.iter().map(f).fold(f64::MIN, f64::max);
                [lo(|q| q.0), lo(|q| q.1), hi(|q| q.0), hi(|q| q.1)]
            })
            .collect();
        let mut total = 0.0;
        for i in 0..bb.len() {
            for j in i + 1..bb.len() {
                let (a, b) = (bb[i], bb[j]);
                let (w, h) = (
                    a[2].min(b[2]) - a[0].max(b[0]),
                    a[3].min(b[3]) - a[1].max(b[1]),
                );
                if w > 0.0 && h > 0.0 {
                    total += w;
                }
            }
        }
        total
    };
    let rows = g["sizes"].as_array().unwrap();
    for row in [&rows[0], &rows[5], &rows[6], &rows[10]] {
        for extra in [
            json!({}),
            json!({"pocket_width": 160.0, "chest_pocket": 1.0, "lining": 1.0,
                "two_piece_sleeve": 1.0, "sleeve_vent": 90.0}),
        ] {
            let v0 = coat_row_values(&g, row, &extra);
            let mut v = v0.clone();
            v["coat_side_slit"] = json!(260.0);
            let (a, b) = (overlaps(&v0), overlaps(&v));
            assert!(b <= a + 3.0, "{} {extra} {a} {b}", row["name"]);
        }
    }
}

#[test]
fn clip_out_notch_cuts_a_u_shape_and_matches_the_quadrant_clip() {
    let area = |v: &[P]| -> f64 {
        (0..v.len())
            .map(|i| {
                let (a, b) = (v[i], v[(i + 1) % v.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let rect = vec![(0.0, 0.0), (300.0, 0.0), (300.0, 500.0), (0.0, 500.0)];
    for start in 0..4 {
        for rev in [false, true] {
            let mut r = rect.clone();
            r.rotate_left(start);
            if rev {
                r.reverse();
            }
            // 帯 60 + 左の柱 50 × 140 + 右の柱 60 × 140
            let u = clip_out_notch(&clip_below(&r, 200.0), 50.0, 240.0, 60.0);
            assert!((area(&u) - 33_400.0).abs() < 1e-6, "{start} {rev} {u:?}");
            assert_eq!(u.len(), 8, "{u:?}");
            // 右の柱を 120 に下げる（とげは残らない）
            let v = clip_out_notch(&u, 240.0, f64::INFINITY, 120.0);
            assert!((area(&v) - (33_400.0 - 60.0 * 80.0)).abs() < 1e-6, "{v:?}");
            assert_eq!(v.len(), 8, "{v:?}");
            // 左の柱を 100 に下げる
            let w = clip_out_notch(&u, f64::NEG_INFINITY, 50.0, 100.0);
            assert!((area(&w) - (33_400.0 - 50.0 * 100.0)).abs() < 1e-6, "{w:?}");
            // 右上の四半分は clip_out_quadrant と同じ面積
            let (q, n) = (
                clip_out_quadrant(&r, 50.0, 60.0),
                clip_out_notch(&r, 50.0, f64::INFINITY, 60.0),
            );
            assert!((area(&q) - area(&n)).abs() < 1e-6, "{q:?} {n:?}");
        }
    }
    // 切り欠きにかからない輪郭はそのまま
    assert_eq!(clip_out_notch(&rect, 400.0, 500.0, 0.0), rect);
}

/// 205（C-26）: 脇のスリットの見返しは、辺ごとの縫い代を変えても残る（脇・袖ぐり・裾のどれを変えても）。
#[test]
fn side_slit_facing_survives_edge_allowance_overrides() {
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "coat")
        .unwrap()
        .clone();
    let v = coat_row_values(&g, &g["sizes"][2], &json!({"coat_side_slit": 200.0}));
    let d = draft_with("coat", v);
    assert_eq!(d["ok"], true, "{d}");
    let base = render_of(&d);
    let part = |r: &Value, name: &str| {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()
            .clone()
    };
    let right = |p: &Value| pts(&p["cut"]).iter().map(|q| q.0).fold(f64::MIN, f64::max);
    for name in ["FrontBodice", "BackBodice"] {
        let b = part(&base, name);
        let side = pts(&b["stitch"])
            .iter()
            .map(|q| q.0)
            .fold(f64::MIN, f64::max);
        let seam = d["seam"].as_f64().unwrap();
        // 見返し（4 cm）+ 縫い代。脇の下の辺の縫い代は、見返し込みの 5 cm ではなく縫い代の幅で出る
        assert!(
            (right(&b) - (side + SIDE_SLIT_EXT + seam)).abs() < 1e-3,
            "{name}"
        );
        assert_eq!(b["curves"][4]["segs"][2]["allow"], json!(seam), "{name}");
        // 同じ幅を入れても形は変わらない（袖ぐり・脇の下の辺）
        for (ci, si) in [(3, 0), (4, 2)] {
            let r = part(&render_with(&d, json!({name: [[ci, si, seam]]})), name);
            assert_eq!(r["cut"], b["cut"], "{name} {ci} {si}");
        }
        // 脇の下の辺を 2.5 cm に: 見返しは残り、まわりの縫い代だけ 1.5 cm 広がる
        let r = part(&render_with(&d, json!({name: [[4, 2, 25.0]]})), name);
        assert!((right(&r) - right(&b) - 15.0).abs() < 1e-3, "{name}");
        assert_eq!(r["curves"][4]["segs"][2]["allow"], json!(25.0), "{name}");
        // 0 にしても見返しの幅は残る
        let r = part(&render_with(&d, json!({name: [[4, 2, 0.0]]})), name);
        assert!((right(&r) - side - SIDE_SLIT_EXT).abs() < 1e-3, "{name}");
        // 袖ぐり・裾を変えても見返しは残る
        for spec in [json!([[3, 0, 25.0]]), json!([[5, 0, 20.0]])] {
            let r = part(&render_with(&d, json!({name: spec})), name);
            assert!((right(&r) - right(&b)).abs() < 1e-3, "{name} {spec}");
        }
    }
}

/// 2 つの閉じた裁ち線の辺が交わるか。
fn cuts_cross(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    (0..a.len()).any(|i| {
        let (p, q) = (a[i], a[(i + 1) % a.len()]);
        (0..b.len()).any(|j| {
            let (r, s) = (b[j], b[(j + 1) % b.len()]);
            cross(r, s, p) * cross(r, s, q) < 0.0 && cross(p, q, r) * cross(p, q, s) < 0.0
        })
    })
}

/// 205（J-66）: 袖の列が身頃の列に重なる組み合わせでは右の列を右へずらす。重ならないときは動かさない。
#[test]
fn jacket_columns_move_apart_only_when_cut_lines_would_overlap() {
    let cuts = |id: &str, row: usize, extra: Value| -> Vec<(String, Vec<(f64, f64)>)> {
        let m = call_json(json!({"op": "meta"}));
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap()
            .clone();
        let d = draft_with(id, coat_row_values(&g, &g["sizes"][row], &extra));
        assert_eq!(d["ok"], true, "{id} {extra} {d}");
        render_of(&d)["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p["name"].as_str().unwrap().to_string(), pts(&p["cut"])))
            .collect()
    };
    let left = |c: &[(String, Vec<(f64, f64)>)], name: &str| {
        let p = c.iter().find(|p| p.0 == name).unwrap();
        p.1.iter().map(|q| q.0).fold(f64::MAX, f64::min)
    };
    // 205 より前は袖（か袖の裏地）の裁ち線が後ろ身頃（の裏地）に重なっていた組み合わせ
    for (id, row, extra) in [
        ("coat", 2, json!({"hip_ease": 300.0})),
        (
            "jacket",
            0,
            json!({"puff_sleeve": 1.0, "puff_amount": 60.0}),
        ),
        (
            "jacket",
            4,
            json!({"puff_sleeve": 1.0, "cuff_width": 340.0}),
        ),
        (
            "coat",
            5,
            json!({"hem_flare": 10.0, "hip_ease": 240.0, "lining": 1.0, "seam_allowance": 20.0,
                "dartless": 1.0, "cap_ease": 0.0}),
        ),
    ] {
        let c = cuts(id, row, extra.clone());
        for i in 0..c.len() {
            for j in i + 1..c.len() {
                assert!(
                    !cuts_cross(&c[i].1, &c[j].1),
                    "{id} {extra}: {} x {}",
                    c[i].0,
                    c[j].0
                );
            }
        }
    }
    // 重ならないときは動かさない: 関係のない欄（ボタンの数）を変えても袖・衿の位置は同じで、
    // 腰のゆとりを広げたときだけ、袖と衿が同じ幅だけ右へ動く
    let (a, b, wide) = (
        cuts("coat", 2, json!({})),
        cuts("coat", 2, json!({"buttons": 6.0})),
        cuts("coat", 2, json!({"hip_ease": 300.0})),
    );
    for name in ["Sleeve", "TailoredCollar"] {
        assert_eq!(left(&a, name), left(&b, name), "{name}");
    }
    let dx = left(&wide, "Sleeve") - left(&a, "Sleeve");
    assert!(dx > 1.0, "{dx}");
    assert!((left(&wide, "TailoredCollar") - left(&a, "TailoredCollar") - dx).abs() < 1e-3);
}

/// 206: パーツの（名前, 仕上がり線, 裁ち線）。
type Part206 = (String, Vec<(f64, f64)>, Vec<(f64, f64)>);

/// 206: 号の値に `extra` を重ねて製図し、パーツごとの（名前, 仕上がり線, 裁ち線）を返す。
fn cuts_206(id: &str, size: &str, extra: Value) -> Vec<Part206> {
    let mut v = size_values(id, size);
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    render_of(&draft_with(id, v))["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                pts(&p["stitch"]),
                pts(&p["cut"]),
            )
        })
        .collect()
}

/// 点列の x か y（`axis` 0・1）の最小と最大。
fn span_206(c: &[(f64, f64)], axis: usize) -> (f64, f64) {
    c.iter()
        .map(|q| if axis == 0 { q.0 } else { q.1 })
        .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))
}

/// 206（M-06）: ジャケット・コート以外でも、パーツの裁ち線が重なる組み合わせでは並びを直す。重ならないときは動かさない。
#[test]
fn layout_moves_pieces_apart_only_when_cut_lines_would_overlap() {
    let stand = json!({"front_extension": 15.0, "buttons": 6.0, "sleeve_length": 250.0,
        "cuff_width": 280.0, "below_waist": 150.0});
    // 206 より前は裁ち線が重なっていた組み合わせ（スタンドカラーシャツの完成形・子どもの号、袖の列、
    // 後ろヨークつきのシャツ、折り代の大きいフレアと裏地、ワイドパンツのベルト通し）
    for (id, size, extra) in [
        ("bodice_sleeve_collar", "9", stand.clone()),
        ("bodice_sleeve_collar", "100", json!({})),
        (
            "bodice_sleeve",
            "9",
            json!({"below_waist": 150.0, "hip_ease": 180.0}),
        ),
        (
            "bodice_sleeve_shirt",
            "5",
            json!({"below_waist": 250.0, "dartless": 1.0, "shirt_yoke": 70.0, "hip_ease": 180.0}),
        ),
        ("flare", "9", json!({"hem_allowance": 115.0, "lining": 1.0})),
        (
            "pants",
            "5",
            json!({"hem_width": 640.0, "front_tuck": 25.0, "belt_loops": 1.0}),
        ),
    ] {
        let c = cuts_206(id, size, extra.clone());
        for i in 0..c.len() {
            for j in i + 1..c.len() {
                let (xi, xj, yi, yj) = (
                    span_206(&c[i].2, 0),
                    span_206(&c[j].2, 0),
                    span_206(&c[i].2, 1),
                    span_206(&c[j].2, 1),
                );
                // 外枠が離れていれば交わらない（交わりの計算は近い組だけ）
                let apart = xi.1 < xj.0 || xj.1 < xi.0 || yi.1 < yj.0 || yj.1 < yi.0;
                assert!(
                    apart || !cuts_cross(&c[i].2, &c[j].2),
                    "{id} {size} {extra}: {} x {}",
                    c[i].0,
                    c[j].0
                );
            }
        }
    }
    let part = |c: &[Part206], name: &str| c.iter().find(|p| p.0 == name).unwrap().clone();
    // スタンドカラー: ウエスト丈（重ならない）では今までの高さ（付け線の後ろ中心が −(150 + 衿の高さ 35 + 反り 15)）。
    // 腰丈では、裾の裁ち線の 2 cm 下に衿の裁ち線の上の端が来る
    let c = cuts_206("bodice_sleeve_collar", "9", json!({}));
    assert!((span_206(&part(&c, "Collar").1, 1).0 + 200.0).abs() < 1e-6);
    let c = cuts_206("bodice_sleeve_collar", "9", stand);
    let hem = span_206(&part(&c, "FrontBodice").2, 1)
        .0
        .min(span_206(&part(&c, "BackBodice").2, 1).0);
    assert!((hem - span_206(&part(&c, "Collar").2, 1).1 - 20.0).abs() < 1e-3);
    // 袖の列: 重ならないとき（腰のゆとりは号の値）は袖の位置は今までどおり（後ろ身頃の脇の上 + 10 cm ではなく
    // 胸囲で決まる）。腰のゆとりを広げて重なるときだけ、裁ち線の間が 2 cm になるまで右へ
    let (a, b, wide) = (
        cuts_206("bodice_sleeve", "9", json!({"below_waist": 150.0})),
        cuts_206(
            "bodice_sleeve",
            "9",
            json!({"below_waist": 150.0, "buttons": 6.0}),
        ),
        cuts_206(
            "bodice_sleeve",
            "9",
            json!({"below_waist": 150.0, "hip_ease": 180.0}),
        ),
    );
    let left = |c: &[Part206]| span_206(&part(c, "Sleeve").2, 0).0;
    assert_eq!(left(&a), left(&b));
    assert!(left(&wide) > left(&a) + 1.0);
    // ベルト通しの布: 重ならないストレートのパンツではベルトの右 10 cm（裁ち線の間は縫い代を引いた 9 cm）のまま、
    // ワイドパンツ（5 号）ではすべてのパーツの裁ち線の右 10 cm
    let c = cuts_206("pants", "9", json!({"belt_loops": 1.0}));
    let band = span_206(&part(&c, "Waistband").2, 0).1;
    assert!((span_206(&part(&c, "BeltLoop").2, 0).0 - band - 90.0).abs() < 1e-3);
    let c = cuts_206(
        "pants",
        "5",
        json!({"hem_width": 640.0, "front_tuck": 25.0, "belt_loops": 1.0}),
    );
    let right = c
        .iter()
        .filter(|p| p.0 != "BeltLoop")
        .map(|p| span_206(&p.2, 0).1)
        .fold(f64::MIN, f64::max);
    assert!((span_206(&part(&c, "BeltLoop").2, 0).0 - right - 100.0).abs() < 1e-3);
}

/// 206（K-12・B-36）: 縫い代が大きくてもベルト通しの布がつぶれない。収まらない胸ポケットも幅 5 cm より小さくならない。
#[test]
fn belt_loop_strip_and_unfitted_chest_pocket_keep_a_drawable_shape() {
    for (seam, width) in [(10.0, 30.0), (12.5, 30.0), (15.0, 35.0), (20.0, 45.0)] {
        for (id, extra) in [
            ("pants", json!({})),
            ("tight", json!({})),
            ("flare", json!({"hem_allowance": 20.0})),
        ] {
            let mut v = extra;
            v["belt_loops"] = json!(1.0);
            v["seam_allowance"] = json!(seam);
            let c = cuts_206(id, "9", v);
            let p = c.iter().find(|p| p.0 == "BeltLoop").unwrap();
            let (s, x) = (span_206(&p.1, 0), span_206(&p.2, 0));
            assert!(p.2.len() >= 4, "{id} {seam}");
            assert!((x.1 - x.0 - width).abs() < 1e-3, "{id} {seam}: {x:?}");
            assert!(
                (s.1 - s.0 - (width - 2.0 * seam)).abs() < 1e-3,
                "{id} {seam}"
            );
        }
    }
    // 子ども 100 の号・持ち出し 3 cm: 胸ポケットは収まらない（注意が出る）。丸い底でも線が交わらない幅 5 cm で作る
    let mut v = size_values("bodice_sleeve_shirt", "100");
    for (k, x) in [
        ("chest_pocket", 1.0),
        ("pocket_round", 1.0),
        ("front_extension", 30.0),
    ] {
        v[k] = json!(x);
    }
    let d = draft_with("bodice_sleeve_shirt", v);
    assert!(
        d["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "chest_pocket"),
        "{}",
        d["warnings"]
    );
    let r = render_of(&d);
    let p = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "ChestPocket")
        .unwrap();
    let (s, cut) = (pts(&p["stitch"]), pts(&p["cut"]));
    let x = span_206(&s, 0);
    assert!((x.1 - x.0 - 50.0).abs() < 1e-6, "{x:?}");
    // 裁ち線は仕上がり線を囲む（つぶれていない）
    let (cx, cy, sy) = (span_206(&cut, 0), span_206(&cut, 1), span_206(&s, 1));
    assert!(
        cx.0 < x.0 && cx.1 > x.1 && cy.0 < sy.0 && cy.1 >= sy.1,
        "{cx:?} {cy:?}"
    );
}

fn draft_any(id: &str, v: Value) -> Value {
    call_json(json!({"op": "draft", "garment": id, "values": v}))
}

/// 207（V-13）: エラー・注意の文の mm は、ブラウザへ返すときに cm にする（画面の欄は cm）。
#[test]
fn messages_state_lengths_in_cm() {
    for (mm, cm) in [
        (
            "袖口幅は 120〜297.5 mm にしてください",
            "袖口幅は 12〜29.75 cm にしてください",
        ),
        (
            "縫い代（10 mm）より大きく 60 mm 以下",
            "縫い代（1 cm）より大きく 6 cm 以下",
        ),
        ("調整は -14.5〜2.9 mm", "調整は -1.45〜0.29 cm"),
        ("調整は −15〜15 mm", "調整は −1.5〜1.5 cm"),
        (
            "120 mm 以上小さく、(-65) mm 以下",
            "12 cm 以上小さく、−6.5 cm 以下",
        ),
        (
            "背丈は 408.75 mm 以上（胸囲 / 4 + 120 mm）",
            "背丈は 40.88 cm 以上（胸囲 / 4 + 12 cm）",
        ),
        (
            "幅 5mm、3 cm のまま、30% と 2 倍",
            "幅 0.5cm、3 cm のまま、30% と 2 倍",
        ),
        ("mm だけ、comma、12 mmx", "mm だけ、comma、12 mmx"),
    ] {
        assert_eq!(cm_text(mm), cm);
    }
    // 画面で cm の欄のエラーと注意（袖口幅・袖山のいせ・袖口の折り代・ウエスト・背丈・生地幅・辺の縫い代）
    let e = |id: &str, v: Value| {
        let d = draft_any(id, v);
        assert_eq!(d["ok"], false, "{d}");
        d["reason"].as_str().unwrap().to_string()
    };
    assert_eq!(
        e("bodice_sleeve", json!({"cap_ease": 40.0})),
        "袖山のいせ分は 0〜3 cm にしてください"
    );
    assert_eq!(
        e("bodice_sleeve", json!({"sleeve_hem_allowance": 70.0})),
        "袖口の折り代は縫い代（1 cm）より大きく 6 cm 以下にしてください"
    );
    let r = e("bodice_sleeve", json!({"cuff_width": 100.0}));
    assert!(
        r.starts_with("袖口幅は 12〜") && r.contains(" cm にしてください"),
        "{r}"
    );
    let r = e("bodice_sleeve", json!({"sleeve_length": 100.0}));
    assert!(
        r.ends_with(" cm 以上にしてください（袖山の高さ + 8 cm）"),
        "{r}"
    );
    assert_eq!(
        e("bodice", json!({"waist": 900.0})),
        "ウエスト（ゆとり込み）は胸囲（ゆとり込み）より 2.4 cm 以上小さくしてください"
    );
    let r = e("bodice", json!({"back_length": 300.0}));
    assert!(
        r.ends_with(" cm 以上にしてください（胸囲 / 4 + 12 cm）"),
        "{r}"
    );
    assert_eq!(
        e("pants", json!({"hem_allowance": 70.0})),
        "裾の折り代は縫い代より大きく 6 cm 以下にしてください"
    );
    let d = draft_any("tight", json!({"waist": 1100.0, "hip": 1200.0}));
    let w = d["warnings"].to_string();
    assert!(
        w.contains(" cm）を外れています") && !w.contains("mm"),
        "{w}"
    );
    let d = draft_ok("tight");
    let r = call_json(json!({"op": "render", "seam": 150.0, "pieces": d["pieces"]}));
    assert_eq!(r["reason"], "縫い代は 0〜10 cm にしてください");
    let r = render_of(&d);
    let m = call_json(json!({"op": "marker", "parts": r["parts"], "fabric_width": 300.0}));
    assert_eq!(m["reason"], "生地幅は 60〜200 cm にしてください");
}

/// 207（K-13）: スカートの縫い代は 3 cm、裾の折り代は 15 cm まで。既定・号の値・完成形はどれも範囲の中。
#[test]
fn skirt_allowances_have_upper_bounds() {
    for id in ["tight", "aline", "flare", "gather", "pleat"] {
        assert_eq!(
            draft_any(id, json!({"hem_allowance": 150.0}))["ok"],
            true,
            "{id}"
        );
        let e = draft_any(id, json!({"hem_allowance": 151.0}));
        assert_eq!(e["field"], "hem_allowance", "{id}");
        assert_eq!(
            e["reason"], "裾の折り代は縫い代（1 cm）以上 15 cm 以下にしてください",
            "{id}"
        );
        assert_eq!(
            draft_any(id, json!({"seam_allowance": 30.0, "hem_allowance": 40.0}))["ok"],
            true,
            "{id}"
        );
        let e = draft_any(id, json!({"seam_allowance": 31.0, "hem_allowance": 40.0}));
        assert_eq!(e["field"], "seam_allowance", "{id}");
        assert_eq!(e["reason"], "縫い代は 3 cm 以下にしてください", "{id}");
    }
    // 欄の既定と号の値は、縫い代・折り代のどの欄も上限の中（スカートは 3 cm・15 cm、ほかは今までの 6 cm まで）
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let skirt =
            ["tight", "aline", "flare", "gather", "pleat"].contains(&g["id"].as_str().unwrap());
        for f in g["fields"].as_array().unwrap() {
            let name = f["name"].as_str().unwrap();
            let max = match name {
                "seam_allowance" => 30.0,
                "hem_allowance" if skirt => 150.0,
                "hem_allowance" | "top_hem" | "sleeve_hem_allowance" | "skirt_hem" | "hem" => 60.0,
                _ => continue,
            };
            let rows = g["sizes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| &r["values"][name]);
            for v in std::iter::once(&f["default"]).chain(rows) {
                assert!(
                    v.is_null() || v.as_f64().unwrap() <= max,
                    "{} {name} {v}",
                    g["id"]
                );
            }
        }
    }
}

/// 207: 用尺のエラーは、パーツを型紙のラベルの日本語の名前で言う（英字の名前を出さない）。
#[test]
fn marker_errors_name_pieces_in_japanese() {
    let r = render_of(&draft_any("flare", json!({"sweep": 360.0, "lining": 1.0})));
    for (lining, name) in [(false, "スカートが"), (true, "裏地が")] {
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 600.0,
            "one_way": false, "lining": lining}),
        );
        assert_eq!(m["ok"], false);
        let t = m["reason"].as_str().unwrap();
        assert!(t.ends_with("が使える幅 58 cm に入りません"), "{t}");
        assert!(
            ["前", "後ろ"]
                .iter()
                .any(|f| t.starts_with(&format!("{f}{name}"))),
            "{t}"
        );
        assert!(
            !t.replace("cm", "").chars().any(|c| c.is_ascii_alphabetic()),
            "{t}"
        );
    }
    let parts = parts_of(&json!({"parts": [
        {"name": "FrontBodice", "labels": [{"at": [0, 0], "en": "FRONT", "ja": "前身頃"}]},
        {"name": "FrontBodiceLining", "labels": [{"at": [0, 0], "en": "L", "ja": "前身頃裏地（2 枚）"}]},
    ]}));
    assert_eq!(
        ja_part_names("FrontBodiceLining が使える幅 880 mm に入りません", &parts),
        "前身頃裏地が使える幅 880 mm に入りません"
    );
    assert_eq!(
        ja_part_names("FrontBodice: 地の目線がありません", &parts),
        "前身頃: 地の目線がありません"
    );
}

/// 208: T シャツの 110 号で胸囲を 67.2 cm にすると、袖下が 4 cm になって袖の地の目線が消え、用尺が止まった。
#[test]
fn tee_marker_with_a_short_underarm() {
    let m = call_json(json!({"op": "meta"}));
    let tee = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "tee")
        .unwrap()
        .clone();
    for row in tee["sizes"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let bust = row["values"]["bust"].as_f64().unwrap();
        // 胸囲を 6 mm ずつ広げて、袖丈が足りなくなる（draft が断る）ところまで
        let mut drawn = 0;
        for k in 0..80 {
            let mut v = row["values"].clone();
            v["bust"] = json!(bust + 6.0 * f64::from(k));
            let d = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
            if d["ok"] != true {
                break;
            }
            drawn += 1;
            let r = render_of(&d);
            for p in r["parts"].as_array().unwrap() {
                let g = pts(&p["grain"][0]);
                let len = (g[1].0 - g[0].0).hypot(g[1].1 - g[0].1);
                assert!(len >= 10.0, "{name} {k} {}: {len}", p["name"]);
            }
        }
        assert!(drawn > 0, "{name}");
    }
    let row = tee["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "110")
        .unwrap();
    let mut v = row["values"].clone();
    v["bust"] = json!(672.0);
    let d = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
    let r = render_of(&d);
    let sl = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "TeeSleeve")
        .unwrap();
    let g = pts(&sl["grain"][0]);
    assert!((g[1].1 - g[0].1).abs() >= 49.9, "{g:?}");
    let mk = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
    );
    assert_eq!(mk["ok"], true, "{mk}");
}

/// 208: ウエストをごく小さくするとウエストベルトの地の目線が消えて用尺が止まった（5.7 cm 前後）。
/// 209 からはウエストが 40 cm 未満だと製図の前に止まる。下限の 40 cm では用尺まで通る。
#[test]
fn waistband_marker_with_a_tiny_waist() {
    for id in ["tight", "pants"] {
        for waist in [50.0, 57.0, 399.0] {
            let d = call_json(json!({"op": "draft", "garment": id, "values": {"waist": waist}}));
            assert_eq!(d["field"], "waist", "{id} {waist}: {d}");
            assert_eq!(d["reason"], "ウエストは 40〜150 cm にしてください");
        }
        let d = call_json(json!({"op": "draft", "garment": id, "values": {"waist": 400.0}}));
        assert_eq!(d["ok"], true, "{id}: {d}");
        let r = render_of(&d);
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0, "one_way": false}),
        );
        assert_eq!(m["ok"], true, "{id}: {m}");
    }
}

/// 209（V-14）: 上限・下限のなかった採寸値・ゆとり・ベルト幅・袖丈は、項目名と cm の範囲を言って止める。
/// 範囲の端の値は今までどおり通る。
#[test]
fn measurements_have_ranges_in_cm() {
    let draft = |id: &str, k: &str, v: f64| {
        call_json(json!({"op": "draft", "garment": id, "values": {k: v}}))
    };
    let waist = "ウエストは 40〜150 cm にしてください";
    let hip = "ヒップは 50〜200 cm にしてください";
    let depth = "腰丈は 8〜30 cm にしてください";
    let belt = "ベルト幅は 1〜10 cm にしてください";
    let bust = "胸囲は 50〜200 cm にしてください";
    let bust_ease = "胸囲のゆとりは 50 cm 以下にしてください";
    let sleeve = "袖丈は 90 cm 以下にしてください";
    let skirt_ease = "ヒップゆとりは 30 cm 以下にしてください";
    let waist_ease = "ウエストのゆとりは 20 cm 以下にしてください";
    // (アイテム, 欄, 止まる値, 文)
    let bad: [(&[&str], &str, &[f64], &str); 13] = [
        (
            &["tight", "aline", "pants", "bodice", "dress", "jacket"],
            "waist",
            &[0.01, 399.0, 1501.0],
            waist,
        ),
        (
            &["tight", "aline", "pants", "pleat"],
            "hip",
            &[499.0, 2001.0],
            hip,
        ),
        (
            &["tight", "aline", "pants"],
            "hip_depth",
            &[0.01, 79.0, 301.0],
            depth,
        ),
        (
            &["tight", "aline", "flare", "gather", "pleat", "pants"],
            "belt_width",
            &[0.01, 9.0, 101.0, 7e7],
            belt,
        ),
        (&["tight", "aline"], "hip_ease", &[301.0, 7e7], skirt_ease),
        (
            &["pleat"],
            "hip_ease",
            &[301.0, 7e7],
            "ヒップのゆとりは 0〜30 cm にしてください",
        ),
        (
            &["flare", "gather"],
            "waist_ease",
            &[201.0, 7e7],
            waist_ease,
        ),
        (
            &["bodice", "bodice_sleeve", "dress", "coat"],
            "bust",
            &[499.0, 2001.0],
            bust,
        ),
        (
            &["bodice", "bodice_sleeve_shirt", "jacket"],
            "bust_ease",
            &[501.0, 7e7],
            bust_ease,
        ),
        (
            &["bodice_sleeve", "dress", "jacket", "coat"],
            "sleeve_length",
            &[901.0, 7e7],
            sleeve,
        ),
        (&["bodice_sleeve_collar"], "sleeve_length", &[901.0], sleeve),
        (&["bodice_sleeve_flat"], "sleeve_length", &[901.0], sleeve),
        (&["bodice_sleeve_shirt"], "sleeve_length", &[901.0], sleeve),
    ];
    for (ids, k, vals, msg) in bad {
        for id in ids {
            for &v in vals {
                let d = draft(id, k, v);
                assert_eq!(d["field"], k, "{id} {k} {v}: {d}");
                assert_eq!(d["reason"], msg, "{id} {k} {v}");
            }
        }
    }
    // 端の値は通る（ほかの欄との兼ね合いで止まらない組み合わせで）
    let ok: [(&str, Value); 9] = [
        (
            "tight",
            json!({"waist": 400.0, "hip": 500.0, "hip_depth": 80.0, "belt_width": 10.0}),
        ),
        (
            "tight",
            json!({"hip_depth": 300.0, "belt_width": 100.0, "hip_ease": 300.0}),
        ),
        ("aline", json!({"waist": 1500.0, "hip": 2000.0})),
        ("flare", json!({"waist_ease": 200.0, "belt_width": 100.0})),
        ("gather", json!({"waist_ease": 200.0, "belt_width": 10.0})),
        (
            "pleat",
            json!({"hip": 2000.0, "hip_ease": 300.0, "belt_width": 100.0}),
        ),
        (
            "pants",
            json!({"waist": 400.0, "hip": 700.0, "belt_width": 100.0}),
        ),
        ("bodice", json!({"bust_ease": 500.0, "waist": 400.0})),
        ("bodice_sleeve", json!({"sleeve_length": 900.0})),
    ];
    for (id, values) in ok {
        let d = call_json(json!({"op": "draft", "garment": id, "values": values}));
        assert_eq!(d["ok"], true, "{id} {values}: {d}");
    }
}

/// 209（V-14）: 号の表のどの行も（婦人・紳士・子ども）、範囲の端から 2 cm 以上内側にある。
#[test]
fn size_rows_sit_inside_the_ranges() {
    use pattern_core::bodice::{BUST_EASE_MAX, BUST_RANGE};
    use pattern_core::skirt::{BELT_WIDTH_RANGE, HIP_DEPTH_RANGE, HIP_RANGE, WAIST_RANGE};
    use pattern_core::sleeve::SLEEVE_LENGTH_MAX;
    let meta = call_json(json!({"op": "meta"}));
    let mut seen = 0;
    for g in meta["garments"].as_array().unwrap() {
        let id = g["id"].as_str().unwrap();
        let knit = id == "tee";
        for row in g["sizes"].as_array().unwrap() {
            let d = call_json(json!({"op": "draft", "garment": id, "values": row["values"]}));
            assert_eq!(d["ok"], true, "{id} {}: {d}", row["name"]);
            let val = |k: &str| {
                let f = g["fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|f| f["name"] == k)?;
                row["values"][k].as_f64().or(f["default"].as_f64())
            };
            // かぼちゃパンツ（BL-01）は、ベビーの寸法まで入る自分の範囲を持つ
            let (wr, hr) = if id == "bloomers" {
                (
                    pattern_core::bloomers::WAIST_RANGE,
                    pattern_core::bloomers::HIP_RANGE,
                )
            } else {
                (WAIST_RANGE, HIP_RANGE)
            };
            // ベビーベスト（BV-01）も、ベビーの胸囲まで入る自分の範囲を持つ
            let br = if id == "babyvest" {
                pattern_core::babyvest::BUST_RANGE
            } else {
                BUST_RANGE
            };
            let checks = [
                ("waist", wr.0, wr.1),
                ("hip", hr.0, hr.1),
                ("bust", br.0, br.1),
                ("belt_width", BELT_WIDTH_RANGE.0, BELT_WIDTH_RANGE.1),
                ("bust_ease", f64::MIN, BUST_EASE_MAX),
                ("sleeve_length", f64::MIN, SLEEVE_LENGTH_MAX),
            ];
            for (k, lo, hi) in checks {
                if let Some(v) = val(k) {
                    assert!(
                        v >= lo + 20.0 && v <= hi - 20.0,
                        "{id} {} {k} {v}",
                        row["name"]
                    );
                    seen += 1;
                }
            }
            // 腰丈: プリーツは縫い止まりの深さ（10〜30 cm）、T シャツにはない
            if let Some(v) = val("hip_depth").filter(|_| !knit && id != "pleat") {
                assert!(
                    v >= HIP_DEPTH_RANGE.0 + 20.0 && v <= HIP_DEPTH_RANGE.1 - 20.0,
                    "{id} {} hip_depth {v}",
                    row["name"]
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 500, "{seen}");
}

// ---- 211: ベスト（仮の決め W-01〜W-11）

fn vest_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    adult_sizes(
        m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "vest")
            .unwrap()
            .clone(),
    )
}

fn bbox(c: &[(f64, f64)]) -> [f64; 4] {
    c.iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| {
            [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]
        })
}

/// ベストの欄（W-01）: 袖・衿・ベンツ・肩パッド・腰のパッチポケット・裾の折り代の欄は出さない。既定はベストの値。
#[test]
fn vest_meta_lists_only_the_fields_a_vest_uses() {
    let g = vest_meta();
    assert_eq!(g["ja"], "ベスト");
    let names: Vec<&str> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "bust",
            "waist",
            "back_length",
            "shoulder_width",
            "neck",
            "bust_ease",
            "waist_ease",
            "seam_allowance",
            "dartless",
            "below_waist",
            "hip",
            "hip_ease",
            "vest_point",
            "vest_v",
            "armhole_raise",
            "shoulder_narrow",
            "front_extension",
            "buttons",
            "facing_width",
            "lining",
            "vest_back_lining",
            "vest_belt",
            "vest_welt",
        ]
    );
    let def = |k: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == k)
            .unwrap()["default"]
            .as_f64()
            .unwrap()
    };
    for (k, d) in VEST_DEFAULTS {
        assert_eq!(def(k), d, "{k}");
    }
    let unit = |k: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == k)
            .unwrap()["unit"]
            .clone()
    };
    assert_eq!(unit("vest_welt"), "flag");
    assert_eq!(unit("lining"), "flag");
    assert_eq!(unit("vest_point"), "mm");
    // V あき止まりの高さ・後ろ身頃を裏地の布で裁つ・後ろのベルト（W-14・W-16・W-17）
    assert_eq!(unit("vest_v"), "mm");
    assert_eq!(unit("vest_back_lining"), "flag");
    assert_eq!(unit("vest_belt"), "flag");
    assert_eq!(
        (def("vest_v"), def("vest_back_lining"), def("vest_belt")),
        (100.0, 1.0, 0.0)
    );
    // 号の表は婦人 6 + 紳士 5。紳士はダーツなし・丈 11 cm・V あき止まり 14 cm
    let rows = g["sizes"].as_array().unwrap();
    assert_eq!(rows.iter().filter(|r| r["table"] == "w").count(), 6);
    assert_eq!(rows.iter().filter(|r| r["table"] == "m").count(), 5);
    for r in rows.iter().filter(|r| r["table"] == "w") {
        assert!(r["values"].get("vest_v").is_none());
    }
    for r in rows.iter().filter(|r| r["table"] == "m") {
        assert_eq!(r["values"]["dartless"], 1.0);
        assert_eq!(r["values"]["below_waist"], MEN_VEST_BELOW);
        assert_eq!(r["values"]["bust_ease"], MEN_VEST_EASE);
        assert_eq!(r["values"]["vest_v"], MEN_VEST_V);
        assert!(r["values"].get("sleeve_length").is_none());
    }
    // 送らなかった欄は既定になる（既定をぜんぶ送ったときと同じ型紙）
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("vest", json!({})), draft_with("vest", all));
}

/// ベストの欄にないもの（袖・衿・ベンツ・肩パッド・腰のポケット・裾の折り代）は、送られても読まない。
#[test]
fn vest_ignores_fields_it_does_not_have() {
    let base = draft_with("vest", json!({}));
    let extra = json!({"tailored_collar": 1.0, "lapel_buttons": 2.0, "double_breasted": 1.0, "back_vent": 180.0,
        "shoulder_pad": 10.0, "two_piece_sleeve": 1.0, "sleeve_vent": 90.0, "sleeve_length": 600.0,
        "pocket_width": 130.0, "hip_flap": 1.0, "chest_pocket": 1.0, "chest_welt": 1.0, "top_hem": 40.0,
        "neck_v": 50.0, "neck_square": 40.0, "facing_combined": 1.0, "bodice_lining": 1.0, "peplum": 100.0,
        "bow_tie": 500.0, "back_opening": 1.0, "hem_flare": 60.0, "coat_side_slit": 200.0});
    assert_eq!(draft_with("vest", extra), base);
}

/// すべての号で、既定・裏地なし・ダーツなし・とがりなし・ポケットなしが注意なしで製図でき、裁ち線の外枠が重ならない。
#[test]
fn vest_drafts_every_size_without_warnings_or_overlaps() {
    let g = vest_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"lining": 0.0}),
            json!({"dartless": 1.0, "vest_point": 0.0}),
            json!({"lining": 0.0, "vest_welt": 0.0, "buttons": 6.0, "below_waist": 150.0, "vest_point": 80.0}),
            json!({"front_extension": 30.0, "buttons": 3.0, "below_waist": 60.0, "vest_point": 10.0}),
            json!({"vest_belt": 1.0}),
            json!({"vest_belt": 1.0, "vest_back_lining": 0.0, "dartless": 1.0, "vest_v": 60.0, "buttons": 4.0}),
            json!({"vest_belt": 1.0, "lining": 0.0, "dartless": 0.0, "vest_v": 150.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "vest", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{} {extra}: {}",
                row["name"],
                d["warnings"]
            );
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let lined = v["lining"].as_f64().unwrap() >= 0.5;
            let welt = v["vest_welt"].as_f64().unwrap() >= 0.5;
            let mut want = vec!["FrontBodice", "BackBodice", "BackFacing", "FrontFacingLong"];
            want.extend(if lined {
                ["FrontJacketLining", "BackJacketLining"]
            } else {
                ["FrontArmFacing", "BackArmFacing"]
            });
            if welt {
                want.extend(["VestWelt", "VestWeltBag"]);
            }
            if v["vest_belt"].as_f64().unwrap() >= 0.5 {
                want.extend(["VestBeltTongue", "VestBeltBuckle"]);
            }
            assert_eq!(names, want, "{} {extra}", row["name"]);
            // 枚数と芯: 前身頃・見返し・口布は芯つき、後ろ身頃と裏地は芯なし
            for p in parts {
                let (n, f) = (p["cutn"][0].as_u64().unwrap(), p["fusn"][0].as_u64());
                let (wn, wf) = match p["name"].as_str().unwrap() {
                    "VestWeltBag" => (4, None),
                    "VestBeltTongue" | "VestBeltBuckle" => (1, None),
                    "BackBodice" | "FrontJacketLining" | "BackJacketLining" => (2, None),
                    _ => (2, Some(2)),
                };
                assert_eq!((n, f), (wn, wf), "{} {}", row["name"], p["name"]);
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            // 用尺（表地・裏地・芯）も出る
            for (lining, fusible) in [(false, false), (true, false), (false, true)] {
                if lining && !lined {
                    continue;
                }
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
                    "one_way": false, "folded": false, "lining": lining, "fusible": fusible}),
                );
                assert_eq!(
                    m["ok"], true,
                    "{} {extra} {lining} {fusible}: {m}",
                    row["name"]
                );
            }
        }
    }
}

/// 前身頃の形（W-04〜W-06・W-14・W-15）: V あきは首の横から V あき止まり（ウエストの線から 10 cm、紳士は 14 cm 上）まで
/// まっすぐで、裾は前中心がいちばん低く、ボタンは V あき止まりの高さから前端の裾の 2 cm 上までに等分。
/// 袖ぐりは脇を 2 cm 下げ、肩を 2 cm 狭める。
#[test]
fn vest_front_has_a_v_opening_a_pointed_hem_and_even_buttons() {
    let g = vest_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("vest", v.clone());
        let f = piece_paths(&d, "FrontBodice", "Stitch");
        assert_eq!(f.len(), 6);
        let (edge, neck, hem) = (&f[0], &f[1], &f[5]);
        let ext = v["front_extension"].as_f64().unwrap();
        assert_eq!(edge.len(), 3);
        let (eb, vs, cf, snp) = (edge[0], edge[1], edge[2], neck[2]);
        assert!((eb.0 + ext).abs() < 1e-6 && (vs.0 + ext).abs() < 1e-6 && cf.0.abs() < 1e-6);
        let cross = (cf.0 - snp.0) * (vs.1 - snp.1) - (cf.1 - snp.1) * (vs.0 - snp.0);
        assert!(cross.abs() < 1e-3, "{} {cross}", row["name"]);
        let (bust, bl) = (
            v["bust"].as_f64().unwrap(),
            v["back_length"].as_f64().unwrap(),
        );
        let yc = bl - bust / 4.0;
        let want = if row["table"] == "m" { 140.0 } else { 100.0 };
        assert!((vs.1 - want).abs() < 1e-6, "{} {}", row["name"], vs.1);
        // 胸の線の 5〜10 cm 下で止まり、衿ぐりの前中心（V の線が前中心を通る所）はその少し上
        assert!(
            vs.1 < yc - 49.0 && vs.1 > yc - 100.0 && cf.1 > vs.1 + 20.0 && cf.1 < yc + 30.0,
            "{} {} {} {yc}",
            row["name"],
            vs.1,
            cf.1
        );
        assert_eq!(neck.len(), 3);
        let c1 = (neck[1].0 - snp.0) * (vs.1 - snp.1) - (neck[1].1 - snp.1) * (vs.0 - snp.0);
        assert!(c1.abs() < 1e-3 && neck[0] == cf, "{}", row["name"]);
        // 裾: 脇 → とがりの先（前中心）→ 前端の裾
        let n = hem.len();
        let (side, point) = (hem[0], hem[n - 2]);
        let below = v["below_waist"].as_f64().unwrap();
        assert!((side.1 + below).abs() < 1e-6);
        assert!((point.1 - (-bust / 40.0 - below - 40.0)).abs() < 1e-6 && point.0.abs() < 1e-6);
        assert!((eb.1 - point.1 - 30.0).abs() < 1e-6);
        let low = piece_pts(&d, "FrontBodice", "Stitch")
            .iter()
            .map(|q| q.1)
            .fold(f64::MAX, f64::min);
        assert!((low - point.1).abs() < 1e-6);
        // ボタン 5 個
        let mut ys: Vec<f64> = piece_paths(&d, "FrontBodice", "Notch")
            .iter()
            .filter(|c| c.len() == 2 && (c[0].0 + 2.0).abs() < 1e-6 && (c[1].0 - 10.0).abs() < 1e-6)
            .map(|c| c[0].1)
            .collect();
        ys.sort_by(|a, b| b.total_cmp(a));
        assert_eq!(ys.len(), 5, "{}", row["name"]);
        assert!((ys[0] - vs.1).abs() < 1e-6 && (ys[4] - (eb.1 + 20.0)).abs() < 1e-6);
        let pitch = ys[0] - ys[1];
        assert!(ys.windows(2).all(|w| (w[0] - w[1] - pitch).abs() < 1e-6) && pitch >= 35.0);
        assert!((45.0..=70.0).contains(&pitch), "{} {pitch}", row["name"]);
        // 前見返しと前の裏地も同じ V の線（見返しの前端は身頃の前端と同じ形）
        let fac = piece_paths(&d, "FrontFacingLong", "Stitch");
        let dy = fac[0][0].1 - edge[0].1;
        assert_eq!(fac[0].len(), 3);
        for (a, b) in fac[0].iter().zip(edge.iter()) {
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1 - dy).abs() < 1e-6);
        }
        // 脇線の長さは前後で同じ
        let b = piece_paths(&d, "BackBodice", "Stitch");
        assert!(
            (poly_len(&f[4]) - poly_len(&b[4])).abs() < 0.5,
            "{}",
            row["name"]
        );
        // 袖ぐり: 身頃原型（袖なし・同じ値）の脇より 2 cm 低く、肩先は内へ
        let plain = draft_with(
            "vest",
            coat_row_values(
                &g,
                row,
                &json!({"armhole_raise": 0.0, "shoulder_narrow": 0.0}),
            ),
        );
        let pf = piece_paths(&plain, "FrontBodice", "Stitch");
        assert!((pf[3][3].1 - f[3][3].1 - 20.0).abs() < 1e-6);
        assert!(f[3][0].0 < pf[3][0].0 - 15.0);
        // 裾の折り代は縫い代と同じ（縫い代の元線は出来上がり線と同じ）
        assert_eq!(piece_paths(&d, "FrontBodice", "AllowanceBase"), f);
        assert_eq!(piece_paths(&d, "BackBodice", "AllowanceBase"), b);
    }
}

/// 裏地（W-07）: 前後の 2 枚。袖ぐり・脇・裾は表と同じ線（縫って返す）、前は見返しの内側から。袖の裏地はない。
#[test]
fn vest_lining_matches_the_shell_at_the_armhole_side_and_hem() {
    let g = vest_meta();
    for row in g["sizes"].as_array().unwrap() {
        let d = draft_with("vest", coat_row_values(&g, row, &json!({})));
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(
            !names
                .iter()
                .any(|n| n.contains("Sleeve") || n.contains("ArmFacing")),
            "{names:?}"
        );
        for (shell, lin) in [
            ("FrontBodice", "FrontJacketLining"),
            ("BackBodice", "BackJacketLining"),
        ] {
            let (s, l) = (
                piece_paths(&d, shell, "Stitch"),
                piece_paths(&d, lin, "Stitch"),
            );
            assert_eq!(l.len(), 6, "{lin}");
            let dy = l[3][0].1 - s[3][0].1;
            for k in [3, 4] {
                assert_eq!(s[k].len(), l[k].len(), "{lin} {k}");
                for (a, b) in s[k].iter().zip(&l[k]) {
                    assert!(
                        (a.0 - b.0).abs() < 1e-6 && (a.1 + dy - b.1).abs() < 1e-6,
                        "{lin} {k}"
                    );
                }
            }
            // 裾の脇の端は表と同じ高さ
            assert!((l[5][0].1 - dy - s[5][0].1).abs() < 1e-6, "{lin}");
        }
        // 前の裏地の前の端は見返しの内側（前中心から見返し幅）
        let l = piece_paths(&d, "FrontJacketLining", "Stitch");
        assert!((l[0][0].0 - 40.0).abs() < 1e-6);
        // 後ろの裏地は後ろ中心にきせ 1 cm
        let (s, l) = (
            piece_paths(&d, "BackBodice", "Stitch"),
            piece_paths(&d, "BackJacketLining", "Stitch"),
        );
        assert!((s[0][0].0 - l[0][0].0 - JACKET_LINING_PLEAT).abs() < 1e-6);
    }
    // 裏地には見返しが要る
    let e = draft_any("vest", json!({"facing_width": 0.0}));
    assert_eq!(
        (e["ok"].clone(), e["field"].clone()),
        (json!(false), json!("lining"))
    );
    // 裏地なし・見返しなしは作れる（衿ぐり・袖ぐりは別に始末する）
    let d = draft_with("vest", json!({"facing_width": 0.0, "lining": 0.0}));
    assert_eq!(d["pieces"].as_array().unwrap().len(), 4);
}

/// 値の決まり（W-03・W-05・W-06）。
#[test]
fn vest_rejects_values_it_cannot_draft() {
    for (v, field) in [
        (json!({"front_extension": 0.0}), "front_extension"),
        (json!({"front_extension": 5.0}), "front_extension"),
        (json!({"below_waist": 0.0}), "below_waist"),
        (json!({"below_waist": 30.0}), "below_waist"),
        (json!({"buttons": 1.0}), "buttons"),
        (json!({"buttons": 9.0}), "buttons"),
        (
            json!({"buttons": 8.0, "below_waist": 50.0, "vest_point": 0.0}),
            "buttons",
        ),
        (json!({"vest_point": 5.0}), "vest_point"),
        (json!({"vest_point": 90.0}), "vest_point"),
        (json!({"vest_point": "x"}), "vest_point"),
        (json!({"armhole_raise": -40.0}), "armhole_raise"),
        (json!({"shoulder_narrow": 40.0}), "shoulder_narrow"),
        (json!({"vest_v": 30.0}), "vest_v"),
        (json!({"vest_v": 180.0}), "vest_v"),
        (json!({"vest_v": "x"}), "vest_v"),
        (json!({"vest_v": 40.0, "buttons": 6.0}), "buttons"),
    ] {
        let e = draft_any("vest", v.clone());
        assert_eq!(e["ok"], false, "{v}");
        assert_eq!(e["field"], field, "{v}: {e}");
        assert!(!e["reason"].as_str().unwrap().is_empty());
    }
    // V あき止まりの範囲は 4 cm から胸の線まで（婦人 9 号は 17.25 cm）
    let e = draft_any("vest", json!({"vest_v": 180.0}));
    assert!(e["reason"].as_str().unwrap().contains("4〜17.2 cm"), "{e}");
    for vh in [40.0, 172.5] {
        let d = draft_with("vest", json!({"vest_v": vh, "buttons": 3.0}));
        let f = piece_paths(&d, "FrontBodice", "Stitch");
        assert!((f[0][1].1 - vh).abs() < 1e-6);
    }
    // ボタンは 2〜8 個
    for n in [2.0, 8.0] {
        let d = draft_with("vest", json!({"buttons": n, "below_waist": 200.0}));
        let c = piece_paths(&d, "FrontBodice", "Notch")
            .iter()
            .filter(|c| c.len() == 2 && (c[0].0 + 2.0).abs() < 1e-6 && (c[1].0 - 10.0).abs() < 1e-6)
            .count();
        assert_eq!(c as f64, n);
    }
}

/// 腰の箱ポケット（W-09）: 前身頃の中に口の印（脇の側が上がる）、口布 2 枚・袋布 4 枚。切ると印もパーツもなく、ほかは同じ。
#[test]
fn vest_welt_pocket_marks_sit_inside_the_front() {
    let g = vest_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [json!({}), json!({"dartless": 1.0}), json!({"lining": 0.0})] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("vest", v.clone());
            let off = {
                let mut x = v.clone();
                x["vest_welt"] = json!(0.0);
                draft_with("vest", x)
            };
            let (n1, n0) = (
                piece_paths(&d, "FrontBodice", "Notch"),
                piece_paths(&off, "FrontBodice", "Notch"),
            );
            assert_eq!(n1.len(), n0.len() + 1, "{} {extra}", row["name"]);
            assert_eq!(n1[..n0.len()], n0[..]);
            let mark = &n1[n0.len()];
            assert_eq!(mark.len(), 4);
            // 脇の側が上がり、口の線のまん中はウエストの 1 cm 上
            assert!(mark[2].1 > mark[1].1 && mark[2].0 > mark[1].0);
            assert!(((mark[1].1 + mark[2].1) / 2.0 - 10.0).abs() < 1e-6);
            let ring: Vec<(f64, f64)> = {
                let r = render_of(&d);
                pts(&r["parts"][0]["stitch"])
            };
            for q in mark {
                assert!(inside(&ring, *q), "{} {extra} {q:?}", row["name"]);
            }
            // 前中心のボタン穴の線（前中心から 1 cm 内）より 2 cm 以上脇の側
            assert!(mark[1].0 >= 30.0 - 1e-6);
            // 口の幅: ダーツの幅を引くと 11 cm（収まらなければ 5 mm 単位で狭く、8 cm まで）
            let dartless = v["dartless"].as_f64().unwrap() >= 0.5;
            let w = mark[2].0 - mark[1].0;
            if dartless {
                assert!((w - 110.0).abs() < 1e-6, "{} {w}", row["name"]);
            } else {
                assert!(w > 110.0 - 30.0 && w < 110.0 + 60.0, "{} {w}", row["name"]);
            }
            // ほかのパーツは同じ
            let strip = |x: &Value| -> Vec<Value> {
                x["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| {
                        !["FrontBodice", "VestWelt", "VestWeltBag"]
                            .contains(&p["name"].as_str().unwrap())
                    })
                    .cloned()
                    .collect()
            };
            assert_eq!(strip(&d), strip(&off));
            assert!(
                off["pieces"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|p| p["name"] != "VestWelt")
            );
        }
    }
}

/// 箱ポケットの口布と袋布を作る決まりをまとめても、胸の箱ポケット（J-51・J-52）のパーツは変わらない。
#[test]
fn chest_welt_pieces_keep_their_names_and_sizes() {
    let ps = chest_welt_pieces(100.0, 1.0, 10.0, -500.0);
    assert_eq!(ps.len(), 2);
    assert_eq!(
        (ps[0].name.as_str(), ps[1].name.as_str()),
        ("ChestWelt", "ChestWeltBag")
    );
    assert_eq!(ps[0].labels[0].text_en, "CHEST WELT");
    assert_eq!(ps[1].labels[0].text_en, "CHEST WELT BAG");
    let b = bbox(&geom::contour(&ps[1], Role::Stitch, geom::PER));
    assert!((b[2] - b[0] - 120.0).abs() < 1e-9 && (b[3] - b[1] - 122.0).abs() < 1e-9);
    let vs = welt_pieces(&VEST_WELT_SPEC, 110.0, 1.0, 10.0, -500.0);
    assert_eq!(
        (vs[0].name.as_str(), vs[1].name.as_str()),
        ("VestWelt", "VestWeltBag")
    );
    let b = bbox(&geom::contour(&vs[1], Role::Stitch, geom::PER));
    assert!((b[2] - b[0] - 130.0).abs() < 1e-9 && (b[3] - b[1] - 83.0).abs() < 1e-9);
    assert_eq!(marker::cut_counts("VestWelt"), (2, true));
    assert_eq!(marker::cut_counts("VestWeltBag"), (4, true));
    assert_eq!(marker::fusible_counts("VestWelt"), Some((2, true)));
    assert_eq!(marker::fusible_counts("VestWeltBag"), None);
}

/// 後ろ身頃を裏地の布で裁つ（W-16）: 既定はオン。型紙の線は変えず、後ろ身頃のラベルに印を足すだけ。
/// 用尺は、表地から後ろ身頃を外して裏地に数える。裏地を付けないときは使わない（後ろも表地）。
#[test]
fn vest_back_in_lining_cloth_moves_the_back_to_the_lining_marker() {
    let g = vest_meta();
    let tagged = |d: &Value, name: &str| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["labels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["en"].as_str().unwrap().contains("LINING CLOTH"))
    };
    let strip = |d: &Value| {
        let mut d = d.clone();
        for p in d["pieces"].as_array_mut().unwrap() {
            p["labels"] = json!(null);
        }
        d
    };
    for row in g["sizes"].as_array().unwrap() {
        let on = draft_with("vest", coat_row_values(&g, row, &json!({})));
        let off = draft_with(
            "vest",
            coat_row_values(&g, row, &json!({"vest_back_lining": 0.0})),
        );
        assert!(tagged(&on, "BackBodice") && !tagged(&off, "BackBodice"));
        for n in [
            "FrontBodice",
            "BackFacing",
            "FrontJacketLining",
            "BackJacketLining",
        ] {
            assert!(!tagged(&on, n), "{n}");
        }
        // 線はどれも同じ（ラベルだけが違う）
        assert_eq!(strip(&on), strip(&off), "{}", row["name"]);
        let render = |d: &Value| {
            call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            )
        };
        let (ron, roff) = (render(&on), render(&off));
        let used = |r: &Value, lining: bool| -> (f64, usize) {
            let m = call_json(
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
                    "one_way": false, "folded": false, "lining": lining}),
            );
            assert_eq!(m["ok"], true, "{m}");
            (
                m["length"].as_f64().unwrap(),
                m["placed"].as_array().map_or(0, |a| a.len()),
            )
        };
        let (shell_on, shell_off) = (used(&ron, false), used(&roff, false));
        let (lin_on, lin_off) = (used(&ron, true), used(&roff, true));
        assert!(
            shell_on.0 < shell_off.0 - 100.0,
            "{} {shell_on:?} {shell_off:?}",
            row["name"]
        );
        assert!(
            lin_on.0 > lin_off.0 + 100.0,
            "{} {lin_on:?} {lin_off:?}",
            row["name"]
        );
        // 後ろ身頃の 2 枚が表地から裏地へ移る（枚数の合計は同じ）
        assert_eq!(shell_on.1 + 2, shell_off.1, "{}", row["name"]);
        assert_eq!(lin_on.1, lin_off.1 + 2, "{}", row["name"]);
        // 枚数（左右対称の 2 枚）と芯なしはそのまま
        let b = ron["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "BackBodice")
            .unwrap();
        assert_eq!(b["cutn"], json!([2, true, false]));
        assert!(b["fusn"].is_null());
    }
    // 裏地を付けないときは後ろも表地（印なし。オンでもオフでも同じ型紙）
    let a = draft_with("vest", json!({"lining": 0.0, "vest_back_lining": 1.0}));
    let b = draft_with("vest", json!({"lining": 0.0, "vest_back_lining": 0.0}));
    assert!(!tagged(&a, "BackBodice"));
    assert_eq!(a, b);
}

/// 後ろのベルト（尾錠つき、W-17）: ベルト 2 本と、後ろ身頃のウエストの高さの付け位置の印（コの字）。
/// 身頃・見返し・裏地の線は変わらず、ベルトは後ろ身頃と同じ布（裏地の布で裁つときはラベルに書く）。
#[test]
fn vest_back_belt_adds_two_straps_and_a_mark_on_the_back() {
    use pattern_core::vest::{BELT_BOX, BELT_WIDTH, belt_lengths};
    let g = vest_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"dartless": 1.0}),
            json!({"dartless": 0.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let mut vb = v.clone();
            vb["vest_belt"] = json!(1.0);
            let (off, on) = (draft_with("vest", v.clone()), draft_with("vest", vb));
            assert_eq!(on["warnings"].as_array().unwrap().len(), 0);
            let (po, pn) = (
                off["pieces"].as_array().unwrap(),
                on["pieces"].as_array().unwrap(),
            );
            assert_eq!(pn.len(), po.len() + 2);
            // ベルトのほかは、後ろ身頃に印が 1 本増えるだけ
            for (a, b) in po.iter().zip(pn.iter()) {
                if a["name"] == "BackBodice" {
                    let (xa, xb) = (
                        a["paths"].as_array().unwrap(),
                        b["paths"].as_array().unwrap(),
                    );
                    assert_eq!(xb.len(), xa.len() + 1);
                    assert_eq!(&xb[..xa.len()], &xa[..]);
                    assert_eq!(a["labels"], b["labels"]);
                } else {
                    assert_eq!(a, b);
                }
            }
            // 印: コの字（脇の側があいている）、ウエストの高さをまん中に幅 2 cm、後ろ身頃の線の中
            let mark = piece_paths(&on, "BackBodice", "Notch")
                .into_iter()
                .find(|c| c.len() == 4)
                .unwrap();
            let x = mark[1].0;
            assert_eq!(
                mark,
                vec![
                    (x + BELT_BOX, BELT_WIDTH / 2.0),
                    (x, BELT_WIDTH / 2.0),
                    (x, -BELT_WIDTH / 2.0),
                    (x + BELT_BOX, -BELT_WIDTH / 2.0)
                ]
            );
            let ring = piece_pts(&on, "BackBodice", "Stitch");
            let (cb, side) = ring
                .iter()
                .fold((f64::MAX, f64::MIN), |b, q| (b.0.min(q.0), b.1.max(q.0)));
            assert!(
                x > cb + 60.0 && x + BELT_BOX + 10.0 < side,
                "{}",
                row["name"]
            );
            // ダーツがあれば印はダーツの脇の側の線から、長さはダーツの後ろ中心の側の線から後ろ中心まで
            let darts: Vec<f64> = piece_paths(&on, "BackBodice", "Dart")
                .iter()
                .flatten()
                .filter(|q| q.1.abs() < 1e-6)
                .map(|q| q.0)
                .collect();
            let waist: Vec<f64> = ring
                .windows(2)
                .filter(|w| (w[0].1 > 0.0) != (w[1].1 > 0.0))
                .map(|w| w[0].0 + (0.0 - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0))
                .collect();
            let cb0 = waist.iter().copied().fold(f64::MAX, f64::min);
            let side0 = waist.iter().copied().fold(f64::MIN, f64::max);
            let reach = if darts.is_empty() {
                assert_eq!(v["dartless"], 1.0);
                assert!((x - (cb0 + side0) / 2.0).abs() < 0.5, "{}", row["name"]);
                x - cb0
            } else {
                let (a, b) = (
                    darts.iter().copied().fold(f64::MAX, f64::min),
                    darts.iter().copied().fold(f64::MIN, f64::max),
                );
                assert!((x - b).abs() < 1e-6 && b - a > 5.0);
                a - cb0
            };
            // ベルト: 幅は二つ折りで 4 cm、長さは決まりどおり。ほかのパーツの下に並ぶ
            let want = belt_lengths(reach);
            let bb = |n: &str| bbox(&piece_pts(&on, n, "Stitch"));
            let (t, k) = (bb("VestBeltTongue"), bb("VestBeltBuckle"));
            assert!(
                (t[2] - t[0] - want.0).abs() < 0.5,
                "{} {t:?} {want:?}",
                row["name"]
            );
            assert!(
                (k[2] - k[0] - want.1).abs() < 0.5,
                "{} {k:?} {want:?}",
                row["name"]
            );
            assert!(((t[2] - t[0]) - (k[2] - k[0]) - 60.0).abs() < 1e-6);
            for r in [t, k] {
                assert!((r[3] - r[1] - 2.0 * BELT_WIDTH).abs() < 1e-6);
            }
            let low = po
                .iter()
                .map(|p| p["name"].as_str().unwrap())
                .map(|n| bbox(&piece_pts(&off, n, "Stitch"))[1])
                .fold(f64::MAX, f64::min);
            assert!(t[3] < low - 100.0 && k[0] > t[2] + 100.0);
            // 布: 後ろ身頃と同じ
            let en = |n: &str| {
                pn.iter().find(|p| p["name"] == n).unwrap()["labels"][0]["en"]
                    .as_str()
                    .unwrap()
                    .to_string()
            };
            assert_eq!(en("VestBeltTongue"), "VEST BELT TONGUE (LINING CLOTH)");
            assert_eq!(en("VestBeltBuckle"), "VEST BELT BUCKLE (LINING CLOTH)");
        }
    }
    // 後ろを表地で裁つとき・裏地なしのときは、ベルトも表地（表地の用尺に入る）
    for extra in [
        json!({"vest_belt": 1.0, "vest_back_lining": 0.0}),
        json!({"vest_belt": 1.0, "lining": 0.0}),
    ] {
        let d = draft_with("vest", extra.clone());
        let r = call_json(
            json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
        );
        for p in r["parts"].as_array().unwrap() {
            let n = p["name"].as_str().unwrap();
            if n.starts_with("VestBelt") {
                assert!(!p["labels"][0]["en"].as_str().unwrap().contains("LINING"));
                assert_eq!(p["cutn"], json!([1, false, false]));
                assert!(p["fusn"].is_null());
            }
        }
        let count = |parts: &Value| {
            let m = call_json(
                json!({"op": "marker", "parts": parts, "fabric_width": 1100.0,
                    "one_way": false, "folded": false, "lining": false}),
            );
            assert_eq!(m["ok"], true, "{m}");
            m["placed"].as_array().map_or(0, |a| a.len())
        };
        let mut no = extra.clone();
        no["vest_belt"] = json!(0.0);
        let d0 = draft_with("vest", no);
        let r0 = call_json(
            json!({"op": "render", "seam": d0["seam"], "pieces": d0["pieces"], "counts": true}),
        );
        assert_eq!(count(&r["parts"]), count(&r0["parts"]) + 2, "{extra}");
    }
}

/// ほかのアイテムは、ベストの新しい欄（W-14〜W-17）を送られても読まない。
#[test]
fn other_garments_ignore_the_new_vest_fields() {
    for id in [
        "jacket",
        "coat",
        "bodice",
        "bodice_sleeve",
        "dress",
        "tight",
        "pants",
    ] {
        let base = draft_with(id, json!({}));
        let d = draft_with(
            id,
            json!({"vest_v": 60.0, "vest_back_lining": 1.0, "vest_belt": 1.0}),
        );
        assert_eq!(d, base, "{id}");
    }
}

/// 子どもの号（S-17〜S-19）の行。
fn kid_rows(id: &str) -> Vec<Value> {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "k")
        .cloned()
        .collect()
}

/// 子どもの号で見本を当てたときの値（app.js の KID_STYLE と同じ式、S-17・S-18・S-20・S-21）。
fn kid_style(row: &Value, style: &str) -> Value {
    let r = &row["values"];
    let f = |k: &str| r[k].as_f64().unwrap();
    let r5 = |x: f64| (x / 5.0).round() * 5.0;
    let pocket = r5(0.135 * (f("bust") + f("bust_ease"))).max(90.0);
    let mut v = r.clone();
    let mut set = |k: &str, x: f64| v[k] = json!(x);
    for k in ["lining", "two_piece_sleeve"] {
        set(k, 1.0);
    }
    set("shoulder_pad", 0.0);
    set("sleeve_vent", 60.0);
    set("pocket_width", pocket);
    if style == "coat" {
        for k in ["chest_pocket", "chest_welt"] {
            set(k, 1.0);
        }
        return v;
    }
    set("pocket_depth", pocket.min(110.0));
    set("back_vent", r5(0.55 * f("below_waist")).max(100.0));
    if style != "plain" {
        set("tailored_collar", 1.0);
    }
    if style == "tailored" {
        set("lapel_buttons", 2.0);
    }
    if style == "double" {
        set("lapel_peaked", 1.0);
        set("double_breasted", 1.0);
        // 見返し幅はどの号も 5.5 cm（内の列のボタンを受ける幅 = 持ち出し 4〜5.5 cm 以上、S-21）。ラペルの幅は号の値
        set("facing_width", 55.0);
        set("pocket_width", (pocket - 20.0).max(80.0));
    }
    v
}

/// 製図して、注意がなく、裁ち線どうしが交わらないことを確かめる。パーツごとの線の点の数（形の組み立て）を返す。
fn kid_draft_clean(id: &str, what: &str, v: &Value) -> Vec<String> {
    let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
    assert_eq!(d["ok"], true, "{id} {what}: {d}");
    assert_eq!(
        d["warnings"].as_array().unwrap().len(),
        0,
        "{id} {what}: {}",
        d["warnings"]
    );
    let r = render_of(&d);
    let parts: Vec<(String, Vec<(f64, f64)>)> = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["name"].as_str().unwrap().to_string(), pts(&p["cut"])))
        .collect();
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            let (xi, xj, yi, yj) = (
                span_206(&parts[i].1, 0),
                span_206(&parts[j].1, 0),
                span_206(&parts[i].1, 1),
                span_206(&parts[j].1, 1),
            );
            let apart = xi.1 < xj.0 || xj.1 < xi.0 || yi.1 < yj.0 || yj.1 < yi.0;
            assert!(
                apart || !cuts_cross(&parts[i].1, &parts[j].1),
                "{id} {what}: {} x {}",
                parts[i].0,
                parts[j].0
            );
        }
    }
    // 用尺（表地・裏地・接着芯）も並ぶ
    for (lining, fusible) in [(false, false), (true, false), (false, true)] {
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
            "one_way": false, "folded": false, "lining": lining, "fusible": fusible}),
        );
        assert!(
            m["ok"] == true
                || m["reason"]
                    .as_str()
                    .is_some_and(|s| s.contains("ありません")),
            "{id} {what} {lining} {fusible}: {}",
            m["reason"]
        );
    }
    d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            format!(
                "{}:{}",
                p["name"].as_str().unwrap(),
                p["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| q["pts"].as_array().unwrap().len().to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect()
}

#[test]
fn kid_jacket_coat_vest_rows() {
    // 子どものジャケット・コート・ベスト（S-17〜S-19）: 100〜150 の 6 号。値は子どもの表から決める
    for id in ["jacket", "coat", "vest"] {
        let rows = kid_rows(id);
        let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["100", "110", "120", "130", "140", "150"], "{id}");
        for r in &rows {
            assert_eq!(
                r["label"],
                format!("子ども {}", r["name"].as_str().unwrap())
            );
            assert_eq!(r["values"]["dartless"], 1.0);
            // 肩パッド・首や裾のひもの欄は号の値にない（肩パッドは見本でも 0）
            assert!(r["values"].get("shoulder_pad").is_none());
        }
    }
    let of = |id: &str, n: usize, k: &str| kid_rows(id)[n]["values"][k].as_f64().unwrap();
    // ジャケット: ゆとり 15 cm、丈 17.5〜20 cm、袖丈はシャツ + 1 cm、ボタン 4 個、持ち出し 1.5 cm、ラペルは肩幅に比例
    for (n, below, sleeve, cuff, lapel, gorge) in [
        (0, 175.0, 340.0, 194.0, 55.0, 30.0),
        (5, 200.0, 500.0, 238.0, 70.0, 38.0),
    ] {
        assert_eq!(of("jacket", n, "bust_ease"), 150.0);
        assert_eq!(of("jacket", n, "below_waist"), below);
        assert_eq!(of("jacket", n, "sleeve_length"), sleeve);
        assert_eq!(of("jacket", n, "cuff_width"), cuff);
        assert_eq!(of("jacket", n, "lapel_width"), lapel);
        assert_eq!(of("jacket", n, "gorge_depth"), gorge);
        assert_eq!(of("jacket", n, "buttons"), 4.0);
        assert_eq!(of("jacket", n, "front_extension"), 15.0);
        assert_eq!(of("jacket", n, "facing_width"), 45.0);
    }
    // コート: ゆとり 19 cm、丈はパンツ丈の半分（ひざ上）、ベンツなし、ポケットの深さは号の値
    for (n, below, sleeve, depth) in [(0, 280.0, 360.0, 115.0), (5, 455.0, 520.0, 145.0)] {
        assert_eq!(of("coat", n, "bust_ease"), 190.0);
        assert_eq!(of("coat", n, "below_waist"), below);
        assert_eq!(of("coat", n, "sleeve_length"), sleeve);
        assert_eq!(of("coat", n, "back_vent"), 0.0);
        assert_eq!(of("coat", n, "pocket_depth"), depth);
        assert_eq!(of("coat", n, "front_extension"), 20.0);
    }
    // ベスト: ゆとり 13 cm、丈と V あき止まりは背丈の 0.26 倍、ボタン 4 個、肩を狭める量・袖ぐり・見返しは小さく
    for (n, below, point) in [(0, 65.0, 25.0), (5, 90.0, 35.0)] {
        assert_eq!(of("vest", n, "bust_ease"), 130.0);
        assert_eq!(of("vest", n, "below_waist"), below);
        assert_eq!(of("vest", n, "vest_v"), below);
        assert_eq!(of("vest", n, "vest_point"), point);
        assert_eq!(of("vest", n, "buttons"), 4.0);
        assert_eq!(of("vest", n, "shoulder_narrow"), 5.0);
        assert_eq!(of("vest", n, "armhole_raise"), -10.0);
        assert_eq!(of("vest", n, "facing_width"), 30.0);
    }
}

#[test]
fn kid_jacket_and_coat_draft_every_size_and_style() {
    // どの号も、既定と見本（子どもの差し替え後）と形の組み合わせが注意なしで製図でき、裁ち線が交わらず、
    // 同じ見本なら号によらず形の組み立てが同じ（グレーディングで重ねられる）
    let extras = [
        json!({}),
        json!({"lining": 0.0}),
        json!({"hip_flap": 1.0, "pocket_round": 1.0}),
        json!({"two_piece_sleeve": 0.0, "sleeve_vent": 0.0, "back_vent": 0.0}),
    ];
    for (id, styles) in [
        ("jacket", &["plain", "tailored", "double"][..]),
        ("coat", &["coat"][..]),
    ] {
        let rows = kid_rows(id);
        let mut base: Option<Vec<String>> = None;
        for row in &rows {
            let s = kid_draft_clean(id, &format!("{} 既定", row["name"]), &row["values"]);
            assert_eq!(base.get_or_insert(s.clone()), &s, "{id} {}", row["name"]);
        }
        for style in styles {
            for extra in &extras {
                let mut base: Option<Vec<String>> = None;
                for row in &rows {
                    let name = row["name"].as_str().unwrap();
                    let mut v = kid_style(row, style);
                    for (k, x) in extra.as_object().unwrap() {
                        v[k] = x.clone();
                    }
                    // 100 のダブルも作れる（重なりと見返しが肩幅に比例して小さくなった、S-21）
                    let s = kid_draft_clean(id, &format!("{name} {style} {extra}"), &v);
                    assert_eq!(
                        base.get_or_insert(s.clone()),
                        &s,
                        "{id} {name} {style} {extra}"
                    );
                }
            }
        }
    }
}

#[test]
fn kid_vest_drafts_every_size() {
    let rows = kid_rows("vest");
    for extra in [
        json!({}),
        json!({"lining": 0.0}),
        json!({"vest_welt": 0.0, "vest_point": 0.0}),
        json!({"vest_back_lining": 0.0}),
        json!({"buttons": 3.0}),
    ] {
        let mut base: Option<Vec<String>> = None;
        for row in &rows {
            let mut v = row["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let s = kid_draft_clean("vest", &format!("{} {extra}", row["name"]), &v);
            assert_eq!(base.get_or_insert(s.clone()), &s, "{} {extra}", row["name"]);
        }
    }
}

#[test]
fn hip_pocket_mouth_rises_only_for_small_chests() {
    // 腰のポケットの口の高さ（S-17）: 胸囲 77 cm（婦人 5 号）以上と、胸囲が送られないときは今までどおり
    for b in [770.0, 830.0, 1020.0, f64::NAN, 0.0] {
        assert_eq!(hip_pocket_drop("jacket", b), JACKET_POCKET_DROP);
        assert_eq!(hip_pocket_drop("coat", b), COAT_POCKET_DROP);
    }
    assert_eq!(hip_pocket_drop("jacket", 520.0), 40.0);
    assert_eq!(hip_pocket_drop("jacket", 740.0), 60.0);
    assert_eq!(hip_pocket_drop("jacket", 680.0), 55.0);
    assert_eq!(hip_pocket_drop("coat", 520.0), 70.0);
    assert_eq!(hip_pocket_drop("coat", 740.0), 95.0);
    // 子ども 100 のジャケット: 口はウエストの 4 cm 下（前身頃の角の印は口の 3 mm 内側）
    let row = &kid_rows("jacket")[0];
    let v = kid_style(row, "plain");
    let d = draft_with("jacket", v);
    let front = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "FrontBodice")
        .unwrap();
    let top = front["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 3)
        .flat_map(|q| pts(&q["pts"]))
        .filter(|p| (p.1 + 40.0 + 3.0).abs() < 1e-6)
        .count();
    assert!(top >= 2, "{}", front["paths"]);
}

/// 前身頃のボタン穴の線（横の印。`x0` から 12 mm）の高さ（上から）。
fn hole_ys_214(d: &Value, x0: f64) -> Vec<f64> {
    let front = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "FrontBodice")
        .unwrap();
    let mut ys: Vec<f64> = front["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["role"] == "Notch")
        .map(|q| pts(&q["pts"]))
        .filter(|c| {
            c.len() == 2
                && (c[0].0 - x0).abs() < 1e-6
                && (c[1].0 - x0 - 12.0).abs() < 1e-6
                && (c[0].1 - c[1].1).abs() < 1e-9
        })
        .map(|c| c[0].1)
        .collect();
    ys.sort_by(|a, b| b.total_cmp(a));
    ys
}

/// 子どもの号ごとの衿とラペルの値（S-21）: 号、衿腰、衿幅、刻み、衿先、ゴージ線の下がり、ボタンの間隔、ダブルの持ち出し、前端から外の列まで。
const KID_LAPEL_214: [(&str, [f64; 8]); 6] = [
    ("100", [18.0, 28.0, 25.0, 22.0, 21.0, 65.0, 40.0, 15.0]),
    ("110", [19.0, 30.0, 26.0, 24.0, 23.0, 70.0, 45.0, 15.0]),
    ("120", [20.0, 32.0, 28.0, 26.0, 24.0, 75.0, 45.0, 15.0]),
    ("130", [22.0, 35.0, 30.0, 28.0, 26.0, 80.0, 50.0, 15.0]),
    ("140", [23.0, 37.0, 32.0, 29.0, 28.0, 85.0, 55.0, 20.0]),
    ("150", [24.0, 39.0, 34.0, 31.0, 29.0, 90.0, 55.0, 20.0]),
];

#[test]
fn kid_lapel_scale_leaves_adult_sizes_alone() {
    // 子どもの衿とラペルの釣り合い（S-21）: 肩幅 37 cm 以上・背丈 38 cm 以上と、値がないときは大人の値そのまま
    for sh in [370.0, 380.0, 470.0, 600.0, f64::NAN, f64::INFINITY] {
        assert_eq!(kid_lapel_scale(sh), 1.0);
        for peaked in [false, true] {
            assert_eq!(lapel_dims(sh, peaked), lapel::LapelDims::default());
        }
        assert_eq!(db_extension(sh).to_bits(), lapel::DB_EXTENSION.to_bits());
        for x in [
            lapel::DB_EXTENSION,
            lapel::DB_BUTTON_IN,
            lapel::DB_BUTTON_CLEAR,
            DB_CHEST_CLEAR,
        ] {
            assert_eq!(db_len(x, sh).to_bits(), x.to_bits());
        }
    }
    for bl in [380.0, 440.0, 480.0, f64::NAN] {
        assert_eq!(lapel_pitch(bl), lapel::BUTTON_PITCH);
    }
    assert!(shoulder_of(&json!({})).is_nan());
    // 大人の号（婦人・紳士）と既定はどれも大人の側、子どもの号はどれも子どもの側
    let m = call_json(json!({"op": "meta"}));
    for id in ["jacket", "coat"] {
        let g = m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap();
        let def = |k: &str| {
            g["fields"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["name"] == k)
                .unwrap()["default"]
                .as_f64()
                .unwrap()
        };
        assert!(def("shoulder_width") >= KID_LAPEL_SHOULDER);
        assert!(def("back_length") >= KID_LAPEL_BACK);
        for r in g["sizes"].as_array().unwrap() {
            let get = |k: &str| r["values"][k].as_f64().unwrap_or(def(k));
            let kid = r["table"] == "k";
            assert_eq!(get("shoulder_width") < KID_LAPEL_SHOULDER, kid, "{r}");
            assert_eq!(get("back_length") < KID_LAPEL_BACK, kid, "{r}");
        }
        // 子どもの号の値（1 mm 単位、ボタンの間隔とダブルの幅は 5 mm 単位）
        for (row, (name, want)) in kid_rows(id).iter().zip(KID_LAPEL_214) {
            assert_eq!(row["name"], name);
            let (sh, bl) = (
                row["values"]["shoulder_width"].as_f64().unwrap(),
                row["values"]["back_length"].as_f64().unwrap(),
            );
            let d = lapel_dims(sh, false);
            assert_eq!(
                [d.stand, d.fall, d.notch, d.collar_end, d.gorge_drop],
                want[..5],
                "{name}"
            );
            assert_eq!(d.roll_in, d.stand - 5.0);
            assert_eq!(lapel_dims(sh, true).notch, lapel::NOTCH);
            assert_eq!(lapel_pitch(bl), want[5], "{name}");
            assert_eq!(db_extension(sh), want[6], "{name}");
            assert_eq!(db_len(lapel::DB_BUTTON_IN, sh), want[7], "{name}");
        }
    }
    // 比例の下限は 0.65 倍
    assert_eq!(kid_lapel_scale(100.0), KID_LAPEL_MIN);
    assert_eq!(lapel_pitch(100.0), 65.0);
    assert_eq!(db_extension(0.0), 35.0);
    assert_eq!(db_extension(277.5), 45.0);
}

#[test]
fn kid_tailored_collar_and_buttons_follow_the_size() {
    // 子どもの号のテーラードカラー（S-21）: 衿の後ろ中心の幅は 衿腰 + 衿幅、ボタンの型のボタンはウエストをまん中に
    // 背丈に合わせた間隔、折り返り止まりは 1 個目の 1.5 cm 上
    for id in ["jacket", "coat"] {
        for (row, (name, want)) in kid_rows(id).iter().zip(KID_LAPEL_214) {
            for style in 1..=lapel::STYLE_BUTTONS_MAX {
                for peaked in [0.0, 1.0] {
                    let mut v = row["values"].clone();
                    v["tailored_collar"] = json!(1.0);
                    v["lapel_buttons"] = json!(style as f64);
                    v["lapel_peaked"] = json!(peaked);
                    let tag = format!("{id} {name} {style} {peaked}");
                    let d = call_json(json!({"op": "draft", "garment": id, "values": v}));
                    if d["ok"] != true {
                        // 小さい号のピークドラペルは、衿先がラペルの上の辺にかかる組み合わせだけ理由つきで断る
                        assert!(
                            peaked > 0.5 && (name == "100" || name == "110"),
                            "{tag}: {d}"
                        );
                        assert_eq!(d["field"], "tailored_collar", "{tag}");
                        assert!(d["reason"].as_str().unwrap().contains("衿先"), "{tag}: {d}");
                        continue;
                    }
                    let ys = hole_ys_214(&d, -2.0);
                    assert_eq!(ys.len(), style, "{tag}");
                    for w in ys.windows(2) {
                        assert!((w[0] - w[1] - want[5]).abs() < 1e-9, "{tag} {ys:?}");
                    }
                    let mid = (ys[0] + ys[style - 1]) / 2.0;
                    let edge = piece_pts(&d, "FrontBodice", "Stitch");
                    assert!(
                        edge.iter()
                            .any(|q| (q.1 - ys[0] - lapel::BREAK_ABOVE_BUTTON).abs() < 1e-6),
                        "{tag}"
                    );
                    // ウエストの前中心がまん中（号・ボタンの数によらず同じ高さ）
                    let one = {
                        let mut z = v.clone();
                        z["lapel_buttons"] = json!(1.0);
                        z["lapel_peaked"] = json!(0.0);
                        hole_ys_214(&draft_with(id, z), -2.0)[0]
                    };
                    assert!((mid - one).abs() < 1e-9, "{tag}");
                    for (c, turn) in [
                        ("TailoredCollar", lapel::TURN_COLLAR),
                        ("TailoredUnderCollar", 0.0),
                    ] {
                        let cb = piece_pts(&d, c, "Stitch");
                        assert!((cb[0].0 - cb[1].0).abs() < 1e-9, "{tag} {c}");
                        assert!(
                            (cb[0].1 - cb[1].1 - want[0] - want[1] - turn).abs() < 1e-9,
                            "{tag} {c}: {}",
                            cb[0].1 - cb[1].1
                        );
                    }
                }
            }
        }
    }
    // 大人の号は今までどおり 10 cm おき、衿の幅は 2.5 + 4 cm
    let d = draft_with(
        "jacket",
        json!({"tailored_collar": 1.0, "lapel_buttons": 3.0}),
    );
    let ys = hole_ys_214(&d, -2.0);
    assert_eq!(ys.len(), 3);
    assert!((ys[0] - ys[1] - lapel::BUTTON_PITCH).abs() < 1e-9);
    let cb = piece_pts(&d, "TailoredUnderCollar", "Stitch");
    assert!((cb[0].1 - cb[1].1 - lapel::STAND - lapel::FALL).abs() < 1e-9);
}

#[test]
fn kid_double_breasted_fits_every_size() {
    // 子どもの号のダブルの前合わせ（S-21）: 持ち出し・列の位置・見返し幅の下限が肩幅に合わせて小さくなり、100 でも作れる
    for id in ["jacket", "coat"] {
        let mut shapes: Vec<Option<Vec<String>>> = vec![None; 8];
        for (row, (name, want)) in kid_rows(id).iter().zip(KID_LAPEL_214) {
            let (ext, off) = (want[6], want[6] - want[7]);
            // 見返し幅はどの号も 5.5 cm で足りる（見本の値）
            let fw = 55.0;
            assert!(fw >= ext, "{name}");
            for style in 0..=lapel::STYLE_BUTTONS_MAX {
                for peaked in [0.0, 1.0] {
                    let mut v = row["values"].clone();
                    v["tailored_collar"] = json!(1.0);
                    v["double_breasted"] = json!(1.0);
                    v["lapel_buttons"] = json!(style as f64);
                    v["lapel_peaked"] = json!(peaked);
                    v["facing_width"] = json!(fw);
                    let tag = format!("{id} {name} {style} {peaked}");
                    let shape = kid_draft_clean(id, &tag, &v);
                    // 同じ形の組み合わせなら号によらず形の組み立てが同じ（グレーディングで重ねられる）
                    let slot = &mut shapes[style * 2 + peaked as usize];
                    assert_eq!(slot.get_or_insert(shape.clone()), &shape, "{tag}");
                    let d = draft_with(id, v.clone());
                    // 前端は前中心から持ち出しの幅、外の列（ボタン穴）は前端から want[7]、内の列はその左右対称
                    let edge = piece_pts(&d, "FrontBodice", "Stitch");
                    assert!((edge[0].0 + ext).abs() < 1e-9, "{tag}: {}", edge[0].0);
                    let rows = if style == 0 { lapel::DB_ROWS } else { style };
                    let ys = hole_ys_214(&d, -off - 2.0);
                    assert_eq!(ys.len(), rows, "{tag}");
                    for w in ys.windows(2) {
                        assert!((w[0] - w[1] - want[5]).abs() < 1e-9, "{tag}");
                    }
                    // 内の列のボタン（十字の横）は見返しの内側の線より want[7] 以上、前端の側
                    let front = d["pieces"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|p| p["name"] == "FrontBodice")
                        .unwrap();
                    let crosses = front["paths"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|q| q["role"] == "Notch")
                        .map(|q| pts(&q["pts"]))
                        .filter(|c| {
                            c.len() == 2
                                && (c[0].0 - off + 5.0).abs() < 1e-6
                                && (c[1].0 - off - 5.0).abs() < 1e-6
                        })
                        .count();
                    assert_eq!(crosses, rows, "{tag}");
                    assert!(fw >= off + want[7], "{tag}");
                    // 見返し幅が足りないと、その号の幅で理由を返す
                    let mut z = v.clone();
                    z["facing_width"] = json!(ext - 5.0);
                    let e = call_json(json!({"op": "draft", "garment": id, "values": z}));
                    assert_eq!(e["ok"], false, "{tag}");
                    assert_eq!(e["field"], "facing_width", "{tag}: {e}");
                    assert!(
                        e["reason"]
                            .as_str()
                            .unwrap()
                            .contains(&format!("{:.0} cm 以上", ext / 10.0)),
                        "{tag}: {e}"
                    );
                }
            }
        }
    }
}

// ---- パーカー（仮の決め H-01〜H-16） ----

fn hoodie_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "hoodie")
        .unwrap()
        .clone()
}

/// 欄（H-01）: T シャツの採寸と、パーカーの形。T シャツのラグラン袖（raglan）・フードの有無・衿ぐりのリブ・袖なしの欄はない
/// （ラグラン袖は hoodie_raglan、H-21）。
#[test]
fn hoodie_meta_lists_only_the_fields_a_hoodie_uses() {
    let g = hoodie_meta();
    assert_eq!(g["ja"], "パーカー");
    let names: Vec<&str> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "back_length",
            "shoulder_width",
            "neck",
            "bust_ease",
            "hip_ease",
            "seam_allowance",
            "below_waist",
            "hoodie_raglan",
            "neck_drop",
            "neck_widen",
            "armhole_drop",
            "shoulder_drop",
            "sleeve_length",
            "cuff_width",
            "hem_rib",
            "hem_ratio",
            "cuff_rib",
            "cuff_ratio",
            "hood_height",
            "hood_width",
            "hood_gusset",
            "hem",
            "front_zip",
            "kangaroo",
            "hood_cord",
        ]
    );
    let f = |n: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == n)
            .unwrap()
            .clone()
    };
    // 既定（H-02〜H-05・H-07・H-12）: ゆったり、丈と袖丈はリブを含む、2 枚はぎ・かぶり・ポケットつき・ひもなし
    for (n, d, unit) in [
        ("bust_ease", 160.0, "mm"),
        ("hip_ease", 100.0, "mm"),
        ("below_waist", 250.0, "mm"),
        ("sleeve_length", 600.0, "mm"),
        ("hem_rib", 60.0, "mm"),
        ("cuff_rib", 60.0, "mm"),
        ("hem_ratio", 0.85, "ratio"),
        ("cuff_ratio", 0.8, "ratio"),
        ("hood_gusset", 0.0, "mm"),
        ("shoulder_drop", 0.0, "mm"),
        ("front_zip", 0.0, "flag"),
        ("kangaroo", 1.0, "flag"),
        ("hood_cord", 0.0, "flag"),
    ] {
        assert_eq!(f(n)["default"], json!(d), "{n}");
        assert_eq!(f(n)["unit"], unit, "{n}");
    }
    // 号の表（H-14・H-15）: 婦人 6・紳士 5・子ども 6。子どもの号はリブ 4 cm、衿ぐりは広げない
    let rows = g["sizes"].as_array().unwrap();
    assert_eq!(rows.len(), 17);
    let row = |n: &str| rows.iter().find(|r| r["name"] == n).unwrap()["values"].clone();
    assert_eq!(row("M")["bust_ease"], 180.0);
    assert_eq!(row("M")["below_waist"], 250.0);
    assert_eq!(row("M")["sleeve_length"], 640.0);
    assert_eq!(row("100")["hem_rib"], 40.0);
    assert_eq!(row("100")["neck_widen"], 0.0);
    assert_eq!(row("100")["sleeve_length"], 340.0);
    assert_eq!(row("150")["sleeve_length"], 510.0);
    assert_eq!(row("150")["hood_height"], 320.0);
    assert_eq!(
        row("9"),
        json!({"hip": 910.0, "bust": 830.0, "shoulder_width": 380.0})
    );
}

/// どの号でも、かぶり・前あき・3 枚はぎ・ポケットなし・ひも で、注意なしに作れ、パーツが重ならず、用尺が出る。
#[test]
fn hoodie_drafts_every_size_without_warnings_or_overlaps() {
    let g = hoodie_meta();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        for extra in [
            json!({}),
            json!({"front_zip": 1.0}),
            json!({"hood_gusset": 80.0}),
            json!({"front_zip": 1.0, "hood_gusset": 60.0, "kangaroo": 0.0}),
            json!({"hood_gusset": 100.0, "kangaroo": 0.0, "hem_ratio": 1.0, "cuff_ratio": 0.6}),
            json!({"hood_cord": 1.0, "front_zip": 1.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "hoodie", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            let on = |k: &str| v[k].as_f64().unwrap() >= 0.5;
            let cord = on("hood_cord");
            let warns = d["warnings"].as_array().unwrap();
            // 子どもの号でひもを入れると、付けずに注意を出す（H-13）。ほかは注意なし
            if cord && kid {
                assert_eq!(warns.len(), 1, "{}", row["name"]);
                assert_eq!(warns[0]["field"], "hood_cord");
                assert!(warns[0]["reason"].as_str().unwrap().contains("JIS L 4129"));
            } else {
                assert_eq!(warns.len(), 0, "{} {extra}: {}", row["name"], d["warnings"]);
            }
            let eyelet = d["pieces"].as_array().unwrap().iter().any(|p| {
                p["labels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["en"] == "EYELET")
            });
            assert_eq!(eyelet, cord && !kid, "{} {extra}", row["name"]);
            assert_eq!(d["fit"]["cord_length"].is_number(), cord && !kid);
            assert_eq!(d["fit"]["zip_length"].is_number(), on("front_zip"));
            // フードの付け線 = 衿ぐり（H-06）
            let (hb, nl) = (
                d["fit"]["hood_base"].as_f64().unwrap(),
                d["fit"]["neckline"].as_f64().unwrap(),
            );
            assert!((hb - nl).abs() < 1e-6, "{} {extra}", row["name"]);
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let zip = on("front_zip");
            let mut want = vec![
                if zip { "FrontHoodie" } else { "FrontTee" },
                "BackTee",
                "TeeSleeve",
                "Hood",
            ];
            if v["hood_gusset"].as_f64().unwrap() > 0.0 {
                want.push("HoodGusset");
            }
            if on("kangaroo") {
                want.push(if zip {
                    "KangarooHalf"
                } else {
                    "KangarooPocket"
                });
            }
            // 裾のリブは脇ではぐ（H-20）: かぶりは前・後ろ同じ形を 2 枚、前あきは後ろ 1 枚 + 前 2 枚
            if zip {
                want.extend(["HemRibBack", "HemRibFront", "CuffRib"]);
            } else {
                want.extend(["HemRib", "CuffRib"]);
            }
            assert_eq!(names, want, "{} {extra}", row["name"]);
            // 枚数（H-08・H-10・H-20）: 芯はなし
            for p in parts {
                let (n, mirror) = (
                    p["cutn"][0].as_u64().unwrap(),
                    p["cutn"][1].as_bool().unwrap(),
                );
                let w = match p["name"].as_str().unwrap() {
                    "FrontHoodie" | "KangarooHalf" | "TeeSleeve" | "Hood" => (2, true),
                    "CuffRib" | "HemRib" | "HemRibFront" => (2, false),
                    _ => (1, false),
                };
                assert_eq!((n, mirror), w, "{} {}", row["name"], p["name"]);
                assert!(p["fusn"].is_null(), "{}", p["name"]);
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            // 150 cm 幅（一方向）・110 cm 幅・二つ折りの 150 cm 幅のどれにも並ぶ（H-20。裾のリブが 1 本のときは二つ折りに入らなかった）
            for (width, one_way, folded) in [
                (1500.0, true, false),
                (1100.0, false, false),
                (1500.0, true, true),
            ] {
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": one_way, "folded": folded}),
                );
                assert_eq!(
                    m["ok"], true,
                    "{} {extra} {width} {folded}: {m}",
                    row["name"]
                );
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 仕上がり（H-03〜H-05）: 婦人 9 号で、身頃の裾は丈 − リブ、リブの長さは比のとおり。
#[test]
fn hoodie_body_and_ribs_follow_the_finished_lengths() {
    let d = draft_ok("hoodie");
    let fit = &d["fit"];
    let back = piece_pts(&d, "BackTee", "Stitch");
    let low = back.iter().map(|q| q.1).fold(f64::MAX, f64::min);
    assert!((low + 190.0).abs() < 1e-6, "{low}");
    let around = fit["hem_around"].as_f64().unwrap();
    // 脇ではぐ前・後ろの 2 枚（H-20）: 1 枚 = 裾の半周 × 0.85 を mm に丸める
    assert_eq!(
        fit["hem_rib_length"],
        json!(2.0 * (around / 2.0 * 0.85).round())
    );
    assert_eq!(fit["cuff_rib_length"], 192.0);
    // 裾の一周は胸回り（83 + 16 cm）より狭くない
    assert!(around >= 990.0 - 1e-6, "{around}");
    // リブの幅と丈を変えると、身頃の裾がその分動く
    let d2 = draft_with("hoodie", json!({"hem_rib": 80.0, "below_waist": 300.0}));
    let low2 = piece_pts(&d2, "BackTee", "Stitch")
        .iter()
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    assert!((low2 + 220.0).abs() < 1e-6, "{low2}");
    // DXF の枚数の行: 袖口のリブは 2 枚、前あきの前身頃は左右 1 組
    assert_eq!(cut_line_en("CuffRib"), "CUT 2");
    assert_eq!(cut_line_en("FrontHoodie"), "CUT 2 (1 PAIR)");
    assert_eq!(cut_line_en("KangarooHalf"), "CUT 2 (1 PAIR)");
    assert_eq!(cut_line_en("HemRib"), "CUT 2");
    assert_eq!(cut_line_en("HemRibBack"), "CUT 1");
    assert_eq!(cut_line_en("HemRibFront"), "CUT 2");
    assert_eq!(cut_line_en("HoodGusset"), "CUT 1");
}

/// パーカーにない欄（ラグラン袖・フードなし・袖なし・衿ぐりのリブ）は送られても読まない。
#[test]
fn hoodie_ignores_fields_it_does_not_have() {
    let base = draft_ok("hoodie");
    let d = draft_with(
        "hoodie",
        json!({"raglan": 1.0, "hood": 0.0, "tank": 1.0, "rib_width": 99.0, "rib_ratio": 5.0}),
    );
    assert_eq!(d, base);
}

#[test]
fn hoodie_rejects_values_it_cannot_draft() {
    for (v, field) in [
        (json!({"hood_gusset": 30.0}), "hood_gusset"),
        (json!({"hem_rib": 120.0}), "hem_rib"),
        (json!({"below_waist": 100.0}), "below_waist"),
        (json!({"sleeve_length": 100.0}), "sleeve_length"),
        (json!({"hood_cord": 1.0, "hem": 15.0}), "hem"),
        (json!({"front_zip": "x"}), "front_zip"),
        (json!({"bust_ease": 400.0}), "bust_ease"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "hoodie", "values": v}));
        assert_eq!(r["ok"], false, "{v}: {r}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    // 文は cm（丈はリブを含む範囲）
    let r =
        call_json(json!({"op": "draft", "garment": "hoodie", "values": {"below_waist": 100.0}}));
    assert!(
        r["reason"].as_str().unwrap().contains("16.0〜56.0 cm"),
        "{r}"
    );
}

/// 製図の並び（H-16）: ヒップが胸囲よりずっと大きく丈が短いと脇のカーブが外へ出る。上の列が重ならないよう右へずらす。
#[test]
fn hoodie_layout_moves_right_when_the_side_bulges() {
    let v = json!({"bust": 890.0, "hip": 1414.0, "bust_ease": 125.0, "hip_ease": 258.0,
        "seam_allowance": 20.0, "below_waist": 254.0, "hem_rib": 95.0});
    for zip in [0.0, 1.0] {
        let mut v = v.clone();
        v["front_zip"] = json!(zip);
        let d = draft_with("hoodie", v);
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
        for i in 0..bb.len() {
            for j in i + 1..bb.len() {
                let (a, b) = (bb[i], bb[j]);
                assert!(
                    a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                        || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                    "{zip}: {} と {}",
                    parts[i]["name"],
                    parts[j]["name"]
                );
            }
        }
    }
}

/// ほかのアイテムは、パーカーの欄を送られても変わらない。
#[test]
fn other_garments_ignore_the_new_hoodie_fields() {
    for id in [
        "tee",
        "jacket",
        "vest",
        "bodice_sleeve",
        "dress",
        "pants",
        "tight",
    ] {
        let base = draft_with(id, json!({}));
        let d = draft_with(
            id,
            json!({"front_zip": 1.0, "hood_gusset": 80.0, "hood_cord": 1.0, "hem_rib": 80.0,
                "cuff_rib": 80.0, "hem_ratio": 0.7, "cuff_ratio": 0.7}),
        );
        assert_eq!(d, base, "{id}");
    }
    // T シャツのフードと前のポケットは今までどおり（T-12・B-24）
    let d = draft_with("tee", json!({"hood": 1.0, "raglan": 1.0, "kangaroo": 1.0}));
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["FrontTee", "BackTee", "TeeSleeve", "Hood", "KangarooPocket"]
    );
}

/// 落とした肩（仮の決め H-17〜H-19・T-14〜T-18）: 0 は欄を送らないときと同じ。完成形「ビッグシルエットのパーカー」の値
/// （ゆとり 28 cm・肩 6 cm、子どもは 20 cm・2 cm・袖ぐりを下げる量 0）は、どの号でも注意なしに作れ、パーツの裁ち線が重ならない。
#[test]
fn drop_shoulder_zero_is_identical_and_big_silhouette_drafts_on_every_size() {
    for id in ["hoodie", "tee"] {
        assert_eq!(
            draft_with(id, json!({"shoulder_drop": 0.0})),
            draft_ok(id),
            "{id}"
        );
    }
    let g = hoodie_meta();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let big = if kid {
            json!({"bust_ease": 200.0, "shoulder_drop": 20.0, "armhole_drop": 0.0})
        } else {
            json!({"bust_ease": 280.0, "shoulder_drop": 60.0})
        };
        for zip in [0.0, 1.0] {
            let mut extra = big.clone();
            extra["front_zip"] = json!(zip);
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "hoodie", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{}",
                row["name"]
            );
            let mut flat = v.clone();
            flat["shoulder_drop"] = json!(0.0);
            let d0 = call_json(json!({"op": "draft", "garment": "hoodie", "values": flat}));
            let f = |d: &Value, k: &str| d["fit"][k].as_f64().unwrap();
            // 袖山は低くなり、衿ぐり・裾は変わらない
            assert!(
                f(&d, "cap_height") < f(&d0, "cap_height") - 15.0,
                "{}",
                row["name"]
            );
            assert_eq!(d["fit"]["neckline"], d0["fit"]["neckline"]);
            assert_eq!(d["fit"]["hem_around"], d0["fit"]["hem_around"]);
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        parts[i]["name"],
                        parts[j]["name"]
                    );
                }
            }
        }
    }
}

/// 落とした肩は、袖なし・ラグラン袖と一緒には使えない（T-17）。範囲の外と身幅が足りないときは欄の名前つきで断る。
#[test]
fn drop_shoulder_refuses_combinations_with_reasons() {
    for (id, v, word) in [
        (
            "tee",
            json!({"shoulder_drop": 30.0, "bust_ease": 150.0, "tank": 1.0}),
            "袖なし",
        ),
        (
            "tee",
            json!({"shoulder_drop": 30.0, "bust_ease": 150.0, "raglan": 1.0}),
            "ラグラン袖",
        ),
        ("tee", json!({"shoulder_drop": 30.0}), "身幅"),
        ("tee", json!({"shoulder_drop": 120.0}), "0〜10 cm"),
        ("hoodie", json!({"shoulder_drop": 80.0}), "身幅"),
        ("hoodie", json!({"shoulder_drop": -1.0}), "0〜10 cm"),
        ("hoodie", json!({"shoulder_drop": "x"}), ""),
    ] {
        let r = call_json(json!({"op": "draft", "garment": id, "values": v}));
        assert_eq!(r["ok"], false, "{id} {v}: {r}");
        assert_eq!(r["field"], "shoulder_drop", "{id} {v}: {r}");
        assert!(
            r["reason"].as_str().unwrap().contains(word),
            "{id} {v}: {r}"
        );
    }
    // 袖なし・ラグラン袖でも、0 なら今までどおり
    for extra in [json!({"tank": 1.0}), json!({"raglan": 1.0})] {
        let r = call_json(json!({"op": "draft", "garment": "tee", "values": extra}));
        assert_eq!(r["ok"], true, "{extra}: {r}");
    }
    // T シャツ: 肩を落とすときだけ、ゆとりを 30 cm まで入れられる（T-18）
    let r = call_json(
        json!({"op": "draft", "garment": "tee", "values": {"shoulder_drop": 60.0, "bust_ease": 280.0}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let r = call_json(json!({"op": "draft", "garment": "tee", "values": {"bust_ease": 280.0}}));
    assert_eq!(r["field"], "bust_ease", "{r}");
}

/// 婦人・紳士のパーカーの号（217）: 身頃の裾（丈 − 裾のリブ）は腰の線（ウエストの 20 cm 下）の 1 cm 上。
/// 丈かリブを 5 mm 変えても脇線の組み立て（線の数と点の数）が変わらない。紳士の 26 cm は裾が腰の線ちょうどだった
#[test]
fn adult_hoodie_rows_keep_the_body_hem_clear_of_the_hip_line() {
    let g = hoodie_meta();
    let shape = |v: &Value| -> Vec<usize> {
        let d = call_json(json!({"op": "draft", "garment": "hoodie", "values": v}));
        assert_eq!(d["ok"], true, "{d}");
        d["pieces"][0]["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["pts"].as_array().unwrap().len())
            .collect()
    };
    for row in g["sizes"].as_array().unwrap() {
        if row["table"] == "k" {
            continue;
        }
        let v = coat_row_values(&g, row, &json!({}));
        let (below, rib) = (
            v["below_waist"].as_f64().unwrap(),
            v["hem_rib"].as_f64().unwrap(),
        );
        assert_eq!(below - rib, 190.0, "{}", row["name"]);
        let base = shape(&v);
        for (k, x) in [
            ("below_waist", below + 5.0),
            ("below_waist", below - 5.0),
            ("hem_rib", rib - 5.0),
            ("hem_rib", rib + 5.0),
        ] {
            let mut w = v.clone();
            w[k] = json!(x);
            assert_eq!(shape(&w), base, "{} {k}={x}", row["name"]);
        }
    }
}

/// 箱ポケットの口布の地の目線（W-18）: どの号のベストでも 2 cm 以上で、出来上がり線の中。
/// 大人の号（高さの 1.2 倍 = 2.4 cm）は変わらない。子どもの 100〜120 は 1.7〜1.9 cm だった
#[test]
fn vest_welt_grain_line_is_at_least_two_centimetres_in_every_size() {
    let m = call_json(json!({"op": "meta"}));
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "vest")
        .unwrap()
        .clone();
    let mut kids = 0;
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({"vest_welt": 1.0}));
        let d = call_json(json!({"op": "draft", "garment": "vest", "values": v}));
        assert_eq!(d["ok"], true, "{d}");
        let grain = piece_pts(&d, "VestWelt", "Grain");
        let ring = piece_pts(&d, "VestWelt", "Stitch");
        assert_eq!(grain.len(), 2, "{}", row["name"]);
        let len = grain[1].1 - grain[0].1;
        assert!((grain[0].0 - grain[1].0).abs() < 1e-9);
        if row["table"] == "k" {
            kids += 1;
            assert!(len >= 20.0 - 1e-9, "{}: {len}", row["name"]);
        } else {
            assert!((len - 24.0).abs() < 1e-9, "{}: {len}", row["name"]);
        }
        // 出来上がり線（6 角形）の中: 地の目線の x での下の辺と上の辺の間に、1.5 mm 以上の余裕
        let x = grain[0].0;
        let at = |p: (f64, f64), q: (f64, f64)| p.1 + (q.1 - p.1) * (x - p.0) / (q.0 - p.0);
        let (lo, hi) = (at(ring[0], ring[1]), at(ring[4], ring[3]));
        assert!(
            grain[0].1 >= lo + 1.5 && grain[1].1 <= hi - 1.5,
            "{}: {grain:?} in {lo}..{hi}",
            row["name"]
        );
    }
    assert_eq!(kids, 6);
    // 子どもの 100（倍率 0.7）: 高さの 1.2 倍では 1.68 cm。まん中はそのままに 2 cm
    let kid = g["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "100")
        .unwrap();
    let v = coat_row_values(&g, kid, &json!({"vest_welt": 1.0}));
    let d = call_json(json!({"op": "draft", "garment": "vest", "values": v}));
    let grain = piece_pts(&d, "VestWelt", "Grain");
    assert!((grain[1].1 - grain[0].1 - 20.0).abs() < 1e-9, "{grain:?}");
}

fn jogger_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "jogger")
        .unwrap()
        .clone()
}

/// 欄（G-01）: パンツの採寸（ウエストのゆとり・裾の折り代はなし）と、リブ・ウエストベルト・ひも・脇ポケット。
#[test]
fn jogger_meta_lists_only_the_fields_a_jogger_uses() {
    let g = jogger_meta();
    assert_eq!(g["ja"], "ジョガーパンツ（ニット）");
    let names: Vec<&str> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "waist",
            "hip",
            "hip_depth",
            "crotch_depth",
            "length",
            "hem_width",
            "hip_ease",
            "crotch_ease",
            "seam_allowance",
            "belt_width",
            "no_rib",
            "hem_rib",
            "leg_ratio",
            "waist_rib",
            "waist_cord",
            "side_pocket",
            "seam_pocket",
            "back_pocket",
        ]
    );
    let f = |n: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == n)
            .unwrap()
            .clone()
    };
    // 既定（G-02・G-03・G-05・G-07・G-08）
    for (n, d, unit) in [
        ("hip_ease", 40.0, "mm"),
        ("crotch_ease", 15.0, "mm"),
        ("length", 920.0, "mm"),
        ("hem_width", 300.0, "mm"),
        ("belt_width", 40.0, "mm"),
        ("hem_rib", 60.0, "mm"),
        ("leg_ratio", 0.8, "ratio"),
        ("no_rib", 0.0, "flag"),
        ("waist_rib", 0.0, "flag"),
        ("waist_cord", 0.0, "flag"),
        ("seam_pocket", 0.0, "flag"),
    ] {
        assert_eq!(f(n)["default"], json!(d), "{n}");
        assert_eq!(f(n)["unit"], unit, "{n}");
    }
    // 号の表（G-10・G-11）: 婦人 6・紳士 5・子ども 6
    let rows = g["sizes"].as_array().unwrap();
    assert_eq!(rows.len(), 17);
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwmmmmmkkkkkk");
    let row = |n: &str| rows.iter().find(|r| r["name"] == n).unwrap()["values"].clone();
    assert_eq!(row("9"), json!({"waist": 640.0, "hip": 910.0}));
    assert_eq!(
        row("M"),
        json!({"waist": 760.0, "hip": 920.0, "hip_depth": 205.0, "crotch_depth": 295.0,
            "hip_ease": 60.0, "length": 970.0, "hem_width": 340.0})
    );
    assert_eq!(
        row("100"),
        json!({"waist": 480.0, "hip": 560.0, "hip_depth": 120.0, "crotch_depth": 180.0,
            "hip_ease": 60.0, "length": 540.0, "hem_width": 200.0, "hem_rib": 40.0,
            "belt_width": 30.0})
    );
    assert_eq!(row("150")["hem_width"], 295.0);
    assert_eq!(row("150")["length"], 890.0);
}

/// どの号でも、既定・リブのベルト・ひも・脇ポケット・リブの比 で作れ、パーツが重ならず、線が交わらず、用尺が出る。
#[test]
fn jogger_drafts_every_size_without_warnings_or_overlaps() {
    let g = jogger_meta();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        for extra in [
            json!({}),
            json!({"waist_rib": 1.0}),
            json!({"seam_pocket": 1.0}),
            json!({"waist_cord": 1.0, "seam_pocket": 1.0}),
            json!({"waist_cord": 1.0, "waist_rib": 1.0, "leg_ratio": 1.0, "hem_rib": 30.0}),
            json!({"hem_rib": 100.0, "leg_ratio": 0.9, "belt_width": 50.0}),
            json!({"side_pocket": 1.0, "back_pocket": 1.0}),
            json!({"seam_pocket": 1.0, "back_pocket": 1.0, "waist_rib": 1.0, "waist_cord": 1.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "jogger", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            let on = |k: &str| v[k].as_f64().unwrap() >= 0.5;
            let cord = on("waist_cord");
            let warns = d["warnings"].as_array().unwrap();
            // 子どもの号でひもを入れると、付けずに注意を出す（G-09）。ほかは注意なし
            if cord && kid {
                assert_eq!(warns.len(), 1, "{}: {}", row["name"], d["warnings"]);
                assert_eq!(warns[0]["field"], "waist_cord");
                assert!(warns[0]["reason"].as_str().unwrap().contains("JIS L 4129"));
            } else {
                assert_eq!(warns.len(), 0, "{} {extra}: {}", row["name"], d["warnings"]);
            }
            let eyelet = d["pieces"].as_array().unwrap().iter().any(|p| {
                p["labels"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["en"] == "EYELET")
            });
            assert_eq!(eyelet, cord && !kid, "{} {extra}", row["name"]);
            assert_eq!(d["fit"]["cord_length"].is_number(), cord && !kid);
            // リブの長さ（G-05）とウエストベルトの長さ（G-07）
            let fit = |k: &str| d["fit"][k].as_f64().unwrap();
            let (hw, lr) = (
                v["hem_width"].as_f64().unwrap(),
                v["leg_ratio"].as_f64().unwrap(),
            );
            assert_eq!(fit("ankle_rib_length"), (hw * lr).round());
            // 前 + 後ろ（G-14）。それぞれ丸めるので、開き（× 0.8）と 1 mm まで違う
            let k = if on("waist_rib") { 0.8 } else { 1.0 };
            assert!(
                (fit("waistband_length") - fit("waist_opening") * k).abs() <= 1.0,
                "{}",
                row["name"]
            );
            assert_eq!(
                fit("waistband_length"),
                fit("waistband_front") + fit("waistband_back")
            );
            assert!(fit("waist_opening") >= v["hip"].as_f64().unwrap() + 10.0);
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let mut want = vec![
                "FrontPants",
                "BackPants",
                "JoggerWaistFront",
                "JoggerWaistBack",
                "AnkleRib",
            ];
            if on("side_pocket") {
                want.extend(["PocketBag", "SidePocketFacing"]);
            }
            if on("back_pocket") {
                want.push("BackPocket");
            }
            if on("seam_pocket") {
                want.push("SeamPocketBag");
            }
            assert_eq!(names, want, "{} {extra}", row["name"]);
            // 枚数（G-05・G-07）: 芯はなし
            for p in parts {
                let (n, mirror) = (
                    p["cutn"][0].as_u64().unwrap(),
                    p["cutn"][1].as_bool().unwrap(),
                );
                let w = match p["name"].as_str().unwrap() {
                    "FrontPants" | "BackPants" | "SidePocketFacing" => (2, true),
                    "SeamPocketBag" | "PocketBag" => (4, true),
                    "AnkleRib" | "BackPocket" => (2, false),
                    _ => (1, false),
                };
                assert_eq!((n, mirror), w, "{} {}", row["name"], p["name"]);
                assert!(p["fusn"].is_null(), "{}", p["name"]);
                for role in ["stitch", "cut"] {
                    let c = pts(&p[role]);
                    assert!(
                        !pattern_core::geom::self_intersects(&c),
                        "{} {extra}: {} の {role} が交わる",
                        row["name"],
                        p["name"]
                    );
                }
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            let m = call_json(
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0,
                    "one_way": true, "folded": false}),
            );
            assert_eq!(m["ok"], true, "{} {extra}: {m}", row["name"]);
            // ウエストベルトを脇ではいだので、二つ折りの 150 cm 幅にも、広げた 110 cm 幅にも入る（G-14。紳士 XXL も）
            for (width, folded) in [(1500.0, true), (1100.0, false)] {
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": false, "folded": folded}),
                );
                assert_eq!(m["ok"], true, "{} {extra} {width}: {m}", row["name"]);
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 裾のリブなし（G-18〜G-22）: どの号でも、完成形「スウェットパンツ」「スウェットのショートパンツ」の値で注意なしに作れ、
/// 裾のリブはなく、パーツが重ならず、線が交わらず、用尺が出る。既定（no_rib = 0）を送っても送らなくても同じ。
#[test]
fn jogger_without_rib_drafts_every_size_as_sweatpants_and_shorts() {
    let g = jogger_meta();
    assert_eq!(
        draft_with("jogger", json!({"no_rib": 0.0})),
        draft_ok("jogger")
    );
    let r5 = |x: f64| (x / 5.0).round() * 5.0;
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let rv = |k: &str| row["values"][k].as_f64().unwrap();
        // app.js の STYLE_PRESETS・KID_STYLE と同じ値（G-22）
        let (long_hem, short_len, short_hem) = if kid {
            (
                r5(0.48 * rv("hip")),
                (0.45 * (rv("length") + 20.0)).round(),
                r5(0.7 * rv("hip")),
            )
        } else {
            (400.0, 450.0, 600.0)
        };
        for extra in [
            json!({"no_rib": 1.0, "hem_width": long_hem, "seam_pocket": 1.0}),
            json!({"no_rib": 1.0, "hem_width": short_hem, "length": short_len, "seam_pocket": 1.0}),
            json!({"no_rib": 1.0, "hem_width": long_hem, "side_pocket": 1.0, "back_pocket": 1.0,
                "waist_rib": 1.0}),
            json!({"no_rib": 1.0, "hem_width": short_hem, "length": short_len, "side_pocket": 1.0,
                "back_pocket": 1.0, "hem_rib": 0.0, "leg_ratio": 9.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "jogger", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{} {extra}: {}",
                row["name"],
                d["warnings"]
            );
            assert!(d["fit"]["ankle_rib_length"].is_null());
            let hw = v["hem_width"].as_f64().unwrap();
            assert_eq!(d["fit"]["knee_around"], json!(hw + 40.0));
            let on = |k: &str| v[k].as_f64().unwrap() >= 0.5;
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let mut want = vec![
                "FrontPants",
                "BackPants",
                "JoggerWaistFront",
                "JoggerWaistBack",
            ];
            if on("side_pocket") {
                want.extend(["PocketBag", "SidePocketFacing"]);
            }
            if on("back_pocket") {
                want.push("BackPocket");
            }
            if on("seam_pocket") {
                want.push("SeamPocketBag");
            }
            assert_eq!(names, want, "{} {extra}", row["name"]);
            for p in parts {
                for role in ["stitch", "cut"] {
                    assert!(
                        !pattern_core::geom::self_intersects(&pts(&p[role])),
                        "{} {extra}: {} の {role} が交わる",
                        row["name"],
                        p["name"]
                    );
                }
            }
            // 脚: 仕上がりの裾は y = 0、裁ち線は折り代 3 cm 下（G-18）。脇の上端は丈 + 1 cm 以上
            for (i, p) in parts.iter().take(2).enumerate() {
                let (st, cut) = (bbox(&pts(&p["stitch"])), bbox(&pts(&p["cut"])));
                assert!(st[1].abs() < 1e-6, "{}", row["name"]);
                assert!((cut[1] + 30.0).abs() < 1e-6, "{}: {}", row["name"], cut[1]);
                if !(i == 0 && on("side_pocket")) {
                    assert!(st[3] >= v["length"].as_f64().unwrap() + 10.0 - 1e-6);
                }
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            for (width, folded, one_way) in [
                (1500.0, false, true),
                (1500.0, true, false),
                (1100.0, false, false),
            ] {
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": one_way, "folded": folded}),
                );
                assert_eq!(m["ok"], true, "{} {extra} {width}: {m}", row["name"]);
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
    // リブありの決まりは変わらない: 裾 60 cm・股下 5 cm は裾のリブなしのときだけ
    let r = call_json(json!({"op": "draft", "garment": "jogger",
        "values": {"hem_width": 600.0, "length": 450.0}}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["field"], "hem_width");
}

/// 仕上がり（G-03〜G-05）: 婦人 9 号で、脇の線はパンツ丈 − リブの高さまで、裾はリブを付ける一周、膝は腰まわりの 0.45。
/// 裾は折り代なし（裁ち線は裾の線から縫い代だけ下）。
#[test]
fn jogger_legs_follow_the_finished_lengths() {
    let d = draft_ok("jogger");
    let r = render_of(&d);
    let part = |n: &str| {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .unwrap()
            .clone()
    };
    let mut hem = 0.0;
    for n in ["FrontPants", "BackPants"] {
        let st = pts(&part(n)["stitch"]);
        let b = bbox(&st);
        assert!(b[1].abs() < 1e-6, "{n}: 裾は y = 0");
        // ウエストの脇は 丈 − リブ + 1 cm（後ろ中心はさらに上）
        assert!(b[3] >= 920.0 - 60.0 + 10.0 - 1e-6, "{n}");
        let on_hem: Vec<f64> = st
            .iter()
            .filter(|q| q.1.abs() < 1e-6)
            .map(|q| q.0)
            .collect();
        hem += on_hem.iter().cloned().fold(f64::MIN, f64::max)
            - on_hem.iter().cloned().fold(f64::MAX, f64::min);
        let cb = bbox(&pts(&part(n)["cut"]));
        assert!(
            (cb[1] + 10.0).abs() < 0.5,
            "{n}: 裁ち線の下は縫い代だけ {}",
            cb[1]
        );
    }
    assert!((hem - 300.0).abs() < 1e-6, "{hem}");
    assert_eq!(d["fit"]["knee_around"], json!(0.45 * 950.0));
    assert_eq!(d["fit"]["ankle_rib_length"], 240.0);
    assert_eq!(d["fit"]["elastic_length"], 576.0);
    // リブの幅は 2 倍（二つ折り）
    let rb = bbox(&pts(&part("AnkleRib")["stitch"]));
    assert!((rb[2] - rb[0] - 240.0).abs() < 1e-6 && (rb[3] - rb[1] - 120.0).abs() < 1e-6);
    // ウエストベルトは前・後ろの 2 枚（G-14）: 幅は 2 倍、長さは fit の値
    for (n, k) in [
        ("JoggerWaistFront", "waistband_front"),
        ("JoggerWaistBack", "waistband_back"),
    ] {
        let wb = bbox(&pts(&part(n)["stitch"]));
        assert!((wb[3] - wb[1] - 80.0).abs() < 1e-6);
        assert!((wb[2] - wb[0] - d["fit"][k].as_f64().unwrap()).abs() < 1e-6);
        assert_eq!(cut_line_en(n), "CUT 1");
    }
    assert_eq!(d["fit"]["waistband_front"], 475.0);
    assert_eq!(d["fit"]["waistband_back"], 465.0);
    // 丈とリブを変えても、脚は 丈 − リブ
    let d2 = draft_with("jogger", json!({"hem_rib": 80.0, "length": 900.0}));
    let top = |d: &Value| bbox(&piece_pts(d, "FrontPants", "Stitch"))[3];
    assert!((top(&d) - top(&d2) - 40.0).abs() < 1e-6);
    assert_eq!(cut_line_en("AnkleRib"), "CUT 2");
}

/// ジョガーパンツにない欄（ウエストのゆとり・裾の折り代・パンツの形の欄）は送られても読まない。
#[test]
fn jogger_ignores_fields_it_does_not_have() {
    let base = draft_ok("jogger");
    let d = draft_with(
        "jogger",
        json!({"waist_ease": 99.0, "hem_allowance": 55.0, "elastic_waist": 0.0, "front_fly": 1.0,
            "back_yoke": 80.0, "turn_up": 40.0, "hem_elastic": 1.0, "pocket_flap": 1.0,
            "pocket_round": 1.0, "pocket_width": 130.0, "front_tuck": 25.0, "belt_loops": 1.0,
            "knee_lining": 1.0, "hem_slit": 80.0, "hem_ratio": 0.5, "cuff_rib": 90.0}),
    );
    assert_eq!(d, base);
    // 後ろポケットを付けても、フラップ・丸い底の欄は読まない（G-15）
    let bp = draft_with("jogger", json!({"back_pocket": 1.0}));
    let d = draft_with(
        "jogger",
        json!({"back_pocket": 1.0, "pocket_flap": 1.0, "pocket_round": 1.0}),
    );
    assert_eq!(d, bp);
}

#[test]
fn jogger_rejects_values_it_cannot_draft() {
    for (v, field, text) in [
        (json!({"hem_rib": 120.0}), "hem_rib", "3〜10 cm"),
        (json!({"leg_ratio": 1.2}), "leg_ratio", "0.5〜1.0"),
        (json!({"hem_width": 150.0}), "hem_width", "20〜50 cm"),
        (json!({"hem_width": 600.0}), "hem_width", "20〜50 cm"),
        (json!({"length": 400.0}), "length", "43.5 cm 以上"),
        (json!({"hip_ease": 5.0}), "hip_ease", "はけません"),
        (json!({"hip_ease": 300.0}), "hip_ease", "20 cm 以下"),
        (json!({"waist_cord": 2.0}), "waist_cord", "0 か 1"),
        (json!({"waist_rib": "x"}), "waist_rib", ""),
        (
            json!({"belt_width": 5.0}),
            "belt_width",
            "ウエストベルトの幅は 1〜10 cm",
        ),
        (json!({"seam_allowance": 25.0}), "seam_allowance", ""),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "jogger", "values": v}));
        assert_eq!(r["ok"], false, "{v}: {r}");
        assert_eq!(r["field"], field, "{v}: {r}");
        assert!(r["reason"].as_str().unwrap().contains(text), "{v}: {r}");
    }
}

/// 注意（G-06）: リブが短くてかかとが通りにくいとき。裾が膝まわりに近いとき。
#[test]
fn jogger_warns_about_a_tight_rib_and_a_wide_hem() {
    let d = draft_with("jogger", json!({"hem_width": 300.0, "leg_ratio": 0.6}));
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0]["field"], "leg_ratio");
    assert!(w[0]["reason"].as_str().unwrap().contains("かかと"));
    let d = draft_with("jogger", json!({"hem_width": 420.0}));
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0]["field"], "hem_width");
}

/// ひも（G-08・G-09）: 大人はウエストベルトの前中心の左右に穴の印 2 つ、ひもの長さ = ウエスト + 50 cm。
/// 子どもの大きさ（ヒップ 83 cm 未満か股上 25.5 cm 未満）は印を付けない。
#[test]
fn jogger_cord_marks_are_for_adult_sizes_only() {
    let eyelets = |d: &Value| {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p["labels"].as_array().unwrap().clone())
            .filter(|l| l["en"] == "EYELET")
            .count()
    };
    let base = draft_ok("jogger");
    assert_eq!(eyelets(&base), 0);
    let d = draft_with("jogger", json!({"waist_cord": 1.0}));
    assert_eq!(eyelets(&d), 1);
    assert_eq!(d["fit"]["cord_length"], 1140.0);
    assert_eq!(
        marks(&d, "JoggerWaistFront") - marks(&base, "JoggerWaistFront"),
        4,
        "穴の印は十字 2 つ"
    );
    assert_eq!(
        marks(&d, "JoggerWaistBack"),
        marks(&base, "JoggerWaistBack")
    );
    // 小柄な大人（G-17）: ヒップか股上の片方だけが子どもの表の内なら、ひもを付けられる
    for v in [
        json!({"waist_cord": 1.0, "hip": 820.0, "hip_ease": 60.0}),
        json!({"waist_cord": 1.0, "crotch_depth": 250.0}),
        json!({"waist_cord": 1.0, "hip": 780.0, "hip_ease": 60.0, "waist": 560.0}),
    ] {
        let d = draft_with("jogger", v.clone());
        assert_eq!(eyelets(&d), 1, "{v}");
        assert!(d["fit"]["cord_length"].is_number());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{v}: {d}");
    }
    for v in [
        json!({"waist_cord": 1.0, "hip": 820.0, "hip_ease": 60.0, "crotch_depth": 250.0}),
        json!({"waist_cord": 1.0, "hip": 770.0, "hip_ease": 60.0, "waist": 560.0}),
    ] {
        let d = draft_with("jogger", v);
        assert_eq!(eyelets(&d), 0);
        assert!(d["fit"]["cord_length"].is_null());
        assert_eq!(d["warnings"][0]["field"], "waist_cord");
    }
}

/// 脇ポケット（G-12）: 前後の脇に口の合印 2 本ずつ、袋布 4 枚。
#[test]
fn jogger_seam_pocket_reuses_the_pants_marks_and_bag() {
    let base = draft_ok("jogger");
    let d = draft_with("jogger", json!({"seam_pocket": 1.0}));
    for n in ["FrontPants", "BackPants"] {
        assert_eq!(marks(&d, n) - marks(&base, n), 2, "{n}");
    }
    assert_eq!(cut_line_en("SeamPocketBag"), "CUT 4 (2 PAIRS)");
    assert!(
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "SeamPocketBag")
    );
}

/// 斜めの口の脇ポケット（G-15）: パンツと同じ作り。前パンツの脇の上を口で切り、袋布 4 枚と向こう布 2 枚。
/// 縫い目の脇ポケットとは同時に使えない。子どもの号は口と袋布がヒップに合わせて小さい（B-32）。
#[test]
fn jogger_side_pocket_reuses_the_pants_pocket() {
    let base = draft_ok("jogger");
    let d = draft_with("jogger", json!({"side_pocket": 1.0}));
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "FrontPants",
            "BackPants",
            "JoggerWaistFront",
            "JoggerWaistBack",
            "AnkleRib",
            "PocketBag",
            "SidePocketFacing"
        ]
    );
    // 前パンツ: 口の線が 1 本ふえ（出来上がり線・縫い代の元線とも）、後ろとベルト・リブは変わらない
    let count = |d: &Value, role: &str| {
        d["pieces"][0]["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["role"] == role)
            .count()
    };
    for role in ["Stitch", "AllowanceBase"] {
        assert_eq!(count(&d, role), count(&base, role) + 1, "{role}");
    }
    for i in 1..5 {
        assert_eq!(d["pieces"][i], base["pieces"][i], "{i}");
    }
    // 口は脇を 17 cm、ウエストを 4 cm 切るまっすぐな線（裾の線ではない 2 点の出来上がり線）
    let mouth: Vec<f64> = d["pieces"][0]["paths"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["role"] == "Stitch" && p["pts"].as_array().unwrap().len() == 2)
        .map(|p| pts(&p["pts"]))
        .filter(|q| q[0].1 > 100.0 && q[1].1 > 100.0)
        .map(|q| (q[1].0 - q[0].0).hypot(q[1].1 - q[0].1))
        .collect();
    assert_eq!(mouth.len(), 1);
    assert!(mouth[0] > 160.0 && mouth[0] < 185.0, "{}", mouth[0]);
    // 裁ち線は交わらず、縫い代は裾も 1 cm のまま
    let r = render_of(&d);
    for p in r["parts"].as_array().unwrap() {
        for role in ["stitch", "cut"] {
            assert!(
                !pattern_core::geom::self_intersects(&pts(&p[role])),
                "{} {role}",
                p["name"]
            );
        }
    }
    let cb = bbox(&pts(&r["parts"][0]["cut"]));
    assert!((cb[1] + 10.0).abs() < 0.5, "{}", cb[1]);
    // 前のベルトの長さは変わらない（向こう布がウエストの脇を埋める）
    assert_eq!(d["fit"]["waistband_front"], base["fit"]["waistband_front"]);
    // 縫い目の脇ポケットと同時には使えない（パンツと同じ断り）
    let r = call_json(
        json!({"op": "draft", "garment": "jogger", "values": {"side_pocket": 1.0, "seam_pocket": 1.0}}),
    );
    assert_eq!(r["ok"], false);
    assert_eq!(r["field"], "seam_pocket");
    let p = call_json(
        json!({"op": "draft", "garment": "pants", "values": {"side_pocket": 1.0, "seam_pocket": 1.0}}),
    );
    assert_eq!(r["reason"], p["reason"]);
    // 子どもの号: 袋布が小さい
    let g = jogger_meta();
    let area = |name: &str| {
        let row = g["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap();
        let v = coat_row_values(&g, row, &json!({"side_pocket": 1.0}));
        let d = draft_with("jogger", v);
        let b = bbox(&piece_pts(&d, "PocketBag", "Stitch"));
        (b[2] - b[0]) * (b[3] - b[1])
    };
    assert!(
        area("100") < 0.6 * area("9"),
        "{} {}",
        area("100"),
        area("9")
    );
    assert!(area("130") < area("9"));
}

/// 後ろポケット（G-15）: パンツと同じパッチポケット（13 × 14 cm、2 枚）と後ろパンツの付け位置の印。
/// 子どもの号は小さく（B-27）。脇ポケットのどちらとも一緒に使える。
#[test]
fn jogger_back_pocket_reuses_the_pants_patch_pocket() {
    let base = draft_ok("jogger");
    let d = draft_with("jogger", json!({"back_pocket": 1.0}));
    assert_eq!(d["pieces"].as_array().unwrap().len(), 6);
    assert_eq!(d["pieces"][5]["name"], "BackPocket");
    assert_eq!(d["warnings"].as_array().unwrap().len(), 0);
    // 付け位置の印は後ろパンツだけ
    let n = |d: &Value, i: usize| d["pieces"][i]["paths"].as_array().unwrap().len();
    assert!(n(&d, 1) > n(&base, 1));
    assert_eq!(d["pieces"][0], base["pieces"][0]);
    let size = |d: &Value| {
        let b = bbox(&piece_pts(d, "BackPocket", "Stitch"));
        (b[2] - b[0], b[3] - b[1])
    };
    // パンツの後ろポケットと同じ大きさ
    let p = draft_with("pants", json!({"back_pocket": 1.0}));
    assert_eq!(size(&d), size(&p));
    assert!((size(&d).0 - 130.0).abs() < 1e-6);
    let g = jogger_meta();
    let row = g["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "100")
        .unwrap();
    let k = draft_with(
        "jogger",
        coat_row_values(&g, row, &json!({"back_pocket": 1.0})),
    );
    assert!((size(&k).0 - 85.0).abs() < 1e-6, "{:?}", size(&k));
    assert_eq!(k["warnings"].as_array().unwrap().len(), 0, "{k}");
    for extra in [
        json!({"back_pocket": 1.0, "side_pocket": 1.0}),
        json!({"back_pocket": 1.0, "seam_pocket": 1.0}),
    ] {
        let d = draft_with("jogger", extra.clone());
        let names: Vec<&str> = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"BackPocket"), "{extra}");
    }
}

/// ほかのアイテムは、ジョガーパンツの欄を送られても変わらない。
#[test]
fn other_garments_ignore_the_new_jogger_fields() {
    for id in ["pants", "tee", "hoodie", "tight", "gather", "jacket"] {
        let base = draft_with(id, json!({}));
        let d = draft_with(
            id,
            json!({"leg_ratio": 0.6, "waist_rib": 1.0, "waist_cord": 1.0}),
        );
        assert_eq!(d, base, "{id}");
    }
}

fn cardigan_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "cardigan")
        .unwrap()
        .clone()
}

/// 欄（D-01）: T シャツの採寸と、カーディガンの形。T シャツのラグラン袖（raglan）・フード・衿ぐりのリブ・折り代の欄はない
/// （ラグラン袖は cardigan_raglan、D-21）。
#[test]
fn cardigan_meta_lists_only_the_fields_a_cardigan_uses() {
    let g = cardigan_meta();
    assert_eq!(g["ja"], "カーディガン（ニット）");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "back_length",
            "shoulder_width",
            "neck",
            "bust_ease",
            "hip_ease",
            "seam_allowance",
            "below_waist",
            "cardigan_raglan",
            "v_neck",
            "v_depth",
            "neck_drop",
            "neck_widen",
            "armhole_drop",
            "shoulder_drop",
            "sleeve_length",
            "cuff_width",
            "band_width",
            "band_ratio",
            "band_buttons",
            "hem_rib",
            "hem_ratio",
            "cuff_rib",
            "cuff_ratio",
            "cardigan_pocket",
        ]
    );
    let of = |n: &str| f.iter().find(|x| x["name"] == n).unwrap();
    for (n, unit, def) in [
        ("v_neck", "flag", 1.0),
        ("cardigan_pocket", "flag", 0.0),
        ("band_ratio", "ratio", 0.85),
        ("hem_ratio", "ratio", 0.9),
        ("band_buttons", "pieces", 5.0),
        ("band_width", "mm", 30.0),
        ("v_depth", "mm", 220.0),
        ("bust_ease", "mm", 100.0),
        ("below_waist", "mm", 220.0),
        ("sleeve_length", "mm", 580.0),
    ] {
        assert_eq!(of(n)["unit"], unit, "{n}");
        assert_eq!(of(n)["default"], def, "{n}");
    }
    // 号: 婦人 6・紳士 5・子ども 6。紳士と子どもは V あき止まり = 背丈 × 0.58（5 mm 単位）、子どもは前立て 2.5 cm・リブ 4 cm
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwmmmmmkkkkkk");
    for r in rows {
        let v = &r["values"];
        match r["table"].as_str().unwrap() {
            "w" => assert!(v.get("v_depth").is_none() && v.get("band_width").is_none()),
            t => {
                let bl = v["back_length"].as_f64().unwrap();
                assert_eq!(v["v_depth"], ((0.58 * bl) / 5.0).round() * 5.0);
                assert_eq!(v.get("band_width").is_some(), t == "k");
                assert_eq!(v["bust_ease"], if t == "k" { 100.0 } else { 140.0 });
                if t == "k" {
                    assert_eq!(v["hem_rib"], 40.0);
                    assert_eq!(v["cuff_rib"], 40.0);
                    assert_eq!(v["band_width"], 25.0);
                    assert_eq!(v["neck_widen"], 0.0);
                }
            }
        }
    }
}

/// どの号でも（D-15・D-16）、V ネック・丸首・ポケットの組み合わせが注意なしに作れ、パーツが重ならず、
/// 110 cm 幅・150 cm 幅（一方向）・二つ折りの 150 cm 幅に並ぶ（D-19: V ネックの前立てを V あき止まりではぐ前は、
/// 紳士の V ネック（前立て 78〜83 cm）が二つ折りに入らなかった）。
#[test]
fn cardigan_drafts_every_size_without_warnings_or_overlaps() {
    let g = cardigan_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"cardigan_pocket": 1.0}),
            json!({"v_neck": 0.0, "band_buttons": 7.0}),
            json!({"v_neck": 0.0, "band_buttons": 7.0, "cardigan_pocket": 1.0, "band_width": 40.0}),
            json!({"shoulder_drop": 15.0, "hem_ratio": 1.0, "cuff_ratio": 0.6, "band_ratio": 0.7}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "cardigan", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{} {extra}: {}",
                row["name"],
                d["warnings"]
            );
            let on = |k: &str| v[k].as_f64().unwrap() >= 0.5;
            let (vn, pk) = (on("v_neck"), on("cardigan_pocket"));
            let fit = &d["fit"];
            assert_eq!(fit["neck_rib_length"].is_number(), !vn);
            assert_eq!(fit["neck_band_length"].is_number(), vn);
            assert_eq!(fit["pocket_width"].is_number(), pk);
            assert_eq!(fit["band_buttons"].as_f64(), v["band_buttons"].as_f64());
            let pitch = fit["button_pitch"].as_f64().unwrap();
            assert!(
                (55.0..=115.0).contains(&pitch),
                "{} {extra} {pitch}",
                row["name"]
            );
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let mut want = vec!["FrontCardigan", "BackTee", "TeeSleeve"];
            if pk {
                want.push("CardiganPocket");
            }
            want.push("CardiganBand");
            want.push(if vn {
                "CardiganNeckBand"
            } else {
                "CardiganNeckRib"
            });
            want.extend(["HemRibBack", "HemRibFront", "CuffRib"]);
            assert_eq!(names, want, "{} {extra}", row["name"]);
            // 枚数（D-14）: 芯はなし
            for p in parts {
                let (n, mirror) = (
                    p["cutn"][0].as_u64().unwrap(),
                    p["cutn"][1].as_bool().unwrap(),
                );
                let w = match p["name"].as_str().unwrap() {
                    "FrontCardigan" | "TeeSleeve" => (2, true),
                    "CardiganBand" | "CardiganNeckBand" | "CardiganPocket" | "HemRibFront"
                    | "CuffRib" => (2, false),
                    _ => (1, false),
                };
                assert_eq!((n, mirror), w, "{} {}", row["name"], p["name"]);
                assert!(p["fusn"].is_null(), "{}", p["name"]);
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            for (width, one_way, folded) in [
                (1500.0, true, false),
                (1100.0, false, false),
                (1500.0, true, true),
            ] {
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": one_way, "folded": folded}),
                );
                assert_eq!(
                    m["ok"], true,
                    "{} {extra} {width} {folded}: {m}",
                    row["name"]
                );
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 既定（D-02〜D-08）: 婦人 9 号。身幅はボタンを掛けて バスト + 10 cm、前立て・リブの長さは比のとおり。
#[test]
fn cardigan_default_lengths_follow_the_ratios() {
    let d = draft_ok("cardigan");
    let fit = &d["fit"];
    let f = |k: &str| fit[k].as_f64().unwrap();
    assert!((f("front_edge") - 344.9).abs() < 0.1, "{fit}");
    // 前立て（裾のリブ 5 cm + 前端）と衿ぐりの帯（V の線 × 0.95 + 後ろの衿ぐりの半分 × 0.85）。はぐ前の 1 枚は 70.6 cm
    assert_eq!(f("band_length"), 395.0);
    assert_eq!(f("neck_band_length"), 311.0);
    assert_eq!(f("cuff_rib_length"), 176.0);
    assert!((f("hem_rib_length") - 0.9 * f("hem_around")).abs() <= 1.5);
    assert_eq!(fit["band_buttons"], 5);
    assert_eq!(f("button_diameter"), 15.0);
    assert!((f("button_pitch") - 90.0).abs() < 1.0);
    // 丈と袖丈はリブを含む: リブを太くすると身頃の裾が上がり、欄の丈は変わらない
    let d2 = draft_with("cardigan", json!({"hem_rib": 80.0}));
    assert!((d2["fit"]["front_edge"].as_f64().unwrap() - (f("front_edge") - 30.0)).abs() < 1e-6);
    // 前立ての幅を変えると前端が動く（幅の半分）。ボタンを掛けた身幅は変わらない
    let d3 = draft_with("cardigan", json!({"band_width": 50.0}));
    let x0 = |d: &Value| {
        d["pieces"][0]["paths"][0]["pts"][0][0]
            .as_f64()
            .or_else(|| d["pieces"][0]["paths"][0]["pts"][0]["x"].as_f64())
    };
    if let (Some(a), Some(b)) = (x0(&d), x0(&d3)) {
        assert!((a - 15.0).abs() < 1e-6 && (b - 25.0).abs() < 1e-6);
    }
    assert!((d3["fit"]["hem_around"].as_f64().unwrap() - (f("hem_around") - 20.0)).abs() < 1e-6);
}

/// カーディガンにない欄（フード・ラグラン・衿ぐりのリブ・折り代・パーカーの欄）は読まない。使わない側の衿ぐりの欄も読まない。
#[test]
fn cardigan_ignores_fields_it_does_not_have() {
    let base = draft_ok("cardigan");
    let d = draft_with(
        "cardigan",
        json!({"hood": 1.0, "raglan": 1.0, "rib_width": 40.0, "rib_ratio": 0.7, "hem": 50.0,
            "hood_height": 400.0, "hood_width": 300.0, "kangaroo": 1.0, "front_zip": 1.0,
            "hood_cord": 1.0, "tank": 1.0, "buttons": 9.0, "pocket_round": 1.0, "neck_drop": 90.0}),
    );
    assert_eq!(d, base);
    let crew = draft_with("cardigan", json!({"v_neck": 0.0}));
    assert_eq!(
        draft_with("cardigan", json!({"v_neck": 0.0, "v_depth": 5.0})),
        crew
    );
    assert_ne!(crew, base);
}

/// ほかのアイテムはカーディガンの欄を読まない。
#[test]
fn other_garments_ignore_the_new_cardigan_fields() {
    for id in [
        "tee",
        "hoodie",
        "jogger",
        "jacket",
        "vest",
        "bodice_sleeve",
        "dress",
        "pants",
        "tight",
    ] {
        let base = draft_with(id, json!({}));
        let d = draft_with(
            id,
            json!({"band_width": 50.0, "band_ratio": 0.7, "v_neck": 0.0, "v_depth": 300.0,
                "band_buttons": 9.0, "cardigan_pocket": 1.0}),
        );
        assert_eq!(d, base, "{id}");
    }
}

/// 作れない値は欄の名前つきで断る（D-09・D-10・D-13）。
#[test]
fn cardigan_rejects_values_it_cannot_draft() {
    for (v, field, word) in [
        (json!({"v_depth": 90.0}), "v_depth", "10.0〜"),
        (json!({"v_depth": 600.0}), "v_depth", "5 cm 上"),
        (json!({"band_buttons": 10.0}), "band_buttons", "個以下"),
        (json!({"band_buttons": 2.5}), "band_buttons", "整数"),
        (json!({"band_width": 60.0}), "band_width", "2〜5 cm"),
        (json!({"band_ratio": 1.2}), "band_ratio", "0.7〜1.0"),
        (json!({"bust_ease": 0.0}), "bust_ease", "2〜30 cm"),
        (json!({"below_waist": 100.0}), "below_waist", "リブ"),
        (
            json!({"below_waist": 150.0, "v_depth": 420.0, "band_buttons": 2.0, "cardigan_pocket": 1.0}),
            "cardigan_pocket",
            "ポケットが入りません",
        ),
        (
            json!({"v_neck": 0.0, "neck_drop": 130.0}),
            "neck_drop",
            "0〜12 cm",
        ),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "cardigan", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
        assert!(r["reason"].as_str().unwrap().contains(word), "{v}: {r}");
    }
}

fn salopette_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "salopette")
        .unwrap()
        .clone()
}

/// 欄（R-01）: ギャザースカートの採寸（段の 2 つはなし）に背丈、胸当て・肩ひも・後ろ当て・脇ポケット。
#[test]
fn salopette_meta_lists_its_fields_and_rows() {
    let g = salopette_meta();
    assert_eq!(g["ja"], "サロペットスカート");
    let names: Vec<&str> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "waist",
            "length",
            "back_length",
            "waist_ease",
            "gather",
            "seam_allowance",
            "hem_allowance",
            "belt_width",
            "bib_width",
            "bib_height",
            "strap_width",
            "strap_cross",
            "bib_pocket",
            "back_bib",
            "seam_pocket",
        ]
    );
    let f = |n: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == n)
            .unwrap()
            .clone()
    };
    for (n, d, unit, group) in [
        ("waist", 640.0, "mm", "body"),
        ("length", 600.0, "mm", "body"),
        ("back_length", 380.0, "mm", "body"),
        ("gather", 2.0, "ratio", "body"),
        ("belt_width", 30.0, "mm", "body"),
        ("bib_width", 230.0, "mm", "style"),
        ("bib_height", 230.0, "mm", "style"),
        ("strap_width", 30.0, "mm", "style"),
        ("strap_cross", 1.0, "flag", "style"),
        ("bib_pocket", 0.0, "flag", "style"),
        ("back_bib", 0.0, "flag", "style"),
        ("seam_pocket", 0.0, "flag", "pocket"),
    ] {
        assert_eq!(f(n)["default"], json!(d), "{n}");
        assert_eq!(f(n)["unit"], unit, "{n}");
        assert_eq!(f(n)["group"], group, "{n}");
    }
    // 号の表（R-05・R-11）: 婦人 6・子ども 6（紳士はなし）
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    let row = |n: &str| rows.iter().find(|r| r["name"] == n).unwrap()["values"].clone();
    assert_eq!(row("5"), json!({"waist": 580.0, "bib_width": 215.0}));
    assert_eq!(row("9"), json!({"waist": 640.0, "bib_width": 230.0}));
    assert_eq!(row("15"), json!({"waist": 730.0, "bib_width": 260.0}));
    assert_eq!(
        row("100"),
        json!({"waist": 480.0, "length": 300.0, "back_length": 250.0, "bib_width": 145.0,
            "bib_height": 150.0, "strap_width": 25.0})
    );
    assert_eq!(
        row("150"),
        json!({"waist": 590.0, "length": 455.0, "back_length": 350.0, "bib_width": 205.0,
            "bib_height": 210.0, "strap_width": 25.0})
    );
    // 既定は婦人 9 号の行と同じ
    assert_eq!(
        draft_ok("salopette")["pieces"],
        call_json(json!({"op": "draft", "garment": "salopette",
            "values": coat_row_values(&g, &rows[2], &json!({}))}))["pieces"]
    );
}

/// どの号でも、既定・まっすぐの肩ひも・ポケット・後ろ当て で注意なしに作れ、パーツが重ならず、線が交わらず、用尺が出る。
/// 後ろゴムの開きはヒップ + 4 cm 以上（はける。R-03）。
#[test]
fn salopette_drafts_every_size_without_warnings_or_overlaps() {
    let g = salopette_meta();
    let hip = |n: &str| -> f64 {
        WEB_SIZES
            .iter()
            .find(|r| r.0 == n)
            .map(|r| r.2)
            .or_else(|| KIDS_SIZES.iter().find(|r| r.0 == n).map(|r| r.1[2]))
            .unwrap()
    };
    let bust = |n: &str| -> f64 {
        WEB_SIZES
            .iter()
            .find(|r| r.0 == n)
            .map(|r| r.3)
            .or_else(|| KIDS_SIZES.iter().find(|r| r.0 == n).map(|r| r.1[0]))
            .unwrap()
    };
    for row in g["sizes"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        for extra in [
            json!({}),
            json!({"strap_cross": 0.0}),
            json!({"bib_pocket": 1.0, "seam_pocket": 1.0}),
            json!({"back_bib": 1.0}),
            json!({"back_bib": 1.0, "bib_pocket": 1.0, "seam_pocket": 1.0, "strap_cross": 0.0}),
            json!({"gather": 2.5, "belt_width": 40.0, "strap_width": 40.0, "hem_allowance": 50.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "salopette", "values": v}));
            assert_eq!(d["ok"], true, "{name} {extra}: {d}");
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{name} {extra}: {}",
                d["warnings"]
            );
            let on = |k: &str| v[k].as_f64().unwrap() >= 0.5;
            let num = |k: &str| v[k].as_f64().unwrap();
            let fit = |k: &str| d["fit"][k].as_f64().unwrap();
            let waist = num("waist") + num("waist_ease");
            if on("back_bib") {
                assert!(d["fit"]["waist_opening"].is_null());
                assert_eq!(fit("front_belt"), waist);
                // 左脇あき（R-19）: ベルトを開いた一周（W + あき × 2）がヒップ + 4 cm 以上
                assert!(
                    waist + 2.0 * fit("side_opening") >= hip(name) + 40.0,
                    "{name}: あき {} ヒップ {}",
                    fit("side_opening"),
                    hip(name)
                );
            } else {
                assert!(d["fit"]["side_opening"].is_null());
                assert_eq!(fit("front_belt"), waist / 2.0);
                assert_eq!(fit("back_belt"), waist * num("gather") / 2.0);
                assert_eq!(fit("waist_opening"), fit("front_belt") + fit("back_belt"));
                assert_eq!(fit("elastic_length"), (0.45 * num("waist")).round());
                // はける: 開きはヒップ + 4 cm 以上、胸囲よりも大きい
                assert!(
                    fit("waist_opening") >= hip(name) + 40.0,
                    "{name}: 開き {} ヒップ {}",
                    fit("waist_opening"),
                    hip(name)
                );
                assert!(fit("waist_opening") >= bust(name) + 40.0);
            }
            // 胸当ては胸囲の 26〜30%、背丈の 3/4 まで。肩ひもは 背丈 × 1.2 より長い
            let (bw, bh, bl) = (num("bib_width"), num("bib_height"), num("back_length"));
            assert!(bw >= 0.26 * bust(name) && bw <= 0.3 * bust(name), "{name}");
            assert!(bh <= 0.75 * bl);
            assert!(fit("strap_length") > 1.2 * bl && fit("strap_length") < 2.4 * bl);
            assert_eq!(
                fit("button_diameter"),
                (0.6 * num("strap_width")).round().clamp(13.0, 20.0)
            );
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            let mut want = vec!["FrontTier1", "BackTier1"];
            if on("back_bib") {
                want.push("SalopetteBelt");
            } else {
                want.extend(["SalopetteFrontBelt", "SalopetteBackBelt"]);
            }
            want.push("Bib");
            if on("bib_pocket") {
                want.push("BibPocket");
            }
            if on("back_bib") {
                // 左脇あきの見返しと持ち出し（R-18）
                want.extend(["BackBib", "SideOpeningFacing", "SideOpeningUnderlap"]);
            }
            want.push("Strap");
            if on("seam_pocket") {
                // 後ろゴムは両脇（4 枚）、左脇あきは右脇だけ（2 枚）
                want.push(if on("back_bib") {
                    "SeamPocketBagOne"
                } else {
                    "SeamPocketBag"
                });
            }
            assert_eq!(names, want, "{name} {extra}");
            for p in parts {
                let (n, mirror) = (
                    p["cutn"][0].as_u64().unwrap(),
                    p["cutn"][1].as_bool().unwrap(),
                );
                let pn = p["name"].as_str().unwrap();
                let w = match pn {
                    "Bib" | "BackBib" | "Strap" | "SalopetteFrontBelt" | "SalopetteBelt" => {
                        (2, false)
                    }
                    "SeamPocketBag" => (4, true),
                    "SeamPocketBagOne" => (2, true),
                    _ => (1, false),
                };
                assert_eq!((n, mirror), w, "{name} {pn}");
                // 芯は平らなベルトの表の 1 枚と、左脇あきの見返し・持ち出し（ゴム通しのベルトには貼らない）
                let fused = pn == "SalopetteFrontBelt"
                    || pn == "SalopetteBelt"
                    || pn.starts_with("SideOpening");
                assert_eq!(!p["fusn"].is_null(), fused, "{pn}");
                if fused {
                    assert_eq!(p["fusn"], json!([1, false]));
                }
                for role in ["stitch", "cut"] {
                    let c = pts(&p[role]);
                    assert!(
                        !pattern_core::geom::self_intersects(&c),
                        "{name} {extra}: {pn} の {role} が交わる"
                    );
                }
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{name} {extra}: {} と {} が重なる",
                        names[i],
                        names[j]
                    );
                }
            }
            // 用尺: 110 cm 幅・150 cm 幅（一方向）・二つ折りの 150 cm 幅に、どの号も入る。二つ折りでスカートの幅
            // （ウエスト × ギャザー分量 ÷ 2 + 縫い代）が 74 cm を超える号（既定では婦人 15 号）は、前後のスカートを輪で裁つ（R-17）。
            // 入る号も、輪のほうが用尺が短いか同じなので輪で裁つ（M-08）
            for (width, one_way, folded) in [
                (1100.0, false, false),
                (1500.0, true, false),
                (1500.0, false, true),
            ] {
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": one_way, "folded": folded}),
                );
                assert_eq!(m["ok"], true, "{name} {extra} {width} {folded}: {m}");
                let wide = waist * num("gather") / 2.0 + 2.0 * num("seam_allowance") > 740.0;
                // 入る号も、輪のほうが用尺が短い（同じ）ので輪で裁つ（M-08）。どの号でも当てはまる
                if folded {
                    assert_eq!(m["auto_fold"], json!(["FrontTier1", "BackTier1"]), "{name}");
                    if wide {
                        assert!(m.get("fold_shorter").is_none(), "{name} {extra}: {m}");
                    } else {
                        assert_eq!(m["fold_shorter"], m["auto_fold"], "{name} {extra}");
                        assert!(
                            m["meters"].as_f64().unwrap()
                                <= m["two_layer_meters"].as_f64().unwrap(),
                            "{name} {extra}: {m}"
                        );
                    }
                    assert_eq!(
                        m["spare"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter(|s| s.as_str().unwrap().contains("Tier"))
                            .count(),
                        0
                    );
                    for q in m["placed"].as_array().unwrap() {
                        let tier = q["name"].as_str().unwrap().contains("Tier");
                        assert_eq!(q["fold"], tier, "{name} {q}");
                        if tier {
                            // 半身（幅の半分 + 縫い代）が折り山 y = 0 に付く
                            let ys: Vec<f64> = pts(&q["outline"]).iter().map(|p| p.1).collect();
                            let top = ys.iter().cloned().fold(f64::MIN, f64::max);
                            assert!(ys.iter().any(|y| y.abs() < 1e-6));
                            assert!(
                                (top - (waist * num("gather") / 4.0 + num("seam_allowance"))).abs()
                                    < 1e-6,
                                "{name} {top}"
                            );
                        }
                    }
                } else {
                    assert!(m.get("auto_fold").is_none(), "{name} {extra}: {m}");
                    assert!(m.get("fold_shorter").is_none(), "{name} {extra}: {m}");
                }
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 二つ折りで、入る幅の長方形のスカートも（1 枚だけ裁つ左右対称のパーツ）、2 層と輪を比べて用尺の短いほう（同じなら輪）にする（仮の決め M-08）。
#[test]
fn folded_marker_puts_fitting_skirt_panels_on_the_fold_when_not_longer() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let tiers = json!(["FrontTier1", "BackTier1"]);
    // サロペットスカートの婦人 13 号（スカート 71 + 2 cm、使える幅 74 cm に入る）: 2 層で 2.1 m、輪で 1.3 m
    let sizes = call_json(json!({"op": "meta"}))["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "salopette")
        .unwrap()["sizes"]
        .clone();
    let row = sizes
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "13")
        .unwrap();
    let r = render_of(&draft_with("salopette", row["values"].clone()));
    let m = marker(&r["parts"], 1500.0, true);
    assert_eq!(m["auto_fold"], tiers);
    assert_eq!(m["fold_shorter"], tiers);
    assert_eq!(m["meters"], 1.3);
    assert_eq!(m["two_layer_meters"], 2.1);
    let spare: Vec<&str> = m["spare"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!(!spare.iter().any(|s| s.contains("Tier")), "{spare:?}");
    for q in m["placed"].as_array().unwrap() {
        let tier = q["name"].as_str().unwrap().contains("Tier");
        assert_eq!(q["fold"], tier, "{q}");
        if tier {
            assert!(pts(&q["outline"]).iter().any(|p| p.1.abs() < 1e-6));
        }
    }
    // 広げて並べるときは変わらない（輪にしない）
    let open = marker(&r["parts"], 1500.0, false);
    assert!(open.get("auto_fold").is_none() && open.get("fold_shorter").is_none());
    // 裁ち線を編集して左右対称でなくなった前スカートは、今までどおり 2 層（余分の 1 枚）。後ろスカートは輪のまま比べる
    let mut parts = r["parts"].clone();
    let front = parts
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["name"] == "FrontTier1")
        .unwrap();
    let cut = pts(&front["cut"]);
    let top = cut.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    let right = cut.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let moved: Vec<[f64; 2]> = cut
        .iter()
        .map(|&(x, y)| {
            if (x - right).abs() < 1e-6 && (y - top).abs() < 1e-6 {
                [x - 20.0, y]
            } else {
                [x, y]
            }
        })
        .collect();
    assert_ne!(moved, cut.iter().map(|&(x, y)| [x, y]).collect::<Vec<_>>());
    front["cut"] = json!(moved);
    let e = marker(&parts, 1500.0, true);
    let auto = e.get("auto_fold").cloned().unwrap_or(json!([]));
    assert!(!auto.as_array().unwrap().contains(&json!("FrontTier1")));
    assert!(
        e["spare"]
            .as_array()
            .unwrap()
            .contains(&json!("FrontTier1"))
    );
    assert!(
        e["placed"]
            .as_array()
            .unwrap()
            .iter()
            .all(|q| q["name"] != "FrontTier1" || q["fold"] == false)
    );
    // ギャザースカート 9 号（二つ折りの 150 cm 幅）: 用尺は 2 層と同じ 1.3 m。同じなら輪（余分の 1 枚を裁たない）
    let g = render_of(&draft_ok("gather"));
    let m = marker(&g["parts"], 1500.0, true);
    assert_eq!(m["fold_shorter"], tiers);
    assert_eq!(m["meters"], m["two_layer_meters"]);
    assert_eq!(m["meters"], 1.3);
    // 長方形のスカートのないアイテムは変わらない
    let t = marker(&render_of(&draft_ok("tight"))["parts"], 1500.0, true);
    assert!(t.get("auto_fold").is_none() && t.get("fold_shorter").is_none());
}

/// 1 枚だけ裁つ左右対称のパーツ（T シャツの身頃・フレアスカートなど）も、二つ折りで輪にできる（仮の決め M-08）。
/// 入らなかったパーツは入るようになり、入っていたものは用尺が長くならない。置いた形は重ならず、輪のパーツは折り山に付く。
#[test]
fn folded_marker_folds_single_symmetric_pieces_of_other_garments() {
    use pattern_core::marker::{Layout, Placed, check_layout};
    // (アイテム, 生地幅, 輪にするパーツ, 224 までの 2 層の用尺（入らなかったものは None）, 輪にした用尺)
    type Case = (&'static str, f64, &'static [&'static str], Option<f64>, f64);
    let cases: [Case; 8] = [
        (
            "tee",
            1500.0,
            &["FrontTee", "BackTee", "NeckRib"],
            Some(1.6),
            1.4,
        ),
        ("hoodie", 1500.0, &["FrontTee", "BackTee"], Some(2.0), 1.4),
        (
            "hoodie",
            1100.0,
            &["FrontTee", "BackTee", "KangarooPocket"],
            Some(2.5),
            2.0,
        ),
        (
            "cardigan",
            1100.0,
            &["BackTee", "HemRibBack"],
            Some(2.0),
            1.5,
        ),
        (
            "jogger",
            1500.0,
            &["JoggerWaistFront", "JoggerWaistBack"],
            Some(1.3),
            1.1,
        ),
        ("dress", 1500.0, &["DressFrontSkirt"], Some(1.8), 1.4),
        ("flare", 1500.0, &["FrontFlare", "BackFlare"], None, 1.4),
        ("pleat", 1500.0, &["FrontPleat", "BackPleat"], None, 1.3),
    ];
    for (id, width, folds, two, meters) in cases {
        let r = render_of(&draft_ok(id));
        let m = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
            "one_way": false, "folded": true}),
        );
        assert_eq!(m["ok"], true, "{id} {width}: {m}");
        assert_eq!(m["auto_fold"], json!(folds), "{id} {width}");
        assert_eq!(m["meters"], meters, "{id} {width}");
        match two {
            // 入っていた: 2 層の用尺も返し、輪のほうが長くない
            Some(t) => {
                assert_eq!(m["fold_shorter"], json!(folds), "{id} {width}");
                assert_eq!(m["two_layer_meters"], t, "{id} {width}");
                assert!(meters <= t);
            }
            // 入らなかった（R-17 と同じ扱い）
            None => assert!(m.get("fold_shorter").is_none(), "{id} {width}: {m}"),
        }
        let usable = m["usable"].as_f64().unwrap();
        let placed: Vec<Placed> = m["placed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| Placed {
                name: q["name"].as_str().unwrap().into(),
                outline: pts(&q["outline"]),
                mirrored: false,
                rotated: false,
                anchor: None,
                fold: q["fold"].as_bool().unwrap(),
            })
            .collect();
        for q in &placed {
            let on_fold = folds.contains(&q.name.as_str());
            assert!(!on_fold || q.fold, "{id}: {}", q.name);
            if q.fold {
                // 輪の線（2 点以上）が折り山 y = 0 の上
                assert!(
                    q.outline.iter().filter(|p| p.1.abs() < 1e-6).count() >= 2,
                    "{id}: {}",
                    q.name
                );
            }
        }
        // 輪にしたパーツは余分に裁たない
        for s in m["spare"].as_array().unwrap() {
            assert!(!folds.contains(&s.as_str().unwrap()), "{id}: {s}");
        }
        let l = Layout {
            length: m["length"].as_f64().unwrap(),
            efficiency: 0.0,
            placed,
        };
        check_layout(&l, usable).unwrap_or_else(|e| panic!("{id} {width}: {e}"));
        // 広げて並べるときは変わらない
        let open = call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
            "one_way": false}),
        );
        assert!(open.get("auto_fold").is_none(), "{id}");
    }
    // 2 枚ずつ裁つパーツだけのアイテム（タイトスカート）と、輪の印のあるパーツは今までどおり
    let m = call_json(
        json!({"op": "marker", "parts": render_of(&draft_ok("bodice"))["parts"],
            "fabric_width": 1500.0, "one_way": false, "folded": true}),
    );
    assert_eq!(m["ok"], true, "{m}");
    assert!(m.get("auto_fold").is_none(), "{m}");
}

/// 段の欄・ギャザースカートのほかの欄は読まない。範囲の外は欄の名前つきで断る（cm の文）。
#[test]
fn salopette_ignores_other_fields_and_rejects_bad_values() {
    let base = draft_ok("salopette");
    let same = draft_with(
        "salopette",
        json!({"tiers": 3.0, "tier_gather": 2.0, "elastic_waist": 1.0, "lining": 1.0,
            "belt_loops": 1.0, "pocket_width": 120.0}),
    );
    assert_eq!(base["pieces"], same["pieces"]);
    assert_eq!(base["fit"]["strap_length"], 666.0);
    assert_eq!(base["fit"]["waist_opening"], 975.0);
    for (v, field, text) in [
        (json!({"bib_height": 300.0}), "bib_height", "28.5 cm"),
        (json!({"bib_width": 400.0}), "bib_width", "10〜35 cm"),
        (json!({"bib_width": 300.0}), "bib_width", "26.5 cm 以下"),
        (json!({"strap_width": 10.0}), "strap_width", "2〜5 cm"),
        (json!({"back_length": 100.0}), "back_length", "20〜52 cm"),
        (json!({"gather": 4.0}), "gather", "1.2〜3 倍"),
        (
            json!({"length": 150.0, "seam_pocket": 1.0}),
            "length",
            "20〜120 cm",
        ),
        (
            json!({"length": 210.0, "seam_pocket": 1.0}),
            "seam_pocket",
            "22 cm 以上",
        ),
        (json!({"bib_width": "x"}), "bib_width", "数値ではありません"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "salopette", "values": v}));
        assert_eq!(r["ok"], false, "{v}: {r}");
        assert_eq!(r["field"], field, "{v}: {r}");
        assert!(r["reason"].as_str().unwrap().contains(text), "{v}: {r}");
    }
    // ギャザー分量が少ないと、後ろゴムでは「はきにくい」の注意。後ろ当て（左脇あき）では出ない
    let d = draft_with("salopette", json!({"gather": 1.5}));
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["field"], "gather");
    assert!(w[0]["reason"].as_str().unwrap().contains("はきにくい"));
    let d = draft_with("salopette", json!({"gather": 1.5, "back_bib": 1.0}));
    assert_eq!(d["warnings"].as_array().unwrap().len(), 0);
}

/// 脇ポケットの口の合印: 後ろゴムは前後の両脇（4 + 4）、左脇あきは右脇だけ（2 + 2）。
#[test]
fn salopette_seam_pocket_marks_follow_the_opening() {
    let base = draft_ok("salopette");
    let both = draft_with("salopette", json!({"seam_pocket": 1.0}));
    let one = draft_with("salopette", json!({"seam_pocket": 1.0, "back_bib": 1.0}));
    let bb = draft_with("salopette", json!({"back_bib": 1.0}));
    for name in ["FrontTier1", "BackTier1"] {
        assert_eq!(marks(&both, name), marks(&base, name) + 4, "{name}");
        assert_eq!(marks(&one, name), marks(&bb, name) + 2, "{name}");
    }
}

fn sweat_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "sweat")
        .unwrap()
        .clone()
}

/// 欄（Q-01）: T シャツの採寸と、トレーナーの形。フード・折り代・T シャツのラグラン袖の欄はない（ラグラン袖は sweat_raglan）。
#[test]
fn sweat_meta_lists_only_the_fields_a_sweatshirt_uses() {
    let g = sweat_meta();
    assert_eq!(g["ja"], "トレーナー（ニット・ラグラン袖）");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "back_length",
            "shoulder_width",
            "neck",
            "bust_ease",
            "hip_ease",
            "seam_allowance",
            "below_waist",
            "sweat_raglan",
            "neck_drop",
            "neck_widen",
            "armhole_drop",
            "shoulder_drop",
            "sleeve_length",
            "cuff_width",
            "rib_width",
            "rib_ratio",
            "hem_rib",
            "hem_ratio",
            "cuff_rib",
            "cuff_ratio",
        ]
    );
    let of = |n: &str| f.iter().find(|x| x["name"] == n).unwrap();
    for (n, unit, def) in [
        ("sweat_raglan", "flag", 1.0),
        ("rib_ratio", "ratio", 0.8),
        ("hem_ratio", "ratio", 0.85),
        ("cuff_ratio", "ratio", 0.8),
        ("rib_width", "mm", 25.0),
        ("hem_rib", "mm", 60.0),
        ("bust_ease", "mm", 140.0),
        ("below_waist", "mm", 240.0),
        ("sleeve_length", "mm", 580.0),
        ("shoulder_drop", "mm", 0.0),
    ] {
        assert_eq!(of(n)["unit"], unit, "{n}");
        assert_eq!(of(n)["default"], def, "{n}");
    }
    // 号: 婦人 6・紳士 5・子ども 6。紳士はゆとり 16 cm、子どもはゆとり 10 cm・リブ 4 cm・衿ぐりのリブ 2 cm
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwmmmmmkkkkkk");
    for r in rows {
        let v = &r["values"];
        match r["table"].as_str().unwrap() {
            "w" => assert!(v.get("bust_ease").is_none() && v.get("hem_rib").is_none()),
            "m" => {
                assert_eq!(v["bust_ease"], 160.0);
                assert_eq!(v["below_waist"], 250.0);
                assert!(v.get("hem_rib").is_none());
            }
            _ => {
                assert_eq!(v["bust_ease"], 100.0);
                assert_eq!(v["hem_rib"], 40.0);
                assert_eq!(v["cuff_rib"], 40.0);
                assert_eq!(v["rib_width"], 20.0);
                assert_eq!(v["neck_widen"], 0.0);
            }
        }
    }
}

/// T シャツのラグラン袖（T-19）: どの号（婦人・紳士・子ども）でも、フードなし・フードつき・完成形「ラグランパーカー」の値で
/// 作れ、ラグラン線の長さ（脇・袖下から衿ぐりまで）が身頃と袖で合い、パーツが自分と重ならない。ふつうの袖には長さを出さない。
/// ラグラン袖を持つアイテムは T シャツ・パーカー・カーディガン・トレーナー（パーカーとカーディガンは 229 から。H-21・D-21）。
#[test]
fn tee_raglan_lines_match_for_every_size() {
    let meta = call_json(json!({"op": "meta"}));
    let garments = meta["garments"].as_array().unwrap();
    let with_raglan: Vec<&str> = garments
        .iter()
        .filter(|g| {
            g["fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["name"].as_str().unwrap().contains("raglan"))
        })
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    assert_eq!(with_raglan, ["tee", "hoodie", "cardigan", "sweat"]);
    let g = garments.iter().find(|x| x["id"] == "tee").unwrap();
    let rows = g["sizes"].as_array().unwrap();
    assert!(rows.len() >= 17, "{}", rows.len());
    for row in rows {
        for extra in [
            json!({"raglan": 1.0}),
            json!({"raglan": 1.0, "hood": 1.0}),
            json!({"raglan": 1.0, "hood": 1.0, "kangaroo": 1.0, "sleeve_length": 600.0,
                "cuff_width": 220.0, "below_waist": 260.0, "bust_ease": 120.0}),
            json!({"raglan": 1.0, "armhole_drop": 30.0, "neck_widen": 20.0}),
        ] {
            let v = coat_row_values(g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "tee", "values": v}));
            let what = format!("{}{} {extra}", row["table"], row["name"]);
            // 号の値そのままは必ず作れる。袖ぐりを下げた形は、子どもの小さい号で断られてもよい（ラグランの長さが理由ではない）
            if d["ok"] != true {
                assert!(
                    extra.get("armhole_drop").is_some() && d["field"] != "raglan",
                    "{what}: {d}"
                );
                continue;
            }
            let fit = &d["fit"];
            for (a, b) in [
                ("raglan_front", "raglan_sleeve_front"),
                ("raglan_back", "raglan_sleeve_back"),
            ] {
                let (x, y) = (fit[a].as_f64().unwrap(), fit[b].as_f64().unwrap());
                assert!(x > 100.0 && (x - y).abs() < 0.05, "{what}: {a} {x} {y}");
            }
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{what}: {r}");
        }
        let d = draft_with("tee", coat_row_values(g, row, &json!({})));
        assert!(d["fit"]["raglan_front"].is_null(), "{}", row["name"]);
    }
}

/// どの号でも（Q-09・Q-10）、ラグラン袖・ふつうの袖が注意なしに作れ、ラグラン線の長さが身頃と袖で合い（Q-07）、
/// パーツが重ならず、110 cm 幅・150 cm 幅（一方向）・二つ折りの 150 cm 幅・二つ折りの 110 cm 幅に並ぶ。
#[test]
fn sweat_drafts_every_size_with_matching_raglan_lines_and_no_overlaps() {
    let g = sweat_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"sweat_raglan": 0.0}),
            json!({"sweat_raglan": 0.0, "shoulder_drop": 15.0}),
            json!({"hem_ratio": 1.0, "cuff_ratio": 0.6, "rib_width": 30.0, "hem_rib": 80.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "sweat", "values": v}));
            assert_eq!(d["ok"], true, "{} {extra}: {d}", row["name"]);
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{} {extra}: {}",
                row["name"],
                d["warnings"]
            );
            let raglan = v["sweat_raglan"].as_f64().unwrap() >= 0.5;
            let fit = &d["fit"];
            assert_eq!(fit["raglan_front"].is_number(), raglan);
            if raglan {
                for (a, b) in [
                    ("raglan_front", "raglan_sleeve_front"),
                    ("raglan_back", "raglan_sleeve_back"),
                ] {
                    let (x, y) = (fit[a].as_f64().unwrap(), fit[b].as_f64().unwrap());
                    assert!((x - y).abs() < 0.05, "{} {extra}: {a} {x} {y}", row["name"]);
                }
            }
            assert!(fit["yuki"].as_f64().unwrap() > 400.0);
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            let parts = r["parts"].as_array().unwrap();
            let names: Vec<&str> = parts.iter().map(|p| p["name"].as_str().unwrap()).collect();
            assert_eq!(
                names,
                [
                    "FrontTee",
                    "BackTee",
                    "TeeSleeve",
                    "NeckRib",
                    "HemRib",
                    "CuffRib"
                ],
                "{} {extra}",
                row["name"]
            );
            // 枚数（Q-11）: 芯はなし
            for p in parts {
                let (n, mirror) = (
                    p["cutn"][0].as_u64().unwrap(),
                    p["cutn"][1].as_bool().unwrap(),
                );
                let w = match p["name"].as_str().unwrap() {
                    "TeeSleeve" => (2, true),
                    "HemRib" | "CuffRib" => (2, false),
                    _ => (1, false),
                };
                assert_eq!((n, mirror), w, "{} {}", row["name"], p["name"]);
                assert!(p["fusn"].is_null(), "{}", p["name"]);
            }
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{} {extra}: {} と {} が重なる",
                        row["name"],
                        names[i],
                        names[j]
                    );
                }
            }
            for (width, one_way, folded) in [
                (1500.0, true, false),
                (1100.0, false, false),
                (1500.0, true, true),
                (1100.0, false, true),
            ] {
                // 二つ折りの 110 cm 幅（使える幅 54 cm）は、裾のリブを伸ばさない比 1.0 にした大きい号では入らない
                if folded && width < 1200.0 && extra.get("hem_ratio").is_some() {
                    continue;
                }
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                        "one_way": one_way, "folded": folded}),
                );
                assert_eq!(
                    m["ok"], true,
                    "{} {extra} {width} {folded}: {m}",
                    row["name"]
                );
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 既定（Q-02〜Q-06）: 婦人 9 号。リブの長さは比のとおりで、丈と袖丈はリブを含む。
#[test]
fn sweat_default_lengths_follow_the_ratios() {
    let d = draft_ok("sweat");
    let fit = &d["fit"];
    let f = |k: &str| fit[k].as_f64().unwrap();
    assert_eq!(f("cuff_rib_length"), 192.0);
    assert!((f("hem_rib_length") - 0.85 * f("hem_around")).abs() <= 1.0);
    assert!((f("neck_rib_length") - 0.8 * f("neckline")).abs() < 1e-6);
    // 身頃の裾（ウエストの 18 cm 下。腰の線の 2 cm 上）の一周は、ウエストと腰（ヒップ + 8 cm = 99 cm）の間
    assert!((f("hem_around") - 984.0).abs() < 1e-6, "{fit}");
    assert!((f("yuki") - 776.0).abs() < 1.0, "{fit}");
    // 袖口のリブを太くしても、裄丈（リブを含む）は変わらない
    let d2 = draft_with("sweat", json!({"cuff_rib": 80.0}));
    assert_eq!(d2["fit"]["yuki"], fit["yuki"]);
    assert_ne!(d2["pieces"], d["pieces"]);
}

/// トレーナーにない欄（フード・T シャツのラグラン袖・折り代・パーカーとカーディガンの欄）は読まない。
#[test]
fn sweat_ignores_fields_it_does_not_have() {
    let base = draft_ok("sweat");
    let d = draft_with(
        "sweat",
        json!({"hood": 1.0, "raglan": 0.0, "hem": 50.0, "hood_height": 400.0, "hood_width": 300.0,
            "kangaroo": 1.0, "front_zip": 1.0, "hood_cord": 1.0, "tank": 1.0, "buttons": 9.0,
            "v_neck": 1.0, "band_width": 50.0, "cardigan_pocket": 1.0}),
    );
    assert_eq!(d, base);
    assert_ne!(draft_with("sweat", json!({"sweat_raglan": 0.0})), base);
}

/// ほかのアイテムはトレーナーの欄（sweat_raglan）を読まない。
#[test]
fn other_garments_ignore_the_new_sweat_field() {
    for id in [
        "tee",
        "hoodie",
        "cardigan",
        "jogger",
        "jacket",
        "vest",
        "bodice_sleeve",
        "dress",
        "pants",
        "tight",
    ] {
        let base = draft_with(id, json!({}));
        assert_eq!(draft_with(id, json!({"sweat_raglan": 1.0})), base, "{id}");
        assert_eq!(draft_with(id, json!({"sweat_raglan": 0.0})), base, "{id}");
    }
}

/// 作れない値は、トレーナーの欄の名前と cm の文で断る。
#[test]
fn sweat_rejects_values_it_cannot_draft() {
    for (v, field, text) in [
        (json!({"bust_ease": 20.0}), "bust_ease", "4〜30 cm"),
        (json!({"hem_rib": 120.0}), "hem_rib", "3〜10 cm"),
        (
            json!({"below_waist": 120.0}),
            "below_waist",
            "16.0〜56.0 cm",
        ),
        (json!({"rib_width": 50.0}), "rib_width", "1〜4 cm"),
        (
            json!({"shoulder_drop": 30.0}),
            "shoulder_drop",
            "ラグラン袖では使えません",
        ),
        (json!({"sweat_raglan": 3.0}), "sweat_raglan", "0 か 1"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "sweat", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
        assert!(r["reason"].as_str().unwrap().contains(text), "{r}");
    }
}

/// パーカー・カーディガンのラグラン袖（H-21〜H-24・D-21〜D-24）で使う: アイテムの meta。
fn garment_meta(id: &str) -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()
        .clone()
}

/// ラグラン線の長さ（脇・袖下から衿ぐりまで）が身頃と袖で 0.05 mm より近いこと。
fn assert_raglan_fit(fit: &Value, what: &str) {
    for (a, b) in [
        ("raglan_front", "raglan_sleeve_front"),
        ("raglan_back", "raglan_sleeve_back"),
    ] {
        let (x, y) = (fit[a].as_f64().unwrap(), fit[b].as_f64().unwrap());
        assert!(x > 100.0 && (x - y).abs() < 0.05, "{what}: {a} {x} {y}");
    }
    assert!(fit["yuki"].as_f64().unwrap() > 400.0, "{what}");
}

/// render した parts の裁ち線の外枠が、どの 2 つも重ならないこと。
fn assert_parts_apart(parts: &[Value], what: &str) {
    let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
    for i in 0..bb.len() {
        for j in i + 1..bb.len() {
            let (a, b) = (bb[i], bb[j]);
            assert!(
                a[2].min(b[2]) - a[0].max(b[0]) <= 0.0 || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                "{what}: {} と {} が重なる",
                parts[i]["name"],
                parts[j]["name"]
            );
        }
    }
}

/// パーカーのラグラン袖（H-21〜H-23）: どの号（婦人・紳士・子ども）でも、前あき × まち（なし・6・10 cm）× 前のポケット ×
/// フードのひも のどの組み合わせでも作れ、ラグラン線が身頃と袖で合い、フードの付け線が衿ぐりに合い、パーツが重ならず、
/// 110・150 cm 幅に並ぶ。パーツの名前はふつうの袖と同じ。
#[test]
fn hoodie_raglan_matches_for_every_size_and_option() {
    let g = garment_meta("hoodie");
    let f = g["fields"].as_array().unwrap();
    let fld = f.iter().find(|x| x["name"] == "hoodie_raglan").unwrap();
    assert_eq!(
        (fld["unit"].as_str(), fld["default"].as_f64()),
        (Some("flag"), Some(0.0))
    );
    let rows = g["sizes"].as_array().unwrap();
    assert!(rows.len() >= 17, "{}", rows.len());
    let mut n = 0;
    for row in rows {
        assert_eq!(row["values"].get("hoodie_raglan"), None);
        for zip in [0.0, 1.0] {
            for gusset in [0.0, 60.0, 100.0] {
                for kangaroo in [0.0, 1.0] {
                    for cord in [0.0, 1.0] {
                        let extra = json!({"hoodie_raglan": 1.0, "front_zip": zip,
                            "hood_gusset": gusset, "kangaroo": kangaroo, "hood_cord": cord});
                        let v = coat_row_values(&g, row, &extra);
                        let what = format!("{}{} {extra}", row["table"], row["name"]);
                        let d = call_json(json!({"op": "draft", "garment": "hoodie", "values": v}));
                        assert_eq!(d["ok"], true, "{what}: {d}");
                        let fit = &d["fit"];
                        assert_raglan_fit(fit, &what);
                        let (nl, hb) = (
                            fit["neckline"].as_f64().unwrap(),
                            fit["hood_base"].as_f64().unwrap(),
                        );
                        assert!((nl - hb).abs() < 1e-6, "{what}: {nl} {hb}");
                        // ふつうの袖と同じパーツ。衿ぐりの長さもほぼ同じ（同じ衿ぐりを身頃と袖に分けただけ）
                        let mut v0 = v.clone();
                        v0["hoodie_raglan"] = json!(0.0);
                        let d0 =
                            call_json(json!({"op": "draft", "garment": "hoodie", "values": v0}));
                        assert_eq!(d0["ok"], true, "{what}");
                        assert!(d0["fit"]["raglan_front"].is_null() && d0["fit"]["yuki"].is_null());
                        assert!(
                            (nl - d0["fit"]["neckline"].as_f64().unwrap()).abs() < 3.0,
                            "{what}"
                        );
                        let names = |d: &Value| -> Vec<String> {
                            d["pieces"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|p| p["name"].as_str().unwrap().to_string())
                                .collect()
                        };
                        assert_eq!(names(&d), names(&d0), "{what}");
                        // 注意は、子どもの号のフードのひもだけ
                        for w in d["warnings"].as_array().unwrap() {
                            assert_eq!(w["field"], "hood_cord", "{what}: {w}");
                        }
                        n += 1;
                        if cord >= 0.5 {
                            continue;
                        }
                        let r = call_json(json!({"op": "render", "seam": d["seam"],
                            "pieces": d["pieces"], "counts": true}));
                        assert_eq!(r["ok"], true, "{what}: {r}");
                        let parts = r["parts"].as_array().unwrap();
                        assert_parts_apart(parts, &what);
                        let r0 = call_json(json!({"op": "render", "seam": d0["seam"],
                            "pieces": d0["pieces"], "counts": true}));
                        for (p, p0) in parts.iter().zip(r0["parts"].as_array().unwrap()) {
                            assert_eq!(p["cutn"], p0["cutn"], "{what}: {}", p["name"]);
                        }
                        if gusset == 60.0 {
                            continue;
                        }
                        for (width, one_way) in [(1500.0, true), (1100.0, false)] {
                            let m = call_json(json!({"op": "marker", "parts": r["parts"],
                                "fabric_width": width, "one_way": one_way}));
                            assert_eq!(m["ok"], true, "{what} {width}: {m}");
                        }
                    }
                }
            }
        }
    }
    assert!(n >= 17 * 24, "{n}");
}

/// カーディガンのラグラン袖（D-21〜D-23）: どの号でも、V ネック・丸首 × ポケット × 前立ての幅（号の値・5 cm）の
/// どの組み合わせでも作れ、ラグラン線が身頃と袖で合い、帯・リブが衿ぐり（身頃 + 袖の上）から決まり、パーツが重ならず並ぶ。
#[test]
fn cardigan_raglan_matches_for_every_size_and_option() {
    let g = garment_meta("cardigan");
    let f = g["fields"].as_array().unwrap();
    let fld = f.iter().find(|x| x["name"] == "cardigan_raglan").unwrap();
    assert_eq!(
        (fld["unit"].as_str(), fld["default"].as_f64()),
        (Some("flag"), Some(0.0))
    );
    let rows = g["sizes"].as_array().unwrap();
    assert!(rows.len() >= 17, "{}", rows.len());
    let mut n = 0;
    for row in rows {
        for v_neck in [1.0, 0.0] {
            for pocket in [0.0, 1.0] {
                for band in [0.0, 50.0] {
                    let mut extra = json!({"cardigan_raglan": 1.0, "v_neck": v_neck,
                        "cardigan_pocket": pocket,
                        "band_buttons": if v_neck >= 0.5 { 5.0 } else { 7.0 }});
                    if band > 0.0 {
                        extra["band_width"] = json!(band);
                    }
                    let v = coat_row_values(&g, row, &extra);
                    let what = format!("{}{} {extra}", row["table"], row["name"]);
                    let mut v0 = v.clone();
                    v0["cardigan_raglan"] = json!(0.0);
                    let d0 = call_json(json!({"op": "draft", "garment": "cardigan", "values": v0}));
                    let d = call_json(json!({"op": "draft", "garment": "cardigan", "values": v}));
                    // ふつうの袖で作れる形は、ラグラン袖でも作れる（断られるときは同じ理由）
                    if d0["ok"] != true {
                        assert_eq!(d["field"], d0["field"], "{what}: {d}");
                        continue;
                    }
                    assert_eq!(d["ok"], true, "{what}: {d}");
                    let (fit, fit0) = (&d["fit"], &d0["fit"]);
                    assert_raglan_fit(fit, &what);
                    assert!(fit0["raglan_front"].is_null() && fit0["yuki"].is_null());
                    let num = |f: &Value, k: &str| f[k].as_f64().unwrap_or(0.0);
                    assert!(
                        (num(fit, "neckline") - num(fit0, "neckline")).abs() < 12.0,
                        "{what}"
                    );
                    // 丸首の前端の上は、点を取り直した衿ぐりの分だけわずかに違う（mm に丸めた前立ての長さは 1 mm まで）
                    assert!(
                        (num(fit, "band_length") - num(fit0, "band_length")).abs() < 1.01,
                        "{what}"
                    );
                    assert!(
                        (num(fit, "neck_band_length") - num(fit0, "neck_band_length")).abs() < 12.0
                            && (num(fit, "neck_rib_length") - num(fit0, "neck_rib_length")).abs()
                                < 8.0,
                        "{what}: {fit} {fit0}"
                    );
                    assert_eq!(d["warnings"], d0["warnings"], "{what}");
                    n += 1;
                    let r = call_json(json!({"op": "render", "seam": d["seam"],
                        "pieces": d["pieces"], "counts": true}));
                    assert_eq!(r["ok"], true, "{what}: {r}");
                    let parts = r["parts"].as_array().unwrap();
                    assert_parts_apart(parts, &what);
                    let r0 = call_json(json!({"op": "render", "seam": d0["seam"],
                        "pieces": d0["pieces"], "counts": true}));
                    let p0 = r0["parts"].as_array().unwrap();
                    assert_eq!(parts.len(), p0.len(), "{what}");
                    for (p, q) in parts.iter().zip(p0) {
                        assert_eq!(p["name"], q["name"], "{what}");
                        assert_eq!(p["cutn"], q["cutn"], "{what}: {}", p["name"]);
                    }
                    if band > 0.0 {
                        continue;
                    }
                    for (width, one_way, folded) in [
                        (1500.0, true, false),
                        (1100.0, false, false),
                        (1500.0, false, true),
                    ] {
                        let m = call_json(json!({"op": "marker", "parts": r["parts"],
                            "fabric_width": width, "one_way": one_way, "folded": folded}));
                        assert_eq!(m["ok"], true, "{what} {width} {folded}: {m}");
                    }
                }
            }
        }
    }
    assert!(n >= 17 * 6, "{n}");
}

/// ラグラン袖を切ったパーカー・カーディガンは 228 までと同じ（欄を送らないのと同じ製図）。T シャツの欄 raglan は読まない。
/// ほかのアイテムは hoodie_raglan・cardigan_raglan を読まない。ラグラン袖と「肩を落とす量」は一緒に使えない（H-24・D-24）。
#[test]
fn hoodie_and_cardigan_raglan_flags_are_their_own() {
    for (id, own, other) in [
        ("hoodie", "hoodie_raglan", "cardigan_raglan"),
        ("cardigan", "cardigan_raglan", "hoodie_raglan"),
    ] {
        let base = draft_ok(id);
        assert!(base["fit"]["raglan_front"].is_null(), "{id}");
        assert_eq!(draft_with(id, json!({own: 0.0})), base, "{id}");
        assert_eq!(
            draft_with(id, json!({"raglan": 1.0, "sweat_raglan": 1.0, other: 1.0})),
            base,
            "{id}"
        );
        let d = draft_with(id, json!({own: 1.0}));
        assert_eq!(d["ok"], true, "{id}: {d}");
        assert_ne!(d["pieces"], base["pieces"], "{id}");
        assert_raglan_fit(&d["fit"], id);
        let sleeve = d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "TeeSleeve")
            .unwrap();
        assert!(
            sleeve["labels"][0]["ja"]
                .as_str()
                .unwrap()
                .contains("ラグラン袖"),
            "{id}"
        );
        for (v, field, text) in [
            (
                json!({own: 1.0, "shoulder_drop": 20.0, "bust_ease": 200.0}),
                "shoulder_drop",
                "ラグラン袖では使えません",
            ),
            (json!({own: 3.0}), own, "0 か 1"),
        ] {
            let r = call_json(json!({"op": "draft", "garment": id, "values": v}));
            assert_eq!(r["ok"], false, "{id} {v}");
            assert_eq!(r["field"], field, "{id} {v}: {r}");
            assert!(r["reason"].as_str().unwrap().contains(text), "{r}");
        }
    }
    for id in [
        "tee",
        "sweat",
        "jogger",
        "jacket",
        "vest",
        "bodice_sleeve",
        "dress",
        "pants",
    ] {
        let base = draft_with(id, json!({}));
        assert_eq!(
            draft_with(id, json!({"hoodie_raglan": 1.0, "cardigan_raglan": 1.0})),
            base,
            "{id}"
        );
    }
}

fn wrap_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "wrap")
        .unwrap()
        .clone()
}

/// 巻きスカートの欄と号（仮の決め A-01・A-08）: A ラインの採寸に 裾の広がり・ひもで結ぶ・脇ポケット。婦人 6 + 子ども 6。
#[test]
fn wrap_meta_lists_its_fields_and_rows() {
    let g = wrap_meta();
    assert_eq!(g["ja"], "巻きスカート（ラップ）");
    let names: Vec<&str> = g["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "waist",
            "hip",
            "hip_depth",
            "length",
            "hip_ease",
            "waist_ease",
            "seam_allowance",
            "hem_allowance",
            "belt_width",
            "side_curve_adj",
            "waist_curve_adj",
            "flare",
            "wrap_lap",
            "wrap_round",
            "wrap_tie",
            "seam_pocket"
        ]
    );
    let f = |n: &str| {
        g["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == n)
            .unwrap()
            .clone()
    };
    assert_eq!(f("wrap_tie")["unit"], "flag");
    assert_eq!(f("wrap_tie")["default"], 0.0);
    for n in ["wrap_lap", "wrap_round"] {
        assert_eq!(f(n)["unit"], "mm");
        assert_eq!(f(n)["default"], 0.0);
        assert_eq!(f(n)["group"], "style");
    }
    assert_eq!(f("seam_pocket")["unit"], "flag");
    assert_eq!(f("flare")["default"], 40.0);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    // 号の値は A ラインと同じ（ひもの欄は既定が 0 = ボタンどめ。子どもの号では画面が既定を送る）
    let aline = call_json(json!({"op": "meta"}))["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "aline")
        .unwrap()["sizes"]
        .clone();
    for (r, a) in rows.iter().zip(aline.as_array().unwrap()) {
        assert_eq!(r["values"], a["values"], "{}", r["name"]);
    }
    // 既定の製図は、欄の既定を送った製図と同じ
    let mut v = json!({});
    for f in g["fields"].as_array().unwrap() {
        v[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_ok("wrap")["pieces"], draft_with("wrap", v)["pieces"]);
}

/// 巻きスカートのウエストの縫い目とベルト（仮の決め A-05）: どの号・どの形でも、ベルトの長さ =
/// 前スカート 2 枚 + 後ろスカートのウエストの線（描いた線から測る）− ダーツの口。注意なし、パーツは重ならない。
#[test]
fn wrap_waistband_matches_the_waist_seams_in_every_size() {
    let g = wrap_meta();
    for row in g["sizes"].as_array().unwrap() {
        let name = row["name"].as_str().unwrap();
        let kid = row["table"] == "k";
        for extra in [
            json!({}),
            if kid {
                json!({"seam_pocket": 1.0})
            } else {
                json!({"wrap_tie": 1.0, "seam_pocket": 1.0})
            },
            json!({"flare": 0.0, "belt_width": 40.0, "hem_allowance": 30.0, "waist_ease": 20.0}),
            json!({"waist_curve_adj": 3.0, "side_curve_adj": -5.0, "seam_allowance": 15.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = call_json(json!({"op": "draft", "garment": "wrap", "values": v}));
            assert_eq!(d["ok"], true, "{name} {extra}: {d}");
            assert_eq!(
                d["warnings"].as_array().unwrap().len(),
                0,
                "{name} {extra}: {}",
                d["warnings"]
            );
            let r = render_of(&d);
            let part = |n: &str| {
                r["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["name"] == n)
                    .unwrap_or_else(|| panic!("{name}: {n}"))
                    .clone()
            };
            // 描いた線（render の curves の長さ）から: 出来上がり線の 4 本目がウエスト
            let seam = |n: &str| {
                let p = part(n);
                let w = p["curves"][3]["len"].as_f64().unwrap();
                let darts: f64 = p["darts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(pts)
                    .filter(|d| d.len() == 3)
                    .map(|d| (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1))
                    .sum();
                w - darts
            };
            let (f, b) = (seam("WrapFront"), seam("WrapBack"));
            let xs: Vec<f64> = pts(&part("Waistband")["stitch"])
                .iter()
                .map(|q| q.0)
                .collect();
            let belt = xs.iter().cloned().fold(f64::MIN, f64::max)
                - xs.iter().cloned().fold(f64::MAX, f64::min);
            assert!(
                (belt - (2.0 * f + b)).abs() < 0.3,
                "{name} {extra}: ベルト {belt} 縫い目 {}",
                2.0 * f + b
            );
            let fit = |k: &str| d["fit"][k].as_f64().unwrap();
            assert!((fit("band_length") - belt).abs() < 1e-3);
            assert!(
                (fit("band_length")
                    - 2.0 * (fit("waist_seam_front") + fit("waist_seam_ext"))
                    - fit("waist_seam_back"))
                .abs()
                    < 1e-6
            );
            let target = v["waist"].as_f64().unwrap() + v["waist_ease"].as_f64().unwrap();
            assert!(
                fit("closed_waist") > target - 0.5 && fit("closed_waist") < target + 10.0,
                "{name} {extra}: {} {target}",
                fit("closed_waist")
            );
            // 上前と下前の重なり（前中心から前端まで × 2）は、前のウエストの幅の 9 割以上（前の半分ほど）
            assert!(
                2.0 * fit("wrap_reach") >= 0.9 * fit("waist_seam_front"),
                "{name} {extra}"
            );
            // 子どもの号はひもなし（ボタン）。婦人の号は欄のとおり
            let names: Vec<&str> = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["name"].as_str().unwrap())
                .collect();
            let tie = !kid && v["wrap_tie"].as_f64().unwrap() >= 0.5;
            let mut want = vec!["WrapFront", "WrapBack", "Waistband"];
            if tie {
                want.extend(["WrapTieLong", "WrapTieShort"]);
                assert!(d["fit"]["button_diameter"].is_null());
            } else {
                assert!(d["fit"]["tie_long"].is_null());
                assert!(fit("button_diameter") >= 13.0);
            }
            if v["seam_pocket"].as_f64().unwrap() >= 0.5 {
                want.push("SeamPocketBag");
            }
            assert_eq!(names, want, "{name} {extra}");
            // 裁ち線どうしは重ならない（外接の四角で見る）
            let boxes: Vec<(f64, f64, f64, f64)> = r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    pts(&p["cut"])
                        .iter()
                        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
                            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
                        })
                })
                .collect();
            for i in 0..boxes.len() {
                for j in i + 1..boxes.len() {
                    let (a, c) = (boxes[i], boxes[j]);
                    assert!(
                        a.2 <= c.0 || c.2 <= a.0 || a.3 <= c.1 || c.3 <= a.1,
                        "{name} {extra}: {} と {} が重なる",
                        names[i],
                        names[j]
                    );
                }
            }
            // 前端の折り代は 2.5 cm: 裁ち線の左端 = 出来上がり線の左端 − 25
            let fp = part("WrapFront");
            let left = |k: &str| pts(&fp[k]).iter().map(|q| q.0).fold(f64::MAX, f64::min);
            assert!(
                (left("stitch") - left("cut") - 25.0).abs() < 0.05,
                "{name} {extra}"
            );
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{x}");
        }
    }
}

/// 巻きスカートの枚数・芯・用尺（仮の決め A-10・A-15）: 前スカートは左右 2 枚、後ろスカートは 1 枚で、
/// 二つ折りでは後ろスカートを輪で裁つ（M-08）。芯はベルトだけ。
#[test]
fn wrap_cut_counts_and_marker() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_with("wrap", json!({"wrap_tie": 1.0})));
    let counts: Vec<(String, u64, bool)> = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                p["cutn"][0].as_u64().unwrap(),
                p["fusn"].is_array(),
            )
        })
        .collect();
    let want = [
        ("WrapFront", 2, false),
        ("WrapBack", 1, false),
        ("Waistband", 1, true),
        ("WrapTieLong", 1, false),
        ("WrapTieShort", 1, false),
    ];
    assert_eq!(counts.len(), want.len());
    for (c, w) in counts.iter().zip(want) {
        assert_eq!((c.0.as_str(), c.1, c.2), w);
    }
    // 広げて: 110 cm 幅で 1.4 m、150 cm 幅で 1.3 m（9 号、丈 60 cm）
    assert_eq!(marker(&r["parts"], 1100.0, false)["meters"], 1.4);
    assert_eq!(marker(&r["parts"], 1500.0, false)["meters"], 1.3);
    // 二つ折り: 後ろスカートは輪（中心で半分に折って折り山に付ける）。前スカートは 2 層で左右の対
    for width in [1100.0, 1500.0] {
        let m = marker(&r["parts"], width, true);
        assert_eq!(m["auto_fold"], json!(["WrapBack"]), "{width}");
        for q in m["placed"].as_array().unwrap() {
            assert_eq!(q["fold"], q["name"] == "WrapBack", "{q}");
        }
        let n = |name: &str| {
            m["placed"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["name"] == name)
                .count()
        };
        assert_eq!((n("WrapFront"), n("WrapBack")), (1, 1));
    }
    // どの号も、110 cm 幅・150 cm 幅の広げた生地と二つ折りに入る
    let g = wrap_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({"seam_pocket": 1.0}));
        let r = render_of(&draft_with("wrap", v));
        for (width, folded) in [
            (1100.0, false),
            (1500.0, false),
            (1100.0, true),
            (1500.0, true),
        ] {
            let m = marker(&r["parts"], width, folded);
            let meters = m["meters"].as_f64().unwrap();
            assert!(
                meters > 0.5 && meters <= 2.0,
                "{} {width} {folded}: {meters}",
                row["name"]
            );
        }
    }
}

/// 巻きスカートのひも（仮の決め A-08）: 子どもの大きさでは、ひもで結ぶ欄を入れてもひもを作らず、注意を出す。
/// ほかのアイテムの欄は読まない。
#[test]
fn wrap_refuses_ties_for_children_and_ignores_other_fields() {
    let kid =
        json!({"waist": 520.0, "hip": 650.0, "hip_depth": 140.0, "length": 350.0, "flare": 30.0});
    let mut v = kid.clone();
    v["wrap_tie"] = json!(1.0);
    let d = draft_with("wrap", v);
    let names: Vec<&str> = d["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["WrapFront", "WrapBack", "Waistband"]);
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0]["field"], "wrap_tie");
    assert!(w[0]["reason"].as_str().unwrap().contains("ボタン"));
    // ひもを切ってあれば注意なしで、形は同じ
    let mut v0 = kid.clone();
    v0["wrap_tie"] = json!(0.0);
    let d0 = draft_with("wrap", v0);
    assert_eq!(d0["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(d0["pieces"], d["pieces"]);
    // A ラインの欄（巻きの重なり・ヨーク・スリット・裏地・ベルト通し・ポケット）は読まない
    let base = draft_ok("wrap");
    assert_eq!(
        draft_with(
            "wrap",
            json!({"wrap_overlap": 150.0, "yoke_depth": 80.0, "slit_length": 150.0,
                "lining": 1.0, "belt_loops": 1.0, "pocket_width": 130.0, "elastic_waist": 1.0})
        ),
        base
    );
    for (v, field) in [
        (json!({"belt_width": 15.0}), "belt_width"),
        (json!({"wrap_tie": 2.0}), "wrap_tie"),
        (json!({"flare": 200.0}), "flare"),
        (json!({"waist": 1000.0}), "waist"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "wrap", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    // A ラインの「巻きスカートの前の重なり」は今までどおり（前スカート・ひも 2 本）
    let a = draft_with("aline", json!({"wrap_overlap": 150.0}));
    let names: Vec<&str> = a["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["FrontSkirt", "BackSkirt", "Waistband", "Tie"]);
}

fn camisole_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "camisole")
        .unwrap()
        .clone()
}

/// キャミソールの欄と号（仮の決め U-01・U-12）: 採寸 8 + 形 8。婦人 6 + 子ども 6。子どもは胸ダーツなし・肩ひも 1.5 cm。
#[test]
fn camisole_meta_lists_its_fields_and_rows() {
    let g = camisole_meta();
    assert_eq!(g["ja"], "キャミソール・スリップドレス");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "back_length",
            "below_waist",
            "bust_ease",
            "hip_ease",
            "seam_allowance",
            "hem_allowance",
            "cami_rise",
            "cami_dip",
            "cami_dart",
            "cami_flare",
            "cami_strap",
            "bias_cut",
            "cami_binding",
            "cami_adjuster"
        ]
    );
    let of = |n: &str| f.iter().find(|x| x["name"] == n).unwrap().clone();
    assert_eq!(of("bias_cut")["unit"], "flag");
    // 使えない欄は画面が既定を送るので、選ぶ形（バイアス裁ち）の既定は オフ
    assert_eq!(of("bias_cut")["default"], 0.0);
    // 子どもの号では金具の欄を使えなくするので（U-25）、既定は オフ
    for n in ["cami_binding", "cami_adjuster"] {
        assert_eq!(of(n)["unit"], "flag");
        assert_eq!(of(n)["default"], 0.0);
    }
    assert_eq!(of("cami_dart")["default"], 20.0);
    assert_eq!(of("cami_rise")["default"], 85.0);
    assert_eq!(of("below_waist")["default"], 200.0);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    // 婦人の号は胸ダーツの幅を変えない（既定 2 cm のまま。号の差で動くと、0 にした形のグレーディングが崩れる）
    for r in &rows[..6] {
        assert!(r["values"].get("cami_dart").is_none(), "{r}");
        assert_eq!(r["values"].as_object().unwrap().len(), 2);
    }
    for r in &rows[6..] {
        let v = &r["values"];
        assert_eq!(v["cami_strap"], 15.0, "{r}");
        assert_eq!(v["cami_dart"], 0.0);
        assert_eq!(v["cami_dip"], 20.0);
        let bl = v["back_length"].as_f64().unwrap();
        assert_eq!(
            v["cami_rise"].as_f64().unwrap(),
            pattern_core::camisole::rise_for(bl)
        );
        // 子どもの号に、ひも・リボンの欄はない（肩ひもは両端を縫い付ける）
        assert!(v.get("bias_cut").is_none());
        assert!(v.get("cami_adjuster").is_none() && v.get("cami_binding").is_none());
    }
}

/// キャミソールの縫い合わせ（仮の決め U-03・U-07・U-08）: どの号でも、前後の脇（ダーツを縫ったあと）が同じ長さで、
/// 見返しの上端は身頃の上端と同じ長さ。バイアス裁ちのスリップドレスでも同じ。注意は出ない。
#[test]
fn camisole_seams_match_in_every_size() {
    let g = camisole_meta();
    let len = |p: &Value, i: usize| p["curves"][i]["len"].as_f64().unwrap();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"bias_cut": 1.0, "cami_dart": 0.0, "bust_ease": 40.0,
                "cami_flare": 60.0, "below_waist": 600.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("camisole", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let fit = &d["fit"];
            let (sf, sb) = (
                fit["side_front"].as_f64().unwrap(),
                fit["side_back"].as_f64().unwrap(),
            );
            assert!((sf - sb).abs() < 1e-6, "{} {sf} {sb}", row["name"]);
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let by = |n: &str| parts.iter().find(|p| p["name"] == n).unwrap();
            let (f, b) = (by("CamiFront"), by("CamiBack"));
            let (ff, bf) = (by("CamiFrontFacing"), by("CamiBackFacing"));
            let dart = v["cami_dart"].as_f64().unwrap();
            // 描いた線でも: 前の脇 − ダーツ = 後ろの脇
            assert!((len(f, 0) - dart - len(b, 0)).abs() < 1e-6);
            assert!((len(f, 0) - dart - sf).abs() < 1e-6);
            let top = |p: &Value, n: usize| (1..=n).map(|i| len(p, i)).sum::<f64>();
            assert!((top(f, 5) - top(ff, 5)).abs() < 1e-6);
            assert!((top(b, 3) - top(bf, 3)).abs() < 1e-6);
            // 画面の線の長さは細かく刻んで測るので、製図の側の値とは 1 mm 未満の差
            assert!((top(f, 5) - fit["top_front"].as_f64().unwrap()).abs() < 1.0);
            assert!((len(ff, 0) - len(bf, 0)).abs() < 1e-6);
            assert_eq!(
                f["darts"].as_array().unwrap().len(),
                if dart > 0.0 { 2 } else { 0 }
            );
            // 仕上がりのバスト = バスト + ゆとり
            let want = v["bust"].as_f64().unwrap() + v["bust_ease"].as_f64().unwrap();
            assert!((fit["bust_round"].as_f64().unwrap() - want).abs() < 1e-6);
        }
    }
}

/// キャミソールの枚数と用尺（仮の決め U-10・U-14、M-08）: 身頃と見返しは 1 枚ずつ、肩ひもは 2 本、芯なし。
/// 二つ折りでは、たて地の身頃は輪か 2 層の短いほう。バイアス裁ちは輪にせず、広げた生地でも長くなる。
#[test]
fn camisole_cut_counts_and_marker() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("camisole"));
    let counts: Vec<(String, u64, bool, bool)> = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                p["cutn"][0].as_u64().unwrap(),
                p["cutn"][2].as_bool().unwrap(),
                p["fusn"].is_array(),
            )
        })
        .collect();
    let want = [
        ("CamiFront", 1, false, false),
        ("CamiBack", 1, false, false),
        ("CamiFrontFacing", 1, false, false),
        ("CamiBackFacing", 1, false, false),
        ("CamiStrap", 2, false, false),
    ];
    assert_eq!(counts.len(), want.len());
    for (c, w) in counts.iter().zip(want) {
        assert_eq!((c.0.as_str(), c.1, c.2, c.3), w);
    }
    let flat = marker(&r["parts"], 1100.0, false)["meters"]
        .as_f64()
        .unwrap();
    // 9 号・丈 20 cm: 110 cm 幅の広げた生地で 0.8 m
    assert_eq!(flat, 0.8);
    let fold = marker(&r["parts"], 1100.0, true);
    let auto: Vec<&str> = fold["auto_fold"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(
        auto.contains(&"CamiFront") && auto.contains(&"CamiBack"),
        "{auto:?}"
    );
    // バイアス裁ち: 輪にしない（二つ折りの半分の幅に入らなければ、広げて裁つ）。用尺はたて地より長い
    let rb = render_of(&draft_with(
        "camisole",
        json!({"bias_cut": 1.0, "cami_dart": 0.0}),
    ));
    for width in [1100.0, 1500.0] {
        let mb = call_json(
            json!({"op": "marker", "parts": rb["parts"], "fabric_width": width,
            "one_way": false, "folded": true}),
        );
        if mb["ok"] == true {
            for n in mb["auto_fold"].as_array().into_iter().flatten() {
                assert!(["CamiStrap"].contains(&n.as_str().unwrap()), "{n}");
            }
            for q in mb["placed"].as_array().unwrap() {
                assert_eq!(q["fold"], false, "{q}");
            }
        } else {
            assert_eq!(mb["field"], "fabric_width", "{mb}");
        }
    }
    let bias_flat = marker(&rb["parts"], 1100.0, false)["meters"]
        .as_f64()
        .unwrap();
    assert!(bias_flat > flat, "{bias_flat} {flat}");
    // どの号も、110 cm 幅・150 cm 幅の広げた生地と二つ折りに入る。バイアス裁ちのスリップドレス（丈 60 cm）は 150 cm 幅を広げて
    let g = camisole_meta();
    for row in g["sizes"].as_array().unwrap() {
        let check = |extra: Value, ways: &[(f64, bool)]| {
            let v = coat_row_values(&g, row, &extra);
            let r = render_of(&draft_with("camisole", v));
            for &(width, folded) in ways {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    meters > 0.3 && meters <= 3.5,
                    "{} {width} {folded}: {meters}",
                    row["name"]
                );
            }
        };
        check(
            json!({}),
            &[
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ],
        );
        check(
            json!({"below_waist": 600.0, "cami_flare": 60.0}),
            &[(1100.0, false), (1500.0, false), (1500.0, true)],
        );
        check(
            json!({"bias_cut": 1.0, "cami_dart": 0.0, "below_waist": 600.0, "cami_flare": 60.0}),
            &[(1500.0, false)],
        );
    }
}

/// キャミソールの決まり（仮の決め U-04）: あきがないので、かぶれないゆとりは断る。ほかのアイテムの欄は読まない。
#[test]
fn camisole_refuses_unwearable_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"bust_ease": 40.0}), "bust_ease"),
        (json!({"bias_cut": 1.0, "bust_ease": 20.0}), "bust_ease"),
        (json!({"cami_dip": 80.0}), "cami_dip"),
        (json!({"cami_dart": 40.0}), "cami_dart"),
        (
            json!({"back_length": 250.0, "cami_rise": 55.0, "cami_dip": 20.0}),
            "cami_dart",
        ),
        (json!({"cami_strap": 60.0}), "cami_strap"),
        (json!({"below_waist": 1300.0}), "below_waist"),
        (json!({"bias_cut": 2.0}), "bias_cut"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "camisole", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "camisole", "values": {"bust_ease": 40.0}}));
    assert!(r["reason"].as_str().unwrap().contains("6 cm"), "{r}");
    assert_eq!(
        draft_with("camisole", json!({"bias_cut": 1.0, "bust_ease": 40.0}))["warnings"][0]["field"],
        "cami_dart"
    );
    let base = draft_ok("camisole");
    assert_eq!(
        draft_with(
            "camisole",
            json!({"waist": 500.0, "shoulder_width": 300.0, "neck": 300.0, "facing_width": 0.0,
                "front_extension": 20.0, "seam_pocket": 1.0, "lining": 1.0, "flare": 100.0})
        ),
        base
    );
    let names: Vec<&str> = base["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "CamiFront",
            "CamiBack",
            "CamiFrontFacing",
            "CamiBackFacing",
            "CamiStrap"
        ]
    );
}

/// キャミソールの新しい欄（仮の決め U-21〜U-25）: 0 は欄を送らないのと同じ出力。選ぶと合わせの値が増え、
/// どの号でも描画・DXF・用尺・PDF まで通る。バイアステープの始末は見返しがなくなり、金具は肩ひもが長くなる。
#[test]
fn camisole_binding_and_adjuster_fields() {
    let base = draft_ok("camisole");
    let zero = draft_with(
        "camisole",
        json!({"cami_binding": 0.0, "cami_adjuster": 0.0}),
    );
    assert_eq!(base.to_string(), zero.to_string());
    for k in [
        "tape_neck",
        "tape_round",
        "adjuster_size",
        "strap_run",
        "strap_loop",
        "strap_adjust",
    ] {
        assert!(base["fit"].get(k).is_none(), "{k}");
    }
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    let b = draft_with("camisole", json!({"cami_binding": 1.0}));
    assert_eq!(names(&b), ["CamiFront", "CamiBack", "CamiStrap"]);
    assert_eq!(b["fit"]["tape_neck"], 210.0);
    assert_eq!(b["fit"]["tape_round"], 820.0);
    assert!(b["fit"].get("adjuster_size").is_none());
    // 身頃は見返しのときと同じ
    assert_eq!(b["pieces"][0], base["pieces"][0]);
    assert_eq!(b["pieces"][1], base["pieces"][1]);
    assert_eq!(b["fit"]["strap_length"], base["fit"]["strap_length"]);
    let a = draft_with("camisole", json!({"cami_adjuster": 1.0}));
    assert_eq!(names(&a).len(), 5);
    assert_eq!(
        a["pieces"].as_array().unwrap()[..4],
        base["pieces"].as_array().unwrap()[..4]
    );
    assert_eq!(a["fit"]["strap_length"], 430.0);
    assert_eq!(a["fit"]["adjuster_size"], 10.0);
    assert_eq!(a["fit"]["strap_loop"], 50.0);
    assert_eq!(a["fit"]["strap_adjust"], 60.0);
    assert!(a["fit"].get("tape_neck").is_none());
    // 2.5 cm を超える肩ひもには金具を付けない。0 か 1 だけ
    for (v, field) in [
        (
            json!({"cami_adjuster": 1.0, "cami_strap": 30.0}),
            "cami_strap",
        ),
        (json!({"cami_adjuster": 2.0}), "cami_adjuster"),
        (json!({"cami_binding": 2.0}), "cami_binding"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "camisole", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    // 見返しでは作れない「背丈が短い + 胸ダーツ」は、バイアステープの始末なら作れる
    let short =
        json!({"back_length": 250.0, "cami_rise": 55.0, "cami_dip": 20.0, "cami_binding": 1.0});
    assert_eq!(draft_with("camisole", short)["fit"]["bust_dart"], 20.0);
    // どの号 × 欄の組み合わせでも、描画・DXF・用尺・PDF まで通る
    let g = camisole_meta();
    for row in g["sizes"].as_array().unwrap() {
        for (bind, adj) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            for extra in [
                json!({}),
                json!({"bias_cut": 1.0, "cami_dart": 0.0, "below_waist": 600.0, "cami_flare": 60.0}),
            ] {
                let mut extra = extra;
                extra["cami_binding"] = json!(bind);
                extra["cami_adjuster"] = json!(adj);
                let v = coat_row_values(&g, row, &extra);
                let d = draft_with("camisole", v.clone());
                let what = format!("{} {bind} {adj}", row["name"]);
                assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{what} {d}");
                let fit = &d["fit"];
                assert_eq!(fit.get("tape_neck").is_some(), bind > 0.5, "{what}");
                assert_eq!(fit.get("adjuster_size").is_some(), adj > 0.5, "{what}");
                let r = render_of(&d);
                let parts = r["parts"].as_array().unwrap();
                assert_eq!(parts.len(), if bind > 0.5 { 3 } else { 5 }, "{what}");
                let strap = parts.iter().find(|p| p["name"] == "CamiStrap").unwrap();
                assert_eq!(strap["cutn"][0], 2);
                // 前後の脇は同じ長さのまま
                let (sf, sb) = (
                    fit["side_front"].as_f64().unwrap(),
                    fit["side_back"].as_f64().unwrap(),
                );
                assert!((sf - sb).abs() < 1e-6, "{what}");
                let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
                assert_eq!(x["ok"], true, "{what}");
                let width = if extra["bias_cut"] == 1.0 {
                    1500.0
                } else {
                    1100.0
                };
                let m = call_json(
                    json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                    "one_way": false, "folded": false}),
                );
                assert_eq!(m["ok"], true, "{what} {m}");
                let meters = m["meters"].as_f64().unwrap();
                assert!(meters > 0.2 && meters <= 3.5, "{what} {meters}");
                let p = call_json(json!({"op": "pdf", "parts": r["parts"], "counts": true}));
                assert_eq!(p["ok"], true, "{what}");
            }
        }
    }
    // 見返しがない分、用尺は増えない
    let mk = |d: &Value| {
        let r = render_of(d);
        call_json(
            json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
            "one_way": false, "folded": false}),
        )["meters"]
            .as_f64()
            .unwrap()
    };
    assert!(mk(&b) <= mk(&base), "{} {}", mk(&b), mk(&base));
}

/// 巻きスカートの新しい欄（仮の決め A-17〜A-20）: 0 は欄を送らないのと同じ出力。値を入れると合わせの値が増え、
/// 描画・DXF・用尺まで通る。
#[test]
fn wrap_lap_and_round_fields() {
    let base = draft_ok("wrap");
    let zero = draft_with("wrap", json!({"wrap_lap": 0.0, "wrap_round": 0.0}));
    assert_eq!(base.to_string(), zero.to_string());
    for k in [
        "wrap_ext_darts",
        "wrap_round_arc",
        "wrap_round_hem",
        "wrap_round_tape",
    ] {
        assert!(base["fit"].get(k).is_none(), "{k}");
    }
    let g = call_json(json!({"op": "meta"}))["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "wrap")
        .unwrap()
        .clone();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        for extra in [
            json!({"wrap_lap": 120.0}),
            json!({"wrap_lap": 280.0, "wrap_tie": 1.0}),
            json!({"wrap_round": 50.0, "seam_pocket": 1.0}),
            json!({"wrap_lap": 250.0, "wrap_round": 60.0, "wrap_tie": 1.0}),
        ] {
            let mut v = row["values"].clone();
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let d = draft_with("wrap", v);
            let fit = |k: &str| d["fit"][k].as_f64().unwrap();
            let name = format!("{} {extra}", row["name"]);
            if let Some(l) = extra["wrap_lap"].as_f64() {
                assert!((2.0 * fit("wrap_reach") - l).abs() < 1e-9, "{name}");
                assert!(d["fit"]["wrap_ext_darts"].as_u64().unwrap() <= 2, "{name}");
            }
            assert!(
                (fit("band_length")
                    - (2.0 * (fit("waist_seam_front") + fit("waist_seam_ext"))
                        + fit("waist_seam_back")))
                .abs()
                    < 1e-6,
                "{name}"
            );
            let round = extra.get("wrap_round").is_some();
            assert_eq!(d["fit"].get("wrap_round_arc").is_some(), round, "{name}");
            let r = render_of(&d);
            let front = r["parts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == "WrapFront")
                .unwrap();
            assert_eq!(
                front["curves"].as_array().unwrap().len(),
                if round { 6 } else { 5 },
                "{name}"
            );
            // 裁ち切り線は自分と交わらず、出来上がり線より大きい
            let pts = |k: &str| -> Vec<(f64, f64)> {
                front[k]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
                    .collect()
            };
            let (cut, st) = (pts("cut"), pts("stitch"));
            assert!(!geom::self_intersects(&cut), "{name}");
            assert!(
                geom::signed_area(&cut).abs() > geom::signed_area(&st).abs(),
                "{name}"
            );
            let x = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
            assert_eq!(x["ok"], true, "{name}");
            let mk = call_json(
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1500.0, "one_way": false}),
            );
            assert_eq!(mk["ok"], true, "{name}: {mk}");
            let has_tie = d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "WrapTieLong");
            assert_eq!(has_tie, !kid && extra.get("wrap_tie").is_some(), "{name}");
        }
    }
    // 範囲の外はエラー（欄の名前つき）。狭い重なりは注意
    for (v, field) in [
        (json!({"wrap_lap": 50.0}), "wrap_lap"),
        (json!({"wrap_lap": 600.0}), "wrap_lap"),
        (json!({"wrap_lap": -10.0}), "wrap_lap"),
        (json!({"wrap_round": 20.0}), "wrap_round"),
        (json!({"wrap_round": 200.0}), "wrap_round"),
        (json!({"wrap_lap": 100.0, "wrap_round": 45.0}), "wrap_round"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "wrap", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}");
        assert!(r["reason"].as_str().unwrap().contains("cm"), "{r}");
    }
    let w = draft_with("wrap", json!({"wrap_lap": 120.0}));
    assert_eq!(w["warnings"][0]["field"], "wrap_lap");
    assert!(
        draft_with("wrap", json!({"wrap_lap": 200.0}))["warnings"]
            .as_array()
            .is_none_or(|a| a.is_empty())
    );
}

/// 前あきのワンピース（仮の決め B-37〜B-41）: 持ち出し 0 は今までと同じ。持ち出しを入れると前スカートが半分 2 枚になり、
/// ボタンはウエストの縫い目をはさんで同じ間隔で裾の手前まで続く。全部の号 × 欄の組み合わせで描画・DXF・用尺・PDF まで。
#[test]
fn dress_front_opening_fields() {
    let base = draft_ok("dress");
    let zero = draft_with("dress", json!({"front_extension": 0.0, "buttons": 6.0}));
    assert_eq!(base.to_string(), zero.to_string());
    for k in ["dress_button_pitch", "dress_buttons", "dress_ext"] {
        assert!(base["fit"].get(k).is_none(), "{k}");
    }
    let piece = |d: &Value, n: &str| -> Option<Value> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    // ボタンの印（前中心の外 2 mm から内へ 12 mm の横線）の高さ。`cf` は前中心の x
    let buttons = |p: &Value, cf: f64| -> Vec<f64> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 2)
            .filter(|q| {
                let (a, b) = (&q["pts"][0], &q["pts"][1]);
                (a[0].as_f64().unwrap() - (cf - 2.0)).abs() < 1e-6
                    && (b[0].as_f64().unwrap() - (cf + 10.0)).abs() < 1e-6
                    && a[1] == b[1]
            })
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect()
    };
    let notch_n = |p: &Value| {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let xs = |p: &Value| -> (f64, f64) {
        let mut r = (f64::MAX, f64::MIN);
        for q in p["paths"].as_array().unwrap() {
            if q["role"] == "Stitch" {
                for c in q["pts"].as_array().unwrap() {
                    let x = c[0].as_f64().unwrap();
                    r = (r.0.min(x), r.1.max(x));
                }
            }
        }
        r
    };
    let d = draft_with("dress", json!({"front_extension": 15.0}));
    assert!(piece(&d, "DressFrontSkirt").is_none());
    let (fb, fs, bs, sf) = (
        piece(&d, "FrontBodice").unwrap(),
        piece(&d, "DressFrontSkirtHalf").unwrap(),
        piece(&d, "DressBackSkirt").unwrap(),
        piece(&d, "DressSkirtFacing").unwrap(),
    );
    let fl = piece(&d, "FrontFacingLong").unwrap();
    // 既定は身頃 4 個・9 号でスカート 5 個、間隔 8.76 cm
    assert_eq!(d["fit"]["dress_buttons"], json!([4, 5]));
    let pitch = d["fit"]["dress_button_pitch"].as_f64().unwrap();
    assert!((pitch - 87.58).abs() < 0.01, "{pitch}");
    let (by, sy) = (buttons(&fb, 0.0), buttons(&fs, 15.0));
    assert_eq!((by.len(), sy.len()), (4, 5));
    // 身頃のウエスト（前端の下の端）とスカートの上端をつなぐと、縫い目をはさんで同じ間隔
    let waist = fb["paths"][0]["pts"][0][1].as_f64().unwrap();
    let top = fs["paths"][0]["pts"][2][1].as_f64().unwrap();
    let mut down: Vec<f64> = by.iter().map(|y| waist - y).collect();
    down.extend(sy.iter().map(|y| top - y));
    for w in down.windows(2) {
        assert!((w[1] - w[0] - pitch).abs() < 1e-6, "{down:?}");
    }
    assert!((down[3] + 0.5 * pitch).abs() < 1e-6 && (down[4] - 0.5 * pitch).abs() < 1e-6);
    // いちばん下のボタンは裾から 15 cm 以上
    assert!(600.0 - down[down.len() - 1] >= 150.0);
    // 前スカートの上辺 = 持ち出し +（前身頃の縫い目 − 持ち出し）× ギャザー
    let fh = d["fit"]["waist_seam_front"].as_f64().unwrap();
    let (x0, x1) = xs(&fs);
    assert!((x1 - x0 - (15.0 + (fh - 15.0) * 1.8)).abs() < 1e-6);
    // 持ち出しを除いた前身頃の縫い目は、後ろファスナーのときの前の半身と同じ
    let fh0 = base["fit"]["waist_seam_front"].as_f64().unwrap();
    assert!((fh - 15.0 - fh0).abs() < 1e-6);
    // スカートの見返しの幅 = 身頃の前見返しのウエストの幅
    let (fx0, fx1) = xs(&sf);
    let flx = {
        let bottom = fl["paths"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|q| q["role"] == "Stitch")
            .unwrap()["pts"]
            .as_array()
            .unwrap()
            .clone();
        let (a, z) = (&bottom[0], &bottom[bottom.len() - 1]);
        a[0].as_f64().unwrap() - z[0].as_f64().unwrap()
    };
    assert!((fx1 - fx0 - 65.0).abs() < 0.5 && (fx1 - fx0) >= flx - 1e-6);
    // 後ろスカートは後ろファスナーのときと同じ幅で、あき止まりの印がない
    let bs0 = piece(&base, "DressBackSkirt").unwrap();
    let (w, w0) = (xs(&bs), xs(&bs0));
    assert!(((w.1 - w.0) - (w0.1 - w0.0)).abs() < 1e-6);
    assert_eq!(notch_n(&bs) + 1, notch_n(&bs0));
    // 身頃のボタンの数を変えると間隔とスカートの数が変わる
    let d6 = draft_with("dress", json!({"front_extension": 15.0, "buttons": 6.0}));
    assert_eq!(d6["fit"]["dress_buttons"][0], 6);
    assert!(d6["fit"]["dress_button_pitch"].as_f64().unwrap() < pitch);
    assert!(d6["fit"]["dress_buttons"][1].as_u64().unwrap() > 5);
    // 見返しを作らないとスカートの見返しもない
    let nf = draft_with(
        "dress",
        json!({"front_extension": 15.0, "facing_width": 0.0}),
    );
    assert!(piece(&nf, "DressSkirtFacing").is_none() && piece(&nf, "FrontFacingLong").is_none());
    // 一緒に使えない欄
    for (v, field) in [
        (json!({"front_extension": 15.0, "lining": 1.0}), "lining"),
        (
            json!({"front_extension": 15.0, "bow_tie": 500.0}),
            "bow_tie",
        ),
        (
            json!({"front_extension": 15.0, "neck_square": 60.0}),
            "neck_square",
        ),
        (
            json!({"front_extension": 15.0, "buttons": 8.0, "neck_v": 80.0}),
            "buttons",
        ),
        (json!({"front_extension": 15.0, "buttons": 1.0}), "buttons"),
        (json!({"front_extension": 15.0, "buttons": 9.0}), "buttons"),
        (json!({"front_extension": 5.0}), "front_extension"),
        (json!({"front_extension": 35.0}), "front_extension"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "dress", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    // 全部の号 × 欄の組み合わせ
    let m = call_json(json!({"op": "meta"}));
    let rows = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "dress")
        .unwrap()["sizes"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows.len(), 12);
    for row in &rows {
        // 子どもの号はスカートが短いので、広がりは丈の 1/4（上限は丈の 3 割）
        let len = row["values"]["skirt_length"].as_f64().unwrap_or(600.0);
        let fl = (0.25 * len).round();
        let plain = if fl >= 150.0 { 1.0 } else { 1.5 };
        for extra in [
            json!({}),
            json!({"front_extension": 20.0, "skirt_flare": fl, "seam_pocket": 1.0, "sash": 1.0}),
            json!({"dress_sleeveless": 1.0, "skirt_flare": fl, "skirt_gather": plain}),
            json!({"neck_v": 30.0, "pocket_width": 100.0, "pocket_depth": 110.0, "buttons": 3.0}),
        ] {
            let mut v = row["values"].clone();
            v["front_extension"] = json!(15.0);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let what = format!("{} {extra}", row["label"]);
            let d = draft_with("dress", v);
            assert!(d["warnings"].as_array().unwrap().is_empty(), "{what}: {d}");
            let p = d["fit"]["dress_button_pitch"].as_f64().unwrap();
            assert!(p >= 40.0, "{what}: {p}");
            let (nb, ns) = (
                d["fit"]["dress_buttons"][0].as_u64().unwrap() as usize,
                d["fit"]["dress_buttons"][1].as_u64().unwrap() as usize,
            );
            let ext = d["fit"]["dress_ext"].as_f64().unwrap();
            let (fb, fs) = (
                piece(&d, "FrontBodice").unwrap(),
                piece(&d, "DressFrontSkirtHalf").unwrap(),
            );
            assert_eq!(buttons(&fb, 0.0).len(), nb, "{what}");
            assert_eq!(buttons(&fs, ext).len(), ns, "{what}");
            assert!(ns >= 1, "{what}");
            // 前端はまっすぐ（前スカートのいちばん左が x = 0、身頃は −持ち出し）
            assert!((xs(&fs).0).abs() < 1e-9 && (xs(&fb).0 + ext).abs() < 1e-9);
            let r = render_of(&d);
            for q in [
                json!({"op": "dxf", "parts": r["parts"], "counts": true}),
                json!({"op": "pdf", "parts": r["parts"], "counts": true}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "fusible": true}),
            ] {
                let o = call_json(q.clone());
                assert_eq!(o["ok"], true, "{what} {}: {o}", q["op"]);
            }
        }
    }
    // 裁つ枚数と芯: 前スカートの半分とスカートの見返しは左右 2 枚、見返しには芯
    let r = render_of(&d);
    let dx = call_json(json!({"op": "dxf", "parts": r["parts"], "counts": true}));
    let text = dx["dxf"].as_str().unwrap();
    assert!(text.contains("CUT 2 (1 PAIR) / FUSE 2"), "no fused pair");
}

/// ワンピースの衿（仮の決め B-42〜B-46）: 前あきのワンピースに、シャツカラー（台衿つき）・フラットカラー・スタンドカラーの
/// どれか 1 つ。選ばなければ今までと同じ。衿は身頃原型の衿つきのアイテムと同じ作り。全部の号で描画・DXF・用尺・PDF まで。
#[test]
fn dress_collar_fields() {
    let piece = |d: &Value, n: &str| -> Option<Value> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    // ボタンの印（前中心の外 2 mm から内へ 12 mm の横線）の高さ（上から）
    let buttons = |p: &Value| -> Vec<f64> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 2)
            .filter(|q| {
                let (a, b) = (&q["pts"][0], &q["pts"][1]);
                (a[0].as_f64().unwrap() + 2.0).abs() < 1e-6
                    && (b[0].as_f64().unwrap() - 10.0).abs() < 1e-6
                    && a[1] == b[1]
            })
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect()
    };
    let width = |p: &Value| -> f64 {
        let b = bbox(
            &p["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|q| q["role"] == "Stitch")
                .flat_map(|q| pts(&q["pts"]))
                .collect::<Vec<_>>(),
        );
        b[2] - b[0]
    };
    // 衿を選ばなければ、衿の大きさの欄を変えても今までと同じ（後ろファスナーでも前あきでも）
    for open in [json!({}), json!({"front_extension": 15.0})] {
        let base = draft_with("dress", open.clone());
        let mut v = open.clone();
        for (k, x) in [
            ("shirt_collar", 0.0),
            ("flat_collar_width", 0.0),
            ("collar_height", 0.0),
            ("stand_height", 35.0),
            ("shirt_collar_width", 50.0),
            ("point_length", 80.0),
            ("collar_drop", 30.0),
            ("collar_rise", 10.0),
        ] {
            v[k] = json!(x);
        }
        assert_eq!(base.to_string(), draft_with("dress", v).to_string());
        assert!(base["fit"].get("dress_collar").is_none());
    }
    let open = draft_with("dress", json!({"front_extension": 15.0}));
    // ---- シャツカラー（B-42・B-43）
    let d = draft_with(
        "dress",
        json!({"front_extension": 15.0, "shirt_collar": 1.0}),
    );
    assert_eq!(d["fit"]["dress_collar"], "shirt");
    assert_eq!(
        names(&d),
        [
            "FrontBodice",
            "BackBodice",
            "Sleeve",
            "CollarStand",
            "ShirtCollar",
            "FrontFacingLong",
            "DressFrontSkirtHalf",
            "DressBackSkirt",
            "DressSkirtFacing"
        ]
    );
    // 台衿と上衿は、同じ寸法の「身頃原型＋袖＋シャツカラー」のものと同じ大きさ（同じ作り）
    let g = call_json(json!({"op": "meta"}))["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "dress")
        .unwrap()
        .clone();
    let mut sv = json!({});
    for f in g["fields"].as_array().unwrap() {
        sv[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    sv["front_extension"] = json!(15.0);
    sv["buttons"] = json!(5.0);
    let s = draft_with("bodice_sleeve_shirt", sv);
    for n in ["CollarStand", "ShirtCollar"] {
        let (a, b) = (width(&piece(&d, n).unwrap()), width(&piece(&s, n).unwrap()));
        assert!((a - b).abs() < 1e-6, "{n}: {a} {b}");
    }
    // いちばん上のボタンは台衿（高さ 3 cm のまん中）。そこから身頃・スカートまで同じ間隔で、ウエストの縫い目は 2 個のまん中
    assert_eq!(d["fit"]["dress_buttons"], json!([4, 6]));
    let pitch = d["fit"]["dress_button_pitch"].as_f64().unwrap();
    let fb = piece(&d, "FrontBodice").unwrap();
    let by = buttons(&fb);
    assert_eq!(by.len(), 4);
    let waist = fb["paths"][0]["pts"][0][1].as_f64().unwrap();
    // 衿ぐりの前中心の高さ: 衿なしの前あきの 1 個目は衿ぐりから 1.5 cm 下
    let neck = buttons(&piece(&open, "FrontBodice").unwrap())
        .iter()
        .copied()
        .fold(f64::MIN, f64::max)
        + 15.0;
    assert!((neck + 15.0 - by[0] - pitch).abs() < 1e-6, "{neck} {by:?}");
    for w in by.windows(2) {
        assert!((w[0] - w[1] - pitch).abs() < 1e-6, "{by:?}");
    }
    assert!((by[3] - waist - 0.5 * pitch).abs() < 1e-6);
    assert!((pitch - (neck + 15.0 - waist) / 4.5).abs() < 1e-6);
    // 台衿を高くすると、その半分だけボタンの始まりが上がる
    let d4 = draft_with(
        "dress",
        json!({"front_extension": 15.0, "shirt_collar": 1.0, "stand_height": 40.0, "shirt_collar_width": 55.0}),
    );
    let p4 = d4["fit"]["dress_button_pitch"].as_f64().unwrap();
    assert!((p4 - (neck + 20.0 - waist) / 4.5).abs() < 1e-6);
    // ---- フラットカラー（B-44）: 衿は「身頃原型＋袖＋フラットカラー」と同じ。ボタンは衿なしの前あきと同じ
    let f = draft_with(
        "dress",
        json!({"front_extension": 15.0, "flat_collar_width": 60.0}),
    );
    assert_eq!(f["fit"]["dress_collar"], "flat");
    assert!(piece(&f, "FlatCollar").is_some() && piece(&f, "BackFacing").is_some());
    assert_eq!(f["fit"]["dress_buttons"], open["fit"]["dress_buttons"]);
    assert_eq!(
        piece(&f, "FrontBodice").unwrap().to_string(),
        piece(&open, "FrontBodice").unwrap().to_string()
    );
    // ---- スタンドカラー（B-44）: 付け線の長さを衿ぐりに合わせる（差 1 mm 以内）
    let st = draft_with(
        "dress",
        json!({"front_extension": 15.0, "collar_height": 35.0}),
    );
    assert_eq!(st["fit"]["dress_collar"], "stand");
    assert!(piece(&st, "Collar").is_some());
    assert!(st["fit"]["collar_residual"].as_f64().unwrap().abs() < 1.0);
    assert_eq!(
        piece(&st, "FrontBodice").unwrap().to_string(),
        piece(&open, "FrontBodice").unwrap().to_string()
    );
    // ---- 一緒に使えない欄（B-46）
    for (v, field) in [
        (json!({"shirt_collar": 1.0}), "shirt_collar"),
        (json!({"flat_collar_width": 60.0}), "flat_collar_width"),
        (json!({"collar_height": 35.0}), "collar_height"),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "flat_collar_width": 60.0}),
            "flat_collar_width",
        ),
        (
            json!({"front_extension": 15.0, "flat_collar_width": 60.0, "collar_height": 35.0}),
            "collar_height",
        ),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "neck_v": 30.0}),
            "neck_v",
        ),
        (
            json!({"front_extension": 15.0, "flat_collar_width": 60.0, "neck_wide": 20.0}),
            "neck_wide",
        ),
        (
            json!({"front_extension": 15.0, "collar_height": 35.0, "neck_v_back": 30.0}),
            "neck_v_back",
        ),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "lining": 1.0}),
            "lining",
        ),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "bow_tie": 500.0}),
            "bow_tie",
        ),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "stand_height": 50.0}),
            "stand_height",
        ),
        (
            json!({"front_extension": 15.0, "flat_collar_width": 30.0}),
            "flat_collar_width",
        ),
        (
            json!({"front_extension": 15.0, "collar_height": 10.0}),
            "collar_height",
        ),
        (
            json!({"front_extension": 15.0, "shirt_collar": 1.0, "buttons": 8.0}),
            "buttons",
        ),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "dress", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    // ---- 全部の号 × 衿: 注意なし・パーツが重ならない・描画から用尺まで
    let rows = g["sizes"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 12);
    for row in &rows {
        let kid = row["table"] == "k";
        let len = row["values"]["skirt_length"].as_f64().unwrap_or(600.0);
        let fl = (0.25 * len).round();
        for extra in [
            json!({"shirt_collar": 1.0}),
            json!({"shirt_collar": 1.0, "buttons": 3.0, "dress_sleeveless": 1.0, "skirt_flare": fl, "seam_pocket": 1.0}),
            json!({"shirt_collar": 1.0, "front_extension": 20.0, "sash": 1.0, "chest_pocket": 1.0}),
            json!({"flat_collar_width": if kid { 50.0 } else { 60.0 }, "puff_sleeve": 1.0}),
            json!({"collar_height": if kid { 25.0 } else { 35.0 }, "facing_width": 0.0}),
        ] {
            let mut v = row["values"].clone();
            v["front_extension"] = json!(15.0);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let what = format!("{} {extra}", row["label"]);
            let d = draft_with("dress", v);
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{what}: {}",
                d["warnings"]
            );
            assert!(
                d["fit"]["dress_button_pitch"].as_f64().unwrap() >= 40.0,
                "{what}"
            );
            let fb = piece(&d, "FrontBodice").unwrap();
            assert_eq!(
                buttons(&fb).len() as u64,
                d["fit"]["dress_buttons"][0].as_u64().unwrap(),
                "{what}"
            );
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{what}: {r}");
            let parts = r["parts"].as_array().unwrap();
            let bb: Vec<[f64; 4]> = parts.iter().map(|p| bbox(&pts(&p["cut"]))).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                            || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0,
                        "{what}: {} と {} が重なる",
                        parts[i]["name"],
                        parts[j]["name"]
                    );
                }
            }
            // 衿のパーツは 2 枚（表衿・裏衿）で、接着芯つき
            for p in parts {
                if matches!(
                    p["name"].as_str().unwrap(),
                    "CollarStand" | "ShirtCollar" | "FlatCollar" | "Collar"
                ) {
                    assert_eq!(p["cutn"][0], 2, "{what} {}", p["name"]);
                    assert!(
                        p["fusn"][0].as_u64().unwrap_or(0) >= 1,
                        "{what} {}",
                        p["name"]
                    );
                }
            }
            for q in [
                json!({"op": "dxf", "parts": r["parts"], "counts": true}),
                json!({"op": "pdf", "parts": r["parts"], "counts": true}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "fusible": true}),
            ] {
                let o = call_json(q.clone());
                assert_eq!(o["ok"], true, "{what} {}: {o}", q["op"]);
            }
        }
    }
}

/// 閉じた折れ線 `a` と `b` の辺が交わるか（端で触れるだけは数えない）。
fn crosses(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let seg = |c: &[(f64, f64)], i: usize| (c[i], c[(i + 1) % c.len()]);
    (0..a.len()).any(|i| {
        let (p, q) = seg(a, i);
        (0..b.len()).any(|j| {
            let (r, t) = seg(b, j);
            side(p, q, r) * side(p, q, t) < -1e-9 && side(r, t, p) * side(r, t, q) < -1e-9
        })
    })
}

/// 点 `q` が閉じた折れ線 `c` の中にあるか。
fn inside_poly(c: &[(f64, f64)], q: (f64, f64)) -> bool {
    let mut odd = false;
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            odd = !odd;
        }
    }
    odd
}

/// 切り替えなしのシャツワンピース（仮の決め B-47〜B-50）: シャツカラーのアイテムの欄「シャツワンピースにする」と
/// 「脇スリットの長さ」。入れなければ今までと同じ。入れると丈を 90 cm まで伸ばせ、ボタンは台衿から同じ間隔で
/// 裾の 15 cm 上まで、両脇の裾にスリット。
#[test]
fn shirt_dress_fields() {
    const ID: &str = "bodice_sleeve_shirt";
    let piece = |d: &Value, n: &str| -> Value {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
            .unwrap_or_else(|| panic!("{n} がない"))
    };
    // ボタンの印（前中心の外 2 mm から内へ 12 mm の横線）の高さ（上から）
    let buttons = |p: &Value| -> Vec<f64> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 2)
            .filter(|q| {
                let (a, b) = (&q["pts"][0], &q["pts"][1]);
                (a[0].as_f64().unwrap() + 2.0).abs() < 1e-6
                    && (b[0].as_f64().unwrap() - 10.0).abs() < 1e-6
                    && a[1] == b[1]
            })
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect()
    };
    let stitch = |p: &Value| -> Vec<Vec<(f64, f64)>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(|q| pts(&q["pts"]))
            .collect()
    };
    let notches = |p: &Value| -> usize {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch")
            .count()
    };
    let err = |v: Value| -> (String, String) {
        let r = call_json(json!({"op": "draft", "garment": ID, "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        (
            r["field"].as_str().unwrap().to_string(),
            r["reason"].as_str().unwrap().to_string(),
        )
    };
    // ---- 欄: シャツカラーのアイテムにだけあり、既定は 0（チェックと長さ）
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let fs = g["fields"].as_array().unwrap();
        let f = |n: &str| fs.iter().find(|f| f["name"] == n);
        if g["id"] == ID {
            let (a, b) = (f("shirt_dress").unwrap(), f("shirt_side_slit").unwrap());
            assert_eq!((&a["default"], &a["unit"]), (&json!(0.0), &json!("flag")));
            assert_eq!((&b["default"], &b["unit"]), (&json!(0.0), &json!("mm")));
            assert_eq!(
                (&a["group"], &b["group"]),
                (&json!("length"), &json!("length"))
            );
        } else {
            assert!(
                f("shirt_dress").is_none() && f("shirt_side_slit").is_none(),
                "{}",
                g["id"]
            );
        }
    }
    // ---- 入れなければ今までと同じ（0 を送っても、送らなくても）
    for base in [
        json!({}),
        json!({"below_waist": 400.0, "buttons": 8.0}),
        json!({"below_waist": 250.0, "dartless": 1.0, "shirt_yoke": 70.0, "shirttail": 60.0, "front_placket": 1.0}),
    ] {
        let mut v = base.clone();
        v["shirt_dress"] = json!(0.0);
        v["shirt_side_slit"] = json!(0.0);
        assert_eq!(
            draft_with(ID, base.clone()).to_string(),
            draft_with(ID, v).to_string(),
            "{base}"
        );
    }
    // 入れなければ丈は 40 cm まで（長くする方法を言って止める）。入れても 90 cm まで、丈 0 では使えない
    let (f, why) = err(json!({"below_waist": 600.0}));
    assert_eq!(f, "below_waist");
    assert!(
        why.contains("シャツワンピースにする") && why.contains("90 cm"),
        "{why}"
    );
    assert_eq!(err(json!({"shirt_dress": 1.0})).0, "below_waist");
    assert_eq!(
        err(json!({"shirt_dress": 1.0, "below_waist": 910.0})).0,
        "below_waist"
    );
    assert_eq!(err(json!({"below_waist": 910.0})).0, "below_waist");
    // ---- 40 cm までの丈で入れると、変わるのは前身頃のボタンの印だけ（輪郭・ほかのパーツは同じ）
    let off = draft_with(ID, json!({"below_waist": 400.0, "buttons": 7.0}));
    let on = draft_with(
        ID,
        json!({"below_waist": 400.0, "buttons": 7.0, "shirt_dress": 1.0}),
    );
    assert!(off["fit"]["shirt_dress_pitch"].is_null());
    for (a, b) in off["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .zip(on["pieces"].as_array().unwrap())
    {
        assert_eq!(a["name"], b["name"]);
        if a["name"] == "FrontBodice" {
            assert_eq!(stitch(a), stitch(b));
            assert_eq!(buttons(a).len(), 7);
            assert_eq!(buttons(b).len(), 7);
            assert_ne!(buttons(a), buttons(b));
        } else {
            assert_eq!(a.to_string(), b.to_string(), "{}", a["name"]);
        }
    }
    // ---- ボタン（B-48）: いちばん上は台衿（高さのまん中）。そこから同じ間隔で、いちばん下は裾の 15 cm 上
    // 衿ぐりの前中心の高さは、今までのシャツの 1 個目（衿ぐりから 6 cm 下）から、裾は前端の下の端から読む
    let neck = buttons(&piece(&off, "FrontBodice"))[0] + 60.0;
    for (below, n, stand) in [(600.0, 9, 30.0), (900.0, 14, 35.0), (300.0, 5, 25.0)] {
        let d = draft_with(
            ID,
            json!({"shirt_dress": 1.0, "below_waist": below, "buttons": n, "stand_height": stand}),
        );
        let fb = piece(&d, "FrontBodice");
        let ys = buttons(&fb);
        let hem = stitch(&fb)[0][0].1;
        let top = neck + 0.5 * stand;
        let p = d["fit"]["shirt_dress_pitch"].as_f64().unwrap();
        assert_eq!(d["fit"]["shirt_dress_buttons"], n);
        assert_eq!(ys.len(), n as usize, "{below}");
        assert!(
            (p - (top - hem - 150.0) / n as f64).abs() < 1e-6,
            "{below}: {p}"
        );
        assert!((top - ys[0] - p).abs() < 1e-6, "{below}");
        assert!(
            ys.windows(2).all(|w| (w[0] - w[1] - p).abs() < 1e-6),
            "{below}"
        );
        assert!((ys[ys.len() - 1] - hem - 150.0).abs() < 1e-6, "{below}");
        assert!(
            d["warnings"].as_array().unwrap().is_empty(),
            "{}",
            d["warnings"]
        );
    }
    // 9 号・丈 60 cm・9 個で 8.7 cm
    let d9 = draft_with(
        ID,
        json!({"shirt_dress": 1.0, "below_waist": 600.0, "buttons": 9.0}),
    );
    assert!((d9["fit"]["shirt_dress_pitch"].as_f64().unwrap() - 87.4).abs() < 0.1);
    // 数の範囲は 2〜14。狭すぎる間隔（4 cm 未満）は止め、広すぎる間隔（12 cm 超）は注意
    for bad in [1.0, 15.0] {
        assert_eq!(
            err(json!({"shirt_dress": 1.0, "below_waist": 600.0, "buttons": bad})).0,
            "buttons"
        );
    }
    assert_eq!(
        err(json!({"shirt_dress": 1.0, "below_waist": 100.0, "buttons": 9.0})).0,
        "buttons"
    );
    let wide = draft_with(
        ID,
        json!({"shirt_dress": 1.0, "below_waist": 900.0, "buttons": 5.0}),
    );
    assert!(
        wide["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["field"] == "buttons"),
        "{}",
        wide["warnings"]
    );
    // ---- 脇スリット（B-49）: 前後の身頃の脇にスリット止まりの合印が 1 本ずつ。出来上がり線は変わらない
    // （後ろ身頃と右の列は、脇の見返しの分だけ右へずれる）。ヨークで切った後ろ身頃でも同じ
    for extra in [
        json!({}),
        json!({"shirt_yoke": 70.0, "back_pleat": 20.0}),
        json!({"shirt_yoke": 70.0, "back_pleat": 20.0, "back_fold": 1.0, "front_yoke": 25.0, "front_placket": 1.0, "dartless": 1.0}),
    ] {
        let mut v = json!({"shirt_dress": 1.0, "below_waist": 600.0, "buttons": 9.0});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        let plain = draft_with(ID, v.clone());
        v["shirt_side_slit"] = json!(150.0);
        let slit = draft_with(ID, v.clone());
        for name in ["FrontBodice", "BackBodice"] {
            let (a, b) = (piece(&plain, name), piece(&slit, name));
            assert_eq!(notches(&b), notches(&a) + 1, "{extra} {name}");
            let (sa, sb) = (stitch(&a), stitch(&b));
            let dx = sb[0][0].0 - sa[0][0].0;
            assert_eq!(
                dx,
                if name == "BackBodice" { 50.0 } else { 0.0 },
                "{extra} {name}"
            );
            for (qa, qb) in sa.iter().zip(&sb) {
                assert_eq!(qa.len(), qb.len());
                for (x, y) in qa.iter().zip(qb) {
                    assert!((y.0 - x.0 - dx).abs() < 1e-9 && (y.1 - x.1).abs() < 1e-9);
                }
            }
            // 裁ち線は脇で見返しの幅（4 cm）+ 縫い代だけ外へ出る
            let cut = |d: &Value| -> f64 {
                let r = render_of(d);
                let p = r["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["name"] == name)
                    .unwrap()
                    .clone();
                let b = bbox(&pts(&p["cut"]));
                b[2] - b[0]
            };
            assert!(
                (cut(&slit) - cut(&plain) - 40.0).abs() < 1e-6,
                "{extra} {name}"
            );
        }
        assert!(slit["warnings"].as_array().unwrap().is_empty());
    }
    // スリットの決まり: シャツワンピースにしたときだけ、裾のカーブとは一緒に使えない、10〜40 cm で
    // 止まりは腰の高さの 9 cm 下まで（丈 60 cm で 31 cm まで、丈 38 cm では作れない）
    for (v, why) in [
        (
            json!({"below_waist": 400.0, "shirt_side_slit": 100.0}),
            "シャツワンピースにする",
        ),
        (
            json!({"shirt_dress": 1.0, "below_waist": 600.0, "shirttail": 60.0, "shirt_side_slit": 150.0}),
            "裾のカーブ",
        ),
        (
            json!({"shirt_dress": 1.0, "below_waist": 600.0, "shirt_side_slit": 50.0}),
            "10〜31",
        ),
        (
            json!({"shirt_dress": 1.0, "below_waist": 600.0, "shirt_side_slit": 320.0}),
            "10〜31",
        ),
        (
            json!({"shirt_dress": 1.0, "below_waist": 380.0, "shirt_side_slit": 100.0}),
            "39 cm 以上",
        ),
    ] {
        let (f, reason) = err(v.clone());
        assert_eq!(f, "shirt_side_slit", "{v}");
        assert!(reason.contains(why), "{v}: {reason}");
    }
    assert!(
        draft_with(
            ID,
            json!({"shirt_dress": 1.0, "below_waist": 600.0, "buttons": 9.0, "shirt_side_slit": 310.0})
        )["warnings"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // ---- 全部の号（婦人 6・紳士 5・子ども 6）× 欄の組み合わせ: 注意なし・パーツが重ならない・描画から用尺まで
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == ID)
        .unwrap()
        .clone();
    let rows = g["sizes"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 17);
    for row in &rows {
        let kid = row["table"] == "k";
        // 子どもの丈は身長 × 0.28（完成形と同じ、B-50）。脇スリットは丈が 39 cm 以上のときだけ
        let below = if kid {
            (0.28 * row["name"].as_str().unwrap().parse::<f64>().unwrap() * 10.0 / 5.0).round()
                * 5.0
        } else {
            600.0
        };
        let n = if kid { 6.0 } else { 9.0 };
        let slit = if below >= 390.0 { 100.0 } else { 0.0 };
        for extra in [
            json!({"shirttail": 0.0}),
            json!({"shirttail": 0.0, "shirt_side_slit": slit, "dartless": 1.0, "shirt_yoke": if kid { 50.0 } else { 70.0 }, "back_pleat": 20.0, "chest_pocket": 1.0}),
            json!({"shirttail": 0.0, "shirt_side_slit": slit, "shirt_yoke": 0.0, "front_yoke": 0.0, "back_pleat": 0.0, "back_fold": 0.0, "facing_width": 0.0, "front_placket": 0.0}),
            json!({"shirttail": 40.0, "dartless": 1.0, "button_down": 1.0}),
        ] {
            let mut v = row["values"].clone();
            v["shirt_dress"] = json!(1.0);
            v["below_waist"] = json!(below);
            v["buttons"] = json!(n);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let what = format!("{} {extra}", row["label"]);
            let d = draft_with(ID, v);
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{what}: {}",
                d["warnings"]
            );
            let p = d["fit"]["shirt_dress_pitch"].as_f64().unwrap();
            assert!((40.0..=120.0).contains(&p), "{what}: {p}");
            assert_eq!(
                buttons(&piece(&d, "FrontBodice")).len(),
                n as usize,
                "{what}"
            );
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{what}: {r}");
            let parts = r["parts"].as_array().unwrap();
            // 裁ち線どうしが重ならない。囲む四角が重なるだけのとき（丈を伸ばした後ろ身頃の腰の出の上に袖が並ぶ。
            // 今までの腰丈のシャツでも 11 号から上で同じ）は、線が交わらず、互いの中に入っていないことを見る
            let cuts: Vec<Vec<(f64, f64)>> = parts.iter().map(|p| pts(&p["cut"])).collect();
            let bb: Vec<[f64; 4]> = cuts.iter().map(|c| bbox(c)).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    if a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                        || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0
                    {
                        continue;
                    }
                    assert!(
                        !crosses(&cuts[i], &cuts[j])
                            && !inside_poly(&cuts[i], cuts[j][0])
                            && !inside_poly(&cuts[j], cuts[i][0]),
                        "{what}: {} と {} が重なる",
                        parts[i]["name"],
                        parts[j]["name"]
                    );
                }
            }
            for q in [
                json!({"op": "dxf", "parts": r["parts"], "counts": true}),
                json!({"op": "pdf", "parts": r["parts"], "counts": true}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "fusible": true}),
            ] {
                let o = call_json(q.clone());
                assert_eq!(o["ok"], true, "{what} {}: {o}", q["op"]);
            }
        }
    }
}

/// 開衿（オープンカラー、仮の決め B-51〜B-57）: シャツカラーのアイテムの衿を、台衿のない一枚衿にする。
/// 入れなければ今までと同じ。入れると、台衿と上衿の代わりに衿 1 枚、身頃の 1 個目のボタンが折り返り止まりになる。
#[test]
fn open_collar_fields() {
    const ID: &str = "bodice_sleeve_shirt";
    let piece = |d: &Value, n: &str| -> Option<Value> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == n)
            .cloned()
    };
    let buttons = |p: &Value| -> Vec<f64> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Notch" && q["pts"].as_array().unwrap().len() == 2)
            .filter(|q| {
                let (a, b) = (&q["pts"][0], &q["pts"][1]);
                (a[0].as_f64().unwrap() + 2.0).abs() < 1e-6
                    && (b[0].as_f64().unwrap() - 10.0).abs() < 1e-6
                    && a[1] == b[1]
            })
            .map(|q| q["pts"][0][1].as_f64().unwrap())
            .collect()
    };
    let stitch = |p: &Value| -> Vec<Vec<(f64, f64)>> {
        p["paths"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q["role"] == "Stitch")
            .map(|q| pts(&q["pts"]))
            .collect()
    };
    let err = |v: Value| -> (String, String) {
        let r = call_json(json!({"op": "draft", "garment": ID, "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        (
            r["field"].as_str().unwrap().to_string(),
            r["reason"].as_str().unwrap().to_string(),
        )
    };
    // ---- 欄: シャツカラーのアイテムにだけあり、既定は「なし」と 8 cm（衿のグループ）
    let m = call_json(json!({"op": "meta"}));
    for g in m["garments"].as_array().unwrap() {
        let fs = g["fields"].as_array().unwrap();
        let f = |n: &str| fs.iter().find(|f| f["name"] == n);
        if g["id"] == ID {
            let (a, b) = (f("open_collar").unwrap(), f("open_collar_first").unwrap());
            assert_eq!((&a["default"], &a["unit"]), (&json!(0.0), &json!("flag")));
            assert_eq!((&b["default"], &b["unit"]), (&json!(80.0), &json!("mm")));
            assert_eq!(
                (&a["group"], &b["group"]),
                (&json!("collar"), &json!("collar"))
            );
            // 号の表に開衿の値はない（今までの号の値は変わらない）
            for r in g["sizes"].as_array().unwrap() {
                assert!(
                    r["values"]["open_collar"].is_null()
                        && r["values"]["open_collar_first"].is_null()
                );
            }
        } else {
            assert!(
                f("open_collar").is_none() && f("open_collar_first").is_none(),
                "{}",
                g["id"]
            );
        }
    }
    // ---- 入れなければ今までと同じ（0 を送っても、送らなくても。1 個目のボタンの欄は読まない）
    for base in [
        json!({}),
        json!({"below_waist": 250.0, "dartless": 1.0, "shirt_yoke": 70.0, "shirttail": 60.0, "front_placket": 1.0, "button_down": 1.0}),
        json!({"shirt_dress": 1.0, "below_waist": 600.0, "buttons": 9.0}),
    ] {
        let mut v = base.clone();
        v["open_collar"] = json!(0.0);
        v["open_collar_first"] = json!(999.0);
        assert_eq!(
            draft_with(ID, base.clone()).to_string(),
            draft_with(ID, v).to_string(),
            "{base}"
        );
    }
    // ---- 入れると: 台衿と上衿がなくなり、衿 1 枚。後ろ見返しはない。身頃の輪郭・袖・見返しは同じで、変わるのは前身頃のボタンの印だけ
    let base = json!({"below_waist": 200.0, "buttons": 5.0, "chest_pocket": 1.0});
    let off = draft_with(ID, base.clone());
    let mut v = base.clone();
    v["open_collar"] = json!(1.0);
    let on = draft_with(ID, v.clone());
    assert!(off["fit"]["open_collar"].is_null());
    for n in ["CollarStand", "ShirtCollar", "BackFacing"] {
        assert!(piece(&on, n).is_none(), "{n}");
    }
    assert!(piece(&off, "OpenCollar").is_none());
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .filter(|n| !n.contains("Collar"))
            .collect()
    };
    assert_eq!(names(&off), names(&on));
    for n in names(&on) {
        let (a, b) = (piece(&off, &n).unwrap(), piece(&on, &n).unwrap());
        if n == "FrontBodice" {
            assert_eq!(stitch(&a), stitch(&b));
            assert_eq!((buttons(&a).len(), buttons(&b).len()), (5, 5));
        } else {
            assert_eq!(a.to_string(), b.to_string(), "{n}");
        }
    }
    // ボタン（B-53）: 1 個目は衿ぐりの前中心から「1 個目のボタン」下（今までのシャツは 6 cm 下）。いちばん下は今までと同じ高さで、同じ間隔
    let fb = |d: &Value| piece(d, "FrontBodice").unwrap();
    let neck = buttons(&fb(&off))[0] + 60.0;
    for first in [80.0, 40.0, 150.0] {
        v["open_collar_first"] = json!(first);
        let d = draft_with(ID, v.clone());
        let ys = buttons(&fb(&d));
        assert!((neck - ys[0] - first).abs() < 1e-6, "{first}");
        assert_eq!(ys[4], buttons(&fb(&off))[4]);
        let p = ys[0] - ys[1];
        assert!(ys.windows(2).all(|w| (w[0] - w[1] - p).abs() < 1e-6));
        assert_eq!(d["fit"]["open_collar"]["first"], first);
    }
    for bad in [30.0, 160.0] {
        v["open_collar_first"] = json!(bad);
        assert_eq!(err(v.clone()).0, "open_collar_first");
    }
    v["open_collar_first"] = json!(80.0);
    // ウエスト丈で 1 個目を下げすぎると、ボタンの間が 4 cm より狭くなる（直し方を言って止める）
    let (f, reason) = err(json!({"open_collar": 1.0, "open_collar_first": 120.0}));
    assert_eq!(f, "buttons");
    assert!(reason.contains("1 個目のボタン"), "{reason}");
    // 衿（B-51・B-52）: 付け線は衿ぐりの後ろ中心から前中心まで（持ち出しには付かない）。後ろ中心の幅は 衿腰 + 衿幅。2 枚裁って芯は 1 枚
    let oc = piece(&on, "OpenCollar").unwrap();
    let fit = &on["fit"]["open_collar"];
    let (attach, neck_len) = (
        fit["attach"].as_f64().unwrap(),
        fit["neck"].as_f64().unwrap(),
    );
    assert!((attach - neck_len).abs() < 0.5, "{attach} {neck_len}");
    assert_eq!(fit["width"], 75.0);
    let st = stitch(&oc);
    assert_eq!(st.len(), 4);
    let cb_x = st[0][2].0;
    assert!((st[2][2].0 - cb_x).abs() < 1e-9 && (st[2][2].1 - st[0][2].1 - 75.0).abs() < 1e-9);
    assert!((st[0][4].1 - st[0][2].1 - 12.0).abs() < 1e-9);
    let r = call_json(
        json!({"op": "render", "seam": on["seam"], "pieces": on["pieces"], "counts": true}),
    );
    assert_eq!(r["ok"], true, "{r}");
    let part = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "OpenCollar")
        .unwrap();
    assert_eq!(part["cutn"][0], 2);
    assert_eq!(part["fusn"][0], 1);
    assert_eq!(part["labels"][0]["ja"], "衿（開衿）");
    // 衿の幅は台衿の高さ・上衿の幅の欄から（範囲もシャツカラーと同じ）。上衿の反りは読まない
    let mut w = v.clone();
    w["stand_height"] = json!(25.0);
    w["shirt_collar_width"] = json!(35.0);
    w["point_length"] = json!(50.0);
    w["collar_drop"] = json!(999.0);
    assert_eq!(
        draft_with(ID, w.clone())["fit"]["open_collar"]["width"],
        60.0
    );
    w["stand_height"] = json!(45.0);
    assert_eq!(err(w.clone()).0, "stand_height");
    // ---- 一緒に使えないもの（B-56）: ボタンダウン・表前立て・見返しなし
    for (k, x, why) in [
        ("button_down", 1.0, "ボタンダウン"),
        ("front_placket", 1.0, "表前立て"),
        ("facing_width", 0.0, "前見返し"),
    ] {
        let mut b = v.clone();
        b[k] = json!(x);
        let (f, reason) = err(b);
        assert_eq!(f, k);
        assert!(reason.contains(why) && reason.contains("開衿"), "{reason}");
    }
    // ---- シャツワンピースと一緒に（B-54）: 台衿のボタンがないので、1 個目から同じ間隔で、いちばん下は裾の 15 cm 上
    for (below, n, first) in [(600.0, 9, 80.0), (900.0, 14, 100.0), (300.0, 2, 60.0)] {
        let d = draft_with(
            ID,
            json!({"open_collar": 1.0, "open_collar_first": first, "shirt_dress": 1.0, "below_waist": below, "buttons": n}),
        );
        let f = fb(&d);
        let ys = buttons(&f);
        let hem = stitch(&f)[0][0].1;
        let p = d["fit"]["shirt_dress_pitch"].as_f64().unwrap();
        assert_eq!(d["fit"]["shirt_dress_buttons"], n);
        assert_eq!(ys.len(), n as usize);
        assert!((neck - ys[0] - first).abs() < 1e-6, "{below}");
        assert!((p - (ys[0] - hem - 150.0) / (n - 1) as f64).abs() < 1e-6);
        assert!(ys.windows(2).all(|w| (w[0] - w[1] - p).abs() < 1e-6));
        assert!((ys[ys.len() - 1] - hem - 150.0).abs() < 1e-6, "{below}");
    }
    let (f, reason) =
        err(json!({"open_collar": 1.0, "shirt_dress": 1.0, "below_waist": 600.0, "buttons": 1.0}));
    assert_eq!(f, "buttons");
    assert!(!reason.contains("台衿"), "{reason}");
    // ---- 全部の号（婦人 6・紳士 5・子ども 6）× 欄の組み合わせ: 注意なし・パーツが重ならない・描画から用尺まで
    let g = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == ID)
        .unwrap()
        .clone();
    let rows = g["sizes"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 17);
    for row in &rows {
        let kid = row["table"] == "k";
        let dress_below = if kid {
            (0.28 * row["name"].as_str().unwrap().parse::<f64>().unwrap() * 10.0 / 5.0).round()
                * 5.0
        } else {
            600.0
        };
        for extra in [
            json!({}),
            json!({"open_collar_first": if kid { 60.0 } else if row["table"] == "m" { 90.0 } else { 80.0 }, "chest_pocket": 1.0, "dartless": 1.0, "shirt_yoke": if kid { 50.0 } else { 70.0 }, "shirttail": 0.0, "cuff_height": 0.0, "sleeve_placket": 0.0, "back_pleat": 0.0, "back_fold": 0.0, "front_yoke": 0.0}),
            json!({"shirt_yoke": 0.0, "front_yoke": 0.0, "back_pleat": 0.0, "back_fold": 0.0, "shirttail": 0.0, "cuff_height": 0.0, "sleeve_placket": 0.0, "chest_pocket": 1.0}),
            json!({"shirt_dress": 1.0, "below_waist": dress_below, "buttons": if kid { 6.0 } else { 9.0 }, "shirttail": 0.0}),
        ] {
            let mut v = row["values"].clone();
            v["open_collar"] = json!(1.0);
            v["front_placket"] = json!(0.0);
            for (k, x) in extra.as_object().unwrap() {
                v[k] = x.clone();
            }
            let what = format!("{} {extra}", row["label"]);
            let d = draft_with(ID, v);
            assert!(
                d["warnings"].as_array().unwrap().is_empty(),
                "{what}: {}",
                d["warnings"]
            );
            let fit = &d["fit"]["open_collar"];
            assert!(
                (fit["attach"].as_f64().unwrap() - fit["neck"].as_f64().unwrap()).abs() < 0.5,
                "{what}"
            );
            assert_eq!(fit["width"], if kid { 60.0 } else { 75.0 }, "{what}");
            let r = call_json(
                json!({"op": "render", "seam": d["seam"], "pieces": d["pieces"], "counts": true}),
            );
            assert_eq!(r["ok"], true, "{what}: {r}");
            let parts = r["parts"].as_array().unwrap();
            assert!(parts.iter().any(|p| p["name"] == "OpenCollar"), "{what}");
            let cuts: Vec<Vec<(f64, f64)>> = parts.iter().map(|p| pts(&p["cut"])).collect();
            let bb: Vec<[f64; 4]> = cuts.iter().map(|c| bbox(c)).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    if a[2].min(b[2]) - a[0].max(b[0]) <= 0.0
                        || a[3].min(b[3]) - a[1].max(b[1]) <= 0.0
                    {
                        continue;
                    }
                    assert!(
                        !crosses(&cuts[i], &cuts[j])
                            && !inside_poly(&cuts[i], cuts[j][0])
                            && !inside_poly(&cuts[j], cuts[i][0]),
                        "{what}: {} と {} が重なる",
                        parts[i]["name"],
                        parts[j]["name"]
                    );
                }
            }
            for q in [
                json!({"op": "dxf", "parts": r["parts"], "counts": true}),
                json!({"op": "pdf", "parts": r["parts"], "counts": true}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0, "one_way": false}),
                json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "fusible": true}),
            ] {
                let o = call_json(q.clone());
                assert_eq!(o["ok"], true, "{what} {}: {o}", q["op"]);
            }
        }
    }
}

fn french_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "french")
        .unwrap()
        .clone()
}

/// フレンチスリーブのトップスの欄と号（仮の決め F-01・F-12）: 採寸 10 + 形 8（どれも長さ）。婦人 6 + 子ども 6。
/// 婦人の号は バスト・ヒップ・肩幅だけ。子どもの号は衿ぐりを狭くして、頭が通る長さの後ろあきを付ける。
#[test]
fn french_meta_lists_its_fields_and_rows() {
    let g = french_meta();
    assert_eq!(g["ja"], "フレンチスリーブのトップス・チュニック");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "shoulder_width",
            "back_length",
            "head",
            "below_waist",
            "bust_ease",
            "hip_ease",
            "seam_allowance",
            "hem_allowance",
            "french_neck_width",
            "french_neck_front",
            "french_neck_back",
            "french_slit",
            "french_sleeve",
            "french_drop",
            "french_flare",
            "french_front_drop"
        ]
    );
    for x in f {
        assert_eq!(x["unit"], "mm", "{x}");
        let body = !x["name"].as_str().unwrap().starts_with("french_");
        assert_eq!(x["group"], if body { "body" } else { "style" });
    }
    let of = |n: &str| f.iter().find(|x| x["name"] == n).unwrap().clone();
    // 既定は後ろあきなし（広い衿ぐりで、かぶって着る）。ひも・リボン・金具の欄はない
    assert_eq!(of("french_slit")["default"], 0.0);
    assert_eq!(of("french_neck_width")["default"], 130.0);
    assert_eq!(of("head")["default"], 560.0);
    assert_eq!(of("bust_ease")["default"], 160.0);
    assert!(
        names
            .iter()
            .all(|n| !n.contains("tie") && !n.contains("cord"))
    );
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    for r in &rows[..6] {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["bust", "hip", "shoulder_width"], "{r}");
    }
    for r in &rows[6..] {
        let v = &r["values"];
        let h: f64 = r["name"].as_str().unwrap().parse().unwrap();
        assert_eq!(
            v["head"].as_f64().unwrap(),
            pattern_core::french::kid_head(h)
        );
        let slit = v["french_slit"].as_f64().unwrap();
        assert!((70.0..=90.0).contains(&slit) && slit % 5.0 == 0.0, "{r}");
        assert_eq!(v["french_sleeve"], 30.0);
        assert_eq!(v["french_drop"], 20.0);
        assert_eq!(v["french_neck_back"], 20.0);
        assert_eq!(v["french_front_drop"], 5.0);
        // バストのゆとりは 12 cm（大人は 16 cm）。ヒップのゆとり・縫い代・裾の広がりは既定のまま
        assert_eq!(v["bust_ease"], 120.0);
        assert!(v.get("hip_ease").is_none() && v.get("french_flare").is_none());
    }
}

/// フレンチスリーブのトップスの縫い合わせ（仮の決め F-02・F-08・F-10）: どの号でも、前後の脇・肩・袖口が同じ長さで、
/// 見返しの衿ぐりは身頃の衿ぐりと同じ長さ。頭が通り、注意は出ない。チュニックの丈でも同じ。
#[test]
fn french_seams_match_in_every_size() {
    let g = french_meta();
    let len = |p: &Value, i: usize| p["curves"][i]["len"].as_f64().unwrap();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"below_waist": 450.0, "french_flare": 40.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("french", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let fit = &d["fit"];
            let get = |k: &str| fit[k].as_f64().unwrap();
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let by = |n: &str| parts.iter().find(|p| p["name"] == n).unwrap();
            let (f, b) = (by("FrenchFront"), by("FrenchBack"));
            let (ff, bf) = (by("FrenchFrontFacing"), by("FrenchBackFacing"));
            assert_eq!(f["curves"].as_array().unwrap().len(), 8);
            for i in [0, 1, 2, 4, 5, 6] {
                assert!((len(f, i) - len(b, i)).abs() < 1e-6, "{} {i}", row["name"]);
            }
            assert!((len(f, 0) - get("side_seam")).abs() < 1e-6);
            assert!((len(f, 2) - get("shoulder_seam")).abs() < 1e-6);
            // 画面の線の長さは細かく刻んで測るので、製図の側の値とは 1 mm 未満の差
            assert!((len(f, 3) - get("neck_front")).abs() < 1.0);
            assert!((len(b, 3) - get("neck_back")).abs() < 1.0);
            assert!((2.0 * len(f, 1) - get("armhole_round")).abs() < 1.0);
            assert!((len(ff, 1) - len(f, 3)).abs() < 1e-6);
            assert!((len(bf, 1) - len(b, 3)).abs() < 1e-6);
            assert!((len(ff, 0) - len(bf, 0)).abs() < 1e-6);
            assert!(get("head_opening") >= get("head_need"));
            let want = v["bust"].as_f64().unwrap() + v["bust_ease"].as_f64().unwrap();
            assert!((get("bust_round") - want).abs() < 1e-6);
            // 後ろあき: 子どもの号だけ。後ろ身頃と後ろ見返しに切り込みの線が 1 本ずつ
            let kid = row["table"] == "k";
            assert_eq!(fit.get("back_slit").is_some(), kid, "{row}");
            for (p, n) in [
                (f, 0),
                (ff, 0),
                (b, usize::from(kid)),
                (bf, usize::from(kid)),
            ] {
                assert_eq!(p["darts"].as_array().unwrap().len(), n, "{}", p["name"]);
            }
        }
    }
}

/// フレンチスリーブのトップスの枚数と用尺（仮の決め F-11、M-08）: 身頃と見返しは 1 枚ずつ、芯は見返しに 1 枚ずつ。
/// 二つ折りでは身頃も見返しも輪。どの号も、110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn french_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool, fusible: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": fusible}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("french"));
    let counts: Vec<(String, u64, bool, Value)> = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_string(),
                p["cutn"][0].as_u64().unwrap(),
                p["cutn"][2].as_bool().unwrap(),
                p["fusn"].clone(),
            )
        })
        .collect();
    let want = [
        ("FrenchFront", 1, false, Value::Null),
        ("FrenchBack", 1, false, Value::Null),
        ("FrenchFrontFacing", 1, false, json!([1, false])),
        ("FrenchBackFacing", 1, false, json!([1, false])),
    ];
    assert_eq!(counts.len(), want.len());
    for (c, w) in counts.iter().zip(want) {
        assert_eq!((c.0.as_str(), c.1, c.2, c.3.clone()), w);
    }
    // 9 号・丈 20 cm: 110 cm 幅の広げた生地で 0.8 m（前後を横に並べる）
    let flat = marker(&r["parts"], 1100.0, false, false)["meters"]
        .as_f64()
        .unwrap();
    assert_eq!(flat, 0.8);
    let fold = marker(&r["parts"], 1100.0, true, false);
    let auto: Vec<&str> = fold["auto_fold"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(
        auto.contains(&"FrenchFront") && auto.contains(&"FrenchBack"),
        "{auto:?}"
    );
    // 二つ折りの 110 cm 幅は、輪の前後を縦に並べるので広げたときより長い（1.5 m）
    let fm = fold["meters"].as_f64().unwrap();
    assert_eq!(fm, 1.5);
    // 接着芯: 見返し 2 枚だけ
    let fus = marker(&r["parts"], 1100.0, false, true);
    let placed: Vec<&str> = fus["placed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["name"].as_str().unwrap())
        .collect();
    assert_eq!(placed, ["FrenchFrontFacing", "FrenchBackFacing"]);
    let fm = fus["meters"].as_f64().unwrap();
    assert!(fm > 0.0 && fm <= 0.3, "{fm}");
    let g = french_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"below_waist": 450.0, "french_flare": 40.0}),
            json!({"french_slit": 100.0, "french_sleeve": 100.0, "french_drop": 40.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("french", v);
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let r = render_of(&d);
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded, false);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    marker(&r["parts"], width, false, true)["meters"]
                        .as_f64()
                        .unwrap()
                        <= 0.4
                );
                assert!(
                    meters > 0.3 && meters <= 2.6,
                    "{} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let ents = pattern_core::dxf::read_entities(x["dxf"].as_str().unwrap()).unwrap();
            assert!(ents.len() > 50);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "F"}));
            assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// フレンチスリーブのトップスの決まり（仮の決め F-05・F-07〜F-09）: 頭や腕が通らない値は断る。ほかのアイテムの欄は読まない。
#[test]
fn french_refuses_unwearable_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"head": 600.0}), "french_neck_width"),
        (
            json!({"french_neck_width": 90.0, "french_neck_front": 70.0}),
            "french_neck_width",
        ),
        (
            json!({"french_neck_width": 90.0, "french_neck_front": 70.0, "french_slit": 60.0}),
            "french_slit",
        ),
        (json!({"french_neck_width": 170.0}), "french_neck_width"),
        (json!({"french_neck_front": 190.0}), "french_neck_front"),
        (json!({"french_neck_back": 110.0}), "french_neck_back"),
        (json!({"french_slit": 30.0}), "french_slit"),
        (json!({"french_sleeve": 150.0}), "french_sleeve"),
        (json!({"french_drop": 100.0}), "french_drop"),
        (json!({"bust_ease": 40.0}), "bust_ease"),
        (json!({"below_waist": 900.0}), "below_waist"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "french", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "french", "values": {"head": 600.0}}));
    let why = r["reason"].as_str().unwrap();
    assert!(
        why.contains("頭まわり + 2 cm（62.0 cm）") && why.contains("後ろあきの長さを"),
        "{r}"
    );
    // 狭い衿ぐりは、言われた長さの後ろあきで作れる
    let d = draft_with(
        "french",
        json!({"french_neck_width": 90.0, "french_neck_front": 70.0, "french_slit": 120.0}),
    );
    assert_eq!(d["fit"]["back_slit"], 120.0);
    assert_eq!(
        draft_with(
            "french",
            json!({"french_sleeve": 110.0, "french_drop": 10.0})
        )["warnings"][0]["field"],
        "french_drop"
    );
    let base = draft_ok("french");
    assert!(base["fit"].get("back_slit").is_none());
    assert_eq!(
        draft_with(
            "french",
            json!({"waist": 500.0, "neck": 300.0, "facing_width": 0.0, "sleeve_length": 500.0,
                "front_extension": 20.0, "seam_pocket": 1.0, "lining": 1.0, "flare": 100.0,
                "bias_cut": 1.0, "back_opening": 1.0, "cami_dart": 20.0})
        ),
        base
    );
    // 既定を送っても同じ
    let g = french_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("french", all).to_string(), base.to_string());
    let names: Vec<&str> = base["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "FrenchFront",
            "FrenchBack",
            "FrenchFrontFacing",
            "FrenchBackFacing"
        ]
    );
}

fn apron_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "apron")
        .unwrap()
        .clone()
}

/// エプロンの欄と号（仮の決め E-01・E-11・E-12）: 採寸 6 + 形 9。結ぶひもを使う 2 つの欄はチェックで、既定は 0
/// （子どもの号で使えない欄は既定を送るので、既定が「結ぶひもなし」でなければならない）。婦人 6 + 子ども 6。
#[test]
fn apron_meta_lists_its_fields_and_rows() {
    let g = apron_meta();
    assert_eq!(g["ja"], "エプロン");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "waist",
            "bust",
            "back_length",
            "head",
            "seam_allowance",
            "hem_allowance",
            "apron_length",
            "apron_width",
            "apron_bib_width",
            "apron_bib",
            "apron_strap",
            "apron_pocket",
            "apron_tie",
            "apron_tie_length",
            "apron_waist"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        let flag = n == "apron_tie" || n == "apron_waist";
        assert_eq!(x["unit"], if flag { "flag" } else { "mm" }, "{x}");
        assert_eq!(
            x["group"],
            if n.starts_with("apron_") {
                "style"
            } else {
                "body"
            }
        );
        if flag {
            assert_eq!(x["default"], 0.0, "{x}");
        }
    }
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    for r in &rows[..6] {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["bust", "waist"], "{r}");
    }
    for r in &rows[6..] {
        let v = &r["values"];
        let h: f64 = r["name"].as_str().unwrap().parse().unwrap();
        assert_eq!(
            v["head"].as_f64().unwrap(),
            pattern_core::french::kid_head(h)
        );
        assert_eq!(v["apron_length"].as_f64().unwrap(), 3.0 * h);
        assert_eq!(v["apron_strap"], 25.0);
        // 結ぶひもの欄は号の値に入れない（既定の 0 のまま）
        assert!(v.get("apron_tie").is_none() && v.get("apron_waist").is_none());
        assert!(v.get("apron_tie_length").is_none() && v.get("seam_allowance").is_none());
    }
    let k = &rows[6]["values"];
    assert_eq!(
        [
            &k["waist"],
            &k["bust"],
            &k["back_length"],
            &k["apron_width"],
            &k["apron_bib_width"],
            &k["apron_bib"],
            &k["apron_pocket"]
        ],
        [480.0, 520.0, 250.0, 500.0, 160.0, 175.0, 200.0]
    );
}

/// エプロンの 3 つの形（仮の決め E-05〜E-08）: どの号でも注意なしに作れ、既定は結ぶひものない交差する肩ひも。
/// 子どもの号（号の値と既定だけ = 画面が送る値）には、首ひも・腰ひも・ベルトがない。
#[test]
fn apron_kinds_in_every_size() {
    let g = apron_meta();
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("apron", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
        assert_eq!(names(&d), ["ApronBody", "ApronPocket", "ApronStrap"]);
        let fit = &d["fit"];
        assert_eq!(fit["apron_kind"], "cross");
        assert!(fit.get("neck_length").is_none() && fit.get("tie_length").is_none());
        let get = |k: &str| fit[k].as_f64().unwrap();
        assert!(get("head_opening") >= get("head_need") + 100.0, "{row}");
        assert_eq!(get("head_need"), v["head"].as_f64().unwrap() + 20.0);
        assert_eq!(
            get("back_open"),
            v["waist"].as_f64().unwrap() + 100.0 - v["apron_width"].as_f64().unwrap()
        );
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let body = &parts[0];
        let len = |i: usize| body["curves"][i]["len"].as_f64().unwrap();
        assert_eq!(body["curves"].as_array().unwrap().len(), 6);
        assert!((len(1) - len(3)).abs() < 1e-6 && (len(0) - len(4)).abs() < 1e-9);
        assert!((len(1) - get("apron_armhole")).abs() < 1.0);
        assert!((len(5) - v["apron_width"].as_f64().unwrap()).abs() < 1e-9);
        // 肩ひもの帯の長さ = 合わせの値
        let strap = &parts[2];
        let xs: Vec<f64> = strap["stitch"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q[0].as_f64().unwrap())
            .collect();
        let w = xs.iter().cloned().fold(f64::MIN, f64::max)
            - xs.iter().cloned().fold(f64::MAX, f64::min);
        assert!((w - get("strap_length")).abs() < 1e-6);
        if kid {
            continue;
        }
        // 婦人の号: 結ぶ形も作れる
        let t = draft_with(
            "apron",
            coat_row_values(&g, row, &json!({"apron_tie": 1.0})),
        );
        assert_eq!(
            names(&t),
            ["ApronBody", "ApronPocket", "ApronNeckStrap", "ApronTie"]
        );
        assert_eq!(t["fit"]["apron_kind"], "tie");
        assert_eq!(t["fit"]["tie_length"], 700.0);
        assert!(
            t["fit"]["head_opening"].as_f64().unwrap() >= t["fit"]["head_need"].as_f64().unwrap()
        );
        assert_eq!(t["pieces"][0], d["pieces"][0]);
        let w = draft_with(
            "apron",
            coat_row_values(&g, row, &json!({"apron_waist": 1.0})),
        );
        assert_eq!(
            names(&w),
            ["ApronBody", "ApronPocket", "ApronBelt", "ApronTie"]
        );
        assert_eq!(w["fit"]["apron_kind"], "waist");
        assert_eq!(w["fit"]["belt_length"], 800.0);
        assert!(w["fit"].get("head_opening").is_none());
        assert_eq!(w["warnings"].as_array().unwrap().len(), 0);
    }
}

/// エプロンの枚数と用尺（仮の決め E-13、M-08）: 本体・ポケット・首ひも・ベルトは 1 枚、肩ひも・腰ひもは 2 本。接着芯はない。
/// 二つ折りでは本体を輪に。どの号・どの形も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn apron_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let counts = |r: &Value| -> Vec<(String, u64)> {
        r["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                assert!(p["fusn"].is_null(), "{}", p["name"]);
                (
                    p["name"].as_str().unwrap().to_string(),
                    p["cutn"][0].as_u64().unwrap(),
                )
            })
            .collect()
    };
    let own = |v: &[(&str, u64)]| -> Vec<(String, u64)> {
        v.iter().map(|&(n, c)| (n.to_string(), c)).collect()
    };
    let r = render_of(&draft_ok("apron"));
    assert_eq!(
        counts(&r),
        own(&[("ApronBody", 1), ("ApronPocket", 1), ("ApronStrap", 2)])
    );
    let t = render_of(&draft_with("apron", json!({"apron_tie": 1.0})));
    assert_eq!(
        counts(&t),
        own(&[
            ("ApronBody", 1),
            ("ApronPocket", 1),
            ("ApronNeckStrap", 1),
            ("ApronTie", 2)
        ])
    );
    let w = render_of(&draft_with("apron", json!({"apron_waist": 1.0})));
    assert_eq!(
        counts(&w),
        own(&[
            ("ApronBody", 1),
            ("ApronPocket", 1),
            ("ApronBelt", 1),
            ("ApronTie", 2)
        ])
    );
    // 9 号・既定: 110 cm 幅の広げた生地で 0.9 m。二つ折りは本体を輪に
    let flat = marker(&r["parts"], 1100.0, false)["meters"]
        .as_f64()
        .unwrap();
    assert_eq!(flat, 0.9);
    let fold = marker(&r["parts"], 1100.0, true);
    let auto: Vec<&str> = fold["auto_fold"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(auto.contains(&"ApronBody"), "{auto:?}");
    // 接着芯を貼るパーツはない
    let fus = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
        "one_way": false, "folded": false, "fusible": true}),
    );
    assert!(
        fus["ok"] == false || fus["placed"].as_array().is_some_and(|a| a.is_empty()),
        "{fus}"
    );
    let g = apron_meta();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let extras = if kid {
            vec![json!({}), json!({"apron_pocket": 0.0})]
        } else {
            vec![
                json!({}),
                json!({"apron_tie": 1.0, "apron_tie_length": 1000.0}),
                json!({"apron_waist": 1.0, "apron_length": 450.0, "apron_width": 700.0}),
                json!({"apron_pocket": 0.0, "apron_width": 1000.0, "apron_length": 800.0}),
            ]
        };
        for extra in extras {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("apron", v);
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let r = render_of(&d);
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    meters > 0.3 && meters <= 2.6,
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("APRON BODY"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 20);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "E"}));
            assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// エプロンの決まり（仮の決め E-03・E-06・E-09）: 範囲の外は断る。ほかのアイテムの欄は読まない。既定を送っても同じ。
#[test]
fn apron_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"apron_width": 300.0}), "apron_width"),
        (json!({"apron_bib": 360.0}), "apron_bib"),
        (json!({"apron_bib_width": 90.0}), "apron_bib_width"),
        (json!({"apron_strap": 60.0}), "apron_strap"),
        (json!({"apron_pocket": 500.0}), "apron_pocket"),
        (json!({"apron_length": 150.0}), "apron_length"),
        (json!({"apron_length": 250.0}), "apron_pocket"),
        (
            json!({"apron_tie": 1.0, "apron_tie_length": 200.0}),
            "apron_tie_length",
        ),
        (json!({"hem_allowance": 5.0}), "hem_allowance"),
        (json!({"head": 700.0}), "head"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "apron", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "apron", "values": {"apron_width": 300.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("本体の幅は 36 cm 以上"),
        "{r}"
    );
    // 幅が狭いと「後ろが開く」注意（交差する肩ひもだけ）
    let d = draft_with("apron", json!({"apron_width": 500.0, "apron_pocket": 0.0}));
    assert_eq!(d["warnings"][0]["field"], "apron_width");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("後ろが 24 cm 開きます")
    );
    let base = draft_ok("apron");
    assert_eq!(
        draft_with(
            "apron",
            json!({"hip": 500.0, "neck": 300.0, "facing_width": 0.0, "length": 300.0,
                "wrap_tie": 1.0, "strap_cross": 0.0, "bib_width": 100.0, "strap_width": 10.0,
                "waist_cord": 1.0, "hood_cord": 1.0, "sash": 1.0, "seam_pocket": 1.0})
        ),
        base
    );
    let g = apron_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("apron", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["strap_length"], 550.0);
    assert_eq!(base["fit"]["apron_pocket"], json!([300.0, 180.0, 100.0]));
    assert_eq!(base["fit"]["apron_total"], 820.0);
}

fn smock_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "smock")
        .unwrap()
        .clone()
}

/// スモックの欄と号（仮の決め X-01・X-12・X-13）: 採寸 9 + 形 5。チェックは「袖口にゴムを通す」だけで、既定は 1
/// （ひも・ボタン・金具を使う欄がないので、子どもの号で切る欄はない）。婦人 6 + 子ども 6。
#[test]
fn smock_meta_lists_its_fields_and_rows() {
    let g = smock_meta();
    assert_eq!(g["ja"], "スモック（ラグラン袖・衿ぐりゴム）");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "hip",
            "back_length",
            "neck",
            "head",
            "below_waist",
            "bust_ease",
            "seam_allowance",
            "hem_allowance",
            "smock_sleeve",
            "smock_cuff",
            "smock_cuff_elastic",
            "smock_flare",
            "smock_pocket"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        let flag = n == "smock_cuff_elastic";
        assert_eq!(x["unit"], if flag { "flag" } else { "mm" }, "{x}");
        assert_eq!(
            x["group"],
            if n.starts_with("smock_") {
                "style"
            } else {
                "body"
            }
        );
        if flag {
            assert_eq!(x["default"], 1.0, "{x}");
        }
        // ひも・コード・リボン・ボタン・金具の欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            !["ひも", "コード", "リボン", "ボタン", "金具"]
                .iter()
                .any(|w| ja.contains(w))
        );
    }
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    for r in &rows[..6] {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["bust", "hip"], "{r}");
    }
    for r in &rows[6..] {
        let v = &r["values"];
        let h: f64 = r["name"].as_str().unwrap().parse().unwrap();
        assert_eq!(
            v["head"].as_f64().unwrap(),
            pattern_core::french::kid_head(h)
        );
        assert_eq!(v["below_waist"].as_f64().unwrap(), 2.0 * h);
        assert_eq!(v["bust_ease"], 220.0);
        assert!(v.get("smock_cuff_elastic").is_none() && v.get("seam_allowance").is_none());
        assert!(v.get("smock_flare").is_none() && v.get("hem_allowance").is_none());
    }
    let k = &rows[7]["values"];
    assert_eq!(
        [
            &k["bust"],
            &k["hip"],
            &k["back_length"],
            &k["neck"],
            &k["head"],
            &k["smock_sleeve"],
            &k["smock_cuff"],
            &k["smock_pocket"]
        ],
        [560.0, 600.0, 265.0, 280.0, 520.0, 450.0, 200.0, 95.0]
    );
}

/// スモックの縫い合わせ（仮の決め X-03〜X-08）: どの号でも注意なしに作れ、ラグラン線は身頃と袖で同じ長さ、
/// 平らに伸ばした衿ぐりは頭を通り、ゴムで絞れる。完成形「半袖のスモック」の値（袖口のゴムなし）でも作れる。
#[test]
fn smock_seams_match_in_every_size() {
    let g = smock_meta();
    let names = |d: &Value| -> Vec<String> {
        d["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    };
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("smock", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
        assert_eq!(
            names(&d),
            ["SmockFront", "SmockBack", "SmockSleeve", "SmockPocket"]
        );
        let fit = &d["fit"];
        let get = |k: &str| fit[k].as_f64().unwrap();
        assert!(get("neck_round") >= get("head_need") + 80.0, "{row}");
        assert_eq!(get("head_need"), v["head"].as_f64().unwrap() + 20.0);
        assert!(get("neck_round") >= 1.6 * get("neck_elastic"));
        assert!(get("neck_elastic") >= v["neck"].as_f64().unwrap() + 80.0);
        assert!(get("cuff_elastic") < get("smock_cuff"));
        assert_eq!(
            get("bust_round"),
            v["bust"].as_f64().unwrap() + v["bust_ease"].as_f64().unwrap()
        );
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let len = |p: usize, i: usize| parts[p]["curves"][i]["len"].as_f64().unwrap();
        for (p, part) in parts.iter().enumerate().take(3) {
            assert_eq!(part["curves"].as_array().unwrap().len(), 6);
            for i in [1, 3] {
                assert!((len(p, i) - get("smock_raglan")).abs() < 1e-6, "{row}");
            }
        }
        for p in 0..2 {
            for i in [0, 4] {
                assert!((len(p, i) - get("side_seam")).abs() < 1e-6);
            }
        }
        for i in [0, 4] {
            assert!((len(2, i) - get("smock_underarm")).abs() < 1e-6);
        }
        let round = len(0, 2) + len(1, 2) + 2.0 * len(2, 2);
        assert!((round - get("neck_round")).abs() < 1.0, "{row}");
        assert!((len(2, 5) - get("smock_cuff")).abs() < 1e-6);
        // 半袖（完成形「半袖のスモック」と同じ式）
        let h: f64 = row["name"].as_str().unwrap().parse().unwrap();
        let bust = v["bust"].as_f64().unwrap();
        let short = if kid {
            json!({"smock_sleeve": (2.2 * h / 5.0).round() * 5.0,
                "smock_cuff": ((0.3 * bust + 100.0) / 5.0).round() * 5.0, "smock_cuff_elastic": 0.0})
        } else {
            json!({"smock_sleeve": 330.0, "smock_cuff": 340.0, "smock_cuff_elastic": 0.0})
        };
        let s = draft_with("smock", coat_row_values(&g, row, &short));
        assert_eq!(s["warnings"].as_array().unwrap().len(), 0, "{row} {s}");
        assert!(s["fit"].get("cuff_elastic").is_none());
        assert!(s["fit"]["smock_underarm"].as_f64().unwrap() >= 60.0);
        assert_eq!(s["pieces"][0], d["pieces"][0]);
        assert_eq!(s["pieces"][1], d["pieces"][1]);
    }
}

/// スモックの枚数と用尺（仮の決め X-14、M-08）: 身頃は 1 枚ずつ、袖とポケットは 2 枚。接着芯はない。
/// 二つ折りでは身頃を輪に。どの号も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn smock_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("smock"));
    let counts: Vec<(String, u64)> = r["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            assert!(p["fusn"].is_null(), "{}", p["name"]);
            (
                p["name"].as_str().unwrap().to_string(),
                p["cutn"][0].as_u64().unwrap(),
            )
        })
        .collect();
    let want: Vec<(String, u64)> = [
        ("SmockFront", 1),
        ("SmockBack", 1),
        ("SmockSleeve", 2),
        ("SmockPocket", 2),
    ]
    .iter()
    .map(|&(n, c)| (n.to_string(), c))
    .collect();
    assert_eq!(counts, want);
    let fold = marker(&r["parts"], 1100.0, true);
    let auto: Vec<&str> = fold["auto_fold"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(
        auto.contains(&"SmockFront") && auto.contains(&"SmockBack"),
        "{auto:?}"
    );
    let fus = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
        "one_way": false, "folded": false, "fusible": true}),
    );
    assert!(
        fus["ok"] == false || fus["placed"].as_array().is_some_and(|a| a.is_empty()),
        "{fus}"
    );
    let g = smock_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"smock_pocket": 0.0, "smock_flare": 60.0, "below_waist": 450.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("smock", v);
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let r = render_of(&d);
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    meters > 0.5 && meters <= 3.2,
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("SMOCK FRONT") && dxf.contains("SMOCK SLEEVE"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 20);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "X"}));
            assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// スモックの決まり（仮の決め X-06・X-08・X-10・X-11）: 範囲の外は断る。ほかのアイテムの欄は読まない。既定を送っても同じ。
#[test]
fn smock_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"smock_sleeve": 200.0}), "smock_sleeve"),
        (json!({"smock_cuff": 400.0}), "smock_cuff"),
        (json!({"smock_cuff_elastic": 2.0}), "smock_cuff_elastic"),
        (json!({"smock_flare": 200.0}), "smock_flare"),
        (json!({"smock_pocket": 250.0}), "smock_pocket"),
        (json!({"below_waist": 150.0}), "smock_pocket"),
        (json!({"bust_ease": 100.0}), "bust_ease"),
        (json!({"hip": 1100.0, "bust_ease": 150.0}), "bust_ease"),
        (json!({"hem_allowance": 15.0}), "hem_allowance"),
        (json!({"head": 700.0}), "head"),
        (json!({"neck": 200.0}), "neck"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "smock", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r =
        call_json(json!({"op": "draft", "garment": "smock", "values": {"smock_sleeve": 200.0}}));
    assert!(
        r["reason"].as_str().unwrap().contains("袖丈は 26 cm 以上"),
        "{r}"
    );
    // ヒップのゆとりが少ないと注意
    let d = draft_with("smock", json!({"hip": 1050.0}));
    assert_eq!(d["warnings"][0]["field"], "bust_ease");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("ヒップまわりのゆとりが 9 cm")
    );
    let base = draft_ok("smock");
    assert_eq!(
        draft_with(
            "smock",
            json!({"waist": 500.0, "shoulder_width": 300.0, "facing_width": 0.0, "length": 300.0,
                "sleeve_length": 100.0, "cuff_width": 100.0, "hood_cord": 1.0, "waist_cord": 1.0,
                "wrap_tie": 1.0, "apron_tie": 1.0, "sash": 1.0, "bow_tie": 500.0, "seam_pocket": 1.0})
        ),
        base
    );
    let g = smock_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("smock", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["neck_elastic"], 480.0);
    assert_eq!(base["fit"]["neck_tape"], 905.0);
    assert_eq!(base["fit"]["cuff_elastic"], 195.0);
    assert_eq!(base["fit"]["smock_back"], 635.0);
    assert_eq!(base["fit"]["smock_pocket"], json!([140.0, 155.0, 40.0]));
}

fn leggings_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "leggings")
        .unwrap()
        .clone()
}

/// レギンスの欄と号（仮の決め Y-01・Y-12・Y-13）: 採寸 6 + 形 4。チェックの欄はなく、ひも・ボタン・金具を使う欄もない
/// （子どもの号で切る欄はない）。婦人 6（ウエスト・ヒップ）+ 子ども 6（股上・股下・丈も）。
#[test]
fn leggings_meta_lists_its_fields_and_rows() {
    let g = leggings_meta();
    assert_eq!(g["ja"], "レギンス・スパッツ（ニット）");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "waist",
            "hip",
            "crotch_depth",
            "inseam",
            "seam_allowance",
            "hem_allowance",
            "leggings_length",
            "leggings_fit",
            "leggings_hem",
            "leggings_elastic"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        assert_eq!(
            x["unit"],
            if n == "leggings_fit" { "ratio" } else { "mm" },
            "{x}"
        );
        assert_eq!(
            x["group"],
            if n.starts_with("leggings_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・コード・リボン・ボタン・金具・ファスナーの欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            !["ひも", "コード", "リボン", "ボタン", "金具", "ファスナー"]
                .iter()
                .any(|w| ja.contains(w))
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(
        d,
        [
            640.0, 910.0, 260.0, 650.0, 10.0, 20.0, 900.0, 0.9, 0.0, 25.0
        ]
    );
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "wwwwwwkkkkkk");
    for r in &rows[..6] {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["hip", "waist"], "{r}");
    }
    for r in &rows[6..] {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["crotch_depth", "hip", "inseam", "leggings_length", "waist"],
            "{r}"
        );
        let get = |k: &str| v[k].as_f64().unwrap();
        assert_eq!(
            get("leggings_length"),
            ((get("crotch_depth") + get("inseam") - 10.0) / 5.0).round() * 5.0
        );
    }
    let k = &rows[7]["values"];
    assert_eq!(
        [
            &k["waist"],
            &k["hip"],
            &k["crotch_depth"],
            &k["inseam"],
            &k["leggings_length"]
        ],
        [500.0, 600.0, 194.0, 395.0, 580.0]
    );
}

/// レギンスの縫い合わせ（仮の決め Y-04〜Y-09）: どの号でも注意なしに作れ、股下の前側と後ろ側は同じ長さ、
/// 上の辺はゴムの長さ以上で、ヒップを通すのに 1.35 倍までしか伸ばさない。完成形「3 分丈のスパッツ」の値でも作れる。
#[test]
fn leggings_seams_match_in_every_size() {
    let g = leggings_meta();
    for row in g["sizes"].as_array().unwrap() {
        let kid = row["table"] == "k";
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("leggings", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
        let ps = d["pieces"].as_array().unwrap();
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0]["name"], "LeggingsLeg");
        let fit = &d["fit"];
        let get = |k: &str| fit[k].as_f64().unwrap();
        let hip = v["hip"].as_f64().unwrap();
        assert_eq!(get("hip_round"), 0.9 * hip);
        assert!((get("leggings_thigh") - 0.625 * 0.9 * hip).abs() < 1e-9);
        assert!(get("waist_edge") >= get("waist_elastic") + 20.0, "{row}");
        assert_eq!(
            get("waist_elastic"),
            ((0.9 * v["waist"].as_f64().unwrap()) / 5.0).round() * 5.0
        );
        assert!(
            get("pull_waist") > 1.15 && get("pull_waist") < 1.35,
            "{row}"
        );
        assert!(get("pull_hem") > 1.4 && get("pull_hem") <= 1.7, "{row}");
        assert!(get("leggings_knee") > get("leggings_hem"));
        assert_eq!(get("leggings_casing"), 35.0);
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let c = parts[0]["curves"].as_array().unwrap();
        assert_eq!(c.len(), 6);
        let len = |i: usize| c[i]["len"].as_f64().unwrap();
        assert!((len(0) - len(4)).abs() < 1e-6, "{row}");
        assert!((len(4) - get("inseam")).abs() < 0.5, "{row}");
        assert!((len(1) - get("crotch_back")).abs() < 0.5);
        assert!((len(3) - get("crotch_front")).abs() < 0.5);
        assert!((2.0 * len(2) - get("waist_edge")).abs() < 0.5);
        assert!((len(5) - get("leggings_hem")).abs() < 1e-6);
        assert_eq!(parts[0]["cutn"][0], 2);
        assert_eq!(parts[0]["cutn"][1], true);
        // 3 分丈（完成形「3 分丈のスパッツ」と同じ式）
        let short = if kid {
            let (cd, ins) = (
                v["crotch_depth"].as_f64().unwrap(),
                v["inseam"].as_f64().unwrap(),
            );
            json!({"leggings_length": ((cd + 0.3 * ins) / 5.0).round() * 5.0})
        } else {
            json!({"leggings_length": 460.0})
        };
        let s = draft_with("leggings", coat_row_values(&g, row, &short));
        assert_eq!(s["warnings"].as_array().unwrap().len(), 0, "{row} {s}");
        assert!(s["fit"].get("leggings_knee").is_none(), "{row}");
        let (sh, th) = (
            s["fit"]["leggings_hem"].as_f64().unwrap(),
            s["fit"]["leggings_thigh"].as_f64().unwrap(),
        );
        assert!(sh < th && sh > get("leggings_knee"), "{row}");
        assert!(s["fit"]["pull_hem"].as_f64().unwrap() < 1.0);
        assert!((s["fit"]["crotch_front"].as_f64().unwrap() - get("crotch_front")).abs() < 1e-9);
    }
}

/// レギンスの枚数と用尺（仮の決め Y-14）: 脚のパーツを左右対称に 2 枚。接着芯はない。
/// どの号も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn leggings_cut_counts_marker_and_exports() {
    let try_marker = |parts: &Value, width: f64, folded: bool| {
        call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        )
    };
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = try_marker(parts, width, folded);
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("leggings"));
    let parts = r["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert!(parts[0]["fusn"].is_null());
    assert_eq!(parts[0]["cutn"][0], 2);
    let fus = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
        "one_way": false, "folded": false, "fusible": true}),
    );
    assert!(
        fus["ok"] == false || fus["placed"].as_array().is_some_and(|a| a.is_empty()),
        "{fus}"
    );
    // 既定（婦人 9 号・足首まで）: 二つ折りの 150 cm 幅なら丈の分だけ
    let m = marker(&r["parts"], 1500.0, true);
    assert_eq!(m["meters"], 1.0, "{m}");
    let g = leggings_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [
            json!({}),
            json!({"leggings_length": row["values"].get("crotch_depth").and_then(Value::as_f64).unwrap_or(260.0) + 150.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("leggings", v);
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let r = render_of(&d);
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                // 二つ折りの 110 cm 幅（使える幅 54 cm）には、婦人の号の太もも（縫い代込みで 51〜60 cm）は入らない（Y-14）
                if folded && width < 1200.0 && row["table"] == "w" {
                    let m = try_marker(&r["parts"], width, folded);
                    assert!(
                        m["ok"] == true || m["reason"].as_str().unwrap().contains("入りません"),
                        "{m}"
                    );
                    continue;
                }
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    meters > 0.2 && meters <= 2.1,
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("LEGGINGS LEG"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 8);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "Y"}));
            assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// レギンスの決まり（仮の決め Y-01・Y-03・Y-06・Y-09）: 範囲の外は断る。ほかのアイテムの欄は読まない。既定を送っても同じ。
#[test]
fn leggings_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"leggings_length": 950.0}), "leggings_length"),
        (json!({"leggings_length": 250.0}), "leggings_length"),
        (json!({"leggings_fit": 0.5}), "leggings_fit"),
        (json!({"leggings_fit": 1.2}), "leggings_fit"),
        (json!({"leggings_hem": 600.0}), "leggings_hem"),
        (json!({"leggings_hem": 50.0}), "leggings_hem"),
        (json!({"leggings_elastic": 60.0}), "leggings_elastic"),
        (json!({"inseam": 100.0}), "inseam"),
        (json!({"crotch_depth": 500.0}), "crotch_depth"),
        (json!({"hem_allowance": 5.0}), "hem_allowance"),
        (
            json!({"waist": 1000.0, "hip": 900.0, "leggings_fit": 0.8}),
            "leggings_fit",
        ),
        (json!({"hip": "x"}), "hip"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "leggings", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(
        json!({"op": "draft", "garment": "leggings", "values": {"leggings_length": 950.0}}),
    );
    assert!(
        r["reason"].as_str().unwrap().contains("丈は 29〜91 cm"),
        "{r}"
    );
    // かかとが通りにくい裾は注意
    let d = draft_with("leggings", json!({"leggings_hem": 150.0}));
    assert_eq!(d["warnings"][0]["field"], "leggings_hem");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("かかと（目安 30.8 cm）を通すのに 2.0 倍"),
        "{d}"
    );
    let base = draft_ok("leggings");
    assert_eq!(
        draft_with(
            "leggings",
            json!({"bust": 500.0, "length": 300.0, "hem_width": 100.0, "hip_ease": 200.0,
                "belt_width": 80.0, "waist_cord": 1.0, "hem_rib": 90.0, "no_rib": 1.0,
                "seam_pocket": 1.0, "side_pocket": 1.0, "back_pocket": 1.0, "hip_depth": 90.0,
                "crotch_ease": 60.0, "elastic_waist": 1.0, "front_fly": 1.0})
        ),
        base
    );
    let g = leggings_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("leggings", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["waist_elastic"], 575.0);
    assert_eq!(base["fit"]["leggings_hem"], 195.0);
    assert_eq!(base["fit"]["leggings_length"], 900.0);
    assert_eq!(base["fit"]["leggings_leg"], 640.0);
    assert_eq!(base["seam"], 10.0);
}

fn hat_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "hat")
        .unwrap()
        .clone()
}

/// 帽子の欄と号（仮の決め Z-01・Z-12・Z-13）: 採寸 2 + 形 5。チェックの欄はなく、ひも・ゴム・ボタン・金具を使う欄もない
/// （子どもの号で切る欄はない）。号は頭まわりの表 6（52〜62 cm、既定 56）+ 子ども 6 で、婦人の号の行はない。
/// 最初に選ぶ行の名前（default_size）は帽子だけに付く。
#[test]
fn hat_meta_lists_its_fields_and_head_size_rows() {
    let g = hat_meta();
    assert_eq!(g["ja"], "帽子（バケットハット）");
    assert_eq!(g["default_size"], "56");
    let m = call_json(json!({"op": "meta"}));
    for x in m["garments"].as_array().unwrap() {
        assert_eq!(
            x.get("default_size").is_some(),
            x["id"] == "hat"
                || x["id"] == "bloomers"
                || x["id"] == "stai"
                || x["id"] == "tulip"
                || x["id"] == "babyvest"
                || x["id"] == "babyhat",
            "{}",
            x["id"]
        );
    }
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "head",
            "seam_allowance",
            "hat_ease",
            "hat_height",
            "hat_taper",
            "hat_brim",
            "hat_slope"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        assert_eq!(
            x["unit"],
            if n == "hat_slope" { "deg" } else { "mm" },
            "{x}"
        );
        assert_eq!(
            x["group"],
            if n.starts_with("hat_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・ゴム・コード・リボン・ボタン・スナップ・金具の欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "ゴム",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "金具",
                "ハトメ"
            ]
            .iter()
            .any(|w| ja.contains(w))
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(d, [560.0, 10.0, 15.0, 85.0, 60.0, 60.0, 50.0]);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "hhhhhhkkkkkk");
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "52", "54", "56", "58", "60", "62", "100", "110", "120", "130", "140", "150"
        ]
    );
    assert_eq!(rows[2]["label"], "頭まわり 56 cm");
    assert_eq!(rows[7]["label"], "子ども 110");
    for r in rows {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["hat_brim", "hat_height", "head"], "{r}");
        let head = v["head"].as_f64().unwrap();
        assert_eq!(v["hat_height"], (0.15 * head / 5.0).round() * 5.0);
        assert_eq!(v["hat_brim"], (0.105 * head / 5.0).round() * 5.0);
        if r["table"] == "h" {
            assert_eq!(
                head,
                10.0 * r["name"].as_str().unwrap().parse::<f64>().unwrap()
            );
        }
    }
    // 既定の行（56）は、欄の既定と同じ値
    for (k, x) in rows[2]["values"].as_object().unwrap() {
        let fd = f.iter().find(|y| y["name"] == k.as_str()).unwrap();
        assert_eq!(&fd["default"], x, "{k}");
    }
    let heads: Vec<f64> = rows[6..]
        .iter()
        .map(|r| r["values"]["head"].as_f64().unwrap())
        .collect();
    assert_eq!(heads, [510.0, 520.0, 525.0, 535.0, 540.0, 550.0]);
    // 子どもの頭まわりは、フレンチスリーブの子どもの号と同じ
    let fr = m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "french")
        .unwrap();
    let fh: Vec<f64> = fr["sizes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["table"] == "k")
        .map(|r| r["values"]["head"].as_f64().unwrap())
        .collect();
    assert_eq!(fh, heads);
}

/// 帽子の縫い合わせ（仮の決め Z-04〜Z-06）: どの行でも注意なしに作れ、トップの一周 = サイドの上の辺、
/// サイドの下の辺 = ブリムの内側 = 頭まわり + ゆとり。完成形「つばの広い日よけ帽子」の値でも作れる。
#[test]
fn hat_seams_match_in_every_size() {
    let g = hat_meta();
    for row in g["sizes"].as_array().unwrap() {
        let brim = row["values"]["hat_brim"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"hat_brim": brim + 30.0, "hat_slope": 35.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("hat", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let ps = d["pieces"].as_array().unwrap();
            let names: Vec<&str> = ps.iter().map(|p| p["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["HatTop", "HatSide", "HatBrim"]);
            let fit = &d["fit"];
            let get = |k: &str| fit[k].as_f64().unwrap();
            let head = v["head"].as_f64().unwrap();
            assert_eq!(get("head_line"), head + 15.0);
            assert_eq!(get("hat_top_round"), head - 45.0);
            assert!((get("hat_top_wid") / get("hat_top_len") - 0.88).abs() < 1e-9);
            assert!(get("hat_depth") > 0.26 * head, "{row}");
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let len = |p: usize, i: usize| parts[p]["curves"][i]["len"].as_f64().unwrap();
            assert_eq!(parts[0]["curves"].as_array().unwrap().len(), 2);
            assert_eq!(parts[1]["curves"].as_array().unwrap().len(), 4);
            assert_eq!(parts[2]["curves"].as_array().unwrap().len(), 4);
            // 画面が測る長さで: トップの一周（半分 × 2）= サイドの上の辺 × 2、サイドの下の辺 × 2 = ブリムの内側 × 2
            let top = len(0, 0) + len(0, 1);
            assert!((top - get("hat_top_round")).abs() < 0.5, "{row} {top}");
            assert!((len(0, 0) - len(0, 1)).abs() < 1e-6);
            assert!((2.0 * len(1, 2) - top).abs() < 0.5, "{row}");
            assert!((2.0 * len(1, 0) - get("head_line")).abs() < 0.5, "{row}");
            assert!((2.0 * len(2, 2) - 2.0 * len(1, 0)).abs() < 0.5, "{row}");
            assert!(
                (2.0 * len(2, 0) - get("hat_brim_outer")).abs() < 0.5,
                "{row}"
            );
            assert!((len(1, 1) - len(1, 3)).abs() < 1e-6);
            assert!((len(2, 1) - len(2, 3)).abs() < 1e-6);
            assert!((len(1, 1) - v["hat_height"].as_f64().unwrap()).abs() < 1e-6);
            assert!((len(2, 1) - v["hat_brim"].as_f64().unwrap()).abs() < 1e-6);
            // 枚数: トップ 2（表 1・裏 1）、サイド 4・ブリム 4（表 2・裏 2）。反転はしない。芯はブリムの 2 枚
            for (i, n) in [(0, 2), (1, 4), (2, 4)] {
                assert_eq!(parts[i]["cutn"][0], n, "{}", parts[i]["cutn"]);
                assert_eq!(parts[i]["cutn"][1], false);
            }
            assert!(parts[0]["fusn"].is_null() && parts[1]["fusn"].is_null());
            assert_eq!(parts[2]["fusn"][0], 2);
        }
    }
}

/// 帽子の用尺（仮の決め Z-14）: 表と裏を同じ生地で裁つ枚数（トップ 2・サイド 4・ブリム 4）で、
/// どの行も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、接着芯の用尺・DXF・PDF まで通る。
#[test]
fn hat_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool, fusible: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": fusible}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("hat"));
    let m = marker(&r["parts"], 1100.0, false, false);
    assert_eq!(m["meters"], 0.5, "{m}");
    assert_eq!(m["placed"].as_array().unwrap().len(), 10);
    let fus = marker(&r["parts"], 900.0, false, true);
    assert_eq!(fus["placed"].as_array().unwrap().len(), 2);
    assert_eq!(fus["meters"], 0.2, "{fus}");
    let g = hat_meta();
    for row in g["sizes"].as_array().unwrap() {
        let brim = row["values"]["hat_brim"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"hat_brim": brim + 30.0, "hat_slope": 35.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let r = render_of(&draft_with("hat", v));
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded, false);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    (0.3..=1.0).contains(&meters),
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let f = marker(&r["parts"], 900.0, false, true);
            assert!(f["meters"].as_f64().unwrap() <= 0.4, "{f}");
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            for name in ["HAT TOP", "HAT SIDE", "HAT BRIM"] {
                assert!(dxf.contains(name), "{name}");
            }
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 20);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "Z"}));
            assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// 帽子の決まり（仮の決め Z-01・Z-04・Z-09）: 範囲の外は断る。ほかのアイテムの欄は読まない。既定を送っても同じ。
#[test]
fn hat_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"head": 400.0}), "head"),
        (json!({"head": 700.0}), "head"),
        (json!({"hat_ease": 50.0}), "hat_ease"),
        (json!({"hat_height": 40.0}), "hat_height"),
        (json!({"hat_height": 140.0}), "hat_height"),
        (json!({"hat_taper": 160.0}), "hat_taper"),
        (
            json!({"head": 450.0, "hat_ease": 0.0, "hat_taper": 140.0}),
            "hat_taper",
        ),
        (json!({"hat_brim": 20.0}), "hat_brim"),
        (json!({"hat_brim": 130.0}), "hat_brim"),
        (json!({"hat_slope": 10.0}), "hat_slope"),
        (json!({"hat_slope": 80.0}), "hat_slope"),
        (json!({"seam_allowance": 20.0}), "seam_allowance"),
        (json!({"head": "x"}), "head"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "hat", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "hat", "values": {"head": 700.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("頭まわりは 44〜66 cm"),
        "{r}"
    );
    // 浅いかぶり・広いつば・きついゆとりは注意
    let d = draft_with("hat", json!({"hat_height": 60.0}));
    assert_eq!(d["warnings"][0]["field"], "hat_height");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("13.7 cm は浅く"),
        "{d}"
    );
    let d = draft_with("hat", json!({"hat_brim": 110.0}));
    assert_eq!(d["warnings"][0]["field"], "hat_brim");
    let d = draft_with("hat", json!({"hat_ease": 0.0}));
    assert_eq!(d["warnings"][0]["field"], "hat_ease");
    let base = draft_ok("hat");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(
        draft_with(
            "hat",
            json!({"bust": 500.0, "waist": 900.0, "hip": 700.0, "length": 300.0, "back_length": 300.0,
                "neck_width": 100.0, "hood": 1.0, "hood_cord": 1.0, "waist_cord": 1.0, "apron_tie": 1.0,
                "wrap_tie": 1.0, "sash": 1.0, "hem_allowance": 50.0, "lining": 1.0, "elastic_waist": 1.0})
        ),
        base
    );
    let g = hat_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("hat", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["head_line"], 575.0);
    assert_eq!(base["fit"]["hat_top_round"], 515.0);
    assert_eq!(base["fit"]["hat_height"], 85.0);
    assert_eq!(base["fit"]["hat_brim"], 60.0);
    assert_eq!(base["seam"], 10.0);
}

fn bloomers_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "bloomers")
        .unwrap()
        .clone()
}

/// かぼちゃパンツの欄と号（仮の決め BL-01・BL-12・BL-13）: 採寸 4 + 形 4。チェックの欄はなく、ひも・ボタン・スナップ・金具を使う欄もない
/// （ベビー・子どもの号で切る欄はない）。ベビー 6（表の名前は b）+ 子ども 6。婦人・紳士の行はない。最初の行は 80 で、欄の既定と同じ値。
#[test]
fn bloomers_meta_lists_its_fields_and_baby_rows() {
    let g = bloomers_meta();
    assert_eq!(g["ja"], "かぼちゃパンツ・ブルマ（ベビー・子ども）");
    assert_eq!(g["default_size"], "80");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "waist",
            "hip",
            "crotch_depth",
            "seam_allowance",
            "bloomers_ease",
            "bloomers_rise",
            "bloomers_inseam",
            "bloomers_elastic"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        // チェックの欄はない（号で切る欄がない）
        assert_eq!(x["unit"], "mm", "{x}");
        assert_eq!(
            x["group"],
            if n.starts_with("bloomers_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・コード・リボン・ボタン・スナップ・金具・ファスナーの欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "金具",
                "ファスナー"
            ]
            .iter()
            .any(|w| ja.contains(w)),
            "{ja}"
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(d, [450.0, 470.0, 155.0, 10.0, 235.0, 50.0, 40.0, 15.0]);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "bbbbbbkkkkkk");
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "50", "60", "70", "80", "90", "95", "100", "110", "120", "130", "140", "150"
        ]
    );
    assert_eq!(rows[3]["label"], "ベビー 80");
    assert_eq!(rows[6]["label"], "子ども 100");
    for (i, r) in rows.iter().enumerate() {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "bloomers_ease",
                "bloomers_inseam",
                "bloomers_rise",
                "crotch_depth",
                "hip",
                "waist"
            ],
            "{r}"
        );
        let get = |k: &str| v[k].as_f64().unwrap();
        let (baby, height) = (i < 6, names[i].parse::<f64>().unwrap() * 10.0);
        assert_eq!(
            get("bloomers_ease"),
            (if baby { 0.5 } else { 0.4 } * get("hip") / 5.0).round() * 5.0
        );
        assert_eq!(get("bloomers_rise"), if baby { 50.0 } else { 30.0 });
        assert_eq!(get("bloomers_inseam"), (0.05 * height / 5.0).round() * 5.0);
        // 体の寸法は、号が上がると小さくならない（ベビー 95 → 子ども 100 の境も）
        if i > 0 {
            let p = &rows[i - 1]["values"];
            for k in ["waist", "hip", "crotch_depth"] {
                assert!(get(k) > p[k].as_f64().unwrap(), "{k} {r}");
            }
        }
    }
    // 80 の行は、欄の既定と同じ値（最初の画面と、80 を選んだ画面が同じ）
    for x in f {
        let n = x["name"].as_str().unwrap();
        if let Some(v) = rows[3]["values"].get(n) {
            assert_eq!(v, &x["default"], "{n}");
        }
    }
    // 子どもの行の体の寸法は、ほかのアイテム（レギンス）の子どもの行と同じ
    let lg = leggings_meta();
    for (a, b) in rows[6..].iter().zip(&lg["sizes"].as_array().unwrap()[6..]) {
        assert_eq!(a["name"], b["name"]);
        for k in ["waist", "hip", "crotch_depth"] {
            assert_eq!(a["values"][k], b["values"][k], "{k}");
        }
    }
}

/// かぼちゃパンツの縫い合わせ（仮の決め BL-03〜BL-10）: どの号でも注意なしに作れ、股下の前側と後ろ側は同じ長さ、
/// 上の辺はヒップとおなかを通り、裾は裾のゴムより大きい。完成形「すっきりしたブルマ」の値でも作れる。
#[test]
fn bloomers_seams_match_in_every_size() {
    let g = bloomers_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("bloomers", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
        let ps = d["pieces"].as_array().unwrap();
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0]["name"], "BloomersLeg");
        let fit = &d["fit"];
        let get = |k: &str| fit[k].as_f64().unwrap();
        let val = |k: &str| v[k].as_f64().unwrap();
        assert_eq!(get("hip_round"), val("hip") + val("bloomers_ease"));
        assert!((get("bloomers_thigh") - 0.65 * get("hip_round")).abs() < 1e-9);
        assert_eq!(
            get("waist_elastic"),
            (0.9 * val("waist") / 5.0).round() * 5.0
        );
        assert_eq!(
            get("bloomers_leg_elastic"),
            ((0.55 * val("hip") + 15.0) / 5.0).round() * 5.0
        );
        assert!(get("waist_edge") >= val("hip") + 80.0, "{row}");
        assert!(get("waist_edge") >= val("waist") + 40.0, "{row}");
        let gather = get("bloomers_hem") / get("bloomers_leg_elastic");
        assert!(gather > 1.3 && gather < 1.8, "{row} {gather}");
        assert_eq!(
            get("bloomers_depth"),
            val("crotch_depth") + val("bloomers_rise")
        );
        assert_eq!(
            get("bloomers_side"),
            get("bloomers_depth") + val("bloomers_inseam")
        );
        assert_eq!(get("bloomers_casing"), 30.0);
        assert_eq!(get("bloomers_hem_fold"), 20.0);
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let c = parts[0]["curves"].as_array().unwrap();
        assert_eq!(c.len(), 6);
        let len = |i: usize| c[i]["len"].as_f64().unwrap();
        assert!((len(0) - len(4)).abs() < 1e-6, "{row}");
        assert!((len(4) - get("inseam")).abs() < 0.5, "{row}");
        assert!((len(1) - get("crotch_back")).abs() < 0.5);
        assert!((len(3) - get("crotch_front")).abs() < 0.5);
        assert!(len(1) > len(3) + 20.0, "{row}");
        assert!((2.0 * len(2) - get("waist_edge")).abs() < 0.5);
        assert!((len(5) - get("bloomers_hem")).abs() < 1e-6);
        assert_eq!(parts[0]["cutn"][0], 2);
        assert_eq!(parts[0]["cutn"][1], true);
        // すっきりしたブルマ（完成形と同じ式: ゆとりは号の値 − 6 cm、股下は号の値 − 1.5 cm）
        let slim = json!({
            "bloomers_ease": val("bloomers_ease") - 60.0,
            "bloomers_inseam": val("bloomers_inseam") - 15.0,
        });
        let s = draft_with("bloomers", coat_row_values(&g, row, &slim));
        assert_eq!(s["warnings"].as_array().unwrap().len(), 0, "{row} {s}");
        let sf = |k: &str| s["fit"][k].as_f64().unwrap();
        assert!(sf("hip_round") < get("hip_round") && sf("bloomers_side") <= get("bloomers_side"));
        assert!(sf("waist_edge") >= val("waist") + 40.0, "{row}");
        assert!(sf("bloomers_hem") >= sf("bloomers_leg_elastic") + 20.0);
    }
}

/// かぼちゃパンツの枚数と用尺（仮の決め BL-14）: 脚のパーツを左右対称に 2 枚。接着芯はない。
/// どの号も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn bloomers_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("bloomers"));
    let parts = r["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert!(parts[0]["fusn"].is_null());
    assert_eq!(parts[0]["cutn"][0], 2);
    let fus = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
        "one_way": false, "folded": false, "fusible": true}),
    );
    assert!(
        fus["ok"] == false || fus["placed"].as_array().is_some_and(|a| a.is_empty()),
        "{fus}"
    );
    // 既定（ベビー 80）: 広げた 110 cm 幅に 2 枚が横に並ぶ
    let m = marker(&r["parts"], 1100.0, false);
    assert_eq!(m["meters"], 0.4, "{m}");
    let g = bloomers_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("bloomers", v);
        let r = render_of(&d);
        for (width, folded) in [
            (1100.0, false),
            (1500.0, false),
            (1100.0, true),
            (1500.0, true),
        ] {
            // 二つ折りの 110 cm 幅（使える幅 54 cm）には、ベビー 95 と子ども 110 から上の幅（縫い代込みで 54 cm より広い）は入らない（BL-14）
            let m = call_json(
                json!({"op": "marker", "parts": r["parts"], "fabric_width": width,
                "one_way": false, "folded": folded, "fusible": false}),
            );
            if folded && m["ok"] == false {
                // 二つ折りの 150 cm 幅（使える幅 74 cm）に入らないのは、子ども 150 だけ
                assert!(width < 1200.0 || row["name"] == "150", "{row}");
                assert!(m["reason"].as_str().unwrap().contains("入りません"), "{m}");
                assert!(
                    row["name"].as_str().unwrap().parse::<f64>().unwrap() >= 95.0,
                    "{row}"
                );
                continue;
            }
            let m = marker(&r["parts"], width, folded);
            let meters = m["meters"].as_f64().unwrap();
            assert!(
                meters > 0.1 && meters <= 1.0,
                "{} {width} {folded}: {meters}",
                row["name"]
            );
            assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
        let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
        assert_eq!(x["ok"], true, "{x}");
        let dxf = x["dxf"].as_str().unwrap();
        assert!(dxf.contains("BLOOMERS LEG"));
        assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 8);
        let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "BL"}));
        assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
        assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
    }
}

/// かぼちゃパンツの決まり（仮の決め BL-01・BL-09・BL-10）: 範囲の外は断る。ほかのアイテムの欄は読まない。既定を送っても同じ。
#[test]
fn bloomers_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"bloomers_ease": 50.0}), "bloomers_ease"),
        (json!({"bloomers_ease": 450.0}), "bloomers_ease"),
        (json!({"bloomers_rise": 120.0}), "bloomers_rise"),
        (json!({"bloomers_rise": -5.0}), "bloomers_rise"),
        (json!({"bloomers_inseam": 5.0}), "bloomers_inseam"),
        (json!({"bloomers_inseam": 150.0}), "bloomers_inseam"),
        (json!({"bloomers_elastic": 40.0}), "bloomers_elastic"),
        (json!({"crotch_depth": 350.0}), "crotch_depth"),
        (json!({"waist": 900.0}), "waist"),
        (json!({"hip": 1100.0}), "hip"),
        (json!({"seam_allowance": 20.0}), "seam_allowance"),
        (
            json!({"waist": 600.0, "hip": 500.0, "bloomers_ease": 100.0}),
            "bloomers_ease",
        ),
        (
            json!({"hip": 500.0, "bloomers_ease": 80.0, "bloomers_inseam": 120.0}),
            "bloomers_inseam",
        ),
        (json!({"hip": "x"}), "hip"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "bloomers", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(
        json!({"op": "draft", "garment": "bloomers", "values": {"bloomers_inseam": 150.0}}),
    );
    assert!(
        r["reason"].as_str().unwrap().contains("股下は 1〜12 cm"),
        "{r}"
    );
    // ゆとりが小さい・股上に足す量が小さいと注意
    let d = draft_with(
        "bloomers",
        json!({"bloomers_ease": 100.0, "bloomers_rise": 10.0}),
    );
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 2, "{d}");
    assert_eq!(w[0]["field"], "bloomers_ease");
    assert!(
        w[0]["reason"]
            .as_str()
            .unwrap()
            .contains("ふくらみが出にくく"),
        "{d}"
    );
    assert_eq!(w[1]["field"], "bloomers_rise");
    let base = draft_ok("bloomers");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(
        draft_with(
            "bloomers",
            json!({"bust": 500.0, "length": 300.0, "hem_width": 100.0, "hip_ease": 200.0,
                "belt_width": 80.0, "waist_cord": 1.0, "hem_rib": 90.0, "no_rib": 1.0,
                "seam_pocket": 1.0, "side_pocket": 1.0, "back_pocket": 1.0, "hip_depth": 90.0,
                "crotch_ease": 60.0, "elastic_waist": 1.0, "front_fly": 1.0, "inseam": 300.0,
                "hem_allowance": 40.0, "leggings_fit": 0.8, "head": 500.0, "hat_ease": 30.0})
        ),
        base
    );
    let g = bloomers_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("bloomers", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["hip_round"], 705.0);
    assert_eq!(base["fit"]["waist_elastic"], 405.0);
    assert_eq!(base["fit"]["bloomers_leg_elastic"], 275.0);
    assert_eq!(base["fit"]["bloomers_side"], 245.0);
    assert_eq!(base["seam"], 10.0);
}

fn stai_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "stai")
        .unwrap()
        .clone()
}

/// スタイの欄と号（仮の決め ST-01・ST-12・ST-13）: 採寸 2 + 形 4。チェックの欄はなく、ひも・ボタン・スナップ・金具を使う欄もない
/// （号で切る欄はない）。号はベビー 6（表の名前は b）だけで、婦人・紳士・子どもの行はない。最初の行は 80 で、欄の既定と同じ値。
/// 首回りは、ベビーの表の首回りの列（かぼちゃパンツと同じ表）。
#[test]
fn stai_meta_lists_its_fields_and_baby_rows() {
    let g = stai_meta();
    assert_eq!(g["ja"], "スタイ・よだれかけ（ベビー）");
    assert_eq!(g["default_size"], "80");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "neck",
            "seam_allowance",
            "stai_ease",
            "stai_length",
            "stai_width",
            "stai_strap"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        // チェックの欄はない（号で切る欄がない）
        assert_eq!(x["unit"], "mm", "{x}");
        assert_eq!(
            x["group"],
            if n.starts_with("stai_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・コード・リボン・ボタン・スナップ・金具・ファスナーの欄はない（留め具は、縫い付ける面ファスナーだけ。ST-13）
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "金具",
                "ファスナー"
            ]
            .iter()
            .any(|w| ja.contains(w)),
            "{ja}"
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(d, [250.0, 10.0, 40.0, 140.0, 240.0, 45.0]);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "bbbbbb");
    let names: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["50", "60", "70", "80", "90", "95"]);
    assert_eq!(rows[3]["label"], "ベビー 80");
    let necks: Vec<f64> = rows
        .iter()
        .map(|r| r["values"]["neck"].as_f64().unwrap())
        .collect();
    assert_eq!(necks, [220.0, 230.0, 240.0, 250.0, 260.0, 265.0]);
    for (i, r) in rows.iter().enumerate() {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["neck", "stai_length", "stai_width"], "{r}");
        let get = |k: &str| v[k].as_f64().unwrap();
        let height = names[i].parse::<f64>().unwrap() * 10.0;
        assert_eq!(get("stai_width"), (0.96 * get("neck") / 5.0).round() * 5.0);
        assert_eq!(
            get("stai_length"),
            ((0.1 * height + 60.0) / 5.0).round() * 5.0
        );
        if i > 0 {
            let p = &rows[i - 1]["values"];
            for k in ["neck", "stai_length", "stai_width"] {
                assert!(get(k) > p[k].as_f64().unwrap(), "{k} {r}");
            }
        }
    }
    // 80 の行は、欄の既定と同じ値（最初の画面と、80 を選んだ画面が同じ）
    for x in f {
        let n = x["name"].as_str().unwrap();
        if let Some(v) = rows[3]["values"].get(n) {
            assert_eq!(v, &x["default"], "{n}");
        }
    }
    // かぼちゃパンツのベビーの行と、同じ名前の行（同じ表から）
    let bl = bloomers_meta();
    for (a, b) in rows.iter().zip(bl["sizes"].as_array().unwrap()) {
        assert_eq!(a["name"], b["name"]);
        assert_eq!(a["label"], b["label"]);
        assert_eq!(b["table"], "b");
    }
}

/// スタイの形（仮の決め ST-03〜ST-10）: どの号でも注意なしに作れ、面ファスナーの中心どうしを重ねた衿ぐりの一周は 首回り + ゆとり、
/// 幅は欄の値、パーツは 1 つ（表 1・裏 1）。完成形「大きめのスタイ」の値でも作れる。
#[test]
fn stai_neckline_matches_in_every_size() {
    let g = stai_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("stai", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
        let ps = d["pieces"].as_array().unwrap();
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0]["name"], "Stai");
        let fit = &d["fit"];
        let get = |k: &str| fit[k].as_f64().unwrap();
        let val = |k: &str| v[k].as_f64().unwrap();
        assert_eq!(get("stai_neck_round"), val("neck") + val("stai_ease"));
        assert_eq!(get("stai_neck_round"), val("neck") + 40.0);
        assert_eq!(get("stai_tab_extra"), 6.0);
        assert_eq!((get("stai_tape"), get("stai_gap")), (25.0, 30.0));
        assert_eq!(get("stai_strap"), 45.0);
        assert!((get("stai_wid") - val("stai_width")).abs() < 0.3, "{row}");
        assert!(get("stai_width_min") < val("stai_width") - 15.0, "{row}");
        assert!(get("stai_width_max") > val("stai_width") + 45.0, "{row}");
        // 衿ぐりの円は、首（円とみなした直径 = 首回り ÷ π）より大きい
        assert!(get("stai_neck_dia") > val("neck") / std::f64::consts::PI + 15.0);
        let r = render_of(&d);
        let parts = r["parts"].as_array().unwrap();
        let c = parts[0]["curves"].as_array().unwrap();
        assert_eq!(c.len(), 4);
        let len = |i: usize| c[i]["len"].as_f64().unwrap();
        // 線は 外まわり 0・右の帯の先 1・衿ぐり 2・左の帯の先 3
        assert!((len(2) - get("stai_neck_edge")).abs() < 0.5, "{row}");
        assert!(
            (len(2) - 2.0 * get("stai_tab_extra") - get("stai_neck_round")).abs() < 0.5,
            "{row}"
        );
        assert!((len(0) - get("stai_outer")).abs() < 0.5);
        assert!((len(1) - len(3)).abs() < 1e-6, "{row}");
        assert!((len(1) - std::f64::consts::PI * 45.0 / 2.0).abs() < 0.5);
        assert_eq!(parts[0]["cutn"][0], 2);
        assert_eq!(parts[0]["cutn"][1], false);
        // 大きめのスタイ（完成形と同じ式: 丈は号の値 + 4 cm、幅は号の値 + 3 cm）
        let large = json!({
            "stai_length": val("stai_length") + 40.0,
            "stai_width": val("stai_width") + 30.0,
        });
        let s = draft_with("stai", coat_row_values(&g, row, &large));
        assert_eq!(s["warnings"].as_array().unwrap().len(), 0, "{row} {s}");
        let sf = |k: &str| s["fit"][k].as_f64().unwrap();
        assert!(
            (sf("stai_wid") - get("stai_wid") - 30.0).abs() < 0.5,
            "{row}"
        );
        assert!(
            (sf("stai_hgt") - get("stai_hgt") - 40.0).abs() < 0.5,
            "{row}"
        );
        assert_eq!(sf("stai_neck_round"), get("stai_neck_round"));
    }
}

/// スタイの枚数と用尺（仮の決め ST-14）: 同じ型紙を 表 1 + 裏 1 の 2 枚。接着芯はない。
/// どの号も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。
#[test]
fn stai_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("stai"));
    let parts = r["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert!(parts[0]["fusn"].is_null());
    assert_eq!(parts[0]["cutn"][0], 2);
    let fus = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 1100.0,
        "one_way": false, "folded": false, "fusible": true}),
    );
    assert!(
        fus["ok"] == false || fus["placed"].as_array().is_some_and(|a| a.is_empty()),
        "{fus}"
    );
    // 既定（ベビー 80）: 広げた 110 cm 幅に 2 枚が横に並ぶ
    let m = marker(&r["parts"], 1100.0, false);
    assert_eq!(m["meters"], 0.4, "{m}");
    let g = stai_meta();
    for row in g["sizes"].as_array().unwrap() {
        let v = coat_row_values(&g, row, &json!({}));
        let d = draft_with("stai", v);
        let r = render_of(&d);
        for (width, folded) in [
            (1100.0, false),
            (1500.0, false),
            (1100.0, true),
            (1500.0, true),
        ] {
            let m = marker(&r["parts"], width, folded);
            let meters = m["meters"].as_f64().unwrap();
            assert!(
                meters > 0.1 && meters <= 0.5,
                "{} {width} {folded}: {meters}",
                row["name"]
            );
            assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
        let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
        assert_eq!(x["ok"], true, "{x}");
        let dxf = x["dxf"].as_str().unwrap();
        assert!(dxf.contains("BABY BIB"));
        assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 8);
        let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "ST"}));
        assert!(p["pages"].as_u64().unwrap() >= 2, "{p}");
        assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
    }
}

/// スタイの決まり（仮の決め ST-01・ST-09・ST-10）: 範囲の外は断る。ほかのアイテムの欄（サロペットスカートの胸当ての欄など）は読まない。
/// 既定を送っても同じ。
#[test]
fn stai_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"neck": 190.0}), "neck"),
        (json!({"neck": 460.0}), "neck"),
        (json!({"stai_ease": 10.0}), "stai_ease"),
        (json!({"stai_ease": 90.0}), "stai_ease"),
        (json!({"stai_length": 70.0}), "stai_length"),
        (json!({"stai_length": 260.0}), "stai_length"),
        (json!({"stai_strap": 35.0}), "stai_strap"),
        (json!({"stai_strap": 65.0}), "stai_strap"),
        (json!({"stai_width": 190.0}), "stai_width"),
        (json!({"stai_width": 320.0}), "stai_width"),
        (json!({"stai_width": -5.0}), "stai_width"),
        (json!({"seam_allowance": 13.0}), "seam_allowance"),
        (json!({"seam_allowance": 3.0}), "seam_allowance"),
        // 首回りを大きくすると、帯の輪が既定の幅より広くなる
        (json!({"neck": 450.0}), "stai_width"),
        (json!({"neck": "x"}), "neck"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "stai", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "stai", "values": {"stai_width": 320.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("幅は 20.5〜30.5 cm にしてください"),
        "{r}"
    );
    let r = call_json(json!({"op": "draft", "garment": "stai", "values": {"stai_ease": 90.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("首回りのゆとりは 2〜8 cm"),
        "{r}"
    );
    // きつい首・長い丈は注意
    let d = draft_with("stai", json!({"stai_ease": 25.0, "stai_length": 210.0}));
    let w = d["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 2, "{d}");
    assert_eq!(w[0]["field"], "stai_ease");
    assert!(
        w[0]["reason"].as_str().unwrap().contains("首がきつく"),
        "{d}"
    );
    assert_eq!(w[1]["field"], "stai_length");
    let d = draft_with("stai", json!({"stai_ease": 70.0}));
    assert_eq!(d["warnings"].as_array().unwrap().len(), 1, "{d}");
    let base = draft_ok("stai");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(
        draft_with(
            "stai",
            json!({"bust": 500.0, "waist": 450.0, "hip": 470.0, "length": 300.0,
                "bib_width": 300.0, "bib_height": 250.0, "bib_pocket": 1.0, "strap_width": 30.0,
                "waist_cord": 1.0, "neck_tie": 1.0, "cross_back": 1.0, "head": 500.0,
                "hat_ease": 30.0, "bloomers_ease": 100.0, "back_length": 210.0,
                "neck_drop": 30.0, "bust_ease": 80.0})
        ),
        base
    );
    let g = stai_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("stai", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["stai_neck_round"], 290.0);
    assert_eq!(base["fit"]["stai_length"], 140.0);
    assert_eq!(base["fit"]["stai_strap"], 45.0);
    assert_eq!(base["seam"], 10.0);
}

fn tulip_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "tulip")
        .unwrap()
        .clone()
}

/// チューリップハットの欄と号（仮の決め TH-01・TH-12・TH-13）: 採寸 2 + 形 4。チェックの欄はなく、ひも・ゴム・ボタン・金具を使う欄もない
/// （子どもの号で切る欄はない）。号は、バケットハットと同じ頭まわりの表 6（52〜62 cm、既定 56）+ 子ども 6 で、頭まわりの値も同じ。
#[test]
fn tulip_meta_lists_its_fields_and_head_size_rows() {
    let g = tulip_meta();
    assert_eq!(g["ja"], "帽子（6 枚はぎのチューリップハット）");
    assert_eq!(g["default_size"], "56");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "head",
            "seam_allowance",
            "tulip_ease",
            "tulip_crown",
            "tulip_brim",
            "tulip_slope"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        assert_eq!(
            x["unit"],
            if n == "tulip_slope" { "deg" } else { "mm" },
            "{x}"
        );
        assert_eq!(
            x["group"],
            if n.starts_with("tulip_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・ゴム・コード・リボン・ボタン・スナップ・金具の欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "ゴム",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "金具",
                "ハトメ"
            ]
            .iter()
            .any(|w| ja.contains(w))
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(d, [560.0, 10.0, 15.0, 160.0, 60.0, 60.0]);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "hhhhhhkkkkkk");
    assert_eq!(rows[2]["label"], "頭まわり 56 cm");
    assert_eq!(rows[7]["label"], "子ども 110");
    for r in rows {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["head", "tulip_brim", "tulip_crown"], "{r}");
        let head = v["head"].as_f64().unwrap();
        assert_eq!(v["tulip_crown"], (0.29 * head / 5.0).round() * 5.0);
        assert_eq!(v["tulip_brim"], (0.105 * head / 5.0).round() * 5.0);
    }
    // 既定の行（56）は、欄の既定と同じ値
    for (k, x) in rows[2]["values"].as_object().unwrap() {
        let fd = f.iter().find(|y| y["name"] == k.as_str()).unwrap();
        assert_eq!(&fd["default"], x, "{k}");
    }
    // 行の名前・表・頭まわりは、バケットハットと同じ（同じ頭まわりの表を使う）。バケットハットの行は変えていない
    let hat = hat_meta();
    let hrows = hat["sizes"].as_array().unwrap();
    assert_eq!(rows.len(), hrows.len());
    for (a, b) in rows.iter().zip(hrows) {
        assert_eq!(a["name"], b["name"]);
        assert_eq!(a["table"], b["table"]);
        assert_eq!(a["label"], b["label"]);
        assert_eq!(a["values"]["head"], b["values"]["head"]);
        assert_eq!(a["values"]["tulip_brim"], b["values"]["hat_brim"]);
        let mut keys: Vec<&str> = b["values"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["hat_brim", "hat_height", "head"]);
    }
}

/// チューリップハットの形（仮の決め TH-03〜TH-06）: どの行でも注意なしに作れ、パネルの幅 × 6 = 頭まわり + ゆとり、
/// 裾の一周 = 頭まわりの線 + 2π × つばの幅 × cos 傾き。完成形「つば広のチューリップハット」の値（大人・子ども）でも作れる。
#[test]
fn tulip_panel_matches_in_every_size() {
    let g = tulip_meta();
    for row in g["sizes"].as_array().unwrap() {
        let brim = row["values"]["tulip_brim"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"tulip_brim": 75.0, "tulip_slope": 50.0}),
            json!({"tulip_brim": brim + 15.0, "tulip_slope": 50.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("tulip", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let ps = d["pieces"].as_array().unwrap();
            let names: Vec<&str> = ps.iter().map(|p| p["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["TulipPanel"]);
            let fit = &d["fit"];
            let get = |k: &str| fit[k].as_f64().unwrap();
            let head = v["head"].as_f64().unwrap();
            let (b, slope) = (
                v["tulip_brim"].as_f64().unwrap(),
                v["tulip_slope"].as_f64().unwrap(),
            );
            assert_eq!(get("head_line"), head + 15.0);
            assert_eq!(get("tulip_panels"), 6.0);
            assert!((6.0 * get("tulip_panel") - head - 15.0).abs() < 1e-9);
            let hem = head + 15.0 + 2.0 * std::f64::consts::PI * b * slope.to_radians().cos();
            assert!((get("tulip_hem") - hem).abs() < 0.01, "{row}");
            assert_eq!(get("tulip_length"), v["tulip_crown"].as_f64().unwrap() + b);
            // どの行も、クラウンの深さは丸みの長さ（かぶり口 ÷ 4）より深い: てっぺんの角は半球の舟形の 331.6°、下にまっすぐな部分
            assert!((get("tulip_tip_total") - 331.6).abs() < 0.1);
            assert_eq!(get("tulip_dome"), (head + 15.0) / 4.0);
            assert!(get("tulip_straight") > 10.0 && get("tulip_straight") < 30.0);
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let len = |i: usize| parts[0]["curves"][i]["len"].as_f64().unwrap();
            assert_eq!(parts[0]["curves"].as_array().unwrap().len(), 3);
            // 画面が測る長さで: 裾 × 6 = 裾の一周、左右のはぎ目は同じ長さ
            assert!((6.0 * len(0) - hem).abs() < 0.5, "{row} {}", len(0));
            assert!((len(1) - len(2)).abs() < 1e-6);
            assert!((len(1) - get("tulip_seam")).abs() < 0.5);
            // 枚数: 表 6 + 裏 6 = 12。反転はしない。接着芯はない
            assert_eq!(parts[0]["cutn"][0], 12, "{}", parts[0]["cutn"]);
            assert_eq!(parts[0]["cutn"][1], false);
            assert!(parts[0]["fusn"].is_null());
        }
    }
}

/// チューリップハットの用尺（仮の決め TH-14）: 表と裏を同じ生地で裁つ 12 枚で、
/// どの行も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。接着芯の用尺はない。
#[test]
fn tulip_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("tulip"));
    let m = marker(&r["parts"], 1100.0, false);
    assert_eq!(m["placed"].as_array().unwrap().len(), 12);
    let g = tulip_meta();
    for row in g["sizes"].as_array().unwrap() {
        for extra in [json!({}), json!({"tulip_brim": 75.0, "tulip_slope": 50.0})] {
            let v = coat_row_values(&g, row, &extra);
            let r = render_of(&draft_with("tulip", v));
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    (0.3..=1.0).contains(&meters),
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("TULIP PANEL"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 6);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "TH"}));
            assert!(p["pages"].as_u64().unwrap() >= 1, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// チューリップハットの決まり（仮の決め TH-01・TH-04・TH-06・TH-09）: 範囲の外は断る。ほかのアイテムの欄
/// （バケットハットの欄も）は読まない。既定を送っても同じ。バケットハットの製図は、チューリップハットの欄を読まない。
#[test]
fn tulip_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"head": 400.0}), "head"),
        (json!({"head": 700.0}), "head"),
        (json!({"tulip_ease": 50.0}), "tulip_ease"),
        (json!({"tulip_crown": 100.0}), "tulip_crown"),
        (json!({"tulip_crown": 240.0}), "tulip_crown"),
        (json!({"tulip_crown": 125.0}), "tulip_crown"),
        (json!({"tulip_brim": 30.0}), "tulip_brim"),
        (json!({"tulip_brim": 110.0}), "tulip_brim"),
        (json!({"tulip_slope": 40.0}), "tulip_slope"),
        (json!({"tulip_slope": 85.0}), "tulip_slope"),
        (
            json!({"tulip_brim": 40.0, "tulip_slope": 45.0}),
            "tulip_slope",
        ),
        (json!({"seam_allowance": 20.0}), "seam_allowance"),
        (json!({"head": "x"}), "head"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "tulip", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "tulip", "values": {"head": 700.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("頭まわりは 44〜66 cm"),
        "{r}"
    );
    let r = call_json(json!({"op": "draft", "garment": "tulip", "values": {"tulip_crown": 125.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("クラウンの深さを 13.5 cm 以上にしてください"),
        "{r}"
    );
    // 浅いクラウン・深いクラウン・目にかかるつば・きついゆとりは注意
    let d = draft_with("tulip", json!({"tulip_crown": 140.0}));
    assert_eq!(d["warnings"][0]["field"], "tulip_crown");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("14.0 cm は浅く"),
        "{d}"
    );
    let d = draft_with("tulip", json!({"tulip_crown": 190.0}));
    assert_eq!(d["warnings"][0]["field"], "tulip_crown");
    let d = draft_with("tulip", json!({"tulip_brim": 80.0}));
    assert_eq!(d["warnings"][0]["field"], "tulip_brim");
    let d = draft_with("tulip", json!({"tulip_ease": 0.0}));
    assert_eq!(d["warnings"][0]["field"], "tulip_ease");
    let base = draft_ok("tulip");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(
        draft_with(
            "tulip",
            json!({"bust": 500.0, "waist": 900.0, "hip": 700.0, "length": 300.0, "back_length": 300.0,
                "neck_width": 100.0, "hood": 1.0, "hood_cord": 1.0, "waist_cord": 1.0, "apron_tie": 1.0,
                "wrap_tie": 1.0, "sash": 1.0, "hem_allowance": 50.0, "lining": 1.0, "elastic_waist": 1.0,
                "hat_ease": 0.0, "hat_height": 130.0, "hat_taper": 0.0, "hat_brim": 120.0, "hat_slope": 15.0})
        ),
        base
    );
    let g = tulip_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("tulip", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["head_line"], 575.0);
    assert_eq!(base["fit"]["tulip_crown"], 160.0);
    assert_eq!(base["fit"]["tulip_brim"], 60.0);
    assert_eq!(base["fit"]["tulip_length"], 220.0);
    assert_eq!(base["seam"], 10.0);
    // バケットハットは、チューリップハットの欄を読まない
    assert_eq!(
        draft_with(
            "hat",
            json!({"tulip_ease": 0.0, "tulip_crown": 230.0, "tulip_brim": 100.0, "tulip_slope": 80.0})
        ),
        draft_ok("hat")
    );
}

fn babyvest_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "babyvest")
        .unwrap()
        .clone()
}

/// ベビーベストの欄と号（仮の決め BV-01・BV-12・BV-13）: 採寸 3 + 形 6。チェックの欄はなく、ボタン・スナップ・ひも・面ファスナーを使う欄もない
/// （ベビー・子どもの号で切る欄はない）。号は ベビー 6（既定 80）+ 子ども 6。胸囲・背丈は表の列で、
/// ベビーの表の列を使うほかのアイテム（かぼちゃパンツ・スタイ）の行は変えていない。
#[test]
fn babyvest_meta_lists_its_fields_and_baby_size_rows() {
    let g = babyvest_meta();
    assert_eq!(g["ja"], "ベビーベスト（袖なし・前あき。ベビー・子ども）");
    assert_eq!(g["default_size"], "80");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "bust",
            "back_length",
            "seam_allowance",
            "bvest_ease",
            "bvest_below",
            "bvest_shoulder",
            "bvest_armhole",
            "bvest_flare",
            "bvest_round"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        assert_eq!(x["unit"], "mm", "{x}");
        assert_eq!(
            x["group"],
            if n.starts_with("bvest_") {
                "style"
            } else {
                "body"
            }
        );
        // ひも・ゴム・コード・リボン・ボタン・スナップ・面ファスナー・金具・フードの欄はない
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "ゴム",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "面ファスナー",
                "金具",
                "フード"
            ]
            .iter()
            .any(|w| ja.contains(w)),
            "{ja}"
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(
        d,
        [480.0, 210.0, 10.0, 120.0, 95.0, 230.0, 130.0, 10.0, 30.0]
    );
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "bbbbbbkkkkkk");
    assert_eq!(rows[3]["label"], "ベビー 80");
    assert_eq!(rows[7]["label"], "子ども 110");
    let mut last = (0.0, 0.0);
    for r in rows {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "back_length",
                "bust",
                "bvest_armhole",
                "bvest_below",
                "bvest_ease",
                "bvest_shoulder"
            ],
            "{r}"
        );
        let (bust, bl) = (
            v["bust"].as_f64().unwrap(),
            v["back_length"].as_f64().unwrap(),
        );
        assert_eq!(v["bvest_ease"], (0.25 * bust / 5.0).round() * 5.0);
        assert_eq!(v["bvest_below"], (0.45 * bl / 5.0).round() * 5.0);
        assert_eq!(
            v["bvest_shoulder"],
            ((bust / 3.0 + 70.0) / 5.0).round() * 5.0
        );
        assert_eq!(
            v["bvest_armhole"],
            ((bust / 4.0 + 10.0) / 5.0).round() * 5.0
        );
        // 胸囲・背丈は、号が上がると大きくなる（ベビー 95 から子ども 100 へも続く。BV-12 の見直し）
        assert!(bust > last.0 && bl > last.1, "{r}");
        // 背丈 ÷ 身長 は 0.22〜0.30（ベビー 50 の 0.30 から、子ども 140 の 0.23 へ、なだらかに下がる）
        let h: f64 = r["name"].as_str().unwrap().parse::<f64>().unwrap() * 10.0;
        assert!((0.22..=0.30).contains(&(bl / h)), "{r}");
        last = (bust, bl);
    }
    // 既定の行（80）は、欄の既定と同じ値
    for (k, x) in rows[3]["values"].as_object().unwrap() {
        let fd = f.iter().find(|y| y["name"] == k.as_str()).unwrap();
        assert_eq!(&fd["default"], x, "{k}");
    }
    // ベビーの表の値（胸囲・背丈の列）: 見直して、変えなかった（BV-12）
    let got: Vec<(f64, f64)> = rows[..6]
        .iter()
        .map(|r| {
            (
                r["values"]["bust"].as_f64().unwrap(),
                r["values"]["back_length"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (340.0, 150.0),
            (420.0, 170.0),
            (450.0, 190.0),
            (480.0, 210.0),
            (500.0, 230.0),
            (510.0, 240.0)
        ]
    );
    // かぼちゃパンツ・スタイの行（同じ表のほかの列）は、今までどおり
    let m = call_json(json!({"op": "meta"}));
    let of = |id: &str| {
        m["garments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == id)
            .unwrap()
            .clone()
    };
    let bl = of("bloomers");
    assert_eq!(bl["sizes"][3]["values"]["waist"], 450.0);
    assert_eq!(bl["sizes"][3]["values"]["hip"], 470.0);
    assert_eq!(bl["sizes"][3]["values"]["crotch_depth"], 155.0);
    assert_eq!(bl["sizes"][0]["values"]["hip"], 340.0);
    let st = of("stai");
    assert_eq!(st["sizes"][3]["values"]["neck"], 250.0);
    assert_eq!(st["sizes"][0]["values"]["neck"], 220.0);
    assert_eq!(st["sizes"].as_array().unwrap().len(), 6);
    // 大人のベスト（W-01〜）とは別のアイテム・別の欄
    let vest = of("vest");
    assert!(
        vest["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| !x["name"].as_str().unwrap().starts_with("bvest_"))
    );
    assert!(names.iter().all(|n| !n.starts_with("vest_")));
}

/// ベビーベストの形（仮の決め BV-03〜BV-08）: どの行でも注意なしに作れ、身幅 × 2 = 胸囲 + ゆとり、
/// 肩・脇は前後で同じ長さ。完成形「丈の長いベビーベスト」の値でも作れる。衿ぐりは、表の首回りより大きい。
#[test]
fn babyvest_pieces_match_in_every_size() {
    let g = babyvest_meta();
    let necks = [
        220.0, 230.0, 240.0, 250.0, 260.0, 265.0, 270.0, 280.0, 290.0, 300.0, 310.0, 320.0,
    ];
    for (row, neck) in g["sizes"].as_array().unwrap().iter().zip(necks) {
        let bl = row["values"]["back_length"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"bvest_below": (0.6 * bl / 5.0).round() * 5.0, "bvest_flare": 20.0}),
            json!({"bvest_round": 0.0, "bvest_flare": 0.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("babyvest", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let ps = d["pieces"].as_array().unwrap();
            let names: Vec<&str> = ps.iter().map(|p| p["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["BabyVestBack", "BabyVestFront"]);
            let fit = &d["fit"];
            let get = |k: &str| fit[k].as_f64().unwrap();
            let (bust, ease) = (
                v["bust"].as_f64().unwrap(),
                v["bvest_ease"].as_f64().unwrap(),
            );
            assert_eq!(get("bvest_chest"), bust + ease);
            assert_eq!(get("bvest_width"), (bust + ease) / 2.0);
            assert_eq!(
                get("bvest_length"),
                v["back_length"].as_f64().unwrap() + v["bvest_below"].as_f64().unwrap()
            );
            assert!(get("bvest_neck_round") > neck + 70.0, "{row}");
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let len = |p: usize, i: usize| parts[p]["curves"][i]["len"].as_f64().unwrap();
            let round = v["bvest_round"].as_f64().unwrap() > 0.0;
            assert_eq!(parts[0]["curves"].as_array().unwrap().len(), 8);
            assert_eq!(
                parts[1]["curves"].as_array().unwrap().len(),
                if round { 7 } else { 6 }
            );
            // 画面が測る長さで: 肩・脇は前後で同じ、袖ぐり・衿ぐりは式の値
            assert!((len(0, 3) - len(1, 3)).abs() < 1e-6, "{row}");
            assert!((len(0, 1) - len(1, 1)).abs() < 1e-6, "{row}");
            assert!((len(0, 3) - get("bvest_shoulder_seam")).abs() < 1e-6);
            assert!((len(0, 1) - get("bvest_side")).abs() < 1e-6);
            assert!((len(0, 2) + len(1, 2) - get("bvest_armhole_round")).abs() < 0.5);
            assert!((len(0, 4) + 2.0 * len(1, 4) - get("bvest_neck_round")).abs() < 0.5);
            // 枚数: 後ろは 表 1 + 裏 1（反転しない）、前は 表 2 + 裏 2（左右対称に）。接着芯はない
            assert_eq!(parts[0]["cutn"][0], 2, "{}", parts[0]["cutn"]);
            assert_eq!(parts[0]["cutn"][1], false);
            assert_eq!(parts[1]["cutn"][0], 4, "{}", parts[1]["cutn"]);
            assert_eq!(parts[1]["cutn"][1], true);
            assert!(parts[0]["fusn"].is_null() && parts[1]["fusn"].is_null());
        }
    }
}

/// ベビーベストの用尺（仮の決め BV-14）: 表と裏を同じ生地で裁つ 6 枚で、
/// どの行も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに入り、DXF・PDF まで通る。接着芯の用尺はない。
#[test]
fn babyvest_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("babyvest"));
    let m = marker(&r["parts"], 1100.0, false);
    assert_eq!(m["placed"].as_array().unwrap().len(), 6);
    let g = babyvest_meta();
    for row in g["sizes"].as_array().unwrap() {
        let bl = row["values"]["back_length"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"bvest_below": (0.6 * bl / 5.0).round() * 5.0, "bvest_flare": 20.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let r = render_of(&draft_with("babyvest", v));
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    (0.3..=1.6).contains(&meters),
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("BABY VEST BACK") && dxf.contains("BABY VEST FRONT"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 12);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "BV"}));
            assert!(p["pages"].as_u64().unwrap() >= 1, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// ベビーベストの決まり（仮の決め BV-01・BV-09・BV-10）: 範囲の外は断る。ほかのアイテムの欄
/// （大人のベストの欄・留め具の欄も）は読まない。既定を送っても同じ。大人のベストの製図は、ベビーベストの欄を読まない。
#[test]
fn babyvest_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"bust": 250.0}), "bust"),
        (json!({"bust": 900.0}), "bust"),
        (json!({"back_length": 100.0}), "back_length"),
        (json!({"bvest_ease": 300.0}), "bvest_ease"),
        (json!({"bvest_below": 300.0}), "bvest_below"),
        (json!({"bvest_shoulder": 160.0}), "bvest_shoulder"),
        (json!({"bvest_shoulder": 290.0}), "bvest_shoulder"),
        (json!({"bvest_armhole": 300.0}), "bvest_armhole"),
        (
            json!({"bvest_armhole": 210.0, "bvest_below": 20.0}),
            "bvest_armhole",
        ),
        (json!({"bvest_flare": 40.0}), "bvest_flare"),
        (json!({"bvest_round": 70.0}), "bvest_round"),
        (json!({"seam_allowance": 20.0}), "seam_allowance"),
        (json!({"bust": "x"}), "bust"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "babyvest", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "babyvest", "values": {"bust": 900.0}}));
    assert!(
        r["reason"].as_str().unwrap().contains("胸囲は 30〜80 cm"),
        "{r}"
    );
    let r = call_json(
        json!({"op": "draft", "garment": "babyvest", "values": {"bvest_shoulder": 290.0}}),
    );
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("肩幅を 28.0 cm 以下にするか、ゆとりを大きくしてください"),
        "{r}"
    );
    // 小さいゆとり・浅い袖ぐり・長い丈は注意
    let d = draft_with("babyvest", json!({"bvest_ease": 60.0}));
    assert_eq!(d["warnings"][0]["field"], "bvest_ease");
    assert!(
        d["warnings"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("6.0 cm は小さく"),
        "{d}"
    );
    let d = draft_with("babyvest", json!({"bvest_armhole": 110.0}));
    assert_eq!(d["warnings"][0]["field"], "bvest_armhole");
    let d = draft_with("babyvest", json!({"bvest_below": 150.0}));
    assert_eq!(d["warnings"][0]["field"], "bvest_below");
    let base = draft_ok("babyvest");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    // ほかのアイテムの欄（留め具・ひも・フード・大人のベストの欄）を送っても、製図は変わらない
    assert_eq!(
        draft_with(
            "babyvest",
            json!({"waist": 900.0, "hip": 700.0, "neck": 400.0, "head": 600.0, "shoulder_width": 500.0,
                "length": 300.0, "neck_width": 100.0, "hood": 1.0, "hood_cord": 1.0, "waist_cord": 1.0,
                "apron_tie": 1.0, "wrap_tie": 1.0, "sash": 1.0, "hem_allowance": 50.0, "lining": 1.0,
                "buttons": 5.0, "front_extension": 20.0, "vest_belt": 1.0, "vest_point": 60.0,
                "bust_ease": 0.0, "below_waist": 400.0, "stai_ease": 0.0, "bloomers_ease": 0.0})
        ),
        base
    );
    let g = babyvest_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("babyvest", all), base);
    assert_eq!(base["fit"]["bvest_chest"], 600.0);
    assert_eq!(base["fit"]["bvest_length"], 305.0);
    assert_eq!(base["seam"], 10.0);
    // 大人のベストは、ベビーベストの欄を読まない
    let vest = draft_ok("vest");
    assert_eq!(
        draft_with(
            "vest",
            json!({"bvest_ease": 250.0, "bvest_below": 20.0, "bvest_shoulder": 150.0,
                "bvest_armhole": 80.0, "bvest_flare": 30.0, "bvest_round": 0.0})
        ),
        vest
    );
}

fn babyhat_meta() -> Value {
    let m = call_json(json!({"op": "meta"}));
    m["garments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "babyhat")
        .unwrap()
        .clone()
}

/// ベビーの帽子の欄と号（仮の決め BH-01・BH-12・BH-13）: 採寸 2 + 形 4。チェックの欄はなく、ひも・ゴム・ボタン・スナップ・金具を使う欄もない
/// （ベビーの号で切る欄はない）。号は、ベビーの表 6（50〜95、既定 80）だけで、頭まわりはベビーの表の頭まわりの列。
/// チューリップハット・バケットハットの欄・行・既定は変えていない（頭まわりの下限 44 cm もそのまま）。
#[test]
fn babyhat_meta_lists_its_fields_and_baby_rows() {
    let g = babyhat_meta();
    assert_eq!(g["ja"], "ベビーの帽子（6 枚はぎのチューリップハット）");
    assert_eq!(g["default_size"], "80");
    let m = call_json(json!({"op": "meta"}));
    let all = m["garments"].as_array().unwrap();
    assert_eq!(all.len(), 33);
    assert_eq!(all[32]["id"], "babyhat");
    assert_eq!(all[31]["id"], "babyvest");
    assert_eq!(all[30]["id"], "tulip");
    let f = g["fields"].as_array().unwrap();
    let names: Vec<&str> = f.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "head",
            "seam_allowance",
            "bhat_ease",
            "bhat_crown",
            "bhat_brim",
            "bhat_slope"
        ]
    );
    for x in f {
        let n = x["name"].as_str().unwrap();
        assert_eq!(
            x["unit"],
            if n == "bhat_slope" { "deg" } else { "mm" },
            "{x}"
        );
        assert_eq!(
            x["group"],
            if n.starts_with("bhat_") {
                "style"
            } else {
                "body"
            }
        );
        // チェックの欄（入・切）はない。ひも・ゴム・コード・リボン・ボタン・スナップ・金具・面ファスナー・飾りの欄もない
        assert_ne!(x["unit"], "flag", "{x}");
        let ja = x["ja"].as_str().unwrap();
        assert!(
            ![
                "ひも",
                "ゴム",
                "コード",
                "リボン",
                "ボタン",
                "スナップ",
                "金具",
                "ハトメ",
                "面ファスナー",
                "ポンポン",
                "飾り"
            ]
            .iter()
            .any(|w| ja.contains(w)),
            "{ja}"
        );
    }
    let d: Vec<f64> = f.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(d, [470.0, 10.0, 15.0, 125.0, 40.0, 60.0]);
    let rows = g["sizes"].as_array().unwrap();
    let tables: String = rows.iter().map(|r| r["table"].as_str().unwrap()).collect();
    assert_eq!(tables, "bbbbbb");
    let labels: Vec<&str> = rows.iter().map(|r| r["label"].as_str().unwrap()).collect();
    assert_eq!(
        labels,
        [
            "ベビー 50",
            "ベビー 60",
            "ベビー 70",
            "ベビー 80",
            "ベビー 90",
            "ベビー 95"
        ]
    );
    // 頭まわりは、ベビーの表の頭まわりの列（243 の値のまま）。号とともに大きくなり、子ども 100 の頭まわり（51 cm）へ 1 cm でつながる
    let heads: Vec<f64> = rows
        .iter()
        .map(|r| r["values"]["head"].as_f64().unwrap())
        .collect();
    assert_eq!(heads, [340.0, 410.0, 445.0, 470.0, 490.0, 500.0]);
    let table: Vec<f64> = BABY_SIZES.iter().map(|(_, v)| v[5]).collect();
    assert_eq!(heads, table);
    assert!(heads.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(pattern_core::french::kid_head(100.0) - heads[5], 10.0);
    for r in rows {
        let v = r["values"].as_object().unwrap();
        let mut keys: Vec<&str> = v.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["bhat_brim", "bhat_crown", "head"], "{r}");
        let head = v["head"].as_f64().unwrap();
        assert_eq!(v["bhat_crown"], (0.27 * head / 5.0).round() * 5.0);
        assert_eq!(v["bhat_brim"], (0.09 * head / 5.0).round() * 5.0);
        // どの行も、ベビーの帽子の範囲の端から 2 cm 以上内側
        let (lo, hi) = pattern_core::babyhat::HEAD_RANGE;
        assert!(head >= lo + 20.0 && head <= hi - 20.0, "{r}");
    }
    // 既定の行（80）は、欄の既定と同じ値
    for (k, x) in rows[3]["values"].as_object().unwrap() {
        let fd = f.iter().find(|y| y["name"] == k.as_str()).unwrap();
        assert_eq!(&fd["default"], x, "{k}");
    }
    // ベビーの表のほかの列（かぼちゃパンツ・スタイ・ベビーベストが使う）は、今までどおり
    assert_eq!(
        BABY_SIZES[3],
        ("80", [480.0, 450.0, 470.0, 210.0, 250.0, 470.0, 155.0])
    );
    assert_eq!(
        BABY_SIZES[0],
        ("50", [340.0, 330.0, 340.0, 150.0, 220.0, 340.0, 115.0])
    );
    // チューリップハット・バケットハットは変えていない: 欄・既定・行（頭まわりの表 6 + 子ども 6。ベビーの行はない）
    let tulip = tulip_meta();
    let tf = tulip["fields"].as_array().unwrap();
    let td: Vec<f64> = tf.iter().map(|x| x["default"].as_f64().unwrap()).collect();
    assert_eq!(td, [560.0, 10.0, 15.0, 160.0, 60.0, 60.0]);
    assert!(
        tf.iter()
            .all(|x| !x["name"].as_str().unwrap().starts_with("bhat_"))
    );
    for h in [tulip, hat_meta()] {
        let tables: String = h["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["table"].as_str().unwrap())
            .collect();
        assert_eq!(tables, "hhhhhhkkkkkk");
        assert_eq!(h["default_size"], "56");
    }
}

/// ベビーの帽子の形（仮の決め BH-03〜BH-06）: どの行でも注意なしに作れ、パネルの幅 × 6 = 頭まわり + ゆとり、
/// 裾の一周 = 頭まわりの線 + 2π × つばの幅 × cos 傾き。完成形「つば広のベビーの帽子」（号の値 + 1 cm・傾き 50°）でも注意なしに作れる。
/// 頭まわりがチューリップハットの範囲（44 cm から）に入る行では、同じ値のチューリップハットと同じ線になる。
#[test]
fn babyhat_panel_matches_in_every_size() {
    let g = babyhat_meta();
    for row in g["sizes"].as_array().unwrap() {
        let brim = row["values"]["bhat_brim"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"bhat_brim": brim + 10.0, "bhat_slope": 50.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let d = draft_with("babyhat", v.clone());
            assert_eq!(d["warnings"].as_array().unwrap().len(), 0, "{row} {d}");
            let ps = d["pieces"].as_array().unwrap();
            let names: Vec<&str> = ps.iter().map(|p| p["name"].as_str().unwrap()).collect();
            assert_eq!(names, ["BabyHatPanel"]);
            let fit = &d["fit"];
            let get = |k: &str| fit[k].as_f64().unwrap();
            let head = v["head"].as_f64().unwrap();
            let (b, slope, crown) = (
                v["bhat_brim"].as_f64().unwrap(),
                v["bhat_slope"].as_f64().unwrap(),
                v["bhat_crown"].as_f64().unwrap(),
            );
            assert_eq!(get("head_line"), head + 15.0);
            assert_eq!(get("bhat_panels"), 6.0);
            assert!((6.0 * get("bhat_panel") - head - 15.0).abs() < 1e-9);
            let hem = head + 15.0 + 2.0 * std::f64::consts::PI * b * slope.to_radians().cos();
            assert!((get("bhat_hem") - hem).abs() < 0.01, "{row}");
            assert_eq!(get("bhat_length"), crown + b);
            assert_eq!((get("bhat_crown"), get("bhat_brim")), (crown, b));
            // どの行も、クラウンの深さは丸みの長さ（かぶり口 ÷ 4）より少しだけ深い: てっぺんの角は半球の舟形の 331.6°、
            // 下のまっすぐな部分は 1 cm より短い（かぶり口が、頭まわりの線のすぐ下に来る）
            assert!((get("bhat_tip_total") - 331.6).abs() < 0.1);
            assert_eq!(get("bhat_dome"), (head + 15.0) / 4.0);
            assert!(
                get("bhat_straight") > 1.0 && get("bhat_straight") < 8.0,
                "{row}"
            );
            // つばの下がりは、頭まわり × 0.095 より小さい（目にかからない目安）
            assert!(get("bhat_drop") < 0.095 * head, "{row}");
            let r = render_of(&d);
            let parts = r["parts"].as_array().unwrap();
            let len = |i: usize| parts[0]["curves"][i]["len"].as_f64().unwrap();
            assert_eq!(parts[0]["curves"].as_array().unwrap().len(), 3);
            assert!((6.0 * len(0) - hem).abs() < 0.5, "{row} {}", len(0));
            assert!((len(1) - len(2)).abs() < 1e-6);
            assert!((len(1) - get("bhat_seam")).abs() < 0.5);
            // 枚数: 表 6 + 裏 6 = 12。反転はしない。接着芯はない
            assert_eq!(parts[0]["cutn"][0], 12, "{}", parts[0]["cutn"]);
            assert_eq!(parts[0]["cutn"][1], false);
            assert!(parts[0]["fusn"].is_null());
            // チューリップハットの範囲に入る値では、同じ線（パーツの名前とラベルだけが違う）
            let tv =
                json!({"head": head, "tulip_crown": crown, "tulip_brim": b, "tulip_slope": slope});
            let t = call_json(json!({"op": "draft", "garment": "tulip", "values": tv}));
            if head >= 440.0 && crown >= 110.0 && b >= 40.0 {
                assert_eq!(t["ok"], true, "{row}");
                assert_eq!(t["pieces"][0]["paths"], ps[0]["paths"], "{row}");
                assert_eq!(t["pieces"][0]["name"], "TulipPanel");
            } else {
                // 範囲の外（ベビー 50・60 と、つば 3.5 cm の行）は、チューリップハットでは今までどおり断る
                assert_eq!(t["ok"], false, "{row}");
            }
        }
    }
}

/// ベビーの帽子の用尺（仮の決め BH-14）: 表と裏を同じ生地で裁つ 12 枚で、
/// どの行も 110 cm 幅・150 cm 幅の広げた生地と二つ折りに 0.6 m 以内で入り、DXF・PDF まで通る。接着芯の用尺はない。
#[test]
fn babyhat_cut_counts_marker_and_exports() {
    let marker = |parts: &Value, width: f64, folded: bool| {
        let m = call_json(
            json!({"op": "marker", "parts": parts, "fabric_width": width,
            "one_way": false, "folded": folded, "fusible": false}),
        );
        assert_eq!(m["ok"], true, "{m}");
        m
    };
    let r = render_of(&draft_ok("babyhat"));
    let m = marker(&r["parts"], 1100.0, false);
    assert_eq!(m["placed"].as_array().unwrap().len(), 12);
    let f = call_json(
        json!({"op": "marker", "parts": r["parts"], "fabric_width": 900.0, "one_way": false, "fusible": true}),
    );
    assert!(
        f["ok"] == false || f["placed"].as_array().is_none_or(|a| a.is_empty()),
        "{f}"
    );
    let g = babyhat_meta();
    for row in g["sizes"].as_array().unwrap() {
        let brim = row["values"]["bhat_brim"].as_f64().unwrap();
        for extra in [
            json!({}),
            json!({"bhat_brim": brim + 10.0, "bhat_slope": 50.0}),
        ] {
            let v = coat_row_values(&g, row, &extra);
            let r = render_of(&draft_with("babyhat", v));
            for (width, folded) in [
                (1100.0, false),
                (1500.0, false),
                (1100.0, true),
                (1500.0, true),
            ] {
                let m = marker(&r["parts"], width, folded);
                let meters = m["meters"].as_f64().unwrap();
                assert!(
                    (0.2..=0.6).contains(&meters),
                    "{} {extra} {width} {folded}: {meters}",
                    row["name"]
                );
                assert!(m["pdf"].as_str().unwrap().starts_with("JVBERi0"));
            }
            let x = call_json(json!({"op": "dxf", "parts": r["parts"]}));
            assert_eq!(x["ok"], true, "{x}");
            let dxf = x["dxf"].as_str().unwrap();
            assert!(dxf.contains("BABY HAT PANEL"));
            assert!(pattern_core::dxf::read_entities(dxf).unwrap().len() > 6);
            let p = call_json(json!({"op": "pdf", "parts": r["parts"], "note": "BH"}));
            assert!(p["pages"].as_u64().unwrap() >= 1, "{p}");
            assert!(p["pdf"].as_str().unwrap().starts_with("JVBERi0"));
        }
    }
}

/// ベビーの帽子の決まり（仮の決め BH-01・BH-09）: 範囲の外は断る（頭まわりは 32〜54 cm）。ほかのアイテムの欄
/// （チューリップハット・バケットハットの欄も）は読まない。既定を送っても同じ。
/// チューリップハット・バケットハットの製図は、ベビーの帽子の欄を読まず、頭まわり 44 cm より小さい値を今までどおり断る。
#[test]
fn babyhat_refuses_bad_values_and_ignores_other_fields() {
    for (v, field) in [
        (json!({"head": 310.0}), "head"),
        (json!({"head": 560.0}), "head"),
        (json!({"bhat_ease": 50.0}), "bhat_ease"),
        (json!({"bhat_crown": 70.0}), "bhat_crown"),
        (json!({"bhat_crown": 175.0}), "bhat_crown"),
        (json!({"bhat_crown": 105.0}), "bhat_crown"),
        (json!({"bhat_brim": 15.0}), "bhat_brim"),
        (json!({"bhat_brim": 80.0}), "bhat_brim"),
        (json!({"bhat_slope": 40.0}), "bhat_slope"),
        (json!({"bhat_slope": 85.0}), "bhat_slope"),
        (json!({"bhat_brim": 30.0, "bhat_slope": 50.0}), "bhat_slope"),
        (json!({"seam_allowance": 20.0}), "seam_allowance"),
        (json!({"head": "x"}), "head"),
    ] {
        let r = call_json(json!({"op": "draft", "garment": "babyhat", "values": v}));
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!(r["field"], field, "{v}: {r}");
    }
    let r = call_json(json!({"op": "draft", "garment": "babyhat", "values": {"head": 560.0}}));
    let reason = r["reason"].as_str().unwrap();
    assert!(
        reason.contains("頭まわりは 32〜54 cm") && reason.contains("チューリップハット"),
        "{r}"
    );
    let r =
        call_json(json!({"op": "draft", "garment": "babyhat", "values": {"bhat_crown": 105.0}}));
    assert!(
        r["reason"]
            .as_str()
            .unwrap()
            .contains("クラウンの深さを 11 cm 以上にしてください")
            || r["reason"]
                .as_str()
                .unwrap()
                .contains("クラウンの深さを 11.0 cm 以上にしてください"),
        "{r}"
    );
    // きついゆとり・大きすぎるゆとり・浅いクラウン・深いクラウン・目にかかるつば・広すぎるつばは注意
    for (v, field, text) in [
        (json!({"bhat_ease": 0.0}), "bhat_ease", "小さく"),
        (json!({"bhat_ease": 30.0}), "bhat_ease", "顔にかかりやすく"),
        (json!({"bhat_crown": 110.0}), "bhat_crown", "11.0 cm は浅く"),
        (json!({"bhat_crown": 150.0}), "bhat_crown", "深く"),
        (
            json!({"bhat_brim": 55.0}),
            "bhat_brim",
            "ベビーの目にかかります",
        ),
        (
            json!({"bhat_brim": 60.0, "bhat_slope": 45.0}),
            "bhat_brim",
            "後ろのつばが押されて",
        ),
    ] {
        let d = draft_with("babyhat", v.clone());
        assert_eq!(d["warnings"].as_array().unwrap().len(), 1, "{v} {d}");
        assert_eq!(d["warnings"][0]["field"], field, "{v}");
        assert!(
            d["warnings"][0]["reason"].as_str().unwrap().contains(text),
            "{d}"
        );
    }
    let base = draft_ok("babyhat");
    assert_eq!(base["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(
        draft_with(
            "babyhat",
            json!({"bust": 500.0, "waist": 900.0, "hip": 700.0, "length": 300.0, "back_length": 300.0,
                "neck": 300.0, "hood": 1.0, "hood_cord": 1.0, "waist_cord": 1.0, "apron_tie": 1.0,
                "wrap_tie": 1.0, "sash": 1.0, "hem_allowance": 50.0, "lining": 1.0, "elastic_waist": 1.0,
                "hat_ease": 0.0, "hat_height": 130.0, "hat_taper": 0.0, "hat_brim": 120.0, "hat_slope": 15.0,
                "tulip_ease": 0.0, "tulip_crown": 230.0, "tulip_brim": 100.0, "tulip_slope": 80.0})
        ),
        base
    );
    let g = babyhat_meta();
    let mut all = json!({});
    for f in g["fields"].as_array().unwrap() {
        all[f["name"].as_str().unwrap()] = f["default"].clone();
    }
    assert_eq!(draft_with("babyhat", all).to_string(), base.to_string());
    assert_eq!(base["fit"]["head_line"], 485.0);
    assert_eq!(base["fit"]["bhat_crown"], 125.0);
    assert_eq!(base["fit"]["bhat_brim"], 40.0);
    assert_eq!(base["fit"]["bhat_length"], 165.0);
    assert_eq!(base["seam"], 10.0);
    // チューリップハット・バケットハットは、ベビーの帽子の欄を読まない
    let extra =
        json!({"bhat_ease": 0.0, "bhat_crown": 170.0, "bhat_brim": 70.0, "bhat_slope": 80.0});
    for id in ["tulip", "hat"] {
        assert_eq!(draft_with(id, extra.clone()), draft_ok(id), "{id}");
        // 頭まわりの下限は、今までどおり 44 cm（ベビー 50・60 の頭まわりは断る）
        for head in [340.0, 410.0, 435.0] {
            let r = call_json(json!({"op": "draft", "garment": id, "values": {"head": head}}));
            assert_eq!(r["ok"], false, "{id} {head}");
            assert_eq!(r["field"], "head", "{id} {head}");
            assert!(
                r["reason"].as_str().unwrap().contains("44〜66 cm"),
                "{id}: {r}"
            );
        }
    }
    assert_eq!(draft_ok("tulip")["fit"]["head_line"], 575.0);
    assert_eq!(draft_ok("tulip")["pieces"][0]["name"], "TulipPanel");
}
