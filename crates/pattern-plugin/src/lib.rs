//! SolidCraft の型紙製図プラグイン。製図は `pattern-core` が行い、ここはそのコマンド列を流す薄い層。

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::commands;
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::entry::Guest;
use pattern_core::{
    SIZES, SkirtMeasurements, emit, params as param_defs, tight_skirt, validate, warnings,
};
use serde_json::{Value, json};

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let reply = match entry.as_str() {
            "tight-skirt" => draft_tight_skirt(&params),
            "set-size" => set_size(&params),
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

fn measurements(params: &Value, size: &str) -> Result<SkirtMeasurements, PluginError> {
    let mut m = SkirtMeasurements::default();
    let fields: [(&str, &mut f64); 11] = [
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
    ];
    for (name, slot) in fields {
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

fn draft_tight_skirt(params: &Value) -> Result<Value, PluginError> {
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
    let pieces = tight_skirt(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    let font = params.get("label_font").and_then(Value::as_str);
    let sized = (size != "custom").then_some(size.as_str());
    let cmds = emit(&param_defs(&m, sized), &pieces, font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    let warnings: Vec<Value> = warnings(&m)
        .into_iter()
        .map(|(field, reason)| json!({"field": field, "reason": reason}))
        .collect();
    Ok(json!({
        "pieces": pieces.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        "size": size,
        "measurements": {"waist": m.waist, "hip": m.hip},
        "commands": cmds.len(),
        "warnings": warnings,
    }))
}

/// `waist` と `hip` の参照先をその号のサイズ表パラメータに替える（数値は書き込まないので、
/// 利用者がサイズ表の値を書き換えていればそれが使われる）。
fn set_size(params: &Value) -> Result<Value, PluginError> {
    let size = size_param(params, false)?;
    if value_of(&user_params()?, "waist").is_none() {
        return Err(invalid(
            "design",
            "先に型紙を製図してください（tight-skirt）",
        ));
    }
    run(
        "parameters.change",
        &json!({"changes": {"waist": format!("size{size}_waist"), "hip": format!("size{size}_hip")}}),
    )?;
    let rows = user_params()?;
    Ok(json!({"size": size, "waist": value_of(&rows, "waist"), "hip": value_of(&rows, "hip")}))
}

export!(Plugin);
