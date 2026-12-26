//! ジャケットの 2 枚袖（外袖と内袖、独自定義、数値で作る。仮の決め J-24〜J-27）。
//! 計画 `docs/superpowers/plans/2026-12-26-web-cad-191.md`。
//!
//! 新しい製図式は作らず、袖ぐりに合わせ済みの 1 枚袖を 2 本の縦の線で切って作る:
//! - 外袖 = 2 本の線の間（袖山の頂点を含む）
//! - 内袖 = 外に残った前と後ろの切れ端を、切った線で裏返して袖下の点でつないだもの
//!
//! 袖山の線は切って裏返すだけなので、袖山の長さ（いせ）と袖ぐりの合印の位置は 1 枚袖と変わらない。
//! 袖の縫い目（前・後ろ）は外袖と内袖で同じ形（平行移動）なので、長さは必ず合う。
//! どの高さでも 外袖の幅 + 内袖の幅 = 1 枚袖の幅。
//!
//! 袖口のあき（あきみせ、仮の決め J-28〜J-31）: 後ろの縫い目の袖口の側に、外袖・内袖とも同じ形の持ち出しを付ける
//! （`two_piece_sleeve_vent`）。長さ 0 では何も変わらない。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 縫い目を、袖幅の 4 等分の線（折り山）から内袖の側へ寄せる量（mm）。外袖が 4 cm 広く、内袖が 4 cm 狭くなる
pub const SEAM_SHIFT: f64 = 20.0;
/// ひじで前後の縫い目を後ろへ出す量（mm）。袖がひじで前へ曲がる
pub const ELBOW_BEND: f64 = 10.0;
/// ひじの高さ: 袖丈の半分より下げる量（mm）
pub const ELBOW_DROP: f64 = 25.0;
/// 後ろの縫い目のひじの合印 2 本の間（mm）
pub const ELBOW_NOTCH_GAP: f64 = 10.0;
/// 内袖の袖口幅の下限（mm）
pub const UNDER_CUFF_MIN: f64 = 40.0;
/// 切れ端（内袖の片側）の幅の下限（mm）
const OFFCUT_MIN: f64 = 30.0;
/// 外袖と内袖の出来上がり線の間（mm）
const GAP: f64 = 100.0;
/// 曲線の通過点: 外袖の袖山は頂点の前後を何等分ずつにするか、内袖の上の線は 1 本を何等分にするか。
/// 点の数（17・6）は袖ぐりの 4・1 枚袖の袖山の 7 と取り違えない数にする（点の数で線を探す決まりがあるため）
const CAP_PARTS: usize = 8;
const ARC_PARTS: usize = 5;

/// 袖口のあき（あきみせ、仮の決め J-28〜J-31）: 長さの範囲（袖口の出来上がり線から、mm）と持ち出しの幅（mm）
pub const VENT_RANGE: (f64, f64) = (60.0, 120.0);
pub const VENT_EXT: f64 = 30.0;
/// あき止まりからひじの合印（下の 1 本）までに残す長さ（mm）
pub const VENT_ELBOW_GAP: f64 = 20.0;
/// 飾りボタンの印: 縫い目（折り山）から内へ・1 個目の袖口からの高さ・間隔・あき止まりまでに残す長さ（mm）と、数の上限
pub const VENT_BUTTON_IN: f64 = 15.0;
pub const VENT_BUTTON_FIRST: f64 = 35.0;
pub const VENT_BUTTON_PITCH: f64 = 18.0;
pub const VENT_BUTTON_TOP: f64 = 15.0;
pub const VENT_BUTTON_MAX: usize = 4;

const FIELD: &str = "two_piece_sleeve";
const VENT_FIELD: &str = "sleeve_vent";

/// 袖口のあきの飾りボタンの数（片袖）。あきがなければ 0。
pub fn vent_buttons(vent: f64) -> usize {
    if !(vent.is_finite() && vent > 0.0) {
        return 0;
    }
    (0..VENT_BUTTON_MAX)
        .take_while(|&k| {
            VENT_BUTTON_FIRST + VENT_BUTTON_PITCH * k as f64 <= vent - VENT_BUTTON_TOP + 1e-9
        })
        .count()
}

fn err(reason: impl Into<String>) -> (String, String) {
    (FIELD.to_string(), reason.into())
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

fn spline(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| mk(p)).collect(),
        },
    }
}

/// 細かい折れ線を、道のりで `n` 等分した点（両端を含む `n + 1` 個）にする。曲線の通過点にする。
/// 号や寸法が変わっても点の数が変わらない（グレーディングで同じ点どうしを結ぶため）
fn resample(dense: &[P], n: usize) -> Vec<P> {
    let mut cum = vec![0.0];
    for w in dense.windows(2) {
        cum.push(cum[cum.len() - 1] + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    let total = cum[cum.len() - 1];
    let mut out = vec![dense[0]];
    for k in 1..n {
        let s = total * k as f64 / n as f64;
        let i = cum.partition_point(|&c| c < s).clamp(1, dense.len() - 1);
        let l = cum[i] - cum[i - 1];
        let t = if l > 0.0 { (s - cum[i - 1]) / l } else { 0.0 };
        let (a, b) = (dense[i - 1], dense[i]);
        out.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
    }
    out.push(dense[dense.len() - 1]);
    out
}

/// 折れ線（y が単調でなくてもよい）の、高さ `y` での x（最初に見つかった辺）。
fn x_at(pts: &[P], y: f64) -> Option<f64> {
    pts.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        let (lo, hi) = (a.1.min(b.1), a.1.max(b.1));
        (y >= lo - 1e-9 && y <= hi + 1e-9 && hi - lo > 1e-12)
            .then(|| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
    })
}

/// 1 枚袖のひじの高さ（袖口の出来上がり線から、mm）: 袖丈の半分より `ELBOW_DROP` 下、
/// 袖下の長さの 0.3〜0.7 倍の間。袖の形でなければ `None`。
pub fn elbow_height(sleeve: &Piece) -> Option<f64> {
    let s = stitch(sleeve)?;
    let (hem, under, apex) = (s[0][0].1, s[1][0].1, s[1][3].1);
    let u = under - hem;
    (u > 0.0).then(|| ((apex - hem) / 2.0 - ELBOW_DROP).clamp(0.3 * u, 0.7 * u))
}

/// 1 枚袖の出来上がり線（袖下 2 点・袖山 7 点・袖下 2 点・袖口 2 点）。
fn stitch(sleeve: &Piece) -> Option<Vec<Vec<P>>> {
    let s: Vec<&Path> = sleeve
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .collect();
    let ok = s.len() == 4
        && matches!(&s[1].curve, Curve::Spline { pts } if pts.len() == 7)
        && [0usize, 2, 3]
            .iter()
            .all(|&i| matches!(&s[i].curve, Curve::Polyline { pts, .. } if pts.len() == 2));
    ok.then(|| s.into_iter().map(geom::control_points).collect())
}

/// 外袖・内袖の名前とラベル（英字, 日本語）。
pub struct Names<'a> {
    pub upper: (&'a str, &'a str, &'a str),
    pub under: (&'a str, &'a str, &'a str),
}

/// 1 枚袖（または同じ形の袖の裏地）`sleeve` を外袖と内袖に分ける。`elbow` はひじの高さ（袖口の出来上がり線から、mm）。
/// 外袖はもとの位置、内袖はその右に置く。
pub fn two_piece_sleeve(
    sleeve: &Piece,
    elbow: f64,
    names: &Names,
) -> Result<(Piece, Piece), (String, String)> {
    two_piece_sleeve_vent(sleeve, elbow, names, 0.0)
}

/// `two_piece_sleeve` に袖口のあき（あきみせ、仮の決め J-28〜J-31）を足したもの。`vent` はあきの長さ
/// （袖口の出来上がり線から、mm。0 でなし）。後ろの縫い目の袖口の側を、袖口とひじを結ぶ直線（折り山）にして、
/// その外へ `VENT_EXT` の持ち出しを外袖・内袖の両方に付ける（同じ形）。持ち出しは、縫い目のすぐ内の帯を
/// 折り山で折り返した形（下の辺は袖口の線を折り返した向き、上は 45°）。外袖は折り山で折って見返しに、
/// 内袖は伸ばしたまま下に重ねる。あき止まりの合印・折り山の線（外袖・内袖）と、飾りボタンの印（外袖）を足す。
pub fn two_piece_sleeve_vent(
    sleeve: &Piece,
    elbow: f64,
    names: &Names,
    vent: f64,
) -> Result<(Piece, Piece), (String, String)> {
    const SHAPE: &str = "2 枚袖はふつうの袖のときだけ作れます（フレア袖・カフス・パフスリーブ・袖口ゴムをやめてください）";
    let s = stitch(sleeve).ok_or_else(|| err(SHAPE))?;
    let (cl, fu, apex, bu, cr) = (s[0][0], s[1][0], s[1][3], s[1][6], s[2][1]);
    let hem = cl.1;
    let yb = fu.1;
    if (fu.1 - bu.1).abs() > 1e-6
        || (cl.1 - cr.1).abs() > 1e-6
        || !(fu.0 < apex.0 && apex.0 < bu.0 && cl.0 < cr.0 && hem < yb && yb < apex.1)
    {
        return Err(err(SHAPE));
    }
    if !(elbow.is_finite() && elbow > 20.0 && hem + elbow < yb - 20.0) {
        return Err(err(
            "袖下が短いので 2 枚袖を作れません（袖丈を長くしてください）",
        ));
    }
    // 切れ端の幅（前 a・後ろ b）と、切る線
    let (a, b) = (
        (apex.0 - fu.0) / 2.0 - SEAM_SHIFT,
        (bu.0 - apex.0) / 2.0 - SEAM_SHIFT,
    );
    // 縫い目 1 本あたりの、袖下から袖口までのすぼまり（1 枚袖の袖下線の半分）
    let (tf, tb) = ((cl.0 - fu.0) / 2.0, (bu.0 - cr.0) / 2.0);
    let under_cuff = a + b - tf - tb;
    if a < OFFCUT_MIN || b < OFFCUT_MIN || under_cuff < UNDER_CUFF_MIN - 1e-6 {
        return Err(err(format!(
            "袖が細いので 2 枚袖を作れません（内袖の袖口幅が {:.1} cm になります。袖口幅を {:.1} cm 以上にしてください）",
            under_cuff.max(0.0) / 10.0,
            ((cr.0 - cl.0) + 2.0 * (UNDER_CUFF_MIN - under_cuff)).max(0.0) / 10.0
        )));
    }
    let (xf, xb) = (fu.0 + a, bu.0 - b);
    let sm = geom::spline_points(&s[1], geom::PER);
    let n = sm.len() - 1;
    let mid = n / 2;
    let bad = || err("2 枚袖を作れません（袖山の線が思った形ではありません）");
    // 袖山を切る点: 前は袖下の側から最初に xf を越える所、後ろは袖下の側から最初に xb を下回る所
    let i_f = (1..=mid).find(|&i| sm[i].0 >= xf).ok_or_else(bad)?;
    let i_b = (mid..n).rev().find(|&i| sm[i].0 <= xb).ok_or_else(bad)?;
    let cut = |p: P, q: P, x: f64| -> P {
        let k = if (q.0 - p.0).abs() > 1e-12 {
            (x - p.0) / (q.0 - p.0)
        } else {
            0.0
        };
        (x, p.1 + k * (q.1 - p.1))
    };
    let top_f = cut(sm[i_f - 1], sm[i_f], xf);
    let top_b = cut(sm[i_b + 1], sm[i_b], xb);
    if top_f.1 <= yb || top_b.1 <= yb {
        return Err(bad());
    }
    // ---- 袖山: 外袖（切った点の間）、内袖（切れ端を切った線で裏返す。後ろは袖下の点 v に合わせて寄せる）
    // 通過点の数はいつも同じ（外袖は頂点の前後を CAP_PARTS 等分ずつ、内袖の上の線は ARC_PARTS 等分）
    let mut front: Vec<P> = vec![top_f];
    front.extend_from_slice(&sm[i_f..=mid]);
    let mut back: Vec<P> = sm[mid..=i_b].to_vec();
    back.push(top_b);
    let mut cap = resample(&front, CAP_PARTS);
    cap.extend_from_slice(&resample(&back, CAP_PARTS)[1..]);
    let v = (2.0 * xf - fu.0, yb);
    let t = v.0 - (2.0 * xb - bu.0);
    let mut dense: Vec<P> = vec![top_f];
    dense.extend((0..i_f).rev().map(|i| (2.0 * xf - sm[i].0, sm[i].1)));
    let arc_f = resample(&dense, ARC_PARTS);
    let mut dense: Vec<P> = ((i_b + 1)..=n)
        .rev()
        .map(|i| (2.0 * xb - sm[i].0 + t, sm[i].1))
        .collect();
    dense.push((xb + t, top_b.1));
    let arc_b = resample(&dense, ARC_PARTS);
    // ---- 縫い目（袖口 → 上）: 袖口・前腕の中ほど・ひじ（後ろへ ELBOW_BEND）・上腕の中ほど・袖下の高さ（切った線の上）・袖山を切った点
    let ye = hem + elbow;
    let seam = |x: f64, taper: f64, top: P| -> Vec<P> {
        let on = |y: f64| x + taper * (yb - y) / (yb - hem);
        let (h, e) = ((on(hem), hem), (on(ye) + ELBOW_BEND, ye));
        let m = ((h.0 + e.0) / 2.0, (h.1 + e.1) / 2.0);
        // 袖下の高さから上は切った線の上。袖山を切った点が袖下の高さに近いときは、袖下の高さの点の代わりにひじとの中ほどを通す
        let mut v = vec![h, m, e];
        if top.1 - yb >= 15.0 {
            // ひじと袖下の高さの中ほどにも点を置く（上腕で線が外へふくらまないように）
            v.extend([((e.0 + x) / 2.0, (e.1 + yb) / 2.0), (x, yb)]);
        } else {
            let at = |k: f64| (e.0 + (top.0 - e.0) * k, e.1 + (top.1 - e.1) * k);
            v.extend([at(1.0 / 3.0), at(2.0 / 3.0)]);
        }
        v.push(top);
        // 点の数はいつも 6（袖ぐりの 4・袖山の 7 と取り違えない）
        v
    };
    let seam_f = seam(xf, tf, top_f);
    let seam_b_up = seam(xb, -tb, top_b);
    let seam_b: Vec<P> = seam_b_up.iter().rev().copied().collect();
    // ---- 袖口のあき: 後ろの縫い目の袖口の点 h とひじの点を結ぶ直線の上に、あき止まり t を置く。
    // 縫い目の曲線は t から上（点の数は 6 のまま。袖口の点の代わりに t、前腕の中ほどは t とひじの中ほど）
    struct Vent {
        /// あき止まり・45° の角・持ち出しの下の角（出来上がり）・その折り代の角（もとの位置の外袖の座標）。
        /// 折り代の角は、折り代がなければ下の角と同じ
        t: P,
        q1: P,
        q2: P,
        q3: P,
        /// 折り山の向き（上へ）と、外への向き
        u: P,
        n: P,
    }
    let mut seam_b_up = seam_b_up;
    let h_b = seam_b_up[0];
    let vent_len = vent;
    let vent = if vent != 0.0 {
        let max = (elbow - ELBOW_NOTCH_GAP - VENT_ELBOW_GAP).min(VENT_RANGE.1);
        if !vent.is_finite() || !(VENT_RANGE.0..=max).contains(&vent) {
            return Err((
                VENT_FIELD.to_string(),
                if max < VENT_RANGE.0 {
                    "袖が短いので袖口のあきを作れません（0 にするか、袖丈を長くしてください）"
                        .to_string()
                } else {
                    format!(
                        "袖口のあきの長さは 0（なし）か {:.0}〜{:.1} cm（ひじの合印の 2 cm 下まで）にしてください",
                        VENT_RANGE.0 / 10.0,
                        max / 10.0
                    )
                },
            ));
        }
        let e = seam_b_up[2];
        let l = (e.0 - h_b.0).hypot(e.1 - h_b.1);
        let u = ((e.0 - h_b.0) / l, (e.1 - h_b.1) / l);
        let n = (u.1, -u.0);
        let w = VENT_EXT;
        let along = |p: P, k: f64| (p.0 + k * u.0, p.1 + k * u.1);
        let t = along(h_b, vent / u.1);
        seam_b_up[0] = t;
        seam_b_up[1] = ((t.0 + e.0) / 2.0, (t.1 + e.1) / 2.0);
        let q1 = along((t.0 + w * n.0, t.1 + w * n.1), -w);
        // 下の角: 縫い目から w 内の線と袖口の線の交点を、折り山で折り返した点
        let q2 = along((h_b.0 + w * n.0, h_b.1 + w * n.1), -w * u.0 / u.1);
        Some(Vent {
            t,
            q1,
            q2,
            q3: q2,
            u,
            n,
        })
    } else {
        None
    };
    let seam_b: Vec<P> = if vent.is_some() {
        seam_b_up.iter().rev().copied().collect()
    } else {
        seam_b
    };
    let (sf, sb) = (
        geom::spline_points(&seam_f, geom::PER),
        geom::spline_points(&seam_b_up, geom::PER),
    );
    // 折り代（縫い代の元線が出来上がり線より下がっている分）。縫い目は袖口の線で折り返した向きに伸ばす
    let low = sleeve
        .paths
        .iter()
        .filter(|q| q.role == Role::AllowanceBase)
        .flat_map(geom::control_points)
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    let drop = if low.is_finite() { hem - low } else { 0.0 };
    let ext = if drop > 1e-6 {
        // あきがあるとき、後ろの縫い目の袖口の側は直線（折り山）なので、その線の上で測る
        let back_x = match &vent {
            Some(v) => Some(h_b.0 + drop * v.u.0 / v.u.1),
            None => x_at(&sb, hem + drop),
        };
        let (Some(f), Some(b)) = (x_at(&sf, hem + drop), back_x) else {
            return Err(err(
                "袖口の折り代が長すぎて 2 枚袖を作れません（袖口の折り代を短くしてください）",
            ));
        };
        Some(((f, hem - drop), (b, hem - drop)))
    } else {
        None
    };
    // 持ち出しの折り代: 縫い目の折り代（袖口の線で折り返した向き）と同じ向き・同じ深さで、下の角から平行に下ろす
    let vent = vent.map(|mut v| {
        if let Some((_, eb)) = ext {
            v.q3 = (v.q2.0 + eb.0 - h_b.0, v.q2.1 + eb.1 - h_b.1);
        }
        v
    });
    let shift = |v: &[P], dx: f64| -> Vec<P> { v.iter().map(|q| (q.0 + dx, q.1)).collect() };
    // 出来上がり線と縫い代の元線。`tops` は上の線（袖山）、`dx_b` は後ろの縫い目の寄せ、`dx` はパーツの移動
    let outline = |tops: &[Vec<P>], dx_b: f64, dx: f64| -> Vec<Path> {
        let (hf, hb) = (seam_f[0], (h_b.0 + dx_b, hem));
        let mut out = Vec::new();
        for role in [Role::Stitch, Role::AllowanceBase] {
            let e = ext.filter(|_| role == Role::AllowanceBase);
            // 袖口の線を最初に引く（1 枚袖と同じ決まり）
            if let Some((ef, eb)) = e {
                let eb = (eb.0 + dx_b, eb.1);
                out.push(poly(role, &shift(&[eb, ef], dx)));
                out.push(poly(role, &shift(&[ef, hf], dx)));
            }
            out.push(spline(role, &shift(&seam_f, dx)));
            for top in tops {
                out.push(spline(role, &shift(top, dx)));
            }
            out.push(spline(role, &shift(&seam_b, dx_b + dx)));
            // 袖口のあきの持ち出し（あき止まり → 45° の角 → 下の角 → …）
            if let Some(v) = &vent {
                let mut ring = vec![v.t, v.q1, v.q2];
                match e {
                    Some((_, eb)) => ring.extend([v.q3, eb]),
                    None => ring.push(h_b),
                }
                out.push(poly(role, &shift(&ring, dx_b + dx)));
                if e.is_none() {
                    out.push(poly(role, &shift(&[hb, hf], dx)));
                }
                continue;
            }
            match e {
                Some((_, eb)) => out.push(poly(role, &shift(&[hb, (eb.0 + dx_b, eb.1)], dx))),
                None => out.push(poly(role, &shift(&[hb, hf], dx))),
            }
        }
        out
    };
    let mut upper = outline(std::slice::from_ref(&cap), 0.0, 0.0);
    // 内袖はもとの位置（外袖に重ねた形）で作ってから右へ
    let vent_pts: Vec<P> = vent.iter().flat_map(|v| [v.q1, v.q2, v.q3]).collect();
    let max_x = sf
        .iter()
        .chain(&sb)
        .chain(&geom::spline_points(&cap, geom::PER))
        .chain(&vent_pts)
        .map(|q| q.0)
        .fold(f64::MIN, f64::max);
    let min_x = sf.iter().map(|q| q.0).fold(xf, f64::min);
    let dx = max_x - min_x + GAP;
    let mut under = outline(&[arc_f.clone(), arc_b.clone()], t, dx);
    // ---- 合印
    let notch = |a: P, b: P, dx: f64| poly(Role::Notch, &shift(&[a, b], dx));
    // もとの合印: 切った線の間は外袖、外は裏返して内袖へ
    for q in sleeve.paths.iter().filter(|q| q.role == Role::Notch) {
        let c = geom::control_points(q);
        let Some(&base) = c.first() else { continue };
        if base.0 < xf {
            let m: Vec<P> = c.iter().map(|q| (2.0 * xf - q.0, q.1)).collect();
            under.push(poly(Role::Notch, &shift(&m, dx)));
        } else if base.0 > xb {
            let m: Vec<P> = c.iter().map(|q| (2.0 * xb - q.0 + t, q.1)).collect();
            under.push(poly(Role::Notch, &shift(&m, dx)));
        } else {
            upper.push(q.clone());
        }
    }
    // 内袖の袖下の点（身頃の脇の縫い目に合わせる）
    under.push(notch((v.0, v.1 - 0.1), (v.0, v.1 - 5.1), dx));
    // ひじ: 前の縫い目に 1 本、後ろの縫い目に 2 本（外袖・内袖とも同じ高さ）
    let ye_at = |v: &[P]| v.iter().copied().find(|q| (q.1 - ye).abs() < 1e-9);
    let (Some(ef), Some(eb)) = (ye_at(&seam_f), ye_at(&seam_b_up)) else {
        return Err(bad());
    };
    let eb2 = (
        x_at(&sb, ye - ELBOW_NOTCH_GAP).unwrap_or(eb.0),
        ye - ELBOW_NOTCH_GAP,
    );
    upper.push(notch((ef.0 + 0.1, ef.1), (ef.0 + 5.1, ef.1), 0.0));
    under.push(notch((ef.0 + 0.1, ef.1), (ef.0 + 5.1, ef.1), dx));
    for e in [eb, eb2] {
        upper.push(notch((e.0 - 0.1, e.1), (e.0 - 5.1, e.1), 0.0));
        under.push(notch((e.0 - 0.1, e.1), (e.0 - 5.1, e.1), dx + t));
    }
    // ---- 袖口のあき: あき止まりの合印（内へ 5 mm）と折り山の線（外袖・内袖）、飾りボタンの印（外袖、十字 6 mm）
    if let Some(v) = &vent {
        let at = |p: P, a: f64, b: f64| (p.0 + a * v.u.0 + b * v.n.0, p.1 + a * v.u.1 + b * v.n.1);
        for (paths, d) in [(&mut upper, 0.0), (&mut under, dx + t)] {
            paths.push(notch(at(v.t, 0.0, -0.1), at(v.t, 0.0, -5.1), d));
            paths.push(poly(Role::Dart, &shift(&[v.t, h_b], d)));
        }
        for k in 0..vent_buttons(vent_len) {
            let c = at(
                h_b,
                (VENT_BUTTON_FIRST + VENT_BUTTON_PITCH * k as f64) / v.u.1,
                -VENT_BUTTON_IN,
            );
            upper.push(notch(at(c, -3.0, 0.0), at(c, 3.0, 0.0), 0.0));
            upper.push(notch(at(c, 0.0, -3.0), at(c, 0.0, 3.0), 0.0));
        }
    }
    // ---- 地の目線: 外袖はもとの線、内袖は袖口の中央と袖下の点の間を縦に
    let grain: Vec<P> = sleeve
        .paths
        .iter()
        .find(|q| q.role == Role::Grain)
        .map(geom::control_points)
        .unwrap_or_else(|| vec![(apex.0, hem + 50.0), (apex.0, apex.1 - 50.0)]);
    upper.push(poly(Role::Grain, &grain));
    let gx = ((seam_f[0].0 + h_b.0 + t) / 2.0 + v.0) / 2.0;
    let g0 = grain.iter().map(|q| q.1).fold(f64::MAX, f64::min);
    let g1 = (yb - 30.0).max(g0 + 50.0);
    under.push(notch((gx, g0), (gx, g1), dx));
    if let Some(Path { role, .. }) = under.last_mut() {
        *role = Role::Grain;
    }
    // ---- ラベル: もとのラベル（名前と芯の印）をパーツの中央へ
    let labels = |cx: f64, en: &str, ja: &str| -> Vec<Label> {
        let x0 = sleeve.labels.first().map_or(cx, |l| l.at.x.value);
        sleeve
            .labels
            .iter()
            .enumerate()
            .map(|(i, l)| Label {
                at: mk((l.at.x.value - x0 + cx, l.at.y.value)),
                text_en: if i == 0 { en.into() } else { l.text_en.clone() },
                text_ja: if i == 0 { ja.into() } else { l.text_ja.clone() },
                height: l.height,
            })
            .collect()
    };
    let up = Piece {
        name: names.upper.0.into(),
        paths: upper,
        labels: labels((xf + xb) / 2.0, names.upper.1, names.upper.2),
        outside: sleeve.outside,
    };
    let un = Piece {
        name: names.under.0.into(),
        paths: under,
        labels: labels(gx + dx, names.under.1, names.under.2),
        outside: (gx + dx, sleeve.outside.1),
    };
    for p in [&up, &un] {
        if geom::self_intersects(&geom::contour(p, Role::Stitch, geom::PER))
            || geom::self_intersects(&geom::contour(p, Role::AllowanceBase, geom::PER))
        {
            return Err(if vent.is_some() {
                (
                    VENT_FIELD.to_string(),
                    "袖口のあきの線が交わります（袖口のあきを短くするか、袖口幅を広くしてください）"
                        .to_string(),
                )
            } else {
                err("2 枚袖の線が交わります（袖口幅を広くするか、袖口の折り代を短くしてください）")
            });
        }
    }
    Ok((up, un))
}
