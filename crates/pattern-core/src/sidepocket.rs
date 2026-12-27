//! パンツの脇ポケット（斜めの口）の製図（独自定義、数値で作る）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-22.md`。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 口のウエスト側（脇の点からウエスト線に沿って）と脇側（脇の線に沿って）の長さ（mm）。
pub const MOUTH_W: f64 = 40.0;
pub const MOUTH_S: f64 = 170.0;

type Fail = (String, String);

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

fn dist(a: P, b: P) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// 折れ線の始点から弧長 s の点と、そこまでの折れ線（点を含む）。
fn cut_at(pts: &[P], s: f64) -> Option<(P, Vec<P>, Vec<P>)> {
    let mut acc = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let l = dist(w[0], w[1]);
        if acc + l >= s {
            let t = if l > 0.0 { (s - acc) / l } else { 0.0 };
            let q = (
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            );
            let mut head = pts[..=i].to_vec();
            head.push(q);
            let mut tail = vec![q];
            tail.extend_from_slice(&pts[i + 1..]);
            return Some((q, head, tail));
        }
        acc += l;
    }
    None
}

/// 折れ線を弧長で等分した n 点。
fn resample(pts: &[P], n: usize) -> Vec<P> {
    let total = geom::length(pts);
    (0..n)
        .map(|k| {
            if k == n - 1 {
                *pts.last().unwrap()
            } else {
                cut_at(pts, total * k as f64 / (n - 1) as f64).map_or(pts[0], |c| c.0)
            }
        })
        .collect()
}

fn rev(v: &[P]) -> Vec<P> {
    v.iter().rev().copied().collect()
}

fn stitch_idx(piece: &Piece, role: Role, k: usize) -> Option<usize> {
    piece
        .paths
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == role)
        .map(|(i, _)| i)
        .nth(k)
}

/// 前パンツをポケット口で切り直し、袋布と向こう布を返す（置き場所は呼ぶ側で決める）。
///
/// `k` は体の大きさの倍率（ヒップ 84 cm 未満で ヒップ / 84、大人は 1、仮の決め B-32）で、口・袋布の長さを
/// k 倍して 5 mm に丸める。`mouth_cap` は口の脇側の長さの上限（腰丈 − 1 cm、手で入れた値でも口がヒップの線より上に収まるように）。
pub fn side_pocket(front: &mut Piece, k: f64, mouth_cap: f64) -> Result<(Piece, Piece), Fail> {
    side_pocket_h(front, k, mouth_cap, false)
}

/// `plain_hem` は、裾に折り代の延長がない前パンツ（ジョガーパンツ、仮の決め G-15）。縫い代の元線の脇が
/// 出来上がり線と同じ 2 本目にある（折り代のある裾は、下げた裾の線と裾の端の線の次の 3 本目）。
pub fn side_pocket_h(
    front: &mut Piece,
    k: f64,
    mouth_cap: f64,
    plain_hem: bool,
) -> Result<(Piece, Piece), Fail> {
    let k = k.clamp(0.3, 1.0);
    let r5 = |x: f64| (x * k / 5.0).round() * 5.0;
    let (mw, ms) = (
        r5(MOUTH_W),
        r5(MOUTH_S).min((mouth_cap / 5.0).floor() * 5.0),
    );
    let (d2, d3, ww2, ww3, bo) = (r5(40.0), r5(70.0), r5(70.0), r5(130.0), r5(30.0));
    let bad = |r: &str| ("side_pocket".to_string(), r.to_string());
    let si =
        stitch_idx(front, Role::Stitch, 1).ok_or_else(|| bad("前パンツの線が見つかりません"))?;
    let wi =
        stitch_idx(front, Role::Stitch, 2).ok_or_else(|| bad("前パンツの線が見つかりません"))?;
    let side_cp = geom::control_points(&front.paths[si]);
    let waist_cp = geom::control_points(&front.paths[wi]);
    if side_cp.len() != 5 || waist_cp.len() != 3 {
        return Err(bad("前パンツの線の点の数が違います"));
    }
    let (hem_out, knee, hip) = (side_cp[0], side_cp[1], side_cp[2]);
    let ws = waist_cp[0];
    // 脇の線を上（脇の点）から、ウエスト線を脇の点から
    let side_down = rev(&geom::spline_points(&side_cp, 64));
    let waist = geom::spline_points(&waist_cp, 64);
    let wlen = geom::length(&waist);
    // ダーツの口の脇寄りの足（ウエスト線に沿った距離）と幅
    let dart = front
        .paths
        .iter()
        .find(|p| p.role == Role::Dart && geom::control_points(p).len() == 3)
        .map(geom::control_points);
    // ダーツが無ければタック（前タック: 上の点がウエスト線上にある縦の点線 2 本）を探す
    let on_waist = |q: P| {
        let (a, b) = (waist_cp[0], waist_cp[2]);
        let y = a.1 + (b.1 - a.1) * (q.0 - a.0) / (b.0 - a.0);
        (q.1 - y).abs() < 0.5
    };
    let tuck: Vec<Vec<P>> = if dart.is_none() {
        front
            .paths
            .iter()
            .filter(|p| p.role == Role::Dart)
            .map(geom::control_points)
            .filter(|d| d.len() == 2 && (d[0].0 - d[1].0).abs() < 1e-6 && on_waist(d[0]))
            .collect()
    } else {
        Vec::new()
    };
    let tuck = (tuck.len() == 2).then_some(tuck);
    let (leg, dw) = match (&dart, &tuck) {
        (Some(d), _) => {
            let a = if d[0].0 > d[2].0 { d[0] } else { d[2] };
            (dist(ws, a), dist(d[0], d[2]))
        }
        (None, Some(t)) => {
            let (a, b) = (t[0][0], t[1][0]);
            let side_leg = if a.0 > b.0 { a } else { b };
            (dist(ws, side_leg), dist(a, b))
        }
        (None, None) => (f64::INFINITY, 0.0),
    };
    // 細いウエスト（婦人 5 号など、B-33）: 向こう布の端 w2 はダーツ・タックの脚の 5 mm 手前まで寄せて
    // 口 + 1.5 cm を残し、袋布の端 w3 は前中心から 1.5 cm まで縮める（ダーツ・タックをまたぐときは脚 + 1 cm より内側に）
    let w2 = ww2.min(leg - 10.0).max((mw + 15.0).min(leg - 5.0));
    let cross = ww3 > leg - 10.0;
    let w3_full = if cross { ww3 + dw } else { ww3 };
    let w3 = w3_full.min(wlen - 15.0);
    let w3_min = if cross { leg + dw + 10.0 } else { w2 + 20.0 };
    if w3 < w3_full && w3 < w3_min {
        return Err(bad("ウエストが狭くて脇ポケットを付けられません"));
    }
    if w2 < mw + 15.0 || w3 > wlen - 15.0 {
        return Err(bad("ウエストが狭くて脇ポケットを付けられません"));
    }
    let cut_side = |s: f64| {
        cut_at(&side_down, s).ok_or_else(|| bad("脇の線が短くて脇ポケットを付けられません"))
    };
    let cut_waist =
        |s: f64| cut_at(&waist, s).ok_or_else(|| bad("ウエストが狭くて脇ポケットを付けられません"));
    let (p1, _, below_p1) = cut_side(ms)?;
    let (s2, side2, _) = cut_side(ms + d2)?;
    let (s3, side3, _) = cut_side(ms + d3)?;
    let (w1, _, waist_rest) = cut_waist(mw)?;
    let (pw2, waist2, _) = cut_waist(w2)?;
    let (pw3, waist3, _) = cut_waist(w3)?;
    // 前パンツ: 脇は 裾・膝・腰（P1 より下なら）・中ほど・P1
    let up = rev(&below_p1); // P1 から下へ → 裾から P1 へ
    let new_side = if hip.1 < p1.1 - 10.0 {
        let from_hip: Vec<P> = up.iter().copied().filter(|q| q.1 >= hip.1).collect();
        let mid = resample(&from_hip, 3)[1];
        vec![hem_out, knee, hip, mid, p1]
    } else {
        let from_knee: Vec<P> = up.iter().copied().filter(|q| q.1 >= knee.1).collect();
        let r = resample(&from_knee, 4);
        vec![hem_out, knee, r[1], r[2], p1]
    };
    let new_waist = resample(&waist_rest, 3);
    for role in [Role::Stitch, Role::AllowanceBase] {
        let k = if role == Role::Stitch || plain_hem {
            1
        } else {
            2
        };
        let i = stitch_idx(front, role, k).ok_or_else(|| bad("前パンツの線が見つかりません"))?;
        front.paths[i] = spl(role, &new_side);
        front.paths[i + 1] = spl(role, &new_waist);
        front.paths.insert(i + 1, poly(role, &[p1, w1]));
    }
    let mouth = |pc: &mut Vec<Path>| pc.push(poly(Role::Dart, &[p1, w1]));
    // 向こう布: S2 → 脇の点 → W2 → 真下 → S2
    let q2 = (pw2.0, s2.1);
    let mut fp = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        fp.push(spl(role, &resample(&rev(&side2), 3)));
        fp.push(spl(role, &resample(&waist2, 3)));
        fp.push(poly(role, &[pw2, q2, s2]));
    }
    mouth(&mut fp);
    let gx = 0.5 * (pw2.0 + s2.0.min(ws.0));
    fp.push(poly(Role::Grain, &[(gx, s2.1 + 15.0), (gx, ws.1 - 25.0)]));
    let facing = Piece {
        name: "SidePocketFacing".into(),
        paths: fp,
        labels: vec![Label {
            at: mk((gx + 12.0, 0.5 * (s2.1 + ws.1))),
            text_en: "POCKET FACING".into(),
            text_ja: "向こう布".into(),
            height: 5.0,
        }],
        outside: front.outside,
    };
    // 袋布: S3 → 脇の点 → W3 → 真下 B → 丸い底 → S3
    let b = (pw3.0, s3.1 - bo);
    let mid = (0.5 * (b.0 + s3.0) + 5.0, b.1 + 0.3 * (s3.1 - b.1) - 8.0);
    let mut bp = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        bp.push(spl(role, &resample(&rev(&side3), 3)));
        bp.push(spl(role, &resample(&waist3, 3)));
        bp.push(poly(role, &[pw3, b]));
        bp.push(spl(role, &[b, mid, s3]));
    }
    mouth(&mut bp);
    if let Some(d) = &dart {
        bp.push(poly(Role::Dart, d));
    }
    // タックの印も袋布に写す（前と一緒にたたむ）
    if let Some(t) = &tuck {
        for l in t {
            let y = l[0].1;
            bp.push(poly(Role::Notch, &[(l[0].0, y - 0.1), (l[0].0, y - 5.1)]));
            bp.push(poly(Role::Dart, l));
        }
    }
    let gx = 0.5 * (pw3.0 + s3.0);
    bp.push(poly(Role::Grain, &[(gx, b.1 + 25.0), (gx, ws.1 - 40.0)]));
    let bag = Piece {
        name: "PocketBag".into(),
        paths: bp,
        // 口側の 2 枚は口の線（点線）＋縫い代で切る（README）
        labels: vec![Label {
            at: mk((gx, 0.5 * (b.1 + ws.1))),
            text_en: "POCKET BAG x4".into(),
            text_ja: "袋布（別布 4 枚）".into(),
            height: 5.0,
        }],
        outside: front.outside,
    };
    Ok((bag, facing))
}

#[cfg(test)]
#[path = "sidepocket_tests.rs"]
mod tests;
