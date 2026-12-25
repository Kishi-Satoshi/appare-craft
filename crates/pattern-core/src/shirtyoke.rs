//! シャツの後ろヨーク（独自定義、数値で作る）。
//!
//! 後ろ身頃（仕上がり線 0 = 後ろ中心、1 = 衿ぐり、2 = 肩、3 = 袖ぐり（4 点のスプライン、肩先 → 脇の上）、
//! 4 = 脇、5 = 裾）を、後ろ中心の衿ぐりから `depth` 下の水平線で上下に分ける。肩線はそのまま。
//! 計画 `docs/superpowers/plans/2026-12-25-web-cad-135.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::yoke::resample;

type Fail = (String, String);

fn fail<T>(r: String) -> Result<T, Fail> {
    Err(("shirt_yoke".to_string(), r))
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

/// ヨークの袖ぐりの通過点の数と、下の袖ぐりの通過点の数（号によらず同じ）。
const UPPER_N: usize = 5;
const LOWER_N: usize = 6;

/// 後ろ身頃の形から、ヨークの深さの範囲（下限, 上限、mm）。
/// 下限 = 後ろ中心の衿ぐり − 肩先の高さ + 20、上限 = 後ろ中心の衿ぐり − 背幅の点の高さ − 15。
pub fn yoke_range(back: &Piece) -> Option<(f64, f64)> {
    let st: Vec<Vec<P>> = back
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .map(geom::control_points)
        .collect();
    let top = st.first()?.last()?.1;
    let arm = st.get(3)?;
    if arm.len() != 4 {
        return None;
    }
    Some((top - arm[0].1 + 20.0, top - arm[1].1 - 15.0))
}

/// 細かく取った袖ぐり（肩先 → 脇の上）を、高さ y の所で上と下に分ける。
fn split_at_y(pts: &[P], y: f64) -> Option<(Vec<P>, Vec<P>)> {
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        if (a.1 - y) * (b.1 - y) <= 0.0 && a.1 != b.1 {
            let t = (y - a.1) / (b.1 - a.1);
            let c = (a.0 + t * (b.0 - a.0), y);
            let mut up = pts[..i].to_vec();
            up.push(c);
            let mut lo = vec![c];
            lo.extend_from_slice(&pts[i..]);
            return Some((up, lo));
        }
    }
    None
}

/// 後ろ身頃を (ヨーク, 下の後ろ身頃) に分ける。ヨークは `lift` だけ上に置く。
pub fn split_shirt_yoke(back: &Piece, depth: f64, lift: f64) -> Result<(Piece, Piece), Fail> {
    let Some((lo_d, hi_d)) = yoke_range(back) else {
        return fail("後ろ身頃の形がヨークを付けられる形ではありません".into());
    };
    if !depth.is_finite() || depth < lo_d || depth > hi_d {
        return fail(format!(
            "ヨークの深さは {}〜{} mm にしてください（肩先より 2 cm 下から、背幅の点の 1.5 cm 上まで）",
            lo_d.ceil(),
            hi_d.floor()
        ));
    }
    let top = back
        .paths
        .iter()
        .find(|p| p.role == Role::Stitch)
        .map(geom::control_points)
        .and_then(|v| v.last().copied())
        .map_or(0.0, |p| p.1);
    let y = top - depth;
    let up = |p: P| (p.0, p.1 + lift);
    let mut yoke_paths = Vec::new();
    let mut low_paths = Vec::new();
    let mut cut = None;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let st: Vec<&Path> = back.paths.iter().filter(|p| p.role == role).collect();
        if st.len() != 6 {
            return fail("後ろ身頃の線の数が違います".into());
        }
        let cb = geom::control_points(st[0]);
        let cbx = cb[0].0;
        let arm = geom::spline_points(&geom::control_points(st[3]), geom::PER);
        let Some((a_up, a_lo)) = split_at_y(&arm, y) else {
            return fail("ヨーク線が袖ぐりと交わりません".into());
        };
        let c = a_lo[0];
        if role == Role::Stitch {
            cut = Some((cbx, c));
        }
        let u: Vec<P> = resample(&a_up, UPPER_N);
        let l: Vec<P> = resample(&a_lo, LOWER_N);
        // ヨーク: 後ろ中心（ヨーク線 → 衿ぐり）、衿ぐり、肩、袖ぐり（肩先 → 切る点）、ヨーク線（切る点 → 後ろ中心）
        yoke_paths.push(poly(role, &[up((cbx, y)), up(*cb.last().unwrap())]));
        for k in [1, 2] {
            let v: Vec<P> = geom::control_points(st[k]).into_iter().map(up).collect();
            yoke_paths.push(if matches!(st[k].curve, Curve::Spline { .. }) {
                spl(role, &v)
            } else {
                poly(role, &v)
            });
        }
        yoke_paths.push(spl(role, &u.iter().map(|&p| up(p)).collect::<Vec<_>>()));
        yoke_paths.push(poly(role, &[up(c), up((cbx, y))]));
        // 下: 後ろ中心（裾 → ヨーク線）、ヨーク線、袖ぐり（切る点 → 脇の上）、脇、裾
        low_paths.push(poly(role, &[cb[0], (cbx, y)]));
        low_paths.push(poly(role, &[(cbx, y), c]));
        low_paths.push(spl(role, &l));
        low_paths.push(st[4].clone());
        low_paths.push(st[5].clone());
    }
    let (cbx, c) = cut.unwrap();
    // 袖ぐりの後ろの上の合印は、ヨーク線の端が合わせる点になるので外す（ヨーク線の近くにあり、号によって
    // 上下どちらに落ちるかが変わるため）。残りの合印は高さで振り分け、ヨーク線の中ほどに 1 本ずつ
    let arm_s = {
        let st: Vec<&Path> = back
            .paths
            .iter()
            .filter(|p| p.role == Role::Stitch)
            .collect();
        geom::spline_points(&geom::control_points(st[3]), geom::PER)
    };
    let on_arm: Vec<usize> = back
        .paths
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.role == Role::Notch
                && geom::control_points(p)
                    .first()
                    .is_some_and(|&q| geom::nearest_on(&arm_s, q).0 < 0.2)
        })
        .map(|(i, _)| i)
        .collect();
    let drop = if on_arm.len() >= 2 {
        on_arm.iter().copied().max_by(|&a, &b| {
            let y = |i: usize| geom::control_points(&back.paths[i])[0].1;
            y(a).total_cmp(&y(b))
        })
    } else {
        None
    };
    for (_, p) in back
        .paths
        .iter()
        .enumerate()
        .filter(|(i, p)| p.role == Role::Notch && Some(*i) != drop)
    {
        let v = geom::control_points(p);
        if v.first().is_some_and(|q| q.1 >= y) {
            yoke_paths.push(poly(
                Role::Notch,
                &v.into_iter().map(up).collect::<Vec<_>>(),
            ));
        } else {
            low_paths.push(p.clone());
        }
    }
    let mx = cbx + (c.0 - cbx) / 2.0;
    yoke_paths.push(poly(Role::Notch, &[up((mx, y + 0.1)), up((mx, y + 5.1))]));
    low_paths.push(poly(Role::Notch, &[(mx, y - 0.1), (mx, y - 5.1)]));
    // ダーツ・地の目は下（ヨーク線より下にある）。ヨークの地の目は縦（実物はヨーク線に平行・輪裁ちが多い。仮の決め）
    for p in back
        .paths
        .iter()
        .filter(|p| !matches!(p.role, Role::Stitch | Role::AllowanceBase | Role::Notch))
    {
        low_paths.push(p.clone());
    }
    let gx = cbx + (c.0 - cbx) * 0.3;
    yoke_paths.push(poly(
        Role::Grain,
        &[up((gx, y + 8.0)), up((gx, y + (depth * 0.55).max(16.0)))],
    ));
    let yoke = Piece {
        name: "ShirtYoke".into(),
        paths: yoke_paths,
        labels: vec![Label {
            at: mk(up((cbx + (c.0 - cbx) * 0.4, y + depth * 0.3))),
            text_en: "YOKE".into(),
            text_ja: "ヨーク".into(),
            height: 5.0,
        }],
        outside: (back.outside.0, back.outside.1 + lift),
    };
    let low = Piece {
        name: back.name.clone(),
        paths: low_paths,
        labels: back.labels.clone(),
        outside: back.outside,
    };
    Ok((yoke, low))
}

/// 後ろのひだ分（片側、mm）の範囲。
pub const PLEAT_RANGE: (f64, f64) = (10.0, 40.0);

/// 下の後ろ身頃（`split_shirt_yoke` の下）の後ろ中心を、ヨーク線から裾まで外へ `p` 出す（インバーテッドプリーツ:
/// 出した端どうしを後ろ中心で縫い、元の後ろ中心で折って左右から突き合わせる）。ヨーク線の元の後ろ中心に合印。
pub fn add_back_pleat(low: &mut Piece, p: f64) -> Result<(), Fail> {
    add_back_pleat_fold(low, p, false)
}

/// 輪のパーツの印（ラベルの英字の末尾）。
pub const FOLD_TAG: &str = " (FOLD)";

/// パーツを後ろ中心（仕上がり線 0）で輪にする印をラベルに付ける。
pub fn mark_fold(p: &mut Piece) {
    if let Some(l) = p.labels.first_mut() {
        l.text_en.push_str(FOLD_TAG);
        l.text_ja.push_str("（わ）");
    }
}

/// `add_back_pleat` の、輪（`fold`）のときはボックスプリーツの合印（ヨーク線の元の後ろ中心 = 中の折り山、
/// そこから p/2 外 = 外の折り山）にする版。
pub fn add_back_pleat_fold(low: &mut Piece, p: f64, fold: bool) -> Result<(), Fail> {
    if !p.is_finite() || p < PLEAT_RANGE.0 || p > PLEAT_RANGE.1 {
        return Err((
            "back_pleat".into(),
            format!(
                "後ろのひだ分は 0 か {}〜{} cm にしてください",
                PLEAT_RANGE.0 / 10.0,
                PLEAT_RANGE.1 / 10.0
            ),
        ));
    }
    let mut fold_pt = None;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let idx: Vec<usize> = low
            .paths
            .iter()
            .enumerate()
            .filter(|(_, q)| q.role == role)
            .map(|(i, _)| i)
            .collect();
        if idx.len() != 5 {
            return Err(("back_pleat".into(), "後ろ身頃の線の数が違います".into()));
        }
        let cb = geom::control_points(&low.paths[idx[0]]);
        let cbx = cb[0].0;
        let shift = |q: P| {
            if (q.0 - cbx).abs() < 1e-6 {
                (q.0 - p, q.1)
            } else {
                q
            }
        };
        if role == Role::Stitch {
            fold_pt = Some((cbx, cb.last().unwrap().1));
        }
        for &k in &[idx[0], idx[1], idx[4]] {
            let v: Vec<P> = geom::control_points(&low.paths[k])
                .into_iter()
                .map(shift)
                .collect();
            low.paths[k] = poly(role, &v);
        }
    }
    let (x, y) = fold_pt.unwrap();
    low.paths
        .push(poly(Role::Notch, &[(x, y - 0.1), (x, y - 5.1)]));
    if fold {
        let x2 = x - p / 2.0;
        low.paths
            .push(poly(Role::Notch, &[(x2, y - 0.1), (x2, y - 5.1)]));
    }
    low.outside.0 -= p;
    Ok(())
}

#[cfg(test)]
#[path = "shirtyoke_tests.rs"]
mod tests;

/// 前ヨーク分（肩線から前身頃の内側へ、mm）の範囲。
pub const FRONT_YOKE_RANGE: (f64, f64) = (15.0, 40.0);

fn ffail<T>(r: &str) -> Result<T, Fail> {
    Err(("front_yoke".to_string(), r.to_string()))
}

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

/// 直線: 原点 `o`、向き `u`（単位）、身頃の内側への法線 `n`（単位）。
#[derive(Clone, Copy, Debug)]
pub struct CutLine {
    pub o: P,
    pub u: P,
    pub n: P,
}

impl CutLine {
    fn t(&self, p: P) -> f64 {
        dot(sub(p, self.o), self.n)
    }
}

fn samples(p: &Path) -> Vec<P> {
    let cp = geom::control_points(p);
    match p.curve {
        Curve::Spline { .. } => geom::spline_points(&cp, geom::PER),
        _ => cp,
    }
}

/// 切った部分を、もとの線と同じ種類・同じ点の数で引き直す（折れ線は頂点 + 交点のまま）。
fn refit(orig: &Path, pts: &[P], precise: bool) -> Path {
    let n = geom::control_points(orig).len();
    match orig.curve {
        Curve::Spline { .. } if precise => spl(orig.role, &fit_spline(pts, n)),
        Curve::Spline { .. } => spl(orig.role, &resample(pts, n)),
        _ => poly(orig.role, pts),
    }
}

/// 点から折れ線上のいちばん近い点。
fn nearest_pt(pts: &[P], q: P) -> P {
    let mut best = (f64::MAX, pts[0]);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let l2 = vx * vx + vy * vy;
        if l2 < 1e-18 {
            continue;
        }
        let t = (((q.0 - a.0) * vx + (q.1 - a.1) * vy) / l2).clamp(0.0, 1.0);
        let c = (a.0 + t * vx, a.1 + t * vy);
        let dd = (c.0 - q.0).hypot(c.1 - q.1);
        if dd < best.0 {
            best = (dd, c);
        }
    }
    best.1
}

/// 折れ線 `target` に、両端を固定した n 点のスプラインを当てはめる（内側の点を最小二乗で動かす、
/// 初めは弧長で等分した点）。
#[allow(clippy::needless_range_loop)]
pub fn fit_spline(target: &[P], n: usize) -> Vec<P> {
    let mut c = resample(target, n);
    if n < 3 {
        return c;
    }
    let resid = |c: &[P]| -> Vec<f64> {
        let mut r = Vec::new();
        for q in geom::spline_points(c, 8) {
            let t = nearest_pt(target, q);
            r.push(q.0 - t.0);
            r.push(q.1 - t.1);
        }
        // 弧長も合わせる
        r.push((geom::length(&geom::spline_points(c, 8)) - geom::length(target)) * 0.5);
        r
    };
    let m = 2 * (n - 2);
    for _ in 0..15 {
        let r0 = resid(&c);
        let h = 1e-4;
        let mut jac: Vec<Vec<f64>> = Vec::with_capacity(m);
        for k in 0..m {
            let mut cc = c.clone();
            let (i, xy) = (1 + k / 2, k % 2);
            if xy == 0 {
                cc[i].0 += h;
            } else {
                cc[i].1 += h;
            }
            let r1 = resid(&cc);
            jac.push(r1.iter().zip(&r0).map(|(a, b)| (a - b) / h).collect());
        }
        // 正規方程式 (JᵀJ + λI) δ = −Jᵀr
        let mut a = vec![vec![0.0; m]; m];
        let mut g = vec![0.0; m];
        for i in 0..m {
            for j in 0..m {
                a[i][j] = jac[i].iter().zip(&jac[j]).map(|(x, y)| x * y).sum();
            }
            a[i][i] += 1e-6;
            g[i] = -jac[i].iter().zip(&r0).map(|(x, y)| x * y).sum::<f64>();
        }
        // ガウスの消去法
        for col in 0..m {
            let piv = (col..m)
                .max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))
                .unwrap();
            a.swap(col, piv);
            g.swap(col, piv);
            if a[col][col].abs() < 1e-12 {
                return c;
            }
            for row in col + 1..m {
                let f = a[row][col] / a[col][col];
                for k in col..m {
                    a[row][k] -= f * a[col][k];
                }
                g[row] -= f * g[col];
            }
        }
        let mut dlt = vec![0.0; m];
        for i in (0..m).rev() {
            let s: f64 = (i + 1..m).map(|k| a[i][k] * dlt[k]).sum();
            dlt[i] = (g[i] - s) / a[i][i];
        }
        let e0: f64 = r0.iter().map(|x| x * x).sum();
        let mut step = 1.0;
        let mut moved = false;
        for _ in 0..12 {
            let mut cc = c.clone();
            for k in 0..m {
                let i = 1 + k / 2;
                if k % 2 == 0 {
                    cc[i].0 += step * dlt[k];
                } else {
                    cc[i].1 += step * dlt[k];
                }
            }
            let e1: f64 = resid(&cc).iter().map(|x| x * x).sum();
            if e1 < e0 {
                c = cc;
                moved = e1 < e0 * 0.999;
                break;
            }
            step *= 0.5;
        }
        if !moved {
            break;
        }
    }
    c
}

/// 閉じた線の並び `paths`（1 つの役割、順番どおり）を、直線から内側へ `d` の平行線で切る。
/// 残す側は t ≥ d。横切りがなければ `None`、ちょうど 2 か所（出る・入る）なら
/// (残す線, 出る点, 入る点, 帯の折れ線 = 出る点 → … → 入る点) を返す。
#[allow(clippy::type_complexity)]
pub fn clip_by_line(
    paths: &[Path],
    l: &CutLine,
    d: f64,
    precise: bool,
) -> Result<Option<(Vec<Path>, P, P, Vec<P>)>, Fail> {
    let s: Vec<Vec<P>> = paths.iter().map(samples).collect();
    let inside = |p: P| l.t(p) >= d;
    // 交点を探す: (線の番号, 区間の番号, 交点)
    let mut cross: Vec<(usize, usize, P, bool)> = Vec::new();
    for (i, v) in s.iter().enumerate() {
        for k in 1..v.len() {
            let (a, b) = (v[k - 1], v[k]);
            if inside(a) != inside(b) {
                let (ta, tb) = (l.t(a) - d, l.t(b) - d);
                let w = ta / (ta - tb);
                cross.push((
                    i,
                    k,
                    (a.0 + w * (b.0 - a.0), a.1 + w * (b.1 - a.1)),
                    inside(a),
                ));
            }
        }
    }
    if cross.is_empty() {
        return if s.iter().flatten().all(|&p| inside(p)) {
            Ok(None)
        } else {
            ffail("前ヨーク線がパーツの中に収まりません")
        };
    }
    if cross.len() != 2 || !cross[0].3 || cross[1].3 || cross[0].0 >= cross[1].0 {
        return ffail("前ヨーク線が衿ぐりと袖ぐり（見返しの端）をちょうど 1 回ずつ横切りません");
    }
    let (ie, ke, pe, _) = cross[0];
    let (ii, ki, pi, _) = cross[1];
    let mut kept = Vec::new();
    let mut strip = Vec::new();
    for (i, p) in paths.iter().enumerate() {
        if i < ie || i > ii {
            kept.push(p.clone());
        } else if i == ie {
            let mut head = s[i][..ke].to_vec();
            head.push(pe);
            kept.push(refit(p, &head, precise));
            kept.push(poly(p.role, &[pe, pi]));
            strip.push(pe);
            strip.extend_from_slice(&s[i][ke..]);
        } else if i == ii {
            strip.extend_from_slice(&s[i][..ki]);
            strip.push(pi);
            let mut tail = vec![pi];
            tail.extend_from_slice(&s[i][ki..]);
            kept.push(refit(p, &tail, precise));
        } else {
            // 帯の中の線（肩線など）: 端は前の線の終わりと同じなので 2 点目から
            strip.extend_from_slice(&s[i][1..]);
        }
    }
    strip.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
    Ok(Some((kept, pe, pi, strip)))
}

/// 帯を後ろヨークへ移す写像: 前の肩線（SNP → SP）を後ろヨークの肩線へ重ね、肩線で折り返す向き
/// （帯はヨークの外側）。肩線の向きにだけ k 倍（前後の肩線の長さの差を吸収）。
struct Map {
    f: CutLine,
    o: P,
    u: P,
    m: P,
    k: f64,
}

impl Map {
    fn at(&self, p: P) -> P {
        let r = sub(p, self.f.o);
        let (s, t) = (dot(r, self.f.u), dot(r, self.f.n));
        (
            self.o.0 + s * self.k * self.u.0 + t * self.m.0,
            self.o.1 + s * self.k * self.u.1 + t * self.m.1,
        )
    }
}

fn unit(a: P) -> P {
    let l = a.0.hypot(a.1);
    (a.0 / l, a.1 / l)
}

/// 肩線（仕上がり線 2）とパーツの内側の点から直線を作る。
fn shoulder_line(st: &[Vec<P>], inner: P) -> Option<(CutLine, f64)> {
    let sh = st.get(2)?;
    let (a, b) = (*sh.first()?, *sh.last()?);
    let u = unit(sub(b, a));
    let mut n = (-u.1, u.0);
    if dot(sub(inner, a), n) < 0.0 {
        n = (-n.0, -n.1);
    }
    Some((CutLine { o: a, u, n }, (b.0 - a.0).hypot(b.1 - a.1)))
}

fn stitch_cp(p: &Piece) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(geom::control_points)
        .collect()
}

/// 前ヨーク: 前身頃の肩から `d` の帯を切ってヨーク（`split_shirt_yoke` の結果）へつなぐ。
/// 見返し（`facings`）も同じ線で切り、上は捨てる。
pub fn add_front_yoke(
    front: &mut Piece,
    yoke: &mut Piece,
    facings: &mut [&mut Piece],
    d: f64,
) -> Result<(), Fail> {
    if !d.is_finite() || d < FRONT_YOKE_RANGE.0 || d > FRONT_YOKE_RANGE.1 {
        return ffail(&format!(
            "前ヨーク分は {}〜{} mm にしてください",
            FRONT_YOKE_RANGE.0, FRONT_YOKE_RANGE.1
        ));
    }
    let fst = stitch_cp(front);
    let yst = stitch_cp(yoke);
    if fst.len() != 6 || yst.len() != 5 {
        return ffail("前身頃かヨークの線の数が違います（前ヨークは一度だけ付けられます）");
    }
    let neck_ok = front
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .nth(1)
        .is_some_and(|q| matches!(q.curve, Curve::Spline { .. }) && fst[1].len() == 3);
    if !neck_ok {
        return ffail("前ヨークは丸い衿ぐりの身頃だけに付けられます");
    }
    // 前の内側 = 裾の点、ヨークの内側 = ヨーク線の点
    let (fl, flen) = shoulder_line(&fst, fst[5][0]).unwrap();
    let (yl, ylen) = shoulder_line(&yst, yst[4][0]).unwrap();
    let map = Map {
        f: fl,
        o: yl.o,
        u: yl.u,
        m: (-yl.n.0, -yl.n.1),
        k: ylen / flen,
    };
    let arm_before = geom::spline_points(&fst[3], geom::PER);
    let mut new_front: Vec<Path> = Vec::new();
    let mut new_yoke: Vec<Path> = Vec::new();
    let mut seam = None;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let fp: Vec<Path> = front
            .paths
            .iter()
            .filter(|p| p.role == role)
            .cloned()
            .collect();
        let yp: Vec<Path> = yoke
            .paths
            .iter()
            .filter(|p| p.role == role)
            .cloned()
            .collect();
        let Some((kept, pe, pi, strip)) = clip_by_line(&fp, &fl, d, true)? else {
            return ffail("前ヨーク線が前身頃を横切りません");
        };
        if kept.len() != 6 {
            return ffail("前ヨーク線が衿ぐりと袖ぐりを横切りません");
        }
        new_front.extend(kept);
        if role == Role::Stitch {
            seam = Some((pe, pi));
        }
        // 帯: 出る点（衿ぐり）→ SNP → SP → 入る点（袖ぐり）。SNP・SP で 3 つに分ける
        let near = |q: P, r: P| (q.0 - r.0).hypot(q.1 - r.1) < 1e-6;
        let snp_ab = geom::control_points(&fp[2])[0];
        let sp_ab = *geom::control_points(&fp[2]).last().unwrap();
        let ia = strip.iter().position(|&q| near(q, snp_ab));
        let ib = strip.iter().position(|&q| near(q, sp_ab));
        let (Some(ia), Some(ib)) = (ia, ib) else {
            return ffail("前ヨークの帯に肩線がありません");
        };
        let neck: Vec<P> = strip[..=ia].iter().rev().map(|&q| map.at(q)).collect();
        let arm: Vec<P> = strip[ib..].iter().rev().map(|&q| map.at(q)).collect();
        // ヨーク: 0 後ろ中心, 1 後ろ衿ぐり, 2 前の衿ぐり, 3 前ヨーク線, 4 前の袖ぐり, 5 後ろの袖ぐり, 6 ヨーク線
        new_yoke.push(yp[0].clone());
        new_yoke.push(yp[1].clone());
        new_yoke.push(spl(role, &resample(&neck, 3)));
        new_yoke.push(poly(role, &[map.at(pe), map.at(pi)]));
        new_yoke.push(spl(role, &resample(&arm, 3)));
        new_yoke.push(yp[3].clone());
        new_yoke.push(yp[4].clone());
    }
    let (pe, pi) = seam.unwrap();
    let in_strip = |p: &Path| {
        geom::control_points(p)
            .first()
            .is_some_and(|&q| fl.t(q) < d)
    };
    // 袖ぐり・衿ぐりの合印は、引き直した線の上へ移す
    let arm_after = geom::spline_points(&geom::control_points(&new_front[3]), geom::PER);
    for p in front
        .paths
        .iter()
        .filter(|p| !matches!(p.role, Role::Stitch | Role::AllowanceBase))
    {
        if in_strip(p) {
            let v: Vec<P> = geom::control_points(p)
                .into_iter()
                .map(|q| map.at(q))
                .collect();
            new_yoke.push(if matches!(p.curve, Curve::Spline { .. }) {
                spl(p.role, &v)
            } else {
                poly(p.role, &v)
            });
            continue;
        }
        let v = geom::control_points(p);
        if p.role == Role::Notch && !v.is_empty() && geom::nearest_on(&arm_before, v[0]).0 < 0.5 {
            let q = nearest_pt(&arm_after, v[0]);
            let (dx, dy) = (q.0 - v[0].0, q.1 - v[0].1);
            new_front.push(poly(
                Role::Notch,
                &v.iter().map(|r| (r.0 + dx, r.1 + dy)).collect::<Vec<_>>(),
            ));
        } else {
            new_front.push(p.clone());
        }
    }
    for p in yoke
        .paths
        .iter()
        .filter(|p| !matches!(p.role, Role::Stitch | Role::AllowanceBase))
    {
        new_yoke.push(p.clone());
    }
    // 合印: 前ヨーク線の中ほど（前身頃・ヨーク）、ヨークのもとの SNP（台衿の肩の合印）と SP（袖山の頂点）
    let mid = ((pe.0 + pi.0) / 2.0, (pe.1 + pi.1) / 2.0);
    new_front.push(poly(
        Role::Notch,
        &[mid, (mid.0 + 5.0 * fl.n.0, mid.1 + 5.0 * fl.n.1)],
    ));
    let ym = map.at(mid);
    new_yoke.push(poly(
        Role::Notch,
        &[ym, (ym.0 - 5.0 * map.m.0, ym.1 - 5.0 * map.m.1)],
    ));
    let ysp = (yl.o.0 + yl.u.0 * ylen, yl.o.1 + yl.u.1 * ylen);
    new_yoke.push(poly(
        Role::Notch,
        &[yl.o, (yl.o.0 + 5.0 * yl.u.0, yl.o.1 + 5.0 * yl.u.1)],
    ));
    new_yoke.push(poly(
        Role::Notch,
        &[ysp, (ysp.0 - 5.0 * yl.u.0, ysp.1 - 5.0 * yl.u.1)],
    ));
    front.paths = new_front;
    yoke.paths = new_yoke;
    // 見返し: 同じ向きの線（見返し自身の肩線の始まりから）で切り、上は捨てる
    for f in facings.iter_mut() {
        let st = stitch_cp(f);
        let Some(sh) = st.get(2) else { continue };
        let line = CutLine {
            o: sh[0],
            u: fl.u,
            n: fl.n,
        };
        let mut out = Vec::new();
        let mut cut = false;
        for role in [Role::Stitch, Role::AllowanceBase] {
            let fp: Vec<Path> = f.paths.iter().filter(|p| p.role == role).cloned().collect();
            match clip_by_line(&fp, &line, d, false)? {
                Some((kept, _, _, _)) => {
                    out.extend(kept);
                    cut = true;
                }
                None => out.extend(fp),
            }
        }
        if !cut {
            continue;
        }
        for p in f
            .paths
            .iter()
            .filter(|p| !matches!(p.role, Role::Stitch | Role::AllowanceBase))
        {
            let inside = geom::control_points(p)
                .first()
                .is_some_and(|&q| line.t(q) >= d);
            if inside {
                out.push(p.clone());
            }
        }
        f.paths = out;
    }
    Ok(())
}

/// 裾のカーブ（脇での上がり、mm）の範囲。上限は中心から脇までの幅の 0.35 倍まで。
pub const SHIRTTAIL_RANGE: (f64, f64) = (20.0, 100.0);

fn tfail<T>(r: &str) -> Result<T, Fail> {
    Err(("shirttail".to_string(), r.to_string()))
}

/// 裾のカーブ（シャツテール）: 脇線（仕上がり線 `si`、折れ線、上 → 裾）の裾側を `r` 上げ、裾（線 si+1、
/// 折れ線 [脇, 中心] か [脇, 中心, 前端]）を、上げた脇の点 → 中心 のスプラインにする。
/// 上がりは中心からの割合 u で r·g(s)、s = (u − u0)/(1 − u0)、g = s²(3 − 2s)（脇で水平、u0 より中心側は平ら）。
/// `flat` = 中心から平らにしておく幅（mm、見返しの幅など）。
pub fn add_shirttail(piece: &mut Piece, si: usize, r: f64, flat: f64) -> Result<(), Fail> {
    if !r.is_finite() || r < SHIRTTAIL_RANGE.0 || r > SHIRTTAIL_RANGE.1 {
        return tfail(&format!(
            "裾のカーブは {}〜{} mm にしてください",
            SHIRTTAIL_RANGE.0, SHIRTTAIL_RANGE.1
        ));
    }
    let mut cut_y = None;
    let mut out: Vec<Path> = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let ps: Vec<Path> = piece
            .paths
            .iter()
            .filter(|p| p.role == role)
            .cloned()
            .collect();
        let (Some(side), Some(hem)) = (ps.get(si), ps.get(si + 1)) else {
            return tfail("身頃の線の数が違います");
        };
        if !matches!(side.curve, Curve::Polyline { .. })
            || !matches!(hem.curve, Curve::Polyline { .. })
        {
            return tfail("裾のカーブは裾が直線の身頃だけに付けられます");
        }
        let sv = geom::control_points(side);
        let hv = geom::control_points(hem);
        if !(2..=3).contains(&hv.len()) || sv.len() < 2 {
            return tfail(
                "裾のカーブは裾が直線の身頃だけに付けられます（裾にダーツがあると使えません）",
            );
        }
        let s = *sv.last().unwrap();
        let c = hv[1];
        let w = (c.0 - s.0).abs();
        if r > 0.35 * w {
            return tfail(&format!(
                "裾のカーブは中心から脇までの幅の 0.35 倍（{} mm）までにしてください",
                (0.35 * w).floor()
            ));
        }
        let yc = s.1 + r;
        // 脇線を高さ yc で切る（下の点は、点の数が変わらないよう残る線の上に並べ直す）
        let Some(k) = (1..sv.len())
            .rev()
            .find(|&k| sv[k - 1].1 >= yc && sv[k].1 < yc)
        else {
            return tfail("脇線が短くて裾を上げられません");
        };
        let (a, b) = (sv[k - 1], sv[k]);
        let t = (yc - a.1) / (b.1 - a.1);
        let x = (a.0 + t * (b.0 - a.0), yc);
        let removed = sv.len() - k;
        let mut nv: Vec<P> = sv[..k].to_vec();
        for j in 1..removed {
            let f = j as f64 / removed as f64;
            nv.push((a.0 + f * (x.0 - a.0), a.1 + f * (x.1 - a.1)));
        }
        nv.push(x);
        if role == Role::Stitch {
            cut_y = Some((yc, s));
        }
        // 裾のスプライン
        let u0 = (flat + 10.0).max(0.3 * w) / w;
        if u0 > 0.8 {
            return tfail("見返しが広くて裾のカーブを付けられません");
        }
        let g = |u: f64| {
            let q = ((u - u0) / (1.0 - u0)).clamp(0.0, 1.0);
            q * q * (3.0 - 2.0 * q)
        };
        let mut hp = vec![x];
        for u in [0.97, 0.9, 0.75, 0.6, 0.45, 0.3, 0.15] {
            hp.push((c.0 + u * (s.0 - c.0), c.1 + u * (s.1 - c.1) + r * g(u)));
        }
        hp.extend_from_slice(&hv[1..]);
        for (i, p) in ps.iter().enumerate() {
            if i == si {
                out.push(poly(role, &nv));
            } else if i == si + 1 {
                out.push(spl(role, &hp));
            } else {
                out.push(p.clone());
            }
        }
    }
    let (yc, s) = cut_y.unwrap();
    // 切り取った脇の部分にある合印は外す
    for p in piece
        .paths
        .iter()
        .filter(|p| !matches!(p.role, Role::Stitch | Role::AllowanceBase))
    {
        let v = geom::control_points(p);
        let on_cut = p.role == Role::Notch
            && v.first()
                .is_some_and(|q| q.1 < yc - 1e-6 && (q.0 - s.0).abs() < 15.0);
        if !on_cut {
            out.push(p.clone());
        }
    }
    piece.paths = out;
    Ok(())
}

fn pfail<T>(r: &str) -> Result<T, Fail> {
    Err(("front_placket".to_string(), r.to_string()))
}

/// 折れ線の x での y（x の範囲外は端の値）。折れ線は x が単調でなくてもよい（最初に見つかった区間）。
fn y_at(pts: &[P], x: f64) -> Option<f64> {
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.0 - x) * (b.0 - x) <= 0.0 && (a.0 - b.0).abs() > 1e-12 {
            return Some(a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1));
        }
    }
    None
}

/// 表前立て: 前身頃（左前として描いてある、前端 x = −ext）に前立て線（x = ext）と左前の裁ち線（x = ext − seam）を
/// 足し、前見返しを右前だけ（FrontFacingRight）にして、表前立てのパーツを返す。
/// 表前立て: 幅 2W（W = 2·ext、外の半分 + 内の半分、真ん中が折り山）、上は衿ぐり、下は裾に沿う。
pub fn add_front_placket(front: &mut Piece, facing: &mut Piece, seam: f64) -> Result<Piece, Fail> {
    let st = stitch_cp(front);
    let ab: Vec<Vec<P>> = front
        .paths
        .iter()
        .filter(|p| p.role == Role::AllowanceBase)
        .map(geom::control_points)
        .collect();
    if st.len() != 6 || ab.len() != 6 || st[0].len() != 3 {
        return pfail("前身頃の線の数が違います");
    }
    let ext = st[0][2].0 - st[0][0].0;
    let (cfx, ytop) = st[0][2];
    if !(5.0..=40.0).contains(&ext) {
        return pfail("表前立ては持ち出し 0.5〜4 cm のときに付けられます");
    }
    let samp = |i: usize| -> Vec<P> {
        let p = front
            .paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .nth(i)
            .unwrap();
        geom::sample(p, geom::PER)
    };
    let neck = samp(1);
    let hem = samp(5);
    let ny = |x: f64| if x <= cfx { Some(ytop) } else { y_at(&neck, x) };
    let hy = |x: f64| y_at(&hem, x);
    let w = 2.0 * ext;
    // 裾の折り代の分（縫い代の基準線の裾が仕上がり線より下がっている分、前中心で）
    let drop = st[0][0].1 - ab[0][0].1;
    // 外の半分の x（身頃の座標）→ 前立ての u
    let xs: Vec<f64> = (0..=8).map(|k| cfx - ext + w * k as f64 / 8.0).collect();
    let mut top_o = Vec::new();
    let mut bot_o = Vec::new();
    for &x in &xs {
        let (Some(t), Some(b)) = (ny(x), hy(x)) else {
            return pfail("表前立ての幅が衿ぐりか裾から外れます");
        };
        top_o.push((x - (cfx - ext), t));
        bot_o.push((x - (cfx - ext), b));
    }
    let mirror = |p: P| (2.0 * w - p.0, p.1);
    let top_u: Vec<P> = top_o.iter().rev().map(|&p| mirror(p)).collect();
    let bot_u: Vec<P> = bot_o.iter().rev().map(|&p| mirror(p)).collect();
    // 置く場所: 見返しの右、見返しと同じ高さのずれ
    let fst = stitch_cp(facing);
    let fmax = fst.iter().flatten().map(|q| q.0).fold(f64::MIN, f64::max);
    let dy = fst.first().and_then(|v| v.first()).map_or(0.0, |q| q.1) - st[0][0].1;
    let x0 = fmax + 2.0 * seam + 40.0;
    let mv = |p: P| (p.0 + x0, p.1 + dy);
    let mut paths = Vec::new();
    for (role, low) in [(Role::Stitch, 0.0), (Role::AllowanceBase, drop)] {
        let down = |v: &[P]| -> Vec<P> { v.iter().map(|&p| mv((p.0, p.1 - low))).collect() };
        let top_all: Vec<P> = top_o
            .iter()
            .chain(top_u.iter().skip(1))
            .map(|&p| mv(p))
            .collect();
        // 0 外の端（裾 → 上）、1 上（衿ぐり、外 → 折り山 → 内）、2 内の端（上 → 裾）、3 裾（内 → 外）
        paths.push(poly(role, &[mv((0.0, bot_o[0].1 - low)), mv(top_o[0])]));
        paths.push(poly(role, &top_all));
        paths.push(poly(
            role,
            &[
                *top_all.last().unwrap(),
                mv((2.0 * w, bot_u.last().unwrap().1 - low)),
            ],
        ));
        // 裾は内の端から外の端へ: 内の半分（u = 2W → W）、外の半分（u = W → 0）
        let mut line: Vec<P> = bot_u.iter().rev().copied().collect();
        line.extend(bot_o.iter().rev().skip(1).copied());
        paths.push(poly(role, &down(&line)));
    }
    // 折り山（真ん中）、地の目（内の半分）、上下の合印（折り山）、ボタンホール（外の半分の真ん中 = 前中心、縦 15 mm）
    let (ft, fb) = (top_o.last().unwrap().1, bot_o.last().unwrap().1);
    paths.push(poly(Role::Dart, &[mv((w, fb)), mv((w, ft))]));
    let (gt, gb) = (ytop - 30.0, bot_o[0].1 + 30.0);
    paths.push(poly(Role::Grain, &[mv((1.85 * w, gb)), mv((1.85 * w, gt))]));
    let buttons: Vec<f64> = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Notch)
        .map(geom::control_points)
        .filter(|v| {
            v.len() == 2
                && (v[0].0 - (cfx - 2.0)).abs() < 0.5
                && (v[1].0 - (cfx + 10.0)).abs() < 0.5
        })
        .map(|v| v[0].1)
        .collect();
    for &y in &buttons {
        paths.push(poly(Role::Dart, &[mv((ext, y - 7.5)), mv((ext, y + 7.5))]));
    }
    // 前端の合印（ウエストなど）は外の端と内の端へ
    for v in front
        .paths
        .iter()
        .filter(|p| p.role == Role::Notch)
        .map(geom::control_points)
        .filter(|v| {
            v.len() == 2 && (v[0].0 - (cfx - ext)).abs() < 0.5 && (v[1].1 - v[0].1).abs() < 1e-6
        })
    {
        let y = v[0].1;
        if y > bot_o[0].1 + 1.0 && y < ytop - 1.0 {
            paths.push(poly(Role::Notch, &[mv((0.0, y)), mv((5.0, y))]));
            paths.push(poly(
                Role::Notch,
                &[mv((2.0 * w, y)), mv((2.0 * w - 5.0, y))],
            ));
        }
    }
    let ymid = (ytop + bot_o[0].1) / 2.0;
    let placket = Piece {
        name: "FrontPlacket".into(),
        paths,
        labels: vec![Label {
            at: mk(mv((1.4 * w, ymid))),
            text_en: "FRONT PLACKET".into(),
            text_ja: "表前立て".into(),
            height: 4.0,
        }],
        outside: (x0 - 100.0, bot_o[0].1 + dy - drop - 100.0),
    };
    // 前身頃: 前立て線と左前の裁ち線（裾 → 衿ぐり）
    for x in [cfx + ext, cfx + ext - seam] {
        let (Some(t), Some(b)) = (ny(x), hy(x)) else {
            return pfail("前立て線が衿ぐりか裾から外れます");
        };
        front.paths.push(poly(Role::Dart, &[(x, b), (x, t)]));
    }
    if let Some(l) = front.labels.first().cloned() {
        let (lx, ly) = (l.at.x.value, l.at.y.value);
        front.labels.push(Label {
            at: mk((lx, ly - 90.0)),
            text_en: "LEFT: CUT AT INNER DASH".into(),
            text_ja: "左前は内側の破線で裁つ".into(),
            height: 3.5,
        });
    }
    facing.name = "FrontFacingRight".into();
    if let Some(l) = facing.labels.first_mut() {
        l.text_en = "FRONT FACING (RIGHT, FLIP)".into();
        l.text_ja = "前見返し（右前・裏返す）".into();
        l.height = l.height.min(3.5);
    }
    Ok(placket)
}

/// ボウタイのタイの長さ（片側、前中心から先、mm）と出来上がりの幅（mm）の範囲。
pub const BOW_TIE_RANGE: (f64, f64) = (350.0, 700.0);
pub const BOW_WIDTH_RANGE: (f64, f64) = (20.0, 50.0);
pub const BOW_WIDTH: f64 = 30.0;

/// ボウタイの半分（後ろ中心ではぐ 2 枚）: 長さ b + f + T × 幅 2W の長方形、幅の真ん中が折り山。
/// 両方の長い辺に 肩（x = b）と前中心（x = b + f）の合印。左端（x = 0）が後ろ中心。(x0, y0) は左下。
pub fn bow_tie_piece(b: f64, f: f64, t: f64, w: f64, x0: f64, y0: f64) -> Result<Piece, Fail> {
    let bf = |r: &str| -> Result<Piece, Fail> { Err(("bow_tie".to_string(), r.to_string())) };
    if !t.is_finite() || t < BOW_TIE_RANGE.0 || t > BOW_TIE_RANGE.1 {
        return bf(&format!(
            "ボウタイのタイの長さは {}〜{} mm にしてください",
            BOW_TIE_RANGE.0, BOW_TIE_RANGE.1
        ));
    }
    if !w.is_finite() || w < BOW_WIDTH_RANGE.0 || w > BOW_WIDTH_RANGE.1 {
        return Err((
            "bow_width".to_string(),
            format!(
                "ボウタイの幅は {}〜{} mm にしてください",
                BOW_WIDTH_RANGE.0, BOW_WIDTH_RANGE.1
            ),
        ));
    }
    if !(b > 0.0 && f > 0.0) {
        return bf("衿ぐりの長さが測れません");
    }
    let l = b + f + t;
    let h = 2.0 * w;
    let mv = |p: P| (p.0 + x0, p.1 + y0);
    let mut paths = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        paths.push(poly(role, &[mv((0.0, 0.0)), mv((l, 0.0))]));
        paths.push(poly(role, &[mv((l, 0.0)), mv((l, h))]));
        paths.push(poly(role, &[mv((l, h)), mv((0.0, h))]));
        paths.push(poly(role, &[mv((0.0, h)), mv((0.0, 0.0))]));
    }
    paths.push(poly(Role::Dart, &[mv((0.0, w)), mv((l, w))]));
    for x in [b, b + f] {
        paths.push(poly(Role::Notch, &[mv((x, 0.0)), mv((x, 5.0))]));
        paths.push(poly(Role::Notch, &[mv((x, h)), mv((x, h - 5.0))]));
    }
    paths.push(poly(
        Role::Grain,
        &[mv((l * 0.55, w * 0.5)), mv((l * 0.85, w * 0.5))],
    ));
    Ok(Piece {
        name: "BowTie".into(),
        paths,
        labels: vec![Label {
            at: mk(mv((l * 0.3, w * 0.5 - 2.0))),
            text_en: "BOW TIE".into(),
            text_ja: "ボウタイ".into(),
            height: (w * 0.3).min(6.0),
        }],
        outside: (x0 - 100.0, y0 - 100.0),
    })
}
