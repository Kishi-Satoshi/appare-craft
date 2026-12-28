//! シャツカラー（台衿 + 上衿、独自定義、ブラウザ版用）。
//!
//! 座標は後ろ中心が x = 0、左右つないだ全体。y は上向き（衿の付け線が下、上の線が上）。
//! 台衿の付け線は後ろ衿ぐりの長さまで水平、そこから前中心へ `STAND_RISE` 上に反る曲線で、後ろ中心から前中心までの
//! 長さを前後の衿ぐりの長さの和に合わせる。前中心から先は曲線の向きに持ち出しの分だけ延ばし、前は前中心から
//! 前端まで楕円の 1/4 で丸める。上衿の付け線は台衿の上の線（後ろ中心〜前中心）と同じ長さで、前中心へ
//! `drop` 下がる（台衿と逆向きに反らせて、外側の線が長くなり衿が折り返って広がる）。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 台衿の付け線の前中心の反り上がり（mm）。
pub const STAND_RISE: f64 = 15.0;
/// 衿先の向き: 後ろ中心の向き（y 軸）から前へ傾ける角度。
const POINT_ANGLE_DEG: f64 = 30.0;

/// シャツカラーの設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct ShirtCollarOptions {
    pub stand_height: f64,
    pub collar_width: f64,
    pub point_length: f64,
    pub collar_drop: f64,
    /// ボタンダウン（衿先にボタンホール、0.5 以上で付ける）。
    pub button_down: f64,
}

impl Default for ShirtCollarOptions {
    fn default() -> Self {
        ShirtCollarOptions {
            stand_height: 30.0,
            collar_width: 45.0,
            point_length: 70.0,
            collar_drop: 25.0,
            button_down: 0.0,
        }
    }
}

fn err(field: &str, r: impl Into<String>) -> (String, String) {
    (field.to_string(), r.into())
}

/// 設定を確かめる。`ext` は持ち出し（台衿の前中心から先の長さ）。
pub fn validate_shirt_collar(o: &ShirtCollarOptions, ext: f64) -> Result<(), (String, String)> {
    let range = |name: &str, v: f64, lo: f64, hi: f64, ja: &str| {
        if !v.is_finite() || !(lo..=hi).contains(&v) {
            Err(err(
                name,
                format!(
                    "{ja}は {:.1}〜{:.1} cm にしてください",
                    lo / 10.0,
                    hi / 10.0
                ),
            ))
        } else {
            Ok(())
        }
    };
    range("stand_height", o.stand_height, 25.0, 40.0, "台衿の高さ")?;
    range(
        "shirt_collar_width",
        o.collar_width,
        o.stand_height + 10.0,
        70.0,
        "上衿の幅",
    )?;
    range("point_length", o.point_length, 50.0, 100.0, "衿先の長さ")?;
    range("collar_drop", o.collar_drop, STAND_RISE, 40.0, "上衿の反り")?;
    if ext.is_nan() || ext < 10.0 {
        return Err(err(
            "front_extension",
            "シャツカラーには前あきの持ち出し（1 cm 以上）が要ります",
        ));
    }
    Ok(())
}

fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    (dx / l, dy / l)
}
pub(crate) fn mir(p: P) -> P {
    (-p.0, p.1)
}
/// 右半分の通過点（後ろ中心から）を左右対称の全体へ。
pub(crate) fn full(half: &[P]) -> Vec<P> {
    let mut v: Vec<P> = half.iter().skip(1).rev().map(|&p| mir(p)).collect();
    v.extend(half.iter().copied());
    v
}

/// 後ろ中心 (0,0) から水平に `back` まで、そこから前中心へ `rise` 反る付け線の右半分の通過点と、
/// 後ろ中心〜前中心の長さが `target` になる横の長さ。
pub(crate) fn fit_curve(back: f64, rise: f64, target: f64) -> Result<[P; 3], (String, String)> {
    let chord = target - back;
    if chord <= rise.abs() + 5.0 {
        return Err(err("", "衿ぐりが短すぎて衿を作れません"));
    }
    let make = |run: f64| [(0.0, 0.0), (back, 0.0), (back + run, rise)];
    let len = |run: f64| {
        let s = geom::spline_points(&full(&make(run)), 60);
        geom::length(&s) / 2.0 - target
    };
    let (mut a, mut ra) = ((chord * chord - rise * rise).sqrt(), 0.0);
    ra += len(a);
    let mut b = a - ra;
    let mut rb = len(b);
    for _ in 0..12 {
        if rb.abs() < 0.05 {
            break;
        }
        let c = if (rb - ra).abs() < 1e-12 {
            b - rb
        } else {
            b - rb * (b - a) / (rb - ra)
        };
        (a, ra) = (b, rb);
        b = c;
        rb = len(b);
    }
    if rb.abs() > 0.5 || !b.is_finite() {
        return Err(err("", "衿の付け線の長さを合わせられません"));
    }
    Ok(make(b))
}

pub(crate) fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

/// 台衿と上衿。`back_neck`・`front_neck` は身頃の後ろ・前の衿ぐりの長さ（実測）、`ext` は持ち出し。
/// `dx` は後ろ中心の x、`top` は台衿の付け線の後ろ中心の y（上衿はその下に置く）。
pub fn shirt_collar(
    o: &ShirtCollarOptions,
    back_neck: f64,
    front_neck: f64,
    ext: f64,
    dx: f64,
    top: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_shirt_collar(o, ext)?;
    let h = o.stand_height;
    // ---- 台衿 ----
    let half = fit_curve(back_neck, STAND_RISE, back_neck + front_neck)?;
    let bottom = full(&half);
    let sb = geom::spline_points(&bottom, 40);
    let k = sb.len();
    let dir = unit(sb[k - 2], sb[k - 1]); // 前中心での向き（右）
    let n = (-dir.1, dir.0); // 上向きの法線
    let cf = half[2];
    let e_pt = (cf.0 + ext * dir.0, cf.1 + ext * dir.1);
    // 上の線: 付け線を高さだけ上へ（後ろ中心は (0, h) に固定）
    let off_at = |p: P, i: usize| {
        let i = i.clamp(1, k - 2);
        let t = unit(sb[i - 1], sb[i + 1]);
        (p.0 - h * t.1, p.1 + h * t.0)
    };
    let mid = k / 2;
    let i_b = sb
        .iter()
        .enumerate()
        .skip(mid)
        .min_by(|a, b| {
            (a.1.0 - half[1].0)
                .abs()
                .total_cmp(&(b.1.0 - half[1].0).abs())
        })
        .map(|(i, _)| i)
        .unwrap_or(mid);
    let tcf = (cf.0 + h * n.0, cf.1 + h * n.1);
    let top_half = [(0.0, h), off_at(sb[i_b], i_b), tcf];
    let top_line = full(&top_half);
    // 前の丸み: 前中心を中心に、前中心から上 h と前 ext の楕円の 1/4（前端 → 上の線の前端）
    let arc: Vec<P> = (0..5)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 * (1.0 - i as f64 / 4.0);
            (
                cf.0 + ext * t.sin() * dir.0 + h * t.cos() * n.0,
                cf.1 + ext * t.sin() * dir.1 + h * t.cos() * n.1,
            )
        })
        .collect();
    let mv = |p: P| pt((p.0 + dx, p.1 + top));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let spl = |v: &[P], mv: &dyn Fn(P) -> Pt| Curve::Spline {
        pts: v.iter().map(|&p| mv(p)).collect(),
    };
    let poly = |v: &[P], mv: &dyn Fn(P) -> Pt| Curve::Polyline {
        pts: v.iter().map(|&p| mv(p)).collect(),
        closed: false,
    };
    let arc_l: Vec<P> = arc.iter().rev().map(|&p| mir(p)).collect(); // 上の線の左端 → 左の前端
    let top_rev: Vec<P> = top_line.iter().rev().copied().collect(); // 右 → 左
    let stand_outline = |role: Role| {
        vec![
            path(role, poly(&[mir(e_pt), mir(cf)], &mv)),
            path(role, spl(&bottom, &mv)),
            path(role, poly(&[cf, e_pt], &mv)),
            path(role, spl(&arc, &mv)),
            path(role, spl(&top_rev, &mv)),
            path(role, spl(&arc_l, &mv)),
        ]
    };
    let mut sp = stand_outline(Role::Stitch);
    sp.extend(stand_outline(Role::AllowanceBase));
    // 合印: 後ろ中心、肩、前中心（付け線）、前中心（上の線）
    let up = |p: P, d: P| poly(&[p, (p.0 + 5.0 * d.0, p.1 + 5.0 * d.1)], &mv);
    sp.push(path(Role::Notch, up((0.0, 0.0), (0.0, 1.0))));
    for s in [1.0, -1.0] {
        sp.push(path(Role::Notch, up((s * half[1].0, 0.0), (0.0, 1.0))));
        let c = (s * cf.0, cf.1);
        let nn = (s * n.0, n.1);
        sp.push(path(Role::Notch, up(c, nn)));
        let t = (s * tcf.0, tcf.1);
        sp.push(path(Role::Notch, up(t, (-nn.0, -nn.1))));
    }
    // ボタン穴（左の前中心 = 着る人の左、表前立ての側。高さの中ほど、前中心の 2 mm 先から内へ 12 mm）。
    // 台衿は外側を上にした形で、+x の端が着る人の右
    let bh = (cf.0 + 0.5 * h * n.0, cf.1 + 0.5 * h * n.1);
    sp.push(path(
        Role::Notch,
        poly(
            &[
                mir((bh.0 + 2.0 * dir.0, bh.1 + 2.0 * dir.1)),
                mir((bh.0 - 10.0 * dir.0, bh.1 - 10.0 * dir.1)),
            ],
            &mv,
        ),
    ));
    sp.push(path(
        Role::Grain,
        poly(&[(0.0, 0.25 * h), (0.0, 0.75 * h)], &mv),
    ));
    // ボタン付けの印（右の前中心、十字 6 mm）
    sp.push(path(
        Role::Notch,
        poly(&[(bh.0 - 3.0, bh.1), (bh.0 + 3.0, bh.1)], &mv),
    ));
    sp.push(path(
        Role::Notch,
        poly(&[(bh.0, bh.1 - 3.0), (bh.0, bh.1 + 3.0)], &mv),
    ));
    let stand = Piece {
        name: "CollarStand".into(),
        paths: sp,
        labels: vec![Label {
            at: mv((back_neck * 0.5, 0.5 * h - 3.0)),
            text_en: "COLLAR STAND".into(),
            text_ja: "台衿".into(),
            height: 6.0,
        }],
        outside: (dx, top - 100.0),
    };
    // ---- 上衿 ----
    let stand_top_half_len = {
        let s = geom::spline_points(&top_line, 60);
        geom::length(&s) / 2.0
    };
    let fh = fit_curve(back_neck, -o.collar_drop, stand_top_half_len)?;
    let fb = full(&fh);
    let ccf = fh[2];
    let a = POINT_ANGLE_DEG.to_radians();
    let p_pt = (
        ccf.0 + o.point_length * a.sin(),
        ccf.1 + o.point_length * a.cos(),
    );
    let hc = o.collar_width;
    let outer_half = [(0.0, hc), (back_neck, hc), p_pt];
    let outer = full(&outer_half);
    let outer_rev: Vec<P> = outer.iter().rev().copied().collect();
    let fall_top = top - h - hc - 60.0 - o.collar_drop;
    let mv2 = |p: P| pt((p.0 + dx, p.1 + fall_top));
    let fall_outline = |role: Role| {
        vec![
            path(role, spl(&fb, &mv2)),
            path(role, poly(&[ccf, p_pt], &mv2)),
            path(role, spl(&outer_rev, &mv2)),
            path(role, poly(&[mir(p_pt), mir(ccf)], &mv2)),
        ]
    };
    let mut fp = fall_outline(Role::Stitch);
    fp.extend(fall_outline(Role::AllowanceBase));
    let up2 = |p: P| poly(&[p, (p.0, p.1 + 5.0)], &mv2);
    fp.push(path(Role::Notch, up2((0.0, 0.0))));
    for s in [1.0, -1.0] {
        fp.push(path(Role::Notch, up2((s * fh[1].0, 0.0))));
        fp.push(path(Role::Notch, up2((s * ccf.0, ccf.1))));
    }
    fp.push(path(
        Role::Grain,
        poly(&[(0.0, 0.25 * hc), (0.0, 0.75 * hc)], &mv2),
    ));
    // ボタンダウン: 衿先の二等分線の上、衿先から 10〜20 mm にボタンホール（衿先を向く）
    if o.button_down >= 0.5 {
        let os = geom::spline_points(&outer, 40);
        let k = os.len();
        for (tip, inner, next) in [(p_pt, ccf, os[k - 2]), (mir(p_pt), mir(ccf), os[1])] {
            let (u, v) = (unit(tip, inner), unit(tip, next));
            let b = unit((0.0, 0.0), (u.0 + v.0, u.1 + v.1));
            fp.push(path(
                Role::Notch,
                poly(
                    &[
                        (tip.0 + 10.0 * b.0, tip.1 + 10.0 * b.1),
                        (tip.0 + 20.0 * b.0, tip.1 + 20.0 * b.1),
                    ],
                    &mv2,
                ),
            ));
        }
    }
    let fall = Piece {
        name: "ShirtCollar".into(),
        paths: fp,
        labels: vec![Label {
            at: mv2((back_neck * 0.5, 0.5 * hc)),
            text_en: "COLLAR".into(),
            text_ja: "上衿".into(),
            height: 6.0,
        }],
        outside: (dx, fall_top - 100.0 - o.collar_drop),
    };
    for p in [&stand, &fall] {
        let ring = geom::contour(p, Role::Stitch, geom::PER);
        if geom::self_intersects(&ring) || geom::signed_area(&ring).abs() < 1000.0 {
            return Err(err(
                "shirt_collar_width",
                format!("{}の線が交わります", p.name),
            ));
        }
    }
    Ok(vec![stand, fall])
}

#[cfg(test)]
#[path = "shirtcollar_tests.rs"]
mod tests;
