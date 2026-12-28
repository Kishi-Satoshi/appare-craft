//! フレンチスリーブのトップス・チュニック（身頃から続いた短い袖の、織物のかぶりの服。仮の決め F-01〜F-20）。
//!
//! 独自の式の数値の製図。身頃原型（袖ぐり・袖山）は使わない:
//! - 前身頃・後ろ身頃: 左右つないだ 1 枚ずつ（中心が x = 0）。肩線をそのまま肩先の外へ伸ばして袖にする（F-03・F-04）。
//!   前後は衿ぐりの深さと前下がりだけが違い、肩・袖口・脇は同じ形（F-02）
//! - 袖口: 伸ばした肩線の先から脇の上端（袖ぐりの底）へ、少しくぼんだ 1 本の線（F-05）
//! - 脇: 袖ぐりの底から裾までまっすぐ。裾は脇で上がる曲線（F-06）
//! - 衿ぐり: 首の横の点を広げ、前後の深さを決める。あきなしでかぶれるかを、衿ぐりの一周と頭まわりで確かめる（F-07・F-08）
//! - 後ろあき: 後ろ中心のスラッシュあき（ボタンと糸ループ。F-09）。子どもの号は首が細いので、号の表で付ける
//! - 衿ぐりは見返し（前・後ろ 1 枚ずつ、接着芯。F-10）で始末する
//!
//! 座標は mm、ウエストが y = 0、上が +y。前身頃は中心が x = 0、後ろ身頃はその右、見返しは下に置く。

use crate::camisole::{BUST_UP, HIP_DOWN};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 首の付け根の横の点の高さ（後ろ中心の首の付け根 = 背丈 から上へ、mm。F-03）。
pub const NECK_RISE: f64 = 23.0;
/// 首の付け根の幅（中心から横の点まで）= 胸囲 ÷ 24 + これ（mm、F-03）。
pub const NECK_BASE_ADD: f64 = 34.0;
/// 肩線の傾き（横へ 1 行くと下へこれだけ。前後で同じ。F-03）。
pub const SHOULDER_SLOPE: f64 = 0.30;
/// 袖口の線のくぼみ ÷ 袖口の線のまっすぐな長さ（F-05）。
pub const ARMHOLE_HOLLOW: f64 = 0.06;
/// 袖口の一周の下限 = 胸囲 × これ + `ARM_EASE`（腕まわりの目安 + ゆとり。mm、F-05）。
pub const ARM_RATIO: f64 = 0.32;
pub const ARM_EASE: f64 = 80.0;
/// かぶって着られる下限: 衿ぐりの一周 + 後ろあき × 2 が、頭まわり + これ以上（mm、F-08）。
pub const HEAD_EASE: f64 = 20.0;
/// 衿ぐりの幅は、首の付け根の幅よりこれ以上広く、肩先よりこれ以上内に（mm、F-07）。
pub const NECK_WIDEN_MIN: f64 = 10.0;
pub const SHOULDER_KEEP: f64 = 30.0;
/// 衿ぐりの深さは、首の横の点よりこれ以上下に（前、後ろ。mm、F-07）。
pub const NECK_FRONT_MIN: f64 = 20.0;
pub const NECK_BACK_MIN: f64 = 10.0;
/// 前の衿ぐりの底は、胸の線よりこれ以上上に（mm、F-07）。後ろの衿ぐりの深さの上限（mm）。
pub const NECK_ABOVE_BUST: f64 = 50.0;
pub const NECK_BACK_MAX: f64 = 120.0;
/// 後ろあきの長さの範囲（mm、0 はなし。F-09）。あき止まりは胸の線よりこれ以上上に。
pub const SLIT_RANGE: (f64, f64) = (60.0, 200.0);
pub const SLIT_ABOVE_BUST: f64 = 20.0;
/// 見返しの幅（衿ぐりから、mm。F-10。肩に残す `SHOULDER_KEEP` + 袖の下限より狭いので、肩線にいつも収まる）と、
/// 後ろあきのあき止まりから見返しの下の端まで（mm）。
pub const FACING: f64 = 40.0;
pub const SLIT_BELOW: f64 = 25.0;
/// 袖の長さ（肩先から袖口まで、肩線に沿って）の範囲（mm、F-04）。
pub const SLEEVE_RANGE: (f64, f64) = (20.0, 120.0);
/// 袖ぐりの底の下がり（胸の線から下へ）の上限（mm、F-05）。
pub const DROP_MAX: f64 = 80.0;
/// 前下がり（前中心の裾を下げる量）の上限（mm、F-06）。
pub const FRONT_DROP_MAX: f64 = 40.0;
/// 裾の広がり（脇で片側）の上限（mm）と、脇の線の傾き（横 ÷ 縦）の上限（F-06）。
pub const FLARE_MAX: f64 = 150.0;
pub const SIDE_SLOPE_MAX: f64 = 0.35;
/// ゆとりの範囲（mm、F-02）。
pub const EASE_RANGE: (f64, f64) = (60.0, 400.0);
pub const HIP_EASE_RANGE: (f64, f64) = (40.0, 400.0);
/// 体の寸法と丈の範囲（mm、F-01）。
pub const BUST_RANGE: (f64, f64) = (450.0, 1400.0);
pub const HIP_RANGE: (f64, f64) = (450.0, 1500.0);
pub const SHOULDER_RANGE: (f64, f64) = (220.0, 520.0);
pub const BACK_LENGTH_RANGE: (f64, f64) = (200.0, 520.0);
pub const HEAD_RANGE: (f64, f64) = (450.0, 640.0);
pub const LENGTH_RANGE: (f64, f64) = (50.0, 800.0);
/// 裾の折り代の上限（mm。曲がった裾なので細く、F-06）。
pub const HEM_MAX: f64 = 40.0;
/// 袖が長く袖ぐりの底が高いと「腕を上げにくい」と知らせる境（袖の長さ、下がり。mm、F-19）。
pub const LONG_SLEEVE: f64 = 100.0;
pub const SHALLOW_DROP: f64 = 20.0;
/// 肩線に残る長さ（首の横の点から肩先まで）がこれより短いと「下着の肩ひもが見えやすい」と知らせる（mm、F-19）。
pub const STRAP_SHOW: f64 = 45.0;
/// 子どもの号の値（mm、F-12）: 衿ぐりを首の付け根から広げる量、後ろの衿ぐりの深さ、袖の長さ、袖ぐりの底の下がり、前下がり。
pub const KID_NECK_WIDEN: f64 = 25.0;
pub const KID_NECK_BACK: f64 = 20.0;
pub const KID_SLEEVE: f64 = 30.0;
pub const KID_DROP: f64 = 20.0;
pub const KID_FRONT_DROP: f64 = 5.0;
/// 子どもの号のバストのゆとり（mm、F-12。大人の既定 16 cm より小さく）。
pub const KID_BUST_EASE: f64 = 120.0;
/// 子どもの号の前の衿ぐりの深さ ÷ 背丈（5 mm 単位、F-12）。
pub const KID_NECK_FRONT_RATIO: f64 = 0.22;
/// 前身頃と後ろ身頃の間（出来上がり線どうし、mm）、段の間（縫い代の外から、mm）。
pub const GAP: f64 = 100.0;
pub const ROW_GAP: f64 = 60.0;

/// フレンチスリーブのトップスの採寸値と設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct FrenchMeasurements {
    pub bust: f64,
    pub hip: f64,
    pub shoulder_width: f64,
    pub back_length: f64,
    /// 頭まわり。
    pub head: f64,
    /// ウエストから裾までの丈。
    pub below_waist: f64,
    pub bust_ease: f64,
    pub hip_ease: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    /// 衿ぐりの幅（中心から首の横の点まで）。
    pub neck_width: f64,
    /// 衿ぐりの深さ（首の付け根の横の点の高さから中心の底まで）: 前、後ろ。
    pub neck_front: f64,
    pub neck_back: f64,
    /// 後ろあきの長さ（0 でなし）。
    pub slit: f64,
    /// 袖の長さ（肩先から袖口まで）。
    pub sleeve: f64,
    /// 袖ぐりの底の下がり（胸の線から下へ）。
    pub drop: f64,
    /// 裾の広がり（脇で片側）。
    pub flare: f64,
    /// 前下がり（前中心の裾を下げる量）。
    pub front_drop: f64,
}

impl Default for FrenchMeasurements {
    fn default() -> Self {
        FrenchMeasurements {
            bust: 830.0,
            hip: 910.0,
            shoulder_width: 380.0,
            back_length: 380.0,
            head: 560.0,
            below_waist: 200.0,
            bust_ease: 160.0,
            hip_ease: 120.0,
            seam_allowance: 10.0,
            hem_allowance: 20.0,
            neck_width: 130.0,
            neck_front: 100.0,
            neck_back: 30.0,
            slit: 0.0,
            sleeve: 50.0,
            drop: 30.0,
            flare: 0.0,
            front_drop: 15.0,
        }
    }
}

impl FrenchMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 10] {
        [
            ("bust", self.bust, "バスト"),
            ("hip", self.hip, "ヒップ"),
            ("shoulder_width", self.shoulder_width, "肩幅"),
            ("back_length", self.back_length, "背丈"),
            ("head", self.head, "頭まわり"),
            ("below_waist", self.below_waist, "ウエストから裾までの丈"),
            ("bust_ease", self.bust_ease, "バストのゆとり"),
            ("hip_ease", self.hip_ease, "ヒップのゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 8] {
        [
            (
                "french_neck_width",
                self.neck_width,
                "衿ぐりの幅（中心から首の横まで）",
            ),
            (
                "french_neck_front",
                self.neck_front,
                "前の衿ぐりの深さ（首の付け根の横の高さから）",
            ),
            (
                "french_neck_back",
                self.neck_back,
                "後ろの衿ぐりの深さ（首の付け根の横の高さから）",
            ),
            (
                "french_slit",
                self.slit,
                "後ろあきの長さ（ボタンとループ、0 でなし）",
            ),
            ("french_sleeve", self.sleeve, "袖の長さ（肩先から袖口まで）"),
            ("french_drop", self.drop, "袖ぐりの底の下がり（胸の線から）"),
            (
                "french_flare",
                self.flare,
                "裾の広がり（脇で片側、0 でヒップからまっすぐ）",
            ),
            (
                "french_front_drop",
                self.front_drop,
                "前下がり（前中心の裾を下げる量、0 でなし）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 18] {
        [
            ("bust", &mut self.bust),
            ("hip", &mut self.hip),
            ("shoulder_width", &mut self.shoulder_width),
            ("back_length", &mut self.back_length),
            ("head", &mut self.head),
            ("below_waist", &mut self.below_waist),
            ("bust_ease", &mut self.bust_ease),
            ("hip_ease", &mut self.hip_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("french_neck_width", &mut self.neck_width),
            ("french_neck_front", &mut self.neck_front),
            ("french_neck_back", &mut self.neck_back),
            ("french_slit", &mut self.slit),
            ("french_sleeve", &mut self.sleeve),
            ("french_drop", &mut self.drop),
            ("french_flare", &mut self.flare),
            ("french_front_drop", &mut self.front_drop),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 首の付け根の幅（中心から横の点まで、mm。F-03）。
pub fn neck_base(bust: f64) -> f64 {
    bust / 24.0 + NECK_BASE_ADD
}

/// 子どもの号の頭まわり（mm、5 mm 単位。身長 cm から。F-12）: 100 で 51 cm、150 で 55 cm。
pub fn kid_head(height_cm: f64) -> f64 {
    round5(510.0 + 0.8 * (height_cm - 100.0))
}

/// 子どもの号の衿ぐりの幅・前の衿ぐりの深さ（mm、5 mm 単位。F-12）。
pub fn kid_neck_width(bust: f64) -> f64 {
    round5(neck_base(bust) + KID_NECK_WIDEN)
}
pub fn kid_neck_front(back_length: f64) -> f64 {
    round5(KID_NECK_FRONT_RATIO * back_length)
}

/// 製図の骨組み（前後で同じもの）。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 首の付け根の横の点の高さ。
    h0: f64,
    /// 袖ぐりの底（脇の上端）の高さ。
    ya: f64,
    /// 脇の線の傾き（下へ 1 行くと外へ st）。
    st: f64,
    /// 裾の脇の上がり。
    lift: f64,
    /// (バスト + ゆとり) ÷ 4。
    q: f64,
    /// 首の横の点、袖口の上の端（肩線の先）、袖口の線の途中、袖ぐりの底、裾の脇。
    n: P,
    e: P,
    mid: P,
    a: P,
    hem: P,
}

fn frame(m: &FrenchMeasurements) -> Frame {
    let h0 = m.back_length + NECK_RISE;
    let n0 = neck_base(m.bust);
    let k = SHOULDER_SLOPE.hypot(1.0);
    let on_shoulder = |x: f64| (x, h0 - SHOULDER_SLOPE * (x - n0));
    let n = on_shoulder(m.neck_width);
    let sp = on_shoulder(m.shoulder_width / 2.0);
    let e = (sp.0 + m.sleeve / k, sp.1 - m.sleeve * SHOULDER_SLOPE / k);
    let ya = BUST_UP * m.back_length - m.drop;
    let q = (m.bust + m.bust_ease) / 4.0;
    let h = q.max((m.hip + m.hip_ease) / 4.0);
    let fall = ya + m.below_waist;
    let s_hip = (h - q) / (ya + HIP_DOWN * m.back_length);
    let st = if fall > 0.0 {
        s_hip + m.flare / fall
    } else {
        0.0
    };
    let xe = (q + st * fall) / (1.0 + st * st / 2.0);
    let lift = st * xe / 2.0;
    let a = (q, ya);
    let hem_y = -m.below_waist + lift;
    let hem = (q + st * (ya - hem_y), hem_y);
    // 袖口の線の途中: まっすぐな線のまん中を、体の側へ少しくぼませる
    let (dx, dy) = (a.0 - e.0, a.1 - e.1);
    let len = dx.hypot(dy).max(1e-9);
    // (dx, dy) は下向き。左へ回した向き (dy, -dx) は x が負 = 体の側
    let inward = (dy / len, -dx / len);
    let mid = (
        (e.0 + a.0) / 2.0 + ARMHOLE_HOLLOW * len * inward.0,
        (e.1 + a.1) / 2.0 + ARMHOLE_HOLLOW * len * inward.1,
    );
    Frame {
        h0,
        ya,
        st,
        lift,
        q,
        n,
        e,
        mid,
        a,
        hem,
    }
}

fn mx(p: P) -> P {
    (-p.0, p.1)
}

/// 衿ぐりの線の点（左の首の横 → 中心の底 → 右の首の横）。半径 `a`（横）、底の高さ `yc`、首の横の高さ `yn` の楕円の下半分。
fn neck_points(a: f64, yn: f64, yc: f64) -> Vec<P> {
    let d = yn - yc;
    let at = |deg: f64| {
        let t = deg.to_radians();
        (a * t.sin(), yc + d * (1.0 - t.cos()))
    };
    let (p30, p60) = (at(30.0), at(60.0));
    vec![(-a, yn), mx(p60), mx(p30), (0.0, yc), p30, p60, (a, yn)]
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// 衿ぐりの底の高さ: 前、後ろ。
fn neck_low(m: &FrenchMeasurements, f: &Frame, front: bool) -> f64 {
    f.h0 - if front { m.neck_front } else { m.neck_back }
}

/// 衿ぐりの一周（前 + 後ろ。出来上がり線、mm）。
pub fn neck_round(m: &FrenchMeasurements) -> f64 {
    let f = frame(m);
    [true, false]
        .into_iter()
        .map(|front| spline_len(&neck_points(f.n.0, f.n.1, neck_low(m, &f, front))))
        .sum()
}

/// 頭を通す開きの長さ（衿ぐりの一周 + 後ろあき × 2、mm。F-08）。
pub fn opening(m: &FrenchMeasurements) -> f64 {
    neck_round(m) + 2.0 * m.slit
}

/// あきなしでかぶれるようにする後ろあきの長さ（mm、5 mm 単位に切り上げ。足りていれば 0。F-09・F-12）。
pub fn slit_for(m: &FrenchMeasurements) -> f64 {
    let lack = (m.head + HEAD_EASE - neck_round(m)) / 2.0;
    if lack <= 0.0 {
        0.0
    } else {
        ((lack / 5.0).ceil() * 5.0).max(SLIT_RANGE.0)
    }
}

/// 袖口の一周（前 + 後ろの袖口の線、mm。F-05）。
pub fn armhole_round(m: &FrenchMeasurements) -> f64 {
    let f = frame(m);
    2.0 * spline_len(&[f.e, f.mid, f.a])
}

fn hem_len(m: &FrenchMeasurements, f: &Frame, front: bool) -> f64 {
    let (hm, hc) = hem_points(m, f, front);
    2.0 * spline_len(&[hc, hm, f.hem])
}

/// 裾の中ほどと中心の点（前は前下がりの分だけ下げる）。
fn hem_points(m: &FrenchMeasurements, f: &Frame, front: bool) -> (P, P) {
    let d = if front { m.front_drop } else { 0.0 };
    (
        (f.hem.0 / 2.0, -m.below_waist + f.lift / 4.0 - 0.75 * d),
        (0.0, -m.below_waist - d),
    )
}

/// 値を確かめる。
pub fn validate_french(m: &FrenchMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        let zero_ok = matches!(
            name,
            "french_slit" | "french_drop" | "french_flare" | "french_front_drop"
        );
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
    range("shoulder_width", m.shoulder_width, "肩幅", SHOULDER_RANGE)?;
    range("back_length", m.back_length, "背丈", BACK_LENGTH_RANGE)?;
    range("head", m.head, "頭まわり", HEAD_RANGE)?;
    range(
        "below_waist",
        m.below_waist,
        "ウエストから裾までの丈",
        LENGTH_RANGE,
    )?;
    range("bust_ease", m.bust_ease, "バストのゆとり", EASE_RANGE)?;
    range("hip_ease", m.hip_ease, "ヒップのゆとり", HIP_EASE_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 20.0))?;
    if m.hem_allowance < m.seam_allowance || m.hem_allowance > HEM_MAX {
        return Err(fail(
            "hem_allowance",
            format!(
                "裾の折り代は縫い代以上、{} cm 以下にしてください（曲がった裾なので細く折ります）",
                cm(HEM_MAX)
            ),
        ));
    }
    range("french_sleeve", m.sleeve, "袖の長さ", SLEEVE_RANGE)?;
    range("french_drop", m.drop, "袖ぐりの底の下がり", (0.0, DROP_MAX))?;
    range("french_flare", m.flare, "裾の広がり", (0.0, FLARE_MAX))?;
    range(
        "french_front_drop",
        m.front_drop,
        "前下がり",
        (0.0, FRONT_DROP_MAX),
    )?;
    // 衿ぐりの幅: 首の付け根より広く、肩先より内に（5 mm 単位に丸めて伝える）
    let n0 = neck_base(m.bust);
    let lo = ((n0 + NECK_WIDEN_MIN) / 5.0).ceil() * 5.0;
    let hi = ((m.shoulder_width / 2.0 - SHOULDER_KEEP) / 5.0).floor() * 5.0;
    if hi < lo {
        return Err(fail(
            "shoulder_width",
            "胸囲に比べて肩幅が狭く、衿ぐりを取れません（肩幅を広くしてください）",
        ));
    }
    if m.neck_width < lo || m.neck_width > hi {
        return Err(fail(
            "french_neck_width",
            format!(
                "衿ぐりの幅は {}〜{} cm にしてください（首の付け根より 1 cm 以上広く、肩先より 3 cm 以上内に）",
                cm(lo),
                cm(hi)
            ),
        ));
    }
    let f = frame(m);
    let yb = BUST_UP * m.back_length;
    // 衿ぐりの深さ: 首の横の点より下、前は胸の線より上
    let side_drop = f.h0 - f.n.1;
    let flo = ((side_drop + NECK_FRONT_MIN) / 5.0).ceil() * 5.0;
    let fhi = ((f.h0 - yb - NECK_ABOVE_BUST) / 5.0).floor() * 5.0;
    if m.neck_front < flo || m.neck_front > fhi {
        return Err(fail(
            "french_neck_front",
            format!(
                "前の衿ぐりの深さは {}〜{} cm にしてください（首の横の点より 2 cm 以上下、胸の線より 5 cm 以上上）",
                cm(flo),
                cm(fhi)
            ),
        ));
    }
    let blo = ((side_drop + NECK_BACK_MIN) / 5.0).ceil() * 5.0;
    let bhi = m.neck_front.min(NECK_BACK_MAX);
    if m.neck_back < blo || m.neck_back > bhi {
        return Err(fail(
            "french_neck_back",
            format!(
                "後ろの衿ぐりの深さは {}〜{} cm にしてください（首の横の点より 1 cm 以上下、前の衿ぐりより浅く）",
                cm(blo),
                cm(bhi)
            ),
        ));
    }
    if m.slit != 0.0 {
        let shi =
            (SLIT_RANGE.1).min(((f.h0 - m.neck_back - yb - SLIT_ABOVE_BUST) / 5.0).floor() * 5.0);
        if m.slit < SLIT_RANGE.0 || m.slit > shi {
            return Err(fail(
                "french_slit",
                format!(
                    "後ろあきの長さは 0（なし）か {}〜{} cm にしてください（あき止まりは胸の線より 2 cm 以上上）",
                    cm(SLIT_RANGE.0),
                    cm(shi.max(SLIT_RANGE.0))
                ),
            ));
        }
    }
    if f.st > SIDE_SLOPE_MAX {
        return Err(fail(
            "french_flare",
            "丈に比べて裾の広がりが大きすぎます（裾の広がりを小さくするか、丈を長くしてください）",
        ));
    }
    if f.hem.1 > f.ya - 30.0 {
        return Err(fail(
            "below_waist",
            "丈が短すぎて、脇の縫い目がなくなります（丈を長くしてください）",
        ));
    }
    // 腕が通る袖口
    let arm = armhole_round(m);
    let arm_min = ARM_RATIO * m.bust + ARM_EASE;
    if arm < arm_min {
        return Err(fail(
            "french_drop",
            format!(
                "袖口の一周が {:.1} cm で、腕が通りにくくなります（{:.1} cm 以上に。袖ぐりの底の下がりを大きくしてください）",
                arm / 10.0,
                arm_min / 10.0
            ),
        ));
    }
    // かぶって着られる開き
    let open = opening(m);
    if open < m.head + HEAD_EASE {
        let need = slit_for(&FrenchMeasurements {
            slit: 0.0,
            ..m.clone()
        });
        return Err(fail(
            if m.slit != 0.0 {
                "french_slit"
            } else {
                "french_neck_width"
            },
            format!(
                "頭を通す開きが {:.1} cm で、頭まわり + 2 cm（{:.1} cm）に足りません（衿ぐりを広く・深くするか、後ろあきの長さを {} cm 以上にしてください）",
                open / 10.0,
                (m.head + HEAD_EASE) / 10.0,
                cm(need)
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_french(m: &FrenchMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.sleeve >= LONG_SLEEVE && m.drop < SHALLOW_DROP {
        w.push(fail(
            "french_drop",
            "袖が長く袖ぐりの底が高いので、腕を上げにくいかもしれません（袖ぐりの底の下がりを 2 cm 以上に）",
        ));
    }
    let k = SHOULDER_SLOPE.hypot(1.0);
    let keep = (m.shoulder_width / 2.0 - m.neck_width) * k;
    if keep < STRAP_SHOW {
        w.push(fail(
            "french_neck_width",
            format!(
                "衿ぐりが広く、肩に残る幅が {:.1} cm です。下着の肩ひもが見えやすくなります（衿ぐりの幅を狭くして、後ろあきを付ける形も）",
                keep / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrenchInfo {
    /// 脇の縫い目（袖ぐりの底から裾まで。前後同じ）。
    pub side: f64,
    /// 肩の縫い目（首の横の点から袖口まで。前後同じ）。
    pub shoulder: f64,
    /// 衿ぐり（出来上がり線）: 前、後ろ。見返しの衿ぐりも同じ線。
    pub neck_front: f64,
    pub neck_back: f64,
    /// 頭を通す開き（衿ぐりの一周 + 後ろあき × 2）。
    pub opening: f64,
    /// 後ろあきの長さ（なしは 0）。
    pub slit: f64,
    /// 袖口の一周。
    pub armhole_round: f64,
    /// 仕上がりのバスト・ヒップ（腰の線が裾より下なら 0）・裾回り。
    pub bust_round: f64,
    pub hip_round: f64,
    pub hem_round: f64,
    /// 着丈（後ろ中心の衿ぐりの底から裾まで）と、後ろ中心の首の付け根（背丈の上の端）から裾まで。
    pub back_length: f64,
    pub nape_length: f64,
    /// 裄丈の目安（後ろ中心から肩線に沿って袖口まで）。
    pub reach: f64,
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

/// 身頃の輪郭（左の脇 → 左の袖口 → 左の肩 → 衿ぐり → 右の肩 → 右の袖口 → 右の脇 → 裾）。
/// `hx` は裾の折り代から縫い代を引いた分（縫い代の元線だけ）。
fn body_outline(m: &FrenchMeasurements, f: &Frame, front: bool, role: Role, hx: f64) -> Vec<Path> {
    let low = (hx > 1e-9).then(|| {
        let (dx, dy) = (f.a.0 - f.hem.0, f.a.1 - f.hem.1);
        (f.hem.0 + dx * hx / dy, f.hem.1 - hx)
    });
    let dn = |p: P| (p.0, p.1 - hx);
    let (hm, hc) = hem_points(m, f, front);
    let mut out = Vec::new();
    match low {
        Some(l) => out.push(poly(role, &[mx(l), mx(f.hem), mx(f.a)])),
        None => out.push(poly(role, &[mx(f.hem), mx(f.a)])),
    }
    out.push(spline(role, &[mx(f.a), mx(f.mid), mx(f.e)]));
    out.push(poly(role, &[mx(f.e), mx(f.n)]));
    out.push(spline(
        role,
        &neck_points(f.n.0, f.n.1, neck_low(m, f, front)),
    ));
    out.push(poly(role, &[f.n, f.e]));
    out.push(spline(role, &[f.e, f.mid, f.a]));
    match low {
        Some(l) => {
            out.push(poly(role, &[f.a, f.hem, l]));
            out.push(spline(role, &[l, dn(hm), dn(hc), dn(mx(hm)), mx(l)]));
        }
        None => {
            out.push(poly(role, &[f.a, f.hem]));
            out.push(spline(role, &[f.hem, hm, hc, mx(hm), mx(f.hem)]));
        }
    }
    out
}

/// 見返しの外の端（肩線の上の点と、中心の底の高さ）。
fn facing_edge(m: &FrenchMeasurements, f: &Frame, front: bool) -> (P, f64) {
    let k = SHOULDER_SLOPE.hypot(1.0);
    let n2 = (f.n.0 + FACING / k, f.n.1 - FACING * SHOULDER_SLOPE / k);
    let yc = neck_low(m, f, front);
    let mut low = yc - FACING;
    if !front && m.slit > 0.0 {
        low = low.min(yc - m.slit - SLIT_BELOW);
    }
    (n2, low)
}

/// 見返しの輪郭（左の肩 → 衿ぐり → 右の肩 → 外の端）。
fn facing_outline(m: &FrenchMeasurements, f: &Frame, front: bool, role: Role) -> Vec<Path> {
    let (n2, low) = facing_edge(m, f, front);
    let mut outer = neck_points(n2.0, n2.1, low);
    outer.reverse();
    vec![
        poly(role, &[mx(n2), mx(f.n)]),
        spline(role, &neck_points(f.n.0, f.n.1, neck_low(m, f, front))),
        poly(role, &[f.n, n2]),
        spline(role, &outer),
    ]
}

/// フレンチスリーブのトップスの型紙: 前身頃、後ろ身頃、前見返し、後ろ見返しの順。
pub fn french_pieces(m: &FrenchMeasurements) -> Result<(Vec<Piece>, FrenchInfo), Fail> {
    validate_french(m)?;
    let f = frame(m);
    let seam = m.seam_allowance;
    let hx = m.hem_allowance - seam;
    let k = SHOULDER_SLOPE.hypot(1.0);
    let yb_low = neck_low(m, &f, false);
    let slit_stop = (0.0, yb_low - m.slit);

    let body = |front: bool, name: &str, en: &str, ja: &str| {
        let mut paths = body_outline(m, &f, front, Role::Stitch, 0.0);
        paths.extend(body_outline(m, &f, front, Role::AllowanceBase, hx));
        let (_, hc) = hem_points(m, &f, front);
        let top = neck_low(m, &f, front) - if front { 0.0 } else { m.slit };
        let (lo, hi) = (hc.1, top);
        let mid = (lo + hi) / 2.0;
        let gl = 0.3 * (hi - lo);
        paths.push(poly(Role::Grain, &[(0.0, mid - gl), (0.0, mid + gl)]));
        // 合印: ウエストの高さの脇（左右）、衿ぐりと裾の中心
        if f.hem.1 < -10.0 {
            let w = (f.q + f.st * f.ya, 0.0);
            paths.push(notch(w, (-1.0, 0.0)));
            paths.push(notch(mx(w), (1.0, 0.0)));
        }
        if front || m.slit == 0.0 {
            paths.push(notch((0.0, neck_low(m, &f, front)), (0.0, -1.0)));
        }
        paths.push(notch(hc, (0.0, 1.0)));
        Piece {
            name: name.into(),
            paths,
            labels: vec![label(
                (0.0, mid - gl - 25.0),
                en,
                &format!("{ja}（1 枚）"),
                8.0,
            )],
            outside: (0.0, hc.1 - hx - 100.0),
        }
    };
    // 後ろあき: 後ろ中心の衿ぐりからあき止まりまでの切り込みの線と、あき止まりの合印
    let slit_marks = |p: &mut Piece| {
        if m.slit > 0.0 {
            p.paths.push(poly(Role::Dart, &[(0.0, yb_low), slit_stop]));
            p.paths.push(poly(
                Role::Notch,
                &[
                    (slit_stop.0 - 2.5, slit_stop.1),
                    (slit_stop.0 + 2.5, slit_stop.1),
                ],
            ));
        }
    };
    let front = body(true, "FrenchFront", "FRENCH SLEEVE FRONT", "前身頃");
    let mut back = body(false, "FrenchBack", "FRENCH SLEEVE BACK", "後ろ身頃");
    slit_marks(&mut back);
    let wide = f.e.0.max(f.hem.0);
    let back_dx = 2.0 * wide + GAP;
    shift(&mut back, back_dx, 0.0);

    let facing = |front: bool, name: &str, en: &str, ja: &str| {
        let mut paths = facing_outline(m, &f, front, Role::Stitch);
        paths.extend(facing_outline(m, &f, front, Role::AllowanceBase));
        let (n2, low) = facing_edge(m, &f, front);
        let yc = neck_low(m, &f, front);
        // 地の目線: 幅の半分の所で、外の端と衿ぐりの間に縦に引く
        let gx = 0.5 * f.n.0;
        let on =
            |a: f64, yn: f64, yl: f64| yl + (yn - yl) * (1.0 - (1.0 - (gx / a).powi(2)).sqrt());
        let (g0, g1) = (on(n2.0, n2.1, low) + 6.0, on(f.n.0, f.n.1, yc) - 6.0);
        paths.push(poly(Role::Grain, &[(gx, g0), (gx, g1.max(g0 + 10.0))]));
        if front || m.slit == 0.0 {
            paths.push(notch((0.0, yc), (0.0, -1.0)));
        }
        Piece {
            name: name.into(),
            paths,
            labels: vec![label((0.0, low + 10.0), en, &format!("{ja}（1 枚）"), 4.0)],
            outside: (0.0, low - 100.0),
        }
    };
    let mut ff = facing(true, "FrenchFrontFacing", "FRONT NECK FACING", "前見返し");
    let mut bf = facing(false, "FrenchBackFacing", "BACK NECK FACING", "後ろ見返し");
    slit_marks(&mut bf);
    // 見返しは身頃の裾（折り代の下）より下の段に置く
    let body_low = -m.below_waist - m.front_drop - hx - seam;
    let row_top = body_low - ROW_GAP - seam;
    shift(&mut ff, 0.0, row_top - f.n.1);
    shift(&mut bf, back_dx, row_top - f.n.1);

    let hip_y = -HIP_DOWN * m.back_length;
    let hip_round = if hip_y > f.hem.1 {
        4.0 * (f.q + f.st * (f.ya - hip_y))
    } else {
        0.0
    };
    let nf = spline_len(&neck_points(f.n.0, f.n.1, neck_low(m, &f, true)));
    let nb = spline_len(&neck_points(f.n.0, f.n.1, yb_low));
    let info = FrenchInfo {
        side: (f.a.0 - f.hem.0).hypot(f.a.1 - f.hem.1),
        shoulder: (f.e.0 - f.n.0) * k,
        neck_front: nf,
        neck_back: nb,
        opening: nf + nb + 2.0 * m.slit,
        slit: m.slit,
        armhole_round: armhole_round(m),
        bust_round: 4.0 * f.q,
        hip_round,
        hem_round: hem_len(m, &f, true) + hem_len(m, &f, false),
        back_length: yb_low + m.below_waist,
        nape_length: m.back_length + m.below_waist,
        reach: f.e.0 * k,
    };
    Ok((vec![front, back, ff, bf], info))
}

#[cfg(test)]
#[path = "french_tests.rs"]
mod tests;
