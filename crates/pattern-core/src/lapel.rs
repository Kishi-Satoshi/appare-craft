//! テーラードカラー（ラペルと上衿、独自定義、ブラウザ版用。仮の決め J-32〜J-46）。
//!
//! 持ち出しつきの前身頃（衿なし）の前端と衿ぐりを作り替える。考え方:
//! - 折り返り線: 前端の「折り返り止まり」から、肩線を首の側へ `ROLL_IN` 延ばした点へ引く直線。
//! - 折り返り線に沿った座標 (t, n) で形を決める（t は肩の側の端から折り返り止まりへ、n は折り返り線から前端の外へ）。
//!   身頃の大きさが変わっても、折り返り線のまわりの形は同じになる。
//! - 衿の付け線: 首の横の点から折り返り線に平行に `GORGE_DEPTH` 下がった点（ゴージの角）まで。そこから
//!   ゴージ線が折り返り線を横切ってラペルの先（幅 `LAPEL_WIDTH`）へまっすぐ出る。
//! - 刻み: ゴージ線の上、ラペルの先から `NOTCH` 手前で衿が終わる。
//! - 身頃の輪郭の並び（`outline`）は変えない: 前端線 = 前端の裾 → 折り返り止まり → ラペルの外回り → ラペルの先 → 衿の終わり、
//!   衿ぐり = 衿の終わり → ゴージの角 → 首の横（折れ線）。
//! - 衿は後ろ中心を縦にした右半分（表衿は後ろ中心が輪、裏衿は後ろ中心ではぐ。J-38・J-39）。線は左右つないだ形で決める。付け線の後ろは長さが後ろ衿ぐりの円弧で、首の横で折り返り線に平行、
//!   後ろ中心までに向きが `tilt()` だけ肩の側へ倒れる（外回りが、衿腰と衿幅の差の 1/4 円の分だけ長くなる角度）。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::outline;

/// 衿腰（後ろ中心で立つ高さ、mm）。
pub const STAND: f64 = 25.0;
/// 衿幅（後ろ中心で折り返って見える幅、mm）。
pub const FALL: f64 = 40.0;
/// 折り返り線の上の端: 首の横の点から肩線を首の側へ延ばす長さ（衿腰 − 5、mm）。
pub const ROLL_IN: f64 = 20.0;
/// 首の横の点からゴージの角まで（折り返り線に平行、mm）。
pub const GORGE_DEPTH: f64 = 40.0;
/// ゴージ線がラペルの先へ向かって下がる分（折り返り線に沿って、mm）。
pub const GORGE_DROP: f64 = 30.0;
/// ラペルの幅の既定（折り返り線からラペルの先まで直角に、mm）。
pub const LAPEL_WIDTH: f64 = 75.0;
/// ラペルの幅の範囲（mm、J-44）。
pub const LAPEL_WIDTH_RANGE: (f64, f64) = (55.0, 95.0);
/// ボタンの型（J-43）のボタンの間隔（mm）。ウエストの前中心をまん中にして並べる。
pub const BUTTON_PITCH: f64 = 100.0;
/// ボタンの型で選べるボタンの数の上限（1〜3 個）。
pub const STYLE_BUTTONS_MAX: usize = 3;
/// ボタンの型で、いちばん下のボタンから裾の出来上がり線までに残す長さ（mm）。
pub const BUTTON_ABOVE_HEM: f64 = 60.0;
/// ラペルの先から衿の終わりまで（ゴージ線の上、mm）。
pub const NOTCH: f64 = 35.0;
/// 衿の前の端の長さ（衿の終わりから衿先まで、mm）。
pub const COLLAR_END: f64 = 32.0;
/// 刻みの開き（ラペルの上の辺と衿の前の端のあいだの角度）。
const NOTCH_ANGLE_DEG: f64 = 70.0;
/// ラペルの外回りのふくらみ（折り返り止まりとラペルの先を結ぶ直線から外へ、mm）。
const LAPEL_BULGE: f64 = 7.0;
/// 折り返り止まりから 1 個目のボタンまで（mm）。
pub const BREAK_ABOVE_BUTTON: f64 = 15.0;
/// 表衿の返りの分: 表衿の外回りを裏衿より外へ出す長さ（mm、J-38）。
pub const TURN_COLLAR: f64 = 3.0;
/// ラペルの返りの分: 前見返しのラペルの外回りを身頃より外へ出す長さ（mm、J-40）。
pub const TURN_LAPEL: f64 = 2.0;
/// ラペルの返りの分を、折り返り止まりから 0 → `TURN_LAPEL` に増やす長さ（mm）。
pub const TURN_RAMP: f64 = 40.0;
/// 裏衿の地の目線（バイアス）の長さ（mm）。
const BIAS_GRAIN: f64 = 50.0;
/// 衿の首の横の合印の長さ（mm）。
const SNP_NOTCH: f64 = 5.0;
/// 衿の半身の線の通過点: 左右つないだ線の 1 区間を 20 に分けた点の番号（後ろ中心が 0、元の通過点が 20・40）。
/// 後ろ中心のすぐ隣に 1 点置いて、線が後ろ中心に直角に入るようにする。
const HALF_AT: [usize; 6] = [0, 2, 10, 20, 30, 40];
/// 折り返り線の長さの下限: ゴージ線が折り返り線を横切る点から折り返り止まりまで（mm）。
const ROLL_MIN: f64 = 100.0;

/// 作り替えた前身頃のラペルまわりの点（前身頃の座標）。
#[derive(Debug, Clone, PartialEq)]
pub struct Lapel {
    /// 折り返り止まり（前端の上）。
    pub brk: P,
    /// 折り返り線がゴージ線を横切る点（身頃に描く折り返り線の上の端）。
    pub roll_top: P,
    /// 首の横の点。
    pub snp: P,
    /// ゴージの角。
    pub gorge: P,
    /// 衿の終わり（刻みの奥）。
    pub notch: P,
    /// ラペルの先。
    pub peak: P,
    /// 元の衿ぐりの前中心の点（見返しの内側の線の高さの基準）。
    pub cf_neck: P,
    /// 折り返り線の座標: 原点（肩線を延ばした点）、t の向き、n の向き。
    origin: P,
    d: P,
    n: P,
}

fn err(r: impl Into<String>) -> (String, String) {
    ("tailored_collar".to_string(), r.into())
}

fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| pt(p)).collect(),
            closed: false,
        },
    }
}

fn spl(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| pt(p)).collect(),
        },
    }
}

impl Lapel {
    /// 折り返り線の座標 (t, n) → 前身頃の座標。
    fn at(&self, f: P) -> P {
        (
            self.origin.0 + f.0 * self.d.0 + f.1 * self.n.0,
            self.origin.1 + f.0 * self.d.1 + f.1 * self.n.1,
        )
    }

    /// 前身頃の座標 → 折り返り線の座標 (t, n)。
    fn frame(&self, p: P) -> P {
        let v = (p.0 - self.origin.0, p.1 - self.origin.1);
        (
            v.0 * self.d.0 + v.1 * self.d.1,
            v.0 * self.n.0 + v.1 * self.n.1,
        )
    }

    /// 前身頃の衿の付け線（衿の終わり → ゴージの角 → 首の横）の長さ。
    pub fn front_neck_length(&self) -> f64 {
        geom::length(&[self.notch, self.gorge, self.snp])
    }
}

/// 折り返したラペルの形（J-45）: ラペルつきの前身頃（`tailored_front` のあと）の前端線のうち、折り返り線より外の部分を
/// 折り返り線で身頃の側へ写した多角形（折り返り止まり → 外回り → ラペルの先 → 衿の終わり → 折り返り線の上の端）。
/// 折り返り線（前端線の上の点から始まる長い合印）がなければ `None`。
pub fn folded_lapel(front: &Piece) -> Option<Vec<P>> {
    let edge = geom::control_points(front.paths.iter().find(|p| p.role == Role::Stitch)?);
    let same = |a: P, b: P| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    let (brk, top) = front.paths.iter().find_map(|p| {
        let c = geom::control_points(p);
        (p.role == Role::Notch
            && c.len() == 2
            && (c[1].0 - c[0].0).hypot(c[1].1 - c[0].1) > 50.0
            && edge.iter().skip(1).any(|&e| same(e, c[0])))
        .then(|| (c[0], c[1]))
    })?;
    let rl = (top.0 - brk.0).hypot(top.1 - brk.1);
    let d = ((top.0 - brk.0) / rl, (top.1 - brk.1) / rl);
    let at = edge.iter().position(|&e| same(e, brk))?;
    let mut v: Vec<P> = edge[at..]
        .iter()
        .map(|&p| {
            // 折り返り線に写す: 線に沿った成分はそのまま、直角の成分の符号を変える
            let r = (p.0 - brk.0, p.1 - brk.1);
            let t = r.0 * d.0 + r.1 * d.1;
            (2.0 * (brk.0 + t * d.0) - p.0, 2.0 * (brk.1 + t * d.1) - p.1)
        })
        .collect();
    v.push(top);
    Some(v)
}

/// 衿の付け線の後ろ（円弧）で向きが変わる角度（ラジアン）。
/// 外回りが (衿幅 − 衿腰) の 1/4 円の分だけ長くなる角度: π/2 × (衿幅 − 衿腰) / (衿幅 + 衿腰)。
pub fn tilt() -> f64 {
    std::f64::consts::FRAC_PI_2 * (FALL - STAND) / (FALL + STAND)
}

/// ボタンの型（J-43）のボタンの高さ（上から、前身頃の座標）。`waist_y` はウエストの前中心の高さ。
/// ウエストをまん中に `BUTTON_PITCH` おき: 1 個 = ウエスト、2 個 = ±5 cm、3 個 = +10・0・−10 cm。
pub fn style_button_heights(style: usize, waist_y: f64) -> Vec<f64> {
    let top = waist_y + BUTTON_PITCH * (style.max(1) - 1) as f64 / 2.0;
    (0..style.max(1))
        .map(|k| top - BUTTON_PITCH * k as f64)
        .collect()
}

/// ボタン位置の印（ボタン穴の線: 前中心の外 2 mm から内へ 12 mm の横線）かどうか。
fn is_button_mark(p: &Path) -> bool {
    let c = geom::control_points(p);
    p.role == Role::Notch
        && c.len() == 2
        && (c[0].0 + 2.0).abs() < 1e-6
        && (c[1].0 - 10.0).abs() < 1e-6
        && (c[0].1 - c[1].1).abs() < 1e-9
}

/// 前身頃のボタン位置の印を、高さ `ys` の印に置き換える（線の並びの同じ所に入れる）。
/// 置き換える印がなければ何もしないで `false`。
pub fn set_buttons(front: &mut Piece, ys: &[f64]) -> bool {
    let Some(at) = front.paths.iter().position(is_button_mark) else {
        return false;
    };
    front.paths.retain(|p| !is_button_mark(p));
    let marks = ys
        .iter()
        .map(|&y| poly(Role::Notch, &[(-2.0, y), (10.0, y)]));
    front.paths.splice(at..at, marks);
    true
}

/// 持ち出しつきの前身頃 `front`（衿なし）にラペルを付ける。`break_y` は折り返り止まりの高さ（前身頃の座標）、
/// `width` はラペルの幅（折り返り線からラペルの先まで直角に。既定は `LAPEL_WIDTH`）。
/// 前端線と衿ぐり（出来上がり線と縫い代の元線）を作り替え、衿ぐりの前中心の合印を外し、折り返り線を足す。
pub fn tailored_front(
    front: &mut Piece,
    break_y: f64,
    width: f64,
) -> Result<Lapel, (String, String)> {
    if !width.is_finite() || !(LAPEL_WIDTH_RANGE.0..=LAPEL_WIDTH_RANGE.1).contains(&width) {
        return Err((
            "lapel_width".to_string(),
            format!(
                "ラペルの幅は {}〜{} cm にしてください",
                LAPEL_WIDTH_RANGE.0 / 10.0,
                LAPEL_WIDTH_RANGE.1 / 10.0
            ),
        ));
    }
    let mut work = front.clone();
    let l = tailored_front_in(&mut work, break_y, width)?;
    *front = work;
    Ok(l)
}

fn tailored_front_in(
    front: &mut Piece,
    break_y: f64,
    width: f64,
) -> Result<Lapel, (String, String)> {
    let (edge, neck, sh) = {
        let Some(ol) = outline::body_outline(front, Role::Stitch) else {
            return Err(err("前身頃の線が足りません"));
        };
        if !matches!(ol.neck.curve, Curve::Spline { .. }) {
            return Err(err("テーラードカラーは丸い衿ぐりの身頃にだけ付けられます"));
        }
        (
            geom::control_points(ol.center),
            geom::control_points(ol.neck),
            geom::control_points(ol.shoulder),
        )
    };
    if edge.len() != 3 || neck.len() != 3 || sh.len() != 2 || edge[0].0 >= edge[2].0 {
        return Err(err(
            "テーラードカラーには前あきの持ち出しが要ります（持ち出しを入れてください）",
        ));
    }
    let (bottom, cf_neck, snp, sp) = (edge[0], edge[2], sh[0], sh[1]);
    if !break_y.is_finite() || break_y <= bottom.1 + 50.0 || break_y >= cf_neck.1 - 20.0 {
        return Err(err(
            "折り返り止まりが衿ぐりか裾に近すぎて、ラペルを作れません",
        ));
    }
    let brk = (bottom.0, break_y);
    let sl = (sp.0 - snp.0).hypot(sp.1 - snp.1);
    let u = ((sp.0 - snp.0) / sl, (sp.1 - snp.1) / sl);
    let origin = (snp.0 - ROLL_IN * u.0, snp.1 - ROLL_IN * u.1);
    let rl = (brk.0 - origin.0).hypot(brk.1 - origin.1);
    let d = ((brk.0 - origin.0) / rl, (brk.1 - origin.1) / rl);
    // n は前端の外（x の負の側）へ
    let n = if d.1 < 0.0 { (d.1, -d.0) } else { (-d.1, d.0) };
    let mut l = Lapel {
        brk,
        roll_top: origin,
        snp,
        gorge: snp,
        notch: snp,
        peak: snp,
        cf_neck,
        origin,
        d,
        n,
    };
    let s = l.frame(snp);
    let g = (s.0 + GORGE_DEPTH, s.1);
    let peak = (g.0 + GORGE_DROP, width);
    let gl = (peak.0 - g.0).hypot(peak.1 - g.1);
    let gu = ((peak.0 - g.0) / gl, (peak.1 - g.1) / gl);
    let notch = (peak.0 - NOTCH * gu.0, peak.1 - NOTCH * gu.1);
    // ゴージ線が折り返り線（n = 0）を横切る t
    let cross = g.0 + (peak.0 - g.0) * (-g.1) / (peak.1 - g.1);
    if s.1 >= -5.0 || notch.1 <= 10.0 || rl - cross < ROLL_MIN {
        return Err(err(
            "折り返り線が短すぎて、ラペルを作れません（丈か持ち出しを確かめてください）",
        ));
    }
    l.gorge = l.at(g);
    l.peak = l.at(peak);
    l.notch = l.at(notch);
    l.roll_top = l.at((cross, 0.0));
    // ラペルの外回り: 折り返り止まりで前端になじませ（前端の下の 2 点を通過点に足す）、まん中を外へふくらませる
    let (b, pk) = (l.brk, l.peak);
    let cl = (pk.0 - b.0).hypot(pk.1 - b.1);
    let out = (-(pk.1 - b.1) / cl, (pk.0 - b.0) / cl);
    let out = if out.0 * n.0 + out.1 * n.1 < 0.0 {
        (-out.0, -out.1)
    } else {
        out
    };
    let mid = (
        b.0 + 0.5 * (pk.0 - b.0) + LAPEL_BULGE * out.0,
        b.1 + 0.5 * (pk.1 - b.1) + LAPEL_BULGE * out.1,
    );
    const PER: usize = 6;
    let lead = 0.25 * cl;
    let curve = geom::spline_points(
        &[(b.0, b.1 - 2.0 * lead), (b.0, b.1 - lead), b, mid, pk],
        PER,
    );
    let lapel_edge = &curve[2 * PER..];
    for role in [Role::Stitch, Role::AllowanceBase] {
        let idx: Vec<usize> = front
            .paths
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == role)
            .map(|(k, _)| k)
            .take(2)
            .collect();
        let [ke, kn] = idx[..] else {
            return Err(err("前身頃の線が足りません"));
        };
        let low = geom::control_points(&front.paths[ke])[0];
        let mut e = vec![low];
        e.extend(lapel_edge.iter().copied());
        e.push(l.notch);
        front.paths[ke] = poly(role, &e);
        front.paths[kn] = poly(role, &[l.notch, l.gorge, l.snp]);
    }
    let ring = geom::contour(front, Role::Stitch, geom::PER);
    if geom::self_intersects(&ring) {
        return Err(err(
            "ラペルの線が身頃の線と交わります（持ち出しか丈を確かめてください）",
        ));
    }
    // 衿ぐりの前中心の合印（前中心から 5 mm 下へ）はラペルの中になるので外す
    front.paths.retain(|p| {
        let c = geom::control_points(p);
        !(p.role == Role::Notch
            && c.len() == 2
            && (c[0].0 - cf_neck.0).abs() < 1e-6
            && (c[0].1 - cf_neck.1).abs() < 1e-6)
    });
    front.paths.push(poly(Role::Notch, &[l.brk, l.roll_top]));
    let lab = l.at((0.5 * (cross + rl), -14.0));
    front.labels.push(Label {
        at: pt(lab),
        text_en: "ROLL LINE".into(),
        text_ja: "折り返り線".into(),
        height: 4.0,
    });
    Ok(l)
}

/// 衿の右半分の元の点（左右つないだ線の通過点。後ろ中心が x = 0、付け線の後ろ中心が原点、y は外回りの側）。
struct Half {
    /// 付け線の後ろ（後ろ中心 → 首の横）: 長さが後ろ衿ぐり、向きが `tilt()` だけ変わる円弧の上の点。
    arc: Vec<P>,
    /// 外回りの通過点（後ろ中心、後ろのまん中）。
    outer: [P; 2],
    /// ゴージの角、衿の終わり（刻みの奥）、衿先。
    gorge: P,
    notch: P,
    tip: P,
    /// 折り返り線が首の横の高さ・ゴージ線を通る点。
    roll_snp: P,
    roll_end: P,
}

fn mir(p: P) -> P {
    (-p.0, p.1)
}

fn full(half: &[P]) -> Vec<P> {
    let mut v: Vec<P> = half.iter().skip(1).rev().map(|&p| mir(p)).collect();
    v.extend(half.iter().copied());
    v
}

/// 付け線の後ろを円弧にした衿の右半分。円弧の終わり（首の横）で、付け線は折り返り線に平行（ゴージの角へまっすぐ）。
fn half(l: &Lapel, back_neck: f64) -> Half {
    let th = tilt();
    let r = back_neck / th;
    // 中心 (0, −r)、半径 r + k の円の、後ろ中心から角度 a の点
    let on = |a: f64, k: f64| ((r + k) * a.sin(), -r + (r + k) * a.cos());
    let snp = on(th, 0.0);
    let (c, sn) = (th.cos(), th.sin());
    let f_snp = l.frame(l.snp);
    // 折り返り線の座標 (t, n) → 衿の座標: 首の横で t は付け線の向き (cos, −sin)、n は外回りの向き (sin, cos)
    let to = |p: P| {
        let f = l.frame(p);
        let (dt, dn) = (f.0 - f_snp.0, f.1 - f_snp.1);
        (snp.0 + dt * c + dn * sn, snp.1 - dt * sn + dn * c)
    };
    let (nt, pk) = (to(l.notch), to(l.peak));
    // 衿の前の端: ラペルの上の辺（衿の終わり → ラペルの先）から刻みの開きだけ回した向き
    let a = (pk.1 - nt.1).atan2(pk.0 - nt.0) + NOTCH_ANGLE_DEG.to_radians();
    Half {
        arc: vec![(0.0, 0.0), on(th / 2.0, 0.0), snp],
        outer: [(0.0, STAND + FALL), on(th / 2.0, STAND + FALL)],
        gorge: to(l.gorge),
        notch: nt,
        tip: (nt.0 + COLLAR_END * a.cos(), nt.1 + COLLAR_END * a.sin()),
        roll_snp: to(l.at((f_snp.0, 0.0))),
        roll_end: to(l.roll_top),
    }
}

/// 衿の右半分の線の通過点（後ろ中心が x = 0、付け線の後ろ中心が原点）。
struct HalfLines {
    /// 付け線の後ろ（後ろ中心 → 首の横）。
    arc: Vec<P>,
    /// 首の横 → ゴージの角 → 衿の終わり → 衿先。
    front: [P; 4],
    /// 外回り（衿先 → 後ろ中心）。
    outer: Vec<P>,
    /// 後ろ中心の幅（付け線から外回りまで）。
    width: f64,
    /// 折り返り線（後ろ中心 → ゴージ線の上、折れ線）。
    roll: Vec<P>,
}

/// 左右つないだ線（通過点 `full_pts`、まん中が後ろ中心）の右半分を、半身の通過点にする。
/// 半身だけで引くと後ろ中心で線が直角にならないので、左右つないだ線の上の点を `HALF_AT` の所で取る。
fn right_half(full_pts: &[P]) -> Vec<P> {
    let v = geom::spline_points(full_pts, 20);
    let c = v.len() / 2;
    let mut h: Vec<P> = HALF_AT.iter().map(|&k| v[c + k]).collect();
    h[0].0 = 0.0;
    h
}

/// 衿の右半分の線。`turn` は外回りを外へ出す分（表衿の返りの分、裏衿は 0）。
/// 付け線と衿の終わりまでの点は `turn` で変わらない。衿先は外回りに直角に `turn` 出す（外回りが平行に出て、衿の前の端も少し長くなる）。
fn half_lines(l: &Lapel, back_neck: f64, turn: f64) -> HalfLines {
    let h = half(l, back_neck);
    let snp = h.arc[h.arc.len() - 1];
    let w = STAND + FALL;
    let th = tilt();
    let r = back_neck / th;
    let mid = |k: f64| ((r + k) * (th / 2.0).sin(), -r + (r + k) * (th / 2.0).cos());
    // 外回りの衿先での向き（裏衿の線で測る）から、外への向きを出す
    let base = geom::spline_points(&[h.outer[0], h.outer[1], h.tip], 48);
    let (p, q) = (base[base.len() - 2], base[base.len() - 1]);
    let tl = (q.0 - p.0).hypot(q.1 - p.1).max(1e-9);
    let mut nrm = (-(q.1 - p.1) / tl, (q.0 - p.0) / tl);
    if nrm.1 < 0.0 {
        nrm = (-nrm.0, -nrm.1);
    }
    let tip = (h.tip.0 + nrm.0 * turn, h.tip.1 + nrm.1 * turn);
    let mut outer = right_half(&full(&[(0.0, w + turn), mid(w + turn), tip]));
    outer.reverse();
    let roll = geom::spline_points(&full(&[(0.0, STAND), h.roll_snp, h.roll_end]), 4);
    HalfLines {
        arc: right_half(&full(&h.arc)),
        front: [snp, h.gorge, h.notch, tip],
        outer,
        width: w + turn,
        roll: roll[roll.len() / 2..].to_vec(),
    }
}

/// 衿の右半分のパーツ。線の並びは 後ろ中心（外回り → 付け線）・付け線の後ろ・首の横から衿先まで・外回り。
fn collar_piece(name: &str, hl: &HalfLines, cx: f64, cy: f64) -> Result<Piece, (String, String)> {
    let mv = |p: P| (p.0 + cx, p.1 + cy);
    let mvs = |v: &[P]| -> Vec<P> { v.iter().map(|&p| mv(p)).collect() };
    let outline = |role: Role| {
        vec![
            poly(role, &mvs(&[(0.0, hl.width), (0.0, 0.0)])),
            spl(role, &mvs(&hl.arc)),
            poly(role, &mvs(&hl.front)),
            spl(role, &mvs(&hl.outer)),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 合印: 首の横（付け線から直角に 5 mm 内へ。付け線はここで曲線から直線になじむので角にならない）、折り返り線
    let snp = hl.front[0];
    let (c, s) = (tilt().cos(), tilt().sin());
    paths.push(poly(
        Role::Notch,
        &mvs(&[snp, (snp.0 + SNP_NOTCH * s, snp.1 + SNP_NOTCH * c)]),
    ));
    paths.push(poly(Role::Notch, &mvs(&hl.roll)));
    let piece = Piece {
        name: name.into(),
        paths,
        labels: Vec::new(),
        outside: (cx + 0.5 * snp.0, cy + hl.width + 100.0),
    };
    let ring = geom::contour(&piece, Role::Stitch, geom::PER);
    if geom::self_intersects(&ring) || geom::signed_area(&ring).abs() < 500.0 {
        return Err(err("衿の線が交わります"));
    }
    Ok(piece)
}

fn check_back_neck(back_neck: f64) -> Result<(), (String, String)> {
    if !back_neck.is_finite() || back_neck < 40.0 {
        return Err(err("後ろ衿ぐりが短すぎて衿を作れません"));
    }
    Ok(())
}

/// テーラードカラーの表衿（J-38）: 後ろ中心を輪にした右半分、1 枚。外回りは裏衿より `TURN_COLLAR` 大きい。
/// `back_neck` は後ろ衿ぐりの長さ（後ろ中心 → 首の横）。付け線の後ろ中心を (`cx`, `cy`) に置く。
/// 付け線は 後ろ中心 → 首の横（長さは後ろ衿ぐり）→ ゴージの角 → 衿の終わり（身頃の衿ぐりと同じ長さの直線 2 本）で、裏衿と同じ。
pub fn tailored_collar(
    l: &Lapel,
    back_neck: f64,
    cx: f64,
    cy: f64,
) -> Result<Piece, (String, String)> {
    check_back_neck(back_neck)?;
    let hl = half_lines(l, back_neck, TURN_COLLAR);
    let mut piece = collar_piece("TailoredCollar", &hl, cx, cy)?;
    // 地の目は輪（後ろ中心）に平行
    let gx = cx + 0.3 * hl.front[0].0;
    piece.paths.push(poly(
        Role::Grain,
        &[(gx, cy + 0.2 * hl.width), (gx, cy + 0.8 * hl.width)],
    ));
    piece.labels.push(Label {
        at: pt((cx + 0.45 * hl.front[0].0, cy + STAND + 0.35 * FALL)),
        text_en: format!("UPPER COLLAR{}", crate::shirtyoke::FOLD_TAG),
        text_ja: "表衿（わ）".into(),
        height: 6.0,
    });
    Ok(piece)
}

/// テーラードカラーの裏衿（J-39）: 後ろ中心ではぐ右半分、左右 2 枚。地の目はバイアス（後ろ中心から 45°）。
/// 付け線は表衿と同じ、外回りは返りの分がない（ステージ 1 の衿の線）。
pub fn tailored_under_collar(
    l: &Lapel,
    back_neck: f64,
    cx: f64,
    cy: f64,
) -> Result<Piece, (String, String)> {
    check_back_neck(back_neck)?;
    let hl = half_lines(l, back_neck, 0.0);
    let mut piece = collar_piece("TailoredUnderCollar", &hl, cx, cy)?;
    let (gx, gy, d) = (
        cx + 0.3 * hl.front[0].0,
        cy + 0.5 * hl.width,
        0.5 * BIAS_GRAIN / std::f64::consts::SQRT_2,
    );
    piece
        .paths
        .push(poly(Role::Grain, &[(gx - d, gy - d), (gx + d, gy + d)]));
    piece.labels.push(Label {
        at: pt((cx + 0.45 * hl.front[0].0, cy + STAND + 0.35 * FALL)),
        text_en: "UNDER COLLAR (BIAS)".into(),
        text_ja: "裏衿（バイアス）".into(),
        height: 6.0,
    });
    Ok(piece)
}

fn collar_stitch(collar: &Piece) -> Vec<&Path> {
    collar
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect()
}

/// 衿（表衿・裏衿の半身）の付け線の長さ: (後ろ中心 → 首の横, 首の横 → ゴージの角, ゴージの角 → 衿の終わり)。
pub fn collar_attach_lengths(collar: &Piece) -> Option<(f64, f64, f64)> {
    let st = collar_stitch(collar);
    let front = geom::control_points(st.get(2)?);
    if front.len() != 4 {
        return None;
    }
    Some((
        geom::length(&geom::sample(st.get(1)?, 200)),
        geom::length(&front[..2]),
        geom::length(&front[1..3]),
    ))
}

/// 衿（半身）の外回り（衿先 → 後ろ中心）を細かい折れ線にしたもの。
pub fn collar_outer(collar: &Piece) -> Option<Vec<P>> {
    Some(geom::sample(collar_stitch(collar).get(3)?, 200))
}

/// 前見返しの前端線（J-40）: 身頃の前端線 `edge`（前端の裾 → 折り返り止まり → ラペルの外回り → ラペルの先 → 衿の終わり）の
/// ラペルの外回りを、返りの分 `TURN_LAPEL` だけ外へ出す。折り返り止まりでは 0、そこから `TURN_RAMP` の間でなだらかに増やす。
/// ラペルの先はゴージ線の向きのまま延ばす（ラペルの上の辺はゴージ線の上のまま）。裾・折り返り止まり・衿の終わりは動かさない。
pub fn facing_edge(l: &Lapel, edge: &[P]) -> Vec<P> {
    let n = edge.len();
    if n < 5 {
        return edge.to_vec();
    }
    let unit = |a: P, b: P| {
        let d = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
        ((b.0 - a.0) / d, (b.1 - a.1) / d)
    };
    let mut out = edge.to_vec();
    let mut s = 0.0;
    for i in 2..n - 1 {
        s += (edge[i].0 - edge[i - 1].0).hypot(edge[i].1 - edge[i - 1].1);
        let f = (s / TURN_RAMP).min(1.0);
        let k = TURN_LAPEL * f * f * (3.0 - 2.0 * f);
        // 外への向き: 前後の点を結ぶ向きに直角で、折り返り線から離れる側
        let last = i == n - 2;
        let t = unit(edge[i - 1], if last { edge[i] } else { edge[i + 1] });
        let mut nrm = (-t.1, t.0);
        if nrm.0 * l.n.0 + nrm.1 * l.n.1 < 0.0 {
            nrm = (-nrm.0, -nrm.1);
        }
        let mut dir = (nrm.0 * k, nrm.1 * k);
        if last {
            let g = unit(edge[n - 1], edge[i]);
            let dot = g.0 * nrm.0 + g.1 * nrm.1;
            if dot > 0.3 {
                dir = (g.0 * k / dot, g.1 * k / dot);
            }
        }
        out[i] = (edge[i].0 + dir.0, edge[i].1 + dir.1);
    }
    out
}

#[cfg(test)]
#[path = "lapel_tests.rs"]
mod tests;
