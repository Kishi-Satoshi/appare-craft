//! solidcraft-cli を使う通し試験。
//!
//! `SOLIDCRAFT_CLI=<solidcraft-cli の実行ファイル> cargo test -p pattern-core -- --ignored`
//!
//! pip の `solidcraft` は Python の入口で、試験が並列に呼ぶと止まったままになることがあった。
//! 実行ファイル（例 `~/.cache/solidcraft/cli/0.65.0/solidcraft-cli`）を指定する。

use pattern_core::*;
use serde_json::{Value, json};
use std::process::Command as Proc;

fn cli() -> String {
    std::env::var("SOLIDCRAFT_CLI").unwrap_or_else(|_| {
        panic!("SOLIDCRAFT_CLI is not set: point it at solidcraft-cli (e.g. `$(which solidcraft)`) to run these tests")
    })
}

fn c(command: &str, params: Value) -> Command {
    Command {
        command: command.into(),
        params,
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pattern-e2e-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// スクリプトを流し、各ステップの返り値を返す。`extra` は `run` に足す引数。
fn run(cmds: &[Command], name: &str, extra: &[&str]) -> Vec<Value> {
    let dir = scratch(name);
    let script = dir.join("script.json");
    std::fs::write(&script, script_json(cmds)).unwrap();
    let out = Proc::new(cli())
        .arg("run")
        .arg(&script)
        .arg("--results")
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn draft(m: &SkirtMeasurements, size: Option<&str>, font: Option<&str>) -> Vec<Command> {
    emit(&params(m, size), &tight_skirt(m).unwrap(), font)
}

fn export(sketch: &str) -> Command {
    c(
        "sketch.export_dxf",
        json!({"sketch": sketch, "units": "mm"}),
    )
}

/// DXF の LINE と ARC の範囲（ARC は 1° ごとに点を取る）: (xmin, xmax, ymin, ymax)。
fn dxf_bbox(text: &str) -> (f64, f64, f64, f64) {
    let pts = dxf_points(text);
    let f = |sel: fn(&(f64, f64)) -> f64, init: f64, op: fn(f64, f64) -> f64| {
        pts.iter().map(sel).fold(init, op)
    };
    (
        f(|p| p.0, f64::MAX, f64::min),
        f(|p| p.0, f64::MIN, f64::max),
        f(|p| p.1, f64::MAX, f64::min),
        f(|p| p.1, f64::MIN, f64::max),
    )
}

fn entities(text: &str) -> Vec<(String, Vec<(i32, f64)>)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out: Vec<(String, Vec<(i32, f64)>)> = Vec::new();
    let mut inside = false;
    for pair in lines.chunks(2) {
        let [code, value] = pair else { break };
        let code: i32 = code.parse().unwrap_or(-1);
        if code == 2 && *value == "ENTITIES" {
            inside = true;
        } else if inside && code == 0 {
            if *value == "ENDSEC" {
                break;
            }
            out.push((value.to_string(), Vec::new()));
        } else if inside
            && let Some(e) = out.last_mut()
            && let Ok(v) = value.parse()
        {
            e.1.push((code, v));
        }
    }
    out
}

fn dxf_points(text: &str) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    for (kind, codes) in entities(text) {
        let g = |k: i32| {
            codes
                .iter()
                .find(|(c, _)| *c == k)
                .map(|(_, v)| *v)
                .unwrap_or(0.0)
        };
        match kind.as_str() {
            "LINE" => pts.extend([(g(10), g(20)), (g(11), g(21))]),
            "ARC" => {
                let (a0, mut a1) = (g(50), g(51));
                if a1 < a0 {
                    a1 += 360.0;
                }
                let n = (a1 - a0).ceil().max(1.0) as usize;
                for i in 0..=n {
                    let t = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians();
                    pts.push((g(10) + g(40) * t.cos(), g(20) + g(40) * t.sin()));
                }
            }
            other => panic!("unexpected DXF entity {other}"),
        }
    }
    pts
}

fn dxf_of(results: &[Value], i: usize) -> &str {
    results[i]["dxf"].as_str().unwrap()
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
#[ignore]
fn script_runs_and_every_piece_has_one_cut_profile() {
    let m = SkirtMeasurements::default();
    let mut cmds = draft(&m, Some("9"), None);
    for n in ["FrontSkirt", "BackSkirt", "Waistband"] {
        cmds.push(c("sketch.edit", json!({"sketch": n})));
        cmds.push(c("sketch.solve", json!({})));
        cmds.push(c("sketch.finish", json!({})));
    }
    let r = run(&cmds, "solve", &[]);
    for i in [cmds.len() - 8, cmds.len() - 5, cmds.len() - 2] {
        assert_eq!(r[i]["status"], "solved", "{}", r[i]);
        assert_eq!(r[i]["failing"], json!([]), "{}", r[i]);
    }
    // 縫い代は元線の輪郭だけに掛かる: 各スケッチのオフセットが 1 つの輪郭
    for (cmd, res) in cmds
        .iter()
        .zip(&r)
        .filter(|(c, _)| c.command == "sketch.offset")
    {
        assert_eq!(res["sides"].as_array().unwrap().len(), 1, "{}", cmd.params);
    }
}

#[test]
#[ignore]
fn dxf_is_true_scale_and_follows_hip() {
    let m = SkirtMeasurements::default();
    let mut cmds = draft(&m, Some("9"), None);
    cmds.push(export("FrontSkirt"));
    cmds.push(c(
        "parameters.change",
        json!({"name": "hip", "expression": "950 mm"}),
    ));
    cmds.push(export("FrontSkirt"));
    let r = run(&cmds, "hip", &[]);
    let n = cmds.len();
    let (x0, x1, y0, y1) = dxf_bbox(dxf_of(&r, n - 3));
    assert!(near(x1 - x0, 262.5, 0.01), "width {}", x1 - x0);
    // 高さ: 裾の折り代 40 + 丈 600 + 脇の上端 10 + 縫い代 10。上端は縫い代の丸い角の頂点で、
    // ウエスト線が中心へ下がるぶん 610 + 10 よりわずかに低い。
    assert!(near(y0, -40.0, 0.01), "bottom {y0}");
    assert!(near(y1 - y0, 660.0, 0.05), "height {}", y1 - y0);
    let (x0, x1, ..) = dxf_bbox(dxf_of(&r, n - 1));
    assert!(
        near(x1 - x0, 272.5, 0.01),
        "width after hip change {}",
        x1 - x0
    );
}

/// ラベルだけを別のスケッチに置いたときの範囲。
fn label_bbox(
    m: &SkirtMeasurements,
    font: Option<&str>,
    piece: usize,
    name: &str,
) -> (f64, f64, f64, f64) {
    let all = draft(m, Some("7"), font);
    let texts: Vec<_> = all
        .iter()
        .filter(|c| c.command == "sketch.text")
        .cloned()
        .collect();
    let mut cmds: Vec<Command> = all
        .into_iter()
        .filter(|c| c.command == "parameters.add")
        .collect();
    cmds.push(c(
        "sketch.create",
        json!({"plane": "XY", "name": "LabelOnly"}),
    ));
    cmds.push(texts[piece].clone());
    cmds.push(c("sketch.finish", json!({})));
    cmds.push(export("LabelOnly"));
    let r = run(&cmds, &format!("label-{name}"), &[]);
    dxf_bbox(dxf_of(&r, cmds.len() - 1))
}

fn assert_labels_inside(font: Option<&str>) {
    let m = SkirtMeasurements {
        waist: 610.0,
        hip: 870.0,
        ..Default::default()
    };
    let pieces = tight_skirt(&m).unwrap();
    for (i, piece) in pieces.iter().enumerate() {
        let (lx0, lx1, ly0, ly1) = label_bbox(&m, font, i, &format!("{i}-{}", font.is_some()));
        // 出来上がり線の範囲。身頃は脇が上で内へ入るので、幅はいちばん狭いウエストの脇端までで見る。
        let pts: Vec<_> = piece
            .paths
            .iter()
            .filter(|p| p.role == Role::Stitch)
            .flat_map(|p| match &p.curve {
                Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.clone(),
            })
            .collect();
        let xmin = pts.iter().map(|p| p.x.value).fold(f64::MAX, f64::min);
        let ymin = pts.iter().map(|p| p.y.value).fold(f64::MAX, f64::min);
        let ymax = pts.iter().map(|p| p.y.value).fold(f64::MIN, f64::max);
        let xmax = if i < 2 {
            pts.iter()
                .filter(|p| p.y.value > ymax - 15.0)
                .map(|p| p.x.value)
                .fold(f64::MIN, f64::max)
        } else {
            pts.iter().map(|p| p.x.value).fold(f64::MIN, f64::max)
        };
        assert!(
            lx0 > xmin && lx1 < xmax && ly0 > ymin && ly1 < ymax,
            "{} label ({lx0:.1}..{lx1:.1}, {ly0:.1}..{ly1:.1}) outside ({xmin:.1}..{xmax:.1}, {ymin:.1}..{ymax:.1})",
            piece.name
        );
    }
}

#[test]
#[ignore]
fn labels_stay_inside_the_stitch_line_at_size_7() {
    assert_labels_inside(None);
    match std::env::var("PATTERN_JA_FONT") {
        Ok(font) if !font.is_empty() => assert_labels_inside(Some(&font)),
        _ => eprintln!(
            "skipped the Japanese half: set PATTERN_JA_FONT to an installed Japanese font family"
        ),
    }
}

#[test]
#[ignore]
fn seam_allowance_change_moves_cut_line_only() {
    let m = SkirtMeasurements::default();
    let mut cmds = draft(&m, Some("9"), None);
    cmds.push(c(
        "parameters.change",
        json!({"name": "seam_allowance", "expression": "15 mm"}),
    ));
    cmds.push(export("FrontSkirt"));
    let r = run(&cmds, "seam", &[]);
    let text = dxf_of(&r, cmds.len() - 1);
    let (x0, x1, y0, _) = dxf_bbox(text);
    assert!(near(x1 - x0, 272.5, 0.01), "width {}", x1 - x0);
    // 裾の折り代は hem_allowance のまま（元線の裾が 25 上がり、縫い代が 15 になる）
    assert!(near(y0, -40.0, 0.01), "bottom {y0}");
    // 出来上がり線の裾 (0,0)-(242.5,0) は動かない
    let hem = entities(text).into_iter().any(|(k, c)| {
        let g = |n: i32| {
            c.iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| *v)
                .unwrap_or(f64::NAN)
        };
        k == "LINE"
            && near(g(20), 0.0, 1e-6)
            && near(g(21), 0.0, 1e-6)
            && near((g(11) - g(10)).abs(), 242.5, 1e-6)
    });
    assert!(hem, "stitch hem line moved");
}

#[test]
#[ignore]
fn side_line_stays_inside_wf_at_the_adjustment_limit() {
    let d = (910.0 + 40.0) / 4.0 - (640.0 + 10.0) / 4.0;
    let m = SkirtMeasurements {
        side_curve_adj: 0.04 * d,
        ..Default::default()
    };
    let mut cmds = draft(&m, Some("9"), None);
    cmds.push(export("FrontSkirt"));
    let r = run(&cmds, "adj", &[]);
    let (x0, x1, ..) = dxf_bbox(dxf_of(&r, cmds.len() - 1));
    assert!(near(x1 - x0, 262.5, 0.01), "width {}", x1 - x0);
}

#[test]
#[ignore]
fn measurements_survive_save_and_reopen() {
    let m = SkirtMeasurements::default();
    let mut cmds = draft(&m, Some("9"), None);
    cmds.push(c(
        "parameters.change",
        json!({"name": "hip", "expression": "950 mm"}),
    ));
    let saved = scratch("save").join("skirt.sc");
    run(&cmds, "save", &["--save", saved.to_str().unwrap()]);
    let check = vec![
        c("parameters.list", json!({"filter": "user"})),
        export("FrontSkirt"),
    ];
    let r = run(&check, "reopen", &["--in", saved.to_str().unwrap()]);
    let hip = r[0]["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "hip")
        .unwrap();
    assert_eq!(hip["value"], 950.0);
    let (x0, x1, ..) = dxf_bbox(dxf_of(&r, 1));
    assert!(near(x1 - x0, 272.5, 0.01), "width after reopen {}", x1 - x0);
}

/// 文字列を 1 つだけ置いたスケッチの輪郭: (曲線の数, DXF の範囲)。`font` が `None` なら標準フォント。
fn glyphs(text: &str, font: Option<&str>, name: &str) -> (usize, (f64, f64, f64, f64)) {
    let mut t = json!({"text": text, "at": [0, 0], "height": 8});
    if let Some(f) = font {
        t["font"] = json!(f);
    }
    let cmds = vec![
        c("sketch.create", json!({"plane": "XY", "name": "Glyphs"})),
        c("sketch.text", t),
        c("sketch.finish", json!({})),
        export("Glyphs"),
    ];
    let r = run(&cmds, name, &[]);
    let curves = r[1]["created"]["curves"].as_array().map_or(0, Vec::len);
    (curves, dxf_bbox(dxf_of(&r, 3)))
}

fn same_outline(a: &(usize, (f64, f64, f64, f64)), b: &(usize, (f64, f64, f64, f64))) -> bool {
    let (ba, bb) = (a.1, b.1);
    a.0 == b.0
        && near(ba.0, bb.0, 1e-6)
        && near(ba.1, bb.1, 1e-6)
        && near(ba.2, bb.2, 1e-6)
        && near(ba.3, bb.3, 1e-6)
}

#[test]
#[ignore]
fn missing_glyphs_look_like_question_marks() {
    // 判定そのものが効くことの確認: 日本語の字形を持たない標準フォントでは「前スカート」が「?????」と同じ輪郭になる。
    let ja = glyphs("前スカート", None, "glyph-std-ja");
    let q = glyphs("?????", None, "glyph-std-q");
    assert!(same_outline(&ja, &q), "built-in font: {ja:?} vs {q:?}");
}

#[test]
#[ignore]
fn japanese_font_draws_real_glyphs() {
    let Ok(font) = std::env::var("PATTERN_JA_FONT") else {
        eprintln!("skipped: set PATTERN_JA_FONT to an installed Japanese font family");
        return;
    };
    let ja = glyphs("前スカート", Some(&font), "glyph-ja");
    let q = glyphs("?????", Some(&font), "glyph-q");
    assert!(
        !same_outline(&ja, &q),
        "{font} has no Japanese glyphs: {ja:?} vs {q:?}"
    );
}

#[test]
#[ignore]
fn real_dxf_reads_and_tiles() {
    // 実際の DXF（日本語ラベルなし）が dxf_entities で読め、A4 分割の PDF になる。PDF は
    // PATTERN_PDF_OUT があればそこに書く（目で確かめる用）。
    let m = SkirtMeasurements::default();
    let mut cmds = draft(
        &m,
        Some("9"),
        std::env::var("PATTERN_JA_FONT").ok().as_deref(),
    );
    for n in ["FrontSkirt", "BackSkirt", "Waistband"] {
        cmds.push(export(n));
    }
    let r = run(&cmds, "pdf", &[]);
    let n = cmds.len();
    let mut lines = Vec::new();
    for i in n - 3..n {
        let paths = pattern_core::pdf::dxf_entities(dxf_of(&r, i)).unwrap();
        // 前・後ろの裁ち線は閉じた 1 本
        assert!(
            paths.iter().any(|p| p.closed && p.pts.len() > 50),
            "no closed cut line"
        );
        lines.extend(paths.into_iter().map(|p| {
            let mut v = p.pts;
            if p.closed {
                v.push(v[0]);
            }
            v
        }));
    }
    let (pdf, t) = pattern_core::pdf::tiled_pdf(&lines);
    // 全体: x −10〜592.5+…, 前・後ろとベルトで 3 列 × 4 行の格子
    assert!(t.pages >= 2, "{t:?}");
    if let Ok(out) = std::env::var("PATTERN_PDF_OUT") {
        std::fs::write(out, &pdf).unwrap();
    }
    eprintln!("tiling {t:?}");
}

fn path_bbox(p: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    p.iter().fold(
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
        |(a, b, c, d), &(x, y)| (a.min(x), b.max(x), c.min(y), d.max(y)),
    )
}

fn area(b: (f64, f64, f64, f64)) -> f64 {
    (b.1 - b.0) * (b.3 - b.2)
}

#[test]
#[ignore]
fn dxf_roles_read_back_by_shape() {
    // export-dxf が書く skirt-9-FrontSkirt.dxf は sketch.export_dxf の本文そのものなので、ここでは同じ
    // コマンドの出力を読む。DXF は線の役割を層でも色でも区別しないので、形で見分ける:
    // 裁ち線 = 範囲が最も大きい閉じた線、出来上がり線 = 範囲が最も大きい開いた線（ダーツの点で切れる）、
    // 2 点だけの開いた線のうち縦で長さ length − 300 が地の目線、長さ 5 が合印、
    // 裁ち線以外の閉じた線がラベルの字形。
    let m = SkirtMeasurements::default();
    let mut cmds = draft(&m, Some("9"), None);
    cmds.push(export("FrontSkirt"));
    let r = run(&cmds, "roles", &[]);
    let paths = pattern_core::pdf::dxf_entities(dxf_of(&r, cmds.len() - 1)).unwrap();
    let largest = |closed: bool| {
        paths
            .iter()
            .filter(|p| p.closed == closed)
            .max_by(|a, b| area(path_bbox(&a.pts)).total_cmp(&area(path_bbox(&b.pts))))
            .unwrap()
    };
    let cut = largest(true);
    let (x0, x1, ..) = path_bbox(&cut.pts);
    assert!(near(x1 - x0, 262.5, 0.01), "cut width {}", x1 - x0);
    let stitch = path_bbox(&largest(false).pts);

    let len = |p: &[(f64, f64)]| ((p[1].0 - p[0].0).powi(2) + (p[1].1 - p[0].1).powi(2)).sqrt();
    let two: Vec<_> = paths
        .iter()
        .filter(|p| !p.closed && p.pts.len() == 2)
        .collect();
    let grain: Vec<_> = two
        .iter()
        .filter(|p| near(p.pts[0].0, p.pts[1].0, 1e-6) && near(len(&p.pts), m.length - 300.0, 0.01))
        .collect();
    assert_eq!(grain.len(), 1, "grain lines");
    let notches: Vec<_> = two
        .iter()
        .filter(|p| near(len(&p.pts), 5.0, 0.01))
        .collect();
    assert_eq!(notches.len(), 1, "notches");
    // 合印はヒップ線の高さで、出来上がり線の脇（右端）から内へ
    let n = path_bbox(&notches[0].pts);
    assert!(near(n.2, m.length - m.hip_depth, 0.01), "notch y {}", n.2);
    assert!(
        near(n.1, stitch.1, 0.01),
        "notch x {} vs side {}",
        n.1,
        stitch.1
    );

    let labels: Vec<_> = paths
        .iter()
        .filter(|p| p.closed && !std::ptr::eq(*p, cut))
        .collect();
    assert!(!labels.is_empty(), "no label outlines");
    for l in &labels {
        let b = path_bbox(&l.pts);
        assert!(
            b.0 > stitch.0 && b.1 < stitch.1 && b.2 > stitch.2 && b.3 < stitch.3,
            "label outline {b:?} outside stitch {stitch:?}"
        );
    }
}

/// パーツ名、層つきの図形、inspect の返り値の大きさ（バイト）。
type PieceLayers = (
    String,
    Vec<(pattern_core::dxf::Ent, pattern_core::dxf::Layer)>,
    usize,
);

/// 役割別の層: 各パーツを inspect と export_dxf で読み、図形の層を決める。
fn role_layers(
    m: &SkirtMeasurements,
    size: Option<&str>,
    font: Option<&str>,
    name: &str,
) -> Vec<PieceLayers> {
    use pattern_core::dxf::*;
    let mut cmds = draft(m, size, font);
    let pieces = ["FrontSkirt", "BackSkirt", "Waistband"];
    for n in pieces {
        cmds.push(c("sketch.inspect", json!({"sketch": n})));
        cmds.push(export(n));
    }
    let r = run(&cmds, name, &[]);
    let n = cmds.len();
    pieces
        .iter()
        .enumerate()
        .map(|(k, piece)| {
            let insp = &r[n - 6 + 2 * k];
            let bytes = insp.to_string().len();
            let ents = read_entities(dxf_of(&r, n - 5 + 2 * k)).unwrap();
            let layers = assign_layers(&ents, &curve_ends(insp));
            (
                piece.to_string(),
                ents.into_iter().zip(layers).collect(),
                bytes,
            )
        })
        .collect()
}

fn ent_points(e: &pattern_core::dxf::Ent) -> Vec<(f64, f64)> {
    match *e {
        pattern_core::dxf::Ent::Line(a, b) => vec![a, b],
        pattern_core::dxf::Ent::Arc { c, r, a0, a1 } => {
            let sweep = (a1 - a0).rem_euclid(360.0);
            (0..=36)
                .map(|i| {
                    let t = (a0 + sweep * i as f64 / 36.0).to_radians();
                    (c.0 + r * t.cos(), c.1 + r * t.sin())
                })
                .collect()
        }
    }
}

fn check_front_roles(m: &SkirtMeasurements, size: Option<&str>, font: Option<&str>, name: &str) {
    use pattern_core::dxf::{Ent, Layer};
    let all = role_layers(m, size, font, name);
    for (piece, ents, bytes) in &all {
        let unknown = ents.iter().filter(|(_, l)| *l == Layer::Unknown).count();
        assert_eq!(unknown, 0, "{piece}: {unknown} UNKNOWN");
        assert!(*bytes < 1 << 20, "{piece}: inspect reply {bytes} bytes");
        assert!(
            ents.iter().any(|(_, l)| *l == Layer::Label),
            "{piece}: no label"
        );
    }
    let front = &all[0].1;
    let of = |layer: Layer| {
        front
            .iter()
            .filter(move |(_, l)| *l == layer)
            .map(|(e, _)| e)
    };
    let pts: Vec<_> = of(Layer::Cut).flat_map(ent_points).collect();
    let (x0, x1, ..) = path_bbox(&pts);
    let h = (m.hip + m.hip_ease) / 4.0;
    assert!(
        near(x1 - x0, h + 5.0 + 2.0 * m.seam_allowance, 0.01),
        "cut width {}",
        x1 - x0
    );
    let grain: Vec<_> = of(Layer::Grain).collect();
    assert_eq!(grain.len(), 1);
    let Ent::Line(a, b) = grain[0] else {
        panic!("grain is not a line")
    };
    assert!(near((b.1 - a.1).abs(), m.length - 300.0, 0.01) && near(a.0, b.0, 1e-6));
    assert_eq!(of(Layer::Notch).count(), 1);
    assert_eq!(of(Layer::Dart).count(), 4, "two darts of two lines");
    assert!(of(Layer::Stitch).count() > 4);
}

#[test]
#[ignore]
fn role_layers_cover_every_entity() {
    check_front_roles(&SkirtMeasurements::default(), Some("9"), None, "roles9");
    // 7 号で曲線の調整を端まで
    let (_, w, h) = SIZES[0];
    let base = SkirtMeasurements {
        waist: w,
        hip: h,
        ..SkirtMeasurements::default()
    };
    let d = (h + base.hip_ease) / 4.0 - (w + base.waist_ease) / 4.0;
    for (side, waist) in [(0.04 * d, 15.0), (0.04 * d, -15.0), (-0.2 * d, 15.0)] {
        let m = SkirtMeasurements {
            side_curve_adj: side,
            waist_curve_adj: waist,
            ..base.clone()
        };
        check_front_roles(&m, Some("7"), None, &format!("roles7-{waist}"));
    }
    match std::env::var("PATTERN_JA_FONT") {
        Ok(font) => check_front_roles(
            &SkirtMeasurements::default(),
            Some("9"),
            Some(&font),
            "rolesja",
        ),
        Err(_) => eprintln!("PATTERN_JA_FONT is not set: Japanese label inspect size not checked"),
    }
}

fn draft_a_line(m: &SkirtMeasurements, flare: f64) -> Vec<Command> {
    let o = ALineOptions { flare };
    emit(
        &a_line_params(m, &o, None),
        &a_line_skirt(m, &o).unwrap(),
        None,
    )
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// 各パーツの層つき図形（inspect と export_dxf を続けて流した結果から）。
fn layered(
    r: &[Value],
    from: usize,
) -> Vec<Vec<(pattern_core::dxf::Ent, pattern_core::dxf::Layer)>> {
    use pattern_core::dxf::*;
    (0..3)
        .map(|k| {
            let insp = &r[from + 2 * k];
            let ents = read_entities(dxf_of(r, from + 2 * k + 1)).unwrap();
            let layers = assign_layers(&ents, &curve_ends(insp));
            ents.into_iter().zip(layers).collect()
        })
        .collect()
}

fn push_inspect_and_export(cmds: &mut Vec<Command>) -> usize {
    let from = cmds.len();
    for n in ["FrontSkirt", "BackSkirt", "Waistband"] {
        cmds.push(c("sketch.inspect", json!({"sketch": n})));
        cmds.push(export(n));
    }
    from
}

/// A ラインの前と後ろを確かめる: 裁ち線が 1 本の閉じた線、幅が式どおり、出来上がり線から縫い代以上離れる、
/// 前と後ろが重ならない、裾の中心の傾きが 1° 以下。
fn check_a_line(
    m: &SkirtMeasurements,
    flare: f64,
    pieces: &[Vec<(pattern_core::dxf::Ent, pattern_core::dxf::Layer)>],
    what: &str,
) {
    use pattern_core::dxf::{Ent, Layer, write_dxf};
    let mut ranges = Vec::new();
    for (k, piece) in pieces.iter().take(2).enumerate() {
        assert!(
            piece.iter().all(|(_, l)| *l != Layer::Unknown),
            "{what}: UNKNOWN in piece {k}"
        );
        let cut: Vec<_> = piece
            .iter()
            .filter(|(_, l)| *l == Layer::Cut)
            .cloned()
            .collect();
        let paths = pattern_core::pdf::dxf_entities(&write_dxf(&cut, &[]).unwrap()).unwrap();
        assert!(
            paths.len() == 1 && paths[0].closed,
            "{what}: cut is not one closed line"
        );
        let cut_pts: Vec<_> = cut.iter().flat_map(|(e, _)| ent_points(e)).collect();
        let segs: Vec<((f64, f64), (f64, f64))> = cut
            .iter()
            .flat_map(|(e, _)| {
                let p = ent_points(e);
                p.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
            })
            .collect();
        for (e, _) in piece.iter().filter(|(_, l)| *l == Layer::Stitch) {
            for p in ent_points(e) {
                let d = segs
                    .iter()
                    .map(|(a, b)| seg_dist(p, *a, *b))
                    .fold(f64::MAX, f64::min);
                assert!(
                    d >= m.seam_allowance - 0.01,
                    "{what}: stitch point {p:?} is {d} from the cut line"
                );
            }
        }
        let b = path_bbox(&cut_pts);
        ranges.push(b);
        // 幅: 中心の縫い代から、縫い代の元線の裾の脇の角 + 縫い代まで
        let h = (m.hip + m.hip_ease) / 4.0;
        let w = if k == 0 { h + 5.0 } else { h - 5.0 };
        let hip_y = m.length - m.hip_depth;
        let rise = flare * flare / (2.0 * hip_y);
        let drop = hip_y - rise;
        let hem_drop = -(m.hem_allowance - m.seam_allowance);
        // 裾の下は脇の線を裾で折り返す（B-31）ので、いちばん外は出来上がりの裾の脇の角（w + flare）の縫い代。
        // 広がりがあれば、延長したときの幅（xb）より狭く、角より外
        let xb = w + flare * (drop - hem_drop) / drop;
        let width = b.1 - b.0;
        if flare == 0.0 {
            assert!(
                near(width, xb + 2.0 * m.seam_allowance, 0.02),
                "{what}: piece {k} cut width {width} vs {}",
                xb + 20.0
            );
        } else {
            assert!(
                width > w + flare + 2.0 * m.seam_allowance - 0.02
                    && width < xb + 2.0 * m.seam_allowance + 0.02,
                "{what}: piece {k} cut width {width} vs {} .. {}",
                w + flare + 20.0,
                xb + 20.0
            );
        }
        // 裾の中心での傾き
        let x0 = b.0 + m.seam_allowance;
        let hem_start = piece
            .iter()
            .filter(|(_, l)| *l == Layer::Stitch)
            .find_map(|(e, _)| match *e {
                Ent::Line(a, c)
                    if near(a.0, x0, 1e-6) && near(a.1, 0.0, 1e-6) && !near(c.0, x0, 1e-6) =>
                {
                    Some((a, c))
                }
                Ent::Line(c, a)
                    if near(a.0, x0, 1e-6) && near(a.1, 0.0, 1e-6) && !near(c.0, x0, 1e-6) =>
                {
                    Some((a, c))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{what}: no hem segment at the centre"));
        let slope = ((hem_start.1.1 - hem_start.0.1) / (hem_start.1.0 - hem_start.0.0))
            .atan()
            .to_degrees()
            .abs();
        assert!(slope <= 1.0, "{what}: hem slope at the centre {slope}°");
    }
    assert!(
        ranges[0].1 < ranges[1].0,
        "{what}: front {:?} overlaps back {:?}",
        ranges[0],
        ranges[1]
    );
}

#[test]
#[ignore]
fn a_line_cut_lines_hold_at_the_flare_limits() {
    let d0 = SkirtMeasurements::default();
    let d = (d0.hip + d0.hip_ease) / 4.0 - (d0.waist + d0.waist_ease) / 4.0;
    for length in [600.0, 350.0] {
        for side in [0.04 * d, -0.2 * d] {
            let m = SkirtMeasurements {
                length,
                side_curve_adj: side,
                ..SkirtMeasurements::default()
            };
            for flare in [0.0, max_flare(&m)] {
                let what = format!("length {length} side {side} flare {flare}");
                let mut cmds = draft_a_line(&m, flare);
                let from = push_inspect_and_export(&mut cmds);
                let r = run(&cmds, &format!("aline-{length}-{side}-{flare}"), &[]);
                check_a_line(&m, flare, &layered(&r, from), &what);
            }
        }
    }
}

#[test]
#[ignore]
fn a_line_follows_flare_and_length_changes() {
    let m = SkirtMeasurements::default();
    let mut cmds = draft_a_line(&m, 40.0);
    cmds.push(c(
        "parameters.change",
        json!({"name": "length", "expression": "500 mm"}),
    ));
    cmds.push(c(
        "parameters.change",
        json!({"name": "flare", "expression": "80 mm"}),
    ));
    let from = push_inspect_and_export(&mut cmds);
    let r = run(&cmds, "aline-change", &[]);
    let changed = SkirtMeasurements { length: 500.0, ..m };
    check_a_line(
        &changed,
        80.0,
        &layered(&r, from),
        "after length 500, flare 80",
    );
}

fn bodice_cmds(m: &BodiceMeasurements, size: Option<&str>) -> Vec<Command> {
    emit(&bodice_params(m, size), &bodice_block(m).unwrap(), None)
}

fn push_bodice_inspect_and_export(cmds: &mut Vec<Command>) -> usize {
    let from = cmds.len();
    for n in ["FrontBodice", "BackBodice"] {
        cmds.push(c("sketch.inspect", json!({"sketch": n})));
        cmds.push(export(n));
    }
    from
}

/// 身頃の前と後ろ: 役割の分からない線が無い、裁ち線が 1 本の閉じた線で出来上がり線から縫い代以上離れる、
/// 出来上がり線が脇の線 x = 幅 より外へふくらまない（袖ぐりが脇の上で収まる）。
fn check_bodice(m: &BodiceMeasurements, r: &[Value], from: usize, what: &str) {
    use pattern_core::dxf::*;
    let q = (m.bust + m.bust_ease) / 4.0;
    for (k, width) in [(0usize, q + 5.0), (1, q - 5.0)] {
        let insp = &r[from + 2 * k];
        let ents = read_entities(dxf_of(r, from + 2 * k + 1)).unwrap();
        let layers = assign_layers(&ents, &curve_ends(insp));
        let piece: Vec<_> = ents.into_iter().zip(layers).collect();
        assert!(
            piece.iter().all(|(_, l)| *l != Layer::Unknown),
            "{what}: UNKNOWN in {k}"
        );
        let cut: Vec<_> = piece
            .iter()
            .filter(|(_, l)| *l == Layer::Cut)
            .cloned()
            .collect();
        let paths = pattern_core::pdf::dxf_entities(&write_dxf(&cut, &[]).unwrap()).unwrap();
        assert!(
            paths.len() == 1 && paths[0].closed,
            "{what}: piece {k} cut is not one closed line"
        );
        let segs: Vec<((f64, f64), (f64, f64))> = cut
            .iter()
            .flat_map(|(e, _)| {
                let p = ent_points(e);
                p.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
            })
            .collect();
        let stitch: Vec<(f64, f64)> = piece
            .iter()
            .filter(|(_, l)| *l == Layer::Stitch)
            .flat_map(|(e, _)| ent_points(e))
            .collect();
        for &p in &stitch {
            let d = segs
                .iter()
                .map(|(a, b)| seg_dist(p, *a, *b))
                .fold(f64::MAX, f64::min);
            // 0.05: 曲線を折れ線にした弦の誤差（縫い代 30 の円弧で約 0.03）
            assert!(
                d >= m.seam_allowance - 0.05,
                "{what}: piece {k} stitch {p:?} is {d} from the cut"
            );
        }
        let (x0, x1, ..) = path_bbox(&stitch);
        assert!(
            near(x1 - x0, width, 0.05),
            "{what}: piece {k} stitch width {} vs {width}",
            x1 - x0
        );
    }
}

#[test]
#[ignore]
fn bodice_drafts_cleanly_at_every_size_and_near_the_limits() {
    let mut cases: Vec<(BodiceMeasurements, Option<&str>, String)> = Vec::new();
    for ((n, w, _), (_, b)) in SIZES.iter().zip(pattern_core::sizes::BUST_SIZES) {
        cases.push((
            BodiceMeasurements {
                waist: *w,
                bust: b,
                ..BodiceMeasurements::default()
            },
            Some(n),
            format!("size {n}"),
        ));
    }
    let d = BodiceMeasurements::default();
    let bw = (d.bust + d.bust_ease) / 4.0 - 5.0;
    cases.push((
        BodiceMeasurements {
            shoulder_width: 2.0 * (bw - 25.0),
            ..d.clone()
        },
        None,
        "widest shoulder".into(),
    ));
    cases.push((
        BodiceMeasurements {
            back_length: d.bust / 4.0 + 121.0,
            ..d.clone()
        },
        None,
        "shortest back".into(),
    ));
    cases.push((
        BodiceMeasurements {
            seam_allowance: 30.0,
            neck: 600.0,
            shoulder_width: 400.0,
            ..d.clone()
        },
        None,
        "widest allowance and neck".into(),
    ));
    for (k, (m, size, what)) in cases.iter().enumerate() {
        let mut cmds = bodice_cmds(m, *size);
        let from = push_bodice_inspect_and_export(&mut cmds);
        let r = run(&cmds, &format!("bodice-{k}"), &[]);
        for (cmd, res) in cmds
            .iter()
            .zip(&r)
            .filter(|(c, _)| c.command == "sketch.offset")
        {
            assert_eq!(
                res["sides"].as_array().unwrap().len(),
                1,
                "{what}: {}",
                cmd.params
            );
        }
        check_bodice(m, &r, from, what);
    }
}

#[test]
#[ignore]
fn bodice_follows_bust_and_back_length_changes() {
    let m = BodiceMeasurements::default();
    let mut cmds = bodice_cmds(&m, Some("9"));
    cmds.push(c(
        "parameters.change",
        json!({"name": "size9_bust", "expression": "900 mm"}),
    ));
    cmds.push(c(
        "parameters.change",
        json!({"name": "back_length", "expression": "420 mm"}),
    ));
    let from = push_bodice_inspect_and_export(&mut cmds);
    let r = run(&cmds, "bodice-change", &[]);
    let changed = BodiceMeasurements {
        bust: 900.0,
        back_length: 420.0,
        ..m
    };
    check_bodice(&changed, &r, from, "after bust 900, back length 420");
}

/// 身頃と袖を引き、袖ぐり（前・後ろ）と袖山の曲線を測る。返り値は (実際のいせ分 − cap_ease, 結果, 袖の結果の位置)。
fn sleeve_run(
    m: &BodiceMeasurements,
    o: &SleeveOptions,
    k: f64,
    name: &str,
) -> (f64, Vec<Value>, usize) {
    use pattern_core::dxf::stitch_spline_length;
    let mut cmds = bodice_cmds(m, None);
    cmds.extend(emit(
        &sleeve_params(m, o, k),
        &[sleeve_piece(m, o, k).unwrap()],
        None,
    ));
    let from = push_bodice_inspect_and_export(&mut cmds);
    cmds.push(c("sketch.inspect", json!({"sketch": "Sleeve"})));
    cmds.push(export("Sleeve"));
    let r = run(&cmds, name, &[]);
    for (cmd, res) in cmds
        .iter()
        .zip(&r)
        .filter(|(c, _)| c.command == "sketch.offset")
    {
        assert_eq!(
            res["sides"].as_array().unwrap().len(),
            1,
            "{name}: {}",
            cmd.params
        );
    }
    let armhole: f64 = (0..2)
        .map(|k| stitch_spline_length(&r[from + 2 * k], dxf_of(&r, from + 2 * k + 1), 4).unwrap())
        .sum();
    let cap = stitch_spline_length(&r[from + 4], dxf_of(&r, from + 5), 7).unwrap();
    (cap - armhole - o.cap_ease, r, from + 4)
}

/// 袖: 実測で k を合わせると袖山 − 袖ぐり が cap_ease ±1 mm に入る。袖の線はすべて役割が分かり、裁ち線は
/// 1 本の閉じた線で、袖口の裁ち線は袖口の折り代だけ下にある。
#[test]
#[ignore]
fn sleeve_cap_matches_the_armhole_after_calibration() {
    use pattern_core::dxf::*;
    let d = BodiceMeasurements::default();
    let bw = (d.bust + d.bust_ease) / 4.0 - 5.0;
    let mut cases: Vec<(BodiceMeasurements, SleeveOptions, String)> = Vec::new();
    for (n, b) in pattern_core::sizes::BUST_SIZES {
        cases.push((
            BodiceMeasurements {
                bust: b,
                ..d.clone()
            },
            SleeveOptions::default(),
            format!("size {n}"),
        ));
    }
    cases.push((
        BodiceMeasurements {
            shoulder_width: 2.0 * (bw - 25.0),
            ..d.clone()
        },
        SleeveOptions {
            cap_ease: 30.0,
            ..SleeveOptions::default()
        },
        "widest shoulder, most ease".into(),
    ));
    cases.push((
        BodiceMeasurements {
            back_length: d.bust / 4.0 + 121.0,
            shoulder_width: 2.0 * ((d.neck / (2.0 * std::f64::consts::PI) + 10.0) + 40.0),
            ..d.clone()
        },
        SleeveOptions {
            cap_ease: 0.0,
            ..SleeveOptions::default()
        },
        "shortest back, narrowest shoulder, no ease".into(),
    ));
    for (i, (m, o, what)) in cases.iter().enumerate() {
        let (r0, _, _) = sleeve_run(m, o, 0.0, &format!("sleeve-{i}-0"));
        let k1 = cap_adjust_step(0.0, r0);
        let (mut r1, mut res, mut at) = sleeve_run(m, o, k1, &format!("sleeve-{i}-1"));
        eprintln!("{what}: r0 {r0:.3} k1 {k1:.3} r1 {r1:.3}");
        if r1.abs() > 0.5 {
            let k2 = cap_adjust_secant(0.0, r0, k1, r1);
            (r1, res, at) = sleeve_run(m, o, k2, &format!("sleeve-{i}-2"));
            eprintln!("{what}: k2 {k2:.3} r2 {r1:.3}");
        }
        assert!(r1.abs() <= 1.0, "{what}: residual {r1}");
        let ents = read_entities(dxf_of(&res, at + 1)).unwrap();
        let layers = assign_layers(&ents, &curve_ends(&res[at]));
        assert!(
            layers.iter().all(|l| *l != Layer::Unknown),
            "{what}: UNKNOWN"
        );
        let cut: Vec<_> = ents
            .iter()
            .cloned()
            .zip(layers)
            .filter(|(_, l)| *l == Layer::Cut)
            .collect();
        let paths = pattern_core::pdf::dxf_entities(&write_dxf(&cut, &[]).unwrap()).unwrap();
        assert!(paths.len() == 1 && paths[0].closed, "{what}: cut");
        let ymin = cut
            .iter()
            .flat_map(|(e, _)| ent_points(e))
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min);
        assert!(
            near(ymin, -o.sleeve_hem_allowance, 0.01),
            "{what}: hem {ymin}"
        );
    }
}

/// 身頃と衿を引き、(付け線 − 衿ぐり一周, 実測の後ろ衿ぐり, 結果, 衿の結果の位置) を返す。
fn collar_run(
    m: &BodiceMeasurements,
    o: &CollarOptions,
    k: f64,
    name: &str,
) -> (f64, f64, Vec<Value>, usize) {
    use pattern_core::dxf::{stitch_spline_length, stitch_spline_lengths};
    let mut cmds = bodice_cmds(m, None);
    cmds.extend(emit(
        &collar_params(m, o, k),
        &[collar_piece(m, o, k).unwrap()],
        None,
    ));
    let from = push_bodice_inspect_and_export(&mut cmds);
    cmds.push(c("sketch.inspect", json!({"sketch": "Collar"})));
    cmds.push(export("Collar"));
    let r = run(&cmds, name, &[]);
    for (cmd, res) in cmds
        .iter()
        .zip(&r)
        .filter(|(c, _)| c.command == "sketch.offset")
    {
        assert_eq!(
            res["sides"].as_array().unwrap().len(),
            1,
            "{name}: {}",
            cmd.params
        );
    }
    let neck: Vec<f64> = (0..2)
        .map(|k| stitch_spline_length(&r[from + 2 * k], dxf_of(&r, from + 2 * k + 1), 3).unwrap())
        .collect();
    let curves = stitch_spline_lengths(&r[from + 4], dxf_of(&r, from + 5), 3).unwrap();
    assert_eq!(curves.len(), 2, "{name}");
    let s = collar_sizes(m, o, k).straight;
    let attach = 2.0 * s + curves.iter().sum::<f64>();
    // 前の衿ぐりは front、後ろは back（bodice の順は前、後ろ）
    (attach - 2.0 * (neck[0] + neck[1]), neck[1], r, from + 4)
}

/// 衿: 実測で k を合わせると付け線が衿ぐり一周に ±1 mm で合う。肩の合印は実測の後ろ衿ぐりから 1.5 mm 以内。
/// 衿の線はすべて役割が分かり、裁ち線は 1 本の閉じた線。
#[test]
#[ignore]
fn collar_matches_the_neckline_after_calibration() {
    use pattern_core::dxf::*;
    let d = BodiceMeasurements::default();
    let mut cases: Vec<(BodiceMeasurements, CollarOptions, String)> = Vec::new();
    for (n, b) in pattern_core::sizes::BUST_SIZES {
        cases.push((
            BodiceMeasurements {
                bust: b,
                ..d.clone()
            },
            CollarOptions::default(),
            format!("size {n}"),
        ));
    }
    for (neck, h, r) in [
        (250.0, 60.0, 30.0),
        (600.0, 20.0, 0.0),
        (600.0, 60.0, 30.0),
        (250.0, 20.0, 10.0),
    ] {
        let m = BodiceMeasurements {
            neck,
            shoulder_width: 400.0,
            ..d.clone()
        };
        let o = CollarOptions {
            collar_height: h,
            collar_rise: r,
        };
        if validate_collar(&m, &o, 0.0).is_ok() {
            cases.push((m, o, format!("neck {neck} height {h} rise {r}")));
        }
    }
    assert!(cases.len() >= 6);
    for (i, (m, o, what)) in cases.iter().enumerate() {
        let (r0, _, _, _) = collar_run(m, o, 0.0, &format!("collar-{i}-0"));
        let k1 = collar_adjust_step(0.0, r0);
        let (mut r1, mut back, mut res, mut at) = collar_run(m, o, k1, &format!("collar-{i}-1"));
        eprintln!("{what}: r0 {r0:.3} k1 {k1:.3} r1 {r1:.3}");
        if r1.abs() > 0.5 {
            let k2 = collar_adjust_secant(0.0, r0, k1, r1);
            (r1, back, res, at) = collar_run(m, o, k2, &format!("collar-{i}-2"));
            eprintln!("{what}: k2 {k2:.3} r2 {r1:.3}");
        }
        assert!(r1.abs() <= 1.0, "{what}: residual {r1}");
        let s = collar_sizes(m, o, 0.0).straight;
        assert!(
            (s - back).abs() < 1.5,
            "{what}: shoulder notch {s} vs back neck {back}"
        );
        let ents = read_entities(dxf_of(&res, at + 1)).unwrap();
        let layers = assign_layers(&ents, &curve_ends(&res[at]));
        assert!(
            layers.iter().all(|l| *l != Layer::Unknown),
            "{what}: UNKNOWN"
        );
        let cut: Vec<_> = ents
            .iter()
            .cloned()
            .zip(layers)
            .filter(|(_, l)| *l == Layer::Cut)
            .collect();
        let paths = pattern_core::pdf::dxf_entities(&write_dxf(&cut, &[]).unwrap()).unwrap();
        assert!(paths.len() == 1 && paths[0].closed, "{what}: cut");
    }
}

/// パンツ: 7・9・11 号と検証の境界で、オフセットが 1 輪郭、役割の分からない線が無い、裁ち線が 1 本の閉じた線、
/// 前の股ぐりが中心線の外へふくらまない（x ≤ 0.1）。
#[test]
#[ignore]
fn pants_draft_cleanly_at_every_size_and_near_the_limits() {
    use pattern_core::dxf::*;
    let d = PantsMeasurements::default();
    let mut cases: Vec<(PantsMeasurements, String)> = SIZES
        .iter()
        .map(|(n, w, h)| {
            (
                PantsMeasurements {
                    waist: *w,
                    hip: *h,
                    ..d.clone()
                },
                format!("size {n}"),
            )
        })
        .collect();
    let t = 0.10 * (d.hip + d.hip_ease) + 0.12 * d.crotch_depth;
    let need = (2.0 * 0.3 * t + 10.0).max(0.8 * 0.7 * t);
    cases.push((
        PantsMeasurements {
            crotch_depth: d.hip_depth + need - d.crotch_ease + 1.0,
            ..d.clone()
        },
        "shortest crotch".into(),
    ));
    cases.push((
        PantsMeasurements {
            crotch_depth: 330.0,
            ..d.clone()
        },
        "deep crotch".into(),
    ));
    cases.push((
        PantsMeasurements {
            hem_width: 280.0,
            ..d.clone()
        },
        "narrow hem".into(),
    ));
    cases.push((
        PantsMeasurements {
            hem_width: 480.0,
            ..d.clone()
        },
        "wide hem".into(),
    ));
    cases.push((
        PantsMeasurements {
            waist: d.hip + d.hip_ease - 120.0 - d.waist_ease,
            seam_allowance: 20.0,
            ..d.clone()
        },
        "smallest hip-waist difference, widest allowance".into(),
    ));
    for (i, (m, what)) in cases.iter().enumerate() {
        validate_pants(m).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        let mut cmds = emit(&pants_params(m, None), &pants(m).unwrap(), None);
        let from = cmds.len();
        for n in ["FrontPants", "BackPants"] {
            cmds.push(c("sketch.inspect", json!({"sketch": n})));
            cmds.push(export(n));
        }
        let r = run(&cmds, &format!("pants-{i}"), &[]);
        for (cmd, res) in cmds
            .iter()
            .zip(&r)
            .filter(|(c, _)| c.command == "sketch.offset")
        {
            assert_eq!(
                res["sides"].as_array().unwrap().len(),
                1,
                "{what}: {}",
                cmd.params
            );
        }
        let t = 0.10 * (m.hip + m.hip_ease) + 0.12 * m.crotch_depth;
        let ef = 0.3 * t;
        let yc = m.length - m.crotch_depth - m.crotch_ease;
        for k in 0..2 {
            let ents = read_entities(dxf_of(&r, from + 2 * k + 1)).unwrap();
            let layers = assign_layers(&ents, &curve_ends(&r[from + 2 * k]));
            let piece: Vec<_> = ents.into_iter().zip(layers).collect();
            assert!(
                piece.iter().all(|(_, l)| *l != Layer::Unknown),
                "{what}: UNKNOWN in {k}"
            );
            let cut: Vec<_> = piece
                .iter()
                .filter(|(_, l)| *l == Layer::Cut)
                .cloned()
                .collect();
            let paths = pattern_core::pdf::dxf_entities(&write_dxf(&cut, &[]).unwrap()).unwrap();
            assert!(paths.len() == 1 && paths[0].closed, "{what}: piece {k} cut");
            if k == 0 {
                let dx = ef + 20.0;
                let maxx = piece
                    .iter()
                    .filter(|(_, l)| *l == Layer::Stitch)
                    .flat_map(|(e, _)| ent_points(e))
                    .filter(|p| p.1 > yc + 0.5 && p.1 < yc + 2.0 * ef - 0.5 && p.0 < dx + 20.0)
                    .map(|p| p.0 - dx)
                    .fold(f64::NEG_INFINITY, f64::max);
                eprintln!("{what}: front crotch max x {maxx:.3}");
                assert!(maxx <= 0.1, "{what}: front crotch bulges to {maxx}");
            }
        }
    }
}

/// 用尺: 全型（タイト・A ライン・身頃・パンツ）× 7・9・11 号 × 4 幅で、実際の裁ち線を並べる。重ならない、
/// 使える幅の中、用尺が 面積 / 幅 以上で 1 列に 1 枚ずつ並べた長さ以下。用尺の表を出す。
#[test]
#[ignore]
fn marking_lays_out_every_garment_at_every_size_and_width() {
    use pattern_core::marker::*;
    for (n, w, h) in SIZES {
        let skirt = SkirtMeasurements {
            waist: w,
            hip: h,
            ..Default::default()
        };
        let bodice = BodiceMeasurements {
            bust: pattern_core::sizes::BUST_SIZES
                .iter()
                .find(|(m, _)| *m == n)
                .unwrap()
                .1,
            waist: w,
            ..Default::default()
        };
        let pants_m = PantsMeasurements {
            waist: w,
            hip: h,
            ..Default::default()
        };
        let a_line = ALineOptions::default();
        let garments: Vec<(&str, Vec<Command>, Vec<&str>)> = vec![
            (
                "tight",
                draft(&skirt, None, None),
                vec!["FrontSkirt", "BackSkirt", "Waistband"],
            ),
            (
                "a-line",
                emit(
                    &a_line_params(&skirt, &a_line, None),
                    &a_line_skirt(&skirt, &a_line).unwrap(),
                    None,
                ),
                vec!["FrontSkirt", "BackSkirt", "Waistband"],
            ),
            (
                "bodice",
                bodice_cmds(&bodice, None),
                vec!["FrontBodice", "BackBodice"],
            ),
            (
                "pants",
                emit(
                    &pants_params(&pants_m, None),
                    &pants(&pants_m).unwrap(),
                    None,
                ),
                vec!["FrontPants", "BackPants", "Waistband"],
            ),
        ];
        for (g, mut cmds, sketches) in garments {
            let from = cmds.len();
            for s in &sketches {
                cmds.push(c("sketch.inspect", json!({"sketch": s})));
                cmds.push(export(s));
            }
            let r = run(&cmds, &format!("marking-{g}-{n}"), &[]);
            let pieces: Vec<MarkerPiece> = sketches
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let (outline, grain) =
                        cut_outline(dxf_of(&r, from + 2 * k + 1), &r[from + 2 * k]).unwrap();
                    let (count, mirror_second) = cut_counts(s);
                    MarkerPiece {
                        name: s.to_string(),
                        outline,
                        grain,
                        count,
                        mirror_second,
                        fold: None,
                    }
                })
                .collect();
            let mut row = Vec::new();
            for fabric in [900.0, 1100.0, 1400.0, 1500.0] {
                let usable = usable_width(fabric);
                let l = layout(&pieces, usable, false).unwrap();
                check_layout(&l, usable).unwrap_or_else(|e| panic!("{g} {n} {fabric}: {e}"));
                let total: f64 = l.placed.iter().map(|p| area(&p.outline)).sum();
                // 1 列に 1 枚ずつ: 各枚の長さ方向の大きさの和（向きは地の目線で決まる）
                let naive: f64 = l
                    .placed
                    .iter()
                    .map(|p| {
                        let xs = p.outline.iter().map(|q| q.0);
                        xs.clone().fold(f64::NEG_INFINITY, f64::max)
                            - xs.fold(f64::INFINITY, f64::min)
                    })
                    .sum::<f64>()
                    + CELL * l.placed.len() as f64;
                assert!(
                    l.length >= total / usable - 1e-6 && l.length <= naive,
                    "{g} {n} {fabric}: length {} (area bound {}, naive {naive})",
                    l.length,
                    total / usable
                );
                row.push(format!("{:.1} m", meters(l.length)));
            }
            println!("{g:7} size {n:2}: {}", row.join(" | "));
        }
    }
}
