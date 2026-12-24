//! フラットカラー（丸衿、独自定義、ブラウザ版用）。
//!
//! 後ろ身頃の衿ぐりはそのまま置き、前身頃の衿ぐりを肩線で裏返して首の横の点を合わせ、肩先で前後の肩線が
//! `OVERLAP` だけ重なるように首の横の点の回りに回して並べる。付け線は前中心 → 後ろ中心 → 前中心の 1 本の
//! スプライン（左右対称、9 点）。外側の線は付け線を衿幅だけ外へずらし、前中心の角は本当の円弧で丸める。y は上向き。

use crate::bodice::{BodiceMeasurements, armhole_points, neck_points};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 肩先での前後の肩線の重なり（mm）。重ねるほど衿が首側に少し立つ。
pub const OVERLAP: f64 = 15.0;
/// 衿幅の範囲（mm）。
pub const WIDTH_RANGE: (f64, f64) = (40.0, 100.0);
/// 衿幅の既定（mm）。
pub const DEFAULT_WIDTH: f64 = 60.0;

fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}
fn val(e: &(Expr, Expr)) -> P {
    (e.0.value, e.1.value)
}
fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    (dx / l, dy / l)
}
fn rot(p: P, a: f64) -> P {
    let (c, s) = (a.cos(), a.sin());
    (c * p.0 - s * p.1, s * p.0 + c * p.1)
}

/// 衿の付け線の右半分の通過点（後ろ中心 → 後ろの通過点 → 首の横 → 前の通過点 → 前中心）と、前中心での
/// 身頃の中心線の向き（下向き、並べたあと）。後ろ身頃の座標（後ろ中心が x = 0）。
pub fn neckline_half(m: &BodiceMeasurements) -> ([P; 5], P) {
    let b = neck_points(m, false);
    let f = neck_points(m, true);
    let (b0, b1, bs) = (val(&b[0]), val(&b[1]), val(&b[2]));
    let (f0, f1, fs) = (val(&f[0]), val(&f[1]), val(&f[2]));
    let bsp = val(&armhole_points(m, false)[0]);
    let fsp = val(&armhole_points(m, true)[0]);
    // 前: 首の横を原点に、肩線で裏返す
    let u = unit(fs, fsp);
    let nrm = (-u.1, u.0);
    let refl = |p: P| {
        let q = (p.0 - fs.0, p.1 - fs.1);
        let d = q.0 * nrm.0 + q.1 * nrm.1;
        (q.0 - 2.0 * d * nrm.0, q.1 - 2.0 * d * nrm.1)
    };
    // 前の肩線の向きを後ろの肩線の向きに合わせ、重なりの分だけ時計回り（y 上向き）に回す
    let ub = unit(bs, bsp);
    let lf = (fsp.0 - fs.0).hypot(fsp.1 - fs.1);
    let a = ub.1.atan2(ub.0) - u.1.atan2(u.0) - (OVERLAP / lf).asin();
    let place = |p: P| {
        let r = rot(refl(p), a);
        (r.0 + bs.0, r.1 + bs.1)
    };
    let (g0, g1) = (place(f0), place(f1));
    // 前中心の線（前身頃で下向き (0, −1)）を同じく裏返して回す
    let down = {
        let q = (0.0, -1.0);
        let d = q.0 * nrm.0 + q.1 * nrm.1;
        rot((q.0 - 2.0 * d * nrm.0, q.1 - 2.0 * d * nrm.1), a)
    };
    ([b0, b1, bs, g1, g0], down)
}

/// 衿幅を確かめる。
pub fn validate_flat_collar(width: f64) -> Result<(), (String, String)> {
    if !width.is_finite() || !(WIDTH_RANGE.0..=WIDTH_RANGE.1).contains(&width) {
        return Err((
            "flat_collar_width".into(),
            format!(
                "衿幅は {:.0}〜{:.0} cm にしてください",
                WIDTH_RANGE.0 / 10.0,
                WIDTH_RANGE.1 / 10.0
            ),
        ));
    }
    Ok(())
}

/// 弧長で等間隔に `n` 点取る。
fn resample(pts: &[P], n: usize) -> Vec<P> {
    let total = geom::length(pts);
    let mut out = vec![pts[0]];
    let (mut acc, mut k) = (0.0, 1);
    for i in 1..n - 1 {
        let target = total * i as f64 / (n - 1) as f64;
        while k < pts.len() - 1 {
            let l = (pts[k].0 - pts[k - 1].0).hypot(pts[k].1 - pts[k - 1].1);
            if acc + l >= target {
                break;
            }
            acc += l;
            k += 1;
        }
        let (a, b) = (pts[k - 1], pts[k]);
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-12);
        let t = ((target - acc) / l).clamp(0.0, 1.0);
        out.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// フラットカラーのパーツ（左右つないだ全体）。`dx`・`top` は置き場所（後ろ中心の x と、付け線の後ろ中心の y）。
pub fn flat_collar(
    m: &BodiceMeasurements,
    width: f64,
    dx: f64,
    top: f64,
) -> Result<Piece, (String, String)> {
    validate_flat_collar(width)?;
    let fail = |r: &str| Err(("flat_collar_width".to_string(), r.to_string()));
    let (half, down) = neckline_half(m);
    let mir = |p: P| (-p.0, p.1);
    // 付け線: 左の前中心 → 後ろ中心 → 右の前中心
    let mut inner: Vec<P> = half.iter().rev().map(|&p| mir(p)).collect();
    inner.extend(half.iter().skip(1).copied());
    let si = geom::spline_points(&inner, 40);
    let mid = si.len() / 2; // 後ろ中心
    let right = &si[mid..];
    // 外へ（進む向きの右側）衿幅だけずらす。後ろ中心の端は (0, y − 幅) に固定
    let mut outer: Vec<P> = Vec::new();
    for i in 0..right.len() {
        let (a, b) = (
            right[i.saturating_sub(1)],
            right[(i + 1).min(right.len() - 1)],
        );
        let t = unit(a, b);
        outer.push((right[i].0 + width * t.1, right[i].1 - width * t.0));
    }
    outer[0] = (0.0, right[0].1 - width);
    // 前中心では外側の線の端が前の端の線のほぼ上に来るので、端の向きに少し延ばしてから交わる所を探す
    let n_o = outer.len();
    let te = unit(outer[n_o - 2], outer[n_o - 1]);
    let last = outer[n_o - 1];
    for i in 1..=10 {
        let s = width * 0.2 * i as f64;
        outer.push((last.0 + s * te.0, last.1 + s * te.1));
    }
    // 前の端の線: 付け線の前中心から身頃の中心線の向き
    let cf = half[4];
    let e = down;
    let en = (-e.1, e.0); // 線の法線
    let dist_e = |p: P| (p.0 - cf.0) * en.0 + (p.1 - cf.1) * en.1;
    // 後ろ中心側から見た符号（衿の内側）
    let side = dist_e(outer[0]).signum();
    let r = (width / 2.0).min(30.0);
    // 外側の線が前の端の線を越える所 X
    let Some(kx) = (1..outer.len()).find(|&i| dist_e(outer[i]) * side <= 0.0) else {
        return fail("衿の外側の線が前中心の線に届きません");
    };
    let (pa, pb) = (outer[kx - 1], outer[kx]);
    let (da, db) = (dist_e(pa), dist_e(pb));
    let s = da / (da - db);
    let x = (pa.0 + s * (pb.0 - pa.0), pa.1 + s * (pb.1 - pa.1));
    // X での 2 本の線（外側の線を戻る向き、前の端の線を付け線へ戻る向き）の二等分線上に円の中心
    let back_o = unit(pb, pa);
    let back_e = (-e.0, -e.1);
    let bis = unit((0.0, 0.0), (back_o.0 + back_e.0, back_o.1 + back_e.1));
    let cos_t = (back_o.0 * back_e.0 + back_o.1 * back_e.1).clamp(-1.0, 1.0);
    let half_t = cos_t.acos() / 2.0;
    if half_t < 0.2 {
        return fail("衿の前の角が鋭すぎて丸められません");
    }
    let c = (
        x.0 + bis.0 * r / half_t.sin(),
        x.1 + bis.1 * r / half_t.sin(),
    );
    // 外側の線で円の中心に一番近い点を丸みの始まりに、前の端の線へ下ろした点を終わりに
    let k = (0..kx)
        .min_by(|&i, &j| {
            let di = (outer[i].0 - c.0).hypot(outer[i].1 - c.1);
            let dj = (outer[j].0 - c.0).hypot(outer[j].1 - c.1);
            di.total_cmp(&dj)
        })
        .unwrap_or(0);
    if k < 3 {
        return fail("衿幅が広すぎて前の丸みを作れません");
    }
    let t1 = outer[k];
    let dc = dist_e(c);
    let t2 = (c.0 - dc * en.0, c.1 - dc * en.1);
    // 前の端の線は付け線の前中心から丸みの終わりまで（逆向きなら作れない）
    if (t2.0 - cf.0) * e.0 + (t2.1 - cf.1) * e.1 < 5.0 {
        return fail("衿の前の丸みが大きすぎます。衿幅を変えてください");
    }
    let a1 = (t1.1 - c.1).atan2(t1.0 - c.0);
    let mut a2 = (t2.1 - c.1).atan2(t2.0 - c.0);
    // 短い向きに回る
    while a2 - a1 > std::f64::consts::PI {
        a2 -= 2.0 * std::f64::consts::PI;
    }
    while a2 - a1 < -std::f64::consts::PI {
        a2 += 2.0 * std::f64::consts::PI;
    }
    let r1 = (t1.0 - c.0).hypot(t1.1 - c.1);
    let rr = (t2.0 - c.0).hypot(t2.1 - c.1);
    let arc: Vec<P> = (0..5)
        .map(|i| {
            let a = a1 + (a2 - a1) * i as f64 / 4.0;
            let rad = r1 + (rr - r1) * i as f64 / 4.0;
            (c.0 + rad * a.cos(), c.1 + rad * a.sin())
        })
        .collect();
    let out_half = resample(&outer[..=k], 5); // 後ろ中心 → 丸みの始まり
    // 全体の外側の線: 右の丸みの始まり → 後ろ中心 → 左の丸みの始まり
    let mut out_full: Vec<P> = out_half.iter().rev().copied().collect();
    out_full.extend(out_half.iter().skip(1).map(|&p| mir(p)));
    let mv = |p: P| pt((p.0 + dx, p.1 - inner[4].1 + top));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let spl = |v: &[P]| Curve::Spline {
        pts: v.iter().map(|&p| mv(p)).collect(),
    };
    let poly = |a: P, b: P| Curve::Polyline {
        pts: vec![mv(a), mv(b)],
        closed: false,
    };
    let arc_r: Vec<P> = arc.iter().rev().copied().collect(); // 前の端 → 丸みの始まり
    let arc_l: Vec<P> = arc.iter().map(|&p| mir(p)).collect(); // 丸みの始まり → 前の端
    let outline = |role: Role| {
        vec![
            path(role, spl(&inner)),
            path(role, poly(cf, t2)),
            path(role, spl(&arc_r)),
            path(role, spl(&out_full)),
            path(role, spl(&arc_l)),
            path(role, poly(mir(t2), mir(cf))),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 検査: 輪郭が自己交差しない
    let probe = Piece {
        name: "FlatCollar".into(),
        paths: paths.clone(),
        labels: vec![],
        outside: (0.0, 0.0),
    };
    let ring = geom::contour(&probe, Role::Stitch, geom::PER);
    if geom::self_intersects(&ring) || geom::signed_area(&ring).abs() < 1000.0 {
        return fail("衿の線が交わります。衿幅を変えてください");
    }
    // 地の目: 後ろ中心
    let cb = inner[4];
    paths.push(path(
        Role::Grain,
        poly((0.0, cb.1 - 0.25 * width), (0.0, cb.1 - 0.75 * width)),
    ));
    // 合印: 首の横（肩線の位置）、左右。付け線から外へ 5
    for s in [1.0, -1.0] {
        let p = (s * half[2].0, half[2].1);
        let q = si
            .iter()
            .min_by(|a, b| {
                (a.0 - p.0)
                    .hypot(a.1 - p.1)
                    .total_cmp(&(b.0 - p.0).hypot(b.1 - p.1))
            })
            .copied()
            .unwrap_or(p);
        let nn = unit((0.0, q.1 + 200.0), q); // おおむね首から外へ
        paths.push(path(
            Role::Notch,
            poly(q, (q.0 + 5.0 * nn.0, q.1 + 5.0 * nn.1)),
        ));
    }
    let min_y = out_full
        .iter()
        .chain(arc.iter())
        .map(|p| p.1)
        .fold(f64::MAX, f64::min);
    Ok(Piece {
        name: "FlatCollar".into(),
        paths,
        labels: vec![Label {
            at: mv((0.0, cb.1 - 0.5 * width + 6.0)),
            text_en: "FLAT COLLAR".into(),
            text_ja: "衿（フラットカラー）".into(),
            height: 6.0,
        }],
        outside: (dx, top + 100.0 + 0.0 * min_y),
    })
}

#[cfg(test)]
#[path = "flatcollar_tests.rs"]
mod tests;
