//! 型紙の表現: パーツ、線、ラベル、採寸パラメータ。

use crate::expr::Expr;

/// スケッチ上の点。座標はどちらも式つき。
#[derive(Debug, Clone, PartialEq)]
pub struct Pt {
    pub x: Expr,
    pub y: Expr,
}

/// 線の形。
#[derive(Debug, Clone, PartialEq)]
pub enum Curve {
    /// 点を順に結ぶ直線の列。`closed` なら最後の点から最初の点へも結ぶ。
    Polyline { pts: Vec<Pt>, closed: bool },
    /// 点を滑らかに通るスプライン。
    Spline { pts: Vec<Pt> },
}

/// 線の役割。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// 出来上がり線。
    Stitch,
    /// 縫い代を付ける元の線（補助線）。裾だけ下げた出来上がり線で、これを一律にオフセットすると裁ち線になる。
    AllowanceBase,
    /// ダーツ。
    Dart,
    /// 地の目線。
    Grain,
    /// 合印。
    Notch,
}

/// 役割つきの線。
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub role: Role,
    pub curve: Curve,
}

/// パーツ名のラベル。英字と日本語を両方持ち、出力時にフォントの指定で選ぶ。
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// 文字列の中央の基準点（`sketch.text {align:"center"}` で置く）。
    pub at: Pt,
    pub text_en: String,
    pub text_ja: String,
    /// 大文字の高さ（mm）。
    pub height: f64,
}

/// 型紙の 1 パーツ。SolidCraft では 1 つのスケッチになる。
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub name: String,
    pub paths: Vec<Path>,
    pub labels: Vec<Label>,
    /// 縫い代を付ける側にある数値の点（mm）。
    pub outside: (f64, f64),
}

/// SolidCraft のユーザーパラメータ 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct ParamDef {
    pub name: String,
    pub value_mm: f64,
    /// 他のパラメータを参照する式。`None` なら `"<value_mm> mm"` として渡す。
    pub expression: Option<String>,
    pub comment: String,
}

impl ParamDef {
    /// `parameters.add` に渡す式。
    pub fn expression_text(&self) -> String {
        match &self.expression {
            Some(e) => e.clone(),
            None => format!("{} mm", Expr::mm(self.value_mm).text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_expression_defaults_to_mm_value() {
        let p = ParamDef {
            name: "waist".into(),
            value_mm: 640.0,
            expression: None,
            comment: String::new(),
        };
        assert_eq!(p.expression_text(), "640 mm");
        let q = ParamDef {
            expression: Some("size9_waist".into()),
            ..p
        };
        assert_eq!(q.expression_text(), "size9_waist");
    }
}
