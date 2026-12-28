//! 身頃原型（前身頃・後ろ身頃、袖なし）の製図式（独自定義）。
//!
//! 座標は各パーツのウエスト線の高さが y = 0、上が +y、x は中心から脇へ。式は計画
//! `docs/superpowers/plans/2026-12-15-bodice-block.md` の「製図式」のとおり。特定の原型の係数は使わない。

use crate::expr::Expr;
use crate::geom::P;
use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
use crate::sizes::{BUST_SIZES, SIZES};
use crate::skirt::{WAIST_RANGE, check_max_mm, check_range_mm};

/// 身頃原型の採寸値と設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct BodiceMeasurements {
    pub bust: f64,
    pub waist: f64,
    pub back_length: f64,
    pub shoulder_width: f64,
    pub neck: f64,
    pub bust_ease: f64,
    pub waist_ease: f64,
    pub seam_allowance: f64,
    /// V ネックの深さ（前中心で衿ぐりを下げる量、mm。0 で丸首のまま）。欄の一覧には入れない（ブラウザ版だけが入れる）。
    pub neck_v: f64,
    /// 衿ぐりを広げる量（首の横の点を肩線に沿って肩先へ動かす量、mm。0 でそのまま）。欄の一覧には入れない。
    pub neck_wide: f64,
    /// 後ろ V ネックの深さ（後ろ中心で衿ぐりを下げる量、mm。0 でそのまま）。欄の一覧には入れない。
    pub neck_v_back: f64,
    /// スクエアネックの深さ（前中心で衿ぐりを下げ、首の横の真下で角にする量、mm。0 でなし）。欄の一覧には入れない。
    pub neck_square: f64,
    /// ウエストから下へ伸ばす丈（mm。0 でウエスト丈）。欄の一覧には入れない（ブラウザ版だけが入れる）。
    pub below_waist: f64,
    /// 腰囲と、そのゆとり（丈を伸ばしたときの脇の出しに使う）。
    pub hip: f64,
    pub hip_ease: f64,
    /// 裾の折り代（丈を伸ばしたとき）。
    pub top_hem: f64,
    /// ダーツなし（0.5 以上で、前後のウエストのダーツを取らず、ダーツの分をウエストの幅に残す）。欄の一覧には入れない。
    pub dartless: f64,
    /// 肩パッドの厚さ（肩先を上げる量、mm。0 でなし）。欄の一覧には入れない（ブラウザ版のジャケットだけが入れる）。
    pub shoulder_pad: f64,
    /// コートの範囲（0.5 以上で、ウエストから下の丈と腰囲のゆとりの上限をコートの値に広げる。形は変えない）。
    /// 欄の一覧には入れない（ブラウザ版のコートだけが入れる）。
    pub coat: f64,
    /// 裾広がり（仮の決め C-14）: 腰の高さから下で、前後それぞれの脇を裾で外へ出す量（mm。0 でまっすぐ）。
    /// 欄の一覧には入れない（ブラウザ版のコートだけが入れる）。
    pub hem_flare: f64,
    /// 切り替えなしのシャツワンピース（仮の決め B-47）: 0.5 以上で、ウエストから下の丈の上限を
    /// `SHIRT_DRESS_BELOW_MAX` に広げる（形は変えない）。欄の一覧には入れない（ブラウザ版のシャツカラーのアイテムだけが入れる）。
    pub shirt_dress: f64,
}

impl Default for BodiceMeasurements {
    fn default() -> Self {
        BodiceMeasurements {
            bust: 830.0,
            waist: 640.0,
            back_length: 380.0,
            shoulder_width: 380.0,
            neck: 370.0,
            bust_ease: 100.0,
            waist_ease: 30.0,
            seam_allowance: 10.0,
            neck_v: 0.0,
            neck_wide: 0.0,
            neck_v_back: 0.0,
            neck_square: 0.0,
            dartless: 0.0,
            shoulder_pad: 0.0,
            coat: 0.0,
            hem_flare: 0.0,
            shirt_dress: 0.0,
            below_waist: 0.0,
            hip: 910.0,
            hip_ease: 60.0,
            top_hem: 30.0,
        }
    }
}

/// 腰の高さ（ウエストから、仮の決め）。
pub const HIP_DEPTH: f64 = 200.0;
/// 胸囲（体の寸法）の範囲（mm、仮の決め V-14）。号の表は 52〜102 cm。下限は T シャツ・腰囲と同じ 50 cm。
pub const BUST_RANGE: (f64, f64) = (500.0, 2000.0);
/// 胸囲のゆとりの上限（mm、仮の決め V-14）。既定は 10〜22 cm（コートの紳士）。
pub const BUST_EASE_MAX: f64 = 500.0;
/// ウエストから下へ伸ばす丈の範囲（mm）。
pub const BELOW_WAIST_RANGE: (f64, f64) = (50.0, 400.0);
/// コートのウエストから下の丈の上限（mm、仮の決め C-02。ひざ下〜ふくらはぎまで）。
pub const COAT_BELOW_MAX: f64 = 900.0;
/// 切り替えなしのシャツワンピース（仮の決め B-47）のウエストから下の丈の上限（mm。ふくらはぎまで。コートと同じ）。
pub const SHIRT_DRESS_BELOW_MAX: f64 = 900.0;
/// 腰囲のゆとりの上限（mm）と、コートの上限（仮の決め C-02。上着の上に重ねる分）。
pub const HIP_EASE_MAX: f64 = 200.0;
pub const COAT_HIP_EASE_MAX: f64 = 300.0;
/// 裾広がり（仮の決め C-14）の範囲（mm、片方の脇で）と、要る「腰の高さから裾まで」の長さ（mm）。
pub const HEM_FLARE_RANGE: (f64, f64) = (10.0, 100.0);
pub const HEM_FLARE_MIN_DROP: f64 = 250.0;
/// 裾広がりの裾のカーブを折れ線にするときの区切りの数。
pub const HEM_FLARE_STEPS: usize = 12;

/// 裾広がりのある脇の、裾の点と裾のカーブ（仮の決め C-14・C-15）。
///
/// `hip` は腰の高さの脇の点、`drop` は腰の高さから裾まで脇線に沿った長さ、`flare` は裾で外へ出す量、
/// `center` は裾の中心の点（前は前中心、後ろは後ろ中心）、`base` はまっすぐなときの脇の裾の点。
/// 脇線の腰から下の長さは `drop` のまま（前後で同じ・まっすぐなときとも同じ）にして、外へ傾ける
/// （裾の点は √(drop² − flare²) だけ下。まっすぐなときより少し上がる）。
/// 裾は、脇の裾の点で脇線に直角に出て、まっすぐなときの裾の線（`base` → `center`）の、`base` から中心へ
/// `flare` 入った点になだらかにつなぐ（3 次のベジェ曲線。両端の腕の長さは端から端までの 1/4。
/// 後ろの水平な裾でも裾の線より下へはふくらまない）。
/// 戻り値は、脇の裾の点から、裾の線に戻る点までの折れ線（脇 → 中心の向き）。
pub fn flare_hem(hip: P, drop: f64, flare: f64, center: P, base: P) -> Vec<P> {
    let s = (drop * drop - flare * flare).max(0.0).sqrt();
    let side = (hip.0 + flare, hip.1 - s);
    // 脇線に直角な向き（中心の側へ）
    let t = (-s / drop, -flare / drop);
    // まっすぐなときの裾の線（base → center）の向き
    let l = (center.0 - base.0).hypot(center.1 - base.1).max(1e-9);
    let d = ((center.0 - base.0) / l, (center.1 - base.1) / l);
    let end = (base.0 + flare * d.0, base.1 + flare * d.1);
    let k = (end.0 - side.0).hypot(end.1 - side.1) / 4.0;
    let c1 = (side.0 + k * t.0, side.1 + k * t.1);
    let c2 = (end.0 - k * d.0, end.1 - k * d.1);
    (0..=HEM_FLARE_STEPS)
        .map(|i| {
            let u = i as f64 / HEM_FLARE_STEPS as f64;
            let w = 1.0 - u;
            let b = [w * w * w, 3.0 * w * w * u, 3.0 * w * u * u, u * u * u];
            (
                b[0] * side.0 + b[1] * c1.0 + b[2] * c2.0 + b[3] * end.0,
                b[0] * side.1 + b[1] * c1.1 + b[2] * c2.1 + b[3] * end.1,
            )
        })
        .collect()
}

/// 裾広がりで、脇の裾の点がまっすぐなときより上がる量（mm。裾広がりなし・腰丈までなら 0）。
pub fn flare_rise(m: &BodiceMeasurements) -> f64 {
    let drop = m.below_waist - HIP_DEPTH;
    if m.hem_flare > 0.0 && drop > 0.0 {
        drop - (drop * drop - m.hem_flare * m.hem_flare).max(0.0).sqrt()
    } else {
        0.0
    }
}

/// 丈を伸ばしたときの前後それぞれの脇の出し（腰の高さで、ウエストの脇の点から外へ）。
pub fn hip_out(m: &BodiceMeasurements) -> f64 {
    let q = (m.bust + m.bust_ease) / 4.0;
    let wq = (m.waist + m.waist_ease) / 4.0;
    // 前後の脇のウエストの x の和: (2·(Q+5) + wq)/3 + (2·(Q−5) + wq)/3
    let sum = (4.0 * q + 2.0 * wq) / 3.0;
    ((m.hip + m.hip_ease) / 2.0 - sum) / 2.0
}

/// 脇の出しの、ウエストから t 下での量（腰の高さまでは直線、それより下は真下）。
fn hip_out_at(d: f64, t: f64) -> f64 {
    d * t.min(HIP_DEPTH) / HIP_DEPTH
}

/// フィッシュアイダーツの下の先の、ウエストからの深さ。
fn dart_tip_depth(below: f64) -> f64 {
    (0.6 * below).min(120.0)
}

/// 丈を伸ばす値を確かめる（0 なら何もしない）。
pub fn validate_long(m: &BodiceMeasurements) -> Result<(), (String, String)> {
    let l = m.below_waist;
    let coat = m.coat >= 0.5;
    let (below_max, ease_max) = if coat {
        (COAT_BELOW_MAX, COAT_HIP_EASE_MAX)
    } else if m.shirt_dress >= 0.5 {
        // シャツワンピース（B-47）: 丈だけ広げる（腰囲のゆとりの上限はそのまま）
        (SHIRT_DRESS_BELOW_MAX, HIP_EASE_MAX)
    } else {
        (BELOW_WAIST_RANGE.1, HIP_EASE_MAX)
    };
    if !l.is_finite() || !(l == 0.0 || (BELOW_WAIST_RANGE.0..=below_max).contains(&l)) {
        return Err(err(
            "below_waist",
            format!(
                "ウエストから下の丈は 0（ウエスト丈）か {:.0}〜{:.0} cm にしてください",
                BELOW_WAIST_RANGE.0 / 10.0,
                below_max / 10.0
            ),
        ));
    }
    if l == 0.0 {
        return Ok(());
    }
    if !m.hip.is_finite() || !(500.0..=1500.0).contains(&m.hip) {
        return Err(err("hip", "腰囲は 50〜150 cm にしてください"));
    }
    if !m.hip_ease.is_finite() || !(0.0..=ease_max).contains(&m.hip_ease) {
        return Err(err(
            "hip_ease",
            format!("腰囲のゆとりは 0〜{:.0} cm にしてください", ease_max / 10.0),
        ));
    }
    if !m.top_hem.is_finite() || m.top_hem < m.seam_allowance || m.top_hem > 60.0 {
        return Err(err(
            "top_hem",
            format!(
                "裾の折り代は 縫い代（{:.1} cm）〜6 cm にしてください",
                m.seam_allowance / 10.0
            ),
        ));
    }
    if m.top_hem >= l {
        return Err(err(
            "top_hem",
            "裾の折り代はウエストから下の丈より短くしてください",
        ));
    }
    // 裾広がり（C-14）: コートだけ。腰の高さから裾までが十分長いこと
    let f = m.hem_flare;
    if f != 0.0 {
        if !coat {
            return Err(err("hem_flare", "裾広がりはコートだけに付けられます"));
        }
        if !f.is_finite() || !(HEM_FLARE_RANGE.0..=HEM_FLARE_RANGE.1).contains(&f) {
            return Err(err(
                "hem_flare",
                format!(
                    "裾広がりは 0（まっすぐ）か {:.0}〜{:.0} cm にしてください",
                    HEM_FLARE_RANGE.0 / 10.0,
                    HEM_FLARE_RANGE.1 / 10.0
                ),
            ));
        }
        if l < HIP_DEPTH + HEM_FLARE_MIN_DROP {
            return Err(err(
                "hem_flare",
                format!(
                    "裾広がりは、ウエストから下の丈が {:.0} cm 以上のときに付けられます（0 にするか、丈を長くしてください）",
                    (HIP_DEPTH + HEM_FLARE_MIN_DROP) / 10.0
                ),
            ));
        }
    }
    // 脇が内へ入りすぎてダーツの下の先の高さで外側の足に 1 cm より近づくと、ダーツが脇にかかる
    let v = Vars::new(m);
    let t = dart_tip_depth(l);
    for front in [true, false] {
        let width = piece_width(&v, front).value;
        let excess = width - v.wq.value;
        let sx = width - excess / 3.0;
        let dc = if front { v.q.value * 0.45 } else { width * 0.5 };
        let outer = dc + excess / 3.0;
        if sx + hip_out_at(v.below_d, t) < outer + 10.0 {
            return Err(err(
                "hip",
                "腰囲が小さすぎて、脇がダーツにかかります。腰囲かゆとりを大きくしてください",
            ));
        }
    }
    Ok(())
}

impl BodiceMeasurements {
    /// 項目名、値、日本語名。順はパラメータの順。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 8] {
        [
            ("bust", self.bust, "胸囲"),
            ("waist", self.waist, "ウエスト"),
            ("back_length", self.back_length, "背丈"),
            ("shoulder_width", self.shoulder_width, "肩幅"),
            ("neck", self.neck, "首回り"),
            ("bust_ease", self.bust_ease, "胸囲のゆとり"),
            ("waist_ease", self.waist_ease, "ウエストのゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }

    /// 値の置き場所（プラグインが入力やデザインから読むとき用）。
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 8] {
        [
            ("bust", &mut self.bust),
            ("waist", &mut self.waist),
            ("back_length", &mut self.back_length),
            ("shoulder_width", &mut self.shoulder_width),
            ("neck", &mut self.neck),
            ("bust_ease", &mut self.bust_ease),
            ("waist_ease", &mut self.waist_ease),
            ("seam_allowance", &mut self.seam_allowance),
        ]
    }

    fn q(&self) -> f64 {
        (self.bust + self.bust_ease) / 4.0
    }
    fn neck_width(&self) -> f64 {
        self.neck / (2.0 * std::f64::consts::PI) + 10.0
    }
    fn chest_y(&self) -> f64 {
        self.back_length - self.bust / 4.0
    }
    fn waist_q(&self) -> f64 {
        (self.waist + self.waist_ease) / 4.0
    }
}

/// 肩線の傾き（後ろ、前）。前は後ろより急にする。
const BACK_SLOPE: f64 = 0.36;
const FRONT_SLOPE: f64 = 0.45;
/// 前の肩線を後ろより短くする量（後ろの肩をいせる分）。
const SHOULDER_EASE: f64 = 3.0;

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない採寸値を、項目名と理由で返す。
/// V ネックの深さの上限: 下げた前中心が胸の線より 3 cm 上に残る量（mm）。
/// 後ろ V ネックの深さの上限: 下げた後ろ中心（衿ぐりを広げた分も下がる）が胸の線より 3 cm 上に残る量（mm）。
pub fn neck_v_back_max(m: &BodiceMeasurements) -> f64 {
    let v = Vars::new(m);
    v.bl.value + m.neck_wide * shoulder_dir(false).1 - v.yc.value - 30.0
}

pub fn neck_v_max(m: &BodiceMeasurements) -> f64 {
    let v = Vars::new(m);
    v.bl.value - v.d.value - v.yc.value - 30.0
}

/// 衿ぐりを広げる量の上限（mm）: 肩線が前後とも 6 cm 以上残り、6 cm まで。
pub fn neck_wide_max(m: &BodiceMeasurements) -> f64 {
    let v = Vars::new(m);
    let len = |front: bool| {
        let (snp, sp) = shoulder_base(&v, front);
        (sp.0.value - snp.0.value).hypot(sp.1.value - snp.1.value)
    };
    (len(true).min(len(false)) - 60.0).min(60.0)
}

pub fn validate_bodice(m: &BodiceMeasurements) -> Result<(), (String, String)> {
    validate_pad(m)?;
    let nw = m.neck_wide;
    if !nw.is_finite() || (nw != 0.0 && !(10.0..=neck_wide_max(m)).contains(&nw)) {
        return Err(err(
            "neck_wide",
            format!(
                "衿ぐりを広げる量は 0 か 1〜{:.1} cm にしてください（肩線が 6 cm 以上残るまで）",
                neck_wide_max(m) / 10.0
            ),
        ));
    }
    let nv = m.neck_v;
    if !nv.is_finite() || (nv != 0.0 && !(30.0..=neck_v_max(m)).contains(&nv)) {
        return Err(err(
            "neck_v",
            format!(
                "V ネックの深さは 0（丸首）か 3〜{:.1} cm にしてください（前中心が胸の線より 3 cm 上に残るまで）",
                neck_v_max(m) / 10.0
            ),
        ));
    }
    let ns = m.neck_square;
    if !ns.is_finite() || (ns != 0.0 && !(20.0..=neck_v_max(m)).contains(&ns)) {
        return Err(err(
            "neck_square",
            format!(
                "スクエアネックの深さは 0 か 2〜{:.1} cm にしてください（前中心が胸の線より 3 cm 上に残るまで）",
                neck_v_max(m) / 10.0
            ),
        ));
    }
    if ns != 0.0 && nv != 0.0 {
        return Err(err(
            "neck_square",
            "スクエアネックと V ネックは同時に使えません（どちらかを 0 にしてください）",
        ));
    }
    let nb = m.neck_v_back;
    if !nb.is_finite() || (nb != 0.0 && !(30.0..=neck_v_back_max(m)).contains(&nb)) {
        return Err(err(
            "neck_v_back",
            format!(
                "後ろ V ネックの深さは 0 か 3〜{:.1} cm にしてください（後ろ中心が胸の線より 3 cm 上に残るまで）",
                neck_v_back_max(m) / 10.0
            ),
        ));
    }
    for (name, v, ja) in m.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
        if v <= 0.0 {
            return Err(err(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    // 体の寸法とゆとりの範囲（V-14）。号の表・既定はどれも中
    check_range_mm("bust", m.bust, "胸囲", BUST_RANGE)?;
    check_range_mm("waist", m.waist, "ウエスト", WAIST_RANGE)?;
    check_max_mm("bust_ease", m.bust_ease, "胸囲のゆとり", BUST_EASE_MAX)?;
    if m.back_length > 800.0 {
        return Err(err("back_length", "背丈は 800 mm 以下にしてください"));
    }
    if !(250.0..=600.0).contains(&m.neck) {
        return Err(err("neck", "首回りは 250〜600 mm にしてください"));
    }
    if m.seam_allowance > 30.0 {
        return Err(err("seam_allowance", "縫い代は 30 mm 以下にしてください"));
    }
    let bw = m.q() - 5.0;
    if bw - m.waist_q() < 6.0 {
        return Err(err(
            "waist",
            "ウエスト（ゆとり込み）は胸囲（ゆとり込み）より 24 mm 以上小さくしてください",
        ));
    }
    if m.chest_y() < 120.0 {
        return Err(err(
            "back_length",
            format!(
                "背丈は {} mm 以上にしてください（胸囲 / 4 + 120 mm）",
                Expr::mm(m.bust / 4.0 + 120.0).text
            ),
        ));
    }
    let half = m.shoulder_width / 2.0;
    if half < m.neck_width() + 40.0 {
        return Err(err(
            "shoulder_width",
            "肩幅が首回りに対して狭すぎます（肩線が 40 mm 未満になります）",
        ));
    }
    if half + 25.0 > bw {
        return Err(err(
            "shoulder_width",
            "肩幅が胸囲に対して広すぎます（袖ぐりの幅が足りません）",
        ));
    }
    Ok(())
}

/// 製図はできるが一般的な範囲を外れる値。
pub fn warnings_bodice(m: &BodiceMeasurements) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // 下限は子どもの表（胸囲 52 cm から）も入るように 7 号の 0.6 倍
    let (lo, hi) = (0.6 * BUST_SIZES[0].1, 1.5 * BUST_SIZES[2].1);
    if m.bust < lo || m.bust > hi {
        out.push(err(
            "bust",
            format!(
                "胸囲が一般的な範囲（{}〜{} mm）を外れています",
                Expr::mm(lo).text,
                Expr::mm(hi).text
            ),
        ));
    }
    if !(240.0..=520.0).contains(&m.back_length) {
        out.push(err(
            "back_length",
            "背丈が一般的な範囲（240〜520 mm）を外れています",
        ));
    }
    let ef = m.q() + 5.0 - m.waist_q();
    if m.dartless < 0.5 && 2.0 * ef / 3.0 > 80.0 {
        out.push(err(
            "waist",
            format!(
                "前のダーツの幅が {} mm と大きくなります",
                Expr::mm((2.0 * ef / 3.0 * 10.0).round() / 10.0).text
            ),
        ));
    }
    out
}

/// SolidCraft に足すパラメータ。先頭にサイズ表（号ごとのウエストと胸囲）、続いて採寸値。
/// `size` が表にある号なら `waist` と `bust` はその号のパラメータを参照する。
pub fn bodice_params(m: &BodiceMeasurements, size_name: Option<&str>) -> Vec<ParamDef> {
    let mut out = Vec::new();
    for ((n, w, _), (_, b)) in SIZES.iter().zip(BUST_SIZES) {
        out.push(ParamDef {
            name: format!("size{n}_waist"),
            value_mm: *w,
            expression: None,
            comment: format!("{n} 号のウエスト"),
        });
        out.push(ParamDef {
            name: format!("size{n}_bust"),
            value_mm: b,
            expression: None,
            comment: format!("{n} 号の胸囲"),
        });
    }
    let sized = size_name.filter(|s| SIZES.iter().any(|(n, _, _)| n == s));
    for (name, v, ja) in m.fields() {
        let expression = match (name, sized) {
            ("waist" | "bust", Some(s)) => Some(format!("size{s}_{name}")),
            _ => None,
        };
        out.push(ParamDef {
            name: name.to_string(),
            value_mm: v,
            expression,
            comment: ja.to_string(),
        });
    }
    out
}

fn pt(x: Expr, y: Expr) -> Pt {
    Pt { x, y }
}

fn polyline(role: Role, pts: Vec<Pt>) -> Path {
    Path {
        role,
        curve: Curve::Polyline { pts, closed: false },
    }
}

fn spline(role: Role, pts: Vec<Pt>) -> Path {
    Path {
        role,
        curve: Curve::Spline { pts },
    }
}

/// 製図に使う式。
struct Vars {
    bl: Expr,
    q: Expr,
    yc: Expr,
    n: Expr,
    r: Expr,
    d: Expr,
    half_sw: Expr,
    wq: Expr,
    drop: Expr,
    /// 脇を上げる量（袖なし用。0 で原型のまま）
    raise: f64,
    /// 肩を狭める量（袖なし用。0 で原型のまま）
    narrow: f64,
    /// 前あきの持ち出し（0 で前あきなし）と、ボタンの数
    ext: f64,
    buttons: usize,
    /// 1 個目のボタンの衿ぐりの前中心からの距離（0 で自動）
    first_button: f64,
    /// V ネックの深さ（0 で丸首）
    neck_v: f64,
    /// 衿ぐりを広げる量（0 でそのまま）
    neck_wide: f64,
    /// 後ろ V ネックの深さ（0 でそのまま）
    neck_v_back: f64,
    /// スクエアネックの深さ（0 でなし）
    neck_square: f64,
    /// ウエストから下の丈（0 でウエスト丈）、腰の高さでの脇の出し、裾の折り代 − 縫い代
    below: f64,
    below_d: f64,
    hem_extra: f64,
    /// 肩パッドの厚さ（0 でなし）
    pad: f64,
    /// ダーツなし
    dartless: bool,
    /// コート（最後のボタンを腰の高さで止める）
    coat: bool,
    /// 裾広がり（0 でまっすぐ）
    flare: f64,
}

impl Vars {
    fn new(m: &BodiceMeasurements) -> Vars {
        let p = |n: &str, v: f64| Expr::param(n, v);
        let bust = p("bust", m.bust);
        let n = p("neck", m.neck).scale(1.0 / (2.0 * std::f64::consts::PI)) + Expr::mm(10.0);
        Vars {
            bl: p("back_length", m.back_length),
            q: (bust.clone() + p("bust_ease", m.bust_ease)).scale(0.25),
            yc: p("back_length", m.back_length) - bust.clone().scale(0.25),
            r: n.clone().scale(0.28),
            d: n.clone().scale(1.15),
            n,
            half_sw: p("shoulder_width", m.shoulder_width).scale(0.5),
            wq: (p("waist", m.waist) + p("waist_ease", m.waist_ease)).scale(0.25),
            drop: bust.scale(1.0 / 40.0),
            raise: 0.0,
            narrow: 0.0,
            ext: 0.0,
            buttons: 0,
            first_button: 0.0,
            neck_v: m.neck_v,
            neck_wide: m.neck_wide,
            neck_v_back: m.neck_v_back,
            neck_square: m.neck_square,
            below: m.below_waist,
            below_d: hip_out(m),
            hem_extra: m.top_hem - m.seam_allowance,
            dartless: m.dartless >= 0.5,
            coat: m.coat >= 0.5,
            flare: m.hem_flare,
            pad: m.shoulder_pad,
        }
    }
}

/// 身頃の幅（前は Q + 5、後ろは Q − 5）。
fn piece_width(v: &Vars, front: bool) -> Expr {
    if front {
        v.q.clone() + Expr::mm(5.0)
    } else {
        v.q.clone() - Expr::mm(5.0)
    }
}

/// 首の横の点と肩先（パーツの座標、x のずらしなし）。衿ぐりを広げるときは、首の横の点を肩線に沿って肩先へ寄せる
/// （肩先は元の首の横の点から決めたまま。前後とも同じ長さだけ肩線が短くなる）。
fn shoulder(v: &Vars, front: bool) -> ((Expr, Expr), (Expr, Expr)) {
    let (snp, sp) = shoulder_base(v, front);
    if v.neck_wide == 0.0 {
        return (snp, sp);
    }
    let (ux, uy) = shoulder_dir(front);
    let snp = (
        snp.0 + Expr::mm(v.neck_wide * ux),
        snp.1 + Expr::mm(v.neck_wide * uy),
    );
    (snp, sp)
}

/// 肩線の向き（首の横 → 肩先の単位ベクトル。y は上向きなので下がる）。
fn shoulder_dir(front: bool) -> (f64, f64) {
    let s = if front { FRONT_SLOPE } else { BACK_SLOPE };
    let c = 1.0 / (1.0 + s * s).sqrt();
    (c, -s * c)
}

/// 肩パッドの厚さの範囲（mm、仮の決め J-13）。0 はなし。
pub const SHOULDER_PAD_MAX: f64 = 20.0;

/// 肩パッドの厚さを確かめる。
pub fn validate_pad(m: &BodiceMeasurements) -> Result<(), (String, String)> {
    let t = m.shoulder_pad;
    if !t.is_finite() || !(0.0..=SHOULDER_PAD_MAX).contains(&t) {
        return Err(err(
            "shoulder_pad",
            format!(
                "肩パッドの厚さは 0（なし）〜{:.0} cm にしてください",
                SHOULDER_PAD_MAX / 10.0
            ),
        ));
    }
    Ok(())
}

/// 首の横の点と肩先。肩パッドの分（仮の決め J-13）: 肩先だけを厚さの分まっすぐ上げる（首の横の点はそのまま、
/// 肩線は首の横の点から上げた肩先へまっすぐ）。前後とも同じ量。
fn shoulder_base(v: &Vars, front: bool) -> ((Expr, Expr), (Expr, Expr)) {
    let (snp, sp) = shoulder_flat(v, front);
    if v.pad == 0.0 {
        return (snp, sp);
    }
    (snp, (sp.0, sp.1 + Expr::mm(v.pad)))
}

fn shoulder_flat(v: &Vars, front: bool) -> ((Expr, Expr), (Expr, Expr)) {
    if front {
        let snp = (
            v.n.clone() - Expr::mm(4.0),
            v.bl.clone() + v.r.clone() - Expr::mm(4.0),
        );
        let back_len =
            (v.half_sw.clone() - v.n.clone()).scale((1.0 + BACK_SLOPE * BACK_SLOPE).sqrt());
        let span = (back_len - Expr::mm(SHOULDER_EASE))
            .scale(1.0 / (1.0 + FRONT_SLOPE * FRONT_SLOPE).sqrt());
        let span = span - Expr::mm(v.narrow / (1.0 + FRONT_SLOPE * FRONT_SLOPE).sqrt());
        let sp = (
            snp.0.clone() + span.clone(),
            snp.1.clone() - span.scale(FRONT_SLOPE),
        );
        (snp, sp)
    } else {
        let snp = (v.n.clone(), v.bl.clone() + v.r.clone());
        let run = v.half_sw.clone() - Expr::mm(v.narrow / (1.0 + BACK_SLOPE * BACK_SLOPE).sqrt());
        let sp = (
            run.clone(),
            snp.1.clone() - (run - v.n.clone()).scale(BACK_SLOPE),
        );
        (snp, sp)
    }
}

/// 袖ぐりの通過点: 肩先 → 背幅（胸幅）の点 → 脇の手前 → 脇の上（パーツの座標、x のずらしなし）。
fn armhole(v: &Vars, front: bool) -> [(Expr, Expr); 4] {
    let (_, sp) = shoulder(v, front);
    let width = piece_width(v, front);
    let cross_x = v.half_sw.clone() - Expr::mm(if front { 30.0 } else { 15.0 });
    // 肩を狭めたときは背幅（胸幅）の点を半分だけ内へ。高さは（狭めた）肩先と脇の中ほど
    let cross = (
        if v.narrow == 0.0 {
            cross_x.clone()
        } else {
            cross_x.clone() - Expr::mm(v.narrow / 2.0)
        },
        v.yc.clone() + (sp.1.clone() - v.yc.clone()).scale(0.5),
    );
    let under = (
        width.clone() - (width.clone() - cross_x).scale(0.3),
        v.yc.clone() + Expr::mm(12.0),
    );
    if v.raise == 0.0 {
        return [sp, cross, under, (width, v.yc.clone())];
    }
    // 脇の点を脇線の延長上で高さ raise だけ動かし、脇の手前の点も同じだけ平行に動かす
    let excess = width.clone() - v.wq.clone();
    let dx = (excess.scale(1.0 / 3.0) / v.yc.clone()).scale(v.raise);
    let dy = Expr::mm(v.raise);
    let mv = |p: (Expr, Expr)| (p.0 + dx.clone(), p.1 + dy.clone());
    [sp, cross, mv(under), mv((width, v.yc.clone()))]
}

/// 衿ぐりの通過点: 中心 → 通過点 → 首の横（パーツの座標、x のずらしなし）。通過点は中心で水平、首の横で
/// 立ち上がる 1/4 楕円に近い位置。
fn neckline(v: &Vars, front: bool) -> [(Expr, Expr); 3] {
    let (snp, _) = shoulder(v, front);
    let center_top = if front {
        v.bl.clone() - v.d.clone()
    } else if v.neck_wide != 0.0 {
        // 後ろは首の横の点が下がった分だけ後ろ中心も下げる（後ろの衿ぐりの深さを保つ）
        v.bl.clone() + Expr::mm(v.neck_wide * shoulder_dir(false).1)
    } else {
        v.bl.clone()
    };
    if front && v.neck_square != 0.0 {
        // スクエアネック: 前中心を下げ、首の横の点の真下で角にして、首の横の点へまっすぐ上がる（3 点の折れ線）
        let low = center_top - Expr::mm(v.neck_square);
        return [(Expr::mm(0.0), low.clone()), (snp.0.clone(), low), snp];
    }
    let depth = if front { v.neck_v } else { v.neck_v_back };
    if depth != 0.0 {
        // V ネック: 前中心を下げ、首の横までまっすぐ（通過点を直線の上に置くと 3 点のスプラインは直線になる）
        let center_top = center_top - Expr::mm(depth);
        let neck_pass = (
            snp.0.clone().scale(0.7),
            center_top.clone() + (snp.1.clone() - center_top.clone()).scale(0.7),
        );
        return [(Expr::mm(0.0), center_top), neck_pass, snp];
    }
    let neck_pass = (
        snp.0.clone().scale(0.7),
        center_top.clone() + (snp.1.clone() - center_top.clone()).scale(0.3),
    );
    [(Expr::mm(0.0), center_top), neck_pass, snp]
}

/// 衿ぐりの 3 つの通過点の式（衿の製図用）。`front` で前身頃、そうでなければ後ろ身頃。
pub fn neck_points(m: &BodiceMeasurements, front: bool) -> [(Expr, Expr); 3] {
    neckline(&Vars::new(m), front)
}

/// 袖ぐりの 4 つの通過点の式（袖の製図用）。`front` で前身頃、そうでなければ後ろ身頃。
pub fn armhole_points(m: &BodiceMeasurements, front: bool) -> [(Expr, Expr); 4] {
    armhole(&Vars::new(m), front)
}

/// 1 枚の身頃。`front` で前、そうでなければ後ろ。`dx` は x のずらし。
fn piece(v: &Vars, front: bool, dx: &Expr) -> Piece {
    let zero = || Expr::mm(0.0);
    let x = |e: Expr| {
        if dx.text == "0" { e } else { dx.clone() + e }
    };
    let at = |ex: Expr, ey: Expr| pt(x(ex), ey);
    let width = piece_width(v, front);
    let excess = width.clone() - v.wq.clone();
    let side_waist_x = width.clone() - excess.clone().scale(1.0 / 3.0);
    let half_dart = excess.clone().scale(1.0 / 3.0);
    let (snp, sp) = shoulder(v, front);
    let center_bottom = if front {
        zero() - v.drop.clone()
    } else {
        zero()
    };
    // 丈を伸ばすとき: 前中心（後ろ中心）の下端は裾まで。縫い代の線は裾だけ（裾の折り代 − 縫い代）さらに下げる
    let long = v.below > 0.0;
    let waist_center = center_bottom.clone();
    let center_bottom = if long {
        center_bottom - Expr::mm(v.below)
    } else {
        center_bottom
    };
    let low = |role: Role| {
        if long && role == Role::AllowanceBase {
            v.below + v.hem_extra
        } else {
            v.below
        }
    };
    let bottom_of = |role: Role| {
        if long && role == Role::AllowanceBase {
            center_bottom.clone() - Expr::mm(v.hem_extra)
        } else {
            center_bottom.clone()
        }
    };
    let [(_, center_top), neck_pass, _] = neckline(v, front);
    let [_, cross, under, side_top] = armhole(v, front);
    // ダーツ
    let (dart_c, apex_y) = if front {
        (v.q.clone().scale(0.45), v.yc.clone() - Expr::mm(30.0))
    } else {
        (width.clone().scale(0.5), v.yc.clone() - Expr::mm(20.0))
    };
    let inner_x = dart_c.clone() - half_dart.clone();
    let mouth_y = if front {
        // 前中心 (0, −drop) とウエストの脇 (xs, 0) を結ぶ直線上
        zero() - v.drop.clone() * (Expr::mm(1.0) - inner_x.clone() / side_waist_x.clone())
    } else {
        zero()
    };
    let inner = (inner_x, mouth_y.clone());
    let outer = (dart_c.clone() + half_dart, mouth_y);

    // 前あき: 前中心の外に持ち出し（前端）
    let opening = front && v.ext > 0.0;
    let edge_x = || zero() - Expr::mm(v.ext);
    let outline = |role: Role| {
        let center_bottom = bottom_of(role);
        // 脇の裾の点（丈を伸ばすとき）: 腰の高さまでは外へ出し、それより下は真下
        let lo = low(role);
        let side_hem = (
            side_waist_x.clone() + Expr::mm(hip_out_at(v.below_d, lo)),
            Expr::mm(-lo),
        );
        // 裾広がり（C-14・C-15）: 腰から下の脇を外へ傾け、裾は脇で直角に出るカーブ。
        // 縫い代の元線は、同じ脇線を折り代の分だけ先へ伸ばした形（折り上げると脇線に重なる）
        let flare_pts = (long && v.flare > 0.0 && lo > HIP_DEPTH).then(|| {
            flare_hem(
                (side_waist_x.value + v.below_d, -HIP_DEPTH),
                lo - HIP_DEPTH,
                v.flare,
                (0.0, center_bottom.value),
                (side_hem.0.value, side_hem.1.value),
            )
        });
        let fl = |q: &P| at(Expr::mm(q.0), Expr::mm(q.1));
        let side_hem = match &flare_pts {
            Some(f) => (Expr::mm(f[0].0), Expr::mm(f[0].1)),
            None => side_hem,
        };
        let mut waist = if let Some(f) = &flare_pts {
            f.iter().map(fl).collect()
        } else if long {
            vec![at(side_hem.0.clone(), side_hem.1.clone())]
        } else {
            vec![at(side_waist_x.clone(), zero())]
        };
        if front && !long && !v.dartless {
            waist.push(at(outer.0.clone(), outer.1.clone()));
            waist.push(at(inner.0.clone(), inner.1.clone()));
        }
        waist.push(at(zero(), center_bottom.clone()));
        let cf_line = if opening {
            waist.push(at(edge_x(), center_bottom.clone()));
            vec![
                at(edge_x(), center_bottom.clone()),
                at(edge_x(), center_top.clone()),
                at(zero(), center_top.clone()),
            ]
        } else {
            vec![
                at(zero(), center_bottom.clone()),
                at(zero(), center_top.clone()),
            ]
        };
        let mut side = vec![
            at(side_top.0.clone(), side_top.1.clone()),
            at(side_waist_x.clone(), zero()),
        ];
        if long {
            if lo > HIP_DEPTH {
                side.push(at(
                    side_waist_x.clone() + Expr::mm(v.below_d),
                    Expr::mm(-HIP_DEPTH),
                ));
            }
            side.push(at(side_hem.0.clone(), side_hem.1.clone()));
        }
        vec![
            polyline(role, cf_line),
            {
                let neck = vec![
                    at(zero(), center_top.clone()),
                    at(neck_pass.0.clone(), neck_pass.1.clone()),
                    at(snp.0.clone(), snp.1.clone()),
                ];
                // スクエアネックは角があるので折れ線
                if front && v.neck_square != 0.0 {
                    polyline(role, neck)
                } else {
                    spline(role, neck)
                }
            },
            polyline(
                role,
                vec![
                    at(snp.0.clone(), snp.1.clone()),
                    at(sp.0.clone(), sp.1.clone()),
                ],
            ),
            spline(
                role,
                vec![
                    at(sp.0.clone(), sp.1.clone()),
                    at(cross.0.clone(), cross.1.clone()),
                    at(under.0.clone(), under.1.clone()),
                    at(side_top.0.clone(), side_top.1.clone()),
                ],
            ),
            polyline(role, side),
            polyline(role, waist),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    let mut dart = vec![
        at(outer.0.clone(), outer.1.clone()),
        at(dart_c.clone(), apex_y),
        at(inner.0.clone(), inner.1.clone()),
    ];
    if long {
        // フィッシュアイダーツ: ウエストの口から下の先へ閉じる
        dart.push(at(
            dart_c,
            outer.1.clone() - Expr::mm(dart_tip_depth(v.below)),
        ));
        dart.push(at(outer.0.clone(), outer.1.clone()));
    }
    if !v.dartless {
        paths.push(polyline(Role::Dart, dart));
    }
    let gx = v.q.clone().scale(0.2);
    paths.push(polyline(
        Role::Grain,
        vec![
            at(
                gx.clone(),
                if long {
                    Expr::mm(30.0 - v.below)
                } else {
                    Expr::mm(30.0)
                },
            ),
            at(gx, v.yc.clone() - Expr::mm(30.0)),
        ],
    ));
    // 合印: 脇線の中点から内へ 5
    let mid = (
        width.clone() - excess.scale(1.0 / 6.0),
        v.yc.clone().scale(0.5),
    );
    paths.push(polyline(
        Role::Notch,
        vec![
            at(mid.0.clone(), mid.1.clone()),
            at(mid.0 - Expr::mm(5.0), mid.1),
        ],
    ));
    if opening {
        // 前中心の印（衿ぐりとウエスト）
        paths.push(polyline(
            Role::Notch,
            vec![
                at(zero(), center_top.clone()),
                at(zero(), center_top.clone() - Expr::mm(5.0)),
            ],
        ));
        paths.push(polyline(
            Role::Notch,
            vec![
                at(zero(), center_bottom.clone()),
                at(zero(), center_bottom.clone() + Expr::mm(5.0)),
            ],
        ));
        // ボタン位置（ボタン穴の線）: 前中心から前端側へ 2 mm の所から内へ 12 mm
        let (first, last) = button_span(v);
        let n = v.buttons.max(2);
        for i in 0..n {
            let y = first + (last - first) * i as f64 / (n - 1) as f64;
            paths.push(polyline(
                Role::Notch,
                vec![
                    at(Expr::mm(-2.0), Expr::mm(y)),
                    at(Expr::mm(10.0), Expr::mm(y)),
                ],
            ));
        }
    }
    if long {
        // ウエストの位置の合印（脇と、前端または後ろ中心）
        paths.push(polyline(
            Role::Notch,
            vec![
                at(side_waist_x.clone(), zero()),
                at(side_waist_x.clone() - Expr::mm(5.0), zero()),
            ],
        ));
        let x0 = if opening { -v.ext } else { 0.0 };
        paths.push(polyline(
            Role::Notch,
            vec![
                at(Expr::mm(x0), waist_center.clone()),
                at(Expr::mm(x0 + 5.0), waist_center.clone()),
            ],
        ));
    }
    let (en, ja, name) = if front {
        ("FRONT BODICE", "前身頃", "FrontBodice")
    } else {
        ("BACK BODICE", "後ろ身頃", "BackBodice")
    };
    Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: at(v.q.clone().scale(0.4), v.yc.clone() + Expr::mm(45.0)),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 8.0,
        }],
        outside: (dx.value - 100.0, -100.0),
    }
}

/// 身頃原型の型紙: 前身頃、後ろ身頃の順。後ろは前の右に `Fw + 100` ずらす。
pub fn bodice_block(m: &BodiceMeasurements) -> Result<Vec<Piece>, (String, String)> {
    bodice_block_raised(m, 0.0)
}

/// 脇を上げる量の範囲（mm、マイナスで下げる）。
pub const ARMHOLE_RAISE_MAX: f64 = 30.0;

/// 袖なし用に脇を `raise` mm 上げた（マイナスで下げた）身頃原型。袖ぐりの「脇の手前」の点は背幅（胸幅）の点より
/// 10 mm 以上下に残す。
pub fn validate_raise(m: &BodiceMeasurements, raise: f64) -> Result<(), (String, String)> {
    validate_sleeveless(m, raise, 0.0)
}

/// 肩を狭める量の上限（mm）。
pub const SHOULDER_NARROW_MAX: f64 = 30.0;

/// 袖なしの調整（脇を上げる量、肩を狭める量）を確かめる。
pub fn validate_sleeveless(
    m: &BodiceMeasurements,
    raise: f64,
    narrow: f64,
) -> Result<(), (String, String)> {
    if !narrow.is_finite() || !(0.0..=SHOULDER_NARROW_MAX).contains(&narrow) {
        return Err(err(
            "shoulder_narrow",
            format!("0〜{:.0} cm にしてください", SHOULDER_NARROW_MAX / 10.0),
        ));
    }
    if narrow > 0.0 {
        for front in [true, false] {
            let mut v = Vars::new(m);
            v.narrow = narrow;
            let (snp, sp) = shoulder(&v, front);
            let len = (sp.0.value - snp.0.value).hypot(sp.1.value - snp.1.value);
            if len < 60.0 {
                return Err(err(
                    "shoulder_narrow",
                    "狭めた後の肩線が 6 cm より短くなります",
                ));
            }
            let [sp, cross, _, _] = armhole(&v, front);
            if sp.0.value <= cross.0.value {
                return Err(err(
                    "shoulder_narrow",
                    "肩先が背幅（胸幅）の点より内側になります",
                ));
            }
        }
    }
    if !raise.is_finite() || raise.abs() > ARMHOLE_RAISE_MAX {
        return Err(err(
            "armhole_raise",
            format!(
                "−{0:.0}〜{0:.0} cm にしてください",
                ARMHOLE_RAISE_MAX / 10.0
            ),
        ));
    }
    for front in [true, false] {
        let mut v = Vars::new(m);
        v.raise = raise;
        v.narrow = narrow;
        let [_, cross, under, _] = armhole(&v, front);
        if under.1.value > cross.1.value - 10.0 {
            return Err(err(
                "armhole_raise",
                "脇を上げすぎて、袖ぐりの脇の点が背幅（胸幅）の高さに近すぎます",
            ));
        }
    }
    Ok(())
}

pub fn bodice_block_raised(
    m: &BodiceMeasurements,
    raise: f64,
) -> Result<Vec<Piece>, (String, String)> {
    bodice_block_sleeveless(m, raise, 0.0)
}

/// 袖なし用の身頃原型: 脇を `raise` mm 上げ、肩先を肩線に沿って `narrow` mm 首の側へ入れる。
pub fn bodice_block_sleeveless(
    m: &BodiceMeasurements,
    raise: f64,
    narrow: f64,
) -> Result<Vec<Piece>, (String, String)> {
    bodice_block_opening(m, raise, narrow, 0.0, 0, 0.0)
}

/// 前あきの持ち出しの範囲（mm）。0 は前あきなし。
pub const EXT_RANGE: (f64, f64) = (10.0, 30.0);
/// ボタンの数の範囲。
pub const BUTTONS_RANGE: (usize, usize) = (2, 8);

/// 1 個目と最後のボタンの高さ（前身頃の座標）。1 個目は衿ぐりの前中心から max(15, 持ち出し) 下、最後はウエストの
/// 前中心から 80 上。コート（仮の決め C-06）は、最後を腰の高さ（ウエストから 20 cm 下）より下げない（裾は歩けるように開く）。
fn button_span(v: &Vars) -> (f64, f64) {
    let center_top = v.bl.value - v.d.value - v.neck_v - v.neck_square;
    let center_bottom = -v.drop.value - v.below;
    if v.coat {
        let first = if v.first_button > 0.0 {
            v.first_button
        } else {
            v.ext.max(15.0)
        };
        return (center_top - first, (center_bottom + 80.0).max(-HIP_DEPTH));
    }
    let first = if v.first_button > 0.0 {
        v.first_button
    } else {
        v.ext.max(15.0)
    };
    (center_top - first, center_bottom + 80.0)
}

/// 前あきの値を確かめる。
pub fn validate_opening(
    m: &BodiceMeasurements,
    ext: f64,
    buttons: usize,
    first_button: f64,
) -> Result<(), (String, String)> {
    validate_opening_upto(m, ext, buttons, first_button, EXT_RANGE.1)
}

/// `validate_opening` の、持ち出しの上限を `ext_max` にした形（ダブルの前合わせの広い持ち出し用、J-55）。
/// `ext_max` が `EXT_RANGE.1` 以下のときは `validate_opening` と同じ。
fn validate_opening_upto(
    m: &BodiceMeasurements,
    ext: f64,
    buttons: usize,
    first_button: f64,
    ext_max: f64,
) -> Result<(), (String, String)> {
    let wide = ext_max > EXT_RANGE.1 && ext > EXT_RANGE.1 && ext <= ext_max;
    if !ext.is_finite() || !(ext == 0.0 || wide || (EXT_RANGE.0..=EXT_RANGE.1).contains(&ext)) {
        return Err(err(
            "front_extension",
            format!(
                "持ち出しは 0（前あきなし）か {:.0}〜{:.0} cm にしてください",
                EXT_RANGE.0 / 10.0,
                EXT_RANGE.1 / 10.0
            ),
        ));
    }
    if ext > 0.0 {
        if !(BUTTONS_RANGE.0..=BUTTONS_RANGE.1).contains(&buttons) {
            return Err(err(
                "buttons",
                format!(
                    "ボタンの数は {}〜{} 個にしてください",
                    BUTTONS_RANGE.0, BUTTONS_RANGE.1
                ),
            ));
        }
        let mut v = Vars::new(m);
        v.ext = ext;
        v.first_button = first_button;
        let (first, last) = button_span(&v);
        let pitch = (first - last) / (buttons - 1) as f64;
        if pitch < 40.0 {
            return Err(err(
                "buttons",
                "ボタンの間が 4 cm より狭くなります。ボタンの数を減らしてください",
            ));
        }
    }
    Ok(())
}

/// 前あきつきの身頃原型（袖なしの調整も）。`ext` は持ち出し（0 で前あきなし）、`buttons` はボタンの数、
/// `first_button` は 1 個目のボタンの衿ぐりの前中心からの距離（0 で自動。台衿にボタンがあるシャツでは下げる）。
pub fn bodice_block_opening(
    m: &BodiceMeasurements,
    raise: f64,
    narrow: f64,
    ext: f64,
    buttons: usize,
    first_button: f64,
) -> Result<Vec<Piece>, (String, String)> {
    bodice_block_opening_upto(m, raise, narrow, ext, buttons, first_button, EXT_RANGE.1)
}

/// `bodice_block_opening` の、持ち出しを `ext_max` まで広くできる形（ダブルの前合わせ用、J-55）。
/// 持ち出しが `EXT_RANGE` の中なら `bodice_block_opening` と同じ型紙になる。
pub fn bodice_block_opening_upto(
    m: &BodiceMeasurements,
    raise: f64,
    narrow: f64,
    ext: f64,
    buttons: usize,
    first_button: f64,
    ext_max: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_bodice(m)?;
    validate_sleeveless(m, raise, narrow)?;
    validate_opening_upto(m, ext, buttons, first_button, ext_max)?;
    let mut v = Vars::new(m);
    v.raise = raise;
    v.narrow = narrow;
    v.ext = ext;
    v.buttons = buttons;
    v.first_button = first_button;
    let front = piece(&v, true, &Expr::mm(0.0));
    let mut dx = v.q.clone() + Expr::mm(5.0) + Expr::mm(100.0);
    if m.below_waist > 0.0 {
        // 丈を伸ばして脇が外へ出る分、後ろ身頃を右へずらす
        validate_long(m)?;
        dx = dx + Expr::mm(2.0 * v.below_d.max(0.0));
    }
    let back = piece(&v, false, &dx);
    Ok(vec![front, back])
}

#[cfg(test)]
#[path = "bodice_tests.rs"]
mod tests;
