//! タイトスカートの後ろスリット（持ち出し）と、ファスナーのあき止まりの印（独自定義、数値で作る）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-21.md`。ヨークで分けた後の下のスカートにも使える
//! （後ろ中心の線は出来上がり線・縫い代の元線とも最後の線で、上 → 裾の 2 点）。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Path, Piece, Pt, Role};

/// スリットの持ち出しの幅（mm）。
pub const SLIT_EXT: f64 = 40.0;
/// スリットの長さの下限（mm）。
pub const SLIT_MIN: f64 = 100.0;

fn mk(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p)).collect(),
            closed: false,
        },
    }
}

fn last_index(piece: &Piece, role: Role) -> Option<usize> {
    piece.paths.iter().rposition(|p| p.role == role)
}

/// 後ろ中心の線（出来上がり線の最後の線）の上端と裾。
fn center(piece: &Piece) -> Option<(P, P)> {
    let i = last_index(piece, Role::Stitch)?;
    let v = geom::control_points(&piece.paths[i]);
    (v.len() == 2).then(|| (v[0], v[1]))
}

/// 後ろ中心の裾から `length` の高さまでのスリット。持ち出しは外（中心の線の −x 側）へ SLIT_EXT。
pub fn back_slit(piece: &mut Piece, length: f64) -> Result<(), (String, String)> {
    let bad = || {
        (
            "slit_length".to_string(),
            "後ろ中心の線が見つかりません".to_string(),
        )
    };
    let (top, hem) = center(piece).ok_or_else(bad)?;
    let x = hem.0;
    let l = hem.1 + length;
    let e = SLIT_EXT;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let i = last_index(piece, role).ok_or_else(bad)?;
        let v = geom::control_points(&piece.paths[i]);
        if v.len() != 2 {
            return Err(bad());
        }
        let h = v[1].1;
        piece.paths[i] = poly(role, &[top, (x, l), (x - e, l - e), (x - e, h), (x, h)]);
    }
    // スリット止まりの合印（内側 5 mm）と、持ち出しの折り山（後ろ中心の線の延長）
    piece
        .paths
        .push(poly(Role::Notch, &[(x + 0.1, l), (x + 5.1, l)]));
    piece.paths.push(poly(Role::Dart, &[(x, l), hem]));
    Ok(())
}

/// 後ろ中心の線上、高さ `y`（上端から 10 mm 以内なら 10 mm 下げる）にあき止まりの合印（内側 5 mm）。
pub fn zip_stop(piece: &mut Piece, y: f64) {
    if let Some((top, _)) = center(piece) {
        let y = y.min(top.1 - 10.0);
        let x = top.0;
        piece
            .paths
            .push(poly(Role::Notch, &[(x + 0.1, y), (x + 5.1, y)]));
    }
}

/// パーツ全体を x 方向へずらす。
pub fn shift_x(piece: &mut Piece, dx: f64) {
    let mv = |p: &mut Pt| p.x = Expr::mm(p.x.value + dx);
    for path in &mut piece.paths {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in &mut piece.labels {
        mv(&mut l.at);
    }
    piece.outside.0 += dx;
}
