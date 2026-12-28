//! トレーナー（ニットのラグラン袖のスウェットシャツ、仮の決め Q-01〜Q-14）。
//!
//! 新しい製図式は作らず、T シャツ・カットソー（tee.rs）の身頃・ラグラン袖・衿ぐりのリブを使う。違うのは:
//! - 裾と袖口は折り代ではなくリブ（二つ折りの帯。パーカー H-04・H-05・H-20 と同じ作り）。丈と袖丈の欄はリブを含む
//!   仕上がりなので、身頃と袖はリブの幅だけ短く作る
//! - ラグラン袖が既定（1 枚袖に肩のダーツ、T-10・T-11 の形）。切ると、ふつうの袖（セットインスリーブ）のトレーナー
//! - ラグラン線の長さ（袖下から衿ぐりまで）を、身頃と袖で測って `SweatInfo` に出す（テストと画面の表示用）
//!
//! 座標は tee.rs と同じ（mm、ウエストが y = 0、上が +y、身頃は中心が x = 0）。

use crate::geom;
use crate::model::{Path, Piece, Role};
use crate::tee::{self, TeeInfo, TeeMeasurements};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 裾のリブの幅（仕上がり、mm。仮の決め Q-04）。
pub const HEM_RIB: f64 = 60.0;
/// 袖口のリブの幅（仕上がり、mm。仮の決め Q-04）。
pub const CUFF_RIB: f64 = 60.0;
/// 裾のリブの長さ ÷ 身頃の裾の一周（仮の決め Q-04）。
pub const HEM_RATIO: f64 = 0.85;
/// 袖口のリブの長さ ÷ 袖口の一周（仮の決め Q-04）。
pub const CUFF_RATIO: f64 = 0.8;
/// 裾と袖口のリブの幅の範囲（仕上がり、mm。Q-04）。
pub const RIB_RANGE: (f64, f64) = (30.0, 100.0);
/// 衿ぐりのリブの幅の既定（仕上がり、mm。仮の決め Q-05）。
pub const NECK_RIB: f64 = 25.0;
/// 衿ぐりのリブの長さ ÷ 衿ぐりの一周の既定（仮の決め Q-05）。
pub const NECK_RATIO: f64 = 0.8;
/// ラグラン線の長さ（袖下から衿ぐりまで）の、身頃と袖の差の上限（mm。これを超えたら作らない。仮の決め Q-07）。
pub const RAGLAN_TOLERANCE: f64 = 1.0;

/// トレーナーだけの設定（mm、ratio は比、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct SweatOptions {
    pub hem_rib: f64,
    pub cuff_rib: f64,
    pub hem_ratio: f64,
    pub cuff_ratio: f64,
    /// ラグラン袖（0/1。切るとふつうの袖）。
    pub raglan: f64,
}

impl Default for SweatOptions {
    fn default() -> Self {
        SweatOptions {
            hem_rib: HEM_RIB,
            cuff_rib: CUFF_RIB,
            hem_ratio: HEM_RATIO,
            cuff_ratio: CUFF_RATIO,
            raglan: 1.0,
        }
    }
}

impl SweatOptions {
    /// 欄: 名前、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 5] {
        [
            ("hem_rib", self.hem_rib, "裾のリブの幅（仕上がり）"),
            (
                "hem_ratio",
                self.hem_ratio,
                "裾のリブの長さ ÷ 身頃の裾の一周",
            ),
            ("cuff_rib", self.cuff_rib, "袖口のリブの幅（仕上がり）"),
            (
                "cuff_ratio",
                self.cuff_ratio,
                "袖口のリブの長さ ÷ 袖口の一周",
            ),
            (
                "sweat_raglan",
                self.raglan,
                "ラグラン袖にする（切ると、肩に縫い目のあるふつうの袖）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 5] {
        [
            ("hem_rib", &mut self.hem_rib),
            ("hem_ratio", &mut self.hem_ratio),
            ("cuff_rib", &mut self.cuff_rib),
            ("cuff_ratio", &mut self.cuff_ratio),
            ("sweat_raglan", &mut self.raglan),
        ]
    }
}

/// トレーナーの既定の採寸値と形（婦人 9 号。仮の決め Q-02・Q-03・Q-05）: バスト + 14 cm、ヒップ + 8 cm、
/// 前の衿ぐりは 1.5 cm 下げて 1 cm 広げ、袖ぐりは 2 cm 下げる。丈（ウエストから下 24 cm）と袖丈（58 cm）はリブを含む。
pub fn default_measurements() -> TeeMeasurements {
    TeeMeasurements {
        bust_ease: 140.0,
        hip_ease: 80.0,
        below_waist: 240.0,
        neck_drop: 15.0,
        neck_widen: 10.0,
        armhole_drop: 20.0,
        sleeve_length: 580.0,
        cuff_width: 240.0,
        rib_width: NECK_RIB,
        rib_ratio: NECK_RATIO,
        ..TeeMeasurements::default()
    }
}

/// 身頃・袖を作るときの値: 丈と袖丈からリブの幅を引き、裾と袖口の折り代をなくす（縫い代だけ）。フードは付けない。
fn body_measurements(m: &TeeMeasurements, o: &SweatOptions) -> TeeMeasurements {
    TeeMeasurements {
        below_waist: m.below_waist - o.hem_rib,
        sleeve_length: m.sleeve_length - o.cuff_rib,
        hem: m.seam_allowance,
        raglan: if o.raglan >= 0.5 { 1.0 } else { 0.0 },
        hood: 0.0,
        ..m.clone()
    }
}

/// 値を確かめる。
pub fn validate_sweat(m: &TeeMeasurements, o: &SweatOptions) -> Result<(), Fail> {
    let ranges: [(&str, f64, f64, f64, &str); 19] = [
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
            40.0,
            300.0,
            "トレーナーのバストのゆとりは 4〜30 cm",
        ),
        (
            "hip_ease",
            m.hip_ease,
            0.0,
            300.0,
            "トレーナーのヒップのゆとりは 0〜30 cm",
        ),
        (
            "seam_allowance",
            m.seam_allowance,
            5.0,
            20.0,
            "縫い代は 0.5〜2 cm",
        ),
        (
            "neck_drop",
            m.neck_drop,
            0.0,
            120.0,
            "前の衿ぐりを下げる量は 0〜12 cm",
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
            "rib_width",
            m.rib_width,
            10.0,
            40.0,
            "衿ぐりのリブの幅は 1〜4 cm",
        ),
        (
            "rib_ratio",
            m.rib_ratio,
            0.7,
            1.0,
            "衿ぐりのリブの長さの比は 0.7〜1.0",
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
        ("sweat_raglan", o.raglan, 0.0, 1.0, "ラグラン袖は 0 か 1"),
    ];
    for (f, v, lo, hi, msg) in ranges {
        if !v.is_finite() || v < lo || v > hi {
            return Err(fail(f, format!("{msg}にしてください")));
        }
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
    tee::validate_shape(&b)
}

/// 作れるが気を付けたい値。
pub fn warnings_sweat(m: &TeeMeasurements, o: &SweatOptions) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.rib_ratio > 0.9 {
        w.push(fail(
            "rib_ratio",
            "衿ぐりのリブが長めです。伸びの少ないリブでは衿ぐりが浮くことがあります（0.8 前後が目安）",
        ));
    }
    // かぶって着る: 衿ぐり一周が伸びて頭が通るか（T シャツと同じ目安）
    let b = body_measurements(m, o);
    let (_, nf) = tee::half_lengths(&tee::half(&b, true));
    let (_, nb) = tee::half_lengths(&tee::half(&b, false));
    let head = 400.0 + 0.43 * m.neck;
    if 2.0 * (nf + nb) * 1.3 < head {
        w.push(fail(
            "neck",
            "衿ぐりが小さめで頭が通りにくいかもしれません（衿ぐりを広げるか下げてください）",
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SweatInfo {
    pub tee: TeeInfo,
    /// 衿ぐりの一周と、衿ぐりのリブの長さ。
    pub neckline: f64,
    pub neck_rib_length: f64,
    /// 身頃の裾の一周（リブを付ける線）と、裾のリブの長さの合計（前 + 後ろ）。
    pub hem_around: f64,
    pub hem_rib_length: f64,
    pub cuff_rib_length: f64,
    /// ラグラン線（袖下・脇から衿ぐりまで）の長さ: 前身頃、袖の前、後ろ身頃、袖の後ろ（ふつうの袖は 0）。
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

/// パーツの仕上がり線（描いた順）。
fn stitches(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

/// ラグランの身頃の、脇から衿ぐりまでの縫い線の長さ（袖ぐりの下の部分 + ラグラン線）。
/// 仕上がり線の並び（tee.rs `body_outline_raglan`）: …、衿ぐり、ラグラン線、袖ぐりの下、脇（腰があれば 2 本）、裾。
fn body_raglan_len(p: &Piece, has_hip: bool) -> f64 {
    let s = stitches(p);
    let tail = if has_hip { 3 } else { 2 };
    let n = s.len();
    len_of(s[n - tail - 1]) + len_of(s[n - tail - 2])
}

/// ラグラン袖の、袖下から衿ぐりまでの縫い線の長さ（後ろ、前）。
/// 仕上がり線の並び（tee.rs `tee_build`・`sleeve_raglan`）: 後ろの袖下、後ろの下の部分、後ろのラグラン線、衿ぐり、
/// 肩のダーツ 2 本、衿ぐり、前のラグラン線、前の下の部分、前の袖下、袖口。
fn sleeve_raglan_len(p: &Piece) -> (f64, f64) {
    let s = stitches(p);
    (len_of(s[1]) + len_of(s[2]), len_of(s[8]) + len_of(s[7]))
}

/// トレーナーの型紙: 前身頃、後ろ身頃、袖、衿ぐりのリブ、裾のリブ（前・後ろ）、袖口のリブ。
pub fn sweat_pieces(
    m: &TeeMeasurements,
    o: &SweatOptions,
) -> Result<(Vec<Piece>, SweatInfo), Fail> {
    validate_sweat(m, o)?;
    let b = body_measurements(m, o);
    let (mut pieces, info) = tee::tee_build_fit(&b, true).map_err(|(f, r)| {
        // tee.rs の欄の名前をトレーナーの欄の名前に直す
        if f == "raglan" {
            ("sweat_raglan".to_string(), r)
        } else {
            (f, r)
        }
    })?;
    let seam = m.seam_allowance;
    let hf = tee::half(&b, true);
    let hb = tee::half(&b, false);
    let raglan = b.raglan >= 0.5;

    let (mut rf, mut rsf, mut rb, mut rsb) = (0.0, 0.0, 0.0, 0.0);
    if raglan {
        rf = body_raglan_len(&pieces[0], hf.hip.is_some());
        rb = body_raglan_len(&pieces[1], hb.hip.is_some());
        (rsb, rsf) = sleeve_raglan_len(&pieces[2]);
        if (rf - rsf).abs() > RAGLAN_TOLERANCE || (rb - rsb).abs() > RAGLAN_TOLERANCE {
            return Err(fail(
                "sweat_raglan",
                format!(
                    "ラグラン線の長さが身頃と袖で合いません（前 {:.1}・{:.1} cm、後ろ {:.1}・{:.1} cm）。袖ぐりを下げる量かゆとりを見直してください",
                    rf / 10.0,
                    rsf / 10.0,
                    rb / 10.0,
                    rsb / 10.0
                ),
            ));
        }
    }

    // 裾と袖口のリブは、すべてのパーツの下へ順に置く。裾のリブは脇ではぐ前・後ろ同じ形の 2 枚（パーカー H-20 と同じ）
    let left = -hf.hem.0.max(hf.armpit.0);
    let mut low = bbox(&pieces).1;
    let hem_around = 4.0 * hf.hem.0;
    let hem_half = (2.0 * hf.hem.0 * o.hem_ratio).round();
    let rw = 2.0 * o.hem_rib;
    let gap = 2.0 * seam + 40.0;
    let y0 = low - gap - rw;
    pieces.push(tee::rib_piece(
        "HemRib",
        "HEM RIB",
        "裾のリブ（2 枚、前と後ろ。両端が脇）",
        hem_half,
        rw,
        (left, y0),
        &[0.5],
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
    let shoulder = (hb.sp.0 - hb.snp.0).hypot(hb.sp.1 - hb.snp.1);
    Ok((
        pieces,
        SweatInfo {
            tee: info,
            neckline: info.neckline,
            neck_rib_length: info.rib_length,
            hem_around,
            hem_rib_length: 2.0 * hem_half,
            cuff_rib_length,
            raglan_front: rf,
            raglan_sleeve_front: rsf,
            raglan_back: rb,
            raglan_sleeve_back: rsb,
            yuki: hb.snp.0 + shoulder + m.sleeve_length - m.shoulder_drop,
        },
    ))
}

#[cfg(test)]
#[path = "sweat_tests.rs"]
mod tests;
