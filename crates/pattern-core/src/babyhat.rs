//! ベビーの帽子（6 枚はぎのチューリップハットの、ベビー用。織物で作る。仮の決め BH-01〜BH-20）。
//!
//! 形の式は、チューリップハット（`tulip.rs`。TH-03〜TH-06）をそのまま使う。パーツは 1 つ（パネル）で、表 6 枚・裏 6 枚を裁つ。
//! チューリップハットと違う所（BH-01）:
//! - 体の寸法「頭まわり」の範囲が 32〜54 cm（チューリップハットは 44〜66 cm。チューリップハットの範囲・号の表・出力は変えない）
//! - 号の表は、ベビーの表（身長 50〜95 cm）の頭まわりの列だけ（BH-12）
//! - クラウンを浅くする: 号の値は 頭まわり × 0.27（チューリップハットは × 0.29。ベビーは、頭まわりの線から目までが近い。BH-04）
//! - つばを短くする: 号の値は 頭まわり × 0.09（チューリップハットは × 0.105。BH-05）
//! - 注意の境がきびしい: つばの下がり（目にかかる）、つばの幅（寝かせたとき・ベビーカーで後ろのつばが押される）、
//!   大きすぎるゆとり（ずれて顔にかかる）（BH-09）
//!
//! あごひも・あごゴム・結ぶひも・スナップ・面ファスナー・てっぺんのボタンやポンポンは使わない。チェックの欄はなく、
//! 号で外す欄はない（BH-13）。
//!
//! 座標は mm。パネルの中心が x = 0、裾のまん中が y = 0、てっぺんが y = クラウンの深さ + つばの幅（チューリップハットと同じ）。

use crate::expr::Expr;
use crate::model::Piece;
use crate::tulip::{self, TulipInfo, TulipMeasurements};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// はぎ合わせるパネルの枚数（BH-02。チューリップハットと同じ）。
pub const PANELS: usize = tulip::PANELS;
/// 号の表の値（BH-12）: クラウンの深さ = 頭まわり × これ（チューリップハットの 0.29 より浅い。BH-04）、
/// つばの幅 = 頭まわり × これ（チューリップハットの 0.105 より短い。BH-05）。どちらも 5 mm 単位。
pub const CROWN_K: f64 = 0.27;
pub const BRIM_K: f64 = 0.09;
/// クラウンの深さがこれ × 頭まわり より浅いと注意、これ × 頭まわり より深いと注意（BH-09。チューリップハットの 0.26・0.33 より浅い側）。
pub const CROWN_SHALLOW: f64 = 0.24;
pub const CROWN_DEEP: f64 = 0.3;
/// つばの下がり（つばの幅 × sin 傾き）がこれ × 頭まわり より大きいと注意（BH-09。チューリップハットの 0.115 より小さい）。
pub const DROP_SOFT: f64 = 0.095;
/// つばの幅がこれ × 頭まわり より広いと注意（BH-09。寝かせたとき・ベビーカーや抱っこひもで、後ろのつばが押される）。
pub const BRIM_WIDE: f64 = 0.125;
/// 頭まわりのゆとりがこれより小さいと注意、これより大きいと注意（mm、BH-09）。
pub const EASE_TIGHT: f64 = 5.0;
pub const EASE_LOOSE: f64 = 25.0;
/// 範囲（mm、傾きは度。BH-01）。
pub const HEAD_RANGE: (f64, f64) = (320.0, 540.0);
pub const EASE_RANGE: (f64, f64) = (0.0, 40.0);
pub const CROWN_RANGE: (f64, f64) = (75.0, 170.0);
pub const BRIM_RANGE: (f64, f64) = (20.0, 70.0);
pub const SLOPE_RANGE: (f64, f64) = tulip::SLOPE_RANGE;
pub const SEAM_RANGE: (f64, f64) = (5.0, 15.0);

/// 寸法のまとめ（チューリップハットと同じ中身）。
pub type BabyHatInfo = TulipInfo;

/// ベビーの帽子の採寸値と設定（mm、slope は度）。既定は、ベビーの表の 80 の行の値（BH-12）。
#[derive(Debug, Clone, PartialEq)]
pub struct BabyHatMeasurements {
    pub head: f64,
    pub seam_allowance: f64,
    /// 頭まわりのゆとり。
    pub ease: f64,
    /// クラウンの深さ（てっぺんから頭まわりの線まで、パネルのまん中で布に沿って）。
    pub crown: f64,
    /// つばの幅（頭まわりの線から裾まで、パネルのまん中で）。
    pub brim: f64,
    /// つばの傾き（度。0 が水平、90 が真下）。
    pub slope: f64,
}

impl Default for BabyHatMeasurements {
    fn default() -> Self {
        BabyHatMeasurements {
            head: 470.0,
            seam_allowance: 10.0,
            ease: 15.0,
            crown: 125.0,
            brim: 40.0,
            slope: 60.0,
        }
    }
}

impl BabyHatMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 2] {
        [
            ("head", self.head, "頭まわり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            ("bhat_ease", self.ease, "頭まわりのゆとり"),
            (
                "bhat_crown",
                self.crown,
                "クラウンの深さ（てっぺんから頭まわりの線まで）",
            ),
            ("bhat_brim", self.brim, "つばの幅（頭まわりの線から裾まで）"),
            (
                "bhat_slope",
                self.slope,
                "つばの傾き（0 が水平、大きいほど下向き）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 6] {
        [
            ("head", &mut self.head),
            ("seam_allowance", &mut self.seam_allowance),
            ("bhat_ease", &mut self.ease),
            ("bhat_crown", &mut self.crown),
            ("bhat_brim", &mut self.brim),
            ("bhat_slope", &mut self.slope),
        ]
    }
    /// チューリップハットの式に渡す値（同じ 6 つの値）。
    pub fn as_tulip(&self) -> TulipMeasurements {
        TulipMeasurements {
            head: self.head,
            seam_allowance: self.seam_allowance,
            ease: self.ease,
            crown: self.crown,
            brim: self.brim,
            slope: self.slope,
        }
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。BH-12）: 頭まわりから、クラウンの深さとつばの幅。
pub fn crown_for(head: f64) -> f64 {
    round5(CROWN_K * head)
}
pub fn brim_for(head: f64) -> f64 {
    round5(BRIM_K * head)
}

/// 頭まわりの線の一周（仕上がり。mm、BH-03）。
pub fn head_line(m: &BabyHatMeasurements) -> f64 {
    m.head + m.ease
}

/// つばの下がりの目安（mm、BH-09）: つばの幅 × sin（傾き）。
pub fn brim_drop(m: &BabyHatMeasurements) -> f64 {
    tulip::brim_drop(&m.as_tulip())
}

/// チューリップハットの欄の名前を、ベビーの帽子の欄の名前に読み替える。
fn rename(e: Fail) -> Fail {
    let field = match e.0.strip_prefix("tulip_") {
        Some(rest) => format!("bhat_{rest}"),
        None => e.0,
    };
    (field, e.1)
}

/// 値を確かめる。
pub fn validate_babyhat(m: &BabyHatMeasurements) -> Result<(), Fail> {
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
    let range = |name: &str, v: f64, ja: &str, (lo, hi): (f64, f64), more: &str| {
        if (lo..=hi).contains(&v) {
            Ok(())
        } else {
            Err(fail(
                name,
                format!("{ja}は {}〜{} cm にしてください{more}", cm(lo), cm(hi)),
            ))
        }
    };
    range(
        "head",
        m.head,
        "頭まわり",
        HEAD_RANGE,
        "（ベビーの帽子。これより大きい頭まわりは、アイテム「帽子（6 枚はぎのチューリップハット）」で作れます）",
    )?;
    range("seam_allowance", m.seam_allowance, "縫い代", SEAM_RANGE, "")?;
    range("bhat_ease", m.ease, "頭まわりのゆとり", EASE_RANGE, "")?;
    range("bhat_crown", m.crown, "クラウンの深さ", CROWN_RANGE, "")?;
    range("bhat_brim", m.brim, "つばの幅", BRIM_RANGE, "")?;
    if !(SLOPE_RANGE.0..=SLOPE_RANGE.1).contains(&m.slope) {
        return Err(fail(
            "bhat_slope",
            format!(
                "つばの傾きは {}〜{}° にしてください（0 が水平、大きいほど下向き）",
                SLOPE_RANGE.0, SLOPE_RANGE.1
            ),
        ));
    }
    tulip::validate_shape(&m.as_tulip()).map_err(rename)
}

/// 作れるが気を付けたい値（BH-09）。
pub fn warnings_babyhat(m: &BabyHatMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_TIGHT {
        w.push(fail(
            "bhat_ease",
            format!(
                "頭まわりのゆとり {:.1} cm は小さく、縫い代と裏の厚みできつくなります。ベビーの頭をしめつけないように（{:.1} cm 以上が目安）",
                m.ease / 10.0,
                EASE_TIGHT / 10.0
            ),
        ));
    }
    if m.ease > EASE_LOOSE {
        w.push(fail(
            "bhat_ease",
            format!(
                "頭まわりのゆとり {:.1} cm は大きく、帽子がずれて顔にかかりやすくなります（{:.1} cm 以下が目安。あごひもで留める形にはしません）",
                m.ease / 10.0,
                EASE_LOOSE / 10.0
            ),
        ));
    }
    if m.crown < CROWN_SHALLOW * m.head {
        w.push(fail(
            "bhat_crown",
            format!(
                "クラウンの深さ {:.1} cm は浅く、脱げやすくなります（頭まわり × {CROWN_SHALLOW} = {:.1} cm 以上が目安）",
                m.crown / 10.0,
                CROWN_SHALLOW * m.head / 10.0
            ),
        ));
    }
    if m.crown > CROWN_DEEP * m.head {
        w.push(fail(
            "bhat_crown",
            format!(
                "クラウンの深さ {:.1} cm は深く、かぶり口が眉より下がって、帽子が目にかかります（頭まわり × {CROWN_DEEP} = {:.1} cm 以下が目安）",
                m.crown / 10.0,
                CROWN_DEEP * m.head / 10.0
            ),
        ));
    }
    let drop = brim_drop(m);
    if drop > DROP_SOFT * m.head {
        w.push(fail(
            "bhat_brim",
            format!(
                "つばが、かぶり口から {:.1} cm 下がります（つばの幅 × sin 傾き）。ベビーの目にかかります（頭まわり × {DROP_SOFT} = {:.1} cm 以下が目安。つばの幅を小さくするか、傾きを小さくしてください）",
                drop / 10.0,
                DROP_SOFT * m.head / 10.0
            ),
        ));
    }
    if m.brim > BRIM_WIDE * m.head {
        w.push(fail(
            "bhat_brim",
            format!(
                "つばの幅 {:.1} cm は広く、寝かせたとき・ベビーカーや抱っこひもで、後ろのつばが押されて帽子が前へずれ、顔にかかりやすくなります（頭まわり × {BRIM_WIDE} = {:.1} cm 以下が目安）",
                m.brim / 10.0,
                BRIM_WIDE * m.head / 10.0
            ),
        ));
    }
    w
}

/// ベビーの帽子の型紙: パーツはパネル 1 つ（BH-02）。形は、チューリップハットのパネルの式（TH-04〜TH-06）。
pub fn babyhat_pieces(m: &BabyHatMeasurements) -> Result<(Vec<Piece>, BabyHatInfo), Fail> {
    validate_babyhat(m)?;
    // ラベルは、小さいパネル（ベビー 50 のつばの所で幅 7 cm ほど）に入るように、文字を小さく（BH-02）
    tulip::panel(
        &m.as_tulip(),
        "BabyHatPanel",
        "BABY HAT PANEL",
        "パネル（表 6・裏 6）",
        3.0,
    )
    .map_err(rename)
}

#[cfg(test)]
#[path = "babyhat_tests.rs"]
mod tests;
