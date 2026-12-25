//! SolidCraft の型紙製図プラグイン。製図は `pattern-core` が行い、ここはそのコマンド列を流す薄い層。

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::types::{FieldFailure, PluginError};
use craft::plugin::{commands, files};
use exports::craft::plugin::entry::Guest;
use pattern_core::dxf::{
    Layer, Text, assign_layers, curve_ends, read_entities, stitch_spline_length,
    stitch_spline_lengths, write_dxf,
};
use pattern_core::marker::{
    MarkerPiece, cut_counts, cut_outline, layout as marker_layout, marker_pdf, meters, usable_width,
};
use pattern_core::pdf::{dxf_entities, tiled_pdf};
use pattern_core::sizes::BUST_SIZES;
use pattern_core::{
    ALineOptions, BodiceMeasurements, Expr, SIZES, SkirtMeasurements, SleeveOptions, a_line_params,
    a_line_skirt, bodice_block, bodice_params, cap_adjust_secant, cap_adjust_step, emit,
    params as param_defs, sleeve_params, sleeve_piece, tight_skirt, validate, validate_bodice,
    validate_sleeve, warnings, warnings_bodice,
};
use pattern_core::{
    CollarOptions, collar_adjust_secant, collar_adjust_step, collar_params, collar_piece,
    collar_sizes, validate_collar, warnings_collar,
};
use pattern_core::{PantsMeasurements, pants, pants_params, validate_pants, warnings_pants};
use serde_json::{Value, json};

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let reply = match entry.as_str() {
            "tight-skirt" => draft_skirt(&params, false),
            "a-line-skirt" => draft_skirt(&params, true),
            "bodice-block" => draft_bodice(&params),
            "sleeve" => draft_sleeve(&params),
            "collar" => draft_collar(&params),
            "pants" => draft_pants(&params),
            "set-size" => set_size(&params),
            "export-pdf" => export_pdf(&params),
            "export-dxf" => export_dxf(&params),
            "marking" => marking(&params),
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

/// 製図前に出力やサイズ変更を押したときの理由。
const NOT_DRAFTED: &str =
    "先に型紙を製図してください（タイトスカート、A ラインスカート、身頃原型、パンツのどれか）";

/// デザインに製図されている型。
#[derive(Clone, Copy, PartialEq)]
enum Garment {
    Skirt,
    Pants,
    /// 身頃原型。`sleeve` は袖（`sleeve_length` がある）、`collar` は衿（`collar_height` がある）も製図済み。
    Bodice {
        sleeve: bool,
        collar: bool,
    },
}

impl Garment {
    /// デザインのパラメータ名から判断する: `waist` が無ければ製図前、`bust` があれば身頃、なければスカート。
    fn from_names(has: &dyn Fn(&str) -> bool) -> Option<Garment> {
        if !has("waist") {
            return None;
        }
        Some(if has("bust") {
            Garment::Bodice {
                sleeve: has("sleeve_length"),
                collar: has("collar_height"),
            }
        } else if has("crotch_depth") {
            Garment::Pants
        } else {
            Garment::Skirt
        })
    }

    fn of(rows: &[(String, f64)]) -> Option<Garment> {
        Garment::from_names(&|n| value_of(rows, n).is_some())
    }

    /// 型紙のスケッチ（身頃、袖、衿の順）。
    fn sketches(self) -> Vec<&'static str> {
        match self {
            Garment::Skirt => vec!["FrontSkirt", "BackSkirt", "Waistband"],
            Garment::Pants => vec!["FrontPants", "BackPants", "Waistband"],
            Garment::Bodice { sleeve, collar } => {
                let mut v = vec!["FrontBodice", "BackBodice"];
                if sleeve {
                    v.push("Sleeve");
                }
                if collar {
                    v.push("Collar");
                }
                v
            }
        }
    }

    /// 出力ファイル名の頭の既定。
    fn default_prefix(self) -> &'static str {
        match self {
            Garment::Skirt => "skirt",
            Garment::Pants => "pants",
            Garment::Bodice { .. } => "bodice",
        }
    }

    /// 型紙のスケッチがすべてデザインにあるか確かめる（本体のコマンドの失敗は捕まえられないので先に調べる）。
    fn require_sketches(self) -> Result<(), PluginError> {
        let doc = run("document.inspect", &json!({}))?;
        let names: Vec<&str> = doc["sketches"]
            .as_array()
            .map(|a| a.iter().filter_map(|s| s["name"].as_str()).collect())
            .unwrap_or_default();
        match self.sketches().iter().find(|n| !names.contains(n)) {
            None => Ok(()),
            Some(&"Sleeve") => Err(invalid(
                "design",
                "袖のスケッチ（Sleeve）がありません。袖のパラメータ（sleeve_ で始まるもの）が残っています",
            )),
            Some(&"Collar") => Err(invalid(
                "design",
                "衿のスケッチ（Collar）がありません。衿のパラメータ（collar_ で始まるもの）が残っています",
            )),
            Some(n) => Err(invalid(
                "design",
                format!("型紙のスケッチ `{n}` がありません"),
            )),
        }
    }
}

/// 号のサイズ表パラメータの値。無ければ `invalid_input`。
fn table_value(rows: &[(String, f64)], size: &str, field: &str) -> Result<f64, PluginError> {
    let table = format!("size{size}_{field}");
    value_of(rows, &table).ok_or_else(|| {
        invalid(
            "design",
            format!("サイズ表のパラメータ `{table}` がありません"),
        )
    })
}

/// `waist` と `hip`（身頃は `waist` と `bust`）の参照先をその号のサイズ表パラメータに替える（数値は書き込まないので、
/// 利用者がサイズ表の値を書き換えていればそれが使われる）。付け替える前に、デザインの採寸値と
/// その号の値で検証し、不正なら何も変えない。
fn set_size(params: &Value) -> Result<Value, PluginError> {
    let size = size_param(params, false)?;
    let rows = user_params()?;
    let refused = |field: String, reason: String| {
        invalid(
            &field,
            format!("{size} 号のサイズ表の値では製図できません: {reason}"),
        )
    };
    match Garment::of(&rows).ok_or_else(|| invalid("design", NOT_DRAFTED))? {
        Garment::Skirt => {
            let mut m = SkirtMeasurements::default();
            for (name, slot) in fields_mut(&mut m) {
                if let Some(v) = value_of(&rows, name) {
                    *slot = v;
                }
            }
            m.waist = table_value(&rows, &size, "waist")?;
            m.hip = table_value(&rows, &size, "hip")?;
            validate(&m).map_err(|(f, r)| refused(f, r))?;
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
        Garment::Pants => {
            let mut m = pants_of(&rows);
            m.waist = table_value(&rows, &size, "waist")?;
            m.hip = table_value(&rows, &size, "hip")?;
            validate_pants(&m).map_err(|(f, r)| refused(f, r))?;
            run(
                "parameters.change",
                &json!({"changes": {"waist": format!("size{size}_waist"), "hip": format!("size{size}_hip")}}),
            )?;
            let rows = user_params()?;
            Ok(json!({
                "size": size,
                "waist": value_of(&rows, "waist"),
                "hip": value_of(&rows, "hip"),
                "warnings": pair_list(warnings_pants(&m)),
            }))
        }
        g @ Garment::Bodice { sleeve, collar } => {
            let mut m = bodice_of(&rows);
            m.waist = table_value(&rows, &size, "waist")?;
            m.bust = table_value(&rows, &size, "bust")?;
            validate_bodice(&m).map_err(|(f, r)| refused(f, r))?;
            let (so, sk) = sleeve_of(&rows);
            let (co, ck) = collar_of(&rows);
            if sleeve || collar {
                g.require_sketches()?;
            }
            if sleeve {
                validate_sleeve(&m, &so, sk).map_err(|(f, r)| refused(f, r))?;
            }
            if collar {
                validate_collar(&m, &co, ck).map_err(|(f, r)| refused(f, r))?;
            }
            run(
                "parameters.change",
                &json!({"changes": {"waist": format!("size{size}_waist"), "bust": format!("size{size}_bust")}}),
            )?;
            let mut warnings = bodice_warning_list(&m);
            let cap = if sleeve {
                let fit = fit_cap(&m, &so, sk, &refused)?;
                warnings.extend(fit.cap_warning(&so));
                Some(fit)
            } else {
                None
            };
            let neck = if collar {
                let fit = fit_collar(&m, &co, ck, &refused)?;
                warnings.extend(collar_warning_list(&m, &co, &fit));
                Some(fit)
            } else {
                None
            };
            let rows = user_params()?;
            let mut reply = json!({
                "size": size,
                "waist": value_of(&rows, "waist"),
                "bust": value_of(&rows, "bust"),
                "warnings": warnings,
            });
            if let Some(fit) = cap {
                reply["cap_ease_actual"] = json!(round2(so.cap_ease + fit.residual));
            }
            if let Some(fit) = neck {
                reply["collar_fit"] = json!(round2(fit.residual));
            }
            Ok(reply)
        }
    }
}

/// 身頃原型を製図する。
fn draft_bodice(params: &Value) -> Result<Value, PluginError> {
    let size = size_param(params, true)?;
    let mut m = BodiceMeasurements::default();
    for (name, slot) in m.fields_mut() {
        match params.get(name) {
            None | Some(Value::Null) => {}
            Some(v) => {
                *slot = v
                    .as_f64()
                    .ok_or_else(|| invalid(name, "数値を入れてください"))?
            }
        }
    }
    if let (Some((_, w, _)), Some((_, b))) = (
        SIZES.iter().find(|(n, _, _)| *n == size),
        BUST_SIZES.iter().find(|(n, _)| *n == size),
    ) {
        m.waist = *w;
        m.bust = *b;
    }
    validate_bodice(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    if value_of(&user_params()?, "waist").is_some() {
        return Err(invalid(
            "design",
            "すでに製図済みです。サイズ変更は set-size を使ってください",
        ));
    }
    let pieces = bodice_block(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    let font = params.get("label_font").and_then(Value::as_str);
    let sized = (size != "custom").then_some(size.as_str());
    let cmds = emit(&bodice_params(&m, sized), &pieces, font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    Ok(json!({
        "style": "bodice",
        "pieces": pieces.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        "size": size,
        "measurements": {"bust": m.bust, "waist": m.waist},
        "commands": cmds.len(),
        "warnings": bodice_warning_list(&m),
    }))
}

/// デザインのパラメータから読んだ身頃の採寸値（無い項目は既定値）。
fn bodice_of(rows: &[(String, f64)]) -> BodiceMeasurements {
    let mut m = BodiceMeasurements::default();
    for (name, slot) in m.fields_mut() {
        if let Some(v) = value_of(rows, name) {
            *slot = v;
        }
    }
    m
}

/// デザインのパラメータから読んだ袖の設定と `sleeve_cap_adjust`（無い項目は既定値、k は 0）。
fn sleeve_of(rows: &[(String, f64)]) -> (SleeveOptions, f64) {
    let mut o = SleeveOptions::default();
    for (name, slot) in o.fields_mut() {
        if let Some(v) = value_of(rows, name) {
            *slot = v;
        }
    }
    (o, value_of(rows, "sleeve_cap_adjust").unwrap_or(0.0))
}

/// 出来上がり線のスプラインの長さ（`fit_points` 個の通過点のもの）を、そのスケッチの DXF から測る。
fn spline_length(sketch: &str, fit_points: usize) -> Result<f64, PluginError> {
    let inspect = run("sketch.inspect", &json!({"sketch": sketch}))?;
    let dxf = sketch_dxf(sketch)?;
    stitch_spline_length(&inspect, &dxf, fit_points)
        .map_err(|e| PluginError::Unsupported(format!("{sketch}: {e}")))
}

/// 実測で合わせた結果。`k` は補正パラメータの値、`residual` は 実測 − 目標（mm）。
struct Fit {
    k: f64,
    residual: f64,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl Fit {
    fn cap_warning(&self, o: &SleeveOptions) -> Option<Value> {
        (self.residual.abs() > 1.0).then(|| {
            json!({"field": "cap_ease", "reason": format!(
                "袖山と袖ぐりの差が {} mm になりました（いせ分 {} mm から 1 mm 以上ずれています）",
                Expr::mm(round2(o.cap_ease + self.residual)).text,
                Expr::mm(o.cap_ease).text
            )})
        })
    }
}

/// 補正パラメータ `param` を、残差 `residual()` が 0 になるよう合わせる。`k` は今の値。1 回目は `step`、
/// 残差が 0.5 mm を超えたら `secant` でもう 1 回直す。新しい k は書き込む前に `check` で検証し、通らなければ
/// そのエラーを返す（実行は丸ごと取り消される）。
fn fit_param(
    param: &str,
    k: f64,
    residual: &dyn Fn() -> Result<f64, PluginError>,
    check: &dyn Fn(f64) -> Result<(), PluginError>,
    step: fn(f64, f64) -> f64,
    secant: fn(f64, f64, f64, f64) -> f64,
) -> Result<Fit, PluginError> {
    let apply = |k: f64| -> Result<f64, PluginError> {
        check(k)?;
        run(
            "parameters.change",
            &json!({"changes": {param: format!("{k:.6} mm")}}),
        )?;
        residual()
    };
    let r0 = residual()?;
    let k1 = step(k, r0);
    let r1 = apply(k1)?;
    if r1.abs() <= 0.5 {
        return Ok(Fit {
            k: k1,
            residual: r1,
        });
    }
    let k2 = secant(k, r0, k1, r1);
    let r2 = apply(k2)?;
    Ok(Fit {
        k: k2,
        residual: r2,
    })
}

/// 袖山の曲線の長さ − 袖ぐり（前 + 後ろ）が `cap_ease` になるよう `sleeve_cap_adjust` を合わせる（傾き −1.96）。
fn fit_cap(
    m: &BodiceMeasurements,
    o: &SleeveOptions,
    k: f64,
    refuse: &dyn Fn(String, String) -> PluginError,
) -> Result<Fit, PluginError> {
    let armhole = spline_length("FrontBodice", 4)? + spline_length("BackBodice", 4)?;
    fit_param(
        "sleeve_cap_adjust",
        k,
        &|| Ok(spline_length("Sleeve", 7)? - armhole - o.cap_ease),
        &|k| validate_sleeve(m, o, k).map_err(|(f, r)| refuse(f, r)),
        cap_adjust_step,
        cap_adjust_secant,
    )
}

/// 衿の付け線（直線 2 S + 曲線 2 本）が衿ぐり一周（2 × (前 + 後ろ)）になるよう `collar_length_adjust` を合わせる
/// （傾き +2.0）。
fn fit_collar(
    m: &BodiceMeasurements,
    o: &CollarOptions,
    k: f64,
    refuse: &dyn Fn(String, String) -> PluginError,
) -> Result<Fit, PluginError> {
    let neck = 2.0 * (spline_length("FrontBodice", 3)? + spline_length("BackBodice", 3)?);
    let straight = 2.0 * collar_sizes(m, o, k).straight;
    let attach = || -> Result<f64, PluginError> {
        let inspect = run("sketch.inspect", &json!({"sketch": "Collar"}))?;
        let dxf = sketch_dxf("Collar")?;
        let curves = stitch_spline_lengths(&inspect, &dxf, 3)
            .map_err(|e| PluginError::Unsupported(format!("Collar: {e}")))?;
        if curves.len() != 2 {
            return Err(PluginError::Unsupported(format!(
                "Collar: expected two attach curves, found {}",
                curves.len()
            )));
        }
        Ok(straight + curves.iter().sum::<f64>())
    };
    fit_param(
        "collar_length_adjust",
        k,
        &|| Ok(attach()? - neck),
        &|k| validate_collar(m, o, k).map_err(|(f, r)| refuse(f, r)),
        collar_adjust_step,
        collar_adjust_secant,
    )
}

/// デザインのパラメータから読んだ衿の設定と `collar_length_adjust`（無い項目は既定値、k は 0）。
fn collar_of(rows: &[(String, f64)]) -> (CollarOptions, f64) {
    let mut o = CollarOptions::default();
    for (name, slot) in o.fields_mut() {
        if let Some(v) = value_of(rows, name) {
            *slot = v;
        }
    }
    (o, value_of(rows, "collar_length_adjust").unwrap_or(0.0))
}

/// 衿の警告: 形の警告と、合わせた後の差が 1 mm を超えたとき。
fn collar_warning_list(m: &BodiceMeasurements, o: &CollarOptions, fit: &Fit) -> Vec<Value> {
    let mut out: Vec<Value> = warnings_collar(m, o, fit.k)
        .into_iter()
        .map(|(field, reason)| json!({"field": field, "reason": reason}))
        .collect();
    if fit.residual.abs() > 1.0 {
        out.push(json!({"field": "collar_height", "reason": format!(
            "衿の付け線と衿ぐりの差が {} mm になりました（1 mm 以上ずれています）",
            Expr::mm(round2(fit.residual)).text
        )}));
    }
    out
}

/// 入力の値を設定に読む（無い項目は既定値のまま）。
fn read_fields<'a>(
    params: &Value,
    fields: impl IntoIterator<Item = (&'static str, &'a mut f64)>,
) -> Result<(), PluginError> {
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
    Ok(())
}

/// (項目名, 理由) の一覧を返り値の形にする。
fn pair_list(list: Vec<(String, String)>) -> Vec<Value> {
    list.into_iter()
        .map(|(field, reason)| json!({"field": field, "reason": reason}))
        .collect()
}

/// デザインのパラメータから読んだパンツの採寸値（無い項目は既定値）。
fn pants_of(rows: &[(String, f64)]) -> PantsMeasurements {
    let mut m = PantsMeasurements::default();
    for (name, slot) in m.fields_mut() {
        if let Some(v) = value_of(rows, name) {
            *slot = v;
        }
    }
    m
}

/// パンツを製図する。
fn draft_pants(params: &Value) -> Result<Value, PluginError> {
    let size = size_param(params, true)?;
    let mut m = PantsMeasurements::default();
    read_fields(params, m.fields_mut())?;
    if let Some(&(_, w, h)) = SIZES.iter().find(|(n, _, _)| *n == size) {
        m.waist = w;
        m.hip = h;
    }
    validate_pants(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    if value_of(&user_params()?, "waist").is_some() {
        return Err(invalid(
            "design",
            "すでに製図済みです。サイズ変更は set-size を使ってください",
        ));
    }
    let pieces = pants(&m).map_err(|(field, reason)| invalid(&field, reason))?;
    let font = params.get("label_font").and_then(Value::as_str);
    let sized = (size != "custom").then_some(size.as_str());
    let cmds = emit(&pants_params(&m, sized), &pieces, font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    Ok(json!({
        "style": "pants",
        "pieces": pieces.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        "size": size,
        "measurements": {"waist": m.waist, "hip": m.hip},
        "commands": cmds.len(),
        "warnings": pair_list(warnings_pants(&m)),
    }))
}

/// 身頃原型を製図したデザインに衿を足す。
fn draft_collar(params: &Value) -> Result<Value, PluginError> {
    let rows = user_params()?;
    match Garment::of(&rows) {
        Some(Garment::Bodice { collar: false, .. }) => {}
        Some(Garment::Bodice { collar: true, .. }) => {
            return Err(invalid(
                "design",
                "すでに衿を製図済みです。サイズ変更は set-size を使ってください",
            ));
        }
        _ => return Err(invalid("design", "先に身頃原型を製図してください")),
    }
    let m = bodice_of(&rows);
    let mut o = CollarOptions::default();
    read_fields(params, o.fields_mut())?;
    let piece = collar_piece(&m, &o, 0.0).map_err(|(field, reason)| invalid(&field, reason))?;
    let font = params.get("label_font").and_then(Value::as_str);
    let cmds = emit(&collar_params(&m, &o, 0.0), &[piece], font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    let fit = fit_collar(&m, &o, 0.0, &|field, reason| invalid(&field, reason))?;
    Ok(json!({
        "style": "collar",
        "pieces": ["Collar"],
        "commands": cmds.len(),
        "collar_fit": round2(fit.residual),
        "collar_length_adjust": (fit.k * 1000.0).round() / 1000.0,
        "warnings": collar_warning_list(&m, &o, &fit),
    }))
}

/// 身頃原型を製図したデザインに袖を足す。
fn draft_sleeve(params: &Value) -> Result<Value, PluginError> {
    let rows = user_params()?;
    match Garment::of(&rows) {
        Some(Garment::Bodice { sleeve: false, .. }) => {}
        Some(Garment::Bodice { sleeve: true, .. }) => {
            return Err(invalid(
                "design",
                "すでに袖を製図済みです。サイズ変更は set-size を使ってください",
            ));
        }
        _ => return Err(invalid("design", "先に身頃原型を製図してください")),
    }
    let m = bodice_of(&rows);
    let mut o = SleeveOptions::default();
    read_fields(params, o.fields_mut())?;
    validate_sleeve(&m, &o, 0.0).map_err(|(field, reason)| invalid(&field, reason))?;
    let piece = sleeve_piece(&m, &o, 0.0).map_err(|(field, reason)| invalid(&field, reason))?;
    let font = params.get("label_font").and_then(Value::as_str);
    let cmds = emit(&sleeve_params(&m, &o, 0.0), &[piece], font);
    for c in &cmds {
        run(&c.command, &c.params)?;
    }
    let fit = fit_cap(&m, &o, 0.0, &|field, reason| invalid(&field, reason))?;
    Ok(json!({
        "style": "sleeve",
        "pieces": ["Sleeve"],
        "commands": cmds.len(),
        "cap_ease_actual": round2(o.cap_ease + fit.residual),
        "sleeve_cap_adjust": (fit.k * 1000.0).round() / 1000.0,
        "warnings": fit.cap_warning(&o).into_iter().collect::<Vec<_>>(),
    }))
}

fn bodice_warning_list(m: &BodiceMeasurements) -> Vec<Value> {
    warnings_bodice(m)
        .into_iter()
        .map(|(field, reason)| json!({"field": field, "reason": reason}))
        .collect()
}

/// 出力ファイル名の頭。許可フォルダの直下に置く普通の名前だけを受ける。
fn file_prefix(params: &Value, default: &str) -> Result<String, PluginError> {
    let prefix = params
        .get("file_prefix")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or(default);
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

/// 製図済みかを確かめ、`waist` の参照先から号（`size9_waist` なら `9`、数値なら `custom`）と型を返す。
fn drafted() -> Result<(String, Garment), PluginError> {
    let list = run("parameters.list", &json!({"filter": "user"}))?;
    let rows = list["parameters"].as_array().cloned().unwrap_or_default();
    let has = |name: &str| rows.iter().any(|r| r["name"] == name);
    let waist = rows
        .iter()
        .find(|r| r["name"] == "waist")
        .ok_or_else(|| invalid("design", NOT_DRAFTED))?;
    let expr = waist["expression"].as_str().unwrap_or("").trim();
    let size = SIZES
        .iter()
        .map(|(n, _, _)| *n)
        .find(|n| expr == format!("size{n}_waist"))
        .unwrap_or("custom")
        .to_string();
    let garment = Garment::from_names(&has).ok_or_else(|| invalid("design", NOT_DRAFTED))?;
    garment.require_sketches()?;
    Ok((size, garment))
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
    let (size, garment) = drafted()?;
    let prefix = file_prefix(params, garment.default_prefix())?;
    let mut written = Vec::new();
    let mut counts: std::collections::BTreeMap<&str, usize> =
        Layer::ALL.iter().map(|l| (l.name(), 0)).collect();
    for sketch in garment.sketches() {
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
    let (_, garment) = drafted()?;
    let prefix = file_prefix(params, garment.default_prefix())?;
    let mut lines = Vec::new();
    for sketch in garment.sketches() {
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

/// 型紙を生地幅に並べて用尺を出し、並べた図を `<prefix>.pdf`（既定は型の名前 + `-marker`）に書く。デザインは変えない。
fn marking(params: &Value) -> Result<Value, PluginError> {
    let fabric_width = match params
        .get("fabric_width")
        .and_then(Value::as_str)
        .unwrap_or("1100")
    {
        "custom" => {
            let w = params
                .get("custom_width")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid("custom_width", "生地幅を数値で入れてください"))?;
            if !(600.0..=2000.0).contains(&w) {
                return Err(invalid(
                    "custom_width",
                    "生地幅は 600〜2000 mm にしてください",
                ));
            }
            w
        }
        w @ ("900" | "1100" | "1400" | "1500") => w.parse::<f64>().unwrap_or(1100.0),
        other => {
            return Err(invalid(
                "fabric_width",
                format!("生地幅 `{other}` はありません（900、1100、1400、1500、custom）"),
            ));
        }
    };
    let one_way = params
        .get("one_way")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (size, garment) = drafted()?;
    let default = format!("{}-marker", garment.default_prefix());
    let prefix = file_prefix(params, &default)?;
    let mut pieces = Vec::new();
    for sketch in garment.sketches() {
        let text = sketch_dxf(sketch)?;
        let inspect = run("sketch.inspect", &json!({"sketch": sketch}))?;
        let (outline, grain) = cut_outline(&text, &inspect)
            .map_err(|e| PluginError::Unsupported(format!("{sketch}: {e}")))?;
        let (count, mirror_second) = cut_counts(sketch);
        pieces.push(MarkerPiece {
            name: sketch.to_string(),
            outline,
            grain,
            count,
            mirror_second,
            fold: None,
        });
    }
    let usable = usable_width(fabric_width);
    let layout = marker_layout(&pieces, usable, one_way).map_err(|e| invalid("fabric_width", e))?;
    let pdf = marker_pdf(&layout, fabric_width);
    let file = format!("{prefix}.pdf");
    files::write_file("output", &file, &pdf)?;
    Ok(json!({
        "size": size,
        "fabric_width": fabric_width,
        "usable_width": usable,
        "one_way": one_way,
        "length_mm": (layout.length * 10.0).round() / 10.0,
        "meters": meters(layout.length),
        "efficiency": (layout.efficiency * 1000.0).round() / 1000.0,
        "pieces": pieces.iter().map(|p| json!({"name": p.name, "count": p.count})).collect::<Vec<_>>(),
        "file": file,
    }))
}

export!(Plugin);
