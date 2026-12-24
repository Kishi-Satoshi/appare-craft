//! ワンピースのギャザースカート（身頃のウエストに縫い合わせる、独自定義）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-23.md`。
//! 前スカートは 1 枚（前中心で切らない）、後ろスカートは後ろ中心で切る半分（2 枚・反転、ファスナーを付ける）。

use crate::expr::Expr;
use crate::gather::NOTCH_FRACTIONS;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// スカートの項目（mm、分量は倍）。
#[derive(Debug, Clone, Copy)]
pub struct DressSkirt {
    pub length: f64,
    pub gather: f64,
    pub hem: f64,
}

impl Default for DressSkirt {
    fn default() -> Self {
        DressSkirt {
            length: 600.0,
            gather: 1.8,
            hem: 30.0,
        }
    }
}

/// 後ろ中心のファスナーのあき止まり（スカートの上端から、mm）。
pub const ZIP_INTO_SKIRT: f64 = 180.0;

type Fail = (String, String);

fn err(f: &str, r: impl Into<String>) -> Fail {
    (f.to_string(), r.into())
}

pub fn validate_dress_skirt(s: &DressSkirt, seam: f64) -> Result<(), Fail> {
    if !s.length.is_finite() || !(300.0..=1200.0).contains(&s.length) {
        return Err(err(
            "skirt_length",
            "スカート丈は 30〜120 cm にしてください",
        ));
    }
    if !s.gather.is_finite() || !(1.2..=3.0).contains(&s.gather) {
        return Err(err(
            "skirt_gather",
            "スカートのギャザー分量は 1.2〜3 倍にしてください",
        ));
    }
    if !s.hem.is_finite() || s.hem < seam || s.hem > 60.0 {
        return Err(err(
            "skirt_hem",
            "スカートの裾の折り代は縫い代以上、6 cm 以下にしてください",
        ));
    }
    Ok(())
}

fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

fn poly(role: Role, v: &[(f64, f64)], closed: bool) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&(x, y)| pt(x, y)).collect(),
            closed,
        },
    }
}

fn rect(role: Role, x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
    poly(role, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true)
}

/// 前後のスカート。`front_half` / `back_half` は身頃の半身のウエストの縫い目の長さ。上端の y が `top`。
pub fn dress_skirts(
    s: &DressSkirt,
    seam: f64,
    front_half: f64,
    back_half: f64,
    top: f64,
) -> Result<Vec<Piece>, Fail> {
    validate_dress_skirt(s, seam)?;
    let h = s.length;
    let (y0, y1) = (top - h, top);
    let extra = s.hem - seam;
    let fw = 2.0 * front_half * s.gather;
    let bw = back_half * s.gather;
    let mut out = Vec::new();
    for (front, w, dx) in [(true, fw, 0.0), (false, bw, fw + 100.0 + 2.0 * seam)] {
        let mut paths = vec![
            rect(Role::Stitch, dx, y0, dx + w, y1),
            rect(Role::AllowanceBase, dx, y0 - extra, dx + w, y1),
        ];
        for f in NOTCH_FRACTIONS {
            let x = dx + w * f;
            paths.push(poly(Role::Notch, &[(x, y1 - 0.1), (x, y1 - 5.1)], false));
        }
        if !front {
            // 後ろ中心（左の辺）にファスナーのあき止まり
            let y = y1 - ZIP_INTO_SKIRT.min(0.5 * h);
            paths.push(poly(Role::Notch, &[(dx + 0.1, y), (dx + 5.1, y)], false));
        }
        let gx = dx + w * 0.375;
        paths.push(poly(
            Role::Grain,
            &[(gx, y0 + h * 0.2), (gx, y1 - h * 0.2)],
            false,
        ));
        let (name, ja, en) = if front {
            ("DressFrontSkirt", "前スカート（1 枚）", "FRONT SKIRT")
        } else {
            ("DressBackSkirt", "後ろスカート", "BACK SKIRT")
        };
        out.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: pt(dx + w * 0.5, y0 + h * 0.5),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 8.0,
            }],
            outside: (dx - 100.0, y0 - extra - 100.0),
        });
    }
    Ok(out)
}
