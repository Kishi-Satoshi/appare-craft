//! A ラインスカート（台形スカート）の製図式（独自定義）。
//!
//! ヒップ線より上（脇の曲線、ウエスト線、ダーツ）とウエストベルトはタイトスカートと同じ。ヒップ線の脇の点から
//! 裾の脇へ `flare` だけ外へ広げた直線を引き、裾は中心から裾の脇の点へ曲線で結ぶ。

use crate::expr::Expr;
use crate::model::{ParamDef, Piece};
use crate::skirt::{SkirtMeasurements, params, skirt_pieces, validate};

/// A ライン用の設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct ALineOptions {
    /// 1/4 身頃あたりの裾の脇の広がり。
    pub flare: f64,
}

impl Default for ALineOptions {
    fn default() -> Self {
        ALineOptions { flare: 40.0 }
    }
}

/// `flare` の上限（`0.25 × (丈 − 腰丈)`）。これより大きい広がりは別の製図法が要る。
pub fn max_flare(m: &SkirtMeasurements) -> f64 {
    0.25 * (m.length - m.hip_depth)
}

/// 採寸値と `flare` の検証。
pub fn validate_a_line(m: &SkirtMeasurements, o: &ALineOptions) -> Result<(), (String, String)> {
    validate(m)?;
    let max = max_flare(m);
    if !o.flare.is_finite() || o.flare < 0.0 || o.flare > max {
        return Err((
            "flare".into(),
            format!(
                "裾の広がりは 0〜{} mm にしてください（丈 − 腰丈 の 1/4 まで）",
                Expr::mm(max).text
            ),
        ));
    }
    Ok(())
}

/// A ラインスカートの型紙: 前スカート、後ろスカート、ウエストベルトの順。
pub fn a_line_skirt(
    m: &SkirtMeasurements,
    o: &ALineOptions,
) -> Result<Vec<Piece>, (String, String)> {
    validate_a_line(m, o)?;
    Ok(skirt_pieces(m, Some(Expr::param("flare", o.flare))))
}

/// SolidCraft に足すパラメータ: タイトスカートのものに `flare` を足す。
pub fn a_line_params(
    m: &SkirtMeasurements,
    o: &ALineOptions,
    size_name: Option<&str>,
) -> Vec<ParamDef> {
    let mut out = params(m, size_name);
    out.push(ParamDef {
        name: "flare".into(),
        value_mm: o.flare,
        expression: None,
        comment: "裾の広がり".into(),
    });
    out
}

#[cfg(test)]
#[path = "aline_tests.rs"]
mod tests;
