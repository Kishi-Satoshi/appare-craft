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

/// ジャケットの後ろのベンツ（仮の決め J-16・J-17）の持ち出しの幅と、長さの下限（mm）。
pub const VENT_EXT: f64 = 40.0;
pub const VENT_MIN: f64 = 100.0;

/// ジャケットの後ろ中心のベンツ: 後ろ身頃の後ろ中心（出来上がり線・縫い代の元線とも 1 本目で、裾 → 衿ぐりの縦の 2 点）に、
/// 裾から `length` の高さまで外（−x 側）へ VENT_EXT の持ち出しを付ける（上は 45° で後ろ中心へ戻る）。
/// 左右同じ形で 2 枚裁ち、片方は後ろ中心で折って見返しに、もう片方は伸ばしたまま持ち出しにする。
/// ベンツ止まりの合印（内側 5 mm）と、後ろ中心の折り山の線を最後に足す。
pub fn back_vent(piece: &mut Piece, length: f64) -> Result<(), (String, String)> {
    let bad = || {
        (
            "back_vent".to_string(),
            "後ろ中心が縦の直線ではないので、ベンツを作れません（後ろ中心の点の編集を取り消してください）"
                .to_string(),
        )
    };
    let first = |piece: &Piece, role: Role| piece.paths.iter().position(|p| p.role == role);
    let i = first(piece, Role::Stitch).ok_or_else(bad)?;
    let v = geom::control_points(&piece.paths[i]);
    if v.len() != 2 || (v[0].0 - v[1].0).abs() > 1e-6 || v[0].1 >= v[1].1 {
        return Err(bad());
    }
    let (hem, top) = (v[0], v[1]);
    let x = hem.0;
    let l = hem.1 + length;
    let e = VENT_EXT;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let i = first(piece, role).ok_or_else(bad)?;
        let v = geom::control_points(&piece.paths[i]);
        if v.len() != 2 || (v[0].0 - x).abs() > 1e-6 || (v[1].0 - x).abs() > 1e-6 {
            return Err(bad());
        }
        let h = v[0].1;
        piece.paths[i] = poly(role, &[(x, h), (x - e, h), (x - e, l - e), (x, l), top]);
    }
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
