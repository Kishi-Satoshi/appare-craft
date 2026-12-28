//! エプロン（胸当てつき・腰だけ。織物、平らな 1 枚の本体とひも。仮の決め E-01〜E-20）。
//!
//! 独自の式の数値の製図。身頃原型は使わない:
//! - 本体: 左右つないだ 1 枚（中心が x = 0）。胸当ての上の辺・左右の袖ぐりのカーブ（楕円の 4 分の 1）・まっすぐな脇・裾（E-02・E-03）
//! - 既定は「後ろで交差する肩ひも」（E-05）: 肩ひも 2 本の両端を縫い付け、頭からかぶって着る。結ぶひもがない
//! - 「首ひもと腰ひもで結ぶ」（E-07）: 首ひも 1 本（両端を縫い付ける輪）と、腰ひも 2 本
//! - 「腰エプロンにする」（E-08）: 胸当てのない長方形の本体・ベルト 1 枚・腰ひも 2 本
//! - ポケット（E-09）: 本体の中心に 1 枚（幅 0 でなし）
//!
//! 結ぶひもを使う 2 つの形は、子どもの号では画面で選べない（E-12。欄の既定は 0）。
//!
//! 座標は mm、ウエストが y = 0、上が +y。本体は中心が x = 0、ポケットはその右、ひもは下に置く。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::pocket;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 服の上から着けるので、ウエストに足す分（mm、E-04）。
pub const WAIST_EASE: f64 = 100.0;
/// 肩ひもが肩の上を通る点: 中心から 胸囲 ÷ 24 + これ（mm。首の付け根の横から 3 cm 外、E-05）。
pub const SHOULDER_X_ADD: f64 = 64.0;
/// 前は胸のふくらみの分だけ長く見る（mm、E-05）。
pub const FRONT_EXTRA: f64 = 20.0;
/// 肩ひもの、着て合わせるための余分（mm、E-05）。
pub const STRAP_ADJUST: f64 = 30.0;
/// 首ひもの式: 首の付け根の横の高さ（背丈の上の端から、mm）、後ろの首まわりの半分 ÷ 首の付け根の幅、余分（mm、E-07）。
pub const NECK_RISE: f64 = 23.0;
pub const NECK_BACK_RATIO: f64 = 1.1;
pub const NECK_ADJUST: f64 = 30.0;
/// 頭を通す輪は、頭まわり + これ以上（mm、E-06）。
pub const HEAD_EASE: f64 = 20.0;
/// 胸当ての上の端から首の付け根までに空ける長さの下限（mm、E-03）。
pub const BIB_BELOW_NECK: f64 = 40.0;
/// 袖ぐりのカーブの幅（本体の幅の半分 − 胸当ての幅の半分）の下限（mm、E-03）。
pub const ARMHOLE_MIN: f64 = 50.0;
/// 肩ひも・首ひもの内の端どうしの間の下限（mm、E-03）。
pub const BIB_BETWEEN_MIN: f64 = 40.0;
/// ポケット: 深さ ÷ 幅、深さの上限、口の高さ（ウエストから下）÷ 丈 とその上限、底から裾までの下限、脇に残す幅（mm、E-09）。
pub const POCKET_DEPTH_RATIO: f64 = 0.6;
pub const POCKET_DEPTH_MAX: f64 = 200.0;
pub const POCKET_DROP_RATIO: f64 = 0.2;
pub const POCKET_DROP_MAX: f64 = 100.0;
pub const POCKET_ABOVE_HEM: f64 = 30.0;
pub const POCKET_SIDE: f64 = 50.0;
pub const POCKET_RANGE: (f64, f64) = (100.0, 400.0);
/// 後ろの開き（片側）がこれより広いと注意（mm、E-18）。
pub const GAP_WARN: f64 = 100.0;
/// 範囲（mm、E-01）。
pub const WAIST_RANGE: (f64, f64) = (400.0, 1300.0);
pub const BUST_RANGE: (f64, f64) = (450.0, 1400.0);
pub const BACK_LENGTH_RANGE: (f64, f64) = (200.0, 520.0);
pub const HEAD_RANGE: (f64, f64) = (450.0, 640.0);
pub const LENGTH_RANGE: (f64, f64) = (200.0, 900.0);
pub const WIDTH_RANGE: (f64, f64) = (300.0, 1200.0);
pub const BIB_WIDTH_RANGE: (f64, f64) = (120.0, 400.0);
pub const BIB_MIN: f64 = 100.0;
pub const STRAP_RANGE: (f64, f64) = (15.0, 50.0);
pub const TIE_RANGE: (f64, f64) = (300.0, 1200.0);
pub const HEM_MAX: f64 = 50.0;
/// 子どもの号の値（E-11）: 本体の幅 ÷ ヒップ、胸当ての幅 ÷ 胸囲、胸当ての高さ ÷ 背丈、丈 ÷ 身長、ひもの幅（mm）、ポケットの幅 ÷ 本体の幅。
pub const KID_WIDTH_RATIO: f64 = 0.9;
pub const KID_BIB_WIDTH_RATIO: f64 = 0.31;
pub const KID_BIB_RATIO: f64 = 0.7;
pub const KID_LENGTH_RATIO: f64 = 0.3;
pub const KID_STRAP: f64 = 25.0;
pub const KID_POCKET_RATIO: f64 = 0.4;
/// 本体とポケットの間（出来上がり線どうし、mm）、段の間（縫い代の外から、mm）。
pub const GAP: f64 = 100.0;
pub const ROW_GAP: f64 = 60.0;

/// エプロンの採寸値と設定（mm、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct ApronMeasurements {
    pub waist: f64,
    pub bust: f64,
    pub back_length: f64,
    pub head: f64,
    pub seam_allowance: f64,
    /// 裾と胸当ての上の辺の折り代（三つ折り）。
    pub hem_allowance: f64,
    /// ウエストから裾までの丈。
    pub length: f64,
    /// 本体の幅（脇から脇まで）。
    pub width: f64,
    /// 胸当ての上の辺の幅。
    pub bib_width: f64,
    /// 胸当ての高さ（ウエストから上の辺まで）。
    pub bib: f64,
    /// ひもの幅（肩ひも・首ひも・腰ひも・ベルト。仕上がり）。
    pub strap_width: f64,
    /// ポケットの幅（0 でなし）。
    pub pocket: f64,
    /// 首ひもと腰ひもで結ぶ（0/1）。
    pub tie: f64,
    /// 腰ひもの長さ（1 本、仕上がり）。
    pub tie_length: f64,
    /// 腰エプロンにする（0/1。胸当てなし）。
    pub waist_only: f64,
}

impl Default for ApronMeasurements {
    fn default() -> Self {
        ApronMeasurements {
            waist: 640.0,
            bust: 830.0,
            back_length: 380.0,
            head: 560.0,
            seam_allowance: 10.0,
            hem_allowance: 30.0,
            length: 550.0,
            width: 800.0,
            bib_width: 260.0,
            bib: 270.0,
            strap_width: 30.0,
            pocket: 300.0,
            tie: 0.0,
            tie_length: 700.0,
            waist_only: 0.0,
        }
    }
}

impl ApronMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 6] {
        [
            ("waist", self.waist, "ウエスト"),
            ("bust", self.bust, "バスト"),
            ("back_length", self.back_length, "背丈"),
            ("head", self.head, "頭まわり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            (
                "hem_allowance",
                self.hem_allowance,
                "裾と胸当ての上の折り代（三つ折り）",
            ),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 9] {
        [
            ("apron_length", self.length, "ウエストから裾までの丈"),
            ("apron_width", self.width, "本体の幅（脇から脇まで）"),
            ("apron_bib_width", self.bib_width, "胸当ての上の辺の幅"),
            (
                "apron_bib",
                self.bib,
                "胸当ての高さ（ウエストから上の辺まで）",
            ),
            (
                "apron_strap",
                self.strap_width,
                "ひもの幅（肩ひも・首ひも・腰ひも・ベルト、仕上がり）",
            ),
            ("apron_pocket", self.pocket, "ポケットの幅（0 でなし）"),
            (
                "apron_tie",
                self.tie,
                "首ひもと腰ひもで結ぶ（切ると、後ろで交差する肩ひも）",
            ),
            (
                "apron_tie_length",
                self.tie_length,
                "腰ひもの長さ（1 本、仕上がり）",
            ),
            (
                "apron_waist",
                self.waist_only,
                "腰エプロンにする（胸当てなし。ベルトと腰ひも）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 15] {
        [
            ("waist", &mut self.waist),
            ("bust", &mut self.bust),
            ("back_length", &mut self.back_length),
            ("head", &mut self.head),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("apron_length", &mut self.length),
            ("apron_width", &mut self.width),
            ("apron_bib_width", &mut self.bib_width),
            ("apron_bib", &mut self.bib),
            ("apron_strap", &mut self.strap_width),
            ("apron_pocket", &mut self.pocket),
            ("apron_tie", &mut self.tie),
            ("apron_tie_length", &mut self.tie_length),
            ("apron_waist", &mut self.waist_only),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

fn up5(v: f64) -> f64 {
    ((v - 1e-9) / 5.0).ceil() * 5.0
}

/// 腰エプロン（胸当てなし）か。
pub fn is_waist(m: &ApronMeasurements) -> bool {
    m.waist_only >= 0.5
}

/// 結ぶひも（腰ひも）を使う形か: 腰エプロンか、「首ひもと腰ひもで結ぶ」。
pub fn has_ties(m: &ApronMeasurements) -> bool {
    is_waist(m) || m.tie >= 0.5
}

/// 後ろで交差する肩ひもの形か（既定）。
pub fn is_cross(m: &ApronMeasurements) -> bool {
    !has_ties(m)
}

/// 子どもの号の値（mm、E-11）。
pub fn kid_width(hip: f64) -> f64 {
    (KID_WIDTH_RATIO * hip / 10.0).round() * 10.0
}
pub fn kid_bib_width(bust: f64) -> f64 {
    round5(KID_BIB_WIDTH_RATIO * bust)
}
pub fn kid_bib(back_length: f64) -> f64 {
    round5(KID_BIB_RATIO * back_length)
}
pub fn kid_length(height_cm: f64) -> f64 {
    round5(KID_LENGTH_RATIO * height_cm * 10.0)
}
pub fn kid_pocket(width: f64) -> f64 {
    (KID_POCKET_RATIO * width / 10.0).round() * 10.0
}

/// ポケットの深さと、口の高さ（ウエストから下へ。mm、E-09）。
pub fn pocket_depth(m: &ApronMeasurements) -> f64 {
    round5(POCKET_DEPTH_RATIO * m.pocket).min(POCKET_DEPTH_MAX)
}
pub fn pocket_drop(m: &ApronMeasurements) -> f64 {
    round5(POCKET_DROP_RATIO * m.length).min(POCKET_DROP_MAX)
}

/// 後ろの開き（片側、mm。E-04）: （ウエスト + 服の分 − 本体の幅）÷ 2。負は、本体の端が後ろ中心を越えて重なる分。
pub fn back_gap(m: &ApronMeasurements) -> f64 {
    (m.waist + WAIST_EASE - m.width) / 2.0
}

/// 肩ひもが肩の上を通る点（中心から、ウエストから上へ。E-05）。
fn shoulder(m: &ApronMeasurements) -> P {
    (m.bust / 24.0 + SHOULDER_X_ADD, m.back_length + FRONT_EXTRA)
}

/// 胸当ての上の辺の、ひもの中心（中心から、E-03）。
fn strap_x(m: &ApronMeasurements) -> f64 {
    m.bib_width / 2.0 - m.strap_width / 2.0
}

/// 肩ひもの前（胸当ての上から肩まで）と後ろ（肩から反対の脇の上の角まで）、後ろのうち交差する点まで（mm、E-05）。
fn cross_run(m: &ApronMeasurements) -> (f64, f64, f64) {
    let (sx, sy) = shoulder(m);
    let front = (sy - m.bib).hypot(sx - strap_x(m));
    let travel = (sx + back_gap(m)).max(0.0);
    let back = m.back_length.hypot(travel);
    let to_cross = if travel > sx {
        back * sx / travel
    } else {
        back
    };
    (front, back, to_cross)
}

/// 肩ひもの長さ（縫い代を除く 1 本、5 mm 単位に切り上げ。着て合わせる余分 `STRAP_ADJUST` を含む。E-05）。
pub fn strap_length(m: &ApronMeasurements) -> f64 {
    let (front, back, _) = cross_run(m);
    up5(front + back + STRAP_ADJUST)
}

/// 首ひもの長さ（縫い代を除く 1 本、5 mm 単位に切り上げ。E-07）: 胸当ての上の角から首の後ろを回って反対の角まで + 余分。
/// 頭が通らないときは、通る長さまで伸ばす（E-06）。
pub fn neck_length(m: &ApronMeasurements) -> f64 {
    let nx = m.bust / 24.0 + 34.0;
    let rise = m.back_length + NECK_RISE + FRONT_EXTRA - m.bib;
    let run = 2.0 * rise.hypot(strap_x(m) - nx) + 2.0 * NECK_BACK_RATIO * nx + NECK_ADJUST;
    let need = m.head + HEAD_EASE - (m.bib_width - 2.0 * m.strap_width);
    up5(run.max(need))
}

/// 頭を通す輪の長さ（mm、E-06）: 胸当ての上の辺（ひもの内の端の間）+ 肩ひもの交差する点まで × 2、または + 首ひも。
/// 腰エプロンは 0。
pub fn head_opening(m: &ApronMeasurements) -> f64 {
    if is_waist(m) {
        return 0.0;
    }
    let between = m.bib_width - 2.0 * m.strap_width;
    if is_cross(m) {
        let (front, _, to_cross) = cross_run(m);
        between + 2.0 * (front + to_cross)
    } else {
        between + neck_length(m)
    }
}

/// 値を確かめる。
pub fn validate_apron(m: &ApronMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        let zero_ok = matches!(name, "apron_pocket" | "apron_tie" | "apron_waist");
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
    range("waist", m.waist, "ウエスト", WAIST_RANGE)?;
    range("bust", m.bust, "バスト", BUST_RANGE)?;
    range("back_length", m.back_length, "背丈", BACK_LENGTH_RANGE)?;
    range("head", m.head, "頭まわり", HEAD_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 20.0))?;
    if m.hem_allowance < m.seam_allowance || m.hem_allowance > HEM_MAX {
        return Err(fail(
            "hem_allowance",
            format!("折り代は縫い代以上、{} cm 以下にしてください", cm(HEM_MAX)),
        ));
    }
    for (name, v, ja) in [
        ("apron_tie", m.tie, "首ひもと腰ひもで結ぶ"),
        ("apron_waist", m.waist_only, "腰エプロンにする"),
    ] {
        if !(0.0..=1.0).contains(&v) {
            return Err(fail(name, format!("{ja}は 0 か 1 にしてください")));
        }
    }
    range(
        "apron_length",
        m.length,
        "ウエストから裾までの丈",
        LENGTH_RANGE,
    )?;
    range("apron_width", m.width, "本体の幅", WIDTH_RANGE)?;
    range("apron_strap", m.strap_width, "ひもの幅", STRAP_RANGE)?;
    if has_ties(m) {
        range("apron_tie_length", m.tie_length, "腰ひもの長さ", TIE_RANGE)?;
    }
    if !is_waist(m) {
        range(
            "apron_bib_width",
            m.bib_width,
            "胸当ての上の辺の幅",
            BIB_WIDTH_RANGE,
        )?;
        if m.bib_width < 2.0 * m.strap_width + BIB_BETWEEN_MIN {
            return Err(fail(
                "apron_bib_width",
                format!(
                    "胸当ての上の辺の幅は {} cm 以上にしてください（左右のひもの間を {} cm 以上空けます。ひもの幅を狭くしても作れます）",
                    cm(2.0 * m.strap_width + BIB_BETWEEN_MIN),
                    cm(BIB_BETWEEN_MIN)
                ),
            ));
        }
        if m.width < m.bib_width + 2.0 * ARMHOLE_MIN {
            return Err(fail(
                "apron_width",
                format!(
                    "本体の幅は {} cm 以上にしてください（胸当ての幅 + 左右の袖ぐりのカーブ {} cm ずつ）",
                    cm(m.bib_width + 2.0 * ARMHOLE_MIN),
                    cm(ARMHOLE_MIN)
                ),
            ));
        }
        let hi = (m.back_length - BIB_BELOW_NECK).floor();
        if !(BIB_MIN..=hi).contains(&m.bib) {
            return Err(fail(
                "apron_bib",
                format!(
                    "胸当ての高さは {}〜{} cm にしてください（上の辺は首の付け根より {} cm 以上下）",
                    cm(BIB_MIN),
                    cm(hi),
                    cm(BIB_BELOW_NECK)
                ),
            ));
        }
        let (open, need) = (head_opening(m), m.head + HEAD_EASE);
        if open < need {
            return Err(fail(
                "apron_bib",
                format!(
                    "頭を通す輪が {:.1} cm で、頭まわり + {} cm（{:.1} cm）より小さく、かぶれません（胸当ての高さを低くするか、胸当ての幅を広げてください）",
                    open / 10.0,
                    cm(HEAD_EASE),
                    need / 10.0
                ),
            ));
        }
    }
    if m.pocket != 0.0 {
        range("apron_pocket", m.pocket, "ポケットの幅", POCKET_RANGE)?;
        if m.pocket > m.width - 2.0 * POCKET_SIDE {
            return Err(fail(
                "apron_pocket",
                format!(
                    "ポケットの幅は {} cm 以下にしてください（脇から {} cm 以上内に付けます）",
                    cm(m.width - 2.0 * POCKET_SIDE),
                    cm(POCKET_SIDE)
                ),
            ));
        }
        if pocket_drop(m) + pocket_depth(m) > m.length - POCKET_ABOVE_HEM {
            return Err(fail(
                "apron_pocket",
                "丈が短く、ポケットが裾にかかります（ポケットの幅を小さくするか 0 にするか、丈を長くしてください）",
            ));
        }
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_apron(m: &ApronMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    let gap = back_gap(m);
    if is_cross(m) && gap > GAP_WARN {
        w.push(fail(
            "apron_width",
            format!(
                "本体の幅がウエストに比べて狭く、後ろが {:.0} cm 開きます。交差した肩ひもに引かれて脇が浮きやすいので、本体の幅を広げてください",
                2.0 * gap / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。使わないものは 0。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApronInfo {
    /// 本体の幅・丈（ウエストから裾）・胸当ての高さ・胸当ての上の辺の幅。
    pub width: f64,
    pub length: f64,
    pub bib: f64,
    pub bib_width: f64,
    /// 袖ぐりのカーブの長さ（片側）。
    pub armhole: f64,
    /// 肩ひも（交差）の長さ、首ひもの長さ、腰ひもの長さ、ベルトの長さ（どれも縫い代を除く 1 本）と、ひもの幅（仕上がり）。
    pub strap_length: f64,
    pub neck_length: f64,
    pub tie_length: f64,
    pub belt_length: f64,
    pub strap_width: f64,
    /// 頭を通す輪と、要る長さ（頭まわり + `HEAD_EASE`）。
    pub head_opening: f64,
    pub head_need: f64,
    /// 後ろの開き（一周。負は重なり）。
    pub back_open: f64,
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

/// 右の袖ぐりのカーブ（胸当ての上の角 → 脇の上の角）: 中心 (幅 ÷ 2, 胸当ての高さ) の楕円の 4 分の 1（E-03）。
fn armhole(m: &ApronMeasurements) -> Vec<P> {
    let (a, b) = (m.width / 2.0 - m.bib_width / 2.0, m.bib);
    (0..=4)
        .map(|k| {
            let t = (22.5 * k as f64).to_radians();
            (m.width / 2.0 - a * t.cos(), m.bib - b * t.sin())
        })
        .collect()
}

fn mirror(v: &[P]) -> Vec<P> {
    v.iter().rev().map(|&(x, y)| (-x, y)).collect()
}

/// 本体の輪郭（左の脇 → 左の袖ぐり → 上の辺 → 右の袖ぐり → 右の脇 → 裾。腰エプロンは 左の脇 → 上の辺 → 右の脇 → 裾）。
/// `sx` は脇、`hx` は裾と胸当ての上の辺を外へ出す量（縫い代の元線だけ。E-10）。
fn body_outline(m: &ApronMeasurements, role: Role, sx: f64, hx: f64) -> Vec<Path> {
    let (w, l) = (m.width / 2.0, m.length);
    let ext = sx > 1e-9;
    let low = -l - hx;
    if is_waist(m) {
        return vec![
            poly(role, &[(-w - sx, low), (-w - sx, 0.0)]),
            poly(role, &[(-w - sx, 0.0), (w + sx, 0.0)]),
            poly(role, &[(w + sx, 0.0), (w + sx, low)]),
            poly(role, &[(w + sx, low), (-w - sx, low)]),
        ];
    }
    let (bw, bh) = (m.bib_width / 2.0, m.bib);
    let arm = armhole(m);
    let left: Vec<P> = if ext {
        vec![(-w - sx, low), (-w - sx, 0.0), (-w, 0.0)]
    } else {
        vec![(-w, low), (-w, 0.0)]
    };
    let top: Vec<P> = if hx > 1e-9 {
        vec![(-bw, bh), (-bw, bh + hx), (bw, bh + hx), (bw, bh)]
    } else {
        vec![(-bw, bh), (bw, bh)]
    };
    let right: Vec<P> = left.iter().rev().map(|&(x, y)| (-x, y)).collect();
    vec![
        poly(role, &left),
        spline(role, &mirror(&arm)),
        poly(role, &top),
        spline(role, &arm),
        poly(role, &right),
        poly(role, &[(w + sx, low), (-w - sx, low)]),
    ]
}

/// 長方形の帯（左上 (x0, y1)、長さ l、高さ h）。地の目は長さの向き。
fn band(name: &str, (en, ja): (&str, &str), (x0, y1): P, (l, h): (f64, f64)) -> Piece {
    let y0 = y1 - h;
    let rect = [(x0, y0), (x0 + l, y0), (x0 + l, y1), (x0, y1)];
    let closed = |role: Role| Path {
        role,
        curve: Curve::Polyline {
            pts: rect.iter().map(|&p| pt(p)).collect(),
            closed: true,
        },
    };
    let inset = (0.25 * l).min(50.0);
    Piece {
        name: name.into(),
        paths: vec![
            closed(Role::Stitch),
            closed(Role::AllowanceBase),
            poly(
                Role::Grain,
                &[(x0 + inset, y0 + 0.25 * h), (x0 + l - inset, y0 + 0.25 * h)],
            ),
        ],
        labels: vec![label((x0 + 0.5 * l, y0 + 0.5 * h), en, ja, 4.0)],
        outside: (x0 - 100.0, y0 - 100.0),
    }
}

/// エプロンの型紙: 本体、（ポケット）、ひもの順。ひもは、交差する肩ひも 2 本 / 首ひも 1 本 + 腰ひも 2 本 /
/// ベルト 1 枚 + 腰ひも 2 本（E-01）。
pub fn apron_pieces(m: &ApronMeasurements) -> Result<(Vec<Piece>, ApronInfo), Fail> {
    validate_apron(m)?;
    let seam = m.seam_allowance;
    let hx = m.hem_allowance - seam;
    let (w, l, sw) = (m.width / 2.0, m.length, m.strap_width);
    let waist = is_waist(m);
    let top = if waist { 0.0 } else { m.bib };
    let cm = |v: f64| Expr::mm(v / 10.0).text;

    let mut paths = body_outline(m, Role::Stitch, 0.0, 0.0);
    paths.extend(body_outline(m, Role::AllowanceBase, seam, hx));
    let mid = (top - l) / 2.0;
    let gl = 0.3 * (top + l);
    paths.push(poly(Role::Grain, &[(0.0, mid - gl), (0.0, mid + gl)]));
    paths.push(notch((0.0, top), (0.0, -1.0)));
    paths.push(notch((0.0, -l), (0.0, 1.0)));
    if !waist {
        // ひもの内の端（胸当ての上の辺）
        for s in [1.0, -1.0] {
            paths.push(notch((s * (m.bib_width / 2.0 - sw), m.bib), (0.0, -1.0)));
        }
    }
    let mut out = Vec::new();
    let mut pocket_piece = None;
    let mut pk = (0.0, 0.0, 0.0);
    if m.pocket != 0.0 {
        let (pw, pd, drop) = (m.pocket, pocket_depth(m), pocket_drop(m));
        paths.extend(pocket::placement_marks(-pw / 2.0, -drop, pw, pd));
        let mut p = pocket::pocket_piece(pw, pd, seam, w + seam + GAP + seam, -l);
        p.name = "ApronPocket".into();
        p.labels[0].text_en = "APRON POCKET".into();
        p.labels[0].text_ja = "ポケット（1 枚）".into();
        pocket_piece = Some(p);
        pk = (pw, pd, drop);
    }
    out.push(Piece {
        name: "ApronBody".into(),
        paths,
        labels: vec![label(
            (0.0, -l + 0.12 * l),
            "APRON BODY",
            if waist {
                "腰エプロンの本体（1 枚）"
            } else {
                "エプロンの本体（1 枚）"
            },
            8.0,
        )],
        outside: (0.0, -l - hx - 100.0),
    });
    out.extend(pocket_piece);

    // ひも: 二つ折りの帯。本体の裾（折り代の下）より下の段に、左をそろえて置く
    let mut y = -l - hx - seam - ROW_GAP - seam;
    let x0 = -w;
    let mut info = ApronInfo {
        width: m.width,
        length: l,
        bib: top,
        bib_width: if waist { 0.0 } else { m.bib_width },
        armhole: if waist {
            0.0
        } else {
            geom::length(&geom::spline_points(&armhole(m), geom::PER))
        },
        strap_length: 0.0,
        neck_length: 0.0,
        tie_length: 0.0,
        belt_length: 0.0,
        strap_width: sw,
        head_opening: head_opening(m),
        head_need: if waist { 0.0 } else { m.head + HEAD_EASE },
        back_open: 2.0 * back_gap(m),
        pocket: pk,
    };
    let mut row = |name: &str, en: &str, ja: String, len: f64| {
        let p = band(name, (en, &ja), (x0, y), (len, 2.0 * sw));
        y -= 2.0 * sw + seam + ROW_GAP + seam;
        p
    };
    let width_note = format!("二つ折り。仕上がり幅 {} cm", cm(sw));
    if waist {
        info.belt_length = m.width;
        out.push(row(
            "ApronBelt",
            "APRON BELT",
            format!("ベルト（1 枚、{width_note}）"),
            m.width,
        ));
    } else if is_cross(m) {
        info.strap_length = strap_length(m);
        out.push(row(
            "ApronStrap",
            "SHOULDER STRAP",
            format!("肩ひも（2 本、{width_note}。後ろで交差）"),
            info.strap_length,
        ));
    } else {
        info.neck_length = neck_length(m);
        out.push(row(
            "ApronNeckStrap",
            "NECK STRAP",
            format!("首ひも（1 本、{width_note}。両端を縫い付ける）"),
            info.neck_length,
        ));
    }
    if has_ties(m) {
        info.tie_length = m.tie_length;
        out.push(row(
            "ApronTie",
            "WAIST TIE",
            format!("腰ひも（2 本、{width_note}）"),
            m.tie_length,
        ));
    }
    Ok((out, info))
}

#[cfg(test)]
#[path = "apron_tests.rs"]
mod tests;
