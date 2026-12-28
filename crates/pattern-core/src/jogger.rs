//! ジョガーパンツ（ニットのゴムのウエストのパンツ。裾はリブ、仮の決め G-01〜G-24）。
//! 「裾のリブなし」（G-18〜G-22）にすると、裾を折り返して縫うスウェットパンツ（丈を短くするとショートパンツ）。
//!
//! 新しい製図式は作らず、パンツ（pants.rs）のゴム入りウエストの形（ダーツなし）を使う。違うのは:
//! - ゆとりはニット向けに小さめ（ヒップ + 4 cm）
//! - 裾は折り代ではなくリブ（二つ折りの輪）。パンツ丈の欄はリブを含む仕上がりなので、脚はリブの幅だけ短く作る
//! - 脚は膝から裾のリブへ細くなる（膝の幅は腰まわりから決める）
//! - ウエストベルトは二つ折りの輪（共布のゴム通しか、リブ）。地の目は幅の向き。脇ではぐ前・後ろの 2 枚（G-14）
//! - ウエストのひも: 大人だけの選択（子どもの大きさでは付けない。JIS L 4129 の考え方、G-09・G-17）
//! - 後ろポケット・斜めの脇ポケットはパンツの作りを使う（pattern-web の draft、G-15）
//!
//! 座標は pants.rs と同じ（mm、脚の裾（リブを付ける線）が y = 0、上が +y）。

use crate::model::{Label, Piece, Role};
use crate::pants::{self, PantsMeasurements};
use crate::tee;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// ヒップのゆとりの既定（mm、仮の決め G-02）。織物のパンツ（P-08）は 60。
pub const HIP_EASE: f64 = 40.0;
/// ヒップのゆとりの上限（mm、G-02）。
pub const HIP_EASE_MAX: f64 = 200.0;
/// パンツ丈（裾のリブを含む）と、リブを付ける線の裾の一周の既定（婦人、mm。仮の決め G-03）。
pub const LENGTH: f64 = 920.0;
pub const HEM_WIDTH: f64 = 300.0;
/// 裾の一周（リブを付ける線）の範囲（mm、G-03）。
pub const HEM_RANGE: (f64, f64) = (200.0, 500.0);
/// 膝の一周 ÷（ヒップ + ゆとり）（仮の決め G-04）。裾の一周 + 4 cm より小さくはしない。
pub const KNEE_RATIO: f64 = 0.45;
/// 裾のリブの幅（仕上がり、mm。仮の決め G-05）と範囲。
pub const HEM_RIB: f64 = 60.0;
pub const RIB_RANGE: (f64, f64) = (30.0, 100.0);
/// 裾のリブの長さ ÷ 裾の一周（仮の決め G-05）と範囲。
pub const LEG_RATIO: f64 = 0.8;
pub const RATIO_RANGE: (f64, f64) = (0.5, 1.0);
/// リブを伸ばせる倍率の目安と、かかとの一周の目安 = ヒップ × 0.25 + 8 cm（足が通るかの注意に使う。仮の決め G-06）。
pub const RIB_STRETCH: f64 = 1.4;
pub const HEEL_RATIO: f64 = 0.25;
pub const HEEL_BASE: f64 = 80.0;
/// ウエストベルトの幅（仕上がり、mm。仮の決め G-07）。
pub const BELT_WIDTH: f64 = 40.0;
/// ウエストベルトをリブにしたときの長さ ÷ ウエストの開き（仮の決め G-07）。
pub const WAIST_RIB_RATIO: f64 = 0.8;
/// ゴムの長さ ÷ ウエスト（重ねは別。パンツのゴム入りウエストと同じ、G-07）。
pub const ELASTIC_RATIO: f64 = 0.9;
/// ウエストのひもの穴: 前中心から左右へ（mm）と、ひもが穴から出る片側の長さ（mm、仮の決め G-08）。
pub const EYELET_OFF: f64 = 15.0;
pub const CORD_TAIL: f64 = 250.0;
/// 子どもの大きさとみなすヒップと股上（mm、両方ともこれより小さいとウエストのひもを付けない。仮の決め G-09・G-17）。
/// 子どもの表はヒップ 82 cm・股上 25 cm まで、婦人 5 号は 84 cm・26 cm。
pub const CHILD_HIP: f64 = 830.0;
pub const CHILD_CROTCH: f64 = 255.0;
/// ヒップがこれより小さいと、股上にかかわらず子どもの大きさとみなす（mm、仮の決め G-17）。
/// 子どもの表の 140 は 76 cm、150 は 82 cm。大人の号でいちばん小さい婦人 5 号は 84 cm。
pub const CHILD_HIP_SURE: f64 = 780.0;
/// ウエストベルトの前・後ろを並べるすき間（mm、縫い代の外から。仮の決め G-14）。
pub const BAND_GAP: f64 = 40.0;
/// 股下（リブを除く）の下限（mm、G-03）。
pub const INSEAM_MIN: f64 = 100.0;

/// 裾のリブなし（スウェットパンツ）の裾の折り代（mm、仮の決め G-18）。1 回折ってカバーステッチかツインニードルで押さえる。
/// パンツの裾の折り代の既定（P-05）と同じ。欄にはしない。
pub const HEM_FOLD: f64 = 30.0;
/// 裾のリブなしの膝の半幅 − 裾の半幅（mm、仮の決め G-19）。パンツ（P-04）と同じ = 膝の一周は 裾の一周 + 4 cm。
pub const PLAIN_KNEE_ADD: f64 = 10.0;

/// ジョガーパンツだけの設定（mm、ratio は比、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct JoggerOptions {
    /// 裾のリブなし（0/1。1 はスウェットパンツ: 裾は折り返して縫い、脚は細くしない。G-18）。
    pub no_rib: f64,
    pub hem_rib: f64,
    pub leg_ratio: f64,
    /// ウエストベルトをリブにする（0/1。0 は共布のゴム通し）。
    pub waist_rib: f64,
    /// ウエストにひもを通す（0/1、大人だけ）。
    pub waist_cord: f64,
}

impl Default for JoggerOptions {
    fn default() -> Self {
        JoggerOptions {
            no_rib: 0.0,
            hem_rib: HEM_RIB,
            leg_ratio: LEG_RATIO,
            waist_rib: 0.0,
            waist_cord: 0.0,
        }
    }
}

impl JoggerOptions {
    /// 欄: 名前、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 5] {
        [
            (
                "no_rib",
                self.no_rib,
                "裾のリブなし（スウェットパンツ。裾は 3 cm 折り返して縫う。丈を短くするとショートパンツ）",
            ),
            ("hem_rib", self.hem_rib, "裾のリブの幅（仕上がり）"),
            ("leg_ratio", self.leg_ratio, "裾のリブの長さ ÷ 裾の一周"),
            (
                "waist_rib",
                self.waist_rib,
                "ウエストベルトをリブにする（切ると共布のゴム通し）",
            ),
            (
                "waist_cord",
                self.waist_cord,
                "ウエストにひもを通す（大人だけ。ひもの穴の印を付ける）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 5] {
        [
            ("no_rib", &mut self.no_rib),
            ("hem_rib", &mut self.hem_rib),
            ("leg_ratio", &mut self.leg_ratio),
            ("waist_rib", &mut self.waist_rib),
            ("waist_cord", &mut self.waist_cord),
        ]
    }
}

/// ジョガーパンツの既定の採寸値（婦人 9 号。仮の決め G-02・G-03）。ウエストのゆとりと裾の折り代は使わない。
pub fn default_measurements() -> PantsMeasurements {
    PantsMeasurements {
        length: LENGTH,
        hem_width: HEM_WIDTH,
        hip_ease: HIP_EASE,
        belt_width: BELT_WIDTH,
        ..PantsMeasurements::default()
    }
}

/// 欄にする採寸値（ウエストのゆとりと裾の折り代は欄にしない）: 名前、値、日本語名。
pub fn body_fields(m: &PantsMeasurements) -> Vec<(&'static str, f64, &'static str)> {
    m.fields()
        .into_iter()
        .filter(|(n, _, _)| !unused_field(n))
        .map(|(n, v, ja)| {
            let ja = match n {
                "length" => "パンツ丈（裾のリブを含む）",
                "hem_width" => "裾の一周（リブを付ける線）",
                "belt_width" => "ウエストベルトの幅（仕上がり）",
                _ => ja,
            };
            (n, v, ja)
        })
        .collect()
}

/// ジョガーパンツで使わないパンツの欄か。
pub fn unused_field(name: &str) -> bool {
    matches!(name, "waist_ease" | "hem_allowance")
}

/// 子どもの大きさか（ウエストのひもを付けない、G-09・G-17）: ヒップも股上も子どもの表の内か、ヒップが 78 cm 未満。
/// どちらか片方だけが小さい（ヒップ 84 cm で股上 25 cm、ヒップ 80 cm で股上 26 cm など）のは小柄な大人として断らない。
pub fn child_sized(m: &PantsMeasurements) -> bool {
    (m.hip < CHILD_HIP && m.crotch_depth < CHILD_CROTCH) || m.hip < CHILD_HIP_SURE
}

/// 裾のリブなしか（スウェットパンツ、G-18）。
pub fn plain_hem(o: &JoggerOptions) -> bool {
    o.no_rib >= 0.5
}

/// 脚を作るときの値: 丈からリブの幅を引く。裾の折り代は使わない（確かめを通る値にしておく）。
/// 裾のリブなし（G-18）: 丈はそのまま、裾の折り代は 3 cm。
fn leg_measurements(m: &PantsMeasurements, o: &JoggerOptions) -> PantsMeasurements {
    if plain_hem(o) {
        return PantsMeasurements {
            waist_ease: PantsMeasurements::default().waist_ease,
            hem_allowance: HEM_FOLD,
            ..m.clone()
        };
    }
    PantsMeasurements {
        length: m.length - o.hem_rib,
        waist_ease: PantsMeasurements::default().waist_ease,
        hem_allowance: m.seam_allowance + 20.0,
        ..m.clone()
    }
}

/// 裾のリブなしの膝の一周（mm、G-19）: 裾の一周 + 4 cm（膝の点は股の点・腰の脇と裾を結ぶ直線より外へは出ない）。
pub fn knee_plain(m: &PantsMeasurements) -> f64 {
    m.hem_width + 4.0 * PLAIN_KNEE_ADD
}

/// 膝の一周（mm、G-04）。
pub fn knee_around(m: &PantsMeasurements) -> f64 {
    (KNEE_RATIO * (m.hip + m.hip_ease)).max(m.hem_width + 40.0)
}

/// 値を確かめる。
pub fn validate_jogger(m: &PantsMeasurements, o: &JoggerOptions) -> Result<(), Fail> {
    for (name, v, ja) in o.fields() {
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
    }
    for (name, v, ja) in body_fields(m) {
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
    }
    if o.no_rib != 0.0 && o.no_rib != 1.0 {
        return Err(fail("no_rib", "裾のリブなしは 0 か 1 にしてください"));
    }
    let plain = plain_hem(o);
    // 裾のリブなし（G-18）ではリブの幅と長さの比は使わない（範囲も見ない）
    if !plain && !(RIB_RANGE.0..=RIB_RANGE.1).contains(&o.hem_rib) {
        return Err(fail(
            "hem_rib",
            format!(
                "裾のリブの幅は {:.0}〜{:.0} cm にしてください",
                RIB_RANGE.0 / 10.0,
                RIB_RANGE.1 / 10.0
            ),
        ));
    }
    if !plain && !(RATIO_RANGE.0..=RATIO_RANGE.1).contains(&o.leg_ratio) {
        return Err(fail(
            "leg_ratio",
            format!(
                "裾のリブの長さの比は {:.1}〜{:.1} にしてください",
                RATIO_RANGE.0, RATIO_RANGE.1
            ),
        ));
    }
    for (name, v, ja) in [
        ("waist_rib", o.waist_rib, "ウエストベルトをリブにする"),
        ("waist_cord", o.waist_cord, "ウエストにひもを通す"),
    ] {
        if v != 0.0 && v != 1.0 {
            return Err(fail(name, format!("{ja}は 0 か 1 にしてください")));
        }
    }
    if m.hip_ease > HIP_EASE_MAX {
        return Err(fail(
            "hip_ease",
            format!(
                "ヒップのゆとりは {:.0} cm 以下にしてください",
                HIP_EASE_MAX / 10.0
            ),
        ));
    }
    crate::skirt::check_range_mm(
        "belt_width",
        m.belt_width,
        "ウエストベルトの幅",
        crate::skirt::BELT_WIDTH_RANGE,
    )?;
    if !(0.0..=100.0).contains(&m.crotch_ease) {
        return Err(fail(
            "crotch_ease",
            "股上のゆとりは 0〜10 cm にしてください",
        ));
    }
    if plain {
        // 裾のリブなし（G-20）: 丈（股下 5 cm から）・裾の一周（20〜100 cm、股下に比べて広すぎない）はパンツの決まり
        if m.seam_allowance <= 0.0 {
            return Err(fail("seam_allowance", "縫い代は 0 より大きくしてください"));
        }
        return pants::validate_pants_e(&leg_measurements(m, o), true);
    }
    if !(HEM_RANGE.0..=HEM_RANGE.1).contains(&m.hem_width) {
        return Err(fail(
            "hem_width",
            format!(
                "裾の一周（リブを付ける線）は {:.0}〜{:.0} cm にしてください",
                HEM_RANGE.0 / 10.0,
                HEM_RANGE.1 / 10.0
            ),
        ));
    }
    if m.seam_allowance <= 0.0 {
        return Err(fail("seam_allowance", "縫い代は 0 より大きくしてください"));
    }
    if m.length < m.crotch_depth + m.crotch_ease + o.hem_rib + INSEAM_MIN {
        return Err(fail(
            "length",
            format!(
                "パンツ丈は 股上 + 股上のゆとり + 裾のリブの幅 + {:.0} cm 以上にしてください（{:.1} cm 以上）",
                INSEAM_MIN / 10.0,
                (m.crotch_depth + m.crotch_ease + o.hem_rib + INSEAM_MIN) / 10.0
            ),
        ));
    }
    let d = leg_measurements(m, o);
    pants::validate_pants_e(&d, true)?;
    // 膝が太ももより広くならない（裾が広すぎる・ヒップのゆとりが小さすぎるとき）
    let thigh = pants::thigh_of(&d);
    if knee_around(m) > thigh - 20.0 {
        return Err(fail(
            "hem_width",
            format!(
                "裾の一周が太もも（{:.1} cm）に比べて広すぎます（{:.0} cm 以下に）",
                thigh / 10.0,
                ((thigh - 60.0) / 10.0).floor()
            ),
        ));
    }
    Ok(())
}

/// 製図はできるが、気を付けたい値。
pub fn warnings_jogger(m: &PantsMeasurements, o: &JoggerOptions) -> Vec<Fail> {
    let d = leg_measurements(m, o);
    let plain = plain_hem(o);
    // 裾のリブなし（G-20）: 短い丈で裾が太ももより狭いときの注意はパンツと同じに出す
    let mut out: Vec<Fail> = pants::warnings_pants_e(&d, true)
        .into_iter()
        .filter(|(k, _)| plain || k != "hem_width")
        .collect();
    let rib = (m.hem_width * o.leg_ratio).round();
    let heel = HEEL_RATIO * m.hip + HEEL_BASE;
    if plain {
        // 折り返した裾はリブほど伸びない: 裾の一周がかかとの目安より狭いと注意（G-20）
        if m.hem_width < heel {
            out.push(fail(
                "hem_width",
                format!(
                    "裾の一周（{:.1} cm）は、かかと（目安 {:.0} cm）が通りにくい狭さです。裾の一周を大きくしてください",
                    m.hem_width / 10.0,
                    heel / 10.0
                ),
            ));
        }
    } else if rib * RIB_STRETCH < heel {
        out.push(fail(
            "leg_ratio",
            format!(
                "裾のリブ（{:.1} cm）は、伸ばしてもかかと（目安 {:.0} cm）が通りにくい長さです。裾の一周かリブの長さの比を大きくしてください",
                rib / 10.0,
                heel / 10.0
            ),
        ));
    }
    if !plain && m.hem_width > KNEE_RATIO * (m.hip + m.hip_ease) - 40.0 {
        out.push(fail(
            "hem_width",
            "裾の一周が膝まわりに近く、脚が裾へ細くなりません（ジョガーパンツらしくするには裾を狭く）",
        ));
    }
    if o.waist_cord >= 0.5 && child_sized(m) {
        out.push(fail(
            "waist_cord",
            "子どもの大きさ（ヒップ 83 cm 未満で股上 25.5 cm 未満か、ヒップ 78 cm 未満）では、ウエストのひもは付けません（外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）",
        ));
    }
    out
}

/// 製図で決まった長さ（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct JoggerInfo {
    /// ウエストの開き（前後のウエスト線の合計 × 2）。
    pub opening: f64,
    /// ウエストベルトの長さ（前 + 後ろ）。
    pub waistband_length: f64,
    /// 前・後ろのウエストベルトの長さ（脇から脇、G-14）。
    pub waistband_front: f64,
    pub waistband_back: f64,
    /// ゴムの長さ（重ねは別）。
    pub elastic_length: f64,
    /// 裾のリブの長さ（片脚。裾のリブなしは 0）。
    pub cuff_length: f64,
    /// 膝の一周。
    pub knee: f64,
    /// ひもの長さ（付けないときは 0）。
    pub cord_length: f64,
}

/// ジョガーパンツの型紙: 前パンツ、後ろパンツ、前ウエストベルト、後ろウエストベルト、裾のリブ（裾のリブなしでは作らない、G-18）。
pub fn jogger_pieces(
    m: &PantsMeasurements,
    o: &JoggerOptions,
) -> Result<(Vec<Piece>, JoggerInfo), Fail> {
    validate_jogger(m, o)?;
    let d = leg_measurements(m, o);
    let plain = plain_hem(o);
    let knee = if plain { knee_plain(m) } else { knee_around(m) };
    let (front, back, wf, wb) = pants::knit_legs(&d, (knee - m.hem_width) / 4.0, !plain);
    let opening = 2.0 * (wf + wb);
    if opening < m.hip + 10.0 {
        return Err(fail(
            "hip_ease",
            format!(
                "ウエストの開き（{:.1} cm）がヒップ + 1 cm より短く、はけません。ヒップのゆとりを大きくしてください",
                opening / 10.0
            ),
        ));
    }
    let seam = m.seam_allowance;
    let rib = o.waist_rib >= 0.5;
    // 脇ではぐ 2 枚（G-14）: 前は前のウエスト線 × 2、後ろは後ろのウエスト線 × 2（リブは × 0.8）。
    // 1 枚の輪（開きの長さ）は、地の目が幅の向きなので二つ折りの 150 cm 幅・紳士 XXL の 110 cm 幅に入らない
    let k = if rib { WAIST_RIB_RATIO } else { 1.0 };
    let (waistband_front, waistband_back) = ((2.0 * wf * k).round(), (2.0 * wb * k).round());
    let waistband_length = waistband_front + waistband_back;
    let elastic_length = (ELASTIC_RATIO * m.waist).round();
    let rw = 2.0 * m.belt_width;
    let x0 = 20.0;
    // 裾のリブなしでも同じ置き場所（裾の折り代 3 cm の下にまだ 7 cm 空く）
    let y0 = -(rw + seam + 100.0);
    let xb = x0 + waistband_front + 2.0 * seam + BAND_GAP;
    let kind = if rib { "リブ" } else { "共布" };
    // 合印: 両端が脇、中央が前中心（後ろは後ろ中心）
    let mut band = tee::rib_piece(
        "JoggerWaistFront",
        "FRONT WAISTBAND (ELASTIC CASING)",
        &format!("前ウエストベルト（{kind} 1 枚、二つ折り）"),
        waistband_front,
        rw,
        (x0, y0),
        &[0.5],
    );
    let mut band_back = tee::rib_piece(
        "JoggerWaistBack",
        "BACK WAISTBAND (ELASTIC CASING)",
        &format!("後ろウエストベルト（{kind} 1 枚、二つ折り）"),
        waistband_back,
        rw,
        (xb, y0),
        &[0.5],
    );
    // 名前は上半分（前中心・後ろ中心の合印を避けて左寄り）、ゴムの長さは後ろの下半分（前の下半分はひもの穴の印）
    band.labels[0].at = tee::ptp((x0 + 0.3 * waistband_front, y0 + 0.75 * rw), 0.0);
    band_back.labels[0].at = tee::ptp((xb + 0.3 * waistband_back, y0 + 0.75 * rw), 0.0);
    band_back.labels.push(Label {
        at: tee::ptp((xb + 0.5 * waistband_back, y0 + 0.25 * rw), 0.0),
        text_en: format!("ELASTIC {elastic_length:.0} MM"),
        text_ja: format!("ゴム {:.1} cm（重ね 2 cm 別）", elastic_length / 10.0),
        height: 5.0,
    });
    // ウエストのひも（大人だけ、G-08・G-09）: 前中心の左右、外側になる半分のまん中に穴の印
    let mut cord_length = 0.0;
    if o.waist_cord >= 0.5 && !child_sized(m) {
        let (cx, ey, r) = (x0 + waistband_front / 2.0, y0 + rw / 4.0, 4.0);
        for s in [-1.0, 1.0] {
            let ex = cx + s * EYELET_OFF;
            band.paths
                .push(tee::poly(Role::Notch, &[(ex - r, ey), (ex + r, ey)], 0.0));
            band.paths
                .push(tee::poly(Role::Notch, &[(ex, ey - r), (ex, ey + r)], 0.0));
        }
        band.labels.push(Label {
            at: tee::ptp((cx + EYELET_OFF + 70.0, ey), 0.0),
            text_en: "EYELET".into(),
            text_ja: "ひもの穴（外側の 1 枚だけ）".into(),
            height: 4.0,
        });
        cord_length = ((m.waist + 2.0 * CORD_TAIL) / 10.0).round() * 10.0;
    }
    let info = |cuff_length: f64| JoggerInfo {
        opening,
        waistband_length,
        waistband_front,
        waistband_back,
        elastic_length,
        cuff_length,
        knee,
        cord_length,
    };
    if plain {
        return Ok((vec![front, back, band, band_back], info(0.0)));
    }
    let cuff_length = (m.hem_width * o.leg_ratio).round();
    let cw = 2.0 * o.hem_rib;
    let cuff = tee::rib_piece(
        "AnkleRib",
        "ANKLE RIB",
        "裾のリブ（2 枚、二つ折りの輪）",
        cuff_length,
        cw,
        (x0, y0 - 2.0 * seam - 40.0 - cw),
        &[0.5],
    );
    Ok((vec![front, back, band, band_back, cuff], info(cuff_length)))
}

#[cfg(test)]
#[path = "jogger_tests.rs"]
mod tests;
