//! パーカー（ニットのフードつきプルオーバー・前あきファスナー、仮の決め H-01〜H-24）。
//!
//! 新しい製図式は作らず、T シャツ・カットソー（tee.rs）の身頃・袖・フードを使う。違うのは:
//! - 裾と袖口は折り代ではなくリブ（二つ折りの帯）。丈と袖丈の欄はリブを含む仕上がりなので、身頃と袖はリブの幅だけ短く作る
//! - フードは衿ぐりの長さに合わせる。2 枚はぎ（T-12 と同じ形）か、まん中にまちを入れる 3 枚はぎ
//! - 前のポケット（カンガルーポケット）は下の辺を裾のリブの縫い目に縫い込む
//! - 前あきのファスナー: 前身頃を前中心で左右に分ける（ポケットも左右 2 枚）
//! - フードのひも: 大人だけの選択（子どもの大きさでは付けない。JIS L 4129 の考え方）
//! - ラグラン袖（選択、H-21〜H-24）: T シャツの長さを合わせたラグラン（T-19）の身頃・袖をそのまま使う。前あきの前身頃は
//!   ラグランの前身頃の右半分。フードの付け線は、身頃と袖の上の衿ぐりを合わせた長さ
//!
//! 座標は tee.rs と同じ（mm、ウエストが y = 0、上が +y、身頃は中心が x = 0）。

use crate::geom::{self, P};
use crate::model::{Label, Path, Piece, Role};
use crate::tee::{self, TeeInfo, TeeMeasurements};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 裾のリブの幅（仕上がり、mm。仮の決め H-04）。
pub const HEM_RIB: f64 = 60.0;
/// 袖口のリブの幅（仕上がり、mm。仮の決め H-04）。
pub const CUFF_RIB: f64 = 60.0;
/// 裾のリブの長さ ÷ 身頃の裾の一周（仮の決め H-05）。
pub const HEM_RATIO: f64 = 0.85;
/// 袖口のリブの長さ ÷ 袖口の一周（仮の決め H-05）。
pub const CUFF_RATIO: f64 = 0.8;
/// リブの幅の範囲（仕上がり、mm。H-04）。
pub const RIB_RANGE: (f64, f64) = (30.0, 100.0);
/// フードのまち（3 枚はぎ）の幅の範囲（mm。0 は 2 枚はぎ、仮の決め H-07）。
pub const GUSSET_RANGE: (f64, f64) = (60.0, 100.0);
/// フードのひもの穴（ハトメ）の高さ: 付け線から上へ（mm、仮の決め H-12）。
pub const EYELET_UP: f64 = 30.0;
/// フードのひもの、穴から出る片側の長さ（mm、仮の決め H-12）。
pub const CORD_TAIL: f64 = 250.0;
/// フードのひもを通すときの前端の折り代の下限: 縫い代 + これ（mm、H-12）。
pub const CORD_FOLD_MIN: f64 = 15.0;
/// 子どもの大きさとみなす胸囲と背丈（mm、これより小さいとフードのひもを付けない。仮の決め H-13）。
/// 子どもの表は胸囲 74 cm・背丈 35 cm まで、婦人 5 号は 77 cm・38 cm。
pub const CHILD_BUST: f64 = 760.0;
pub const CHILD_BACK: f64 = 360.0;

/// パーカーだけの設定（mm、ratio は比、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct HoodieOptions {
    pub hem_rib: f64,
    pub cuff_rib: f64,
    pub hem_ratio: f64,
    pub cuff_ratio: f64,
    /// 前あきのファスナー（0/1）。
    pub front_zip: f64,
    /// フードのまちの幅（0 で 2 枚はぎ）。
    pub hood_gusset: f64,
    /// 前のポケット（0/1）。
    pub kangaroo: f64,
    /// フードのひも（0/1、大人だけ）。
    pub hood_cord: f64,
    /// ラグラン袖（0/1。仮の決め H-21）。
    pub raglan: f64,
}

impl Default for HoodieOptions {
    fn default() -> Self {
        HoodieOptions {
            hem_rib: HEM_RIB,
            cuff_rib: CUFF_RIB,
            hem_ratio: HEM_RATIO,
            cuff_ratio: CUFF_RATIO,
            front_zip: 0.0,
            hood_gusset: 0.0,
            kangaroo: 1.0,
            hood_cord: 0.0,
            raglan: 0.0,
        }
    }
}

impl HoodieOptions {
    /// 欄: 名前、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 9] {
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
                "hood_gusset",
                self.hood_gusset,
                "フードのまちの幅（0 で 2 枚はぎ、入れると 3 枚はぎ）",
            ),
            (
                "front_zip",
                self.front_zip,
                "前あきのファスナー（前身頃を左右に分ける）",
            ),
            (
                "kangaroo",
                self.kangaroo,
                "前のポケット（カンガルーポケット）",
            ),
            (
                "hood_cord",
                self.hood_cord,
                "フードにひもを通す（大人だけ。ハトメの印を付ける）",
            ),
            (
                "hoodie_raglan",
                self.raglan,
                "ラグラン袖にする（切ると、肩に縫い目のあるふつうの袖）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 9] {
        [
            ("hem_rib", &mut self.hem_rib),
            ("hem_ratio", &mut self.hem_ratio),
            ("cuff_rib", &mut self.cuff_rib),
            ("cuff_ratio", &mut self.cuff_ratio),
            ("hood_gusset", &mut self.hood_gusset),
            ("front_zip", &mut self.front_zip),
            ("kangaroo", &mut self.kangaroo),
            ("hood_cord", &mut self.hood_cord),
            ("hoodie_raglan", &mut self.raglan),
        ]
    }
}

/// パーカーの既定の採寸値と形（婦人 9 号。仮の決め H-02・H-03）: T シャツよりゆったり（バスト + 16 cm、ヒップ + 10 cm）、
/// 衿ぐりは 2 cm 下げて 1 cm 広げ、袖ぐりは 2 cm 下げる。丈（ウエストから下 25 cm）と袖丈（60 cm）はリブを含む。
pub fn default_measurements() -> TeeMeasurements {
    TeeMeasurements {
        bust_ease: 160.0,
        hip_ease: 100.0,
        below_waist: 250.0,
        neck_drop: 20.0,
        neck_widen: 10.0,
        armhole_drop: 20.0,
        sleeve_length: 600.0,
        cuff_width: 240.0,
        hood: 1.0,
        hood_width: 250.0,
        ..TeeMeasurements::default()
    }
}

/// 子どもの大きさか（フードのひもを付けない、H-13）。
pub fn child_sized(m: &TeeMeasurements) -> bool {
    m.bust < CHILD_BUST || m.back_length < CHILD_BACK
}

/// 身頃・袖を作るときの値: 丈と袖丈からリブの幅を引き、裾と袖口の折り代をなくす（縫い代だけ）。
fn body_measurements(m: &TeeMeasurements, o: &HoodieOptions) -> TeeMeasurements {
    TeeMeasurements {
        below_waist: m.below_waist - o.hem_rib,
        sleeve_length: m.sleeve_length - o.cuff_rib,
        hem: m.seam_allowance,
        raglan: if o.raglan >= 0.5 { 1.0 } else { 0.0 },
        hood: 1.0,
        ..m.clone()
    }
}

/// 値を確かめる。
pub fn validate_hoodie(m: &TeeMeasurements, o: &HoodieOptions) -> Result<(), Fail> {
    let ranges: [(&str, f64, f64, f64, &str); 22] = [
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
            "パーカーのバストのゆとりは 4〜30 cm",
        ),
        (
            "hip_ease",
            m.hip_ease,
            0.0,
            300.0,
            "パーカーのヒップのゆとりは 0〜30 cm",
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
            "hem",
            m.hem,
            m.seam_allowance,
            50.0,
            "フードの前端の折り代は縫い代〜5 cm",
        ),
        (
            "hood_height",
            m.hood_height,
            280.0,
            420.0,
            "フードの高さは 28〜42 cm",
        ),
        (
            "hood_width",
            m.hood_width,
            200.0,
            300.0,
            "フードの奥行きは 20〜30 cm",
        ),
        (
            "front_zip",
            o.front_zip,
            0.0,
            1.0,
            "前あきのファスナーは 0 か 1",
        ),
        ("hood_cord", o.hood_cord, 0.0, 1.0, "フードのひもは 0 か 1"),
        ("hoodie_raglan", o.raglan, 0.0, 1.0, "ラグラン袖は 0 か 1"),
    ];
    for (f, v, lo, hi, msg) in ranges {
        if !v.is_finite() || v < lo || v > hi {
            return Err(fail(f, format!("{msg}にしてください")));
        }
    }
    if !o.kangaroo.is_finite() || !(0.0..=1.0).contains(&o.kangaroo) {
        return Err(fail("kangaroo", "前のポケットは 0 か 1 にしてください"));
    }
    let g = o.hood_gusset;
    if !g.is_finite() || (g != 0.0 && !(GUSSET_RANGE.0..=GUSSET_RANGE.1).contains(&g)) {
        return Err(fail(
            "hood_gusset",
            "フードのまちの幅は 6〜10 cm（0 で 2 枚はぎ）にしてください",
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
    tee::validate_drop(&body_measurements(m, o))?;
    if o.hood_cord >= 0.5 && !child_sized(m) && m.hem - m.seam_allowance < CORD_FOLD_MIN {
        return Err(fail(
            "hem",
            format!(
                "フードにひもを通すときは、フードの前端の折り代を {:.1} cm 以上にしてください",
                (m.seam_allowance + CORD_FOLD_MIN) / 10.0
            ),
        ));
    }
    tee::validate_shape(&body_measurements(m, o))
}

/// 作れるが気を付けたい値。
pub fn warnings_hoodie(m: &TeeMeasurements, o: &HoodieOptions) -> Vec<Fail> {
    let mut w = Vec::new();
    if o.hood_cord >= 0.5 && child_sized(m) {
        w.push(fail(
            "hood_cord",
            "子どもの大きさ（バスト 76 cm 未満か背丈 36 cm 未満）なので、フードのひもは付けません（子ども服の首まわりのひもは引っかかるおそれがあります。JIS L 4129 の考え方）",
        ));
    }
    if o.front_zip < 0.5 {
        // かぶって着るとき: 衿ぐり一周が伸びて頭が通るか（T シャツと同じ目安）
        let b = body_measurements(m, o);
        let (_, nf) = tee::half_lengths(&tee::half(&b, true));
        let (_, nb) = tee::half_lengths(&tee::half(&b, false));
        let head = 400.0 + 0.43 * m.neck;
        if 2.0 * (nf + nb) * 1.3 < head {
            w.push(fail(
                "neck",
                "衿ぐりが小さめで頭が通りにくいかもしれません（衿ぐりを広げるか下げる、または前あきのファスナーにしてください）",
            ));
        }
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoodieInfo {
    pub tee: TeeInfo,
    /// 衿ぐりの一周（前あきのときは左右の前中心まで）。
    pub neckline: f64,
    /// フードの付け線の合計（左右の脇 + まち）。
    pub hood_base: f64,
    /// フードの脇とまちを縫う線の長さ（2 枚はぎは 0）。
    pub gusset_length: f64,
    /// 身頃の裾の一周（リブを付ける線）。
    pub hem_around: f64,
    pub hem_rib_length: f64,
    pub cuff_rib_length: f64,
    /// 前あきのファスナーの長さ（裾のリブの下から衿ぐりまで。なければ 0）。
    pub zip_length: f64,
    /// フードのひもの長さ（付けないときは 0）。
    pub cord_length: f64,
    /// ラグラン線（袖下・脇から衿ぐりまで）の長さ: 前身頃、袖の前、後ろ身頃、袖の後ろ（ふつうの袖は 0。H-21）。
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

/// 前あきの前身頃（右半分、左右対称に 2 枚）。衿ぐりは、かぶりの前身頃の衿ぐりの右半分と同じ形（点を取り直したスプライン）。
/// 返すのはパーツと、前の衿ぐりの半分の長さ。
/// ラグラン袖（`rg`、仮の決め H-22）では、ラグランの前身頃（`tee_build`）の右半分: 衿ぐりは中心からラグラン線の点 N まで、
/// 肩線と袖ぐりの代わりに、ラグラン線と袖ぐりの下の部分（かぶりの前身頃と同じ点のスプライン。袖と同じ長さ）。
fn zip_front(h: &tee::Half, rg: Option<&tee::RaglanHalf>) -> (Piece, f64) {
    let neck = match rg {
        // 身頃に残る衿ぐり（左の N → 中心 → 右の N の 7 点）の右半分
        Some(rg) => {
            let full = geom::spline_points(&rg.neck_body, geom::PER);
            tee::resample(&full[3 * geom::PER..], 4)
        }
        None => {
            let full = geom::spline_points(
                &[
                    tee::mir(h.snp),
                    tee::mir(h.neck_mid),
                    h.center_top,
                    h.neck_mid,
                    h.snp,
                ],
                geom::PER,
            );
            tee::resample(&full[2 * geom::PER..], 4)
        }
    };
    let nf = geom::length(&geom::spline_points(&neck, geom::PER));
    let cf = (0.0, h.hem.1);
    let outline = |role: Role| -> Vec<Path> {
        let mut v = vec![
            tee::poly(role, &[cf, h.center_top], 0.0),
            tee::spl(role, &neck, 0.0),
        ];
        match rg {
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
    let gx = 0.5 * h.waist.0;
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
    match rg {
        // ラグラン線の中点の合印（前は 1 本。かぶりの前身頃と同じ位置）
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
    (
        Piece {
            name: "FrontHoodie".into(),
            paths,
            labels: vec![Label {
                at: tee::ptp((0.45 * h.waist.0, h.armpit.1 * 0.45), 0.0),
                text_en: "FRONT".into(),
                text_ja: "前身頃（左右 2 枚、左が前中心）".into(),
                height: 8.0,
            }],
            outside: (0.5 * h.waist.0, h.snp.1 + 200.0),
        },
        nf,
    )
}

/// 前のポケット（仮の決め H-09）の大きさ: 幅、深さ、脇の縦の辺の高さ、口の斜めの入り。
/// 幅 = 身頃の裾幅 × 0.6（ウエストの脇より 2 cm 内まで）、深さ = 身頃の丈（裾のリブの縫い目から首の横）× 0.3
/// （22 cm まで、袖ぐりの底の 1 cm 下まで）。B-24 と同じ割合。
fn kangaroo_size(h: &tee::Half) -> (f64, f64, f64, f64) {
    let w = (0.6 * 2.0 * h.hem.0).min(2.0 * (h.waist.0 - 20.0)).round();
    let hh = (0.3 * (h.snp.1 - h.hem.1))
        .min(220.0)
        .min(h.armpit.1 - 10.0 - h.hem.1)
        .round();
    (w, hh, 0.25 * hh, (0.18 * w).round())
}

/// 前身頃にポケットの付け位置の印を足す（上の角は 3 mm 内側、下は裾の縫い目の上の両端）。`half` なら右半分だけ。
fn kangaroo_marks(front: &mut Piece, h: &tee::Half, half: bool) {
    let (w, hh, _, inset) = kangaroo_size(h);
    let (yb, yt, l) = (h.hem.1, h.hem.1 + hh, 8.0);
    let sides: &[f64] = if half { &[1.0] } else { &[1.0, -1.0] };
    for &s in sides {
        let x = s * w / 2.0;
        front
            .paths
            .push(tee::poly(Role::Notch, &[(x, yb), (x, yb + 5.0)], 0.0));
        let xi = s * (w / 2.0 - inset - 3.0);
        front.paths.push(tee::poly(
            Role::Notch,
            &[(xi - s * l, yt - 3.0), (xi, yt - 3.0)],
            0.0,
        ));
    }
}

/// ポケットのパーツ: かぶりは 1 枚（左右対称）、前あきは前中心で分けた半分を左右 2 枚。左下の角が (x0, y0)。
fn kangaroo_piece(h: &tee::Half, half: bool, x0: f64, y0: f64) -> Piece {
    let (w, hh, side, inset) = kangaroo_size(h);
    let out: Vec<P> = if half {
        vec![
            (0.0, 0.0),
            (w / 2.0, 0.0),
            (w / 2.0, side),
            (w / 2.0 - inset, hh),
            (0.0, hh),
            (0.0, 0.0),
        ]
    } else {
        vec![
            (0.0, 0.0),
            (w, 0.0),
            (w, side),
            (w - inset, hh),
            (inset, hh),
            (0.0, side),
            (0.0, 0.0),
        ]
    };
    let out: Vec<P> = out.iter().map(|p| (p.0 + x0, p.1 + y0)).collect();
    let pw = if half { w / 2.0 } else { w };
    let gx = x0 + if half { 0.3 * pw } else { 0.5 * pw };
    Piece {
        name: if half {
            "KangarooHalf"
        } else {
            "KangarooPocket"
        }
        .into(),
        paths: vec![
            tee::poly(Role::Stitch, &out, 0.0),
            tee::poly(Role::AllowanceBase, &out, 0.0),
            tee::poly(
                Role::Grain,
                &[(gx, y0 + 0.2 * hh), (gx, y0 + 0.8 * hh)],
                0.0,
            ),
        ],
        labels: vec![Label {
            at: tee::ptp((x0 + 0.45 * pw, y0 + 0.5 * hh), 0.0),
            text_en: "KANGAROO POCKET".into(),
            text_ja: if half {
                "前のポケット（左右 2 枚、左が前中心）".into()
            } else {
                "前のポケット（下は裾のリブに縫い込む）".into()
            },
            height: 6.0,
        }],
        outside: (x0 + pw / 2.0, y0 - 100.0),
    }
}

/// フードのまち（3 枚はぎのまん中、1 枚）: 幅 `g`・長さ `len` の帯。上が前の端（折り代 `hx` を足す）、下が後ろ中心の衿ぐり。
fn gusset_piece(g: f64, len: f64, hx: f64, x0: f64, y0: f64) -> Piece {
    let r = |x: f64, y: f64| (x0 + x, y0 + y);
    let rect = |top: f64| [r(0.0, 0.0), r(0.0, top), r(g, top), r(g, 0.0), r(0.0, 0.0)];
    let mut paths = vec![
        tee::poly(Role::Stitch, &rect(len), 0.0),
        tee::poly(Role::AllowanceBase, &rect(len + hx), 0.0),
        tee::poly(
            Role::Grain,
            &[r(g / 2.0, 0.2 * len), r(g / 2.0, 0.8 * len)],
            0.0,
        ),
    ];
    // フードの脇の合印に合わせる印（長さのまん中、両方の辺）と、後ろ中心の印
    for (a, b) in [(0.0, 5.0), (g, g - 5.0)] {
        paths.push(tee::poly(
            Role::Notch,
            &[r(a, len / 2.0), r(b, len / 2.0)],
            0.0,
        ));
    }
    paths.push(tee::poly(
        Role::Notch,
        &[r(g / 2.0, 0.0), r(g / 2.0, 5.0)],
        0.0,
    ));
    Piece {
        name: "HoodGusset".into(),
        paths,
        labels: vec![Label {
            at: tee::ptp(r(g / 2.0 + 12.0, len * 0.5), 0.0),
            text_en: "HOOD GUSSET".into(),
            text_ja: "フードのまち（1 枚、上が前の端）".into(),
            height: 6.0,
        }],
        outside: (x0 + g / 2.0, y0 - 100.0),
    }
}

/// パーカーの型紙: 前身頃（前あきは左右に分けた半分）、後ろ身頃、袖、フード（3 枚はぎはまちも）、
/// 前のポケット、裾のリブ、袖口のリブ。
pub fn hoodie_pieces(
    m: &TeeMeasurements,
    o: &HoodieOptions,
) -> Result<(Vec<Piece>, HoodieInfo), Fail> {
    validate_hoodie(m, o)?;
    let b = body_measurements(m, o);
    let (mut pieces, info) = tee::tee_build(&b).map_err(|(f, r)| {
        // tee.rs の欄の名前をパーカーの欄の名前に直す
        if f == "raglan" {
            ("hoodie_raglan".to_string(), r)
        } else {
            (f, r)
        }
    })?;
    let zip = o.front_zip >= 0.5;
    let raglan = o.raglan >= 0.5;
    let seam = m.seam_allowance;
    let hf = tee::half(&b, true);
    let hb = tee::half(&b, false);
    let (_, nf0) = tee::half_lengths(&hf);
    let (_, nb) = tee::half_lengths(&hb);

    // フード（tee_build が作ったものは場所だけ使う）
    let old = pieces.pop().filter(|p| p.name == "Hood");
    let Some(old) = old else {
        return Err(fail("", "フードが作れませんでした"));
    };
    let ox = geom::contour(&old, Role::Stitch, geom::PER)
        .iter()
        .fold(f64::MAX, |a, q| a.min(q.0));
    let oy = -b.below_waist;

    // ラグラン袖（H-21〜H-23）: 衿ぐりは 前身頃（中心 → N）+ 袖の前 + 袖の後ろ + 後ろ身頃（N → 中心）。
    // どれも実際のパーツの線（点を取り直したスプライン）の長さで測る
    let rgf = raglan.then(|| tee::raglan_half(&hf));
    let rgb = raglan.then(|| tee::raglan_half(&hb));
    // 前身頃
    let mut nf = match &rgf {
        Some(rg) => tee::spline_len(&rg.neck_body) / 2.0,
        None => nf0,
    };
    if zip {
        let (front, n) = zip_front(&hf, rgf.as_ref());
        nf = n;
        pieces[0] = front;
    }
    // 衿ぐりの半分（前中心 → 後ろ中心）と、フードの付け線の合印（前の端からの長さ）
    let (around, mut marks) = match (&rgf, &rgb) {
        (Some(f), Some(k)) => {
            let sf = tee::spline_len(&f.neck_sleeve_pts);
            let sb = tee::spline_len(&k.neck_sleeve_pts);
            let nbb = tee::spline_len(&k.neck_body) / 2.0;
            // 前のラグラン線、肩のダーツ、後ろのラグラン線
            (nf + sf + sb + nbb, vec![nf, nf + sf, nf + sf + sb])
        }
        _ => (nf + nb, vec![nf]),
    };
    if o.kangaroo >= 0.5 {
        kangaroo_marks(&mut pieces[0], &hf, zip);
    }

    // フード: 付け線は衿ぐりの半分（3 枚はぎは、まちの半分を引く）
    let g = o.hood_gusset;
    let hm = TeeMeasurements {
        hood_height: m.hood_height - g / 2.0,
        hood_width: m.hood_width - g / 2.0,
        ..m.clone()
    };
    let base = around - g / 2.0;
    // 3 枚はぎで、後ろのラグラン線がまちにかかるとき（子どもの小さい号）は、フードの脇にその合印を付けない（H-23）
    marks.retain(|&d| d < base - 3.0);
    let bw = tee::hood_base_width(base);
    if bw > hm.hood_width + 40.0 {
        return Err(fail(
            "hood_width",
            format!(
                "衿ぐりに比べてフードの奥行きが浅すぎます（奥行きを {:.1} cm 以上にするか、前の衿ぐりを下げる量を減らしてください）",
                (bw - 40.0 + g / 2.0) / 10.0
            ),
        ));
    }
    let hx = m.hem - seam;
    let mut hood = tee::hood_piece(&hm, base, &marks, hx, ox, oy)?;
    let mut gusset_length = 0.0;
    let mut gusset = None;
    if g > 0.0 {
        // 脇とまちを縫う線（フードの仕上がり線の 2 本目: 前の端の上 → 後ろの付け線の端）
        let back: Vec<P> = hood
            .paths
            .iter()
            .filter(|p| p.role == Role::Stitch)
            .nth(1)
            .map(|p| geom::sample(p, geom::PER))
            .unwrap_or_default();
        gusset_length = geom::length(&back);
        let inner = (ox + 0.4 * hm.hood_width, oy + 0.45 * hm.hood_height);
        hood.paths.extend(tee::notches_on(
            &back,
            gusset_length / 2.0,
            inner,
            false,
            0.0,
        ));
        for l in &mut hood.labels {
            l.text_en = "HOOD SIDE".into();
            l.text_ja = "フードの脇（左右対称に 2 枚）".into();
        }
        let right = geom::contour(&hood, Role::AllowanceBase, geom::PER)
            .iter()
            .fold(f64::MIN, |a, q| a.max(q.0));
        gusset = Some(gusset_piece(
            g,
            gusset_length,
            hx,
            right + 2.0 * seam + 60.0,
            oy,
        ));
    }
    // フードのひも（大人だけ、H-12・H-13）: 前端の折り代の中（折り山から折り代の半分）に穴の印
    let mut cord_length = 0.0;
    if o.hood_cord >= 0.5 && !child_sized(m) {
        let (ex, ey, r) = (ox + hx / 2.0, oy + EYELET_UP, 4.0);
        hood.paths
            .push(tee::poly(Role::Notch, &[(ex - r, ey), (ex + r, ey)], 0.0));
        hood.paths
            .push(tee::poly(Role::Notch, &[(ex, ey - r), (ex, ey + r)], 0.0));
        hood.labels.push(Label {
            at: tee::ptp((ex + 22.0, ey + 8.0), 0.0),
            text_en: "EYELET".into(),
            text_ja: "ひもの穴".into(),
            height: 4.0,
        });
        // 顔まわり（左右の前の端 + まち）+ 両側に出る長さ、1 cm 単位
        cord_length =
            ((2.0 * (hm.hood_height - EYELET_UP) + g + 2.0 * CORD_TAIL) / 10.0).round() * 10.0;
    }
    pieces.push(hood);
    pieces.extend(gusset);

    // ポケットとリブは、すべてのパーツの下へ順に置く
    let left = -hf.hem.0.max(hf.armpit.0);
    let mut low = bbox(&pieces).1;
    if o.kangaroo >= 0.5 {
        let (_, kh, _, _) = kangaroo_size(&hf);
        let y0 = low - 2.0 * seam - 40.0 - kh;
        pieces.push(kangaroo_piece(&hf, zip, left, y0));
        low = y0;
    }
    // 裾のリブは脇ではぐ（H-20）: 1 本の帯は、地の目が幅の向きなので二つ折りの 150 cm 幅に入らない。
    // かぶりは前・後ろ同じ形を 2 枚、前あきは後ろ 1 枚・前 2 枚（それぞれ付ける線 × 比を mm に丸める）
    let hem_around = 4.0 * hf.hem.0;
    let hem_half = (2.0 * hf.hem.0 * o.hem_ratio).round();
    let rw = 2.0 * o.hem_rib;
    let gap = 2.0 * seam + 40.0;
    let y0 = low - gap - rw;
    let hem_rib_length = if zip {
        let hem_front = (hf.hem.0 * o.hem_ratio).round();
        pieces.push(tee::rib_piece(
            "HemRibBack",
            "HEM RIB BACK",
            "裾のリブ・後ろ（1 枚、両端が脇）",
            hem_half,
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
            (left + hem_half + gap, y0),
            &[],
        ));
        hem_half + 2.0 * hem_front
    } else {
        pieces.push(tee::rib_piece(
            "HemRib",
            "HEM RIB",
            "裾のリブ（2 枚、前と後ろ。両端が脇）",
            hem_half,
            rw,
            (left, y0),
            &[0.5],
        ));
        2.0 * hem_half
    };
    low = y0;
    let cuff_rib_length = (m.cuff_width * o.cuff_ratio).round();
    let cw = 2.0 * o.cuff_rib;
    pieces.push(tee::rib_piece(
        "CuffRib",
        "CUFF RIB",
        "袖口のリブ（2 枚、二つ折りの輪）",
        cuff_rib_length,
        cw,
        (left, low - 2.0 * seam - 40.0 - cw),
        &[0.5],
    ));
    let neckline = 2.0 * around;
    // ラグラン線の長さ（合わないときは tee_build が断っている。仮の決め T-19・H-21）
    let rs = tee::raglan_seams(&b, &pieces);
    let (rf, rsf, rb, rsb) = rs.map_or((0.0, 0.0, 0.0, 0.0), |r| {
        (r.front, r.sleeve_front, r.back, r.sleeve_back)
    });
    let shoulder = (hb.sp.0 - hb.snp.0).hypot(hb.sp.1 - hb.snp.1);
    Ok((
        pieces,
        HoodieInfo {
            tee: info,
            neckline,
            hood_base: 2.0 * base + g,
            gusset_length,
            hem_around,
            hem_rib_length,
            cuff_rib_length,
            zip_length: if zip {
                hf.center_top.1 - hf.hem.1 + o.hem_rib
            } else {
                0.0
            },
            cord_length,
            raglan_front: rf,
            raglan_sleeve_front: rsf,
            raglan_back: rb,
            raglan_sleeve_back: rsb,
            yuki: hb.snp.0 + shoulder + m.sleeve_length - m.shoulder_drop,
        },
    ))
}

#[cfg(test)]
#[path = "hoodie_tests.rs"]
mod tests;
