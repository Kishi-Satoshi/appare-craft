//! SolidCraft の型紙製図プラグイン。製図は `pattern-core` が行い、ここはそのコマンド列を流す薄い層。

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, files};
use exports::craft::plugin::entry::Guest;
use pattern_core::dxf::{Layer, Text, assign_layers, curve_ends, read_entities, write_dxf};
use pattern_core::pdf::{dxf_entities, tiled_pdf};
use pattern_core::{
    ALineOptions, SIZES, SkirtMeasurements, a_line_params, a_line_skirt, emit,
    params as param_defs, tight_skirt, validate, warnings,
};
use serde_json::{Value, json};

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let reply = match entry.as_str() {
            "tight-skirt" => draft_skirt(&params, false),
            "a-line-skirt" => draft_skirt(&params, true),
            "set-size" => set_size(&params),
            "export-pdf" => export_pdf(&params),
            "export-dxf" => export_dxf(&params),
            _ => Err(invalid("entry", format!("no entry `{entry}`"))),
        }?;
        Ok(reply.to_string())
    }
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

fn run(command: &str, args: &Value) -> Result<Value, PluginError> {
    let reply = commands::run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| invalid(command, e))
}

/// デザインのユーザーパラメータの値（mm）。
fn user_params() -> Result<Vec<(String, f64)>, PluginError> {
    let list = run("parameters.list", &json!({"filter": "user"}))?;
    Ok(list["parameters"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    Some((
                        r["name"].as_str()?.to_string(),
                        r["value"].as_f64().unwrap_or(f64::NAN),
                    ))
                })
                .collect()
        })
        .unwrap_or_default())
}

fn value_of(rows: &[(String, f64)], name: &str) -> Option<f64> {
    rows.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
}

/// 入力の号。`allow_custom` なら `custom` も受ける。
fn size_param(params: &Value, allow_custom: bool) -> Result<String, PluginError> {
    let size = params.get("size").and_then(Value::as_str).unwrap_or("9");
    let known = SIZES.iter().any(|(n, _, _)| *n == size) || (allow_custom && size == "custom");
    if known {
        Ok(size.to_string())
    } else {
        Err(invalid(
            "size",
            format!(
                "サイズ `{size}` はありません（7、9、11{}）",
                if allow_custom { "、custom" } else { "" }
            ),
        ))
    }
}

/// 採寸値の項目（デザインのパラメータ名と同じ）と、その値の置き場所。
fn fields_mut(m: &mut SkirtMeasurements) -> [(&'static str, &mut f64); 11] {
    [
        ("waist", &mut m.waist),
        ("hip", &mut m.hip),
        ("hip_depth", &mut m.hip_depth),
        ("length", &mut m.length),
        ("hip_ease", &mut m.hip_ease),
        ("waist_ease", &mut m.waist_ease),
        ("seam_allowance", &mut m.seam_allowance),
        ("hem_allowance", &mut m.hem_allowance),
        ("belt_width", &mut m.belt_width),
        ("side_curve_adj", &mut m.side_curve_adj),
        ("waist_curve_adj", &mut m.waist_curve_adj),
    ]
}

fn measurements(params: &Value, size: &str) -> Result<SkirtMeasurements, PluginError> {
    let mut m = SkirtMeasurements::default();
    for (name, slot) in fields_mut(&mut m) {
        match params.get(name) {
            None | Some(Value::Null) => {}
            Some(v) => {
                *slot = v
                    .as_f64()
                    .ok_or_else(|| invalid(name, "数値を入れてください"))?
            }
        }
    }
    if let Some(&(_, w, h)) = SIZES.iter().find(|(n, _, _)| *n == size) {
        m.waist = w;
        m.hip = h;
    }
    Ok(m)
}

/// 返り値に入れる警告。
fn warning_list(m: &SkirtMeasurements) -> Vec<Value> {
    warnings(m)
        .into_iter()
        .map(|(field, reason)| json!({"field": field, "reason": reason}))
        .collect()
}

/// タイトスカート（`a_line` が偽）か A ラインスカートを製図する。
fn draft_skirt(params: &Value, a_line: bool) -> Result<Value, PluginError> {
    let size = size_param(params, true)?;
    let m = measurements(params, &size)?;
    validate(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    // 2 回目の製図はパラメータ名が重なって壊れるので、何もせずに断る（実行中の失敗は捕まえられないため先に調べる）。
    if value_of(&user_params()?, "waist").is_some() {
        return Err(invalid(
            "design",
            "すでに製図済みです。サイズ変更は set-size を使ってください",
        ));
    }
    let font = params.get("label_font").and_then(Value::as_str);
    let sized = (size != "custom").then_some(size.as_str());
    let (defs, pieces) = if a_line {
        let o = ALineOptions {
            flare: match params.get("flare") {
                None | Some(Value::Null) => ALineOptions::default().flare,
                Some(v) => v
                    .as_f64()
                    .ok_or_else(|| invalid("flare", "数値を入れてください"))?,
            },
        };
        let pieces = a_line_skirt(&m, &o).map_err(|(field, reason)| invalid(&field, reason))?;
        (a_line_params(&m, &o, sized), pieces)
    } else {
        let pieces = tight_skirt(&m).map_err(|(field, reason)| invalid(&field, reason))?;
        (param_defs(&m, sized), pieces)
    };
    let cmds = emit(&defs, &pieces, font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    let warnings = warning_list(&m);
    Ok(json!({
        "style": if a_line { "a-line" } else { "tight" },
        "pieces": pieces.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        "size": size,
        "measurements": {"waist": m.waist, "hip": m.hip},
        "commands": cmds.len(),
        "warnings": warnings,
    }))
}

/// `waist` と `hip` の参照先をその号のサイズ表パラメータに替える（数値は書き込まないので、
/// 利用者がサイズ表の値を書き換えていればそれが使われる）。付け替える前に、デザインの採寸値と
/// その号の値で検証し、不正なら何も変えない。
fn set_size(params: &Value) -> Result<Value, PluginError> {
    let size = size_param(params, false)?;
    let rows = user_params()?;
    if value_of(&rows, "waist").is_none() {
        return Err(invalid(
            "design",
            "先に型紙を製図してください（タイトスカートか A ラインスカート）",
        ));
    }
    let mut m = SkirtMeasurements::default();
    for (name, slot) in fields_mut(&mut m) {
        if let Some(v) = value_of(&rows, name) {
            *slot = v;
        }
    }
    for (field, slot) in [("waist", &mut m.waist), ("hip", &mut m.hip)] {
        let table = format!("size{size}_{field}");
        *slot = value_of(&rows, &table).ok_or_else(|| {
            invalid(
                "design",
                format!("サイズ表のパラメータ `{table}` がありません"),
            )
        })?;
    }
    validate(&m).map_err(|(field, reason)| {
        invalid(
            &field,
            format!("{size} 号のサイズ表の値では製図できません: {reason}"),
        )
    })?;
    run(
        "parameters.change",
        &json!({"changes": {"waist": format!("size{size}_waist"), "hip": format!("size{size}_hip")}}),
    )?;
    let rows = user_params()?;
    Ok(json!({
        "size": size,
        "waist": value_of(&rows, "waist"),
        "hip": value_of(&rows, "hip"),
        "warnings": warning_list(&m),
    }))
}

/// 型紙のスケッチ（`tight_skirt` が作る順）。
const SKETCHES: [&str; 3] = ["FrontSkirt", "BackSkirt", "Waistband"];

/// 出力ファイル名の頭。許可フォルダの直下に置く普通の名前だけを受ける。
fn file_prefix(params: &Value) -> Result<String, PluginError> {
    let prefix = params
        .get("file_prefix")
        .and_then(Value::as_str)
        .unwrap_or("skirt")
        .trim();
    let plain = !prefix.is_empty()
        && prefix.chars().count() <= 64
        && !prefix.starts_with('.')
        && !prefix.chars().any(|c| {
            matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
        });
    if plain {
        Ok(prefix.to_string())
    } else {
        Err(invalid(
            "file_prefix",
            "ファイル名は 64 文字以内で、/ \\ : * ? \" < > | を含まず、. で始まらない名前にしてください",
        ))
    }
}

/// 製図済みかを確かめ、`waist` の参照先から号を返す（`size9_waist` なら `9`、数値なら `custom`）。
fn drafted_size() -> Result<String, PluginError> {
    let list = run("parameters.list", &json!({"filter": "user"}))?;
    let waist = list["parameters"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["name"] == "waist"))
        .ok_or_else(|| {
            invalid(
                "design",
                "先に型紙を製図してください（タイトスカートか A ラインスカート）",
            )
        })?;
    let expr = waist["expression"].as_str().unwrap_or("").trim();
    Ok(SIZES
        .iter()
        .map(|(n, _, _)| *n)
        .find(|n| expr == format!("size{n}_waist"))
        .unwrap_or("custom")
        .to_string())
}

/// スケッチの既定の DXF（mm、LINE と ARC だけ）。
fn sketch_dxf(sketch: &str) -> Result<String, PluginError> {
    let reply = run(
        "sketch.export_dxf",
        &json!({"sketch": sketch, "units": "mm"}),
    )?;
    reply["dxf"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| invalid("sketch.export_dxf", "DXF の本文がありません"))
}

/// 各パーツの DXF を許可フォルダ `output` に `<prefix>-<号>-<パーツ名>.dxf` で書く。
/// `style: "plain"`（既定）は本体の出力そのまま、`"roles"` は線の役割ごとに層を分け、パーツ名と号の TEXT を足す。
fn export_dxf(params: &Value) -> Result<Value, PluginError> {
    let prefix = file_prefix(params)?;
    let style = params
        .get("style")
        .and_then(Value::as_str)
        .unwrap_or("plain");
    if style != "plain" && style != "roles" {
        return Err(invalid(
            "style",
            format!("style `{style}` はありません（plain、roles）"),
        ));
    }
    let size = drafted_size()?;
    let mut written = Vec::new();
    let mut counts: std::collections::BTreeMap<&str, usize> =
        Layer::ALL.iter().map(|l| (l.name(), 0)).collect();
    for sketch in SKETCHES {
        let text = sketch_dxf(sketch)?;
        let text = if style == "roles" {
            roles_dxf(sketch, &size, &text, &mut counts)?
        } else {
            text
        };
        let file = format!("{prefix}-{size}-{sketch}.dxf");
        files::write_file("output", &file, text.as_bytes())?;
        written.push(file);
    }
    let mut reply = json!({"size": size, "style": style, "files": written});
    if style == "roles" {
        let unknown = counts.get(Layer::Unknown.name()).copied().unwrap_or(0);
        reply["layers"] = json!(counts);
        reply["warnings"] = if unknown > 0 {
            json!([{"field": "style", "reason": format!("役割が分からない図形が {unknown} 個あり、層 UNKNOWN に置きました")}])
        } else {
            json!([])
        };
    }
    Ok(reply)
}

/// 本体の DXF を、`sketch.inspect` の線の役割で層分けして書き直す。
fn roles_dxf(
    sketch: &str,
    size: &str,
    plain: &str,
    counts: &mut std::collections::BTreeMap<&'static str, usize>,
) -> Result<String, PluginError> {
    let inspect = run("sketch.inspect", &json!({"sketch": sketch}))?;
    let curves = curve_ends(&inspect);
    let ents =
        read_entities(plain).map_err(|e| PluginError::Unsupported(format!("{sketch}: {e}")))?;
    let layers = assign_layers(&ents, &curves);
    for l in &layers {
        *counts.entry(l.name()).or_default() += 1;
    }
    let label_at = inspect["links"].as_array().and_then(|links| {
        links.iter().find(|l| l["kind"] == "text").and_then(|l| {
            Some((
                l["source"]["at"][0].as_f64()?,
                l["source"]["at"][1].as_f64()?,
            ))
        })
    });
    let mut texts = Vec::new();
    if let Some((x, y)) = label_at {
        texts.push(Text {
            at: (x, y + 12.0),
            height: 5.0,
            text: format!("{sketch} SIZE {}", size.to_uppercase()),
        });
        *counts.entry(Layer::Annotation.name()).or_default() += 1;
    }
    let pairs: Vec<_> = ents.into_iter().zip(layers).collect();
    write_dxf(&pairs, &texts).map_err(|e| PluginError::Unsupported(format!("{sketch}: {e}")))
}

/// 各スケッチの DXF を読み、A4 分割の実寸 PDF を許可フォルダ `output` に書く。
fn export_pdf(params: &Value) -> Result<Value, PluginError> {
    let prefix = file_prefix(params)?;
    drafted_size()?;
    let mut lines = Vec::new();
    for sketch in SKETCHES {
        let text = sketch_dxf(sketch)?;
        let paths =
            dxf_entities(&text).map_err(|e| PluginError::Unsupported(format!("{sketch}: {e}")))?;
        lines.extend(paths.into_iter().map(|p| {
            let mut pts = p.pts;
            if p.closed
                && let Some(&first) = pts.first()
            {
                pts.push(first);
            }
            pts
        }));
    }
    let (pdf, tiling) = tiled_pdf(&lines);
    let file = format!("{prefix}.pdf");
    files::write_file("output", &file, &pdf)?;
    Ok(
        json!({"file": file, "pages": tiling.pages, "cols": tiling.cols, "rows": tiling.rows, "bytes": pdf.len()}),
    )
}

export!(Plugin);
