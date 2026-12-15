//! 採寸値からタイトスカートを製図する `solidcraft run` 用のスクリプト JSON を標準出力に出す。
//!
//! `pattern-script [--size 7|9|11|custom] [--waist N] [--hip N] … [--label-font NAME]`
//! 採寸値の項目名は `SkirtMeasurements` と同じ（`--hip-depth` のようにハイフンでもよい）。
//! `--size` が号なら `waist` と `hip` はその号の値（既定 9）。`custom` なら指定した値。

use pattern_core::{SIZES, SkirtMeasurements, emit, params, script_json, tight_skirt};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(script) => {
            println!("{script}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pattern-script: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<String, String> {
    let mut m = SkirtMeasurements::default();
    let mut size = String::from("9");
    let mut font: Option<String> = None;
    let mut it = args.into_iter();
    while let Some(flag) = it.next() {
        let key = flag
            .strip_prefix("--")
            .ok_or(format!("unexpected argument `{flag}`"))?
            .replace('-', "_");
        let value = it.next().ok_or(format!("`{flag}` needs a value"))?;
        let num = || {
            value
                .parse::<f64>()
                .map_err(|_| format!("`{flag}` needs a number, not `{value}`"))
        };
        match key.as_str() {
            "size" => size = value.clone(),
            "label_font" => font = Some(value.clone()),
            "waist" => m.waist = num()?,
            "hip" => m.hip = num()?,
            "hip_depth" => m.hip_depth = num()?,
            "length" => m.length = num()?,
            "hip_ease" => m.hip_ease = num()?,
            "waist_ease" => m.waist_ease = num()?,
            "seam_allowance" => m.seam_allowance = num()?,
            "hem_allowance" => m.hem_allowance = num()?,
            "belt_width" => m.belt_width = num()?,
            "side_curve_adj" => m.side_curve_adj = num()?,
            "waist_curve_adj" => m.waist_curve_adj = num()?,
            _ => return Err(format!("unknown option `{flag}`")),
        }
    }
    let sized = if size == "custom" {
        None
    } else {
        let &(_, w, h) = SIZES
            .iter()
            .find(|(n, _, _)| *n == size)
            .ok_or(format!("unknown size `{size}`: use 7, 9, 11 or custom"))?;
        m.waist = w;
        m.hip = h;
        Some(size.as_str())
    };
    let pieces = tight_skirt(&m).map_err(|(field, reason)| format!("{field}: {reason}"))?;
    Ok(script_json(&emit(
        &params(&m, sized),
        &pieces,
        font.as_deref(),
    )))
}

#[cfg(test)]
mod tests {
    use super::run;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn default_is_size_9() {
        assert!(run(vec![]).unwrap().contains("size9_waist"));
    }

    #[test]
    fn custom_size_uses_given_values() {
        let s = run(args("--size custom --hip 930 --hip-depth 190")).unwrap();
        assert!(s.contains("\"930 mm\"") && s.contains("\"190 mm\""));
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        let waist = v["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["params"]["name"] == "waist")
            .unwrap();
        assert_eq!(waist["params"]["expression"], "640 mm");
    }

    #[test]
    fn errors_name_the_field() {
        assert_eq!(
            run(args("--size custom --waist 950"))
                .unwrap_err()
                .split(':')
                .next(),
            Some("waist")
        );
        assert!(run(args("--size 13")).is_err());
        assert!(run(args("--hip abc")).is_err());
        assert!(run(args("--colour red")).is_err());
    }

    #[test]
    fn label_font_switches_to_japanese() {
        assert!(
            run(args("--label-font Meiryo"))
                .unwrap()
                .contains("前スカート")
        );
    }
}
