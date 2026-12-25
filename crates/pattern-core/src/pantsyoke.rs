//! パンツの後ろヨーク（ジーンズのような斜めの切り替え、独自定義、数値で作る）。
//!
//! 後ろパンツを、後ろ中心の線の上でウエストから `depth` 下の点と、脇の線の上でウエストの脇の点から縦に
//! `depth / 2` 下の点を結ぶヨーク線で分ける。ダーツの先をヨーク線上に移し（口の幅はそのまま）、
//! 上の部分（ヨーク）は脇側をダーツの先を中心に回してダーツを閉じる。計画 `docs/superpowers/plans/2026-12-24-web-cad-37.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::yoke::{ang, resample, rot};

/// 後ろ中心のヨークの深さの範囲（mm）。
pub const BACK_YOKE_RANGE: (f64, f64) = (60.0, 100.0);
/// ヨーク線より上に残るダーツの長さの下限（mm）。
const DART_MIN: f64 = 35.0;

type Fail = (String, String);

fn fail<T>(r: impl Into<String>) -> Result<T, Fail> {
    Err(("back_yoke".to_string(), r.into()))
}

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

fn spl(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| mk(p)).collect(),
        },
    }
}

fn notch(at: P, dir: P) -> Path {
    poly(
        Role::Notch,
        &[
            (at.0 + 0.1 * dir.0, at.1 + 0.1 * dir.1),
            (at.0 + 5.1 * dir.0, at.1 + 5.1 * dir.1),
        ],
    )
}

/// 後ろパンツ（ダーツ 1 本）を、ヨーク線より下の後ろパンツと後ろヨーク（`lift` だけ上に置く）に分ける。
pub fn back_yoke(piece: &Piece, depth: f64, lift: f64) -> Result<(Piece, Piece), Fail> {
    let st: Vec<&Path> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect();
    let al: Vec<&Path> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::AllowanceBase)
        .collect();
    if st.len() != 6 || al.len() != 8 {
        return fail("後ろパンツの線の数が違います");
    }
    let side = geom::control_points(st[1]);
    let waist = geom::control_points(st[2]);
    let center = geom::control_points(st[3]);
    let darts: Vec<Vec<P>> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Dart)
        .map(geom::control_points)
        .collect();
    let [d] = &darts[..] else {
        return fail("後ろパンツのダーツがありません（ゴム入りウエストとは同時に使えません）");
    };
    if d.len() != 3 {
        return fail("後ろパンツのダーツの形が違います");
    }
    let (ws, ct, cl) = (*side.last().unwrap(), center[0], center[1]);
    let cm = |v: f64| v / 10.0;
    // 後ろ中心の線（斜め）の上で ct から depth の点
    let cb_len = (cl.0 - ct.0).hypot(cl.1 - ct.1);
    if depth > cb_len - 20.0 {
        return fail(format!(
            "後ろヨークの深さは {:.1} cm 以下にしてください",
            cm(cb_len - 20.0)
        ));
    }
    let k = depth / cb_len;
    let pc = (ct.0 + k * (cl.0 - ct.0), ct.1 + k * (cl.1 - ct.1));
    // 脇の線の上で、ウエストの脇の点から縦に depth / 2 下の点
    let ss = geom::spline_points(&side, 64);
    let ys = ws.1 - 0.5 * depth;
    let i = ss
        .windows(2)
        .position(|w| (w[0].1 - ys) * (w[1].1 - ys) <= 0.0)
        .ok_or((
            "back_yoke".to_string(),
            "脇の線上にヨーク線の端が見つかりません".to_string(),
        ))?;
    let (a, b) = (ss[i], ss[i + 1]);
    let t = if (b.1 - a.1).abs() < 1e-12 {
        0.0
    } else {
        (ys - a.1) / (b.1 - a.1)
    };
    let ps = (a.0 + t * (b.0 - a.0), ys);
    let mut lower_side: Vec<P> = side.iter().copied().filter(|q| q.1 < ps.1 - 5.0).collect();
    lower_side.push(ps);
    let mut upper_side = vec![ps];
    upper_side.extend_from_slice(&ss[i + 1..]);
    let yl = |x: f64| pc.1 + (ps.1 - pc.1) * (x - pc.0) / (ps.0 - pc.0);
    // ダーツの先をヨーク線上へ
    let tip = (d[1].0, yl(d[1].0));
    let mouth = 0.5 * (d[0].1 + d[2].1);
    if mouth - tip.1 < DART_MIN {
        return fail(format!(
            "ダーツが {:.1} cm より短くなります。後ろヨークを深くしてください",
            cm(DART_MIN)
        ));
    }
    // 口: la = 脇寄り（+x）、lb = 中心寄り
    let (la, lb) = if d[0].0 > d[2].0 {
        (d[0], d[2])
    } else {
        (d[2], d[0])
    };

    // 下の後ろパンツ: 脇（下の部分）→ ヨーク線 → 後ろ中心（下の部分）
    let mut lower = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let src = if role == Role::Stitch { &st } else { &al };
        let off = if role == Role::Stitch { 0 } else { 1 };
        for p in &src[..=off] {
            lower.push((*p).clone());
        }
        lower.push(spl(role, &lower_side));
        lower.push(poly(role, &[ps, pc]));
        lower.push(poly(role, &[pc, cl]));
        for p in &src[off + 4..] {
            lower.push((*p).clone());
        }
    }
    for p in &piece.paths {
        if matches!(p.role, Role::Grain | Role::Notch) {
            lower.push(p.clone());
        }
    }
    lower.push(notch(tip, (0.0, -1.0)));
    let lower = Piece {
        paths: lower,
        ..piece.clone()
    };

    // ヨーク: ウエスト（脇 → 中心）を口で 2 つに分け、脇側を回してダーツを閉じる
    let wd = geom::spline_points(&waist, 64);
    let mut side_top = vec![ws];
    side_top.extend(
        wd.iter()
            .copied()
            .filter(|q| q.0 < ws.0 - 1e-9 && q.0 > la.0),
    );
    side_top.push(la);
    let mut ctr_top = vec![lb];
    ctr_top.extend(
        wd.iter()
            .copied()
            .filter(|q| q.0 < lb.0 && q.0 > ct.0 + 1e-9),
    );
    ctr_top.push(ct);
    let r = rot(tip, ang(tip, lb) - ang(tip, la));
    let mut top: Vec<P> = side_top.iter().map(|&p| r(p)).collect();
    top.extend(ctr_top.iter().skip(1).copied());
    let up = |p: P| (p.0, p.1 + lift);
    let bottom: Vec<P> = [pc, tip, r(ps)].into_iter().map(up).collect();
    let yside: Vec<P> = resample(&upper_side, 3)
        .into_iter()
        .map(|p| up(r(p)))
        .collect();
    let ytop: Vec<P> = resample(&top, 7).into_iter().map(up).collect();
    let mut paths = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        paths.push(poly(role, &bottom));
        paths.push(spl(role, &yside));
        paths.push(spl(role, &ytop));
        paths.push(poly(role, &[up(ct), up(pc)]));
    }
    let gx = pc.0 + 0.5 * (lb.0 - pc.0);
    paths.push(poly(
        Role::Grain,
        &[up((gx, yl(gx) + 8.0)), up((gx, ct.1 - 8.0))],
    ));
    paths.push(notch(up(tip), (0.0, 1.0)));
    let lx = 0.5 * (pc.0 + lb.0);
    let yoke = Piece {
        name: "BackYoke".into(),
        paths,
        labels: vec![Label {
            at: mk(up((lx + 30.0, 0.5 * (yl(lx) + ct.1)))),
            text_en: "BACK YOKE".into(),
            text_ja: "後ろヨーク".into(),
            height: 6.0,
        }],
        outside: piece.outside,
    };
    Ok((lower, yoke))
}
