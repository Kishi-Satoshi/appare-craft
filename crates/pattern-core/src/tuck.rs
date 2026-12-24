//! パンツの前タック（独自定義、数値で作る）。計画 `docs/superpowers/plans/2026-12-24-web-cad-26.md`。
//! 折り目線より脇側を、膝で 0・ウエストで `t` になるように外へ開き、ウエストのダーツをタックにまとめる。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Path, Piece, Pt, Role};

/// タックの開きの範囲（mm）。0 はなし。
pub const TUCK_RANGE: (f64, f64) = (15.0, 40.0);

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v
                .iter()
                .map(|&(x, y)| Pt {
                    x: Expr::mm(x),
                    y: Expr::mm(y),
                })
                .collect(),
            closed: false,
        },
    }
}

fn pts_mut(p: &mut Path) -> &mut Vec<Pt> {
    match &mut p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

fn nth(piece: &Piece, role: Role, k: usize) -> Option<usize> {
    piece
        .paths
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == role)
        .map(|(i, _)| i)
        .nth(k)
}

/// 前パンツに前タックを入れる（線と点の数はダーツの線が 1 本減り、印が 3 本増える）。
pub fn front_tuck(piece: &mut Piece, t: f64) -> Result<(), (String, String)> {
    let bad = || {
        (
            "front_tuck".to_string(),
            "前パンツの線が見つかりません".to_string(),
        )
    };
    let gi = piece
        .paths
        .iter()
        .position(|p| p.role == Role::Grain)
        .ok_or_else(bad)?;
    let crease = geom::control_points(&piece.paths[gi])[0].0;
    let si = nth(piece, Role::Stitch, 1).ok_or_else(bad)?;
    let side0 = geom::control_points(&piece.paths[si]);
    if side0.len() != 5 {
        return Err(bad());
    }
    let (knee_y, waist_y) = (side0[1].1, side0[4].1);
    // 腰の合印の位置（裾からの脇の線の長さ）を、開く前に測っておく
    let hip_arc = {
        let s = geom::spline_points(&side0, 64);
        let k = s
            .iter()
            .position(|q| (q.0 - side0[2].0).abs() < 1e-9 && (q.1 - side0[2].1).abs() < 1e-9);
        k.map(|k| geom::length(&s[..=k]))
    };
    // ダーツ（ウエストに口のある 3 点）を取り除き、その幅をタックに足す
    let dart_w = match piece
        .paths
        .iter()
        .position(|p| p.role == Role::Dart && geom::control_points(p).len() == 3)
    {
        Some(i) => {
            let d = geom::control_points(&piece.paths[i]);
            piece.paths.remove(i);
            (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1)
        }
        None => 0.0,
    };
    let field = |y: f64| t * ((y - knee_y) / (waist_y - knee_y)).clamp(0.0, 1.0);
    for p in &mut piece.paths {
        if p.role == Role::Grain {
            continue;
        }
        for q in pts_mut(p) {
            if q.x.value > crease + 0.5 {
                q.x = Expr::mm(q.x.value + field(q.y.value));
            }
        }
    }
    // ウエスト線（3 点）をまっすぐに戻す
    for role in [Role::Stitch, Role::AllowanceBase] {
        let k = if role == Role::Stitch { 2 } else { 3 };
        let i = nth(piece, role, k).ok_or_else(bad)?;
        let v = pts_mut(&mut piece.paths[i]);
        if v.len() == 3 {
            v[1] = Pt {
                x: Expr::mm(0.5 * (v[0].x.value + v[2].x.value)),
                y: Expr::mm(0.5 * (v[0].y.value + v[2].y.value)),
            };
        }
    }
    // 腰の合印を、裾から同じ長さの位置へ
    let side = geom::control_points(&piece.paths[si]);
    if let Some(a) = hip_arc {
        let s = geom::spline_points(&side, 64);
        let mut acc = 0.0;
        let mut at = side[2];
        for w in s.windows(2) {
            let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            if acc + l >= a {
                let u = (a - acc) / l;
                at = (
                    w[0].0 + u * (w[1].0 - w[0].0),
                    w[0].1 + u * (w[1].1 - w[0].1),
                );
                break;
            }
            acc += l;
        }
        let hip = side[2];
        if let Some(n) = piece.paths.iter_mut().find(|p| {
            p.role == Role::Notch && {
                let c = geom::control_points(p);
                c.len() == 2 && (c[0].1 - hip.1).abs() < 1.0 && (c[0].0 - hip.0).abs() < 2.0
            }
        }) {
            *n = poly(Role::Notch, &[at, (at.0 - 5.0, at.1)]);
        }
    }
    // タックの印: ウエスト線上の折り目の位置と、そこから脇へ T の位置に合印、それぞれ 60 mm 下までの点線
    let wi = nth(piece, Role::Stitch, 2).ok_or_else(bad)?;
    let w = geom::control_points(&piece.paths[wi]);
    let (ws, ct) = (w[0], w[2]);
    let y_at = |x: f64| ct.1 + (ws.1 - ct.1) * (x - ct.0) / (ws.0 - ct.0);
    let tw = t + dart_w;
    for x in [crease, crease + tw] {
        let y = y_at(x);
        piece
            .paths
            .push(poly(Role::Notch, &[(x, y - 0.1), (x, y - 5.1)]));
        piece.paths.push(poly(Role::Dart, &[(x, y), (x, y - 60.0)]));
    }
    Ok(())
}
