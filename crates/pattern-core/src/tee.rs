//! ニットの T シャツ・カットソー（独自定義、仮の決め）。
//!
//! 伸びる生地を前提に、ダーツなし・ゆとり少なめ・袖山低めにする。前・後ろ身頃は中心で左右対称の 1 枚
//! （わで裁つのと同じ形）、袖は左右 2 枚、衿ぐりはリブ（二つ折りの輪）で始末する。式は計画
//! `docs/superpowers/plans/2026-12-25-web-cad-123.md` のとおり。特定の原型の係数は使わない。
//!
//! 座標は身頃原型と同じ（mm、ウエストが y = 0、上が +y）。身頃は中心が x = 0。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// T シャツの採寸値と設定（mm、rib_ratio は比）。
#[derive(Debug, Clone, PartialEq)]
pub struct TeeMeasurements {
    pub bust: f64,
    pub hip: f64,
    pub back_length: f64,
    pub shoulder_width: f64,
    pub neck: f64,
    pub bust_ease: f64,
    pub hip_ease: f64,
    pub below_waist: f64,
    pub neck_drop: f64,
    pub neck_widen: f64,
    pub armhole_drop: f64,
    pub sleeve_length: f64,
    pub cuff_width: f64,
    pub rib_width: f64,
    pub rib_ratio: f64,
    pub hem: f64,
    pub seam_allowance: f64,
    /// ラグラン袖（0/1）。
    pub raglan: f64,
    /// フード（0/1）。付けるとリブは作らない。
    pub hood: f64,
    pub hood_height: f64,
    pub hood_width: f64,
    /// 肩を落とす量（肩先を肩線の延長に沿って外へ出す長さ。0 でなし。仮の決め T-14）。
    pub shoulder_drop: f64,
}

impl Default for TeeMeasurements {
    fn default() -> Self {
        TeeMeasurements {
            bust: 830.0,
            hip: 910.0,
            back_length: 380.0,
            shoulder_width: 380.0,
            neck: 370.0,
            bust_ease: 40.0,
            hip_ease: 20.0,
            below_waist: 220.0,
            neck_drop: 0.0,
            neck_widen: 0.0,
            armhole_drop: 0.0,
            sleeve_length: 200.0,
            cuff_width: 320.0,
            rib_width: 20.0,
            rib_ratio: 0.85,
            hem: 25.0,
            seam_allowance: 10.0,
            raglan: 0.0,
            hood: 0.0,
            hood_height: 350.0,
            hood_width: 240.0,
            shoulder_drop: 0.0,
        }
    }
}

impl TeeMeasurements {
    /// 採寸（欄の「採寸」）: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 8] {
        [
            ("bust", self.bust, "バスト"),
            ("hip", self.hip, "ヒップ"),
            ("back_length", self.back_length, "背丈"),
            ("shoulder_width", self.shoulder_width, "肩幅"),
            ("neck", self.neck, "首回り"),
            (
                "bust_ease",
                self.bust_ease,
                "バストのゆとり（マイナスは伸ばして着る）",
            ),
            ("hip_ease", self.hip_ease, "ヒップのゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形（欄の「形」）。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 14] {
        [
            ("below_waist", self.below_waist, "ウエストから裾までの丈"),
            ("neck_drop", self.neck_drop, "前の衿ぐりを下げる量"),
            ("neck_widen", self.neck_widen, "衿ぐりを広げる量"),
            ("armhole_drop", self.armhole_drop, "袖ぐりを下げる量"),
            ("shoulder_drop", self.shoulder_drop, SHOULDER_DROP_JA),
            (
                "sleeve_length",
                self.sleeve_length,
                "袖丈（袖山の頂点から）",
            ),
            ("cuff_width", self.cuff_width, "袖口の一周"),
            ("rib_width", self.rib_width, "衿ぐりのリブの幅（仕上がり）"),
            (
                "rib_ratio",
                self.rib_ratio,
                "リブの長さ ÷ 付ける線（衿ぐり・袖ぐり）の長さ",
            ),
            ("hem", self.hem, "裾・袖口・フードの前端の折り代"),
            ("raglan", self.raglan, "ラグラン袖にする"),
            ("hood", self.hood, "フードを付ける（リブの代わり）"),
            (
                "hood_height",
                self.hood_height,
                "フードの高さ（付け線から頭のてっぺん）",
            ),
            (
                "hood_width",
                self.hood_width,
                "フードの奥行き（前の端から後ろ）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 22] {
        [
            ("bust", &mut self.bust),
            ("hip", &mut self.hip),
            ("back_length", &mut self.back_length),
            ("shoulder_width", &mut self.shoulder_width),
            ("neck", &mut self.neck),
            ("bust_ease", &mut self.bust_ease),
            ("hip_ease", &mut self.hip_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("below_waist", &mut self.below_waist),
            ("neck_drop", &mut self.neck_drop),
            ("neck_widen", &mut self.neck_widen),
            ("armhole_drop", &mut self.armhole_drop),
            ("sleeve_length", &mut self.sleeve_length),
            ("cuff_width", &mut self.cuff_width),
            ("rib_width", &mut self.rib_width),
            ("rib_ratio", &mut self.rib_ratio),
            ("hem", &mut self.hem),
            ("raglan", &mut self.raglan),
            ("hood", &mut self.hood),
            ("hood_height", &mut self.hood_height),
            ("hood_width", &mut self.hood_width),
            ("shoulder_drop", &mut self.shoulder_drop),
        ]
    }
}

/// 腰の高さ（ウエストから、mm）。
const HIP_DEPTH: f64 = 200.0;
/// 肩の傾き（肩線の横の長さに対する下がり）。
const SHOULDER_SLOPE: f64 = 0.36;
/// 袖山の高さ = この係数 × (前 + 後ろの袖ぐり)。
pub const TEE_CAP_RATIO: f64 = 0.22;
/// 欄「肩を落とす量」の名前（T シャツとパーカーで同じ）。
pub const SHOULDER_DROP_JA: &str = "肩を落とす量（肩先を肩線の延長へ出す。0 でなし。袖は落とした分だけ短く、袖山は低く、袖幅は広くなる）";
/// 肩を落とす量の上限（mm。仮の決め T-15）: 大人の大きさ、子どもの大きさ（バスト 76 cm 未満か背丈 36 cm 未満）。
pub const SHOULDER_DROP_MAX: f64 = 100.0;
pub const SHOULDER_DROP_MAX_CHILD: f64 = 60.0;
/// 肩を落とすときの、T シャツのゆとりの上限（mm。仮の決め T-18。落とさないときは 15 cm のまま）。
pub const DROP_EASE_MAX: f64 = 300.0;
/// 肩を落とすとき、袖ぐりの底を下げる量 ÷ 肩を落とす量（仮の決め T-14）。同じだけ下げると、袖ぐりの長さがほぼ変わらない。
pub const DROP_ARMHOLE: f64 = 1.0;
/// 肩を落とすとき、袖山の高さを低くする量 ÷ 肩を落とす量（仮の決め T-16）。
pub const DROP_CAP: f64 = 1.0;
/// 肩を落としたときの袖山の高さの下限 = この係数 × (前 + 後ろの袖ぐり)（仮の決め T-16）。
pub const DROP_CAP_MIN: f64 = 0.07;
/// 袖ぐりの合印の位置（脇から、袖ぐりの長さに対する割合）。
pub(crate) const NOTCH_AT: f64 = 0.4;

/// 身頃の右半分の形（中心 x = 0）。
pub(crate) struct Half {
    pub(crate) snp: P,
    pub(crate) sp: P,
    pub(crate) center_top: P,
    pub(crate) neck_mid: P,
    pub(crate) cross: P,
    pub(crate) under: P,
    pub(crate) armpit: P,
    pub(crate) waist: P,
    /// 腰の高さの脇（丈が腰より短いときは None）。
    pub(crate) hip: Option<P>,
    pub(crate) hem: P,
}

fn q(m: &TeeMeasurements) -> f64 {
    (m.bust + m.bust_ease) / 4.0
}

pub(crate) fn half(m: &TeeMeasurements, front: bool) -> Half {
    let q = q(m);
    let snp_y = m.back_length + 20.0;
    let nw0 = m.neck / 5.0 + 12.0;
    let sx = m.shoulder_width / 2.0;
    // 肩線: 首の横 (nw0, snp_y) から肩先へ。衿ぐりを広げるときは首の横を肩線に沿って動かす
    let drop = SHOULDER_SLOPE * (sx - nw0);
    // 肩を落とす（T-14）: 肩先を肩線の延長（同じ傾き）に沿って外へ出し、袖ぐりの底を下げる。0 なら何も変わらない
    let sd = m.shoulder_drop;
    let slope_len = 1.0_f64.hypot(SHOULDER_SLOPE);
    let sp = (
        sx + sd / slope_len,
        snp_y - drop - sd * SHOULDER_SLOPE / slope_len,
    );
    let run = (sx - nw0).max(1.0);
    let t = (m.neck_widen / (run.hypot(drop))).min(0.5);
    let snp = (nw0 + t * (sx - nw0), snp_y - t * drop);
    let center_top = if front {
        (0.0, snp_y - (m.neck / 5.0 + 20.0 + m.neck_drop))
    } else {
        (0.0, m.back_length)
    };
    let neck_mid = (snp.0 * 0.6, center_top.1 + (snp.1 - center_top.1) * 0.25);
    let yc = snp_y - (m.bust / 6.0 + 95.0 + m.armhole_drop) - DROP_ARMHOLE * sd;
    let cross = (
        sp.0 - if front { 15.0 } else { 12.0 },
        yc + (sp.1 - yc) * 0.45,
    );
    let under = (q - 0.3 * (q - cross.0), yc + 0.25 * (cross.1 - yc));
    let armpit = (q, yc);
    let waist = (q - 10.0, 0.0);
    let qh = q.max((m.hip + m.hip_ease) / 4.0);
    let (hip, hem) = if m.below_waist > HIP_DEPTH {
        (Some((qh, -HIP_DEPTH)), (qh, -m.below_waist))
    } else {
        let k = m.below_waist / HIP_DEPTH;
        (None, (waist.0 + (qh - waist.0) * k, -m.below_waist))
    };
    Half {
        snp,
        sp,
        center_top,
        neck_mid,
        cross,
        under,
        armpit,
        waist,
        hip,
        hem,
    }
}

pub(crate) fn ptp(p: P, dx: f64) -> Pt {
    Pt {
        x: Expr::mm(p.0 + dx),
        y: Expr::mm(p.1),
    }
}

pub(crate) fn poly(role: Role, pts: &[P], dx: f64) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: pts.iter().map(|&p| ptp(p, dx)).collect(),
            closed: false,
        },
    }
}

pub(crate) fn spl(role: Role, pts: &[P], dx: f64) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: pts.iter().map(|&p| ptp(p, dx)).collect(),
        },
    }
}

pub(crate) fn mir(p: P) -> P {
    (-p.0, p.1)
}

/// 折り代の下の端: 縫い目の線 (上の点 `up` → 裾の点 `hem`) を裾の線で折り返した向きに `h` 下げた点。
fn hem_corner(up: P, hem: P, h: f64) -> P {
    let (dx, dy) = (up.0 - hem.0, up.1 - hem.1);
    if dy.abs() < 1e-9 {
        return (hem.0, hem.1 - h);
    }
    (hem.0 + dx * h / dy, hem.1 - h)
}

/// 身頃の輪郭（時計回り: 左の脇の裾 → 左の袖ぐり → 肩 → 衿ぐり → 右 → 裾）。`hx` は裾を下げる量。
fn body_outline(h: &Half, role: Role, hx: f64, dx: f64) -> Vec<Path> {
    let low = if hx > 0.0 {
        let up = h.hip.unwrap_or(h.waist);
        hem_corner(up, h.hem, hx)
    } else {
        h.hem
    };
    let mut out = Vec::new();
    // 左の脇（下から上）
    match h.hip {
        Some(hp) => {
            out.push(poly(role, &[mir(low), mir(hp)], dx));
            out.push(spl(role, &[mir(hp), mir(h.waist), mir(h.armpit)], dx));
        }
        None => out.push(spl(role, &[mir(low), mir(h.waist), mir(h.armpit)], dx)),
    }
    out.push(spl(
        role,
        &[mir(h.armpit), mir(h.under), mir(h.cross), mir(h.sp)],
        dx,
    ));
    out.push(poly(role, &[mir(h.sp), mir(h.snp)], dx));
    out.push(spl(
        role,
        &[mir(h.snp), mir(h.neck_mid), h.center_top, h.neck_mid, h.snp],
        dx,
    ));
    out.push(poly(role, &[h.snp, h.sp], dx));
    out.push(spl(role, &[h.sp, h.cross, h.under, h.armpit], dx));
    match h.hip {
        Some(hp) => {
            out.push(spl(role, &[h.armpit, h.waist, hp], dx));
            out.push(poly(role, &[hp, low], dx));
        }
        None => out.push(spl(role, &[h.armpit, h.waist, low], dx)),
    }
    out.push(poly(role, &[low, mir(low)], dx));
    out
}

/// 折れ線の、始めから長さ `d` の点と、その点での向き（単位ベクトル）。
fn at_len(pts: &[P], d: f64) -> (P, P) {
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if acc + l >= d && l > 0.0 {
            let t = (d - acc) / l;
            let p = (
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            );
            return (p, ((w[1].0 - w[0].0) / l, (w[1].1 - w[0].1) / l));
        }
        acc += l;
    }
    let n = pts.len();
    let (a, b) = (pts[n.saturating_sub(2)], pts[n - 1]);
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
    (b, ((b.0 - a.0) / l, (b.1 - a.1) / l))
}

/// 曲線の上の長さ `d` の所に、`toward` の側へ 5 mm の合印。`double` なら 6 mm 離して 2 本。
pub(crate) fn notches_on(pts: &[P], d: f64, toward: P, double: bool, dx: f64) -> Vec<Path> {
    let ds: Vec<f64> = if double {
        vec![d - 3.0, d + 3.0]
    } else {
        vec![d]
    };
    ds.into_iter()
        .map(|d| {
            let (p, t) = at_len(pts, d);
            let mut n = (-t.1, t.0);
            if (toward.0 - p.0) * n.0 + (toward.1 - p.1) * n.1 < 0.0 {
                n = (-n.0, -n.1);
            }
            poly(Role::Notch, &[p, (p.0 + 5.0 * n.0, p.1 + 5.0 * n.1)], dx)
        })
        .collect()
}

pub(crate) fn spline_len(pts: &[P]) -> f64 {
    geom::length(&geom::spline_points(pts, geom::PER))
}

/// 袖ぐり（脇 → 肩先）と衿ぐり（右半分、中心 → 首の横）の長さ。
pub(crate) fn half_lengths(h: &Half) -> (f64, f64) {
    let arm = spline_len(&[h.sp, h.cross, h.under, h.armpit]);
    let neck_pts = geom::spline_points(
        &[mir(h.snp), mir(h.neck_mid), h.center_top, h.neck_mid, h.snp],
        geom::PER,
    );
    (arm, geom::length(&neck_pts) / 2.0)
}

/// 値を確かめる。
pub fn validate_tee(m: &TeeMeasurements) -> Result<(), Fail> {
    // 肩を落とすとき（T-18）は、身幅が要るので、ゆとりの上限を 30 cm に広げる（パーカーと同じ上限）
    let dropped = m.shoulder_drop > 0.0;
    let (ease_hi, bust_msg, hip_msg) = if dropped {
        (
            DROP_EASE_MAX,
            "バストのゆとりは −4〜30 cm（肩を落とすとき）",
            "ヒップのゆとりは −4〜30 cm（肩を落とすとき）",
        )
    } else {
        (
            150.0,
            "バストのゆとりは −4〜15 cm",
            "ヒップのゆとりは −4〜15 cm",
        )
    };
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
        ("bust_ease", m.bust_ease, -40.0, ease_hi, bust_msg),
        ("hip_ease", m.hip_ease, -40.0, ease_hi, hip_msg),
        (
            "seam_allowance",
            m.seam_allowance,
            5.0,
            20.0,
            "縫い代は 0.5〜2 cm",
        ),
        (
            "below_waist",
            m.below_waist,
            100.0,
            500.0,
            "ウエストから裾までの丈は 10〜50 cm",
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
            "sleeve_length",
            m.sleeve_length,
            120.0,
            650.0,
            "袖丈は 12〜65 cm",
        ),
        (
            "cuff_width",
            m.cuff_width,
            160.0,
            450.0,
            "袖口の一周は 16〜45 cm",
        ),
        ("rib_width", m.rib_width, 10.0, 40.0, "リブの幅は 1〜4 cm"),
        (
            "rib_ratio",
            m.rib_ratio,
            0.7,
            1.0,
            "リブの長さの比は 0.7〜1.0",
        ),
        (
            "hem",
            m.hem,
            m.seam_allowance,
            50.0,
            "裾・袖口の折り代は縫い代〜5 cm",
        ),
        ("raglan", m.raglan, 0.0, 1.0, "ラグラン袖は 0 か 1"),
        ("hood", m.hood, 0.0, 1.0, "フードは 0 か 1"),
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
    ];
    for (f, v, lo, hi, msg) in ranges {
        if !v.is_finite() || v < lo || v > hi {
            return Err(fail(f, format!("{msg}にしてください")));
        }
    }
    validate_drop(m)?;
    validate_shape(m)
}

/// 子どもの大きさか（胸囲 76 cm 未満か背丈 36 cm 未満。パーカーの H-13 と同じ境）。
pub fn child_sized(m: &TeeMeasurements) -> bool {
    m.bust < 760.0 || m.back_length < 360.0
}

/// 肩を落とす量の検査（T-15・T-17）: 範囲（子どもの大きさは小さく）と、ラグラン袖との組み合わせ。パーカーも使う。
pub(crate) fn validate_drop(m: &TeeMeasurements) -> Result<(), Fail> {
    let d = m.shoulder_drop;
    let child = child_sized(m);
    let max = if child {
        SHOULDER_DROP_MAX_CHILD
    } else {
        SHOULDER_DROP_MAX
    };
    if !d.is_finite() || d < 0.0 || d > max {
        return Err(fail(
            "shoulder_drop",
            format!(
                "肩を落とす量は 0〜{:.0} cm にしてください{}",
                max / 10.0,
                if child {
                    "（子どもの大きさでは 6 cm まで）"
                } else {
                    ""
                }
            ),
        ));
    }
    if d > 0.0 && m.raglan >= 0.5 {
        return Err(fail(
            "shoulder_drop",
            "肩を落とす量はラグラン袖では使えません（ラグラン袖には肩先がありません。どちらかをやめてください）",
        ));
    }
    Ok(())
}

/// 形の検査（欄の範囲のあと）: 袖ぐり・肩線・衿ぐりが作れるか。パーカー（hoodie.rs）も使う。
pub(crate) fn validate_shape(m: &TeeMeasurements) -> Result<(), Fail> {
    let h = half(m, true);
    let low0 = h.armpit.1 + DROP_ARMHOLE * m.shoulder_drop;
    if m.shoulder_drop > 0.0 && h.armpit.1 < 60.0 && low0 >= 60.0 {
        return Err(fail(
            "shoulder_drop",
            format!(
                "肩を落とす量が大きすぎます（袖ぐりの底がウエストに近くなりすぎます。{:.1} cm までにするか、袖ぐりを下げる量を減らしてください）",
                ((low0 - 60.0) / DROP_ARMHOLE).floor() / 10.0
            ),
        ));
    }
    if h.armpit.1 < 60.0 {
        return Err(fail(
            "back_length",
            "背丈がバストに比べて短すぎます（袖ぐりがウエストに近すぎます）",
        ));
    }
    if m.shoulder_drop > 0.0 && q(m) < h.sp.0 + 10.0 {
        // 肩先が身幅（脇）の 1 cm 内まで。落とせる量は肩線に沿った長さに直す
        let room = (q(m) - 10.0 - m.shoulder_width / 2.0) * 1.0_f64.hypot(SHOULDER_SLOPE);
        return Err(fail(
            "shoulder_drop",
            if room >= 1.0 {
                format!(
                    "肩を落とす量が身幅に比べて大きすぎます（今のバストとゆとりでは {:.1} cm まで。バストのゆとりを足すと、もっと落とせます）",
                    (room - 0.5).floor() / 10.0
                )
            } else {
                "身幅が肩幅に近いので、肩を落とせません（バストのゆとりを足してください）"
                    .to_string()
            },
        ));
    }
    if q(m) < h.sp.0 + 10.0 {
        return Err(fail(
            "shoulder_width",
            "バストに比べて肩幅が広すぎます（袖ぐりの形が作れません）。肩幅を狭くするかゆとりを足してください",
        ));
    }
    if h.sp.0 - h.snp.0 < 60.0 {
        return Err(fail(
            "shoulder_width",
            "肩線が短すぎます（肩幅を広くするか首回り・衿ぐりの広げを小さく）",
        ));
    }
    if h.center_top.1 < h.armpit.1 + 40.0 {
        return Err(fail(
            "neck_drop",
            "前の衿ぐりが深すぎます（袖ぐりの底より 4 cm 以上上にしてください）",
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_tee(m: &TeeMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.bust_ease < 0.0 {
        w.push(fail(
            "bust_ease",
            "ゆとりがマイナスです。伸びが 30% 以上ある生地のときだけにしてください",
        ));
    }
    if m.rib_ratio > 0.9 || (m.rib_width > 30.0 && m.rib_ratio > 0.8) {
        w.push(fail("rib_ratio", "リブが長めです。伸びの少ないリブや幅の広いリブでは衿ぐりが浮くことがあります（0.8 前後が目安）"));
    }
    let (_, nf) = half_lengths(&half(m, true));
    let (_, nb) = half_lengths(&half(m, false));
    let nl = 2.0 * (nf + nb);
    // 頭回りの目安: 大人（首回り 37 cm）で 56 cm、子どもは首回りに合わせて小さく（仮の決め）
    let head = 400.0 + 0.43 * m.neck;
    if nl * 1.3 < head {
        w.push(fail(
            "neck",
            "衿ぐりが小さめで頭が通りにくいかもしれません（衿ぐりを広げるか下げてください）",
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeeInfo {
    pub armhole_front: f64,
    pub armhole_back: f64,
    pub cap_front: f64,
    pub cap_back: f64,
    pub cap_height: f64,
    pub neckline: f64,
    pub rib_length: f64,
}

/// 袖山の 7 点（後ろの袖下 → 頂点 → 前の袖下）。
/// `k` は丸みの倍率（ふつうは 1。肩を落として袖山を低くしたときは、低くした割合で丸みも小さくする）。
fn cap_points(wb: f64, wf: f64, ch: f64, l: f64, k: f64) -> [P; 7] {
    let top = (0.0, l);
    let b = (-wb, l - ch);
    let f = (wf, l - ch);
    let on = |a: P, z: P, t: f64, bulge: f64| {
        let (dx, dy) = (z.0 - a.0, z.1 - a.1);
        let len = dx.hypot(dy).max(1e-9);
        // 弦の外側（上側）への法線
        let mut n = (-dy / len, dx / len);
        if n.1 < 0.0 {
            n = (-n.0, -n.1);
        }
        (a.0 + t * dx + bulge * n.0, a.1 + t * dy + bulge * n.1)
    };
    [
        b,
        on(b, top, 0.3, -3.0 * k),
        on(b, top, 0.72, 10.0 * k),
        top,
        on(f, top, 0.72, 12.0 * k),
        on(f, top, 0.3, -5.0 * k),
        f,
    ]
}

/// 袖の地の目線の両端の高さ（袖口が 0、袖の中心の線の上）。ふつうは袖口の 4 cm 上から袖下の高さまで。
/// 袖下が短い袖（袖丈が袖山の高さに近い）ではその間が無くなるので、下の端を袖下の半分まで下げ、
/// 上の端を袖山の中へ伸ばして 5 cm の長さを取る（袖山の頂点の 1 cm 下まで）。
fn sleeve_grain(l: f64, ch: f64) -> (f64, f64) {
    let under = l - ch;
    let g0 = 40.0_f64.min(under / 2.0);
    let g1 = under.max((g0 + 50.0).min(l - 10.0));
    (g0, g1)
}

/// 袖山の曲線の、後ろ半分と前半分の長さ。
fn cap_halves(c: &[P; 7]) -> (f64, f64) {
    let pts = geom::spline_points(c, geom::PER);
    let top_i = 3 * geom::PER;
    (geom::length(&pts[..=top_i]), geom::length(&pts[top_i..]))
}

/// 袖幅（半分）を、袖山の半分の長さが `target` になるよう二分法で合わせる。
fn solve_width(target: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (5.0, target);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// 折れ線を始めから長さ `d` の所で 2 つに分ける（分け目の点は両方に入る）。
fn split_at_len(pts: &[P], d: f64) -> (Vec<P>, Vec<P>) {
    let mut acc = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if acc + l >= d && l > 0.0 {
            let t = (d - acc) / l;
            let p = (
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            );
            let mut a = pts[..=i].to_vec();
            a.push(p);
            let mut b = vec![p];
            b.extend_from_slice(&pts[i + 1..]);
            return (a, b);
        }
        acc += l;
    }
    (pts.to_vec(), vec![pts[pts.len() - 1]])
}

/// 折れ線を長さで `n` 等分した `n + 1` 点（部分の曲線のスプラインの点に使う）。
pub(crate) fn resample(pts: &[P], n: usize) -> Vec<P> {
    let len = geom::length(pts);
    let mut v: Vec<P> = (0..n)
        .map(|i| at_len(pts, len * i as f64 / n as f64).0)
        .collect();
    v.push(pts[pts.len() - 1]);
    v
}

/// ラグラン線の長さ（脇・袖下の端から衿ぐりまで）の、身頃と袖の差の上限（mm。これを超えたら作らない。仮の決め T-19）。
pub const RAGLAN_TOLERANCE: f64 = 1.0;

/// ラグラン線の点 N の、首の横から衿ぐりに沿った距離（衿ぐりの半分の 1/4、25〜45 mm）。
fn raglan_neck(neck_half: f64) -> f64 {
    (0.25 * neck_half).clamp(25.0, 45.0)
}

/// ラグランにしたときの身頃の右半分の線。パーカー（hoodie.rs）・カーディガン（cardigan.rs）の前身頃も使う。
pub(crate) struct RaglanHalf {
    /// 袖ぐりの下の部分（脇 → A）。
    pub(crate) arm_low: Vec<P>,
    /// ラグラン線（A → N）。
    pub(crate) rag: Vec<P>,
    /// 身頃に残る衿ぐり（左右の N を結ぶ、中心を通る）。
    pub(crate) neck_body: Vec<P>,
    /// 袖へ移す衿ぐり（N → 首の横）。
    pub(crate) neck_sleeve_pts: Vec<P>,
    /// 袖へ移す衿ぐりの長さ。
    sleeve_neck: f64,
}

pub(crate) fn raglan_half(h: &Half) -> RaglanHalf {
    let arm = geom::spline_points(&[h.armpit, h.under, h.cross, h.sp], geom::PER);
    let ah = geom::length(&arm);
    let (lo, _) = split_at_len(&arm, NOTCH_AT * ah);
    let a = lo[lo.len() - 1];
    let (_, ta) = at_len(&arm, NOTCH_AT * ah);
    let neck = geom::spline_points(
        &[mir(h.snp), mir(h.neck_mid), h.center_top, h.neck_mid, h.snp],
        geom::PER,
    );
    let right = &neck[2 * geom::PER..];
    let nh = geom::length(right);
    let dn = raglan_neck(nh);
    let (nb, ns) = split_at_len(right, nh - dn);
    let n = nb[nb.len() - 1];
    // A では袖ぐりの向きのまま出て、N へ向かう
    let p1 = (a.0 + 25.0 * ta.0, a.1 + 25.0 * ta.1);
    let mid = (0.5 * (p1.0 + n.0), 0.5 * (p1.1 + n.1));
    let nbr = resample(&nb, 3);
    let mut neck_body: Vec<P> = nbr.iter().rev().map(|&p| mir(p)).collect();
    neck_body.pop();
    neck_body.extend(nbr);
    RaglanHalf {
        arm_low: resample(&lo, 3),
        rag: vec![a, p1, mid, n],
        neck_body,
        neck_sleeve_pts: resample(&ns, 2),
        sleeve_neck: dn,
    }
}

fn mirv(v: &[P]) -> Vec<P> {
    v.iter().map(|&p| mir(p)).collect()
}

pub(crate) fn revv(v: &[P]) -> Vec<P> {
    v.iter().rev().cloned().collect()
}

/// ラグランの身頃の輪郭（時計回り、肩の部分を袖へ移したもの）。
fn body_outline_raglan(h: &Half, rg: &RaglanHalf, role: Role, hx: f64, dx: f64) -> Vec<Path> {
    let low = if hx > 0.0 {
        let up = h.hip.unwrap_or(h.waist);
        hem_corner(up, h.hem, hx)
    } else {
        h.hem
    };
    let mut out = Vec::new();
    match h.hip {
        Some(hp) => {
            out.push(poly(role, &[mir(low), mir(hp)], dx));
            out.push(spl(role, &[mir(hp), mir(h.waist), mir(h.armpit)], dx));
        }
        None => out.push(spl(role, &[mir(low), mir(h.waist), mir(h.armpit)], dx)),
    }
    out.push(spl(role, &mirv(&rg.arm_low), dx));
    out.push(spl(role, &mirv(&rg.rag), dx));
    out.push(spl(role, &rg.neck_body, dx));
    out.push(spl(role, &revv(&rg.rag), dx));
    out.push(spl(role, &revv(&rg.arm_low), dx));
    match h.hip {
        Some(hp) => {
            out.push(spl(role, &[h.armpit, h.waist, hp], dx));
            out.push(poly(role, &[hp, low], dx));
        }
        None => out.push(spl(role, &[h.armpit, h.waist, low], dx)),
    }
    out.push(poly(role, &[low, mir(low)], dx));
    out
}

/// 回転と平行移動（`mirror` なら先に左右を返す）: `o` を `to` へ、`o → d` の向きを `to → td` の向きへ。
fn rigid(o: P, d: P, to: P, td: P, mirror: bool) -> impl Fn(P) -> P {
    let mf = move |p: P| if mirror { mir(p) } else { p };
    let (o, d) = (mf(o), mf(d));
    let ang = (td.1 - to.1).atan2(td.0 - to.0) - (d.1 - o.1).atan2(d.0 - o.0);
    let (c, sn) = (ang.cos(), ang.sin());
    move |p: P| {
        let p = mf(p);
        let (x, y) = (p.0 - o.0, p.1 - o.1);
        (to.0 + c * x - sn * y, to.1 + sn * x + c * y)
    }
}

/// ラグラン袖の、袖下から袖下までの線（袖口側の 3 本を除く）と、ラグラン線の合印の線。
struct RaglanSleeve {
    paths: Vec<(bool, Vec<P>)>,
    /// (ラグラン線の点列, 2 本の合印か)
    notches: Vec<(Vec<P>, bool)>,
}

#[allow(clippy::too_many_arguments)]
fn sleeve_raglan(
    hf: &Half,
    hb: &Half,
    rgf: &RaglanHalf,
    rgb: &RaglanHalf,
    cap: &[P; 7],
    ahf: f64,
    ahb: f64,
    under_y: f64,
    fit: bool,
) -> Result<RaglanSleeve, Fail> {
    let capp = geom::spline_points(cap, geom::PER);
    let top_i = 3 * geom::PER;
    let top = cap[3];
    let back_cap = &capp[..=top_i];
    let front_cap: Vec<P> = capp[top_i..].iter().rev().cloned().collect();
    let (bl, _) = split_at_len(back_cap, NOTCH_AT * ahb);
    let (fl, _) = split_at_len(&front_cap, NOTCH_AT * ahf);
    let (cbp, cfp) = (bl[bl.len() - 1], fl[fl.len() - 1]);
    let ab = rgb.rag[0];
    let af = rgf.rag[0];
    // 長さ合わせ（仮の決め T-19、`fit`）: 袖下からラグラン線の端までが身頃の脇から A までと同じ長さになるように、
    // 肩の部分を A へ向かう線に沿って `e` だけずらす（−15〜25 mm の中で二分法。合う量が無ければずらさない）。
    // 袖下の側の線は、袖山の下の部分を袖下の点のまわりに回して伸び縮みさせ、端を A に合わせた形
    let slide = |h: &Half, a: P, aim: P, mirror: bool, e: f64| {
        let (x, y) = (aim.0 - top.0, aim.1 - top.1);
        let n = x.hypot(y).max(1e-9);
        let d = (e * x / n, e * y / n);
        rigid(
            h.sp,
            a,
            (top.0 + d.0, top.1 + d.1),
            (aim.0 + d.0, aim.1 + d.1),
            mirror,
        )
    };
    let low_to = |low: &[P], a2: P| -> Vec<P> {
        let (o, c) = (low[0], low[low.len() - 1]);
        let (ux, uy) = (c.0 - o.0, c.1 - o.1);
        let (vx, vy) = (a2.0 - o.0, a2.1 - o.1);
        let l2 = (ux * ux + uy * uy).max(1e-9);
        // 複素数の割り算 (v / u): 回転と拡大
        let (re, im) = ((vx * ux + vy * uy) / l2, (vy * ux - vx * uy) / l2);
        let mut v: Vec<P> = resample(low, 3)
            .iter()
            .map(|p| {
                let (x, y) = (p.0 - o.0, p.1 - o.1);
                (o.0 + re * x - im * y, o.1 + im * x + re * y)
            })
            .collect();
        *v.last_mut().unwrap() = a2;
        v
    };
    let fit_slide = |low: &[P], h: &Half, a: P, aim: P, mirror: bool, target: f64| -> f64 {
        let miss = |e: f64| spline_len(&low_to(low, slide(h, a, aim, mirror, e)(a))) - target;
        let (mut lo, mut hi) = (-15.0, 25.0);
        let flo = miss(lo);
        if flo * miss(hi) > 0.0 {
            return 0.0;
        }
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if miss(mid) * flo > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    };
    let (eb, ef) = if fit {
        (
            fit_slide(&bl, hb, ab, cbp, false, spline_len(&rgb.arm_low)),
            fit_slide(&fl, hf, af, cfp, true, spline_len(&rgf.arm_low)),
        )
    } else {
        (0.0, 0.0)
    };
    let tb = slide(hb, ab, cbp, false, eb);
    let tf = slide(hf, af, cfp, true, ef);
    let ab2 = tb(ab);
    let af2 = tf(af);
    if ab2.1 < under_y + 5.0 || af2.1 < under_y + 5.0 {
        return Err(fail(
            "raglan",
            "ラグラン線の下の端が袖下より下になります（袖ぐりを下げる量か袖丈を見直してください）",
        ));
    }
    let gap = {
        let (p, q) = (tb(hb.snp), tf(hf.snp));
        (p.0 - q.0).hypot(p.1 - q.1)
    };
    if gap < 5.0 {
        return Err(fail(
            "raglan",
            "肩のダーツが開かず、前と後ろの肩が重なります（肩幅かゆとりを見直してください）",
        ));
    }
    let (lb, lf) = if fit {
        (low_to(&bl, ab2), low_to(&fl, af2))
    } else {
        let mut lb = resample(&bl, 3);
        *lb.last_mut().unwrap() = ab2;
        let mut lf = resample(&fl, 3);
        *lf.last_mut().unwrap() = af2;
        (lb, lf)
    };
    let mapv = |f: &dyn Fn(P) -> P, v: &[P]| -> Vec<P> { v.iter().map(|&p| f(p)).collect() };
    let rag_b = mapv(&tb, &rgb.rag);
    let rag_f = mapv(&tf, &rgf.rag);
    let paths = vec![
        (true, lb),
        (true, rag_b.clone()),
        (true, mapv(&tb, &rgb.neck_sleeve_pts)),
        (false, vec![tb(hb.snp), top]),
        (false, vec![top, tf(hf.snp)]),
        (true, revv(&mapv(&tf, &rgf.neck_sleeve_pts))),
        (true, revv(&rag_f)),
        (true, revv(&lf)),
    ];
    let notches = vec![
        (geom::spline_points(&rag_b, geom::PER), true),
        (geom::spline_points(&rag_f, geom::PER), false),
    ];
    Ok(RaglanSleeve { paths, notches })
}

/// フードの付け線（前の端 → 後ろの端）の点。
fn hood_base(b: f64) -> [P; 3] {
    [(0.0, 0.0), (0.5 * b, -6.0), (b, 20.0)]
}

/// フードの前の端の上から後ろの付け線の端まで（頭のてっぺんを通る）。
fn hood_back(m: &TeeMeasurements, b: f64) -> [P; 5] {
    let (hh, w) = (m.hood_height, m.hood_width);
    [
        (0.0, hh),
        (0.45 * w, hh + 5.0),
        (0.9 * w, 0.8 * hh),
        (w, 0.45 * hh),
        (b, 20.0),
    ]
}

/// フードの付け線の横の長さ: 付け線（`hood_base`）の長さが `base_len` になる値を二分法で求める。
pub(crate) fn hood_base_width(base_len: f64) -> f64 {
    let (mut lo, mut hi) = (50.0, 600.0);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if spline_len(&hood_base(mid)) < base_len {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// フード（左右 2 枚）。付け線の長さは `base_len`（衿ぐりの半分）。`marks` は前の端からの合印の位置。
pub(crate) fn hood_piece(
    m: &TeeMeasurements,
    base_len: f64,
    marks: &[f64],
    hx: f64,
    ox: f64,
    oy: f64,
) -> Result<Piece, Fail> {
    let b = hood_base_width(base_len);
    if b > m.hood_width + 40.0 {
        return Err(fail(
            "hood_width",
            format!(
                "衿ぐりに比べてフードの奥行きが浅すぎます（奥行きを {:.1} cm 以上にするか、前の衿ぐりを下げる量を減らしてください）",
                (b - 40.0) / 10.0
            ),
        ));
    }
    let o = |p: P| (p.0 + ox, p.1 + oy);
    let ov = |v: &[P]| -> Vec<P> { v.iter().map(|&p| o(p)).collect() };
    let base = hood_base(b);
    let back = hood_back(m, b);
    let hh = m.hood_height;
    let outline = |role: Role, hx: f64| {
        let mut v = Vec::new();
        if hx > 0.0 {
            // 前の端の折り代: 付け線と頭の線を前の端で折り返した向きに延ばす
            let yb = base[1].1 * hx / base[1].0;
            let yt = hh + (back[1].1 - hh) * hx / back[1].0;
            v.push(poly(role, &ov(&[(-hx, yb), (-hx, yt), (0.0, hh)]), 0.0));
        } else {
            v.push(poly(role, &ov(&[(0.0, 0.0), (0.0, hh)]), 0.0));
        }
        v.push(spl(role, &ov(&back), 0.0));
        v.push(spl(role, &ov(&revv(&base)), 0.0));
        if hx > 0.0 {
            let yb = base[1].1 * hx / base[1].0;
            v.push(poly(role, &ov(&[(0.0, 0.0), (-hx, yb)]), 0.0));
        }
        v
    };
    let mut paths = outline(Role::Stitch, 0.0);
    paths.extend(outline(Role::AllowanceBase, hx));
    let w = m.hood_width;
    paths.push(poly(
        Role::Grain,
        &ov(&[(0.35 * w, 0.2 * hh), (0.35 * w, 0.7 * hh)]),
        0.0,
    ));
    let bp: Vec<P> = ov(&geom::spline_points(&base, geom::PER));
    let inner = o((0.5 * b, 80.0));
    for &d in marks {
        paths.extend(notches_on(&bp, d, inner, false, 0.0));
    }
    // 前の端の折り山の印（上と下）
    for y in [0.0, hh] {
        paths.push(poly(Role::Notch, &ov(&[(0.0, y), (5.0, y)]), 0.0));
    }
    Ok(Piece {
        name: "Hood".into(),
        paths,
        labels: vec![Label {
            at: ptp(o((0.5 * w, 0.45 * hh)), 0.0),
            text_en: "HOOD".into(),
            text_ja: "フード（左右対称に 2 枚）".into(),
            height: 8.0,
        }],
        outside: (ox + 0.5 * w, oy + hh + 200.0),
    })
}

/// T シャツの型紙: 前身頃、後ろ身頃、袖、衿ぐりのリブ（フードのときはフード）。
pub fn tee_pieces(m: &TeeMeasurements) -> Result<(Vec<Piece>, TeeInfo), Fail> {
    validate_tee(m)?;
    tee_build(m)
}

/// `tee_pieces` の、欄の範囲の検査をしない形（呼ぶ側が検査する。パーカー hoodie.rs はゆとりなどの範囲が違う）。
/// ラグラン袖は、袖下の側の線を身頃と同じ長さに合わせる（仮の決め T-19）。
pub(crate) fn tee_build(m: &TeeMeasurements) -> Result<(Vec<Piece>, TeeInfo), Fail> {
    tee_build_fit(m, true)
}

/// ラグランの身頃と袖の、脇・袖下の端から衿ぐりまでの縫い線の長さ（袖ぐりの下の部分 + ラグラン線。仮の決め T-19）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaglanSeams {
    pub front: f64,
    pub sleeve_front: f64,
    pub back: f64,
    pub sleeve_back: f64,
}

/// `tee_pieces` などが作ったパーツ（前身頃・後ろ身頃・袖の順）から、ラグランの縫い線の長さを測る。ラグラン袖でなければ `None`。
/// 仕上がり線の並び: 身頃（`body_outline_raglan`）は …、衿ぐり、ラグラン線、袖ぐりの下、脇（腰があれば 2 本）、裾。
/// 袖（`tee_build_fit`・`sleeve_raglan`）は 後ろの袖下、後ろの下の部分、後ろのラグラン線、衿ぐり、肩のダーツ 2 本、
/// 衿ぐり、前のラグラン線、前の下の部分、前の袖下、袖口。
pub fn raglan_seams(m: &TeeMeasurements, pieces: &[Piece]) -> Option<RaglanSeams> {
    if m.raglan < 0.5 || pieces.len() < 3 || pieces[2].name != "TeeSleeve" {
        return None;
    }
    let stitches = |p: &Piece| -> Vec<f64> {
        p.paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .map(|q| geom::length(&geom::sample(q, geom::PER)))
            .collect()
    };
    let body = |p: &Piece, front: bool| -> Option<f64> {
        let s = stitches(p);
        let tail = if half(m, front).hip.is_some() { 3 } else { 2 };
        let n = s.len().checked_sub(tail + 2)?;
        Some(s[n] + s[n + 1])
    };
    let s = stitches(&pieces[2]);
    if s.len() < 10 {
        return None;
    }
    Some(RaglanSeams {
        front: body(&pieces[0], true)?,
        sleeve_front: s[8] + s[7],
        back: body(&pieces[1], false)?,
        sleeve_back: s[1] + s[2],
    })
}

/// `tee_build` の、ラグラン袖の袖下の側の線を身頃と同じ長さに合わせるか（`fit`）を選べる形。
/// `false` は合わせる前の形（仮の決め T-11 だけ。どのアイテムも使わず、テストで比べるために残す）。
pub(crate) fn tee_build_fit(m: &TeeMeasurements, fit: bool) -> Result<(Vec<Piece>, TeeInfo), Fail> {
    let hf = half(m, true);
    let hb = half(m, false);
    let (ahf, nf) = half_lengths(&hf);
    let (ahb, nb) = half_lengths(&hb);
    let hx = m.hem - m.seam_allowance;
    let width = hf.hem.0.max(hf.armpit.0).max(hf.hip.map_or(0.0, |p| p.0));
    let mut pieces = Vec::new();
    let raglan = m.raglan >= 0.5;
    let rgf = raglan_half(&hf);
    let rgb = raglan_half(&hb);
    for (front, h, rg, dx) in [
        (true, &hf, &rgf, 0.0),
        (false, &hb, &rgb, 2.0 * width + 100.0),
    ] {
        let mut paths = if raglan {
            let mut v = body_outline_raglan(h, rg, Role::Stitch, 0.0, dx);
            v.extend(body_outline_raglan(h, rg, Role::AllowanceBase, hx, dx));
            v
        } else {
            let mut v = body_outline(h, Role::Stitch, 0.0, dx);
            v.extend(body_outline(h, Role::AllowanceBase, hx, dx));
            v
        };
        // 地の目線（中心）
        paths.push(poly(
            Role::Grain,
            &[(0.0, -m.below_waist + 40.0), (0.0, h.armpit.1)],
            dx,
        ));
        // ウエストの合印（両脇）
        for s in [1.0, -1.0] {
            paths.push(poly(
                Role::Notch,
                &[(s * h.waist.0, 0.0), (s * (h.waist.0 - 5.0), 0.0)],
                dx,
            ));
        }
        // 衿ぐりの中心の印
        paths.push(poly(
            Role::Notch,
            &[h.center_top, (0.0, h.center_top.1 - 5.0)],
            dx,
        ));
        let inner = (0.0, h.armpit.1);
        if raglan {
            // ラグラン線の中点の合印（前 1 本、後ろ 2 本）
            let rp = geom::spline_points(&rg.rag, geom::PER);
            let rl = geom::length(&rp);
            for s in [1.0, -1.0] {
                let a: Vec<P> = rp.iter().map(|p| (s * p.0, p.1)).collect();
                paths.extend(notches_on(&a, rl / 2.0, inner, !front, dx));
            }
        } else {
            // 袖ぐりの合印（前 1 本、後ろ 2 本）: 脇から袖ぐりの長さの NOTCH_AT
            let arm = geom::spline_points(&[h.armpit, h.under, h.cross, h.sp], geom::PER);
            let ah = geom::length(&arm);
            for s in [1.0, -1.0] {
                let a: Vec<P> = arm.iter().map(|p| (s * p.0, p.1)).collect();
                paths.extend(notches_on(&a, NOTCH_AT * ah, inner, !front, dx));
            }
        }
        let (en, ja, name) = if front {
            ("FRONT", "前身頃", "FrontTee")
        } else {
            ("BACK", "後ろ身頃", "BackTee")
        };
        pieces.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: ptp((0.0, h.armpit.1 * 0.45), dx + 30.0),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 8.0,
            }],
            outside: (dx, h.snp.1 + 200.0),
        });
    }

    // 袖
    // 肩を落とすとき（T-16）: 袖山を落とした量だけ低くし（下限あり）、袖は落とした量だけ短く作る
    // （袖丈の欄は元の肩先から袖口まで）。袖幅は下の合わせ方で、袖ぐりと袖山の長さが同じになるまで広がる
    let sd = m.shoulder_drop;
    let ch0 = TEE_CAP_RATIO * (ahf + ahb);
    let ch = (ch0 - DROP_CAP * sd).max(DROP_CAP_MIN * (ahf + ahb));
    let ck = ch / ch0;
    let l = m.sleeve_length - sd;
    if l - ch < 30.0 {
        return Err(fail(
            "sleeve_length",
            if sd > 0.0 {
                format!(
                    "袖丈が短すぎます（袖山の高さ {:.1} cm + 肩を落とす量 {:.1} cm + 3 cm 以上にしてください）",
                    ch / 10.0,
                    sd / 10.0
                )
            } else {
                format!(
                    "袖丈が短すぎます（袖山の高さ {:.1} cm + 3 cm 以上にしてください）",
                    ch / 10.0
                )
            },
        ));
    }
    let (mut wb, mut wf) = (ahb * 0.9, ahf * 0.9);
    for _ in 0..6 {
        wb = solve_width(ahb, |w| cap_halves(&cap_points(w, wf, ch, l, ck)).0);
        wf = solve_width(ahf, |w| cap_halves(&cap_points(wb, w, ch, l, ck)).1);
    }
    let cap = cap_points(wb, wf, ch, l, ck);
    let (cb, cf) = cap_halves(&cap);
    let half_cuff = m.cuff_width / 2.0;
    if half_cuff > wb.min(wf) - 5.0 {
        return Err(fail(
            "cuff_width",
            format!(
                "袖口が袖幅より広くなります（袖口の一周は {:.1} cm 以下にしてください）",
                2.0 * (wb.min(wf) - 5.0) / 10.0
            ),
        ));
    }
    // 袖山（袖下 → 頂点 → 袖下）の形を、袖の局所座標（袖口が y = 0）で作る
    let top = cap[3];
    let (bu0, fu0) = (cap[0], cap[6]);
    let (bh0, fh0) = ((-half_cuff, 0.0), (half_cuff, 0.0));
    // 曲線の種類つきの点列（true がスプライン）
    let mut upper: Vec<(bool, Vec<P>)> = Vec::new();
    let mut rag_notches: Vec<(Vec<P>, bool)> = Vec::new();
    if raglan {
        let sl = sleeve_raglan(&hf, &hb, &rgf, &rgb, &cap, ahf, ahb, l - ch, fit)?;
        upper.extend(sl.paths);
        rag_notches = sl.notches;
    } else {
        upper.push((true, cap.to_vec()));
    }
    let mut minx = bh0.0.min(bu0.0);
    let mut maxx = fh0.0.max(fu0.0);
    for (_, v) in &upper {
        for p in v {
            minx = minx.min(p.0);
            maxx = maxx.max(p.0);
        }
    }
    let sx = pieces_right(width) + 100.0 - minx;
    let shift = -m.below_waist;
    let s = |p: P| (p.0, p.1 + shift);
    let (bu, fu) = (s(bu0), s(fu0));
    let (bh, fh) = (s(bh0), s(fh0));
    let sleeve_outline = |role: Role, hx: f64| {
        let (bl, fl) = if hx > 0.0 {
            (hem_corner(bu, bh, hx), hem_corner(fu, fh, hx))
        } else {
            (bh, fh)
        };
        let mut v = vec![poly(role, &[bl, bu], sx)];
        for (is_spl, pts) in &upper {
            let q: Vec<P> = pts.iter().map(|&p| s(p)).collect();
            v.push(if *is_spl {
                spl(role, &q, sx)
            } else {
                poly(role, &q, sx)
            });
        }
        v.push(poly(role, &[fu, fl], sx));
        v.push(poly(role, &[fl, bl], sx));
        v
    };
    let mut paths = sleeve_outline(Role::Stitch, 0.0);
    paths.extend(sleeve_outline(Role::AllowanceBase, hx));
    let (g0, g1) = sleeve_grain(l, ch);
    paths.push(poly(Role::Grain, &[s((0.0, g0)), s((0.0, g1))], sx));
    let inner = s((0.0, l - ch - 20.0));
    if raglan {
        for (pts, double) in &rag_notches {
            let q: Vec<P> = pts.iter().map(|&p| s(p)).collect();
            let len = geom::length(&q);
            paths.extend(notches_on(&q, len / 2.0, inner, *double, sx));
        }
    } else {
        // 袖山の頂点の合印と、袖下から測った袖ぐりの合印
        let t = s(top);
        paths.push(poly(Role::Notch, &[t, (t.0, t.1 - 5.0)], sx));
        let capv: Vec<P> = cap.iter().map(|&p| s(p)).collect();
        let capp = geom::spline_points(&capv, geom::PER);
        let top_i = 3 * geom::PER;
        paths.extend(notches_on(&capp[..=top_i], NOTCH_AT * ahb, inner, true, sx));
        let front_half: Vec<P> = capp[top_i..].iter().rev().cloned().collect();
        paths.extend(notches_on(&front_half, NOTCH_AT * ahf, inner, false, sx));
    }
    pieces.push(Piece {
        name: "TeeSleeve".into(),
        paths,
        labels: vec![Label {
            at: ptp(s((0.0, (l - ch) * 0.55)), sx),
            text_en: "SLEEVE".into(),
            text_ja: if raglan {
                "ラグラン袖（右が前）".into()
            } else {
                "袖（右が前）".into()
            },
            height: 8.0,
        }],
        outside: (sx, l + shift + 200.0),
    });
    let sleeve_right = sx + maxx;
    // ラグラン線の長さ（脇・袖下から衿ぐりまで）が身頃と袖で合わないときは作らない（仮の決め T-19）
    if fit
        && let Some(r) = raglan_seams(m, &pieces)
        && ((r.front - r.sleeve_front).abs() > RAGLAN_TOLERANCE
            || (r.back - r.sleeve_back).abs() > RAGLAN_TOLERANCE)
    {
        return Err(fail(
            "raglan",
            format!(
                "ラグラン線の長さが身頃と袖で合いません（前 {:.1}・{:.1} cm、後ろ {:.1}・{:.1} cm）。袖ぐりを下げる量かゆとりを見直してください",
                r.front / 10.0,
                r.sleeve_front / 10.0,
                r.back / 10.0,
                r.sleeve_back / 10.0
            ),
        ));
    }

    if m.hood >= 0.5 {
        // フードの付け線の合印: 前中心から、肩（ラグランなら前後のラグラン線と肩ダーツ）
        let marks = if raglan {
            vec![nf - rgf.sleeve_neck, nf, nf + rgb.sleeve_neck]
        } else {
            vec![nf]
        };
        let ox = sleeve_right + 100.0;
        pieces.push(hood_piece(m, nf + nb, &marks, hx, ox, shift)?);
        let nl = 2.0 * (nf + nb);
        return Ok((
            pieces,
            TeeInfo {
                armhole_front: ahf,
                armhole_back: ahb,
                cap_front: cf,
                cap_back: cb,
                cap_height: ch,
                neckline: nl,
                rib_length: 0.0,
            },
        ));
    }

    // 衿ぐりのリブ
    let nl = 2.0 * (nf + nb);
    let rl = nl * m.rib_ratio;
    let rw = 2.0 * m.rib_width;
    let y0 = -m.below_waist - m.hem - 2.0 * m.seam_allowance - 60.0 - rw;
    let x0 = -width;
    pieces.push(rib_piece(
        "NeckRib",
        "NECK RIB",
        "衿ぐりのリブ（二つ折りの輪）",
        rl,
        rw,
        (x0, y0),
        &[0.25, 0.5, 0.75],
    ));
    Ok((
        pieces,
        TeeInfo {
            armhole_front: ahf,
            armhole_back: ahb,
            cap_front: cf,
            cap_back: cb,
            cap_height: ch,
            neckline: nl,
            rib_length: rl,
        },
    ))
}

/// 後ろ身頃の右端の x。
fn pieces_right(width: f64) -> f64 {
    2.0 * width + 100.0 + width
}

/// リブ（二つ折りの輪の帯）のパーツ: 長さ rl・幅 rw（二つ折り前）の長方形を (x0, y0) から。
/// 折り山の印は両端の中央、marks は長さに対する割合の位置に両方の端へ印（衿ぐり・袖ぐりに合わせる）。
pub fn rib_piece(
    name: &str,
    en: &str,
    ja: &str,
    rl: f64,
    rw: f64,
    (x0, y0): (f64, f64),
    marks: &[f64],
) -> Piece {
    let r = |x: f64, y: f64| (x0 + x, y0 + y);
    let rect = [r(0.0, 0.0), r(0.0, rw), r(rl, rw), r(rl, 0.0), r(0.0, 0.0)];
    let mut paths = vec![
        poly(Role::Stitch, &rect, 0.0),
        poly(Role::AllowanceBase, &rect, 0.0),
    ];
    paths.push(poly(
        Role::Grain,
        &[r(rl * 0.1, rw * 0.2), r(rl * 0.1, rw * 0.8)],
        0.0,
    ));
    // 折り山（両端の中央）と、衿ぐりに合わせる四つ割りの印（両方の端）
    paths.push(poly(
        Role::Notch,
        &[r(0.0, rw / 2.0), r(5.0, rw / 2.0)],
        0.0,
    ));
    paths.push(poly(
        Role::Notch,
        &[r(rl, rw / 2.0), r(rl - 5.0, rw / 2.0)],
        0.0,
    ));
    for &k in marks {
        paths.push(poly(Role::Notch, &[r(rl * k, 0.0), r(rl * k, 5.0)], 0.0));
        paths.push(poly(
            Role::Notch,
            &[r(rl * k, rw), r(rl * k, rw - 5.0)],
            0.0,
        ));
    }
    Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: ptp(r(rl / 2.0, rw / 2.0 + 3.0), 0.0),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 6.0,
        }],
        outside: (x0 + rl / 2.0, y0 - 100.0),
    }
}

#[cfg(test)]
#[path = "tee_tests.rs"]
mod tests;
