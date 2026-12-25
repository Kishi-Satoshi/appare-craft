//! スカートのヨーク（腰まわりの切り替え）の製図（独自定義、数値で作る）。
//!
//! 前・後ろスカート 1 枚を、ヨーク線（中心のウエストから `depth` 下と、脇のウエスト端から縦に `depth` 下の脇の線上の点を
//! 結ぶ直線）で上下に分ける。ダーツの先をヨーク線上に移し（口の幅はそのまま）、上の部分はダーツの先を中心に回して
//! ダーツを閉じる。計画 `docs/superpowers/plans/2026-12-24-web-cad-19.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// ヨークの深さの下限（mm）。上限は腰丈 − 30。
pub const YOKE_MIN: f64 = 60.0;
/// ダーツの長さの下限（mm）。
const DART_MIN: f64 = 40.0;
/// ヨーク線と腰の線の間の下限（mm）。
const HIP_GAP: f64 = 20.0;

type Fail = (String, String);

fn fail<T>(r: String) -> Result<T, Fail> {
    Err(("yoke_depth".to_string(), r))
}

fn pts_of(p: &Path) -> Vec<P> {
    geom::control_points(p)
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

/// 折れ線を弧長で等分した n 点。
pub(crate) fn resample(pts: &[P], n: usize) -> Vec<P> {
    let total = geom::length(pts);
    let mut out = vec![pts[0]];
    let mut acc = 0.0;
    let mut k = 1;
    for w in pts.windows(2) {
        let l = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        while k < n - 1 && acc + l >= total * k as f64 / (n - 1) as f64 {
            let t = (total * k as f64 / (n - 1) as f64 - acc) / l;
            out.push((
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            ));
            k += 1;
        }
        acc += l;
    }
    out.push(*pts.last().unwrap());
    out
}

pub(crate) fn rot(c: P, a: f64) -> impl Fn(P) -> P {
    let (s, co) = a.sin_cos();
    move |p: P| {
        let (dx, dy) = (p.0 - c.0, p.1 - c.1);
        (c.0 + co * dx - s * dy, c.1 + s * dx + co * dy)
    }
}

pub(crate) fn ang(c: P, p: P) -> f64 {
    (p.1 - c.1).atan2(p.0 - c.0)
}

/// 前（または後ろ）スカート 1 枚を、ヨーク線より下のスカートとヨークに分ける。ヨークは `lift` だけ上に置く。
/// `names` はヨークの (スケッチ名, 英語, 日本語)。
pub fn split_yoke(
    piece: &Piece,
    depth: f64,
    lift: f64,
    names: (&str, &str, &str),
) -> Result<(Piece, Piece), Fail> {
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
    let n = st.len();
    if n < 4 || al.len() != n {
        return fail("スカートの線の数が違います".into());
    }
    let side = pts_of(st[n - 3]);
    let waist = pts_of(st[n - 2]);
    let center = pts_of(st[n - 1]);
    let al_center = pts_of(al[n - 1]);
    let (h, s, c) = (side[0], *side.last().unwrap(), center[0]);
    let mut darts: Vec<Vec<P>> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Dart)
        .map(pts_of)
        .collect();
    if darts.len() != 2 || darts.iter().any(|d| d.len() != 3) {
        return fail("スカートのダーツの数が違います".into());
    }
    // 脇側（x が大きい）を 1、中心側を 2
    darts.sort_by(|a, b| b[1].0.total_cmp(&a[1].0));
    let cm = |v: f64| v / 10.0;
    for (what, y) in [("中心", c.1), ("脇", s.1)] {
        if y - depth - h.1 < HIP_GAP - 1e-6 {
            return fail(format!(
                "ヨーク線が{what}で腰の線に近すぎます。ヨークの深さを {:.1} cm 以下にしてください",
                cm(y - h.1 - HIP_GAP)
            ));
        }
    }
    // 脇の線上の S'
    let ss = geom::spline_points(&side, 64);
    let ys = s.1 - depth;
    let i = ss
        .windows(2)
        .position(|w| (w[0].1 - ys) * (w[1].1 - ys) <= 0.0)
        .ok_or((
            "yoke_depth".to_string(),
            "脇の線上にヨーク線の端が見つかりません".to_string(),
        ))?;
    let (a, b) = (ss[i], ss[i + 1]);
    let t = if (b.1 - a.1).abs() < 1e-12 {
        0.0
    } else {
        (ys - a.1) / (b.1 - a.1)
    };
    let sp = (a.0 + t * (b.0 - a.0), ys);
    let mut lower_side: Vec<P> = ss[..=i].to_vec();
    lower_side.push(sp);
    let mut upper_side = vec![sp];
    upper_side.extend_from_slice(&ss[i + 1..]);
    let cp = (c.0, c.1 - depth);
    let yl = |x: f64| cp.1 + (sp.1 - cp.1) * (x - cp.0) / (sp.0 - cp.0);
    // ダーツの先をヨーク線上へ
    let mut tips = Vec::new();
    for d in &darts {
        let px = d[1].0;
        let mouth = 0.5 * (d[0].1 + d[2].1);
        let tip = (px, yl(px));
        if mouth - tip.1 < DART_MIN {
            return fail(format!(
                "ダーツが {:.1} cm より短くなります。ヨークを深くしてください",
                cm(DART_MIN)
            ));
        }
        tips.push(tip);
    }
    let (t1, t2) = (tips[0], tips[1]);
    // 口: a = 脇寄り（+x）、b = 中心寄り
    let leg = |d: &Vec<P>| {
        if d[0].0 > d[2].0 {
            (d[0], d[2])
        } else {
            (d[2], d[0])
        }
    };
    let ((a1, b1), (a2, b2)) = (leg(&darts[0]), leg(&darts[1]));

    // 下のスカート
    let mut lower = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let src = if role == Role::Stitch { &st } else { &al };
        for p in &src[..n - 3] {
            lower.push((*p).clone());
        }
        lower.push(spl(role, &resample(&lower_side, 3)));
        lower.push(poly(role, &[sp, cp]));
        let hem = if role == Role::Stitch {
            center[1]
        } else {
            al_center[1]
        };
        lower.push(poly(role, &[cp, hem]));
    }
    let top_lim = cp.1.min(sp.1) - 30.0;
    for p in &piece.paths {
        match p.role {
            Role::Grain => {
                let mut v = pts_of(p);
                let top = v.iter().map(|q| q.1).fold(f64::MIN, f64::max).min(top_lim);
                let bot = v
                    .iter()
                    .map(|q| q.1)
                    .fold(f64::MAX, f64::min)
                    .min(top - 30.0);
                v = vec![(v[0].0, bot), (v[0].0, top)];
                lower.push(poly(Role::Grain, &v));
            }
            Role::Notch => lower.push(p.clone()),
            _ => {}
        }
    }
    let labels = piece
        .labels
        .iter()
        .map(|l| Label {
            at: mk((l.at.x.value, h.1 - 60.0)),
            ..l.clone()
        })
        .collect();
    let lower = Piece {
        paths: lower,
        labels,
        ..piece.clone()
    };

    // ヨーク: 区画ごとのウエスト線（脇 → 中心）を取り、ダーツを閉じる
    let wd = geom::spline_points(&waist, 64);
    let seg = |hi: f64, lo: f64| -> Vec<P> {
        wd.iter()
            .copied()
            .filter(|q| q.0 < hi && q.0 > lo)
            .collect()
    };
    let mut side_top = vec![s];
    side_top.extend(seg(s.0 - 1e-9, a1.0));
    side_top.push(a1);
    let mut mid_top = vec![b1];
    mid_top.extend(seg(b1.0, a2.0));
    mid_top.push(a2);
    let mut ctr_top = vec![b2];
    ctr_top.extend(seg(b2.0, c.0 + 1e-9));
    ctr_top.push(c);
    // 中央の区画を中心寄りのダーツの先 T2 で、脇側の区画をさらに回った T1' で回す（反時計回り）
    let th2 = ang(t2, b2) - ang(t2, a2);
    let th1 = ang(t1, b1) - ang(t1, a1);
    let r2 = rot(t2, th2);
    let t1r = r2(t1);
    let r1 = rot(t1r, th1);
    let rs = |p: P| r1(r2(p));
    let mut top: Vec<P> = side_top.iter().map(|&p| rs(p)).collect();
    top.extend(mid_top.iter().skip(1).map(|&p| r2(p)));
    top.extend(ctr_top.iter().skip(1).copied());
    let up = |p: P| (p.0, p.1 + lift);
    let bottom: Vec<P> = [cp, t2, t1r, rs(sp)].into_iter().map(up).collect();
    let yside: Vec<P> = resample(&upper_side, 3)
        .into_iter()
        .map(|p| up(rs(p)))
        .collect();
    let ytop: Vec<P> = resample(&top, 7).into_iter().map(up).collect();
    let mut paths = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        paths.push(spl(role, &bottom));
        paths.push(spl(role, &yside));
        paths.push(spl(role, &ytop));
        paths.push(poly(role, &[up(c), up(cp)]));
    }
    let gx = c.0 + 0.5 * (b2.0 - c.0);
    paths.push(poly(
        Role::Grain,
        &[up((gx, yl(gx) + 10.0)), up((gx, c.1 - 10.0))],
    ));
    let lx = 0.5 * (c.0 + b1.0);
    let yoke = Piece {
        name: names.0.into(),
        paths,
        labels: vec![Label {
            at: mk(up((lx, 0.5 * (yl(lx) + c.1)))),
            text_en: names.1.into(),
            text_ja: names.2.into(),
            height: 6.0,
        }],
        outside: piece.outside,
    };
    Ok((lower, yoke))
}

#[cfg(test)]
#[path = "yoke_tests.rs"]
mod tests;
