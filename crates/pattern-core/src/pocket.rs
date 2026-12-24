//! パッチポケット（独自定義、ブラウザ版用）。
//!
//! 仕上がり線は上辺が水平の長方形で、下の 2 つの角を面取りした 6 角形。口の折り返し（見返し）は、縫い代の元線の
//! 上辺だけを外へ出して表す（裾の折り代と同じ方法）。y は上向き。

use crate::expr::Expr;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 下の角の面取り（mm）。
pub const CHAMFER: f64 = 15.0;
/// 口の折り返し（mm）。
pub const TOP_FOLD: f64 = 30.0;

fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

/// 幅と深さを確かめる（幅 0 は作らない）。
pub fn validate_pocket(width: f64, depth: f64) -> Result<(), (String, String)> {
    let e = |f: &str, r: &str| Err((f.to_string(), r.to_string()));
    if !width.is_finite() || !(width == 0.0 || (80.0..=250.0).contains(&width)) {
        return e(
            "pocket_width",
            "ポケット幅は 0（作らない）か 8〜25 cm にしてください",
        );
    }
    if !depth.is_finite() || !(80.0..=300.0).contains(&depth) {
        return e("pocket_depth", "ポケット深さは 8〜30 cm にしてください");
    }
    Ok(())
}

/// ポケット 1 枚。左下 (x0, y0) から幅 `w`、深さ `h`。
pub fn pocket_piece(w: f64, h: f64, seam: f64, x0: f64, y0: f64) -> Piece {
    let c = CHAMFER;
    let outline = |top: f64| -> Vec<Pt> {
        vec![
            pt(x0, y0 + top),
            pt(x0, y0 + c),
            pt(x0 + c, y0),
            pt(x0 + w - c, y0),
            pt(x0 + w, y0 + c),
            pt(x0 + w, y0 + top),
        ]
    };
    let poly = |role: Role, pts: Vec<Pt>, closed: bool| Path {
        role,
        curve: Curve::Polyline { pts, closed },
    };
    let mut paths = vec![poly(Role::Stitch, outline(h), true)];
    paths.push(poly(
        Role::AllowanceBase,
        outline(h + (TOP_FOLD - seam).max(0.0)),
        true,
    ));
    paths.push(poly(
        Role::Grain,
        vec![
            pt(x0 + w * 0.3, y0 + h * 0.2),
            pt(x0 + w * 0.3, y0 + h * 0.75),
        ],
        false,
    ));
    // 口の両端に合印
    for (x, d) in [(x0, 5.0), (x0 + w, -5.0)] {
        paths.push(poly(
            Role::Notch,
            vec![pt(x, y0 + h), pt(x + d, y0 + h)],
            false,
        ));
    }
    Piece {
        name: "Pocket".into(),
        paths,
        labels: vec![Label {
            at: pt(x0 + w * 0.6, y0 + h * 0.45),
            text_en: "POCKET".into(),
            text_ja: "ポケット".into(),
            height: 6.0,
        }],
        outside: (x0 - 100.0, y0 - 100.0),
    }
}

/// 付け位置の印（角から 3 mm 内側の小さな L 字と、下辺の中央の印）。口の左端 (x, y)、幅 `w`、深さ `h`。
pub fn placement_marks(x: f64, y: f64, w: f64, h: f64) -> Vec<Path> {
    let i = 3.0;
    let l = 8.0;
    let poly = |pts: Vec<Pt>| Path {
        role: Role::Notch,
        curve: Curve::Polyline { pts, closed: false },
    };
    let (xl, xr, yt, yb) = (x + i, x + w - i, y - i, y - h + i);
    vec![
        poly(vec![pt(xl + l, yt), pt(xl, yt), pt(xl, yt - l)]),
        poly(vec![pt(xr - l, yt), pt(xr, yt), pt(xr, yt - l)]),
        poly(vec![pt(x + w / 2.0, yb), pt(x + w / 2.0, yb + 5.0)]),
    ]
}

#[cfg(test)]
#[path = "pocket_tests.rs"]
mod tests;
