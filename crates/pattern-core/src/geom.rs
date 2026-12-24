//! 線を折れ線にする計算（ブラウザ版用）。
//!
//! SolidCraft を使わずに型紙を描くための近似。スプラインは弦長でパラメータを取った自然 3 次スプライン
//! （SolidCraft の通過点スプラインとは同じではないので、曲線の長さはわずかに違う）。裁ち線は縫い代の元線の
//! 閉じた輪郭を外へマイターでずらし、へこんだ角でできる自己交差の小さな輪を取り除く。

use crate::model::{Curve, Path, Piece, Role};

pub type P = (f64, f64);

/// 1 区間あたりの点の数（描画用）。
pub const PER: usize = 24;

/// 通過点 `pts` を通るスプラインを、区間ごとに `per` 点で折れ線にする（最後の点を含む）。
pub fn spline_points(pts: &[P], per: usize) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut t = vec![0.0];
    for i in 1..n {
        let d = (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1);
        t.push(t[i - 1] + if d > 0.0 { d } else { 1e-9 });
    }
    let h: Vec<f64> = (0..n - 1).map(|i| t[i + 1] - t[i]).collect();
    let coef = |a: &[f64]| -> Vec<(f64, f64, f64, f64)> {
        let mut al = vec![0.0; n];
        for i in 1..n - 1 {
            al[i] = 3.0 / h[i] * (a[i + 1] - a[i]) - 3.0 / h[i - 1] * (a[i] - a[i - 1]);
        }
        let (mut l, mut mu, mut z) = (vec![1.0; n], vec![0.0; n], vec![0.0; n]);
        for i in 1..n - 1 {
            l[i] = 2.0 * (t[i + 1] - t[i - 1]) - h[i - 1] * mu[i - 1];
            mu[i] = h[i] / l[i];
            z[i] = (al[i] - h[i - 1] * z[i - 1]) / l[i];
        }
        let mut c = vec![0.0; n];
        let mut out = vec![(0.0, 0.0, 0.0, 0.0); n - 1];
        for j in (0..n - 1).rev() {
            c[j] = z[j] - mu[j] * c[j + 1];
            let b = (a[j + 1] - a[j]) / h[j] - h[j] * (c[j + 1] + 2.0 * c[j]) / 3.0;
            let d = (c[j + 1] - c[j]) / (3.0 * h[j]);
            out[j] = (a[j], b, c[j], d);
        }
        out
    };
    let xs: Vec<f64> = pts.iter().map(|p| p.0).collect();
    let ys: Vec<f64> = pts.iter().map(|p| p.1).collect();
    let (cx, cy) = (coef(&xs), coef(&ys));
    let ev = |c: (f64, f64, f64, f64), s: f64| c.0 + c.1 * s + c.2 * s * s + c.3 * s * s * s;
    let mut out = Vec::with_capacity((n - 1) * per + 1);
    for j in 0..n - 1 {
        for k in 0..per {
            let s = h[j] * k as f64 / per as f64;
            out.push((ev(cx[j], s), ev(cy[j], s)));
        }
    }
    out.push(pts[n - 1]);
    out
}

/// 線の制御点（数値）。
pub fn control_points(path: &Path) -> Vec<P> {
    let pts = match &path.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    };
    pts.iter().map(|p| (p.x.value, p.y.value)).collect()
}

/// 線を折れ線にする。閉じた折れ線は最初の点を最後に繰り返す。
pub fn sample(path: &Path, per: usize) -> Vec<P> {
    let pts = control_points(path);
    match &path.curve {
        Curve::Spline { .. } => spline_points(&pts, per),
        Curve::Polyline { closed: true, .. } => {
            let mut v = pts.clone();
            if let Some(&f) = pts.first() {
                v.push(f);
            }
            v
        }
        Curve::Polyline { .. } => pts,
    }
}

/// 折れ線の長さ。
pub fn length(pts: &[P]) -> f64 {
    pts.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

/// 役割 `role` の線をつないだ閉じた輪郭（最後の点は最初と同じにしない）。
pub fn contour(piece: &Piece, role: Role, per: usize) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for p in piece.paths.iter().filter(|p| p.role == role) {
        for q in sample(p, per) {
            if out
                .last()
                .is_none_or(|l| (l.0 - q.0).hypot(l.1 - q.1) > 1e-6)
            {
                out.push(q);
            }
        }
    }
    if out.len() > 1 {
        let (a, z) = (out[0], out[out.len() - 1]);
        if (a.0 - z.0).hypot(a.1 - z.1) < 1e-6 {
            out.pop();
        }
    }
    out
}

/// 符号つき面積（反時計回りが正）。
pub fn signed_area(pts: &[P]) -> f64 {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0
}

fn seg_cross(a: P, b: P, c: P, d: P) -> Option<P> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / den;
    let u = ((c.0 - a.0) * r.1 - (c.1 - a.1) * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((a.0 + t * r.0, a.1 + t * r.1))
}

/// 閉じた折れ線の自己交差を、短い側の輪を切り落として取り除く。
pub fn remove_loops(mut pts: Vec<P>) -> Vec<P> {
    'outer: loop {
        let n = pts.len();
        if n < 4 {
            return pts;
        }
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let (c, d) = (pts[j], pts[(j + 1) % n]);
                if let Some(x) = seg_cross(a, b, c, d) {
                    let inner = j - i; // i+1..=j の点の数
                    if inner <= n - inner {
                        pts.splice(i + 1..=j, [x]);
                    } else {
                        let mut v: Vec<P> = pts[i + 1..=j].to_vec();
                        v.push(x);
                        pts = v;
                    }
                    continue 'outer;
                }
            }
        }
        return pts;
    }
}

/// 閉じた輪郭を外へ `s` mm ずらす（角はマイター、長さは 4s まで）。結果は反時計回り。
pub fn offset(poly: &[P], s: f64) -> Vec<P> {
    let mut pts = poly.to_vec();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    if n < 3 {
        return pts;
    }
    let nrm = |a: P, b: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy);
        let l = if l > 0.0 { l } else { 1.0 };
        (dy / l, -dx / l)
    };
    let out: Vec<P> = (0..n)
        .map(|i| {
            let (p0, p1, p2) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (n1, n2) = (nrm(p0, p1), nrm(p1, p2));
            let (mut mx, mut my) = (n1.0 + n2.0, n1.1 + n2.1);
            let ml = mx.hypot(my);
            if ml < 1e-9 {
                (mx, my) = n1;
            } else {
                (mx, my) = (mx / ml, my / ml);
            }
            let cos = mx * n1.0 + my * n1.1;
            let k = (s / cos.max(1e-9)).min(4.0 * s);
            (p1.0 + mx * k, p1.1 + my * k)
        })
        .collect();
    remove_loops(out)
}

/// 線の要素: スプラインは 1 本、折れ線は辺ごと。`(パスの番号（その役割の中で）, 区間の番号, 点列)`。
pub fn elements(piece: &Piece, role: Role, per: usize) -> Vec<(usize, usize, Vec<P>)> {
    let mut out = Vec::new();
    for (ci, p) in piece.paths.iter().filter(|p| p.role == role).enumerate() {
        match &p.curve {
            Curve::Spline { .. } => out.push((ci, 0, sample(p, per))),
            Curve::Polyline { .. } => {
                for (si, w) in sample(p, per).windows(2).enumerate() {
                    out.push((ci, si, w.to_vec()));
                }
            }
        }
    }
    out
}

/// `contour` と同じ点列と、各辺（点 k → k+1）がどの要素（`elements` の番号）から来たか。
pub fn contour_tagged(piece: &Piece, role: Role, per: usize) -> (Vec<P>, Vec<usize>) {
    let mut out: Vec<P> = Vec::new();
    let mut tags: Vec<usize> = Vec::new();
    let els = elements(piece, role, per);
    for (e, (_, _, pts)) in els.iter().enumerate() {
        for q in pts {
            if out
                .last()
                .is_none_or(|l| (l.0 - q.0).hypot(l.1 - q.1) > 1e-6)
            {
                if let Some(t) = tags.last_mut() {
                    *t = e;
                }
                out.push(*q);
                tags.push(e);
            }
        }
    }
    if out.len() > 1 {
        let (a, z) = (out[0], out[out.len() - 1]);
        if (a.0 - z.0).hypot(a.1 - z.1) < 1e-6 {
            out.pop();
            tags.pop();
            if let Some(t) = tags.last_mut() {
                *t = els.len() - 1;
            }
        }
    }
    (out, tags)
}

/// 閉じた輪郭を辺ごとに `d[i]`（辺 i = 点 i → i+1）だけ外へずらす。d が同じ頂点はマイター（`offset` と同じ）、
/// 違う頂点は 2 本のずらし線の交点、交点が遠すぎるときは段差の 2 点。結果は反時計回り。
pub fn offset_var(poly: &[P], d: &[f64]) -> Vec<P> {
    let n = poly.len();
    if n < 3 || d.len() != n {
        return poly.to_vec();
    }
    let (pts, d): (Vec<P>, Vec<f64>) = if signed_area(poly) < 0.0 {
        let p: Vec<P> = poly.iter().rev().copied().collect();
        let dd = (0..n).map(|i| d[(2 * n - 2 - i) % n]).collect();
        (p, dd)
    } else {
        (poly.to_vec(), d.to_vec())
    };
    let nrm = |a: P, b: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy);
        let l = if l > 0.0 { l } else { 1.0 };
        (dy / l, -dx / l)
    };
    let mut out = Vec::with_capacity(n + 8);
    for i in 0..n {
        let (p0, p1, p2) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (n1, n2) = (nrm(p0, p1), nrm(p1, p2));
        let (d1, d2) = (d[(i + n - 1) % n], d[i]);
        if (d1 - d2).abs() < 1e-9 {
            let (mut mx, mut my) = (n1.0 + n2.0, n1.1 + n2.1);
            let ml = mx.hypot(my);
            if ml < 1e-9 {
                (mx, my) = n1;
            } else {
                (mx, my) = (mx / ml, my / ml);
            }
            let cos = mx * n1.0 + my * n1.1;
            let k = (d1 / cos.max(1e-9)).clamp(-4.0 * d1.abs(), 4.0 * d1.abs());
            out.push((p1.0 + mx * k, p1.1 + my * k));
            continue;
        }
        let det = n1.0 * n2.1 - n1.1 * n2.0;
        let lim = 4.0 * d1.abs().max(d2.abs());
        if det.abs() > 1e-9 {
            let x = ((d1 * n2.1 - d2 * n1.1) / det, (n1.0 * d2 - n2.0 * d1) / det);
            if x.0.hypot(x.1) <= lim {
                out.push((p1.0 + x.0, p1.1 + x.1));
                continue;
            }
        }
        out.push((p1.0 + n1.0 * d1, p1.1 + n1.1 * d1));
        out.push((p1.0 + n2.0 * d2, p1.1 + n2.1 * d2));
    }
    remove_spurs(remove_loops(remove_spurs(out)))
}

/// 重なった点と、来た道を引き返す点（一直線上の折り返し）を取り除く。
fn remove_spurs(mut pts: Vec<P>) -> Vec<P> {
    loop {
        let n = pts.len();
        if n < 4 {
            return pts;
        }
        let bad = (0..n).find(|&i| {
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
            let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
            if lu < 1e-6 || lv < 1e-6 {
                return true;
            }
            let cross = (u.0 * v.1 - u.1 * v.0) / (lu * lv);
            let dot = (u.0 * v.0 + u.1 * v.1) / (lu * lv);
            dot < 0.0 && cross.abs() < 1e-3
        });
        match bad {
            Some(i) => {
                pts.remove(i);
            }
            None => return pts,
        }
    }
}

/// 点から折れ線への最短距離と、その場所での折れ線の向き（単位ベクトル）。
pub fn nearest_on(pts: &[P], q: P) -> (f64, P) {
    let mut best = (f64::MAX, (1.0, 0.0));
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let l2 = vx * vx + vy * vy;
        if l2 < 1e-18 {
            continue;
        }
        let t = (((q.0 - a.0) * vx + (q.1 - a.1) * vy) / l2).clamp(0.0, 1.0);
        let dd = (a.0 + t * vx - q.0).hypot(a.1 + t * vy - q.1);
        if dd < best.0 - 1e-9 {
            let l = l2.sqrt();
            best = (dd, (vx / l, vy / l));
        }
    }
    best
}

/// 自己交差があるか（テスト用）。
pub fn self_intersects(pts: &[P]) -> bool {
    let n = pts.len();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if seg_cross(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n]).is_some() {
                return true;
            }
        }
    }
    false
}

/// パーツの仕上がり線のスプラインのうち、通過点が `fit_points` 個のものの長さ（細かく取る）。
pub fn stitch_spline_lengths(piece: &Piece, fit_points: usize) -> Vec<f64> {
    piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .filter(|p| matches!(&p.curve, Curve::Spline { pts } if pts.len() == fit_points))
        .map(|p| length(&sample(p, 200)))
        .collect()
}

#[cfg(test)]
#[path = "geom_tests.rs"]
mod tests;
