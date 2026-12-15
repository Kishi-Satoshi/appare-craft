//! Task 0 の使い捨て試作。プラグイン経由で製図に使うコマンドが通るかを確かめる。
//! 区切り A の終わり（Task 8）で消す。

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, files};
use exports::craft::plugin::entry::Guest;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        match entry.as_str() {
            "probe" => probe(&params).map(|v| v.to_string()),
            _ => Err(invalid("entry", format!("no entry `{entry}`"))),
        }
    }
}

/// コマンドを呼び、回数を数える。
struct Host {
    calls: usize,
}

impl Host {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, PluginError> {
        self.calls += 1;
        let reply = commands::run(command, &args.to_string())?;
        serde_json::from_str(&reply).map_err(|e| invalid(command, e))
    }

    fn dxf(&mut self, args: Value) -> Result<String, PluginError> {
        let reply = self.run("sketch.export_dxf", args)?;
        reply["dxf"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid("sketch.export_dxf", "reply has no `dxf` text"))
    }

    fn param(&mut self, name: &str) -> Result<Value, PluginError> {
        let list = self.run("parameters.list", json!({"filter": "user"}))?;
        let row = list["parameters"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["name"] == name))
            .ok_or_else(|| invalid(name, "parameter not listed"))?;
        Ok(json!({"expression": row["expression"], "value": row["value"]}))
    }
}

fn probe(params: &Value) -> Result<Value, PluginError> {
    let fail = params["fail"].as_bool().unwrap_or(false);
    let write = params["write"].as_bool().unwrap_or(true);
    let mut h = Host { calls: 0 };

    // 1. 採寸パラメータと、別のパラメータを参照するパラメータ
    h.run("parameters.add", json!({"name": "w", "expression": "100 mm"}))?;
    h.run("parameters.add", json!({"name": "w3", "expression": "120 mm"}))?;
    h.run("parameters.add", json!({"name": "w2", "expression": "w"}))?;

    // 2. 式で引いた直線 3 本とスプライン 2 本の閉じた輪郭
    h.run("sketch.create", json!({"name": "Probe", "plane": "XY"}))?;
    h.run(
        "sketch.line",
        json!({"points": [[0, 0], ["w", 0], ["w", "w"], [0, "w"]], "ids": ["a", "b", "c"]}),
    )?;
    let s1 = h.run(
        "sketch.spline.fit_point",
        json!({"points": ["c.end", ["w * 0.35", "w * 0.6"], ["w * 0.2", "w * 0.4"]]}),
    )?;
    let s1_id = first_curve(&s1)?;
    // 前のスプラインの終点を ID で渡してつなぐ
    let s2 = h.run(
        "sketch.spline.fit_point",
        json!({"points": [format!("{s1_id}.end"), ["w * 0.1", "w * 0.2"], "a.start"]}),
    )?;
    let s2_id = first_curve(&s2)?;

    // 3. 縫い代（チェーン全体をオフセット）
    let offset = h.run(
        "sketch.offset",
        json!({"curves": ["a"], "distance": 10, "side": [50, -50], "param": "seam"}),
    )?;

    // 4. 日本語ラベル
    let text = h.run("sketch.text", json!({"text": "前スカート", "at": [45, 60], "height": 8}))?;
    let text_curves = text["created"]["curves"].as_array().map_or(0, Vec::len);
    h.run("sketch.finish", json!({}))?;

    // 5. DXF の図形の種類を出し方ごとに調べる
    let dxf_default = h.dxf(json!({"sketch": "Probe", "units": "mm"}))?;
    let dxf_exact = h.dxf(json!({"sketch": "Probe", "units": "mm", "curves": "exact"}))?;
    let dxf_roles = h.dxf(json!({"sketch": "Probe", "units": "mm", "layers": "roles", "join": true}))?;
    let ents_default = entities(&dxf_default);

    // 6. パラメータ参照の付け替え
    let w2_before = h.param("w2")?;
    h.run("parameters.change", json!({"name": "w2", "expression": "w3"}))?;
    let w2_after = h.param("w2")?;

    // 7. 採寸値を変えると形が追従するか
    let bbox_before = bbox(&ents_default);
    h.run("parameters.change", json!({"name": "w", "expression": "200 mm"}))?;
    let dxf_changed = h.dxf(json!({"sketch": "Probe", "units": "mm"}))?;
    let bbox_after = bbox(&entities(&dxf_changed));

    // 8. 許可フォルダへの書き込み（DXF と、DXF から作った実寸 PDF）
    let pdf = pdf_from(&ents_default);
    if write {
        files::write_file("output", "probe.dxf", dxf_default.as_bytes())?;
        files::write_file("output", "probe-exact.dxf", dxf_exact.as_bytes())?;
        files::write_file("output", "probe.pdf", &pdf)?;
    }

    // 9. 故意の失敗: ここまでの変更が残るかは呼び出し側で確かめる
    if fail {
        h.run("parameters.add", json!({"name": "w", "expression": "1 mm"}))?;
    }

    Ok(json!({
        "calls": h.calls,
        "spline_ids": [s1_id, s2_id],
        "offset_curves": offset["curves"].as_array().map_or(0, Vec::len),
        "text_curves": text_curves,
        "dxf": {
            "default": kinds(&ents_default),
            "exact": kinds(&entities(&dxf_exact)),
            "roles_join": kinds(&entities(&dxf_roles)),
        },
        "w2": {"before": w2_before, "after": w2_after},
        "bbox": {"w100": bbox_before, "w200": bbox_after},
        "pdf_bytes": pdf.len(),
    }))
}

fn first_curve(reply: &Value) -> Result<String, PluginError> {
    reply["curves"][0]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("sketch.spline.fit_point", "reply has no curve id"))
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
}

/// DXF の ENTITIES 節の 1 図形: 種類、層、グループコードの値。
struct Entity {
    kind: String,
    layer: String,
    codes: Vec<(i32, String)>,
}

impl Entity {
    fn num(&self, code: i32) -> f64 {
        self.codes
            .iter()
            .find(|(c, _)| *c == code)
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0.0)
    }

    /// 線として描く点列（mm）。
    fn points(&self) -> Vec<(f64, f64)> {
        match self.kind.as_str() {
            "LINE" => vec![(self.num(10), self.num(20)), (self.num(11), self.num(21))],
            "ARC" => {
                let (cx, cy, r) = (self.num(10), self.num(20), self.num(40));
                let (a0, mut a1) = (self.num(50), self.num(51));
                if a1 <= a0 {
                    a1 += 360.0;
                }
                let n = (((a1 - a0) / 5.0).ceil() as usize).max(2);
                (0..=n)
                    .map(|i| {
                        let t = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians();
                        (cx + r * t.cos(), cy + r * t.sin())
                    })
                    .collect()
            }
            _ => {
                // LWPOLYLINE / SPLINE: 頂点（制御点）を順に結ぶ。試作なので膨らみは無視する。
                let xs = self.codes.iter().filter(|(c, _)| *c == 10);
                let ys = self.codes.iter().filter(|(c, _)| *c == 20);
                xs.zip(ys)
                    .filter_map(|((_, x), (_, y))| Some((x.parse().ok()?, y.parse().ok()?)))
                    .collect()
            }
        }
    }
}

fn entities(text: &str) -> Vec<Entity> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out = Vec::new();
    let mut in_entities = false;
    let mut cur: Option<Entity> = None;
    for pair in lines.chunks(2) {
        let [code, value] = pair else { break };
        let code: i32 = code.parse().unwrap_or(-1);
        if code == 2 && *value == "ENTITIES" {
            in_entities = true;
            continue;
        }
        if !in_entities {
            continue;
        }
        if code == 0 {
            if let Some(e) = cur.take() {
                out.push(e);
            }
            if *value == "ENDSEC" {
                in_entities = false;
            } else {
                cur = Some(Entity { kind: value.to_string(), layer: "0".into(), codes: Vec::new() });
            }
        } else if let Some(e) = cur.as_mut() {
            if code == 8 {
                e.layer = value.to_string();
            }
            e.codes.push((code, value.to_string()));
        }
    }
    out
}

/// 種類と層ごとの数。
fn kinds(ents: &[Entity]) -> Value {
    let mut m: BTreeMap<String, u64> = BTreeMap::new();
    for e in ents {
        *m.entry(format!("{}@{}", e.kind, e.layer)).or_default() += 1;
    }
    Value::Object(m.into_iter().map(|(k, v)| (k, json!(v))).collect::<Map<_, _>>())
}

fn bbox(ents: &[Entity]) -> Value {
    let pts: Vec<(f64, f64)> = ents.iter().flat_map(Entity::points).collect();
    if pts.is_empty() {
        return Value::Null;
    }
    let fold = |f: fn(f64, f64) -> f64, init: f64, sel: fn(&(f64, f64)) -> f64| {
        pts.iter().map(sel).fold(init, f)
    };
    let (x0, x1) = (fold(f64::min, f64::MAX, |p| p.0), fold(f64::max, f64::MIN, |p| p.0));
    let (y0, y1) = (fold(f64::min, f64::MAX, |p| p.1), fold(f64::max, f64::MIN, |p| p.1));
    let r = |v: f64| (v * 1000.0).round() / 1000.0;
    json!({"min": [r(x0), r(y0)], "max": [r(x1), r(y1)], "width": r(x1 - x0), "height": r(y1 - y0)})
}

/// 全図形を 1 ページに実寸（1:1）で描いた PDF 1.4。ページは図形の範囲 + 余白 10 mm。
/// 左下に 100 mm の確認用の線を引く。
fn pdf_from(ents: &[Entity]) -> Vec<u8> {
    const PT: f64 = 72.0 / 25.4;
    let pts: Vec<(f64, f64)> = ents.iter().flat_map(Entity::points).collect();
    let x0 = pts.iter().map(|p| p.0).fold(0.0, f64::min) - 10.0;
    let y0 = pts.iter().map(|p| p.1).fold(0.0, f64::min) - 30.0;
    let x1 = pts.iter().map(|p| p.0).fold(100.0, f64::max) + 10.0;
    let y1 = pts.iter().map(|p| p.1).fold(0.0, f64::max) + 10.0;
    let (pw, ph) = ((x1 - x0) * PT, (y1 - y0) * PT);
    let to = |p: (f64, f64)| ((p.0 - x0) * PT, (p.1 - y0) * PT);

    let mut s = String::from("0.5 w\n");
    for e in ents {
        let p = e.points();
        for (i, q) in p.iter().enumerate() {
            let (x, y) = to(*q);
            s.push_str(&format!("{x:.2} {y:.2} {}\n", if i == 0 { "m" } else { "l" }));
        }
        s.push_str("S\n");
    }
    // 100 mm の確認線と文字
    let (ax, ay) = to((0.0, y0 + 15.0));
    s.push_str(&format!("{ax:.2} {ay:.2} m {:.2} {ay:.2} l S\n", ax + 100.0 * PT));
    s.push_str(&format!("BT /F1 9 Tf {ax:.2} {:.2} Td (100 mm) Tj ET\n", ay + 4.0));

    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] \
             /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
        ),
        format!("<< /Length {} >>\nstream\n{s}endstream", s.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1));
    for off in offsets {
        out.push_str(&format!("{off:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    ));
    out.into_bytes()
}

export!(Plugin);
