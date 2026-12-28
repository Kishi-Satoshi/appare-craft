//! レギンス・スパッツ（よく伸びるニットで作る、体に沿うパンツ。仮の決め Y-01〜Y-20）。
//!
//! 独自の式の数値の製図。パンツ（pants.rs）の前後 2 枚の形は使わない:
//! - パーツは 1 つ（左右対称に 2 枚裁つ）。脇の縫い目はなく、縫うのは股下と股ぐりだけ（Y-02）
//! - 幅は体より小さく作る（仕上がり ÷ 体 = 0.9 が既定。生地が伸びて体に沿う。Y-03）
//! - 脚の形は、股・膝・くるぶしの 3 つの高さの一周（ヒップと股下から決める）を結んだ線で、
//!   「丈」の高さで切った所が裾になる（裾の一周を欄で決めることもできる。Y-05・Y-06）
//! - 股下の線は、前側と後ろ側が脚の中心線で左右対称（同じ長さ。Y-07）
//! - ウエストは上の辺を折り返してゴム通しにする（Y-08）
//!
//! ひも・ボタン・金具・ファスナー・リブは使わない。子どもの号で外す欄はない（Y-13）。
//!
//! 座標は mm、裾が y = 0、上が +y。脇の位置（縫い目はない）が x = 0、前が +x、後ろが −x。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 仕上がり ÷ 体の寸法の既定と範囲（Y-03）。
pub const FIT: f64 = 0.9;
pub const FIT_RANGE: (f64, f64) = (0.75, 1.0);
/// 股ぐりの幅（前・後ろ）÷ 仕上がりのヒップ（Y-04）。
pub const FRONT_EXT: f64 = 0.04;
pub const BACK_EXT: f64 = 0.085;
/// 股ぐりのカーブが中心線から離れる高さ ÷ 股上（前・後ろ）と、角からカーブの点までの寄り ÷ 股ぐりの幅（Y-04）。
pub const FRONT_CURVE: f64 = 0.45;
pub const BACK_CURVE: f64 = 0.40;
pub const FRONT_DIAG: f64 = 0.4;
pub const BACK_DIAG: f64 = 0.33;
/// 後ろ中心の上がり・前中心の下がり ÷ 股上（5 mm 単位。Y-04）。
pub const BACK_RISE: f64 = 0.1;
pub const FRONT_DROP: f64 = 0.04;
/// 上の辺を中心線で内へ寄せる量（前 + 後ろ）÷ 仕上がりのヒップと、そのうち後ろの分（Y-08）。
pub const WAIST_IN: f64 = 0.042;
pub const WAIST_IN_BACK: f64 = 0.7;
/// 膝の高さ = 股から 股下 × これ だけ下、膝の一周 ÷ 仕上がりのヒップ（Y-05）。
pub const KNEE_DROP: f64 = 0.45;
pub const KNEE_RATIO: f64 = 0.39;
/// くるぶしの上の一周（体）= ヒップ × `ANKLE_K` + `ANKLE_BASE`（mm。仕上がりはこれ × 仕上がり ÷ 体、5 mm 単位。Y-05）。
pub const ANKLE_K: f64 = 0.16;
pub const ANKLE_BASE: f64 = 65.0;
/// 膝の点を線に入れるのは、裾が膝よりこれ以上下のとき（mm、Y-06）。
pub const KNEE_GAP: f64 = 30.0;
/// 股下（股から裾まで、縦）の下限（mm、Y-06）。
pub const INSEAM_MIN: f64 = 30.0;
/// ゴムの長さ ÷ ウエスト（重ねは別。パンツ・ジョガーパンツと同じ、Y-08）。
pub const ELASTIC_RATIO: f64 = 0.9;
/// ゴム通しの折り代 = ゴムの幅 + これ（mm、Y-08）。
pub const CASING_EXTRA: f64 = 10.0;
/// かかとの一周の目安 = ヒップ × 0.25 + 8 cm（ジョガーパンツ G-06 と同じ）と、はくときに伸ばす倍率の目安の上限（Y-09）。
pub const HEEL_RATIO: f64 = 0.25;
pub const HEEL_BASE: f64 = 80.0;
pub const STRETCH_MAX: f64 = 1.7;
/// 範囲（mm、Y-01）。
pub const WAIST_RANGE: (f64, f64) = (400.0, 1300.0);
pub const HIP_RANGE: (f64, f64) = (450.0, 1500.0);
pub const CROTCH_RANGE: (f64, f64) = (150.0, 400.0);
pub const INSEAM_RANGE: (f64, f64) = (250.0, 950.0);
pub const ELASTIC_RANGE: (f64, f64) = (15.0, 40.0);
pub const HEM_MIN: f64 = 100.0;
pub const HEM_FOLD_MAX: f64 = 40.0;
/// 子どもの号の値（Y-12）: 股下 = パンツ丈 − 股上 − これ、丈 = 股上 + 股下 − `ABOVE_ANKLE`（大人の既定も同じ）。
pub const KID_FLOOR: f64 = 40.0;
pub const ABOVE_ANKLE: f64 = 10.0;

/// レギンスの採寸値と設定（mm、fit は比）。
#[derive(Debug, Clone, PartialEq)]
pub struct LeggingsMeasurements {
    pub waist: f64,
    pub hip: f64,
    pub crotch_depth: f64,
    /// 股下（体の寸法。股からくるぶしまで）。
    pub inseam: f64,
    pub seam_allowance: f64,
    /// 裾の折り代。
    pub hem_allowance: f64,
    /// 丈（ウエストから裾まで、脇で）。
    pub length: f64,
    /// 仕上がり ÷ 体の寸法。
    pub fit: f64,
    /// 裾の一周（0 で、脚の形のまま）。
    pub hem: f64,
    /// ウエストのゴムの幅。
    pub elastic: f64,
}

impl Default for LeggingsMeasurements {
    fn default() -> Self {
        LeggingsMeasurements {
            waist: 640.0,
            hip: 910.0,
            crotch_depth: 260.0,
            inseam: 650.0,
            seam_allowance: 10.0,
            hem_allowance: 20.0,
            length: 900.0,
            fit: FIT,
            hem: 0.0,
            elastic: 25.0,
        }
    }
}

impl LeggingsMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 6] {
        [
            ("waist", self.waist, "ウエスト"),
            ("hip", self.hip, "ヒップ"),
            ("crotch_depth", self.crotch_depth, "股上"),
            ("inseam", self.inseam, "股下（股からくるぶしまで）"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            (
                "leggings_length",
                self.length,
                "丈（ウエストから裾まで、脇で）",
            ),
            (
                "leggings_fit",
                self.fit,
                "仕上がり ÷ 体の寸法（生地の伸びに合わせて小さく作る割合）",
            ),
            ("leggings_hem", self.hem, "裾の一周（0 で、脚の形のまま）"),
            ("leggings_elastic", self.elastic, "ウエストのゴムの幅"),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 10] {
        [
            ("waist", &mut self.waist),
            ("hip", &mut self.hip),
            ("crotch_depth", &mut self.crotch_depth),
            ("inseam", &mut self.inseam),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("leggings_length", &mut self.length),
            ("leggings_fit", &mut self.fit),
            ("leggings_hem", &mut self.hem),
            ("leggings_elastic", &mut self.elastic),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 子どもの号の値（mm、5 mm 単位。Y-12）: 股下（体）と、足首までの丈。
pub fn kid_inseam(pants_length: f64, crotch_depth: f64) -> f64 {
    round5(pants_length - crotch_depth - KID_FLOOR)
}
pub fn kid_length(pants_length: f64, crotch_depth: f64) -> f64 {
    round5(crotch_depth + kid_inseam(pants_length, crotch_depth) - ABOVE_ANKLE)
}

/// ウエストのゴムの長さの目安（重ねは別。mm、Y-08）。
pub fn elastic_length(m: &LeggingsMeasurements) -> f64 {
    round5(ELASTIC_RATIO * m.waist)
}

/// くるぶしの上の一周（仕上がり、mm。Y-05）。
pub fn ankle_round(m: &LeggingsMeasurements) -> f64 {
    round5(m.fit * (ANKLE_K * m.hip + ANKLE_BASE))
}

/// かかとの一周の目安（mm、Y-09）。
pub fn heel_round(m: &LeggingsMeasurements) -> f64 {
    HEEL_RATIO * m.hip + HEEL_BASE
}

/// 製図の骨組み。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 仕上がりのヒップ ÷ 4、股ぐりの幅（前・後ろ）。
    a: f64,
    ef: f64,
    eb: f64,
    /// 脚の中心線の x、股の高さの脚の幅の半分。
    xc: f64,
    hc: f64,
    /// 股の高さ（裾から）とウエストの脇の高さ。
    yc: f64,
    yw: f64,
    /// 上の辺の端: 前中心・後ろ中心で内へ寄せる量と、前の下がり・後ろの上がり。
    cfi: f64,
    cbi: f64,
    drop: f64,
    rise: f64,
    /// 膝の点（あれば）: 高さと、幅の半分。
    knee: Option<(f64, f64)>,
    /// 裾の幅の半分。
    hh: f64,
}

/// 股から `d` だけ下の、脚の形の一周（mm、Y-05）: 股 → 膝 → くるぶしを直線で結ぶ。
fn leg_round(m: &LeggingsMeasurements, d: f64) -> f64 {
    let hf = m.fit * m.hip;
    let top = hf * (0.5 + FRONT_EXT + BACK_EXT);
    let (kd, knee, ankle) = (KNEE_DROP * m.inseam, KNEE_RATIO * hf, ankle_round(m));
    if d <= kd {
        top + (knee - top) * d / kd
    } else {
        knee + (ankle - knee) * ((d - kd) / (m.inseam - kd)).min(1.0)
    }
}

/// 裾の一周（仕上がり、mm。Y-06）: 欄が 0 なら、脚の形を丈の高さで切った所（5 mm 単位）。
pub fn hem_round(m: &LeggingsMeasurements) -> f64 {
    if m.hem > 0.0 {
        m.hem
    } else {
        round5(leg_round(m, m.length - m.crotch_depth))
    }
}

fn frame(m: &LeggingsMeasurements) -> Frame {
    let hf = m.fit * m.hip;
    let (a, ef, eb) = (hf / 4.0, FRONT_EXT * hf, BACK_EXT * hf);
    let hc = a + (ef + eb) / 2.0;
    let yc = m.length - m.crotch_depth;
    // 上の辺: ゴムの長さより短くならないように、内へ寄せる量を減らす（Y-08）
    let inset = (WAIST_IN * hf)
        .min(2.0 * a - elastic_length(m) / 2.0)
        .max(0.0);
    let hh = hem_round(m) / 2.0;
    let kd = KNEE_DROP * m.inseam;
    let knee = (yc > kd + KNEE_GAP).then(|| {
        let line = hc + (hh - hc) * kd / yc;
        // 膝より広い裾を欄で決めたときは、膝から下をまっすぐにする（膝でくびれさせない）
        (yc - kd, (KNEE_RATIO * hf / 2.0).max(hh).min(line))
    });
    Frame {
        a,
        ef,
        eb,
        xc: (ef - eb) / 2.0,
        hc,
        yc,
        yw: m.length,
        cfi: (1.0 - WAIST_IN_BACK) * inset,
        cbi: WAIST_IN_BACK * inset,
        drop: round5(FRONT_DROP * m.crotch_depth),
        rise: round5(BACK_RISE * m.crotch_depth),
        knee,
        hh,
    }
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// 股下の線の点（股 → 裾）。`s` は +1 が前側、−1 が後ろ側（脚の中心線で左右対称）。
fn inseam_points(f: &Frame, s: f64) -> Vec<P> {
    let mut v = vec![(f.xc + s * f.hc, f.yc)];
    if let Some((y, h)) = f.knee {
        v.push((f.xc + s * h, y));
    }
    v.push((f.xc + s * f.hh, 0.0));
    v
}

fn mid(p: P, q: P) -> P {
    ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0)
}

/// 股ぐりの線の点（上の辺の端 → まっすぐな所のまん中 → カーブの始まり → カーブの点 → 股）: 前と後ろ（Y-04）。
fn front_crotch(m: &LeggingsMeasurements, f: &Frame) -> Vec<P> {
    let d = FRONT_DIAG * f.ef;
    let (top, start) = (
        (f.a - f.cfi, f.yw - f.drop),
        (f.a, f.yc + FRONT_CURVE * m.crotch_depth),
    );
    vec![
        top,
        mid(top, start),
        start,
        (f.a + d, f.yc + d),
        (f.a + f.ef, f.yc),
    ]
}
fn back_crotch(m: &LeggingsMeasurements, f: &Frame) -> Vec<P> {
    let d = BACK_DIAG * f.eb;
    let (top, start) = (
        (-(f.a - f.cbi), f.yw + f.rise),
        (-f.a, f.yc + BACK_CURVE * m.crotch_depth),
    );
    vec![
        top,
        mid(top, start),
        start,
        (-f.a - d, f.yc + d),
        (-f.a - f.eb, f.yc),
    ]
}

/// 上の辺の点（後ろ中心 → 脇の位置 → 前中心）。
fn waist_points(f: &Frame) -> Vec<P> {
    vec![
        (-(f.a - f.cbi), f.yw + f.rise),
        (0.0, f.yw),
        (f.a - f.cfi, f.yw - f.drop),
    ]
}

/// 上の辺の一周（左右 2 枚を縫い合わせた長さ、出来上がり線。mm、Y-08）。
pub fn waist_edge(m: &LeggingsMeasurements) -> f64 {
    2.0 * spline_len(&waist_points(&frame(m)))
}

/// はくときに生地を伸ばす倍率の目安: ウエスト（ヒップ ÷ 上の辺の一周）と、裾（かかとの一周 ÷ 裾の一周）。Y-09。
pub fn stretch_need(m: &LeggingsMeasurements) -> (f64, f64) {
    (m.hip / waist_edge(m), heel_round(m) / hem_round(m))
}

/// 値を確かめる。
pub fn validate_leggings(m: &LeggingsMeasurements) -> Result<(), Fail> {
    let all = m.body_fields().into_iter().chain(m.style_fields());
    for (name, v, ja) in all {
        let ja = ja.split('（').next().unwrap_or(ja);
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        if v < 0.0 || (v == 0.0 && name != "leggings_hem") {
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
    range("hip", m.hip, "ヒップ", HIP_RANGE)?;
    range("crotch_depth", m.crotch_depth, "股上", CROTCH_RANGE)?;
    range("inseam", m.inseam, "股下", INSEAM_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 15.0))?;
    if m.hem_allowance < m.seam_allowance || m.hem_allowance > HEM_FOLD_MAX {
        return Err(fail(
            "hem_allowance",
            format!(
                "裾の折り代は縫い代以上、{} cm 以下にしてください",
                cm(HEM_FOLD_MAX)
            ),
        ));
    }
    if !(FIT_RANGE.0..=FIT_RANGE.1).contains(&m.fit) {
        return Err(fail(
            "leggings_fit",
            format!(
                "仕上がり ÷ 体の寸法は {}〜{} にしてください（1 は体と同じ大きさ。伸びにくい生地ほど 1 に近く）",
                FIT_RANGE.0, FIT_RANGE.1
            ),
        ));
    }
    range(
        "leggings_elastic",
        m.elastic,
        "ウエストのゴムの幅",
        ELASTIC_RANGE,
    )?;
    let (lo, hi) = (m.crotch_depth + INSEAM_MIN, m.crotch_depth + m.inseam);
    if m.length < lo || m.length > hi {
        return Err(fail(
            "leggings_length",
            format!(
                "丈は {}〜{} cm にしてください（股上 + {} cm から、股上 + 股下 = くるぶしまで）",
                cm(lo),
                cm(hi),
                cm(INSEAM_MIN)
            ),
        ));
    }
    let hf = m.fit * m.hip;
    if hf < elastic_length(m) {
        return Err(fail(
            "leggings_fit",
            format!(
                "仕上がりのヒップ {:.1} cm が、ウエストのゴムの長さ {} cm（ウエスト × {ELASTIC_RATIO}）より小さくなります（仕上がり ÷ 体の寸法を大きくするか、ウエストとヒップを確かめてください）",
                hf / 10.0,
                cm(elastic_length(m))
            ),
        ));
    }
    if m.hem != 0.0 {
        let top = (2.0 * frame(m).hc).floor();
        if m.hem < HEM_MIN || m.hem > top {
            return Err(fail(
                "leggings_hem",
                format!(
                    "裾の一周は 0（脚の形のまま）か、{}〜{} cm にしてください（股の高さの脚の幅まで）",
                    cm(HEM_MIN),
                    cm(top)
                ),
            ));
        }
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_leggings(m: &LeggingsMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    let (_, hem) = stretch_need(m);
    if hem > STRETCH_MAX {
        w.push(fail(
            if m.hem > 0.0 {
                "leggings_hem"
            } else {
                "leggings_fit"
            },
            format!(
                "裾の一周 {:.1} cm は、かかと（目安 {:.1} cm）を通すのに {:.1} 倍に伸ばすことになります。{STRETCH_MAX} 倍より伸びる生地でなければ、{}",
                hem_round(m) / 10.0,
                heel_round(m) / 10.0,
                hem,
                if m.hem > 0.0 {
                    "裾の一周を大きくしてください"
                } else {
                    "仕上がり ÷ 体の寸法を大きくしてください"
                }
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。使わないものは 0。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeggingsInfo {
    /// 仕上がりのヒップ・太もも（股の高さの脚の一周）・膝（膝の点がなければ 0）・裾の一周。
    pub hip_round: f64,
    pub thigh: f64,
    pub knee: f64,
    pub hem: f64,
    /// 上の辺の一周・ゴムの長さの目安・ゴム通しの折り代。
    pub waist_edge: f64,
    pub elastic: f64,
    pub casing: f64,
    /// 股下の線（前側・後ろ側で同じ）、股ぐりの線（前・後ろ）の長さ。
    pub inseam: f64,
    pub crotch_front: f64,
    pub crotch_back: f64,
    /// 丈（脇で）と、股から裾までの縦の長さ。
    pub length: f64,
    pub leg: f64,
    /// はくときに伸ばす倍率の目安（ウエスト・裾）。
    pub pull_waist: f64,
    pub pull_hem: f64,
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
    if v.len() < 3 {
        return poly(role, v);
    }
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| pt(p)).collect(),
        },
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

fn rev(mut v: Vec<P>) -> Vec<P> {
    v.reverse();
    v
}

/// 輪郭（後ろ側の股下 0 → 後ろの股ぐり 1 → 上の辺 2 → 前の股ぐり 3 → 前側の股下 4 → 裾 5）。
/// `wx` はゴム通しの折り代、`hx` は裾の折り代から、縫い代を引いた分（縫い代の元線だけ。折り返したときに
/// 股ぐり・股下の線に沿うよう、上の辺・裾の線で折り返した向きに伸ばす）。
fn outline(m: &LeggingsMeasurements, f: &Frame, role: Role, wx: f64, hx: f64) -> Vec<Path> {
    let (fi, bi) = (inseam_points(f, 1.0), inseam_points(f, -1.0));
    let (fc, bc) = (front_crotch(m, f), back_crotch(m, f));
    let waist = waist_points(f);
    let (hem_f, hem_b) = (fi[fi.len() - 1], bi[bi.len() - 1]);
    let top = if wx > 1e-9 {
        // 中心線は上へ行くほど内へ寄る。折り返す分は、同じ傾きで外へ戻す
        let sf = f.cfi / (fc[0].1 - fc[2].1);
        let sb = f.cbi / (bc[0].1 - bc[2].1);
        let mut v = vec![waist[0], (waist[0].0 - sb * wx, waist[0].1 + wx)];
        let mid = geom::spline_points(&waist, geom::PER);
        v.extend(mid[1..mid.len() - 1].iter().map(|&(x, y)| (x, y + wx)));
        v.push((waist[2].0 + sf * wx, waist[2].1 + wx));
        v.push(waist[2]);
        poly(role, &v)
    } else {
        spline(role, &waist)
    };
    let hem = if hx > 1e-9 {
        // 股下の線は下へ行くほど細くなる。折り返す分は、同じ傾きで広げる
        let prev = fi[fi.len() - 2];
        let t = (prev.0 - hem_f.0) / prev.1;
        let d = t * hx;
        poly(
            role,
            &[hem_f, (hem_f.0 + d, -hx), (hem_b.0 - d, -hx), hem_b],
        )
    } else {
        poly(role, &[hem_f, hem_b])
    };
    vec![
        spline(role, &rev(bi)),
        spline(role, &rev(bc)),
        top,
        spline(role, &fc),
        spline(role, &fi),
        hem,
    ]
}

/// レギンスの型紙: 脚のパーツ 1 つ（左右対称に 2 枚裁つ。Y-02）。
pub fn leggings_pieces(m: &LeggingsMeasurements) -> Result<(Vec<Piece>, LeggingsInfo), Fail> {
    validate_leggings(m)?;
    let f = frame(m);
    let seam = m.seam_allowance;
    let casing = m.elastic + CASING_EXTRA;
    let (wx, hx) = (casing - seam, m.hem_allowance - seam);
    let mut paths = outline(m, &f, Role::Stitch, 0.0, 0.0);
    paths.extend(outline(m, &f, Role::AllowanceBase, wx, hx));
    // 地の目線: 脚の中心線
    let gl = 0.3 * f.yw;
    paths.push(poly(
        Role::Grain,
        &[(f.xc, f.yw / 2.0 - gl), (f.xc, f.yw / 2.0 + gl)],
    ));
    // 合印: 上の辺の脇の位置、裾の中心、股ぐりのカーブの始まり（前は 1 つ、後ろは 2 つ）
    paths.push(notch((0.0, f.yw), (0.0, -1.0)));
    paths.push(notch((f.xc, 0.0), (0.0, 1.0)));
    let (fc, bc) = (front_crotch(m, &f), back_crotch(m, &f));
    paths.push(notch(fc[2], (-1.0, 0.0)));
    paths.push(notch(bc[2], (1.0, 0.0)));
    // 2 つめは、まっすぐな所を 1 cm 上へ
    let up = 10.0 / (bc[0].0 - bc[2].0).hypot(bc[0].1 - bc[2].1);
    paths.push(notch(
        (
            bc[2].0 + up * (bc[0].0 - bc[2].0),
            bc[2].1 + up * (bc[0].1 - bc[2].1),
        ),
        (1.0, 0.0),
    ));
    let piece = Piece {
        name: "LeggingsLeg".into(),
        paths,
        labels: vec![Label {
            at: pt((f.xc, f.yc - 30.0f64.min(f.yc / 2.0))),
            text_en: "LEGGINGS LEG".into(),
            text_ja: "レギンス（左右対称に 2 枚）".into(),
            height: 8.0,
        }],
        outside: (f.xc, -hx - 100.0),
    };
    let (pull_waist, pull_hem) = stretch_need(m);
    let info = LeggingsInfo {
        hip_round: 4.0 * f.a,
        thigh: 2.0 * f.hc,
        knee: f.knee.map_or(0.0, |(_, h)| 2.0 * h),
        hem: 2.0 * f.hh,
        waist_edge: waist_edge(m),
        elastic: elastic_length(m),
        casing,
        inseam: spline_len(&inseam_points(&f, 1.0)),
        crotch_front: spline_len(&fc),
        crotch_back: spline_len(&bc),
        length: m.length,
        leg: f.yc,
        pull_waist,
        pull_hem,
    };
    Ok((vec![piece], info))
}

#[cfg(test)]
#[path = "leggings_tests.rs"]
mod tests;
