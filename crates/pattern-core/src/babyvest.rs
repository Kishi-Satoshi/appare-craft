//! ベビーベスト（織物で作る、袖なし・前あきの裏つきベスト。ベビーと子ども。仮の決め BV-01〜BV-20）。
//!
//! 独自の式の数値の製図。身頃原型（bodice.rs）・ベスト（vest.rs）の形は使わない:
//! - パーツは 後ろ身頃（左右つないだ形）と 前身頃（片側）の 2 つ。表と裏を同じ型紙で裁つ（BV-02）
//! - 留め具は 1 つもない。前は中心で突き合わせて、羽織って着る（BV-13。先に決めた）
//! - 幅は 胸囲 + ゆとり（服の上から着る分）。脇の縫い目は 4 等分の位置（BV-03）
//! - 衿ぐりの幅・後ろの上がり・前の深さは、胸囲から割り出す（首回りの欄は使わない。BV-04）
//! - 肩の傾きは前後とも同じ角度（肩の縫い目は前後で同じ長さ。BV-05）
//! - 袖ぐりは、肩先から胸の線の脇まで、通過点 4 個の曲線（前のほうが深くえぐる。BV-06）
//! - 脇は、裾へ向かって少し広がる（脇の長さは変えない）。前の裾の角は丸い（BV-07・BV-08）
//!
//! ボタン・スナップ・ひも・リボン・面ファスナー・フードは使わない。ベビー・子どもの号で外す欄はない（BV-13）。
//!
//! 座標は mm、裾が y = 0、上が +y。後ろ身頃は後ろ中心が x = 0（左右対称）。前身頃は前中心が x = 0、脇が +x
//! （後ろ身頃の右に、重ならないように並べる。間は `GAP`）。

use std::f64::consts::PI;

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// パーツの間（mm）。
pub const GAP: f64 = 60.0;
/// 衿ぐりの幅の半分 = 胸囲 × `NECK_K` + `NECK_BASE`（mm、BV-04）。
pub const NECK_K: f64 = 0.05;
pub const NECK_BASE: f64 = 35.0;
/// 後ろの衿ぐりの上がり ÷ 衿ぐりの幅の半分（BV-04）。
pub const BACK_NECK: f64 = 1.0 / 3.0;
/// 前の衿ぐりの深さ = 衿ぐりの幅の半分 + これ（肩の衿ぐりの点から下へ。mm、BV-04）。
pub const FRONT_NECK_ADD: f64 = 15.0;
/// 肩の傾き（度。前後とも同じ。BV-05）。
pub const SLOPE_DEG: f64 = 20.0;
/// 袖ぐりのえぐり（肩先から内へ。後ろ・前。mm、BV-06）。
pub const BACK_SCOOP: f64 = 5.0;
pub const FRONT_SCOOP: f64 = 12.0;
/// 袖ぐりの曲線の通過点（BV-06）: えぐりの点の高さ ÷ 袖ぐりの高さ、脇に近い点の高さ ÷ 袖ぐりの高さ、
/// 脇に近い点の、えぐりの点から脇への寄り ÷ その間の幅。
pub const ARM_MID: f64 = 0.45;
pub const ARM_LOW: f64 = 0.1;
pub const ARM_LOW_X: f64 = 0.4;
/// 号の表の値（BV-12）: ゆとり = 胸囲 × これ（5 mm 単位）。
pub const EASE_K: f64 = 0.25;
/// 号の表の値（BV-12）: ウエストから裾まで = 背丈 × これ（5 mm 単位）。
pub const BELOW_K: f64 = 0.45;
/// 号の表の値（BV-12）: 肩幅 = 胸囲 ÷ 3 + これ（mm、5 mm 単位）。
pub const SHOULDER_BASE: f64 = 70.0;
/// 号の表の値（BV-12）: 袖ぐりの深さ = 胸囲 ÷ 4 + これ（mm、5 mm 単位）。
pub const ARMHOLE_BASE: f64 = 10.0;
/// 注意の境（BV-09）: ゆとりが 胸囲 × これ より小さい、袖ぐりの深さが 胸囲 ÷ 4 − これ（mm）より浅い、
/// ウエストから裾までが 背丈 × これ より長い。
pub const EASE_SOFT: f64 = 0.15;
pub const ARMHOLE_SOFT: f64 = 5.0;
pub const BELOW_SOFT: f64 = 0.7;
/// 止める境（mm、BV-10）: 肩の縫い目（横に測った長さ）・肩先から脇までの幅・脇の長さ・袖ぐりの高さ・前端のまっすぐな長さの下限。
pub const SHOULDER_MIN: f64 = 25.0;
pub const SIDE_MARGIN: f64 = 10.0;
pub const SIDE_MIN: f64 = 30.0;
pub const ARM_HEIGHT_MIN: f64 = 60.0;
pub const EDGE_MIN: f64 = 20.0;
/// 範囲（mm、BV-01）。
pub const BUST_RANGE: (f64, f64) = (300.0, 800.0);
pub const BACK_RANGE: (f64, f64) = (120.0, 400.0);
pub const SEAM_RANGE: (f64, f64) = (5.0, 12.0);
pub const EASE_RANGE: (f64, f64) = (40.0, 250.0);
pub const BELOW_RANGE: (f64, f64) = (20.0, 250.0);
pub const SHOULDER_RANGE: (f64, f64) = (150.0, 400.0);
pub const ARMHOLE_RANGE: (f64, f64) = (80.0, 260.0);
pub const FLARE_RANGE: (f64, f64) = (0.0, 30.0);
pub const ROUND_RANGE: (f64, f64) = (0.0, 60.0);

/// ベビーベストの採寸値と設定（mm）。既定はベビー 80 の行の値（BV-12）。
#[derive(Debug, Clone, PartialEq)]
pub struct BabyVestMeasurements {
    pub bust: f64,
    pub back_length: f64,
    pub seam_allowance: f64,
    /// 胸囲のゆとり（服の上から着る分）。
    pub ease: f64,
    /// ウエストの線から裾まで。
    pub below: f64,
    /// 肩幅（左右の肩先の間）。
    pub shoulder: f64,
    /// 袖ぐりの深さ（後ろの衿ぐりの中心から、胸の線まで下へ）。
    pub armhole: f64,
    /// 裾の広がり（脇で、片側）。
    pub flare: f64,
    /// 前の裾の角の丸み（半径）。
    pub round: f64,
}

impl Default for BabyVestMeasurements {
    fn default() -> Self {
        BabyVestMeasurements {
            bust: 480.0,
            back_length: 210.0,
            seam_allowance: 10.0,
            ease: 120.0,
            below: 95.0,
            shoulder: 230.0,
            armhole: 130.0,
            flare: 10.0,
            round: 30.0,
        }
    }
}

impl BabyVestMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 3] {
        [
            ("bust", self.bust, "胸囲"),
            ("back_length", self.back_length, "背丈"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 6] {
        [
            ("bvest_ease", self.ease, "胸囲のゆとり（服の上から着る分）"),
            ("bvest_below", self.below, "ウエストから裾までの丈"),
            ("bvest_shoulder", self.shoulder, "肩幅（左右の肩先の間）"),
            (
                "bvest_armhole",
                self.armhole,
                "袖ぐりの深さ（後ろの衿ぐりの中心から下へ）",
            ),
            ("bvest_flare", self.flare, "裾の広がり（脇で、片側）"),
            ("bvest_round", self.round, "前の裾の角の丸み"),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 9] {
        [
            ("bust", &mut self.bust),
            ("back_length", &mut self.back_length),
            ("seam_allowance", &mut self.seam_allowance),
            ("bvest_ease", &mut self.ease),
            ("bvest_below", &mut self.below),
            ("bvest_shoulder", &mut self.shoulder),
            ("bvest_armhole", &mut self.armhole),
            ("bvest_flare", &mut self.flare),
            ("bvest_round", &mut self.round),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。BV-12）: 胸囲のゆとり。
pub fn ease_for(bust: f64) -> f64 {
    round5(EASE_K * bust)
}
/// 号の表の値（mm、5 mm 単位。BV-12）: ウエストから裾まで。
pub fn below_for(back_length: f64) -> f64 {
    round5(BELOW_K * back_length)
}
/// 号の表の値（mm、5 mm 単位。BV-12）: 肩幅。
pub fn shoulder_for(bust: f64) -> f64 {
    round5(bust / 3.0 + SHOULDER_BASE)
}
/// 号の表の値（mm、5 mm 単位。BV-12）: 袖ぐりの深さ。
pub fn armhole_for(bust: f64) -> f64 {
    round5(bust / 4.0 + ARMHOLE_BASE)
}

/// 仕上がりの胸囲（mm、BV-03）。
pub fn chest_round(m: &BabyVestMeasurements) -> f64 {
    m.bust + m.ease
}
/// 着丈（後ろの衿ぐりの中心から裾まで。mm、BV-03）。
pub fn length(m: &BabyVestMeasurements) -> f64 {
    m.back_length + m.below
}
/// 衿ぐりの幅の半分（mm、BV-04）。
pub fn neck_half(m: &BabyVestMeasurements) -> f64 {
    NECK_K * m.bust + NECK_BASE
}

/// 製図の骨組み。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 着丈、身幅の 4 分の 1、胸の線の高さ。
    len: f64,
    w4: f64,
    yc: f64,
    /// 衿ぐりの幅の半分、後ろの上がり、前の深さ。
    nw: f64,
    bd: f64,
    fd: f64,
    /// 肩の衿ぐりの点、肩先、脇の上の点（胸の線）、裾の脇の点。
    n: P,
    s: P,
    u: P,
    h: P,
    /// 前の裾の角の丸み。
    r: f64,
}

fn frame(m: &BabyVestMeasurements) -> Frame {
    let (len, w4) = (length(m), chest_round(m) / 4.0);
    let nw = neck_half(m);
    let (bd, fd) = (BACK_NECK * nw, nw + FRONT_NECK_ADD);
    let yc = len - m.armhole;
    let n = (nw, len + bd);
    let sx = m.shoulder / 2.0;
    let s = (sx, n.1 - (sx - nw) * (SLOPE_DEG * PI / 180.0).tan());
    // 脇は、長さを変えずに裾で `flare` だけ外へ（裾の脇の点が少し上がる）
    let side = yc.max(0.0);
    let rise = side - (side * side - m.flare * m.flare).max(0.0).sqrt();
    Frame {
        len,
        w4,
        yc,
        nw,
        bd,
        fd,
        n,
        s,
        u: (w4, yc),
        h: (w4 + m.flare, rise),
        r: m.round,
    }
}

fn mx(p: P) -> P {
    (-p.0, p.1)
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// 袖ぐりの通過点 4 個（脇の上の点 → 肩先。右側。BV-06）。
fn armhole_points(f: &Frame, front: bool) -> Vec<P> {
    let xb = f.s.0 - if front { FRONT_SCOOP } else { BACK_SCOOP };
    let h = f.s.1 - f.yc;
    vec![
        f.u,
        (xb + ARM_LOW_X * (f.w4 - xb), f.yc + ARM_LOW * h),
        (xb, f.yc + ARM_MID * h),
        f.s,
    ]
}

/// 後ろの衿ぐり（右の肩の点 → 後ろ中心 → 左の肩の点。だ円の下半分。BV-04）。
fn back_neck_points(f: &Frame) -> Vec<P> {
    (0..=6)
        .map(|i| {
            let t = PI * i as f64 / 6.0;
            (f.nw * t.cos(), f.n.1 - f.bd * t.sin())
        })
        .collect()
}

/// 前の衿ぐり（肩の点 → 前中心。だ円の 4 分の 1。BV-04）。
fn front_neck_points(f: &Frame) -> Vec<P> {
    (0..=4)
        .map(|i| {
            let t = PI / 2.0 * i as f64 / 4.0;
            (f.nw * t.cos(), f.n.1 - f.fd * t.sin())
        })
        .collect()
}

/// 後ろの裾（左の脇 → 右の脇）。まん中は水平、脇で少し上がる。
fn back_hem_points(f: &Frame) -> Vec<P> {
    let q = (0.6 * f.w4, 0.0);
    vec![mx(f.h), mx(q), (0.0, 0.0), q, f.h]
}

/// 前の裾（角の丸みの終わり → 脇）。
fn front_hem_points(f: &Frame) -> Vec<P> {
    vec![(f.r, 0.0), (f.r + 0.6 * (f.w4 - f.r), 0.0), f.h]
}

/// 前の裾の角（前端の下 → 裾。4 分の 1 の円）。
fn corner_points(f: &Frame) -> Vec<P> {
    (0..=8)
        .map(|i| {
            let t = PI / 2.0 * i as f64 / 8.0;
            (f.r * (1.0 - t.cos()), f.r * (1.0 - t.sin()))
        })
        .collect()
}

/// 値を確かめる。
pub fn validate_babyvest(m: &BabyVestMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        if v < 0.0 {
            return Err(fail(name, format!("{ja}は 0 以上にしてください")));
        }
    }
    let cm = |v: f64| Expr::mm(v / 10.0).text;
    let range = |name: &str, v: f64, ja: &str, (lo, hi): (f64, f64)| {
        if (lo..=hi).contains(&v) {
            Ok(())
        } else {
            Err(fail(
                name,
                format!("{ja}は {}〜{} cm にしてください", cm(lo), cm(hi)),
            ))
        }
    };
    range("bust", m.bust, "胸囲", BUST_RANGE)?;
    range("back_length", m.back_length, "背丈", BACK_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", SEAM_RANGE)?;
    range("bvest_ease", m.ease, "胸囲のゆとり", EASE_RANGE)?;
    range(
        "bvest_below",
        m.below,
        "ウエストから裾までの丈",
        BELOW_RANGE,
    )?;
    range("bvest_shoulder", m.shoulder, "肩幅", SHOULDER_RANGE)?;
    range("bvest_armhole", m.armhole, "袖ぐりの深さ", ARMHOLE_RANGE)?;
    range("bvest_flare", m.flare, "裾の広がり", FLARE_RANGE)?;
    range("bvest_round", m.round, "前の裾の角の丸み", ROUND_RANGE)?;
    let f = frame(m);
    let up5 = |v: f64| (v / 5.0 - 1e-9).ceil() * 5.0;
    let down5 = |v: f64| (v / 5.0 + 1e-9).floor() * 5.0;
    // 肩の縫い目が短すぎる（衿ぐりの幅は胸囲から決まる）
    if f.s.0 - f.nw < SHOULDER_MIN - 1e-9 {
        return Err(fail(
            "bvest_shoulder",
            format!(
                "肩幅 {:.1} cm は、衿ぐりの幅 {:.1} cm（胸囲から決まります）に対して狭く、肩の縫い目がなくなります（肩幅を {:.1} cm 以上にしてください）",
                m.shoulder / 10.0,
                2.0 * f.nw / 10.0,
                up5(2.0 * (f.nw + SHOULDER_MIN)) / 10.0
            ),
        ));
    }
    // 肩先が脇より外へ出る
    if f.w4 - f.s.0 < SIDE_MARGIN - 1e-9 {
        return Err(fail(
            "bvest_shoulder",
            format!(
                "肩幅 {:.1} cm は、身幅 {:.1} cm（（胸囲 + ゆとり）÷ 2）に対して広く、袖ぐりが作れません（肩幅を {:.1} cm 以下にするか、ゆとりを大きくしてください）",
                m.shoulder / 10.0,
                2.0 * f.w4 / 10.0,
                down5(2.0 * (f.w4 - SIDE_MARGIN)) / 10.0
            ),
        ));
    }
    // 袖ぐりが浅すぎる・脇が短すぎる
    if f.s.1 - f.yc < ARM_HEIGHT_MIN - 1e-9 {
        return Err(fail(
            "bvest_armhole",
            format!(
                "袖ぐりの深さ {:.1} cm は浅く、腕が通りません（{:.1} cm 以上にしてください）",
                m.armhole / 10.0,
                up5(f.len - f.s.1 + ARM_HEIGHT_MIN) / 10.0
            ),
        ));
    }
    if f.yc < SIDE_MIN - 1e-9 {
        return Err(fail(
            "bvest_armhole",
            format!(
                "袖ぐりの深さ {:.1} cm は、着丈 {:.1} cm（背丈 + ウエストから裾まで）に対して深く、脇の縫い目がなくなります（袖ぐりの深さを {:.1} cm 以下にするか、丈を長くしてください）",
                m.armhole / 10.0,
                f.len / 10.0,
                down5(f.len - SIDE_MIN) / 10.0
            ),
        ));
    }
    // 前の裾の角の丸みが、前端・裾に収まらない
    let room = (f.len + f.bd - f.fd - EDGE_MIN).min(f.w4 - EDGE_MIN);
    if m.round > room + 1e-9 {
        return Err(fail(
            "bvest_round",
            format!(
                "前の裾の角の丸み {:.1} cm は、前端か裾に収まりません（{:.1} cm 以下にしてください）",
                m.round / 10.0,
                down5(room.max(0.0)) / 10.0
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_babyvest(m: &BabyVestMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_SOFT * m.bust - 1e-9 {
        w.push(fail(
            "bvest_ease",
            format!(
                "胸囲のゆとり {:.1} cm は小さく、服の上から着せにくくなります（胸囲 × {EASE_SOFT} = {:.1} cm 以上が目安。前は留めないので、はだけやすくもなります）",
                m.ease / 10.0,
                EASE_SOFT * m.bust / 10.0
            ),
        ));
    }
    if m.armhole < m.bust / 4.0 - ARMHOLE_SOFT - 1e-9 {
        w.push(fail(
            "bvest_armhole",
            format!(
                "袖ぐりの深さ {:.1} cm は浅く、服の袖の上からは腕を通しにくく、わきに当たります（胸囲 ÷ 4 − {:.1} cm = {:.1} cm 以上が目安）",
                m.armhole / 10.0,
                ARMHOLE_SOFT / 10.0,
                (m.bust / 4.0 - ARMHOLE_SOFT) / 10.0
            ),
        ));
    }
    if m.below > BELOW_SOFT * m.back_length + 1e-9 {
        w.push(fail(
            "bvest_below",
            format!(
                "ウエストから裾までの丈 {:.1} cm は長く、おしりの下まで来ます（背丈 × {BELOW_SOFT} = {:.1} cm までが目安。はいはい・おむつ替えのじゃまになり、座ると裾が持ち上がって前が開きます）",
                m.below / 10.0,
                BELOW_SOFT * m.back_length / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BabyVestInfo {
    /// 仕上がりの胸囲（式の値）と、身幅（平らに置いたときの、脇から脇まで）。
    pub chest: f64,
    pub width: f64,
    /// 着丈（後ろの衿ぐりの中心から裾まで）。
    pub length: f64,
    /// 肩の縫い目の長さ（前後で同じ）と、肩幅。
    pub shoulder_seam: f64,
    pub shoulder: f64,
    /// 脇の縫い目の長さ（前後で同じ）。
    pub side: f64,
    /// 袖ぐりの長さ（後ろ・前）と、一周。
    pub back_armhole: f64,
    pub front_armhole: f64,
    pub armhole_round: f64,
    /// 衿ぐりの幅、後ろの衿ぐりの長さ（左右分）、前の衿ぐりの長さ（片側）、衿ぐりの一周（前中心で突き合わせたとき）。
    pub neck_width: f64,
    pub back_neck: f64,
    pub front_neck: f64,
    pub neck_round: f64,
    /// 前の衿ぐりの下がり（後ろの衿ぐりの中心の高さから、前中心の衿ぐりの点まで）。
    pub front_drop: f64,
    /// 前端のまっすぐな部分の長さ（衿ぐりから角の丸みの始まりまで）。
    pub front_edge: f64,
    /// 裾の一周（前の角の丸みを含む、出来上がり線の長さ。左右の前 + 後ろ）。
    pub hem_round: f64,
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

fn spline(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| pt(p)).collect(),
        },
    }
}

fn label(at: P, en: &str, ja: &str, height: f64) -> Label {
    Label {
        at: pt(at),
        text_en: en.into(),
        text_ja: ja.into(),
        height,
    }
}

/// 点 `q` から向き `dir`（単位ベクトル）へ 0.1 → 5.1 mm の合印。
fn notch(q: P, dir: P) -> Path {
    poly(
        Role::Notch,
        &[
            (q.0 + 0.1 * dir.0, q.1 + 0.1 * dir.1),
            (q.0 + 5.1 * dir.0, q.1 + 5.1 * dir.1),
        ],
    )
}

fn rev(mut v: Vec<P>) -> Vec<P> {
    v.reverse();
    v
}

/// パーツを dx だけ横へ動かす。
fn shift(p: &mut Piece, dx: f64) {
    let mv = |q: &mut Pt| *q = pt((q.x.value + dx, q.y.value));
    for path in &mut p.paths {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in &mut p.labels {
        mv(&mut l.at);
    }
    p.outside.0 += dx;
}

/// 後ろ身頃の輪郭（反時計回り）: 裾 0 → 右の脇 1 → 右の袖ぐり 2 → 右の肩 3 → 衿ぐり 4 → 左の肩 5 → 左の袖ぐり 6 → 左の脇 7。
fn back_outline(f: &Frame, role: Role) -> Vec<Path> {
    let arm = armhole_points(f, false);
    let left: Vec<P> = rev(arm.iter().map(|&p| mx(p)).collect());
    vec![
        spline(role, &back_hem_points(f)),
        poly(role, &[f.h, f.u]),
        spline(role, &arm),
        poly(role, &[f.s, f.n]),
        spline(role, &back_neck_points(f)),
        poly(role, &[mx(f.n), mx(f.s)]),
        spline(role, &left),
        poly(role, &[mx(f.u), mx(f.h)]),
    ]
}

/// 前身頃の輪郭（反時計回り）: 裾 0 → 脇 1 → 袖ぐり 2 → 肩 3 → 衿ぐり 4 → 前端 5 →（角の丸み 6。丸みが 0 のときはない）。
fn front_outline(f: &Frame, role: Role) -> Vec<Path> {
    let mut v = vec![
        spline(role, &front_hem_points(f)),
        poly(role, &[f.h, f.u]),
        spline(role, &armhole_points(f, true)),
        poly(role, &[f.s, f.n]),
        spline(role, &front_neck_points(f)),
        poly(role, &[(0.0, f.n.1 - f.fd), (0.0, f.r)]),
    ];
    if f.r > 1e-9 {
        v.push(spline(role, &corner_points(f)));
    }
    v
}

/// ベビーベストの型紙: 後ろ身頃、前身頃 の順（BV-02）。
pub fn babyvest_pieces(m: &BabyVestMeasurements) -> Result<(Vec<Piece>, BabyVestInfo), Fail> {
    validate_babyvest(m)?;
    let f = frame(m);

    let mut paths = back_outline(&f, Role::Stitch);
    paths.extend(back_outline(&f, Role::AllowanceBase));
    // 地の目線: 後ろ中心に、縦に
    paths.push(poly(
        Role::Grain,
        &[(0.0, 0.4 * f.len), (0.0, 0.85 * f.len)],
    ));
    // 合印: 衿ぐりと裾の後ろ中心（表と裏を合わせる）
    paths.push(notch((0.0, f.len), (0.0, -1.0)));
    paths.push(notch((0.0, 0.0), (0.0, 1.0)));
    let back = Piece {
        name: "BabyVestBack".into(),
        paths,
        labels: vec![label(
            (0.0, 0.5 * f.yc.min(0.5 * f.len)),
            "BABY VEST BACK",
            "後ろ身頃（表 1・裏 1）",
            4.0,
        )],
        outside: (0.0, -100.0),
    };

    let mut paths = front_outline(&f, Role::Stitch);
    paths.extend(front_outline(&f, Role::AllowanceBase));
    // 地の目線: 前端と平行に
    let gx = 0.2 * f.w4;
    paths.push(poly(
        Role::Grain,
        &[(gx, 0.2 * f.yc), (gx, f.yc + 0.3 * (f.s.1 - f.yc))],
    ));
    let mut front = Piece {
        name: "BabyVestFront".into(),
        paths,
        labels: vec![label(
            (0.58 * f.w4, 0.5 * f.yc.min(0.5 * f.len)),
            "BABY VEST FRONT",
            "前身頃（表 2・裏 2）",
            3.0,
        )],
        outside: (0.5 * f.w4, -100.0),
    };
    shift(&mut front, f.h.0 + GAP + 2.0 * m.seam_allowance);

    let (ba, fa) = (
        spline_len(&armhole_points(&f, false)),
        spline_len(&armhole_points(&f, true)),
    );
    let (bn, fnk) = (
        spline_len(&back_neck_points(&f)),
        spline_len(&front_neck_points(&f)),
    );
    let corner = if f.r > 1e-9 {
        spline_len(&corner_points(&f))
    } else {
        0.0
    };
    let info = BabyVestInfo {
        chest: chest_round(m),
        width: 2.0 * f.w4,
        length: f.len,
        shoulder_seam: ((f.s.0 - f.n.0).powi(2) + (f.s.1 - f.n.1).powi(2)).sqrt(),
        shoulder: m.shoulder,
        side: ((f.h.0 - f.u.0).powi(2) + (f.h.1 - f.u.1).powi(2)).sqrt(),
        back_armhole: ba,
        front_armhole: fa,
        armhole_round: ba + fa,
        neck_width: 2.0 * f.nw,
        back_neck: bn,
        front_neck: fnk,
        neck_round: bn + 2.0 * fnk,
        front_drop: f.fd - f.bd,
        front_edge: f.n.1 - f.fd - f.r,
        hem_round: spline_len(&back_hem_points(&f))
            + 2.0 * (spline_len(&front_hem_points(&f)) + corner),
    };
    Ok((vec![back, front], info))
}

#[cfg(test)]
#[path = "babyvest_tests.rs"]
mod tests;
