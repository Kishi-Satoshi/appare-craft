//! ブラウザ版の入口。`call` に JSON の依頼を渡すと JSON の答えを返す（wasm32 では `extern "C"` で出す）。
//!
//! 依頼の `op`:
//! - `meta`: アイテム、採寸項目（名前、日本語名、既定値 mm）、号数の表。
//! - `draft`: アイテムと採寸値（mm）から型紙の制御点。袖と衿は長さを合わせ込む。
//! - `render`: 制御点（点の編集を足したもの）から、仕上がり線・裁ち線などの折れ線。
//! - `pdf`: 折れ線から実寸の A4 分割 PDF（base64）。
//! - `dxf`: 折れ線から DXF（LINE、層は CUT / STITCH / DART / GRAIN / NOTCH / LABEL）。
//! - `marker`: 裁ち線と地の目線から一枚裁ちの配置と用尺、マーキング PDF（base64）。
//!
//! 失敗は `{"ok": false, "field": 項目名, "reason": 理由}`。

use pattern_core::dxf::{Ent, Layer, Text, write_dxf};
use pattern_core::facing::neck_facings;
use pattern_core::flare::{FlareMeasurements, flare_skirt, warnings_flare};
use pattern_core::gather::{GatherMeasurements, gather_skirt, warnings_gather};
use pattern_core::geom::{self, P};
use pattern_core::marker::{self, MarkerPiece};
use pattern_core::pdf::tiled_pdf_with;
use pattern_core::sizes::{BUST_SIZES, SIZES};
use pattern_core::{
    ALineOptions, BodiceMeasurements, CollarOptions, Curve, Expr, Label, PantsMeasurements, Path,
    Piece, Pt, Role, SkirtMeasurements, SleeveOptions, a_line_skirt, bodice_block,
    cap_adjust_secant, cap_adjust_step, collar_adjust_secant, collar_adjust_step, collar_piece,
    collar_sizes, pants, sleeve_piece, tight_skirt, validate_a_line, validate_bodice,
    validate_collar, validate_pants, validate_sleeve, warnings, warnings_bodice, warnings_collar,
    warnings_pants,
};
use serde_json::{Value, json};

type Res = Result<Value, (String, String)>;

fn fail(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// アイテムの一覧（id、日本語名）。
const GARMENTS: [(&str, &str); 8] = [
    ("tight", "タイトスカート"),
    ("aline", "Aラインスカート"),
    ("flare", "フレアスカート（円形・半円）"),
    ("gather", "ギャザースカート（ティアード）"),
    ("bodice", "身頃原型"),
    ("bodice_sleeve", "身頃原型＋袖"),
    ("bodice_sleeve_collar", "身頃原型＋袖＋衿"),
    ("pants", "ストレートパンツ"),
];

/// 依頼を処理して JSON 文字列を返す。
pub fn handle(req: &str) -> String {
    let out = match serde_json::from_str::<Value>(req) {
        Err(e) => Err(fail("", format!("JSON を読めません: {e}"))),
        Ok(v) => match v["op"].as_str().unwrap_or("") {
            "meta" => Ok(meta()),
            "draft" => draft(&v),
            "render" => render(&v),
            "pdf" => pdf(&v),
            "dxf" => dxf(&v),
            "marker" => marker_op(&v),
            op => Err(fail("op", format!("知らない op です: {op}"))),
        },
    };
    match out {
        Ok(mut v) => {
            v["ok"] = json!(true);
            v.to_string()
        }
        Err((field, reason)) => json!({"ok": false, "field": field, "reason": reason}).to_string(),
    }
}

/// 見返し幅の既定（mm）。
const FACING_WIDTH: f64 = 50.0;

fn fields_json(list: &[(&str, f64, &str)], group: &str) -> Vec<Value> {
    list.iter()
        .map(|(n, v, ja)| {
            let unit = match *n {
                "sweep" => "deg",
                "gather" | "tier_gather" => "ratio",
                "tiers" => "count",
                _ => "mm",
            };
            json!({"name": n, "ja": ja, "default": v, "group": group, "unit": unit})
        })
        .collect()
}

fn garment_fields(id: &str) -> Vec<Value> {
    let skirt = SkirtMeasurements::default();
    let bodice = BodiceMeasurements::default();
    let mut f = Vec::new();
    match id {
        "tight" | "aline" => {
            f.extend(fields_json(&skirt.fields(), "body"));
            if id == "aline" {
                f.extend(fields_json(
                    &[("flare", ALineOptions::default().flare, "裾の広がり")],
                    "style",
                ));
            }
        }
        "pants" => f.extend(fields_json(&PantsMeasurements::default().fields(), "body")),
        "flare" => f.extend(fields_json(&FlareMeasurements::default().fields(), "body")),
        "gather" => f.extend(fields_json(&GatherMeasurements::default().fields(), "body")),
        _ => {
            f.extend(fields_json(&bodice.fields(), "body"));
            if id != "bodice" {
                f.extend(fields_json(&SleeveOptions::default().fields(), "sleeve"));
            }
            if id == "bodice_sleeve_collar" {
                f.extend(fields_json(&CollarOptions::default().fields(), "collar"));
            }
            f.extend(fields_json(
                &[("facing_width", FACING_WIDTH, "見返し幅（0 で作らない）")],
                "facing",
            ));
        }
    }
    f
}

/// 号数の表: アイテムごとに、号と、その号で決まる項目の値。
fn size_rows(id: &str) -> Vec<Value> {
    match id {
        "flare" | "gather" => SIZES
            .iter()
            .map(|(n, w, _)| json!({"name": n, "values": {"waist": w}}))
            .collect(),
        "tight" | "aline" | "pants" => SIZES
            .iter()
            .map(|(n, w, h)| json!({"name": n, "values": {"waist": w, "hip": h}}))
            .collect(),
        _ => SIZES
            .iter()
            .zip(BUST_SIZES)
            .map(|((n, w, _), (_, b))| json!({"name": n, "values": {"waist": w, "bust": b}}))
            .collect(),
    }
}

fn meta() -> Value {
    let garments: Vec<Value> = GARMENTS
        .iter()
        .map(|(id, ja)| json!({"id": id, "ja": ja, "fields": garment_fields(id), "sizes": size_rows(id)}))
        .collect();
    json!({"garments": garments})
}

fn read_into<'a>(values: &Value, slots: impl IntoIterator<Item = (&'static str, &'a mut f64)>) {
    for (name, slot) in slots {
        if let Some(v) = values.get(name).and_then(Value::as_f64) {
            *slot = v;
        } else if values.get(name).is_some() {
            *slot = f64::NAN;
        }
    }
}

fn warn_json(w: Vec<(String, String)>) -> Value {
    json!(
        w.into_iter()
            .map(|(f, r)| json!({"field": f, "reason": r}))
            .collect::<Vec<_>>()
    )
}

/// 補正の値 k を、残差 `residual(k)` が 0 になるよう合わせる（step の後に割線法、残差 ≤ 0.1 mm まで最大 8 回）。
fn fit(
    residual: &dyn Fn(f64) -> Result<f64, (String, String)>,
    step: fn(f64, f64) -> f64,
    secant: fn(f64, f64, f64, f64) -> f64,
) -> Result<(f64, f64), (String, String)> {
    let (mut k0, mut r0) = (0.0, residual(0.0)?);
    if r0.abs() <= 0.1 {
        return Ok((k0, r0));
    }
    let mut k1 = step(k0, r0);
    let mut r1 = residual(k1)?;
    for _ in 0..8 {
        if r1.abs() <= 0.1 {
            break;
        }
        let k2 = secant(k0, r0, k1, r1);
        (k0, r0) = (k1, r1);
        k1 = k2;
        r1 = residual(k1)?;
    }
    Ok((k1, r1))
}

fn spline_len(p: &Piece, n: usize) -> Result<f64, (String, String)> {
    let v = geom::stitch_spline_lengths(p, n);
    if v.len() != 1 {
        return Err(fail(
            "",
            format!("{}: 通過点 {n} 個の曲線が {} 本あります", p.name, v.len()),
        ));
    }
    Ok(v[0])
}

fn draft(v: &Value) -> Res {
    let id = v["garment"].as_str().unwrap_or("");
    let values = &v["values"];
    let mut fitv = json!({});
    let (pieces, warns) = match id {
        "tight" | "aline" => {
            let mut m = SkirtMeasurements::default();
            read_into(values, m.fields_mut());
            if id == "tight" {
                (tight_skirt(&m)?, warnings(&m))
            } else {
                let mut o = ALineOptions::default();
                read_into(values, [("flare", &mut o.flare)]);
                validate_a_line(&m, &o)?;
                (a_line_skirt(&m, &o)?, warnings(&m))
            }
        }
        "flare" => {
            let mut m = FlareMeasurements::default();
            read_into(values, m.fields_mut());
            (flare_skirt(&m)?, warnings_flare(&m))
        }
        "gather" => {
            let mut m = GatherMeasurements::default();
            read_into(values, m.fields_mut());
            (gather_skirt(&m)?, warnings_gather(&m))
        }
        "pants" => {
            let mut m = PantsMeasurements::default();
            read_into(values, m.fields_mut());
            validate_pants(&m)?;
            (pants(&m)?, warnings_pants(&m))
        }
        "bodice" | "bodice_sleeve" | "bodice_sleeve_collar" => {
            let mut m = BodiceMeasurements::default();
            read_into(values, m.fields_mut());
            validate_bodice(&m)?;
            let mut pieces = bodice_block(&m)?;
            let mut w = warnings_bodice(&m);
            let piece = |n: &str| pieces.iter().find(|p| p.name == n).cloned();
            let (front, back) = (
                piece("FrontBodice").ok_or_else(|| fail("", "前身頃がありません"))?,
                piece("BackBodice").ok_or_else(|| fail("", "後ろ身頃がありません"))?,
            );
            if id != "bodice" {
                let mut o = SleeveOptions::default();
                read_into(values, o.fields_mut());
                let armhole = spline_len(&front, 4)? + spline_len(&back, 4)?;
                let (k, r) = fit(
                    &|k| {
                        validate_sleeve(&m, &o, k)?;
                        Ok(spline_len(&sleeve_piece(&m, &o, k)?, 7)? - armhole - o.cap_ease)
                    },
                    cap_adjust_step,
                    cap_adjust_secant,
                )?;
                fitv["sleeve_cap_adjust"] = json!(k);
                fitv["cap_ease_actual"] = json!(o.cap_ease + r);
                if r.abs() > 1.0 {
                    w.push(fail(
                        "cap_ease",
                        format!("袖山と袖ぐりの差が {:.1} mm になりました", o.cap_ease + r),
                    ));
                }
                pieces.push(sleeve_piece(&m, &o, k)?);
            }
            if id == "bodice_sleeve_collar" {
                let mut o = CollarOptions::default();
                read_into(values, o.fields_mut());
                let neck = 2.0 * (spline_len(&front, 3)? + spline_len(&back, 3)?);
                let (k, r) = fit(
                    &|k| {
                        validate_collar(&m, &o, k)?;
                        let c = collar_piece(&m, &o, k)?;
                        let curves = geom::stitch_spline_lengths(&c, 3);
                        if curves.len() != 2 {
                            return Err(fail(
                                "",
                                format!("衿の付け線の曲線が {} 本あります", curves.len()),
                            ));
                        }
                        Ok(
                            2.0 * collar_sizes(&m, &o, k).straight + curves.iter().sum::<f64>()
                                - neck,
                        )
                    },
                    collar_adjust_step,
                    collar_adjust_secant,
                )?;
                fitv["collar_length_adjust"] = json!(k);
                fitv["collar_residual"] = json!(r);
                w.extend(warnings_collar(&m, &o, k));
                if r.abs() > 1.0 {
                    w.push(fail(
                        "collar_height",
                        format!("衿の付け線と衿ぐりの差が {r:.1} mm になりました"),
                    ));
                }
                pieces.push(collar_piece(&m, &o, k)?);
            }
            // 見返しは最後に、全パーツの裁ち線より下に置く
            let mut fw = FACING_WIDTH;
            read_into(values, [("facing_width", &mut fw)]);
            let seam = values
                .get("seam_allowance")
                .and_then(Value::as_f64)
                .unwrap_or(10.0);
            let low = pieces
                .iter()
                .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                .map(|q| q.1)
                .fold(0.0, f64::min);
            let back_dx = back.outside.0 + 100.0;
            pieces.extend(neck_facings(&m, fw, back_dx, low - seam - 150.0)?);
            (pieces, w)
        }
        _ => return Err(fail("garment", format!("知らないアイテムです: {id}"))),
    };
    let seam = values
        .get("seam_allowance")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    Ok(json!({
        "pieces": pieces.iter().map(piece_json).collect::<Vec<_>>(),
        "warnings": warn_json(warns),
        "fit": fitv,
        "seam": seam,
    }))
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Stitch => "Stitch",
        Role::AllowanceBase => "AllowanceBase",
        Role::Dart => "Dart",
        Role::Grain => "Grain",
        Role::Notch => "Notch",
    }
}

fn role_of(s: &str) -> Option<Role> {
    Some(match s {
        "Stitch" => Role::Stitch,
        "AllowanceBase" => Role::AllowanceBase,
        "Dart" => Role::Dart,
        "Grain" => Role::Grain,
        "Notch" => Role::Notch,
        _ => return None,
    })
}

fn pts_json(p: &[P]) -> Value {
    json!(
        p.iter()
            .map(|q| [round4(q.0), round4(q.1)])
            .collect::<Vec<_>>()
    )
}

fn round4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

fn piece_json(p: &Piece) -> Value {
    let paths: Vec<Value> = p
        .paths
        .iter()
        .map(|path| {
            let (kind, closed) = match &path.curve {
                Curve::Polyline { closed, .. } => ("poly", *closed),
                Curve::Spline { .. } => ("spline", false),
            };
            let pts: Vec<Value> = geom::control_points(path)
                .iter()
                .map(|q| json!([q.0, q.1]))
                .collect();
            json!({"role": role_name(path.role), "kind": kind, "closed": closed, "pts": pts})
        })
        .collect();
    let labels: Vec<Value> = p
        .labels
        .iter()
        .map(|l| json!({"at": [l.at.x.value, l.at.y.value], "en": l.text_en, "ja": l.text_ja}))
        .collect();
    json!({"name": p.name, "paths": paths, "labels": labels})
}

fn pt_of(v: &Value) -> Option<P> {
    Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
}

fn pts_of(v: &Value) -> Vec<P> {
    v.as_array()
        .map(|a| a.iter().filter_map(pt_of).collect())
        .unwrap_or_default()
}

fn piece_of(v: &Value) -> Result<Piece, (String, String)> {
    let mut paths = Vec::new();
    for p in v["paths"].as_array().into_iter().flatten() {
        let role = role_of(p["role"].as_str().unwrap_or(""))
            .ok_or_else(|| fail("paths", "線の役割が不明です"))?;
        let pts: Vec<Pt> = pts_of(&p["pts"])
            .into_iter()
            .map(|(x, y)| Pt {
                x: Expr::mm(x),
                y: Expr::mm(y),
            })
            .collect();
        if pts
            .iter()
            .any(|q| !q.x.value.is_finite() || !q.y.value.is_finite())
        {
            return Err(fail("paths", "点の座標が数値ではありません"));
        }
        let curve = if p["kind"] == "spline" {
            Curve::Spline { pts }
        } else {
            Curve::Polyline {
                pts,
                closed: p["closed"].as_bool().unwrap_or(false),
            }
        };
        paths.push(Path { role, curve });
    }
    let labels = v["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let (x, y) = pt_of(&l["at"])?;
            Some(Label {
                at: Pt {
                    x: Expr::mm(x),
                    y: Expr::mm(y),
                },
                text_en: l["en"].as_str().unwrap_or("").into(),
                text_ja: l["ja"].as_str().unwrap_or("").into(),
                height: 8.0,
            })
        })
        .collect();
    Ok(Piece {
        name: v["name"].as_str().unwrap_or("").into(),
        paths,
        labels,
        outside: (0.0, 0.0),
    })
}

/// 仕上がり線のスプラインの長さ（通過点の数ごと）。袖山と袖ぐりなどの確認に使う。
fn stitch_curves(p: &Piece) -> Vec<Value> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(|q| {
            let n = geom::control_points(q).len();
            let kind = if matches!(q.curve, Curve::Spline { .. }) {
                "spline"
            } else {
                "poly"
            };
            // 選んで測るための区間: スプラインは 1 本、折れ線は辺ごと
            let segs: Vec<Value> = match &q.curve {
                Curve::Spline { .. } => vec![json!({
                    "len": geom::length(&geom::sample(q, 200)),
                    "pts": pts_json(&geom::sample(q, geom::PER)),
                })],
                Curve::Polyline { closed, .. } => {
                    let mut c = geom::control_points(q);
                    if *closed && !c.is_empty() {
                        c.push(c[0]);
                    }
                    c.windows(2)
                        .map(|w| json!({"len": (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1), "pts": pts_json(w)}))
                        .collect()
                }
            };
            json!({"kind": kind, "n": n, "len": geom::length(&geom::sample(q, 200)), "segs": segs})
        })
        .collect()
}

fn render(v: &Value) -> Res {
    let seam = v["seam"].as_f64().unwrap_or(10.0);
    if !(seam > 0.0 && seam <= 100.0) {
        return Err(fail("seam_allowance", "縫い代は 0〜100 mm にしてください"));
    }
    let mut out = Vec::new();
    for pv in v["pieces"].as_array().into_iter().flatten() {
        let p = piece_of(pv)?;
        let stitch = geom::contour(&p, Role::Stitch, geom::PER);
        let base = geom::contour(&p, Role::AllowanceBase, geom::PER);
        let cut = if base.len() > 2 {
            geom::offset(&base, seam)
        } else {
            Vec::new()
        };
        let open = |r: Role| -> Vec<Value> {
            p.paths
                .iter()
                .filter(|q| q.role == r)
                .map(|q| pts_json(&geom::sample(q, geom::PER)))
                .collect()
        };
        let area = geom::signed_area(&stitch).abs();
        out.push(json!({
            "name": p.name,
            "stitch": pts_json(&stitch),
            "cut": pts_json(&cut),
            "darts": open(Role::Dart),
            "grain": open(Role::Grain),
            "notch": open(Role::Notch),
            "labels": pv["labels"],
            "perimeter": geom::length(&stitch) + stitch.first().zip(stitch.last()).map_or(0.0, |(a, z)| (a.0 - z.0).hypot(a.1 - z.1)),
            "area": area,
            "curves": stitch_curves(&p),
        }));
    }
    Ok(json!({"parts": out}))
}

/// 描画済みのパーツ（`render` の答えの形）。
struct Part {
    name: String,
    stitch: Vec<P>,
    cut: Vec<P>,
    darts: Vec<Vec<P>>,
    grain: Vec<Vec<P>>,
    notch: Vec<Vec<P>>,
    labels: Vec<(P, String)>,
}

fn parts_of(v: &Value) -> Vec<Part> {
    let many =
        |x: &Value| -> Vec<Vec<P>> { x.as_array().into_iter().flatten().map(pts_of).collect() };
    v["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Part {
            name: p["name"].as_str().unwrap_or("").into(),
            stitch: pts_of(&p["stitch"]),
            cut: pts_of(&p["cut"]),
            darts: many(&p["darts"]),
            grain: many(&p["grain"]),
            notch: many(&p["notch"]),
            labels: p["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| Some((pt_of(&l["at"])?, l["en"].as_str()?.to_string())))
                .collect(),
        })
        .collect()
}

fn closed(p: &[P]) -> Vec<P> {
    let mut v = p.to_vec();
    if let Some(&f) = p.first() {
        v.push(f);
    }
    v
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn pdf(v: &Value) -> Res {
    let parts = parts_of(v);
    let mut paths = Vec::new();
    let mut texts = Vec::new();
    for p in &parts {
        paths.push(closed(&p.stitch));
        if !p.cut.is_empty() {
            paths.push(closed(&p.cut));
        }
        paths.extend(p.darts.iter().chain(&p.grain).chain(&p.notch).cloned());
        texts.extend(p.labels.iter().cloned());
    }
    let note = v["note"].as_str().unwrap_or("");
    let (bytes, t) = tiled_pdf_with(&paths, &texts, note);
    Ok(json!({"pdf": b64(&bytes), "pages": t.pages}))
}

fn dxf(v: &Value) -> Res {
    let parts = parts_of(v);
    let mut ents = Vec::new();
    let mut texts = Vec::new();
    let mut lines = |pts: &[P], layer: Layer| {
        for w in pts.windows(2) {
            if (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) > 1e-9 {
                ents.push((Ent::Line(w[0], w[1]), layer));
            }
        }
    };
    for p in &parts {
        lines(&closed(&p.stitch), Layer::Stitch);
        if !p.cut.is_empty() {
            lines(&closed(&p.cut), Layer::Cut);
        }
        for d in &p.darts {
            lines(d, Layer::Dart);
        }
        for g in &p.grain {
            lines(g, Layer::Grain);
        }
        for n in &p.notch {
            lines(n, Layer::Notch);
        }
        for (at, t) in &p.labels {
            texts.push(Text {
                at: *at,
                height: 10.0,
                text: t.clone(),
            });
        }
    }
    let text = write_dxf(&ents, &texts).map_err(|e| fail("", e))?;
    Ok(json!({"dxf": text}))
}

fn marker_op(v: &Value) -> Res {
    let width = v["fabric_width"].as_f64().unwrap_or(f64::NAN);
    if !(600.0..=2000.0).contains(&width) {
        return Err(fail("fabric_width", "生地幅は 600〜2000 mm にしてください"));
    }
    let one_way = v["one_way"].as_bool().unwrap_or(false);
    let mut pieces = Vec::new();
    for p in parts_of(v) {
        if p.cut.len() < 3 {
            continue;
        }
        let grain = p
            .grain
            .iter()
            .filter(|g| g.len() >= 2)
            .map(|g| (g[0], g[g.len() - 1]))
            .max_by(|a, b| {
                let l = |s: &(P, P)| (s.1.0 - s.0.0).hypot(s.1.1 - s.0.1);
                l(a).total_cmp(&l(b))
            })
            .unwrap_or(((0.0, 0.0), (0.0, 1.0)));
        let (count, mirror_second) = marker::cut_counts(&p.name);
        pieces.push(MarkerPiece {
            name: p.name,
            outline: p.cut,
            grain,
            count,
            mirror_second,
        });
    }
    if pieces.is_empty() {
        return Err(fail("", "並べるパーツがありません"));
    }
    let usable = marker::usable_width(width);
    let l = marker::layout(&pieces, usable, one_way).map_err(|e| fail("fabric_width", e))?;
    let placed: Vec<Value> = l
        .placed
        .iter()
        .map(|p| json!({"name": p.name, "outline": pts_json(&p.outline), "mirrored": p.mirrored, "rotated": p.rotated}))
        .collect();
    Ok(json!({
        "length": l.length,
        "meters": marker::meters(l.length),
        "efficiency": l.efficiency,
        "usable": usable,
        "placed": placed,
        "pdf": b64(&marker::marker_pdf(&l, width)),
    }))
}

// ---- wasm の入口 ----

/// `len` バイトの領域を確保して先頭を返す（JS が依頼を書き込む）。
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// `alloc` や `call` の答えの領域を返す。
///
/// # Safety
/// `ptr` と `len` は `alloc` または `call` が返した組であること。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    unsafe { drop(Vec::from_raw_parts(ptr, 0, len.max(1))) };
}

/// 依頼（UTF-8 の JSON、`ptr` から `len` バイト）を処理し、答えの (ptr << 32 | len) を返す。
///
/// # Safety
/// `ptr` から `len` バイトが読めること。依頼の領域はここで返す。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(ptr: *mut u8, len: usize) -> u64 {
    let req = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    let out = handle(&String::from_utf8_lossy(&req))
        .into_bytes()
        .into_boxed_slice();
    let n = out.len();
    let p = Box::into_raw(out) as *mut u8;
    ((p as usize as u64) << 32) | n as u64
}

#[cfg(test)]
mod tests;
