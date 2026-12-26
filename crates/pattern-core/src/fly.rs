//! パンツの前あき（ファスナー）の印と、前立て見返し・持ち出し（独自定義、数値で作る）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-29.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// あきの長さの上限・下限（mm）。
pub const FLY_MAX: f64 = 180.0;
/// 下限は子どもの号（100・110）でも付くように 10 cm（子ども用ファスナー 10 cm、仮の決め B-34）。
pub const FLY_MIN: f64 = 100.0;
/// 前立てのステッチの前中心からの距離（mm）。
pub const FLY_STITCH: f64 = 35.0;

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

fn spl(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| mk(p)).collect(),
        },
    }
}

/// 前中心の折れ線（上 → 下）の上端から弧長 s の点。
fn along(cf: &[P], s: f64) -> P {
    let mut acc = 0.0;
    for w in cf.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if acc + l >= s {
            let t = (s - acc) / l;
            return (
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            );
        }
        acc += l;
    }
    *cf.last().unwrap()
}

/// 前中心の x（高さ y で）。
fn cf_x(cf: &[P], y: f64) -> f64 {
    for w in cf.windows(2) {
        let (hi, lo) = (w[0].1.max(w[1].1), w[0].1.min(w[1].1));
        if y <= hi + 1e-9 && y >= lo - 1e-9 {
            if (w[1].1 - w[0].1).abs() < 1e-12 {
                return w[0].0;
            }
            return w[0].0 + (y - w[0].1) * (w[1].0 - w[0].0) / (w[1].1 - w[0].1);
        }
    }
    cf.last().unwrap().0
}

/// 前中心の線を `d` だけ内側（+x）へずらした、高さ y0（上）〜 y1（下）の折れ線（前中心の折れ点を含む）。
fn inner(cf: &[P], d: f64, y0: f64, y1: f64) -> Vec<P> {
    let mut v = vec![(cf_x(cf, y0) + d, y0)];
    for q in cf {
        if q.1 < y0 - 1e-6 && q.1 > y1 + 1e-6 {
            v.push((q.0 + d, q.1));
        }
    }
    v.push((cf_x(cf, y1) + d, y1));
    v
}

/// 前パンツに前あきの印を足し、前立て見返しと持ち出しを返す（置き場所は呼ぶ側で決める）。
pub fn front_fly(front: &mut Piece) -> Result<(Piece, Piece), (String, String)> {
    let bad = |r: &str| ("front_fly".to_string(), r.to_string());
    // 前中心: 出来上がり線の、3 点の折れ線
    let cf = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch && matches!(p.curve, Curve::Polyline { .. }))
        .map(geom::control_points)
        .find(|v| v.len() == 3)
        .ok_or_else(|| bad("前中心の線が見つかりません"))?;
    let ct = cf[0];
    // ウエスト線: 最後の点が前中心の上端の曲線
    let waist = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch && matches!(p.curve, Curve::Spline { .. }))
        .map(geom::control_points)
        .find(|v| {
            let l = v[v.len() - 1];
            (l.0 - ct.0).abs() < 1e-6 && (l.1 - ct.1).abs() < 1e-6
        })
        .ok_or_else(|| bad("ウエストの線が見つかりません"))?;
    let ws = waist[0];
    let top_y = |x: f64| ct.1 + (ws.1 - ct.1) * (x - ct.0) / (ws.0 - ct.0);
    let total = geom::length(&cf);
    let f = FLY_MAX.min(total - 20.0);
    if f < FLY_MIN {
        return Err(bad("股上が浅いので前あきを作れません"));
    }
    let stop = along(&cf, f);
    // あき止まりの合印
    front.paths.push(poly(
        Role::Notch,
        &[(stop.0 + 0.1, stop.1), (stop.0 + 5.1, stop.1)],
        false,
    ));
    // ステッチの目安: 前中心と平行に 35 mm 内側、あき止まりの 30 mm 上から丸くあき止まりへ
    let x0 = ct.0 + FLY_STITCH;
    let mut st = inner(&cf, FLY_STITCH, top_y(x0), stop.1 + 30.0);
    st[0].1 = top_y(st[0].0);
    st.push((cf_x(&cf, stop.1 + 8.0) + 24.0, stop.1 + 8.0));
    st.push(stop);
    front.paths.push(poly(Role::Dart, &st, false));

    // 前立て見返し: 幅 50、長さ F + 20、下は丸く前中心へ
    let b = along(&cf, f + 20.0);
    let tr = (cf_x(&cf, top_y(ct.0 + 50.0)) + 50.0, 0.0);
    let tr = (tr.0, top_y(tr.0));
    let right = inner(&cf, 50.0, tr.1, b.1 + 25.0);
    let curve = [
        *right.last().unwrap(),
        (cf_x(&cf, b.1 + 6.0) + 30.0, b.1 + 6.0),
        b,
    ];
    let mut cfl: Vec<P> = vec![b];
    for q in cf.iter().rev() {
        if q.1 > b.1 + 1e-6 && q.1 < ct.1 - 1e-6 {
            cfl.push(*q);
        }
    }
    cfl.push(ct);
    let mut paths = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        paths.push(poly(role, &[ct, right[0]], false));
        paths.push(poly(role, &right, false));
        paths.push(spl(role, &curve));
        paths.push(poly(role, &cfl, false));
    }
    let gx = cf_x(&cf, 0.5 * (ct.1 + b.1)) + 25.0;
    paths.push(poly(
        Role::Grain,
        &[(gx, b.1 + 40.0), (gx, ct.1 - 20.0)],
        false,
    ));
    let facing = Piece {
        name: "FlyFacing".into(),
        paths,
        labels: vec![Label {
            at: mk((gx + 10.0, 0.5 * (ct.1 + b.1))),
            text_en: "FLY FACING".into(),
            text_ja: "前立て見返し".into(),
            height: 4.0,
        }],
        outside: front.outside,
    };
    // 持ち出し: 幅 80（中央で二つ折り）× 長さ F + 30
    let (w, h) = (80.0, f + 30.0);
    let (sx, sy) = (0.0, ct.1 - h);
    let rect = [(sx, sy), (sx + w, sy), (sx + w, sy + h), (sx, sy + h)];
    let shield = Piece {
        name: "FlyShield".into(),
        paths: vec![
            poly(Role::Stitch, &rect, true),
            poly(Role::AllowanceBase, &rect, true),
            poly(Role::Dart, &[(sx + 40.0, sy), (sx + 40.0, sy + h)], false),
            poly(
                Role::Grain,
                &[(sx + 20.0, sy + 20.0), (sx + 20.0, sy + h - 20.0)],
                false,
            ),
        ],
        labels: vec![Label {
            at: mk((sx + 60.0, sy + 0.5 * h)),
            text_en: "FLY SHIELD".into(),
            text_ja: "持ち出し".into(),
            height: 4.0,
        }],
        outside: front.outside,
    };
    Ok((facing, shield))
}
