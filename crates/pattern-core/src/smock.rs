//! スモック（ラグラン袖で、衿ぐりと袖口をゴムで絞る、織物のかぶりの上っ張り。仮の決め X-01〜X-20）。
//!
//! 独自の式の数値の製図。身頃原型（袖ぐり・袖山）は使わない:
//! - 前身頃・後ろ身頃: 左右つないだ 1 枚ずつ（中心が x = 0）。衿ぐりの端から脇の上の端へ、まっすぐなラグラン線（X-03）。
//!   前後は同じ幅・同じラグラン線で、違うのは衿ぐりの中心の下がりだけ（X-04）
//! - 袖: 左右同じ形の 1 枚（2 枚裁つ）。上の辺は衿ぐりの一部になり、左右のラグラン線は身頃と同じ長さ（X-05）
//! - 衿ぐり: 前 + 後ろ + 袖の上の辺 × 2 を、バイアステープのゴム通しで絞る。平らに伸ばした一周が頭を通るかを確かめる（X-07・X-08）
//! - 袖口: 折り代をゴム通しにして絞る（切ると、三つ折りだけ。X-09）
//! - ポケット: 前身頃の左右に 1 枚ずつ（幅 0 でなし。X-10）
//!
//! ひも（結ぶひも・絞るひも）・ボタン・金具は使わない。子どもの号で外す欄はない（X-13）。
//!
//! 座標は mm、ウエストが y = 0、上が +y。前身頃は中心が x = 0、その右に後ろ身頃・袖・ポケットを置く。

use crate::camisole::{BUST_UP, HIP_DOWN};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::pocket;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 衿ぐりの端（ラグラン線の上の端）の高さ（後ろ中心の首の付け根 = 背丈 から上へ、mm。X-03）。
pub const TOP_RISE: f64 = 15.0;
/// 身頃の衿ぐりの幅（中心から端まで）÷（（バスト + ゆとり）÷ 4）（X-03）。
pub const NECK_RATIO: f64 = 0.58;
/// 衿ぐりの中心の下がり: 後ろ（mm）、前 = 背丈 × これ（5 mm 単位。X-04）。
pub const BACK_DROP: f64 = 10.0;
pub const FRONT_DROP_RATIO: f64 = 0.09;
/// 脇の上の端（袖ぐりの底）の下がり = 背丈 × これ（胸の線から下へ、5 mm 単位。X-03）。
pub const DROP_RATIO: f64 = 0.08;
/// 袖幅（脇の上の端の高さの一周）= 胸囲 × これ + `SLEEVE_EASE`（腕まわりの目安 + ゆとり。mm、X-05）。
pub const SLEEVE_RATIO: f64 = 0.32;
pub const SLEEVE_EASE: f64 = 120.0;
/// 袖の上の辺の幅 ÷ 袖幅、上の辺のまん中のくぼみ ÷ 上の辺の幅（X-05）。
pub const SLEEVE_TOP_RATIO: f64 = 0.30;
pub const SLEEVE_DIP_RATIO: f64 = 0.14;
/// 袖下（脇の上の端から袖口まで）の長さの下限（縦、mm。X-06）。
pub const UNDER_MIN: f64 = 30.0;
/// ラグラン線は、袖の脇の上の端と上の辺の端の横の差よりこれ以上長く（mm、X-05）。
pub const RAGLAN_SPARE: f64 = 20.0;
/// かぶって着られる下限: 平らに伸ばした衿ぐりの一周が、頭まわり + これ以上（mm、X-08）。
pub const HEAD_EASE: f64 = 20.0;
/// 衿ぐりのゴムの長さの目安 = 首回り × これ（5 mm 単位。X-07）。衿ぐりの一周は、ゴムの長さ × `GATHER_MIN` 以上。
pub const NECK_ELASTIC_RATIO: f64 = 1.3;
pub const GATHER_MIN: f64 = 1.2;
/// 衿ぐりのバイアステープの長さ = 衿ぐりの一周 + これ（重ねる分。mm、X-07）。
pub const TAPE_EXTRA: f64 = 30.0;
/// 袖口のゴムの長さの目安（長袖の手首）= 胸囲 × これ + `CUFF_ELASTIC_ADD`（5 mm 単位。mm、X-09）。
pub const CUFF_ELASTIC_RATIO: f64 = 0.2;
pub const CUFF_ELASTIC_ADD: f64 = 30.0;
/// ゴム通しにする折り代の下限（mm、X-09）。
pub const CASING_MIN: f64 = 20.0;
/// ポケット: 深さ ÷ 幅、口の高さ（ウエストから下）÷ 丈、底から裾までの下限、中心と脇に残す幅（mm、X-10）。
pub const POCKET_DEPTH_RATIO: f64 = 1.1;
pub const POCKET_DROP_RATIO: f64 = 0.15;
pub const POCKET_ABOVE_HEM: f64 = 40.0;
pub const POCKET_CENTER: f64 = 15.0;
pub const POCKET_SIDE: f64 = 20.0;
pub const POCKET_RANGE: (f64, f64) = (80.0, 200.0);
/// ヒップまわりのゆとりの下限と、これより少ないと知らせる境（mm、X-11）。
pub const HIP_EASE_MIN: f64 = 60.0;
pub const HIP_EASE_WARN: f64 = 100.0;
/// 範囲（mm、X-01）。
pub const BUST_RANGE: (f64, f64) = (450.0, 1400.0);
pub const HIP_RANGE: (f64, f64) = (450.0, 1500.0);
pub const BACK_LENGTH_RANGE: (f64, f64) = (200.0, 520.0);
pub const NECK_RANGE: (f64, f64) = (220.0, 500.0);
pub const HEAD_RANGE: (f64, f64) = (450.0, 640.0);
pub const LENGTH_RANGE: (f64, f64) = (50.0, 800.0);
pub const EASE_RANGE: (f64, f64) = (120.0, 400.0);
pub const SLEEVE_RANGE: (f64, f64) = (150.0, 750.0);
pub const CUFF_RANGE: (f64, f64) = (160.0, 500.0);
pub const FLARE_MAX: f64 = 150.0;
pub const SIDE_SLOPE_MAX: f64 = 0.35;
pub const HEM_MAX: f64 = 40.0;
/// 子どもの号の値（X-12）: バストのゆとり（mm）、丈 ÷ 身長、袖丈 ÷ 身長、袖口 ÷ 胸囲、ポケットの幅 ÷ 胸囲。
pub const KID_BUST_EASE: f64 = 220.0;
pub const KID_LENGTH_RATIO: f64 = 0.2;
pub const KID_SLEEVE_RATIO: f64 = 0.41;
pub const KID_CUFF_RATIO: f64 = 0.36;
pub const KID_POCKET_RATIO: f64 = 0.17;
/// パーツの間（出来上がり線どうし、mm）。
pub const GAP: f64 = 100.0;

/// スモックの採寸値と設定（mm、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct SmockMeasurements {
    pub bust: f64,
    pub hip: f64,
    pub back_length: f64,
    /// 首回り（首の付け根の一周）。
    pub neck: f64,
    /// 頭まわり。
    pub head: f64,
    /// ウエストから裾までの丈。
    pub below_waist: f64,
    pub bust_ease: f64,
    pub seam_allowance: f64,
    /// 裾と袖口の折り代（袖口はゴム通し）。
    pub hem_allowance: f64,
    /// 袖丈（衿ぐりから袖口まで。袖のまん中で測る）。
    pub sleeve: f64,
    /// 袖口の一周（絞る前）。
    pub cuff: f64,
    /// 袖口にゴムを通す（0/1）。
    pub cuff_elastic: f64,
    /// 裾の広がり（脇で片側）。
    pub flare: f64,
    /// ポケットの幅（0 でなし）。
    pub pocket: f64,
}

impl Default for SmockMeasurements {
    fn default() -> Self {
        SmockMeasurements {
            bust: 830.0,
            hip: 910.0,
            back_length: 380.0,
            neck: 370.0,
            head: 560.0,
            below_waist: 250.0,
            bust_ease: 240.0,
            seam_allowance: 10.0,
            hem_allowance: 30.0,
            sleeve: 650.0,
            cuff: 280.0,
            cuff_elastic: 1.0,
            flare: 20.0,
            pocket: 140.0,
        }
    }
}

impl SmockMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 9] {
        [
            ("bust", self.bust, "バスト"),
            ("hip", self.hip, "ヒップ"),
            ("back_length", self.back_length, "背丈"),
            ("neck", self.neck, "首回り"),
            ("head", self.head, "頭まわり"),
            ("below_waist", self.below_waist, "ウエストから裾までの丈"),
            ("bust_ease", self.bust_ease, "バストのゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            (
                "hem_allowance",
                self.hem_allowance,
                "裾と袖口の折り代（袖口はゴム通し）",
            ),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 5] {
        [
            (
                "smock_sleeve",
                self.sleeve,
                "袖丈（衿ぐりから袖口まで、袖のまん中で）",
            ),
            ("smock_cuff", self.cuff, "袖口の一周（絞る前）"),
            (
                "smock_cuff_elastic",
                self.cuff_elastic,
                "袖口にゴムを通す（切ると、三つ折りだけ）",
            ),
            ("smock_flare", self.flare, "裾の広がり（脇で片側）"),
            (
                "smock_pocket",
                self.pocket,
                "ポケットの幅（前の左右に 1 枚ずつ。0 でなし）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 14] {
        [
            ("bust", &mut self.bust),
            ("hip", &mut self.hip),
            ("back_length", &mut self.back_length),
            ("neck", &mut self.neck),
            ("head", &mut self.head),
            ("below_waist", &mut self.below_waist),
            ("bust_ease", &mut self.bust_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("smock_sleeve", &mut self.sleeve),
            ("smock_cuff", &mut self.cuff),
            ("smock_cuff_elastic", &mut self.cuff_elastic),
            ("smock_flare", &mut self.flare),
            ("smock_pocket", &mut self.pocket),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

fn up5(v: f64) -> f64 {
    ((v - 1e-9) / 5.0).ceil() * 5.0
}

/// 子どもの号の値（mm、5 mm 単位。X-12）。
pub fn kid_length(height_cm: f64) -> f64 {
    round5(KID_LENGTH_RATIO * height_cm * 10.0)
}
pub fn kid_sleeve(height_cm: f64) -> f64 {
    round5(KID_SLEEVE_RATIO * height_cm * 10.0)
}
pub fn kid_cuff(bust: f64) -> f64 {
    round5(KID_CUFF_RATIO * bust)
}
pub fn kid_pocket(bust: f64) -> f64 {
    round5(KID_POCKET_RATIO * bust)
}

/// 袖口にゴムを通すか。
pub fn has_cuff_elastic(m: &SmockMeasurements) -> bool {
    m.cuff_elastic >= 0.5
}

/// 衿ぐりのゴムの長さの目安（mm、X-07）。
pub fn neck_elastic(m: &SmockMeasurements) -> f64 {
    round5(NECK_ELASTIC_RATIO * m.neck)
}

/// 袖口のゴムの長さの目安（長袖の手首、mm。X-09）。
pub fn cuff_elastic_length(m: &SmockMeasurements) -> f64 {
    round5(CUFF_ELASTIC_RATIO * m.bust + CUFF_ELASTIC_ADD)
}

/// ポケットの深さと、口の高さ（ウエストから下へ。mm、X-10）。
pub fn pocket_depth(m: &SmockMeasurements) -> f64 {
    round5(POCKET_DEPTH_RATIO * m.pocket)
}
pub fn pocket_drop(m: &SmockMeasurements) -> f64 {
    round5(POCKET_DROP_RATIO * m.below_waist)
}

/// 製図の骨組み。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// (バスト + ゆとり) ÷ 4。
    q: f64,
    /// 衿ぐりの端（ラグラン線の上の端）と、脇の上の端。
    r: P,
    u: P,
    /// 前の衿ぐりの中心の下がり。
    front_drop: f64,
    /// 脇の線の傾き（下へ 1 行くと外へ st）、裾の脇の上がり、裾の脇の点。
    st: f64,
    lift: f64,
    hem: P,
    /// ラグラン線の長さ。
    raglan: f64,
    /// 袖: 袖幅の半分、上の辺の幅の半分、上の辺のくぼみ、上の辺の端から脇の上の端までの縦、袖口の幅の半分、袖口の高さ。
    a: f64,
    t: f64,
    dip: f64,
    cap: f64,
    c: f64,
    yc: f64,
}

fn frame(m: &SmockMeasurements) -> Frame {
    let q = (m.bust + m.bust_ease) / 4.0;
    let yt = m.back_length + TOP_RISE;
    let yu = BUST_UP * m.back_length - round5(DROP_RATIO * m.back_length);
    let r = (NECK_RATIO * q, yt);
    let u = (q, yu);
    let fall = yu + m.below_waist;
    let st = if fall > 0.0 { m.flare / fall } else { 0.0 };
    let xe = (q + st * fall) / (1.0 + st * st / 2.0);
    let lift = st * xe / 2.0;
    let hem_y = -m.below_waist + lift;
    let hem = (q + st * (yu - hem_y), hem_y);
    let raglan = (u.0 - r.0).hypot(r.1 - u.1);
    let a = (SLEEVE_RATIO * m.bust + SLEEVE_EASE) / 2.0;
    let t = SLEEVE_TOP_RATIO * a;
    let dip = SLEEVE_DIP_RATIO * 2.0 * t;
    let cap = (raglan * raglan - (a - t) * (a - t)).max(0.0).sqrt();
    Frame {
        q,
        r,
        u,
        front_drop: round5(FRONT_DROP_RATIO * m.back_length),
        st,
        lift,
        hem,
        raglan,
        a,
        t,
        dip,
        cap,
        c: m.cuff / 2.0,
        yc: yt - dip - m.sleeve,
    }
}

fn mx(p: P) -> P {
    (-p.0, p.1)
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// 身頃の衿ぐりの線の点（左の端 → 中心 → 右の端）: 中心が `d` だけ下がる放物線の 5 点（X-04）。
fn neck_points(f: &Frame, d: f64) -> Vec<P> {
    let (w, y) = f.r;
    [-1.0, -0.5, 0.0, 0.5, 1.0]
        .into_iter()
        .map(|k: f64| (k * w, y - d * (1.0 - k * k)))
        .collect()
}

fn neck_drop(f: &Frame, front: bool) -> f64 {
    if front { f.front_drop } else { BACK_DROP }
}

/// 袖の上の辺の点（左 → まん中 → 右）: まん中が少しくぼんだ線（X-05）。
fn sleeve_top(f: &Frame) -> Vec<P> {
    let y = f.r.1;
    vec![(-f.t, y), (0.0, y - f.dip), (f.t, y)]
}

/// 平らに伸ばした衿ぐりの一周（前 + 後ろ + 袖の上の辺 × 2。出来上がり線、mm。X-08）。
pub fn neck_round(m: &SmockMeasurements) -> f64 {
    let f = frame(m);
    spline_len(&neck_points(&f, f.front_drop))
        + spline_len(&neck_points(&f, BACK_DROP))
        + 2.0 * spline_len(&sleeve_top(&f))
}

/// 裾の中ほどと中心の点。
fn hem_points(m: &SmockMeasurements, f: &Frame) -> (P, P) {
    (
        (f.hem.0 / 2.0, -m.below_waist + f.lift / 4.0),
        (0.0, -m.below_waist),
    )
}

fn hem_len(m: &SmockMeasurements, f: &Frame) -> f64 {
    let (hm, hc) = hem_points(m, f);
    spline_len(&[f.hem, hm, hc, mx(hm), mx(f.hem)])
}

/// ヒップの高さの一周（裾がヒップより上なら 0）。
fn hip_round(m: &SmockMeasurements, f: &Frame) -> f64 {
    let hip_y = -HIP_DOWN * m.back_length;
    if hip_y > f.hem.1 {
        4.0 * (f.q + f.st * (f.u.1 - hip_y))
    } else {
        0.0
    }
}

/// 値を確かめる。
pub fn validate_smock(m: &SmockMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        let zero_ok = matches!(name, "smock_cuff_elastic" | "smock_flare" | "smock_pocket");
        if v < 0.0 || (v == 0.0 && !zero_ok) {
            return Err(fail(name, format!("{ja}は 0 より大きくしてください")));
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
    range("bust", m.bust, "バスト", BUST_RANGE)?;
    range("hip", m.hip, "ヒップ", HIP_RANGE)?;
    range("back_length", m.back_length, "背丈", BACK_LENGTH_RANGE)?;
    range("neck", m.neck, "首回り", NECK_RANGE)?;
    range("head", m.head, "頭まわり", HEAD_RANGE)?;
    range(
        "below_waist",
        m.below_waist,
        "ウエストから裾までの丈",
        LENGTH_RANGE,
    )?;
    range("bust_ease", m.bust_ease, "バストのゆとり", EASE_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 20.0))?;
    if m.hem_allowance < m.seam_allowance || m.hem_allowance > HEM_MAX {
        return Err(fail(
            "hem_allowance",
            format!("折り代は縫い代以上、{} cm 以下にしてください", cm(HEM_MAX)),
        ));
    }
    if !(0.0..=1.0).contains(&m.cuff_elastic) {
        return Err(fail(
            "smock_cuff_elastic",
            "袖口にゴムを通すは 0 か 1 にしてください",
        ));
    }
    if has_cuff_elastic(m) && m.hem_allowance < CASING_MIN {
        return Err(fail(
            "hem_allowance",
            format!(
                "袖口にゴムを通すときは、折り代を {} cm 以上にしてください（ゴム通しの幅）",
                cm(CASING_MIN)
            ),
        ));
    }
    range("smock_sleeve", m.sleeve, "袖丈", SLEEVE_RANGE)?;
    range("smock_cuff", m.cuff, "袖口の一周", CUFF_RANGE)?;
    if m.flare > FLARE_MAX {
        return Err(fail(
            "smock_flare",
            format!("裾の広がりは {} cm 以下にしてください", cm(FLARE_MAX)),
        ));
    }
    let f = frame(m);
    if f.st > SIDE_SLOPE_MAX {
        return Err(fail(
            "smock_flare",
            "丈に比べて裾の広がりが大きすぎます（裾の広がりを小さくするか、丈を長くしてください）",
        ));
    }
    if f.raglan < f.a - f.t + RAGLAN_SPARE {
        return Err(fail(
            "back_length",
            "背丈に比べてバストが大きく、ラグラン線が袖幅に届きません（背丈かバストを確かめてください）",
        ));
    }
    let (open, need) = (neck_round(m), m.head + HEAD_EASE);
    if open < need {
        return Err(fail(
            "bust_ease",
            format!(
                "平らに伸ばした衿ぐりの一周が {:.1} cm で、頭まわり + {} cm（{:.1} cm）より小さく、かぶれません（バストのゆとりを増やしてください）",
                open / 10.0,
                cm(HEAD_EASE),
                need / 10.0
            ),
        ));
    }
    let el = neck_elastic(m);
    if open < GATHER_MIN * el {
        return Err(fail(
            "neck",
            format!(
                "衿ぐりの一周 {:.1} cm が、ゴムの長さの目安 {} cm（首回り × {NECK_ELASTIC_RATIO}）の {GATHER_MIN} 倍より小さく、ギャザーが寄りません（首回りを確かめるか、バストのゆとりを増やしてください）",
                open / 10.0,
                cm(el)
            ),
        ));
    }
    let hr = hip_round(m, &f);
    if hr > 0.0 && hr < m.hip + HIP_EASE_MIN {
        return Err(fail(
            "bust_ease",
            format!(
                "ヒップの高さの一周が {:.1} cm で、ヒップ + {} cm より小さくなります（バストのゆとりか裾の広がりを増やしてください）",
                hr / 10.0,
                cm(HIP_EASE_MIN)
            ),
        ));
    }
    let min_sleeve = up5(f.cap - f.dip + UNDER_MIN);
    if m.sleeve < min_sleeve {
        return Err(fail(
            "smock_sleeve",
            format!(
                "袖丈は {} cm 以上にしてください（ラグラン線の下に、袖下が {} cm 以上要ります）",
                cm(min_sleeve),
                cm(UNDER_MIN)
            ),
        ));
    }
    if m.cuff > 2.0 * f.a {
        return Err(fail(
            "smock_cuff",
            format!(
                "袖口の一周は {} cm 以下にしてください（袖幅まで）",
                cm((2.0 * f.a).floor())
            ),
        ));
    }
    if m.pocket != 0.0 {
        range("smock_pocket", m.pocket, "ポケットの幅", POCKET_RANGE)?;
        let hi = 2.0 * (f.q / 2.0 - POCKET_CENTER).min(f.q / 2.0 - POCKET_SIDE);
        if m.pocket > hi {
            return Err(fail(
                "smock_pocket",
                format!(
                    "ポケットの幅は {} cm 以下にしてください（中心と脇の間に付けます）",
                    cm(hi.floor())
                ),
            ));
        }
        if pocket_drop(m) + pocket_depth(m) > m.below_waist - POCKET_ABOVE_HEM {
            return Err(fail(
                "smock_pocket",
                "丈が短く、ポケットが裾にかかります（ポケットの幅を小さくするか 0 にするか、丈を長くしてください）",
            ));
        }
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_smock(m: &SmockMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    let f = frame(m);
    let hr = hip_round(m, &f);
    if hr > 0.0 && hr < m.hip + HIP_EASE_WARN {
        w.push(fail(
            "bust_ease",
            format!(
                "ヒップまわりのゆとりが {:.0} cm と少なめです。服の上から着るので、バストのゆとりか裾の広がりを増やすと楽です",
                (hr - m.hip) / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。使わないものは 0。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmockInfo {
    /// ラグラン線（身頃と袖で同じ）・脇・袖下の長さ。
    pub raglan: f64,
    pub side: f64,
    pub underarm: f64,
    /// 平らに伸ばした衿ぐりの一周と、要る長さ（頭まわり + `HEAD_EASE`）。
    pub neck_round: f64,
    pub head_need: f64,
    /// 衿ぐりのゴムの長さの目安と、バイアステープの長さ。
    pub neck_elastic: f64,
    pub tape: f64,
    /// 袖口のゴムの長さの目安（ゴムなしは 0）。
    pub cuff_elastic: f64,
    /// 仕上がりのバストの一周・ヒップの高さの一周（裾がヒップより上なら 0）・裾の一周。
    pub bust_round: f64,
    pub hip_round: f64,
    pub hem_round: f64,
    /// 後ろ中心の丈（衿ぐりの中心から裾まで）。
    pub back_length: f64,
    /// 袖丈（衿ぐりから袖口まで）・袖幅・袖口の一周。
    pub sleeve: f64,
    pub sleeve_width: f64,
    pub cuff: f64,
    /// ポケットの幅・深さ・口の高さ（ウエストから下）。
    pub pocket: (f64, f64, f64),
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

/// パーツを (dx, dy) だけ動かす。
fn shift(p: &mut Piece, dx: f64, dy: f64) {
    let mv = |q: &mut Pt| *q = pt((q.x.value + dx, q.y.value + dy));
    for path in &mut p.paths {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in &mut p.labels {
        mv(&mut l.at);
    }
    p.outside = (p.outside.0 + dx, p.outside.1 + dy);
}

/// 身頃の輪郭（左の脇 → 左のラグラン線 → 衿ぐり → 右のラグラン線 → 右の脇 → 裾）。
/// `hx` は裾の折り代から縫い代を引いた分（縫い代の元線だけ。折り上げたときに脇に沿うよう、裾の線で折り返した向きに伸ばす）。
fn body_outline(m: &SmockMeasurements, f: &Frame, front: bool, role: Role, hx: f64) -> Vec<Path> {
    let (hm, hc) = hem_points(m, f);
    let neck = spline(role, &neck_points(f, neck_drop(f, front)));
    if hx > 1e-9 {
        let low = (f.hem.0 - f.st * hx, f.hem.1 - hx);
        let dn = |p: P| (p.0, p.1 - hx);
        vec![
            poly(role, &[mx(low), mx(f.hem), mx(f.u)]),
            poly(role, &[mx(f.u), mx(f.r)]),
            neck,
            poly(role, &[f.r, f.u]),
            poly(role, &[f.u, f.hem, low]),
            spline(role, &[low, dn(hm), dn(hc), dn(mx(hm)), mx(low)]),
        ]
    } else {
        vec![
            poly(role, &[mx(f.hem), mx(f.u)]),
            poly(role, &[mx(f.u), mx(f.r)]),
            neck,
            poly(role, &[f.r, f.u]),
            poly(role, &[f.u, f.hem]),
            spline(role, &[f.hem, hm, hc, mx(hm), mx(f.hem)]),
        ]
    }
}

/// 袖の輪郭（左の袖下 → 左のラグラン線 → 上の辺 → 右のラグラン線 → 右の袖下 → 袖口）。
/// `hx` は袖口の折り代から縫い代を引いた分（縫い代の元線だけ。袖口の線で折り返した向きに広げる）。
fn sleeve_outline(f: &Frame, role: Role, hx: f64) -> Vec<Path> {
    let y = f.r.1;
    let (top, us, cuff) = ((f.t, y), (f.a, y - f.cap), (f.c, f.yc));
    let taper = (f.a - f.c) / (us.1 - f.yc);
    let (left, right, hem) = if hx > 1e-9 {
        let low = (f.c + taper * hx, f.yc - hx);
        (
            vec![mx(low), mx(cuff), mx(us)],
            vec![us, cuff, low],
            [low, mx(low)],
        )
    } else {
        (vec![mx(cuff), mx(us)], vec![us, cuff], [cuff, mx(cuff)])
    };
    vec![
        poly(role, &left),
        poly(role, &[mx(us), mx(top)]),
        spline(role, &sleeve_top(f)),
        poly(role, &[top, us]),
        poly(role, &right),
        poly(role, &hem),
    ]
}

/// スモックの型紙: 前身頃、後ろ身頃、袖、（ポケット）の順（X-01）。
pub fn smock_pieces(m: &SmockMeasurements) -> Result<(Vec<Piece>, SmockInfo), Fail> {
    validate_smock(m)?;
    let f = frame(m);
    let seam = m.seam_allowance;
    let hx = m.hem_allowance - seam;
    let (_, hc) = hem_points(m, &f);
    let mut pk = (0.0, 0.0, 0.0);

    let body = |front: bool, name: &str, en: &str, ja: &str| {
        let mut paths = body_outline(m, &f, front, Role::Stitch, 0.0);
        paths.extend(body_outline(m, &f, front, Role::AllowanceBase, hx));
        let top = f.r.1 - neck_drop(&f, front);
        let mid = (hc.1 + top) / 2.0;
        let gl = 0.3 * (top - hc.1);
        paths.push(poly(Role::Grain, &[(0.0, mid - gl), (0.0, mid + gl)]));
        // 合印: 衿ぐりと裾の中心
        paths.push(notch((0.0, top), (0.0, -1.0)));
        paths.push(notch(hc, (0.0, 1.0)));
        Piece {
            name: name.into(),
            paths,
            labels: vec![label(
                (0.0, f.u.1 - 20.0),
                en,
                &format!("{ja}（1 枚）"),
                8.0,
            )],
            outside: (0.0, hc.1 - hx - 100.0),
        }
    };
    let mut front = body(true, "SmockFront", "SMOCK FRONT", "前身頃");
    let mut back = body(false, "SmockBack", "SMOCK BACK", "後ろ身頃");
    if m.pocket != 0.0 {
        let (pw, pd, drop) = (m.pocket, pocket_depth(m), pocket_drop(m));
        for s in [-1.0, 1.0] {
            front.paths.extend(pocket::placement_marks(
                s * f.q / 2.0 - pw / 2.0,
                -drop,
                pw,
                pd,
            ));
        }
        pk = (pw, pd, drop);
    }
    let back_dx = 2.0 * f.hem.0 + GAP + 2.0 * seam;
    shift(&mut back, back_dx, 0.0);

    let mut paths = sleeve_outline(&f, Role::Stitch, 0.0);
    paths.extend(sleeve_outline(&f, Role::AllowanceBase, hx));
    let (s_top, s_low) = (f.r.1 - f.dip, f.yc);
    let s_mid = (s_top + s_low) / 2.0;
    let gl = 0.3 * (s_top - s_low);
    paths.push(poly(Role::Grain, &[(0.0, s_mid - gl), (0.0, s_mid + gl)]));
    // 合印: 上の辺のまん中（肩の線）と袖口のまん中
    paths.push(notch((0.0, s_top), (0.0, -1.0)));
    paths.push(notch((0.0, s_low), (0.0, 1.0)));
    let mut sleeve = Piece {
        name: "SmockSleeve".into(),
        paths,
        labels: vec![label(
            (0.0, f.r.1 - f.cap - 20.0),
            "SMOCK SLEEVE",
            "袖（2 枚）",
            8.0,
        )],
        outside: (0.0, s_low - hx - 100.0),
    };
    let sleeve_dx = back_dx + f.hem.0 + GAP + 2.0 * seam + f.a.max(f.c);
    shift(&mut sleeve, sleeve_dx, 0.0);

    let mut out = vec![front, back, sleeve];
    if m.pocket != 0.0 {
        let x0 = sleeve_dx + f.a.max(f.c) + GAP + 2.0 * seam;
        let mut p = pocket::pocket_piece(pk.0, pk.1, seam, x0, f.r.1 - pk.1 - 40.0);
        p.name = "SmockPocket".into();
        p.labels[0].text_en = "SMOCK POCKET".into();
        p.labels[0].text_ja = "ポケット（2 枚）".into();
        out.push(p);
    }

    let round = neck_round(m);
    let info = SmockInfo {
        raglan: f.raglan,
        side: (f.hem.0 - f.u.0).hypot(f.u.1 - f.hem.1),
        underarm: (f.a - f.c).hypot(f.r.1 - f.cap - f.yc),
        neck_round: round,
        head_need: m.head + HEAD_EASE,
        neck_elastic: neck_elastic(m),
        tape: up5(round + TAPE_EXTRA),
        cuff_elastic: if has_cuff_elastic(m) {
            cuff_elastic_length(m)
        } else {
            0.0
        },
        bust_round: 4.0 * f.q,
        hip_round: hip_round(m, &f),
        hem_round: 2.0 * hem_len(m, &f),
        back_length: f.r.1 - BACK_DROP + m.below_waist,
        sleeve: m.sleeve,
        sleeve_width: 2.0 * f.a,
        cuff: m.cuff,
        pocket: pk,
    };
    Ok((out, info))
}

#[cfg(test)]
#[path = "smock_tests.rs"]
mod tests;
