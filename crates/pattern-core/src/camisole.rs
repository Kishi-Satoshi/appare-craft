//! キャミソール・スリップドレス（肩ひもの織物の服。あきなしで、かぶって着る。仮の決め U-01〜U-26）。
//!
//! 独自の式の数値の製図。身頃原型（肩線つき）は使わない:
//! - 前身頃・後ろ身頃: 左右つないだ 1 枚ずつ（中心が x = 0）。脇は、脇の上端（胸の線）から裾までまっすぐな 1 本の線で、
//!   前後で同じ傾き・同じ長さ（U-03）。裾は脇で上がる曲線（脇の線と直角に交わる）
//! - 前の上端: 肩ひもの付け位置（左右）を頂点に、前中心で下がり、脇へ下がる（U-05）。後ろの上端はほぼまっすぐ（U-06）
//! - 胸ダーツ: 前の脇から胸の高い点へ向かう横のダーツ（欄。0 でなし。U-07）。ダーツの分だけ前の脇を上へ伸ばしてあり、
//!   ダーツを縫うと前後の脇が同じ長さになる
//! - 上端は見返し（前・後ろ 1 枚ずつ、U-08）で始末し、肩ひも（2 本、U-09）を見返しとの間に挟む
//! - 「バイアス裁ち」: 身頃と見返しの地の目線を 45° にする（U-10）
//! - 「上端をバイアステープで始末」: 見返しを作らず、テープの長さを出す（U-21・U-22）
//! - 「長さを変える金具」: 肩ひもを、金具に通す分とリングのループの分だけ長くする（U-23〜U-25）
//!
//! 座標は mm、ウエストが y = 0、上が +y。前身頃は中心が x = 0、後ろ身頃はその右、見返しと肩ひもは下に置く。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 胸の線（脇の上端）の高さ ÷ 背丈（ウエストから上へ。仮の決め U-02）。
pub const BUST_UP: f64 = 0.45;
/// 胸の線から胸の高い点まで下がる長さ ÷ 背丈（U-02）。
pub const BP_DROP: f64 = 0.12;
/// ウエストから腰の線まで ÷ 背丈（U-02）。
pub const HIP_DOWN: f64 = 0.47;
/// 肩の高さ（肩ひもが肩の上を通る点。ウエストから上へ）÷ 背丈（U-09）。
pub const SHOULDER_UP: f64 = 0.98;
/// 前の幅は 1/4 + これ、後ろの幅は 1/4 − これ（mm、U-03）。
pub const FRONT_SHIFT: f64 = 5.0;
/// 前の肩ひもの位置（前中心から）÷ 胸囲。胸の高い点も同じ位置とみなす（U-05）。
pub const STRAP_X_FRONT: f64 = 0.105;
/// 後ろの肩ひもの位置（後ろ中心から）÷ 胸囲（U-06）。
pub const STRAP_X_BACK: f64 = 0.095;
/// 前の上端の高さ ÷ 背丈（号の表の値を作る比。5 mm 単位。U-05）と、高さの上限 ÷ 背丈。
pub const RISE_RATIO: f64 = 0.22;
pub const RISE_MAX_RATIO: f64 = 0.32;
/// 前の上端の高さの下限（mm、U-05）。
pub const RISE_MIN: f64 = 40.0;
/// 前中心の上端は、脇の上端（胸の線）よりこれ以上高くする（mm、U-05）。
pub const CENTER_ABOVE: f64 = 20.0;
/// 後ろの上端の高さ（胸の線から上、mm。U-06）。
pub const BACK_RISE: f64 = 15.0;
/// 胸ダーツの幅の範囲（mm、0 はなし。U-07）。
pub const DART_RANGE: (f64, f64) = (8.0, 30.0);
/// 胸ダーツの先は、胸の高い点からこれだけ手前で止める（mm、U-07）。ダーツの長さの下限。
pub const DART_SHORT: f64 = 25.0;
pub const DART_MIN_LENGTH: f64 = 30.0;
/// 胸ダーツの幅の既定（mm、婦人の号はどれも同じ。子どもの号は 0。U-07）。
pub const DART: f64 = 20.0;
/// 見返しの幅（脇の縫い目に沿って、mm。U-08）と、見返しの下の端とダーツの間に空ける長さ（mm）。
pub const FACING: f64 = 30.0;
pub const FACING_CLEAR: f64 = 5.0;
/// 肩ひもの幅（仕上がり）の既定・子どもの号の値・範囲（mm、U-09）。
pub const STRAP_WIDTH: f64 = 10.0;
pub const KID_STRAP_WIDTH: f64 = 15.0;
/// 子どもの号の「前中心の下がり」（mm、U-12）。
pub const KID_DIP: f64 = 20.0;
pub const STRAP_WIDTH_RANGE: (f64, f64) = (6.0, 40.0);
/// 肩ひもの長さの式で、前の肩から胸までを長く見る分と、着て合わせるための余分（mm、U-09）。
pub const STRAP_FRONT_EXTRA: f64 = 20.0;
pub const STRAP_ADJUST: f64 = 30.0;
/// バイアステープの始末（U-21）: テープの仕上がりの幅 + 胸ダーツとの間（mm。見返しの `FACING + FACING_CLEAR` の代わり）。
pub const TAPE_CLEAR: f64 = 15.0;
/// バイアステープの長さに足す分（1 本ごと。両端の折り込み 1 cm ずつ + 余分 1 cm。mm、U-22）。
pub const TAPE_EXTRA: f64 = 30.0;
/// 長さを変える金具（U-23）: 基準の長さから長くできる量 = 8 の字カンとリングの間で二重になる長さ（mm）。
pub const ADJUST_RANGE: f64 = 60.0;
/// リングを付けるループの仕上がりの長さ（前の上端からリングまで、mm。U-23）。
pub const RING_LOOP: f64 = 15.0;
/// 8 の字カンの中央の棒に巻いて縫い留める折り返し（mm、U-23）。
pub const SLIDER_FOLD: f64 = 20.0;
/// 金具を使える肩ひもの幅の上限（mm、U-24）。
pub const ADJUSTER_STRAP_MAX: f64 = 25.0;
/// 金具の内側の幅（mm、U-24）。肩ひもの幅以上でいちばん小さいものを選ぶ。
pub const ADJUSTER_SIZES: [f64; 8] = [6.0, 8.0, 10.0, 12.0, 15.0, 18.0, 20.0, 25.0];
/// 肩ひもの外の端から脇の上端までの下限（mm、U-05）。
pub const STRAP_SIDE_MIN: f64 = 30.0;
/// かぶって着られる胸囲のゆとりの下限: たて地、バイアス裁ち（mm、U-04）。上限。
pub const EASE_MIN: f64 = 60.0;
pub const EASE_MIN_BIAS: f64 = 30.0;
pub const EASE_MAX: f64 = 300.0;
/// 腰囲のゆとりの下限（mm、U-04）。
pub const HIP_EASE_MIN: f64 = 40.0;
/// 脇の線の傾き（横 ÷ 縦）の上限（U-03）。
pub const SIDE_SLOPE_MAX: f64 = 0.35;
/// 裾の広がり（脇で片側）の上限（mm、U-03）。
pub const FLARE_MAX: f64 = 200.0;
/// 体の寸法と丈の範囲（mm、U-01）。
pub const BUST_RANGE: (f64, f64) = (450.0, 1400.0);
pub const HIP_RANGE: (f64, f64) = (450.0, 1500.0);
pub const BACK_LENGTH_RANGE: (f64, f64) = (200.0, 520.0);
pub const LENGTH_RANGE: (f64, f64) = (50.0, 1200.0);
/// 裾の折り代の上限（mm。曲がった裾なので細く、U-11）。
pub const HEM_MAX: f64 = 40.0;
/// 丈がこれ以上で、裾回りがこれより狭いと注意（mm、U-20）。
pub const LONG_LENGTH: f64 = 750.0;
pub const LONG_HEM_MIN: f64 = 1200.0;
/// 前身頃と後ろ身頃の間（出来上がり線どうし、mm）、段の間（縫い代の外から、mm）。
pub const GAP: f64 = 100.0;
pub const ROW_GAP: f64 = 60.0;

/// キャミソールの採寸値と設定（mm、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct CamisoleMeasurements {
    pub bust: f64,
    pub hip: f64,
    pub back_length: f64,
    /// ウエストから裾までの丈。
    pub below_waist: f64,
    pub bust_ease: f64,
    pub hip_ease: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    /// 前の上端の高さ（胸の線から肩ひもの付け位置まで）。
    pub rise: f64,
    /// 前中心の下がり（肩ひもの付け位置から前中心の上端まで）。
    pub dip: f64,
    /// 胸ダーツの幅（0 でなし）。
    pub dart: f64,
    /// 裾の広がり（脇で片側）。
    pub flare: f64,
    /// 肩ひもの幅（仕上がり）。
    pub strap_width: f64,
    /// バイアス裁ち（0/1）。
    pub bias: f64,
    /// 上端をバイアステープで始末する（0/1。見返しを作らない）。
    pub binding: f64,
    /// 肩ひもに長さを変える金具（8 の字カンとリング）を付ける（0/1）。
    pub adjuster: f64,
}

impl Default for CamisoleMeasurements {
    fn default() -> Self {
        CamisoleMeasurements {
            bust: 830.0,
            hip: 910.0,
            back_length: 380.0,
            below_waist: 200.0,
            bust_ease: 80.0,
            hip_ease: 80.0,
            seam_allowance: 10.0,
            hem_allowance: 20.0,
            rise: rise_for(380.0),
            dip: 30.0,
            dart: DART,
            flare: 0.0,
            strap_width: STRAP_WIDTH,
            bias: 0.0,
            binding: 0.0,
            adjuster: 0.0,
        }
    }
}

impl CamisoleMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 8] {
        [
            ("bust", self.bust, "バスト"),
            ("hip", self.hip, "ヒップ"),
            ("back_length", self.back_length, "背丈"),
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
                "cami_rise",
                self.rise,
                "前の上端の高さ（胸の線から肩ひもの付け位置まで）",
            ),
            ("cami_dip", self.dip, "前中心の下がり（0 でまっすぐ）"),
            ("cami_dart", self.dart, "胸ダーツの幅（脇、0 でなし）"),
            (
                "cami_flare",
                self.flare,
                "裾の広がり（脇で片側、0 でヒップからまっすぐ）",
            ),
            ("cami_strap", self.strap_width, "肩ひもの幅（仕上がり）"),
            (
                "bias_cut",
                self.bias,
                "バイアス裁ち（地の目を 45° に。体に沿い、ゆとりを小さくできる）",
            ),
            (
                "cami_binding",
                self.binding,
                "上端をバイアステープで始末（見返しを作らない）",
            ),
            (
                "cami_adjuster",
                self.adjuster,
                "肩ひもに長さを変える金具（8 の字カンとリング）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 16] {
        [
            ("bust", &mut self.bust),
            ("hip", &mut self.hip),
            ("back_length", &mut self.back_length),
            ("below_waist", &mut self.below_waist),
            ("bust_ease", &mut self.bust_ease),
            ("hip_ease", &mut self.hip_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("cami_rise", &mut self.rise),
            ("cami_dip", &mut self.dip),
            ("cami_dart", &mut self.dart),
            ("cami_flare", &mut self.flare),
            ("cami_strap", &mut self.strap_width),
            ("bias_cut", &mut self.bias),
            ("cami_binding", &mut self.binding),
            ("cami_adjuster", &mut self.adjuster),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の「前の上端の高さ」（mm、5 mm 単位。U-05）: 背丈 × `RISE_RATIO`。
pub fn rise_for(back_length: f64) -> f64 {
    round5(RISE_RATIO * back_length).max(RISE_MIN)
}

/// バイアス裁ちか。
pub fn is_bias(m: &CamisoleMeasurements) -> bool {
    m.bias >= 0.5
}

/// 上端をバイアステープで始末するか（見返しを作らない）。
pub fn is_binding(m: &CamisoleMeasurements) -> bool {
    m.binding >= 0.5
}

/// 肩ひもに長さを変える金具を付けるか。
pub fn is_adjuster(m: &CamisoleMeasurements) -> bool {
    m.adjuster >= 0.5
}

/// 金具（8 の字カン・リング）の内側の幅（mm、U-24）: 肩ひもの幅以上でいちばん小さいもの。
pub fn adjuster_size(strap_width: f64) -> Option<f64> {
    ADJUSTER_SIZES
        .into_iter()
        .find(|&s| s >= strap_width - 1e-9)
}

/// 製図の骨組み（前後で同じもの）。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 胸の線（脇の上端）の高さ。
    yb: f64,
    /// 脇の線の傾き（下へ 1 行くと外へ st）と、√(1 + st²)。
    st: f64,
    k: f64,
    /// 裾の脇の上がり。
    lift: f64,
    /// (バスト + ゆとり) ÷ 4。
    q: f64,
}

fn frame(m: &CamisoleMeasurements) -> Frame {
    let yb = BUST_UP * m.back_length;
    let q = (m.bust + m.bust_ease) / 4.0;
    let h = q.max((m.hip + m.hip_ease) / 4.0);
    let drop = yb + m.below_waist;
    let s_hip = (h - q) / (yb + HIP_DOWN * m.back_length);
    let st = if drop > 0.0 {
        s_hip + m.flare / drop
    } else {
        0.0
    };
    let xe = (q + st * drop) / (1.0 + st * st / 2.0);
    Frame {
        yb,
        st,
        k: st.hypot(1.0),
        lift: st * xe / 2.0,
        q,
    }
}

/// 半身の点（右半分、中心が x = 0）。
#[derive(Debug, Clone)]
struct Half {
    /// 脇の上端（前はダーツの分だけ上）。
    top: P,
    /// 裾の脇、裾の中ほど、裾の中心。
    hem: P,
    hem_mid: P,
    hem_center: P,
    /// 上端: 袖ぐりの途中、肩ひもの外・内の端、（前だけ）前中心までの途中、中心の上端。
    via: P,
    strap_out: P,
    strap_in: P,
    neck_mid: Option<P>,
    center_top: P,
    /// 見返しの下の端（脇）。
    facing: P,
    /// 胸ダーツ（上の足、先、下の足）。
    dart: Option<[P; 3]>,
    /// ウエストの高さの脇の点。
    waist: P,
}

fn half(m: &CamisoleMeasurements, f: &Frame, front: bool) -> Half {
    let qb = f.q + if front { FRONT_SHIFT } else { -FRONT_SHIFT };
    let u = (qb, f.yb);
    let down = (f.st / f.k, -1.0 / f.k);
    let d = if front { m.dart } else { 0.0 };
    let top = (u.0 - d * down.0, u.1 - d * down.1);
    let along = |t: f64| (top.0 + t * down.0, top.1 + t * down.1);
    let hem_y = -m.below_waist + f.lift;
    let hem = (qb + f.st * (f.yb - hem_y), hem_y);
    let sw = m.strap_width;
    let (xs, yt) = if front {
        (STRAP_X_FRONT * m.bust, f.yb + m.rise)
    } else {
        (STRAP_X_BACK * m.bust, f.yb + BACK_RISE)
    };
    let strap_out = (xs + sw / 2.0, yt);
    let strap_in = (xs - sw / 2.0, yt);
    let (kx, ky) = if front { (0.45, 0.2) } else { (0.5, 0.35) };
    let via = (
        strap_out.0 + kx * (top.0 - strap_out.0),
        top.1 + ky * (yt - top.1),
    );
    let (neck_mid, center_top) = if front {
        (
            Some((0.5 * strap_in.0, yt - 0.8 * m.dip)),
            (0.0, yt - m.dip),
        )
    } else {
        (None, (0.0, yt))
    };
    let dart = (front && d > 0.0).then(|| {
        let a = BP_DROP * m.back_length * f.k;
        let c = along(a + d / 2.0);
        let len = c.0 - STRAP_X_FRONT * m.bust - DART_SHORT;
        let n = (-1.0 / f.k, -f.st / f.k);
        [along(a), (c.0 + len * n.0, c.1 + len * n.1), along(a + d)]
    });
    Half {
        top,
        hem,
        hem_mid: (hem.0 / 2.0, -m.below_waist + f.lift / 4.0),
        hem_center: (0.0, -m.below_waist),
        via,
        strap_out,
        strap_in,
        neck_mid,
        center_top,
        facing: along(FACING),
        dart,
        waist: (qb + f.st * f.yb, 0.0),
    }
}

/// 値を確かめる。
pub fn validate_camisole(m: &CamisoleMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        let zero_ok = matches!(
            name,
            "cami_dip" | "cami_dart" | "cami_flare" | "bias_cut" | "cami_binding" | "cami_adjuster"
        );
        if v < 0.0 || (v == 0.0 && !zero_ok) {
            return Err(fail(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    let range = |name: &str, v: f64, ja: &str, (lo, hi): (f64, f64)| {
        if (lo..=hi).contains(&v) {
            Ok(())
        } else {
            Err(fail(
                name,
                format!(
                    "{ja}は {}〜{} cm にしてください",
                    Expr::mm(lo / 10.0).text,
                    Expr::mm(hi / 10.0).text
                ),
            ))
        }
    };
    range("bust", m.bust, "バスト", BUST_RANGE)?;
    range("hip", m.hip, "ヒップ", HIP_RANGE)?;
    range("back_length", m.back_length, "背丈", BACK_LENGTH_RANGE)?;
    range(
        "below_waist",
        m.below_waist,
        "ウエストから裾までの丈",
        LENGTH_RANGE,
    )?;
    if !(0.0..=1.0).contains(&m.bias) {
        return Err(fail("bias_cut", "バイアス裁ちは 0 か 1 にしてください"));
    }
    if !(0.0..=1.0).contains(&m.binding) {
        return Err(fail(
            "cami_binding",
            "上端をバイアステープで始末は 0 か 1 にしてください",
        ));
    }
    if !(0.0..=1.0).contains(&m.adjuster) {
        return Err(fail(
            "cami_adjuster",
            "長さを変える金具は 0 か 1 にしてください",
        ));
    }
    let ease_min = if is_bias(m) { EASE_MIN_BIAS } else { EASE_MIN };
    if m.bust_ease < ease_min {
        return Err(fail(
            "bust_ease",
            format!(
                "あきがなく、かぶって着るので、バストのゆとりは {} cm 以上にしてください{}",
                Expr::mm(ease_min / 10.0).text,
                if is_bias(m) {
                    ""
                } else {
                    "（バイアス裁ちなら 3 cm から）"
                }
            ),
        ));
    }
    range(
        "bust_ease",
        m.bust_ease,
        "バストのゆとり",
        (ease_min, EASE_MAX),
    )?;
    range(
        "hip_ease",
        m.hip_ease,
        "ヒップのゆとり",
        (HIP_EASE_MIN, EASE_MAX),
    )?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 20.0))?;
    if m.hem_allowance < m.seam_allowance || m.hem_allowance > HEM_MAX {
        return Err(fail(
            "hem_allowance",
            format!(
                "裾の折り代は縫い代以上、{} cm 以下にしてください（曲がった裾なので細く折ります）",
                Expr::mm(HEM_MAX / 10.0).text
            ),
        ));
    }
    range(
        "cami_rise",
        m.rise,
        "前の上端の高さ",
        (RISE_MIN, (RISE_MAX_RATIO * m.back_length).floor()),
    )?;
    if m.dip > m.rise - CENTER_ABOVE {
        return Err(fail(
            "cami_dip",
            format!(
                "前中心の下がりは {} cm 以下にしてください（前中心の上端は胸の線より 2 cm 以上高く）",
                Expr::mm((m.rise - CENTER_ABOVE) / 10.0).text
            ),
        ));
    }
    range("cami_strap", m.strap_width, "肩ひもの幅", STRAP_WIDTH_RANGE)?;
    if is_adjuster(m) && m.strap_width > ADJUSTER_STRAP_MAX {
        return Err(fail(
            "cami_strap",
            format!(
                "長さを変える金具を付けるときは、肩ひもの幅を {} cm 以下にしてください（金具の幅に合わせます）",
                Expr::mm(ADJUSTER_STRAP_MAX / 10.0).text
            ),
        ));
    }
    range("cami_flare", m.flare, "裾の広がり", (0.0, FLARE_MAX))?;
    let f = frame(m);
    if f.st > SIDE_SLOPE_MAX {
        return Err(fail(
            "cami_flare",
            "丈に比べて裾の広がりが大きすぎます（裾の広がりを小さくするか、丈を長くしてください）",
        ));
    }
    // 肩ひもの位置: 内の端は中心から 1.5 cm 以上、外の端は後ろの脇の上端から 3 cm 以上
    let xs_in = STRAP_X_BACK * m.bust - m.strap_width / 2.0;
    let xs_out = STRAP_X_FRONT * m.bust + m.strap_width / 2.0;
    if xs_in < 15.0 || xs_out + STRAP_SIDE_MIN > f.q - FRONT_SHIFT {
        return Err(fail(
            "cami_strap",
            "肩ひもが広すぎて、上端に収まりません（肩ひもの幅を狭くしてください）",
        ));
    }
    if m.dart != 0.0 {
        range("cami_dart", m.dart, "胸ダーツの幅", DART_RANGE)?;
        let a = BP_DROP * m.back_length * f.k;
        if is_binding(m) {
            if a < TAPE_CLEAR {
                return Err(fail(
                    "cami_dart",
                    "背丈が短く、胸ダーツが上端のバイアステープにかかります（胸ダーツの幅を 0 にしてください）",
                ));
            }
        } else if a < FACING + FACING_CLEAR {
            return Err(fail(
                "cami_dart",
                "背丈が短く、胸ダーツが上端の見返しにかかります（胸ダーツの幅を 0 にしてください）",
            ));
        }
        let h = half(m, &f, true);
        let ok = h.dart.is_some_and(|d| {
            let len = (d[1].0 - d[0].0).hypot(d[1].1 - d[0].1);
            len >= DART_MIN_LENGTH && d[2].1 > h.hem.1 + 20.0
        });
        if !ok {
            return Err(fail(
                "cami_dart",
                "胸ダーツが短すぎるか、裾にかかります（胸ダーツの幅を 0 にしてください）",
            ));
        }
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_camisole(m: &CamisoleMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    let f = frame(m);
    let hem = hem_round(m, &f);
    if m.below_waist >= LONG_LENGTH && hem < LONG_HEM_MIN {
        w.push(fail(
            "cami_flare",
            format!(
                "丈が長く裾回りが {:.0} cm なので、歩きにくいかもしれません（裾の広がりを足すか、脇の裾にスリットを）",
                hem / 10.0
            ),
        ));
    }
    if is_bias(m) && m.dart != 0.0 {
        w.push(fail(
            "cami_dart",
            "バイアス裁ちは生地が体に沿うので、胸ダーツをなくしても着られます（胸ダーツの幅を 0 に）",
        ));
    }
    w
}

fn hem_round(m: &CamisoleMeasurements, f: &Frame) -> f64 {
    [true, false]
        .into_iter()
        .map(|front| {
            let h = half(m, f, front);
            2.0 * spline_len(&[h.hem_center, h.hem_mid, h.hem])
        })
        .sum()
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamisoleInfo {
    /// 脇の縫い目: 前（ダーツを縫ったあと）と後ろ。
    pub side_front: f64,
    pub side_back: f64,
    /// 上端の長さ（脇から脇まで。見返しも同じ線）: 前・後ろ。
    pub top_front: f64,
    pub top_back: f64,
    /// 見返しの脇の長さ: 前・後ろ。
    pub facing_side_front: f64,
    pub facing_side_back: f64,
    /// 仕上がりのバスト（脇の上端の高さの一周）・ヒップ（腰の線が裾より下なら 0）・裾回り。
    pub bust_round: f64,
    pub hip_round: f64,
    pub hem_round: f64,
    /// 肩ひもの長さ（縫い代を除く 1 本。着て合わせる余分 `STRAP_ADJUST` を含む）と幅（仕上がり）。
    pub strap_length: f64,
    pub strap_width: f64,
    /// 着丈の目安: 前の肩ひもの付け位置から裾の中心まで。
    pub front_length: f64,
    /// 胸ダーツの幅（なしは 0）。
    pub dart: f64,
    /// バイアステープの長さ（始末しないときは 0。U-22）: 前の衿ぐり（左右の肩ひもの間）と、残り（袖ぐりから後ろの上端をひと回り）。
    /// どちらも両端の折り込みと余分 `TAPE_EXTRA` を足して cm 単位に切り上げた長さ。
    pub tape_neck: f64,
    pub tape_round: f64,
    /// 長さを変える金具（付けないときは 0。U-23・U-24）: 金具の内側の幅、着たときの基準の長さ（前の上端から後ろの上端まで）、
    /// 縫って返した帯から切り取るループの長さ（1 本ぶん）。
    pub adjuster_size: f64,
    pub strap_run: f64,
    pub strap_loop: f64,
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

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

fn mx(p: P) -> P {
    (-p.0, p.1)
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

/// 上端の線（左の脇の上端 → 右の脇の上端）。
fn top_paths(h: &Half, role: Role) -> Vec<Path> {
    let mut out = vec![spline(role, &[mx(h.top), mx(h.via), mx(h.strap_out)])];
    match h.neck_mid {
        Some(nm) => {
            out.push(poly(role, &[mx(h.strap_out), mx(h.strap_in)]));
            out.push(spline(
                role,
                &[mx(h.strap_in), mx(nm), h.center_top, nm, h.strap_in],
            ));
            out.push(poly(role, &[h.strap_in, h.strap_out]));
        }
        None => out.push(poly(role, &[mx(h.strap_out), h.strap_out])),
    }
    out.push(spline(role, &[h.strap_out, h.via, h.top]));
    out
}

fn top_length(h: &Half) -> f64 {
    top_paths(h, Role::Stitch)
        .iter()
        .map(|p| geom::length(&geom::sample(p, geom::PER)))
        .sum()
}

/// 身頃の輪郭（左の脇 → 上端 → 右の脇 → 裾）。`hx` は裾の折り代から縫い代を引いた分（縫い代の元線だけ）。
fn body_outline(h: &Half, role: Role, hx: f64) -> Vec<Path> {
    let low = (hx > 1e-9).then(|| {
        let (dx, dy) = (h.top.0 - h.hem.0, h.top.1 - h.hem.1);
        (h.hem.0 + dx * hx / dy, h.hem.1 - hx)
    });
    let dn = |p: P| (p.0, p.1 - hx);
    let mut out = Vec::new();
    match low {
        Some(l) => out.push(poly(role, &[mx(l), mx(h.hem), mx(h.top)])),
        None => out.push(poly(role, &[mx(h.hem), mx(h.top)])),
    }
    out.extend(top_paths(h, role));
    match low {
        Some(l) => {
            out.push(poly(role, &[h.top, h.hem, l]));
            out.push(spline(
                role,
                &[l, dn(h.hem_mid), dn(h.hem_center), dn(mx(h.hem_mid)), mx(l)],
            ));
        }
        None => {
            out.push(poly(role, &[h.top, h.hem]));
            out.push(spline(
                role,
                &[h.hem, h.hem_mid, h.hem_center, mx(h.hem_mid), mx(h.hem)],
            ));
        }
    }
    out
}

/// 見返しの輪郭（左の脇 → 上端 → 右の脇 → 下の端）。
fn facing_outline(h: &Half, role: Role) -> Vec<Path> {
    let mut out = vec![poly(role, &[mx(h.facing), mx(h.top)])];
    out.extend(top_paths(h, role));
    out.push(poly(role, &[h.top, h.facing]));
    out.push(poly(role, &[h.facing, mx(h.facing)]));
    out
}

/// 地の目線: たて地は中心の縦の線、バイアス裁ちは中心を通る 45° の線。
fn grain(center: P, half_len: f64, bias: bool) -> Path {
    if bias {
        let g = half_len * std::f64::consts::FRAC_1_SQRT_2;
        poly(
            Role::Grain,
            &[(center.0 - g, center.1 - g), (center.0 + g, center.1 + g)],
        )
    } else {
        poly(
            Role::Grain,
            &[
                (center.0, center.1 - half_len),
                (center.0, center.1 + half_len),
            ],
        )
    }
}

/// 肩ひもが通る長さ（前の付け位置から肩を越えて後ろの付け位置まで。余分は含まない。U-09）。
pub fn strap_run(m: &CamisoleMeasurements) -> f64 {
    let yb = BUST_UP * m.back_length;
    let top = SHOULDER_UP * m.back_length;
    let front = top + STRAP_FRONT_EXTRA - (yb + m.rise);
    let back = top - (yb + BACK_RISE);
    front + back
}

/// リングを付けるループ 1 本ぶんの長さ（mm、U-23）: 二つ折りで仕上がり `RING_LOOP`、両端は上端の縫い代に挟む。
pub fn strap_loop(m: &CamisoleMeasurements) -> f64 {
    2.0 * (RING_LOOP + m.seam_allowance)
}

/// 肩ひもの長さ（縫い代を除く 1 本、5 mm 単位に切り上げ。U-09）。
/// 長さを変える金具を付けるとき（U-23）は、リングのループの分を引き、二重になる分と 8 の字カンの折り返しを足した肩ひもに、
/// 切り取るループの分を足した 1 本の帯（帯の両端の縫い代のうち片方は、ループに使う）。
pub fn strap_length(m: &CamisoleMeasurements) -> f64 {
    let len = if is_adjuster(m) {
        strap_run(m) - RING_LOOP + ADJUST_RANGE + SLIDER_FOLD + strap_loop(m) - m.seam_allowance
    } else {
        strap_run(m) + STRAP_ADJUST
    };
    (len / 5.0).ceil() * 5.0
}

/// キャミソールの型紙: 前身頃、後ろ身頃、前見返し、後ろ見返し、肩ひもの順
/// （上端をバイアステープで始末するときは、見返しがなく 前身頃、後ろ身頃、肩ひも）。
pub fn camisole_pieces(m: &CamisoleMeasurements) -> Result<(Vec<Piece>, CamisoleInfo), Fail> {
    validate_camisole(m)?;
    let f = frame(m);
    let (hf, hb) = (half(m, &f, true), half(m, &f, false));
    let bias = is_bias(m);
    let seam = m.seam_allowance;
    let hx = m.hem_allowance - seam;
    let tag = if bias { "（バイアス裁ち）" } else { "" };
    let inward = (-1.0, 0.0);

    let body = |h: &Half, name: &str, en: &str, ja: &str| {
        let mut paths = body_outline(h, Role::Stitch, 0.0);
        paths.extend(body_outline(h, Role::AllowanceBase, hx));
        if let Some(d) = h.dart {
            paths.push(poly(Role::Dart, &d));
            paths.push(poly(Role::Dart, &[mx(d[2]), mx(d[1]), mx(d[0])]));
        }
        let (lo, hi) = (h.hem_center.1, h.center_top.1.min(h.top.1));
        let mid = (lo + hi) / 2.0;
        let gl = if bias {
            (0.35 * (hi - lo)).min(0.7 * h.top.0)
        } else {
            0.35 * (hi - lo)
        };
        paths.push(grain((0.0, mid), gl, bias));
        // 合印: ウエストの高さの脇（左右）、上端と裾の中心
        if h.waist.1 > h.hem.1 + 10.0 {
            paths.push(notch(h.waist, inward));
            paths.push(notch(mx(h.waist), (1.0, 0.0)));
        }
        paths.push(notch(h.center_top, (0.0, -1.0)));
        paths.push(notch(h.hem_center, (0.0, 1.0)));
        Piece {
            name: name.into(),
            paths,
            labels: vec![label(
                (0.0, mid - gl - 25.0),
                en,
                &format!("{ja}（1 枚）{tag}"),
                8.0,
            )],
            outside: (0.0, h.hem.1 - hx - 100.0),
        }
    };
    let front = body(&hf, "CamiFront", "CAMISOLE FRONT", "前身頃");
    let mut back = body(&hb, "CamiBack", "CAMISOLE BACK", "後ろ身頃");
    // 後ろの上端に肩ひもの付け位置（左右）
    let xs_b = STRAP_X_BACK * m.bust;
    for s in [1.0, -1.0] {
        back.paths
            .push(notch((s * xs_b, hb.strap_out.1), (0.0, -1.0)));
    }
    let back_dx = hf.hem.0 + GAP + hb.hem.0;
    shift(&mut back, back_dx, 0.0);

    let facing = |h: &Half, name: &str, en: &str, ja: &str| {
        let mut paths = facing_outline(h, Role::Stitch);
        paths.extend(facing_outline(h, Role::AllowanceBase));
        let (lo, hi) = (h.facing.1, h.center_top.1.min(h.top.1));
        let mid = (lo + hi) / 2.0;
        let gl = 0.35 * (hi - lo).max(20.0);
        paths.push(grain((0.0, mid), gl, bias));
        paths.push(notch(h.center_top, (0.0, -1.0)));
        Piece {
            name: name.into(),
            paths,
            labels: vec![label(
                (0.5 * h.strap_in.0 + 0.5 * h.top.0, lo + 8.0),
                en,
                &format!("{ja}（1 枚）{tag}"),
                4.0,
            )],
            outside: (0.0, lo - 100.0),
        }
    };
    let mut ff = facing(&hf, "CamiFrontFacing", "FRONT FACING", "前見返し");
    let mut bf = facing(&hb, "CamiBackFacing", "BACK FACING", "後ろ見返し");
    for s in [1.0, -1.0] {
        bf.paths
            .push(notch((s * xs_b, hb.strap_out.1), (0.0, -1.0)));
    }
    // 見返しは身頃の裾（折り代の下）より下の段に置く
    let body_low = hf.hem_center.1.min(hb.hem_center.1) - hx - seam;
    let f_top = hf.strap_out.1.max(hf.top.1);
    let b_top = hb.strap_out.1;
    let row_top = body_low - ROW_GAP - seam;
    shift(&mut ff, 0.0, row_top - f_top);
    shift(&mut bf, back_dx, row_top - b_top);
    let f_low = row_top - (f_top - hf.facing.1);
    let b_low = row_top - (b_top - hb.facing.1);
    let binding = is_binding(m);

    // 肩ひも: 二つ折りの帯（中表に縫って返す）を 2 本
    let sl = strap_length(m);
    let sw = m.strap_width;
    // バイアステープの始末は見返しの段がないので、肩ひもを身頃のすぐ下の段に置く
    let y1 = if binding {
        row_top
    } else {
        f_low.min(b_low) - seam - ROW_GAP - seam
    };
    let y0 = y1 - 2.0 * sw;
    let x0 = -sl / 2.0;
    let rect = [(x0, y0), (x0 + sl, y0), (x0 + sl, y1), (x0, y1)];
    let closed = |role: Role| Path {
        role,
        curve: Curve::Polyline {
            pts: rect.iter().map(|&p| pt(p)).collect(),
            closed: true,
        },
    };
    let inset = (0.25 * sl).min(50.0);
    let strap = Piece {
        name: "CamiStrap".into(),
        paths: vec![
            closed(Role::Stitch),
            closed(Role::AllowanceBase),
            poly(
                Role::Grain,
                &[
                    (x0 + inset, y0 + 0.5 * sw),
                    (x0 + sl - inset, y0 + 0.5 * sw),
                ],
            ),
        ],
        labels: vec![label(
            (0.0, y0 + sw),
            "SHOULDER STRAP",
            &if is_adjuster(m) {
                format!(
                    "肩ひも（2 本、二つ折り。仕上がり幅 {} cm。縫って返してから {} cm を切り取り、リングのループにする）",
                    Expr::mm(sw / 10.0).text,
                    Expr::mm(strap_loop(m) / 10.0).text
                )
            } else {
                format!(
                    "肩ひも（2 本、二つ折り。仕上がり幅 {} cm）",
                    Expr::mm(sw / 10.0).text
                )
            },
            4.0,
        )],
        outside: (x0 - 100.0, y0 - 100.0),
    };

    let side = |h: &Half| (h.top.0 - h.hem.0).hypot(h.top.1 - h.hem.1);
    let fside = |h: &Half| (h.top.0 - h.facing.0).hypot(h.top.1 - h.facing.1);
    let hip_y = -HIP_DOWN * m.back_length;
    let hip_round = if hip_y > hf.hem.1.max(hb.hem.1) {
        4.0 * (f.q + f.st * (f.yb - hip_y))
    } else {
        0.0
    };
    let mut info = CamisoleInfo {
        side_front: side(&hf) - m.dart,
        side_back: side(&hb),
        top_front: top_length(&hf),
        top_back: top_length(&hb),
        facing_side_front: fside(&hf),
        facing_side_back: fside(&hb),
        bust_round: 4.0 * f.q,
        hip_round,
        hem_round: hem_round(m, &f),
        strap_length: sl,
        strap_width: sw,
        front_length: hf.strap_out.1 - hf.hem_center.1,
        dart: m.dart,
        tape_neck: 0.0,
        tape_round: 0.0,
        adjuster_size: 0.0,
        strap_run: 0.0,
        strap_loop: 0.0,
    };
    if binding {
        // 前の衿ぐり = 上端の線のうち、左右の肩ひもの内の端の間（3 本め）
        let neck = top_paths(&hf, Role::Stitch)
            .get(2)
            .map_or(0.0, |p| geom::length(&geom::sample(p, geom::PER)));
        let cm_up = |v: f64| ((v + TAPE_EXTRA) / 10.0).ceil() * 10.0;
        info.tape_neck = cm_up(neck);
        info.tape_round = cm_up(info.top_front + info.top_back - neck);
    }
    if is_adjuster(m) {
        info.adjuster_size = adjuster_size(sw).unwrap_or(0.0);
        info.strap_run = strap_run(m);
        info.strap_loop = strap_loop(m);
    }
    if binding {
        return Ok((vec![front, back, strap], info));
    }
    Ok((vec![front, back, ff, bf, strap], info))
}

#[cfg(test)]
#[path = "camisole_tests.rs"]
mod tests;
