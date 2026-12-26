//! パンツのウエストベルトの合印とベルト通し（独自定義、数値で作る）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-30.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::skirt::waistband_piece;

/// ベルト通しの本数と、布の幅（裁ち切り、三つ折り）。
pub const LOOPS: usize = 5;
pub const LOOP_STRIP: f64 = 30.0;

fn mk(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, v: &[P], closed: bool) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p)).collect(),
            closed,
        },
    }
}

/// 前（後ろ）パンツの半身のウエストの縫い目の長さ: 出来上がり線のウエスト（3 本目の線）の長さ − ダーツの口、
/// またはタックの幅（上の点がウエスト線上の縦の点線 2 本の間）。脇ポケットで切る前に測る。
pub fn waist_seam(p: &Piece) -> Option<f64> {
    waist_seam_at(p, 2)
}

/// `idx` 本目の出来上がり線をウエストとして、口のあるダーツ（3 点）をすべて引く。スカートはウエストが後ろから 2 本目。
pub fn waist_seam_at(p: &Piece, idx: usize) -> Option<f64> {
    let w = p.paths.iter().filter(|q| q.role == Role::Stitch).nth(idx)?;
    let wp = geom::control_points(w);
    let len = geom::length(&geom::sample(w, geom::PER));
    let darts: Vec<Vec<P>> = p
        .paths
        .iter()
        .filter(|q| q.role == Role::Dart)
        .map(geom::control_points)
        .collect();
    let mouths: Vec<f64> = darts
        .iter()
        .filter(|d| d.len() == 3)
        .map(|d| (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1))
        .collect();
    if !mouths.is_empty() {
        return Some(len - mouths.iter().sum::<f64>());
    }
    let (a, b) = (wp[0], wp[wp.len() - 1]);
    let on = |q: P| (q.1 - (a.1 + (b.1 - a.1) * (q.0 - a.0) / (b.0 - a.0))).abs() < 0.5;
    let t: Vec<P> = darts
        .iter()
        .filter(|d| d.len() == 2 && (d[0].0 - d[1].0).abs() < 1e-6 && on(d[0]))
        .map(|d| d[0])
        .collect();
    if t.len() == 2 {
        return Some(len - (t[0].0 - t[1].0).hypot(t[0].1 - t[1].1));
    }
    Some(len)
}

/// ウエストベルトを作り直す: 長さ = 2 ×（前 + 後ろ）+ 持ち出し（右端）。下の辺に 脇・後ろ中心・脇・前中心 の合印、
/// `loops` なら上の辺にベルト通しの付け位置（10 mm の点線）。パンツは左端が前中心（見返しの側）。
/// スカート（後ろ中心のファスナー）は `front` と `back` を入れ替えて渡し、左端を後ろ中心にする。
pub fn rebuild_waistband(
    old: &Piece,
    front: f64,
    back: f64,
    overlap: f64,
    belt_h: f64,
    loops: bool,
) -> Piece {
    let y0 = geom::contour(old, Role::Stitch, geom::PER)
        .iter()
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    let l = 2.0 * (front + back) + overlap;
    let mut b = waistband_piece(Expr::mm(l), Expr::mm(belt_h), Expr::mm(y0));
    for x in [
        front,
        front + back,
        front + 2.0 * back,
        2.0 * (front + back),
    ] {
        b.paths
            .push(poly(Role::Notch, &[(x, y0 + 0.1), (x, y0 + 5.1)], false));
    }
    if loops {
        let top = y0 + belt_h;
        for x in [
            0.5 * front,
            front + back / 3.0,
            front + back,
            front + 2.0 * back - back / 3.0,
            2.0 * front + 2.0 * back - 0.5 * front,
        ] {
            b.paths
                .push(poly(Role::Dart, &[(x, top - 0.1), (x, top - 10.0)], false));
        }
    }
    b
}

/// ベルトの下の辺（y = y0、左端 x = 0）に合印を足す。
pub fn belt_notches(b: &mut Piece, y0: f64, xs: &[f64]) {
    for &x in xs {
        b.paths
            .push(poly(Role::Notch, &[(x, y0 + 0.1), (x, y0 + 5.1)], false));
    }
}

/// ベルトを W を n 等分した位置（k·W/n、k = 1..n）の合印つきで作る。左端は左脇（あき）、右端に持ち出し 30 mm。
pub fn even_waistband(w: f64, belt_h: f64, y0: f64, n: usize) -> Piece {
    let mut b = waistband_piece(Expr::mm(w + 30.0), Expr::mm(belt_h), Expr::mm(y0));
    let xs: Vec<f64> = (1..=n).map(|k| k as f64 * w / n as f64).collect();
    belt_notches(&mut b, y0, &xs);
    b
}

/// ベルト通しの布で、出来上がり線の四角に残す幅のいちばん小さい値（mm、仮の決め K-12）。
pub const LOOP_INNER_MIN: f64 = 5.0;

/// ベルト通しの布: 裁ち切りで幅 30 mm × 長さ 本数 ×（ベルト幅 + 25 mm）、三つ折りの点線 2 本と切る位置の合印。
/// 縫い代を足すと裁ち切りの寸法になるよう、出来上がり線は縫い代の分だけ小さく描く。
/// 縫い代が大きくて出来上がり線の幅が `LOOP_INNER_MIN` より狭くなるとき（縫い代 12.5 mm 超）は、
/// 裁ち切りの幅を 2 × 縫い代 + `LOOP_INNER_MIN` に広げる（仮の決め K-12。幅 30 mm のままでは四角がつぶれて描けない）。
pub fn belt_loop_strip(belt_width: f64, seam: f64, x0: f64, y0: f64) -> Piece {
    let one = belt_width + 25.0;
    let l = LOOPS as f64 * one;
    let strip = LOOP_STRIP.max(2.0 * seam + LOOP_INNER_MIN);
    let (w, h) = (strip - 2.0 * seam, l - 2.0 * seam);
    let (xa, ya) = (x0 + seam, y0 + seam);
    let rect = [(xa, ya), (xa + w, ya), (xa + w, ya + h), (xa, ya + h)];
    let mut paths = vec![
        poly(Role::Stitch, &rect, true),
        poly(Role::AllowanceBase, &rect, true),
    ];
    for k in [1.0, 2.0] {
        let x = x0 + k * strip / 3.0;
        paths.push(poly(Role::Dart, &[(x, y0), (x, y0 + l)], false));
    }
    for k in 1..LOOPS {
        let y = y0 + k as f64 * one;
        paths.push(poly(Role::Notch, &[(xa + 0.1, y), (xa + 5.1, y)], false));
    }
    paths.push(poly(
        Role::Grain,
        &[
            (x0 + strip / 2.0, y0 + 20.0),
            (x0 + strip / 2.0, y0 + l - 20.0),
        ],
        false,
    ));
    Piece {
        name: "BeltLoop".into(),
        paths,
        labels: vec![Label {
            at: mk((x0 + strip + 25.0, y0 + 0.5 * l)),
            text_en: "BELT LOOPS".into(),
            text_ja: "ベルト通し（5 本分）".into(),
            height: 4.0,
        }],
        outside: (x0 - 100.0, y0 - 100.0),
    }
}
