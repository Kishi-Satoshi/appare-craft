//! 式と数値を同時に持つ値。
//!
//! 製図の座標は、SolidCraft に渡す式（`text`）と、その式を今の採寸値で計算した値（`value`、mm）を
//! いつも組で持つ。式を渡せば採寸値の変更に型紙が追従し、値は検証と PDF に使う。

use std::ops::{Add, Div, Mul, Sub};

/// 式と、その式の今の値（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub text: String,
    pub value: f64,
}

impl Expr {
    /// 数値そのもの。text は末尾の不要な `.0` を付けず、負の数は括弧で包む。
    pub fn mm(v: f64) -> Expr {
        Expr {
            text: number_text(v),
            value: v,
        }
    }

    /// パラメータの参照。text はパラメータ名。
    pub fn param(name: &str, value: f64) -> Expr {
        Expr {
            text: name.to_string(),
            value,
        }
    }

    /// 定数倍。text は括弧で包む。
    pub fn scale(self, k: f64) -> Expr {
        Expr {
            text: format!("({} * {})", self.text, number_text(k)),
            value: self.value * k,
        }
    }

    /// `hypot(a, b)`（√(a² + b²)）。SolidCraft の式の関数。
    pub fn hypot(a: Expr, b: Expr) -> Expr {
        Expr {
            text: format!("hypot({}, {})", a.text, b.text),
            value: a.value.hypot(b.value),
        }
    }

    /// `min(a, b)`。SolidCraft の式の関数。
    pub fn min(a: Expr, b: Expr) -> Expr {
        Expr {
            text: format!("min({}, {})", a.text, b.text),
            value: a.value.min(b.value),
        }
    }

    /// `sqrt(a)`。中が負にならないことは呼ぶ側が `validate` で保証する。
    pub fn sqrt(self) -> Expr {
        Expr {
            text: format!("sqrt({})", self.text),
            value: self.value.sqrt(),
        }
    }
}

impl Add for Expr {
    type Output = Expr;
    fn add(self, rhs: Expr) -> Expr {
        Expr {
            text: format!("({} + {})", self.text, rhs.text),
            value: self.value + rhs.value,
        }
    }
}

impl Sub for Expr {
    type Output = Expr;
    fn sub(self, rhs: Expr) -> Expr {
        Expr {
            text: format!("({} - {})", self.text, rhs.text),
            value: self.value - rhs.value,
        }
    }
}

impl Mul for Expr {
    type Output = Expr;
    /// 式どうしの積（例 `flare * flare`）。SolidCraft は長さ × 長さ / 長さ を長さとして計算する。
    fn mul(self, rhs: Expr) -> Expr {
        Expr {
            text: format!("({} * {})", self.text, rhs.text),
            value: self.value * rhs.value,
        }
    }
}

impl Div for Expr {
    type Output = Expr;
    /// 式どうしの商。割る式が 0 にならないことは呼ぶ側が `validate` で保証する。
    fn div(self, rhs: Expr) -> Expr {
        Expr {
            text: format!("({} / {})", self.text, rhs.text),
            value: self.value / rhs.value,
        }
    }
}

/// 数値の式の文字列。小数第 9 位で丸め（`0.1 + 0.2` を `0.3` にする）、`-0` は `0` にする。
fn number_text(v: f64) -> String {
    let r = (v * 1e9).round() / 1e9;
    let r = if r == 0.0 { 0.0 } else { r };
    if r < 0.0 {
        format!("({r})")
    } else {
        format!("{r}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expr_keeps_text_and_value_in_step() {
        let hip = Expr::param("hip", 910.0);
        let ease = Expr::param("hip_ease", 40.0);
        let w = (hip + ease).scale(0.25) + Expr::mm(5.0);
        assert_eq!(w.value, 242.5);
        assert_eq!(w.text, "(((hip + hip_ease) * 0.25) + 5)");
    }

    #[test]
    fn sub_is_parenthesised() {
        let e = Expr::mm(10.0) - (Expr::mm(4.0) - Expr::mm(1.0));
        assert_eq!(e.value, 7.0);
        assert_eq!(e.text, "(10 - (4 - 1))");
    }

    #[test]
    fn mul_and_div_are_parenthesised() {
        let f = Expr::param("flare", 40.0);
        let e = (f.clone() * f) / (Expr::param("length", 600.0) - Expr::mm(180.0)).scale(2.0);
        assert!((e.value - 1600.0 / 840.0).abs() < 1e-12);
        assert_eq!(e.text, "((flare * flare) / ((length - 180) * 2))");
    }

    #[test]
    fn hypot_and_sqrt_keep_text_and_value() {
        let h = Expr::hypot(Expr::param("a", 3.0), Expr::mm(4.0) - Expr::mm(0.0));
        assert_eq!(h.value, 5.0);
        assert_eq!(h.text, "hypot(a, (4 - 0))");
        let s = (Expr::param("a", 3.0) * Expr::param("a", 3.0) + Expr::mm(16.0)).sqrt();
        assert_eq!(s.value, 5.0);
        assert_eq!(s.text, "sqrt(((a * a) + 16))");
        let m = Expr::min(Expr::param("a", 3.0).scale(0.4), Expr::mm(25.0));
        assert!((m.value - 1.2).abs() < 1e-12);
        assert_eq!(m.text, "min((a * 0.4), 25)");
    }

    #[test]
    fn numbers_have_no_trailing_zero_and_negatives_are_wrapped() {
        assert_eq!(Expr::mm(12.5).text, "12.5");
        assert_eq!(Expr::mm(600.0).text, "600");
        assert_eq!(Expr::mm(-3.0).text, "(-3)");
        assert_eq!(Expr::mm(0.1 + 0.2).text, "0.3");
        assert_eq!((Expr::param("w", 10.0) + Expr::mm(-3.0)).text, "(w + (-3))");
        // 1/3 倍は 9 桁残す（6 桁だと 200 mm で 0.0001 mm ずれる）
        assert_eq!(
            Expr::param("w", 1.0).scale(1.0 / 3.0).text,
            "(w * 0.333333333)"
        );
    }
}
