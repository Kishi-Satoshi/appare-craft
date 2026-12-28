//! カーディガン（ニットの前あき・ボタン留め、仮の決め D-01〜D-24）。
//!
//! 新しい製図式は作らず、T シャツ・カットソー（tee.rs）の身頃・袖を使う。違うのは:
//! - 前身頃を前中心で左右に分ける。前端は前中心から前立ての幅の半分だけ控える（前立てのまん中が前中心になり、左右の前立てが重なる）
//! - 前立ては二つ折りのリブの帯。V ネックは裾のリブの下から前端・V の線・後ろの衿ぐりを通って後ろ中心まで続く帯を、
//!   V あき止まりと後ろ中心ではぐ（前立て 2 枚 + 衿ぐりの帯 2 枚。D-19）。丸首は衿ぐりのリブ（1 枚）を先に付け、
//!   前立て（2 枚）は裾からリブの上までまっすぐ
//! - 裾と袖口は折り代ではなくリブ（二つ折りの帯）。裾のリブは脇ではぐ後ろ 1 枚・前 2 枚。丈と袖丈の欄はリブを含む仕上がりなので、身頃と袖はリブの幅だけ短く作る
//! - ボタン穴・ボタン付け位置の印は前立ての帯に付ける（左右同じ帯。どちらにボタン穴を作るかは作り方メモ）
//! - ポケット（パッチ、左右）は選べる
//! - ラグラン袖（選択、D-21〜D-24）: T シャツの長さを合わせたラグラン（T-19）の後ろ身頃・袖をそのまま使う。前身頃は
//!   肩線と袖ぐりの代わりにラグラン線。V の線は V あき止まりからラグラン線の上の点へ。衿ぐりの帯・リブは、袖の上の衿ぐりの分も通る
//!
//! 座標は tee.rs と同じ（mm、ウエストが y = 0、上が +y、身頃は中心が x = 0）。

use crate::geom::{self, P};
use crate::model::{Label, Path, Piece, Role};
use crate::tee::{self, TeeInfo, TeeMeasurements};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 裾のリブの幅（仕上がり、mm。仮の決め D-04）。
pub const HEM_RIB: f64 = 50.0;
/// 袖口のリブの幅（仕上がり、mm。仮の決め D-04）。
pub const CUFF_RIB: f64 = 50.0;
/// 裾のリブの長さ ÷ 身頃の裾（左の前端から右の前端まで。仮の決め D-05）。
pub const HEM_RATIO: f64 = 0.9;
/// 袖口のリブの長さ ÷ 袖口の一周（仮の決め D-05）。
pub const CUFF_RATIO: f64 = 0.8;
/// リブの幅の範囲（仕上がり、mm。D-04）。
pub const RIB_RANGE: (f64, f64) = (30.0, 100.0);
/// 前立ての幅（仕上がり、mm。仮の決め D-06）と、その範囲。
pub const BAND_WIDTH: f64 = 30.0;
pub const BAND_RANGE: (f64, f64) = (20.0, 50.0);
/// 前立ての長さ ÷ 付ける線: 前端（裾から V あき止まり・丸首の衿ぐりまで。ボタンが並ぶので伸ばさない。仮の決め D-08）。
pub const BAND_FRONT_RATIO: f64 = 1.0;
/// 前立ての長さ ÷ 付ける線: V の線（少しだけ伸ばして付ける。仮の決め D-08）。
pub const BAND_SLOPE_RATIO: f64 = 0.95;
/// 前立ての長さ ÷ 付ける線: 後ろの衿ぐり（丸首は衿ぐりのリブの全体。欄の既定。仮の決め D-08）。
pub const BAND_NECK_RATIO: f64 = 0.85;
/// V あき止まりの深さ（首の横から下へ、mm。仮の決め D-09）と、その下限。
pub const V_DEPTH: f64 = 220.0;
pub const V_DEPTH_MIN: f64 = 100.0;
/// V あき止まりから身頃の裾（リブの縫い目）までの下限（mm、D-09）。
pub const V_ABOVE_HEM: f64 = 50.0;
/// ボタンの数の既定と範囲（仮の決め D-10）。
pub const BUTTONS: f64 = 5.0;
pub const BUTTONS_RANGE: (f64, f64) = (2.0, 10.0);
/// 1 個目のボタン: V あき止まりから下へ（mm、仮の決め D-10）。
pub const BUTTON_BELOW_V: f64 = 10.0;
/// いちばん上のボタン穴の端と、V あき止まりのはぎ目の間の下限（mm、仮の決め D-20）。
pub const HOLE_BELOW_SEAM: f64 = 1.0;
/// ボタンの間隔の下限（mm、仮の決め D-10）。
pub const BUTTON_PITCH_MIN: f64 = 40.0;
/// ボタンの間隔がこれより広いと注意を出す（mm、仮の決め D-10）。
pub const BUTTON_PITCH_WARN: f64 = 120.0;
/// ボタン穴の長さ = ボタンの直径 + これ（mm、仮の決め D-11）。
pub const HOLE_EXTRA: f64 = 3.0;
/// ポケットの口の折り返し（mm、仮の決め D-13）。
pub const POCKET_FOLD: f64 = 25.0;
/// ポケットの底: 身頃の裾（リブの縫い目）から上へ（mm、仮の決め D-13）。
pub const POCKET_ABOVE_HEM: f64 = 20.0;
/// ポケットの幅の上限と、深さの下限（mm、仮の決め D-13）。
pub const POCKET_MAX: f64 = 140.0;
pub const POCKET_MIN_DEPTH: f64 = 60.0;

/// カーディガンだけの設定（mm、ratio は比、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct CardiganOptions {
    pub hem_rib: f64,
    pub cuff_rib: f64,
    pub hem_ratio: f64,
    pub cuff_ratio: f64,
    /// 前立ての幅（仕上がり）。
    pub band_width: f64,
    /// 前立ての後ろの衿ぐりの分（丸首は衿ぐりのリブ）の長さ ÷ 付ける線。
    pub band_ratio: f64,
    /// V ネック（0/1。0 は丸首）。
    pub v_neck: f64,
    /// V あき止まりの深さ（首の横から下へ）。
    pub v_depth: f64,
    /// ボタンの数。
    pub band_buttons: f64,
    /// ポケット（パッチ、左右。0/1）。
    pub cardigan_pocket: f64,
    /// ラグラン袖（0/1。仮の決め D-21）。
    pub raglan: f64,
}

impl Default for CardiganOptions {
    fn default() -> Self {
        CardiganOptions {
            hem_rib: HEM_RIB,
            cuff_rib: CUFF_RIB,
            hem_ratio: HEM_RATIO,
            cuff_ratio: CUFF_RATIO,
            band_width: BAND_WIDTH,
            band_ratio: BAND_NECK_RATIO,
            v_neck: 1.0,
            v_depth: V_DEPTH,
            band_buttons: BUTTONS,
            cardigan_pocket: 0.0,
            raglan: 0.0,
        }
    }
}

impl CardiganOptions {
    /// 欄: 名前、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 11] {
        [
            ("hem_rib", self.hem_rib, "裾のリブの幅（仕上がり）"),
            (
                "hem_ratio",
                self.hem_ratio,
                "裾のリブの長さ ÷ 身頃の裾（前端から前端まで）",
            ),
            ("cuff_rib", self.cuff_rib, "袖口のリブの幅（仕上がり）"),
            (
                "cuff_ratio",
                self.cuff_ratio,
                "袖口のリブの長さ ÷ 袖口の一周",
            ),
            ("band_width", self.band_width, "前立ての幅（仕上がり）"),
            (
                "band_ratio",
                self.band_ratio,
                "前立ての長さ ÷ 後ろの衿ぐり（丸首は衿ぐりのリブ ÷ 衿ぐり）",
            ),
            ("v_neck", self.v_neck, "V ネックにする（切ると丸首）"),
            (
                "v_depth",
                self.v_depth,
                "V あき止まりの深さ（首の横から下へ）",
            ),
            ("band_buttons", self.band_buttons, "ボタンの数"),
            (
                "cardigan_pocket",
                self.cardigan_pocket,
                "ポケット（パッチポケット、左右）",
            ),
            (
                "cardigan_raglan",
                self.raglan,
                "ラグラン袖にする（切ると、肩に縫い目のあるふつうの袖）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 11] {
        [
            ("hem_rib", &mut self.hem_rib),
            ("hem_ratio", &mut self.hem_ratio),
            ("cuff_rib", &mut self.cuff_rib),
            ("cuff_ratio", &mut self.cuff_ratio),
            ("band_width", &mut self.band_width),
            ("band_ratio", &mut self.band_ratio),
            ("v_neck", &mut self.v_neck),
            ("v_depth", &mut self.v_depth),
            ("band_buttons", &mut self.band_buttons),
            ("cardigan_pocket", &mut self.cardigan_pocket),
            ("cardigan_raglan", &mut self.raglan),
        ]
    }
}

/// カーディガンの既定の採寸値と形（婦人 9 号。仮の決め D-02・D-03）: T シャツよりゆったり（バスト + 10 cm、ヒップ + 6 cm）、
/// 衿ぐりは 1.5 cm 広げ、袖ぐりは 1 cm 下げる。丈（ウエストから下 22 cm）と袖丈（58 cm）はリブを含む。
/// 「前の衿ぐりを下げる量」（1 cm）は丸首のときだけ使う。
pub fn default_measurements() -> TeeMeasurements {
    TeeMeasurements {
        bust_ease: 100.0,
        hip_ease: 60.0,
        below_waist: 220.0,
        neck_drop: 10.0,
        neck_widen: 15.0,
        armhole_drop: 10.0,
        sleeve_length: 580.0,
        cuff_width: 220.0,
        ..TeeMeasurements::default()
    }
}

/// 身頃・袖を作るときの値: 丈と袖丈からリブの幅を引き、裾と袖口の折り代をなくす（縫い代だけ）。
/// V ネックでは「前の衿ぐりを下げる量」を使わない。
fn body_measurements(m: &TeeMeasurements, o: &CardiganOptions) -> TeeMeasurements {
    TeeMeasurements {
        below_waist: m.below_waist - o.hem_rib,
        sleeve_length: m.sleeve_length - o.cuff_rib,
        neck_drop: if o.v_neck >= 0.5 { 0.0 } else { m.neck_drop },
        hem: m.seam_allowance,
        raglan: if o.raglan >= 0.5 { 1.0 } else { 0.0 },
        hood: 0.0,
        ..m.clone()
    }
}

/// ボタンの直径の目安（mm、仮の決め D-11）: 前立ての幅の半分（1 mm 単位、10〜20 mm）。
pub fn button_diameter(band_width: f64) -> f64 {
    (band_width / 2.0).round().clamp(10.0, 20.0)
}

/// 前身頃（右半分）の前の線: 前端の x、前端の上の点（V あき止まり・丸首の衿ぐりの端）、衿ぐりの点（前端 → 首の横）。
struct FrontEdge {
    x0: f64,
    top: P,
    neck: Vec<P>,
    /// 衿ぐり（前端の上 → 首の横。ラグラン袖ではラグラン線の上の点 N まで）の長さ。
    neck_len: f64,
    v: bool,
    /// ラグラン袖（D-21）のときの、身頃の右半分のラグランの線（`tee_build` の前身頃と同じ点）。
    rg: Option<tee::RaglanHalf>,
}

fn front_edge(h: &tee::Half, o: &CardiganOptions) -> FrontEdge {
    let x0 = o.band_width / 2.0;
    let rg = (o.raglan >= 0.5).then(|| tee::raglan_half(h));
    if o.v_neck >= 0.5 {
        let top = (x0, h.snp.1 - o.v_depth);
        // ラグラン袖（D-22）: V の線は、ラグラン線の上の点 N へ（その先の衿ぐりは袖の上）
        let end = rg.as_ref().map_or(h.snp, |r| r.rag[r.rag.len() - 1]);
        let neck = vec![top, end];
        return FrontEdge {
            x0,
            top,
            neck_len: geom::length(&neck),
            neck,
            v: true,
            rg,
        };
    }
    // 丸首: かぶりの前身頃の衿ぐり（右半分。ラグラン袖では身頃に残る分）を、前端の線 x = x0 で切って点を取り直す
    let full = match &rg {
        Some(r) => geom::spline_points(&r.neck_body, geom::PER)[geom::PER..].to_vec(),
        None => geom::spline_points(
            &[
                tee::mir(h.snp),
                tee::mir(h.neck_mid),
                h.center_top,
                h.neck_mid,
                h.snp,
            ],
            geom::PER,
        ),
    };
    let right = &full[2 * geom::PER..];
    let mut pts: Vec<P> = Vec::new();
    for w in right.windows(2) {
        if pts.is_empty() && w[1].0 >= x0 {
            let dx = w[1].0 - w[0].0;
            let t = if dx.abs() < 1e-9 {
                0.0
            } else {
                ((x0 - w[0].0) / dx).clamp(0.0, 1.0)
            };
            pts.push((x0, w[0].1 + t * (w[1].1 - w[0].1)));
        }
        if !pts.is_empty() {
            pts.push(w[1]);
        }
    }
    if pts.len() < 2 {
        pts = vec![(x0, h.center_top.1), right[right.len() - 1]];
    }
    let neck = tee::resample(&pts, 4);
    let neck_len = geom::length(&geom::spline_points(&neck, geom::PER));
    FrontEdge {
        x0,
        top: neck[0],
        neck,
        neck_len,
        v: false,
        rg,
    }
}

/// ポケットの大きさと位置（仮の決め D-13）: 幅、深さ、左下の角（前身頃の座標）。入らないときは None。
/// 幅 = 前端からウエストの脇までの半分（5 mm 単位、14 cm まで）、深さ = 幅 + 1.5 cm（袖ぐりの底の 3 cm 下・前端の上の 1 cm 下まで）。
/// 前端とウエストの脇のまん中に置く。
fn pocket_box(h: &tee::Half, e: &FrontEdge) -> Option<(f64, f64, P)> {
    let panel = h.waist.0 - e.x0;
    let w = ((0.5 * panel / 5.0).round() * 5.0).min(POCKET_MAX);
    let yb = h.hem.1 + POCKET_ABOVE_HEM;
    let d = (w + 15.0)
        .min(h.armpit.1 - 30.0 - yb)
        .min(e.top.1 - 10.0 - yb)
        .floor();
    if w < 50.0 || d < POCKET_MIN_DEPTH {
        return None;
    }
    let xc = 0.5 * (e.x0 + h.waist.0);
    Some((w, d, (xc - w / 2.0, yb)))
}

/// ボタンの位置（前立ての帯の裾の端からの長さ）。`edge` は身頃の前端の長さ。
/// いちばん下は裾のリブのまん中、いちばん上は V あき止まりの 1 cm 下（丸首は衿ぐりのリブのまん中）、その間を等分する。
/// V ネックの前立ては V あき止まりではぐ（D-19）ので、太い前立て（ボタン穴が長い）では、穴の上の端がはぎ目の
/// 1 mm 下までになるように、いちばん上のボタンを下げる（D-20。前立て 3 cm までは 1 cm 下のまま、5 cm で 1.25 cm 下）。
fn button_positions(o: &CardiganOptions, edge: f64) -> Vec<f64> {
    let n = o.band_buttons.round().max(2.0) as usize;
    let low = o.hem_rib / 2.0;
    let top = if o.v_neck >= 0.5 {
        let hole = button_diameter(o.band_width) + HOLE_EXTRA;
        o.hem_rib + edge * BAND_FRONT_RATIO - BUTTON_BELOW_V.max(hole / 2.0 + HOLE_BELOW_SEAM)
    } else {
        o.hem_rib + edge * BAND_FRONT_RATIO + o.band_width / 2.0
    };
    (0..n)
        .map(|i| low + (top - low) * i as f64 / (n - 1) as f64)
        .collect()
}

/// 値を確かめる。
pub fn validate_cardigan(m: &TeeMeasurements, o: &CardiganOptions) -> Result<(), Fail> {
    let ranges: [(&str, f64, f64, f64, &str); 21] = [
        ("bust", m.bust, 500.0, 1500.0, "バストは 50〜150 cm"),
        ("hip", m.hip, 500.0, 1600.0, "ヒップは 50〜160 cm"),
        (
            "back_length",
            m.back_length,
            220.0,
            520.0,
            "背丈は 22〜52 cm",
        ),
        (
            "shoulder_width",
            m.shoulder_width,
            240.0,
            520.0,
            "肩幅は 24〜52 cm",
        ),
        ("neck", m.neck, 250.0, 500.0, "首回りは 25〜50 cm"),
        (
            "bust_ease",
            m.bust_ease,
            20.0,
            300.0,
            "カーディガンのバストのゆとりは 2〜30 cm",
        ),
        (
            "hip_ease",
            m.hip_ease,
            0.0,
            300.0,
            "カーディガンのヒップのゆとりは 0〜30 cm",
        ),
        (
            "seam_allowance",
            m.seam_allowance,
            5.0,
            20.0,
            "縫い代は 0.5〜2 cm",
        ),
        (
            "neck_widen",
            m.neck_widen,
            0.0,
            40.0,
            "衿ぐりを広げる量は 0〜4 cm",
        ),
        (
            "armhole_drop",
            m.armhole_drop,
            0.0,
            60.0,
            "袖ぐりを下げる量は 0〜6 cm",
        ),
        (
            "cuff_width",
            m.cuff_width,
            160.0,
            450.0,
            "袖口の一周は 16〜45 cm",
        ),
        (
            "hem_rib",
            o.hem_rib,
            RIB_RANGE.0,
            RIB_RANGE.1,
            "裾のリブの幅は 3〜10 cm",
        ),
        (
            "cuff_rib",
            o.cuff_rib,
            RIB_RANGE.0,
            RIB_RANGE.1,
            "袖口のリブの幅は 3〜10 cm",
        ),
        (
            "hem_ratio",
            o.hem_ratio,
            0.7,
            1.0,
            "裾のリブの長さの比は 0.7〜1.0",
        ),
        (
            "cuff_ratio",
            o.cuff_ratio,
            0.6,
            1.0,
            "袖口のリブの長さの比は 0.6〜1.0",
        ),
        (
            "band_width",
            o.band_width,
            BAND_RANGE.0,
            BAND_RANGE.1,
            "前立ての幅は 2〜5 cm",
        ),
        (
            "band_ratio",
            o.band_ratio,
            0.7,
            1.0,
            "前立ての後ろの衿ぐりの長さの比は 0.7〜1.0",
        ),
        ("v_neck", o.v_neck, 0.0, 1.0, "V ネックは 0 か 1"),
        (
            "cardigan_pocket",
            o.cardigan_pocket,
            0.0,
            1.0,
            "ポケットは 0 か 1",
        ),
        ("cardigan_raglan", o.raglan, 0.0, 1.0, "ラグラン袖は 0 か 1"),
        (
            "band_buttons",
            o.band_buttons,
            BUTTONS_RANGE.0,
            BUTTONS_RANGE.1,
            "ボタンの数は 2〜10 個",
        ),
    ];
    for (f, v, lo, hi, msg) in ranges {
        if !v.is_finite() || v < lo || v > hi {
            return Err(fail(f, format!("{msg}にしてください")));
        }
    }
    if o.band_buttons.fract() != 0.0 {
        return Err(fail("band_buttons", "ボタンの数は整数にしてください"));
    }
    let v = o.v_neck >= 0.5;
    if !v && (!m.neck_drop.is_finite() || !(0.0..=120.0).contains(&m.neck_drop)) {
        return Err(fail(
            "neck_drop",
            "前の衿ぐりを下げる量は 0〜12 cm にしてください",
        ));
    }
    // 丈と袖丈はリブを含む。身頃・袖のパーツの長さ（リブを引いた分）が T シャツと同じ範囲に入ること
    let (lo, hi) = (o.hem_rib + 100.0, o.hem_rib + 500.0);
    if !m.below_waist.is_finite() || m.below_waist < lo || m.below_waist > hi {
        return Err(fail(
            "below_waist",
            format!(
                "ウエストから裾までの丈（裾のリブ {:.1} cm を含む）は {:.1}〜{:.1} cm にしてください",
                o.hem_rib / 10.0,
                lo / 10.0,
                hi / 10.0
            ),
        ));
    }
    let (lo, hi) = (o.cuff_rib + 120.0, o.cuff_rib + 650.0);
    if !m.sleeve_length.is_finite() || m.sleeve_length < lo || m.sleeve_length > hi {
        return Err(fail(
            "sleeve_length",
            format!(
                "袖丈（袖口のリブ {:.1} cm を含む）は {:.1}〜{:.1} cm にしてください",
                o.cuff_rib / 10.0,
                lo / 10.0,
                hi / 10.0
            ),
        ));
    }
    let b = body_measurements(m, o);
    tee::validate_drop(&b)?;
    tee::validate_shape(&b)?;
    let h = tee::half(&b, true);
    if v {
        // V あき止まり: 首の横から 10 cm 以上下、身頃の裾（リブの縫い目）の 5 cm 以上上
        let hi = h.snp.1 - h.hem.1 - V_ABOVE_HEM;
        if !o.v_depth.is_finite() || o.v_depth < V_DEPTH_MIN || o.v_depth > hi {
            return Err(fail(
                "v_depth",
                format!(
                    "V あき止まりの深さは {:.1}〜{:.1} cm にしてください（首の横から 10 cm 以上、身頃の裾の 5 cm 上まで）",
                    V_DEPTH_MIN / 10.0,
                    (hi.floor() / 10.0).max(V_DEPTH_MIN / 10.0)
                ),
            ));
        }
    }
    let e = front_edge(&h, o);
    // ボタンの間隔
    let pos = button_positions(o, e.top.1 - h.hem.1);
    let n = pos.len();
    let span = pos[n - 1] - pos[0];
    if span / (n - 1) as f64 + 1e-9 < BUTTON_PITCH_MIN {
        let max = (span / BUTTON_PITCH_MIN).floor() + 1.0;
        return Err(fail(
            "band_buttons",
            if max >= BUTTONS_RANGE.0 {
                format!(
                    "ボタンの間隔が 4 cm より狭くなります（ボタンの数は {max:.0} 個以下にしてください）"
                )
            } else {
                "前端が短くてボタンが並びません（丈を長くするか、V あき止まりを浅くしてください）"
                    .to_string()
            },
        ));
    }
    if o.cardigan_pocket >= 0.5 && pocket_box(&h, &e).is_none() {
        return Err(fail(
            "cardigan_pocket",
            "丈が短くてポケットが入りません（丈を長くするか、V あき止まりを浅くするか、ポケットをやめてください）",
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_cardigan(m: &TeeMeasurements, o: &CardiganOptions) -> Vec<Fail> {
    let mut w = Vec::new();
    let b = body_measurements(m, o);
    let h = tee::half(&b, true);
    let e = front_edge(&h, o);
    let pos = button_positions(o, e.top.1 - h.hem.1);
    let pitch = (pos[pos.len() - 1] - pos[0]) / (pos.len() - 1) as f64;
    if pitch > BUTTON_PITCH_WARN {
        w.push(fail(
            "band_buttons",
            format!(
                "ボタンの間隔が {:.1} cm あります。前が開きやすいので、ボタンの数を増やすとよいでしょう（8〜10 cm くらいが目安）",
                pitch / 10.0
            ),
        ));
    }
    if o.band_ratio > 0.95 {
        w.push(fail(
            "band_ratio",
            "後ろの衿ぐりのリブが長めです。伸ばさずに付けると衿ぐりが浮くことがあります（0.85 前後が目安）",
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardiganInfo {
    pub tee: TeeInfo,
    /// 衿ぐり（左の前端の上から後ろを通って右の前端の上まで。前立て・リブを付ける線）。
    pub neckline: f64,
    /// 身頃の前端の長さ（裾のリブの縫い目から V あき止まり・丸首の衿ぐりまで）。
    pub front_edge: f64,
    /// 前立ての帯 1 枚の長さ（V ネックは裾のリブの下から V あき止まりまで、丸首は衿ぐりのリブの上まで）。
    pub band_length: f64,
    /// V ネックの衿ぐりの帯 1 枚の長さ（V あき止まりから後ろ中心まで。丸首は 0。D-19）。
    pub neck_band_length: f64,
    /// 丸首の衿ぐりのリブの長さ（V ネックは 0）。
    pub neck_rib_length: f64,
    /// 身頃の裾（左の前端から右の前端まで。リブを付ける線）。
    pub hem_around: f64,
    /// 裾のリブの長さの合計（後ろ 1 枚 + 前 2 枚）。
    pub hem_rib_length: f64,
    pub cuff_rib_length: f64,
    pub buttons: usize,
    pub button_pitch: f64,
    pub button_diameter: f64,
    /// ポケットの幅と深さ（付けないときは 0）。
    pub pocket_width: f64,
    pub pocket_depth: f64,
    /// ラグラン線（袖下・脇から衿ぐりまで）の長さ: 前身頃、袖の前、後ろ身頃、袖の後ろ（ふつうの袖は 0。D-21）。
    pub raglan_front: f64,
    pub raglan_sleeve_front: f64,
    pub raglan_back: f64,
    pub raglan_sleeve_back: f64,
    /// 裄丈: 後ろ中心 → 首の横 → 肩先 → 袖口（リブを含む）。
    pub yuki: f64,
}

fn bbox(pieces: &[Piece]) -> (f64, f64, f64, f64) {
    pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
        })
}

/// 前身頃（右半分、左右対称に 2 枚）。
fn front_piece(h: &tee::Half, e: &FrontEdge) -> Piece {
    let cf = (e.x0, h.hem.1);
    let outline = |role: Role| -> Vec<Path> {
        let mut v = vec![tee::poly(role, &[cf, e.top], 0.0)];
        v.push(if e.v {
            tee::poly(role, &e.neck, 0.0)
        } else {
            tee::spl(role, &e.neck, 0.0)
        });
        match &e.rg {
            // ラグラン袖（D-21）: 肩線と袖ぐりの代わりに、ラグラン線（N → A）と袖ぐりの下の部分（A → 脇）
            Some(rg) => {
                v.push(tee::spl(role, &tee::revv(&rg.rag), 0.0));
                v.push(tee::spl(role, &tee::revv(&rg.arm_low), 0.0));
            }
            None => {
                v.push(tee::poly(role, &[h.snp, h.sp], 0.0));
                v.push(tee::spl(role, &[h.sp, h.cross, h.under, h.armpit], 0.0));
            }
        }
        match h.hip {
            Some(hp) => {
                v.push(tee::spl(role, &[h.armpit, h.waist, hp], 0.0));
                v.push(tee::poly(role, &[hp, h.hem], 0.0));
            }
            None => v.push(tee::spl(role, &[h.armpit, h.waist, h.hem], 0.0)),
        }
        v.push(tee::poly(role, &[h.hem, cf], 0.0));
        v
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    let gx = 0.5 * (e.x0 + h.waist.0);
    paths.push(tee::poly(
        Role::Grain,
        &[(gx, h.hem.1 + 40.0), (gx, h.armpit.1)],
        0.0,
    ));
    paths.push(tee::poly(
        Role::Notch,
        &[(h.waist.0, 0.0), (h.waist.0 - 5.0, 0.0)],
        0.0,
    ));
    match &e.rg {
        // ラグラン線の中点の合印（前は 1 本。袖の前のラグラン線の合印と合う）
        Some(rg) => {
            let rp = geom::spline_points(&rg.rag, geom::PER);
            let rl = geom::length(&rp);
            paths.extend(tee::notches_on(
                &rp,
                rl / 2.0,
                (0.0, h.armpit.1),
                false,
                0.0,
            ));
        }
        None => {
            let arm = geom::spline_points(&[h.armpit, h.under, h.cross, h.sp], geom::PER);
            let ah = geom::length(&arm);
            paths.extend(tee::notches_on(
                &arm,
                tee::NOTCH_AT * ah,
                (0.0, h.armpit.1),
                false,
                0.0,
            ));
        }
    }
    Piece {
        name: "FrontCardigan".into(),
        paths,
        labels: vec![Label {
            at: tee::ptp((e.x0 + 0.4 * (h.waist.0 - e.x0), h.armpit.1 * 0.45), 0.0),
            text_en: "FRONT".into(),
            text_ja: "前身頃（左右 2 枚、左が前端）".into(),
            height: 8.0,
        }],
        outside: (0.5 * h.waist.0, h.snp.1 + 200.0),
    }
}

/// 前身頃にポケットの付け位置の印を足す（4 つの角。上の角は 3 mm 内側）。
fn pocket_marks(front: &mut Piece, (w, d, (x, y)): (f64, f64, P)) {
    let l = 8.0;
    for (cx, s) in [(x, 1.0), (x + w, -1.0)] {
        let xi = cx + s * 3.0;
        front.paths.push(tee::poly(
            Role::Notch,
            &[(xi, y + d - 3.0), (xi + s * l, y + d - 3.0)],
            0.0,
        ));
        front
            .paths
            .push(tee::poly(Role::Notch, &[(cx, y), (cx, y + l)], 0.0));
    }
}

/// ポケットのパーツ（左右同じ形を 2 枚）。口（上）に折り返し。左下の角が (x0, y0)。
fn pocket_piece(w: f64, d: f64, seam: f64, x0: f64, y0: f64) -> Piece {
    let r = |x: f64, y: f64| (x0 + x, y0 + y);
    let fold = (POCKET_FOLD - seam).max(0.0);
    let rect = |top: f64| [r(0.0, 0.0), r(0.0, top), r(w, top), r(w, 0.0), r(0.0, 0.0)];
    let mut paths = vec![
        tee::poly(Role::Stitch, &rect(d), 0.0),
        tee::poly(Role::AllowanceBase, &rect(d + fold), 0.0),
        tee::poly(
            Role::Grain,
            &[r(w / 2.0, 0.2 * d), r(w / 2.0, 0.8 * d)],
            0.0,
        ),
    ];
    // 口の折り山の印（両脇）
    for (a, b) in [(0.0, 5.0), (w, w - 5.0)] {
        paths.push(tee::poly(Role::Notch, &[r(a, d), r(b, d)], 0.0));
    }
    Piece {
        name: "CardiganPocket".into(),
        paths,
        labels: vec![Label {
            at: tee::ptp(r(w / 2.0 + 10.0, d * 0.5), 0.0),
            text_en: "POCKET".into(),
            text_ja: "ポケット（2 枚、上が口）".into(),
            height: 6.0,
        }],
        outside: (x0 + w / 2.0, y0 - 100.0),
    }
}

/// 前立ての帯（左右同じ形を 2 枚。左の端が裾）。`marks` は裾の端からの合印の位置、`buttons` はボタンの位置。
/// ボタン穴の印は、表に出る半分のまん中（前中心）に、帯の長さの向き（縦穴）で付ける。
#[allow(clippy::too_many_arguments)]
fn band_piece(
    ja: &str,
    len: f64,
    width: f64,
    marks: &[f64],
    buttons: &[f64],
    hole: f64,
    x0: f64,
    y0: f64,
) -> Piece {
    let fr: Vec<f64> = marks.iter().map(|d| d / len).collect();
    let mut p = tee::rib_piece(
        "CardiganBand",
        "FRONT BAND",
        ja,
        len,
        2.0 * width,
        (x0, y0),
        &fr,
    );
    let yc = y0 + width / 2.0;
    for &s in buttons {
        let x = x0 + s;
        p.paths.push(tee::poly(
            Role::Notch,
            &[(x - hole / 2.0, yc), (x + hole / 2.0, yc)],
            0.0,
        ));
        p.paths
            .push(tee::poly(Role::Notch, &[(x, yc - 3.0), (x, yc + 3.0)], 0.0));
    }
    if !buttons.is_empty() {
        // 帯の名前（まん中）と重ならないよう、折り山の向こうの半分に書く
        p.labels.push(Label {
            at: tee::ptp((x0 + len / 2.0, y0 + 1.5 * width + 1.0), 0.0),
            text_en: "BUTTON".into(),
            text_ja: "下の印はボタン穴・ボタン付け位置".into(),
            height: 4.0,
        });
    }
    p
}

/// カーディガンの型紙: 前身頃（左右に分けた半分）、後ろ身頃、袖、（ポケット）、前立て、（V ネックは衿ぐりの帯、丸首は衿ぐりのリブ）、
/// 裾のリブ（後ろ・前）、袖口のリブ。
pub fn cardigan_pieces(
    m: &TeeMeasurements,
    o: &CardiganOptions,
) -> Result<(Vec<Piece>, CardiganInfo), Fail> {
    validate_cardigan(m, o)?;
    let b = body_measurements(m, o);
    let (mut pieces, info) = tee::tee_build(&b).map_err(|(f, r)| {
        // tee.rs の欄の名前をカーディガンの欄の名前に直す
        if f == "raglan" {
            ("cardigan_raglan".to_string(), r)
        } else {
            (f, r)
        }
    })?;
    // T シャツの衿ぐりのリブは使わない
    if pieces.last().is_some_and(|p| p.name == "NeckRib") {
        pieces.pop();
    }
    let seam = m.seam_allowance;
    let hf = tee::half(&b, true);
    let hb = tee::half(&b, false);
    let (_, nb) = tee::half_lengths(&hb);
    let e = front_edge(&hf, o);
    let w = o.band_width;
    let edge = e.top.1 - hf.hem.1;
    // 前のラグラン線（ふつうの袖は肩）から後ろ中心までの衿ぐり: ラグラン袖（D-23）では 袖の前 + 袖の後ろ + 後ろ身頃に残る分。
    // `sleeve_neck` は袖の上の衿ぐり（前、後ろ。ふつうの袖は 0）
    let (sleeve_neck, nb) = match &e.rg {
        Some(rf) => {
            let rb = tee::raglan_half(&hb);
            (
                (
                    tee::spline_len(&rf.neck_sleeve_pts),
                    tee::spline_len(&rb.neck_sleeve_pts),
                ),
                tee::spline_len(&rb.neck_body) / 2.0,
            )
        }
        None => ((0.0, 0.0), nb),
    };
    let (sf, sb) = sleeve_neck;
    let raglan = e.rg.is_some();

    // 前身頃
    pieces[0] = front_piece(&hf, &e);
    let pocket = if o.cardigan_pocket >= 0.5 {
        pocket_box(&hf, &e)
    } else {
        None
    };
    if let Some(pb) = pocket {
        pocket_marks(&mut pieces[0], pb);
    }

    // ポケット・前立て・リブは、すべてのパーツの下へ順に置く
    let left = -hf.hem.0.max(hf.armpit.0);
    let gap = 2.0 * seam + 40.0;
    let mut low = bbox(&pieces).1;
    if let Some((pw, pd, _)) = pocket {
        let y0 = low - gap - (POCKET_FOLD - seam).max(0.0) - pd;
        pieces.push(pocket_piece(pw, pd, seam, left, y0));
        low = y0;
    }
    let buttons = button_positions(o, edge);
    let dia = button_diameter(w);
    let front_len = o.hem_rib + edge * BAND_FRONT_RATIO;
    let (band_length, neck_band_length, neck_rib_length);
    let y0 = low - gap - 2.0 * w;
    if e.v {
        // 裾 → V あき止まり（前立て）、V あき止まり → 肩 → 後ろ中心（衿ぐりの帯）。V あき止まりと後ろ中心ではぐ（D-19）:
        // 後ろ中心まで続く 1 枚は紳士の号で、肩ではいでも紳士 XL・XXL で、二つ折りの 150 cm 幅に入らない
        band_length = front_len.round();
        neck_rib_length = 0.0;
        pieces.push(band_piece(
            "前立て（2 枚、二つ折り。左の端が裾、右の端が V あき止まり）",
            band_length,
            w,
            &[o.hem_rib],
            &buttons,
            dia + HOLE_EXTRA,
            left,
            y0,
        ));
        low = y0;
        let shoulder = e.neck_len * BAND_SLOPE_RATIO;
        neck_band_length = (shoulder + (sf + sb + nb) * o.band_ratio).round();
        // 合印: ふつうの袖は肩。ラグラン袖（D-23）は前のラグラン線・肩のダーツ・後ろのラグラン線
        let marks: Vec<f64> = if raglan {
            [0.0, sf, sf + sb]
                .iter()
                .map(|d| (shoulder + d * o.band_ratio) / neck_band_length)
                .collect()
        } else {
            vec![shoulder / neck_band_length]
        };
        let y0 = low - gap - 2.0 * w;
        pieces.push(tee::rib_piece(
            "CardiganNeckBand",
            "NECK BAND",
            "衿ぐりの帯（2 枚、二つ折り。左の端が V あき止まり、右の端が後ろ中心）",
            neck_band_length,
            2.0 * w,
            (left, y0),
            &marks,
        ));
        low = y0;
    } else {
        // 裾 → 衿ぐり → 衿ぐりのリブの上
        band_length = (front_len + w).round();
        neck_band_length = 0.0;
        pieces.push(band_piece(
            "前立て（2 枚、二つ折り。左の端が裾、右の端が衿ぐりのリブの上）",
            band_length,
            w,
            &[o.hem_rib, front_len],
            &buttons,
            dia + HOLE_EXTRA,
            left,
            y0,
        ));
        low = y0;
        let around = 2.0 * (e.neck_len + sf + sb + nb);
        neck_rib_length = (around * o.band_ratio).round();
        let k = e.neck_len / around;
        // 合印: ふつうの袖は両肩と後ろ中心。ラグラン袖（D-23）は左右の前のラグラン線・肩のダーツ・後ろのラグラン線と後ろ中心
        let marks: Vec<f64> = if raglan {
            let (k2, k3) = ((e.neck_len + sf) / around, (e.neck_len + sf + sb) / around);
            vec![k, k2, k3, 0.5, 1.0 - k3, 1.0 - k2, 1.0 - k]
        } else {
            vec![k, 0.5, 1.0 - k]
        };
        let y0 = low - gap - 2.0 * w;
        pieces.push(tee::rib_piece(
            "CardiganNeckRib",
            "NECK RIB",
            "衿ぐりのリブ（1 枚、二つ折り。両端が前端）",
            neck_rib_length,
            2.0 * w,
            (left, y0),
            &marks,
        ));
        low = y0;
    }
    // 裾のリブは脇ではぐ（後ろ 1 枚・前 2 枚、D-05）: 1 本の帯は二つ折りの 150 cm 幅に入らない
    let hem_around = 2.0 * (hf.hem.0 - e.x0) + 2.0 * hb.hem.0;
    let hem_back = (2.0 * hb.hem.0 * o.hem_ratio).round();
    let hem_front = ((hf.hem.0 - e.x0) * o.hem_ratio).round();
    let hem_rib_length = hem_back + 2.0 * hem_front;
    let rw = 2.0 * o.hem_rib;
    let y0 = low - gap - rw;
    pieces.push(tee::rib_piece(
        "HemRibBack",
        "HEM RIB BACK",
        "裾のリブ・後ろ（1 枚、両端が脇）",
        hem_back,
        rw,
        (left, y0),
        &[0.5],
    ));
    pieces.push(tee::rib_piece(
        "HemRibFront",
        "HEM RIB FRONT",
        "裾のリブ・前（2 枚）",
        hem_front,
        rw,
        (left + hem_back + gap, y0),
        &[],
    ));
    low = y0;
    let cuff_rib_length = (m.cuff_width * o.cuff_ratio).round();
    let cw = 2.0 * o.cuff_rib;
    pieces.push(tee::rib_piece(
        "CuffRib",
        "CUFF RIB",
        "袖口のリブ（2 枚、二つ折りの輪）",
        cuff_rib_length,
        cw,
        (left, low - gap - cw),
        &[0.5],
    ));
    let n = buttons.len();
    // ラグラン線の長さ（合わないときは tee_build が断っている。仮の決め T-19・D-21）
    let rs = tee::raglan_seams(&b, &pieces);
    let (rf, rsf, rb, rsb) = rs.map_or((0.0, 0.0, 0.0, 0.0), |r| {
        (r.front, r.sleeve_front, r.back, r.sleeve_back)
    });
    let shoulder_len = (hb.sp.0 - hb.snp.0).hypot(hb.sp.1 - hb.snp.1);
    Ok((
        pieces,
        CardiganInfo {
            tee: info,
            neckline: 2.0 * (e.neck_len + sf + sb + nb),
            front_edge: edge,
            band_length,
            neck_band_length,
            neck_rib_length,
            hem_around,
            hem_rib_length,
            cuff_rib_length,
            buttons: n,
            button_pitch: (buttons[n - 1] - buttons[0]) / (n - 1) as f64,
            button_diameter: dia,
            pocket_width: pocket.map_or(0.0, |p| p.0),
            pocket_depth: pocket.map_or(0.0, |p| p.1),
            raglan_front: rf,
            raglan_sleeve_front: rsf,
            raglan_back: rb,
            raglan_sleeve_back: rsb,
            yuki: hb.snp.0 + shoulder_len + m.sleeve_length - m.shoulder_drop,
        },
    ))
}

#[cfg(test)]
#[path = "cardigan_tests.rs"]
mod tests;
