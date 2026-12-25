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
