//! かぼちゃパンツ・ブルマ（織物で作る、ウエストと裾をゴムで絞る短いパンツ。ベビーと子ども。仮の決め BL-01〜BL-20）。
//!
//! 独自の式の数値の製図。パンツ（pants.rs）の前後 2 枚の形は使わない:
//! - パーツは 1 つ（左右対称に 2 枚裁つ）。脇の縫い目はなく、縫うのは股下と股ぐりだけ（BL-02）
//! - 幅は体よりずっと大きく作る（仕上がりのヒップ = ヒップ + ゆとり。おむつの分とふくらみ。BL-03）
//! - 股上は、体の股上に「股上に足す量」（おむつの厚みとふくらみの分）を足す（BL-04）
//! - 股下の線は、前側と後ろ側が脚の中心線で左右対称（同じ長さ。BL-06）
//! - ウエストと裾は、折り返してゴム通しにする（BL-07・BL-08）
//!
//! ひも・ボタン・スナップ・金具・ファスナー・リボンは使わない。ベビー・子どもの号で外す欄はない（BL-13）。
//!
//! 座標は mm、裾が y = 0、上が +y。脇の位置（縫い目はない）が x = 0、前が +x、後ろが −x。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 股ぐりの幅（前・後ろ）÷ 仕上がりのヒップ（BL-05）。
pub const FRONT_EXT: f64 = 0.055;
pub const BACK_EXT: f64 = 0.095;
/// 股ぐりのカーブが中心線から離れる高さ ÷ 型紙の股上（前・後ろ）と、角からカーブの点までの寄り ÷ 股ぐりの幅（BL-05）。
pub const FRONT_CURVE: f64 = 0.42;
pub const BACK_CURVE: f64 = 0.38;
pub const FRONT_DIAG: f64 = 0.4;
pub const BACK_DIAG: f64 = 0.36;
/// 後ろ中心の上がり・前中心の下がり ÷ 型紙の股上（5 mm 単位。BL-04）。
pub const BACK_RISE: f64 = 0.1;
pub const FRONT_DROP: f64 = 0.04;
/// 股下の線が、裾へ向かって内へ寄る量 ÷ 股下（BL-06）。
pub const LEG_IN: f64 = 0.3;
/// ウエストのゴムの長さ ÷ ウエスト（重ねは別。BL-07）。
pub const ELASTIC_RATIO: f64 = 0.9;
/// ウエストのゴム通しの折り代 = ゴムの幅 + これ（三つ折りの 1 cm + ゴムのゆるみ 0.5 cm。mm、BL-07）。
pub const CASING_EXTRA: f64 = 15.0;
/// 裾のゴム通しの折り代（三つ折り。6〜8 mm 幅のゴム用。mm、BL-08）。
pub const HEM_FOLD: f64 = 20.0;
/// 裾のゴムの長さの目安（片脚）= ヒップ × `LEG_ELASTIC_K` + `LEG_ELASTIC_BASE`（mm、5 mm 単位。重ねは別。BL-08）。
pub const LEG_ELASTIC_K: f64 = 0.55;
pub const LEG_ELASTIC_BASE: f64 = 15.0;
/// 裾の一周は、裾のゴムの長さよりこれ以上大きくする（mm、BL-10）。
pub const HEM_MARGIN: f64 = 20.0;
/// 上の辺の一周は、ウエストよりこれ以上大きくする（おなかを通す。mm、BL-10）。
pub const WAIST_MARGIN: f64 = 40.0;
/// 号の表の値（BL-12）: ヒップのゆとり = ヒップ × これ（ベビー・子ども。5 mm 単位）。
pub const BABY_EASE_K: f64 = 0.5;
pub const KID_EASE_K: f64 = 0.4;
/// 号の表の値（BL-12）: 股上に足す量（ベビーはおむつの分を含む・子ども。mm）。
pub const BABY_RISE_ADD: f64 = 50.0;
pub const KID_RISE_ADD: f64 = 30.0;
/// 号の表の値（BL-12）: 股下 = 身長 × これ（5 mm 単位）。
pub const INSEAM_K: f64 = 0.05;
/// 注意の境（BL-09）: ゆとりがヒップ × これ より小さい、股上に足す量がこれより小さい（mm）、裾の一周 ÷ 裾のゴム がこれより大きい。
pub const EASE_SOFT: f64 = 0.25;
pub const RISE_SOFT: f64 = 20.0;
pub const HEM_GATHER_MAX: f64 = 2.2;
/// 範囲（mm、BL-01）。
pub const WAIST_RANGE: (f64, f64) = (300.0, 800.0);
pub const HIP_RANGE: (f64, f64) = (300.0, 1000.0);
pub const CROTCH_RANGE: (f64, f64) = (100.0, 300.0);
pub const EASE_RANGE: (f64, f64) = (80.0, 400.0);
pub const RISE_ADD_RANGE: (f64, f64) = (0.0, 100.0);
pub const INSEAM_RANGE: (f64, f64) = (10.0, 120.0);
pub const ELASTIC_RANGE: (f64, f64) = (10.0, 30.0);

/// かぼちゃパンツの採寸値と設定（mm）。既定はベビー 80 の行の値（BL-12）。
#[derive(Debug, Clone, PartialEq)]
pub struct BloomersMeasurements {
    pub waist: f64,
    pub hip: f64,
    /// 股上（体の寸法。おむつの分は入れない）。
    pub crotch_depth: f64,
    pub seam_allowance: f64,
    /// ヒップのゆとり（おむつの分とふくらみ）。
    pub ease: f64,
    /// 股上に足す量（おむつの厚みとふくらみ）。
    pub rise_add: f64,
    /// 股下（股から裾まで、縦に）。
    pub inseam: f64,
    /// ウエストのゴムの幅。
    pub elastic: f64,
}

impl Default for BloomersMeasurements {
    fn default() -> Self {
        BloomersMeasurements {
            waist: 450.0,
            hip: 470.0,
            crotch_depth: 155.0,
            seam_allowance: 10.0,
            ease: 235.0,
            rise_add: 50.0,
            inseam: 40.0,
            elastic: 15.0,
        }
    }
}

impl BloomersMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            ("waist", self.waist, "ウエスト"),
            ("hip", self.hip, "ヒップ"),
            ("crotch_depth", self.crotch_depth, "股上"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            (
                "bloomers_ease",
                self.ease,
                "ヒップのゆとり（おむつの分とふくらみ）",
            ),
            (
                "bloomers_rise",
                self.rise_add,
                "股上に足す量（おむつの厚みとふくらみの分）",
            ),
            ("bloomers_inseam", self.inseam, "股下（股から裾まで、縦に）"),
            ("bloomers_elastic", self.elastic, "ウエストのゴムの幅"),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 8] {
        [
            ("waist", &mut self.waist),
            ("hip", &mut self.hip),
            ("crotch_depth", &mut self.crotch_depth),
            ("seam_allowance", &mut self.seam_allowance),
            ("bloomers_ease", &mut self.ease),
            ("bloomers_rise", &mut self.rise_add),
            ("bloomers_inseam", &mut self.inseam),
            ("bloomers_elastic", &mut self.elastic),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。BL-12）: ヒップのゆとり（ベビーはおむつの分を含む）。
pub fn ease_for(hip: f64, baby: bool) -> f64 {
    round5(if baby { BABY_EASE_K } else { KID_EASE_K } * hip)
}
/// 号の表の値（mm。BL-12）: 股上に足す量。
pub fn rise_add_for(baby: bool) -> f64 {
    if baby { BABY_RISE_ADD } else { KID_RISE_ADD }
}
/// 号の表の値（mm、5 mm 単位。BL-12）: 股下。`height` は身長（mm）。
pub fn inseam_for(height: f64) -> f64 {
    round5(INSEAM_K * height)
}

/// 仕上がりのヒップ（mm、BL-03）。上の辺の一周（伸ばしたとき）も同じ。
pub fn hip_round(m: &BloomersMeasurements) -> f64 {
    m.hip + m.ease
}

/// 型紙の股上（脇の位置で、股からウエストの線まで。mm、BL-04）。
pub fn rise(m: &BloomersMeasurements) -> f64 {
    m.crotch_depth + m.rise_add
}

/// ウエストのゴムの長さの目安（重ねは別。mm、BL-07）。
pub fn elastic_length(m: &BloomersMeasurements) -> f64 {
    round5(ELASTIC_RATIO * m.waist)
}

/// 裾のゴムの長さの目安（片脚。重ねは別。mm、BL-08）。
pub fn leg_elastic(m: &BloomersMeasurements) -> f64 {
    round5(LEG_ELASTIC_K * m.hip + LEG_ELASTIC_BASE)
}

/// 製図の骨組み。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 仕上がりのヒップ ÷ 4、股ぐりの幅（前・後ろ）。
    a: f64,
    ef: f64,
    eb: f64,
    /// 脚の中心線の x、股の高さの脚の幅の半分、裾の幅の半分。
    xc: f64,
    hc: f64,
    hh: f64,
    /// 股の高さ（裾から）とウエストの脇の高さ、型紙の股上。
    yc: f64,
    yw: f64,
    d: f64,
    /// 前中心の下がり・後ろ中心の上がり。
    drop: f64,
    up: f64,
}

fn frame(m: &BloomersMeasurements) -> Frame {
    let h = hip_round(m);
    let (a, ef, eb) = (h / 4.0, FRONT_EXT * h, BACK_EXT * h);
    let hc = a + (ef + eb) / 2.0;
    let d = rise(m);
    Frame {
        a,
        ef,
        eb,
        xc: (ef - eb) / 2.0,
        hc,
        hh: hc - LEG_IN * m.inseam,
        yc: m.inseam,
        yw: m.inseam + d,
        d,
        drop: round5(FRONT_DROP * d),
        up: round5(BACK_RISE * d),
    }
}

/// 裾の一周（片脚。仕上がり、ゴムで縮める前。mm、BL-06）。
pub fn hem_round(m: &BloomersMeasurements) -> f64 {
    2.0 * frame(m).hh
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// 股下の線の点（股 → 裾）。`s` は +1 が前側、−1 が後ろ側（脚の中心線で左右対称）。
fn inseam_points(f: &Frame, s: f64) -> Vec<P> {
    vec![(f.xc + s * f.hc, f.yc), (f.xc + s * f.hh, 0.0)]
}

fn mid(p: P, q: P) -> P {
    ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0)
}

/// 股ぐりの線の点（上の辺の端 → まっすぐな所のまん中 → カーブの始まり → カーブの点 → 股）: 前と後ろ（BL-05）。
fn front_crotch(f: &Frame) -> Vec<P> {
    let g = FRONT_DIAG * f.ef;
    let (top, start) = ((f.a, f.yw - f.drop), (f.a, f.yc + FRONT_CURVE * f.d));
    vec![
        top,
        mid(top, start),
        start,
        (f.a + g, f.yc + g),
        (f.a + f.ef, f.yc),
    ]
}
fn back_crotch(f: &Frame) -> Vec<P> {
    let g = BACK_DIAG * f.eb;
    let (top, start) = ((-f.a, f.yw + f.up), (-f.a, f.yc + BACK_CURVE * f.d));
    vec![
        top,
        mid(top, start),
        start,
        (-f.a - g, f.yc + g),
        (-f.a - f.eb, f.yc),
    ]
}

/// 上の辺の点（後ろ中心 → 脇の位置 → 前中心）。
fn waist_points(f: &Frame) -> Vec<P> {
    vec![(-f.a, f.yw + f.up), (0.0, f.yw), (f.a, f.yw - f.drop)]
}

/// 上の辺の一周（左右 2 枚を縫い合わせた長さ、出来上がり線。mm、BL-07）。
pub fn waist_edge(m: &BloomersMeasurements) -> f64 {
    2.0 * spline_len(&waist_points(&frame(m)))
}

/// 値を確かめる。
pub fn validate_bloomers(m: &BloomersMeasurements) -> Result<(), Fail> {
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
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 15.0))?;
    range("bloomers_ease", m.ease, "ヒップのゆとり", EASE_RANGE)?;
    range("bloomers_rise", m.rise_add, "股上に足す量", RISE_ADD_RANGE)?;
    range("bloomers_inseam", m.inseam, "股下", INSEAM_RANGE)?;
    range(
        "bloomers_elastic",
        m.elastic,
        "ウエストのゴムの幅",
        ELASTIC_RANGE,
    )?;
    let h = hip_round(m);
    if h < m.waist + WAIST_MARGIN {
        return Err(fail(
            "bloomers_ease",
            format!(
                "上の辺の一周 {:.1} cm（ヒップ + ゆとり）が、ウエスト {:.1} cm + {} cm より小さく、おなかを通りません（ヒップのゆとりを {:.1} cm 以上にするか、ウエストとヒップを確かめてください）",
                h / 10.0,
                m.waist / 10.0,
                cm(WAIST_MARGIN),
                ((m.waist + WAIST_MARGIN - m.hip) / 5.0).ceil() * 5.0 / 10.0
            ),
        ));
    }
    let (hem, le) = (hem_round(m), leg_elastic(m));
    if hem < le + HEM_MARGIN {
        return Err(fail(
            "bloomers_inseam",
            format!(
                "裾の一周 {:.1} cm が、裾のゴムの長さの目安 {} cm（ヒップ × {LEG_ELASTIC_K} + {} cm）+ {} cm より小さくなります（股下を短くするか、ヒップのゆとりを大きくしてください）",
                hem / 10.0,
                cm(le),
                cm(LEG_ELASTIC_BASE),
                cm(HEM_MARGIN)
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_bloomers(m: &BloomersMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_SOFT * m.hip {
        w.push(fail(
            "bloomers_ease",
            format!(
                "ヒップのゆとり {:.1} cm は小さく、ふくらみが出にくくなります（ヒップ × {EASE_SOFT} = {:.1} cm 以上が目安。おむつの上からはくときは、ヒップ × {BABY_EASE_K} ほどに）",
                m.ease / 10.0,
                EASE_SOFT * m.hip / 10.0
            ),
        ));
    }
    if m.rise_add < RISE_SOFT {
        w.push(fail(
            "bloomers_rise",
            format!(
                "股上に足す量 {:.1} cm は小さく、しゃがむと後ろが下がりやすくなります（{:.0} cm 以上が目安。おむつの上からはくときは {:.0} cm ほどに）",
                m.rise_add / 10.0,
                RISE_SOFT / 10.0,
                BABY_RISE_ADD / 10.0
            ),
        ));
    }
    let g = hem_round(m) / leg_elastic(m);
    if g > HEM_GATHER_MAX {
        w.push(fail(
            "bloomers_ease",
            format!(
                "裾の一周 {:.1} cm は、裾のゴムの長さの目安 {:.1} cm の {:.1} 倍で、ギャザーが多く、厚い生地ではごろつきます（{HEM_GATHER_MAX} 倍までが目安。ヒップのゆとりを小さくするか、薄い生地を使ってください）",
                hem_round(m) / 10.0,
                leg_elastic(m) / 10.0,
                g
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomersInfo {
    /// 仕上がりのヒップ・股の高さの脚の一周・裾の一周（片脚、縮める前）。
    pub hip_round: f64,
    pub thigh: f64,
    pub hem: f64,
    /// 上の辺の一周・ウエストのゴムの長さの目安・ゴム通しの折り代。
    pub waist_edge: f64,
    pub elastic: f64,
    pub casing: f64,
    /// 裾のゴムの長さの目安（片脚）と、裾の折り代。
    pub leg_elastic: f64,
    pub hem_fold: f64,
    /// 股下の線（前側・後ろ側で同じ）、股ぐりの線（前・後ろ）の長さ。
    pub inseam: f64,
    pub crotch_front: f64,
    pub crotch_back: f64,
    /// 型紙の股上（脇で）と、脇の丈（ウエストの線から裾まで）。
    pub rise: f64,
    pub side: f64,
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
fn outline(f: &Frame, role: Role, wx: f64, hx: f64) -> Vec<Path> {
    let (fi, bi) = (inseam_points(f, 1.0), inseam_points(f, -1.0));
    let (fc, bc) = (front_crotch(f), back_crotch(f));
    let waist = waist_points(f);
    let (hem_f, hem_b) = (fi[1], bi[1]);
    let top = if wx > 1e-9 {
        // 中心線は、上の辺の近くでまっすぐ（縦）。折り返す分も、まっすぐ上へ
        let mut v = vec![waist[0], (waist[0].0, waist[0].1 + wx)];
        let mid = geom::spline_points(&waist, geom::PER);
        v.extend(mid[1..mid.len() - 1].iter().map(|&(x, y)| (x, y + wx)));
        v.push((waist[2].0, waist[2].1 + wx));
        v.push(waist[2]);
        poly(role, &v)
    } else {
        spline(role, &waist)
    };
    let hem = if hx > 1e-9 {
        // 股下の線は下へ行くほど内へ寄る。折り返す分は、同じ傾きで広げる
        let d = LEG_IN * hx;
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

/// かぼちゃパンツの型紙: 脚のパーツ 1 つ（左右対称に 2 枚裁つ。BL-02）。
pub fn bloomers_pieces(m: &BloomersMeasurements) -> Result<(Vec<Piece>, BloomersInfo), Fail> {
    validate_bloomers(m)?;
    let f = frame(m);
    let seam = m.seam_allowance;
    let casing = m.elastic + CASING_EXTRA;
    let (wx, hx) = (casing - seam, HEM_FOLD - seam);
    let mut paths = outline(&f, Role::Stitch, 0.0, 0.0);
    paths.extend(outline(&f, Role::AllowanceBase, wx, hx));
    // 地の目線: 脇の位置に平行（縦）。後ろ側のまん中に引く（パーツの名前の文字と重ならないように）
    let gl = 0.3 * f.yw;
    paths.push(poly(
        Role::Grain,
        &[(-f.a / 2.0, f.yw / 2.0 - gl), (-f.a / 2.0, f.yw / 2.0 + gl)],
    ));
    // 合印: 上の辺の脇の位置、裾の脇の位置、股ぐりのカーブの始まり（前は 1 つ、後ろは 2 つ）
    paths.push(notch((0.0, f.yw), (0.0, -1.0)));
    paths.push(notch((0.0, 0.0), (0.0, 1.0)));
    let (fc, bc) = (front_crotch(&f), back_crotch(&f));
    paths.push(notch(fc[2], (-1.0, 0.0)));
    paths.push(notch(bc[2], (1.0, 0.0)));
    // 2 つめは、まっすぐな所を 1 cm 上へ
    paths.push(notch((bc[2].0, bc[2].1 + 10.0), (1.0, 0.0)));
    let piece = Piece {
        name: "BloomersLeg".into(),
        paths,
        labels: vec![Label {
            at: pt((f.a / 4.0, f.yw / 2.0)),
            text_en: "BLOOMERS LEG".into(),
            text_ja: "かぼちゃパンツ（左右対称に 2 枚）".into(),
            height: 6.0,
        }],
        outside: (f.xc, -hx - 100.0),
    };
    let info = BloomersInfo {
        hip_round: 4.0 * f.a,
        thigh: 2.0 * f.hc,
        hem: 2.0 * f.hh,
        waist_edge: waist_edge(m),
        elastic: elastic_length(m),
        casing,
        leg_elastic: leg_elastic(m),
        hem_fold: HEM_FOLD,
        inseam: spline_len(&inseam_points(&f, 1.0)),
        crotch_front: spline_len(&fc),
        crotch_back: spline_len(&bc),
        rise: f.d,
        side: f.yw,
    };
    Ok((vec![piece], info))
}

#[cfg(test)]
#[path = "bloomers_tests.rs"]
mod tests;
