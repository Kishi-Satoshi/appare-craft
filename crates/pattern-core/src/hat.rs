//! 帽子（バケットハット。織物で作る、つばが下向きの帽子。仮の決め Z-01〜Z-20）。
//!
//! 独自の式の数値の製図。体の寸法は「頭まわり」だけを使う（号の表も頭まわりの表。Z-12）:
//! - パーツは 3 つ: トップ（だ円）・サイド（頭を一周する帯。前後 2 枚）・ブリム（つば。前後 2 枚）。
//!   表と裏は同じ型紙で裁つ（裏つき。Z-02）
//! - 頭まわりの線の一周 = 頭まわり + ゆとり（Z-03）。サイドの下の辺とブリムの内側の辺がこの長さ
//! - サイドとブリムは、円すいを切り開いた扇の形（Z-05・Z-06）。サイドは上が小さく、ブリムは外が大きい
//! - トップは、縦（前後）が長いだ円で、一周がサイドの上の辺と同じ（Z-04）
//!
//! あごひも・あごゴム・サイズを絞るひも・ボタン・スナップ・金具は使わない。子どもの号で外す欄はない（Z-13）。
//!
//! 座標は mm。3 つのパーツを左から トップ・サイド・ブリム の順に、重ならないように横に並べる（間は `GAP`）。
//! どれも下の端が y = 0。トップは前後が y（中心は x = 0）。サイドとブリムは、左右の中心（前中心か後ろ中心）が
//! そのパーツの中心の x で、小さい辺（サイドは上の辺、ブリムは内側の辺）が上。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// トップのだ円の 横 ÷ 縦（Z-04）。
pub const TOP_RATIO: f64 = 0.88;
/// 号の表の値（Z-12）: サイドの高さ = 頭まわり × これ、つばの幅 = 頭まわり × これ（どちらも 5 mm 単位）。
pub const HEIGHT_K: f64 = 0.15;
pub const BRIM_K: f64 = 0.105;
/// かぶりの深さ（サイドの高さ + トップの横の半分）がこれ × 頭まわり より浅いと注意（Z-09）。
pub const DEPTH_MIN: f64 = 0.26;
/// つばの幅がこれより広いと注意（mm、Z-09）。
pub const BRIM_SOFT: f64 = 100.0;
/// 頭まわりのゆとりがこれより小さいと注意（mm、Z-09）。
pub const EASE_TIGHT: f64 = 5.0;
/// トップの一周の下限 ÷ 頭まわりの線の一周（Z-04）。
pub const TOP_MIN: f64 = 0.7;
/// 範囲（mm、傾きは度。Z-01）。
pub const HEAD_RANGE: (f64, f64) = (440.0, 660.0);
pub const EASE_RANGE: (f64, f64) = (0.0, 40.0);
pub const HEIGHT_RANGE: (f64, f64) = (50.0, 130.0);
pub const TAPER_RANGE: (f64, f64) = (0.0, 150.0);
pub const BRIM_RANGE: (f64, f64) = (30.0, 120.0);
pub const SLOPE_RANGE: (f64, f64) = (15.0, 75.0);
/// パーツを横に並べるときの間（出来上がり線どうし。mm）。
pub const GAP: f64 = 60.0;
/// 弧・だ円の半分の通過点の数（両端に寄せる。フレアスカートの弧と同じ取り方）。
const ARC_POINTS: usize = 17;

/// 帽子の採寸値と設定（mm、slope は度）。
#[derive(Debug, Clone, PartialEq)]
pub struct HatMeasurements {
    pub head: f64,
    pub seam_allowance: f64,
    /// 頭まわりのゆとり。
    pub ease: f64,
    /// サイドの高さ（頭まわりの線からトップまで、布に沿って）。
    pub height: f64,
    /// トップを小さくする量（頭まわりの線の一周 − トップの一周）。
    pub taper: f64,
    /// つばの幅。
    pub brim: f64,
    /// つばの傾き（度。0 が水平、90 が真下）。
    pub slope: f64,
}

impl Default for HatMeasurements {
    fn default() -> Self {
        HatMeasurements {
            head: 560.0,
            seam_allowance: 10.0,
            ease: 15.0,
            height: 85.0,
            taper: 60.0,
            brim: 60.0,
            slope: 50.0,
        }
    }
}

impl HatMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 2] {
        [
            ("head", self.head, "頭まわり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 5] {
        [
            ("hat_ease", self.ease, "頭まわりのゆとり"),
            (
                "hat_height",
                self.height,
                "サイドの高さ（頭まわりの線からトップまで）",
            ),
            (
                "hat_taper",
                self.taper,
                "トップを小さくする量（頭まわりの線の一周 − トップの一周）",
            ),
            ("hat_brim", self.brim, "つばの幅"),
            (
                "hat_slope",
                self.slope,
                "つばの傾き（0 が水平、大きいほど下向き）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 7] {
        [
            ("head", &mut self.head),
            ("seam_allowance", &mut self.seam_allowance),
            ("hat_ease", &mut self.ease),
            ("hat_height", &mut self.height),
            ("hat_taper", &mut self.taper),
            ("hat_brim", &mut self.brim),
            ("hat_slope", &mut self.slope),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。Z-12）: 頭まわりから、サイドの高さとつばの幅。
pub fn height_for(head: f64) -> f64 {
    round5(HEIGHT_K * head)
}
pub fn brim_for(head: f64) -> f64 {
    round5(BRIM_K * head)
}

/// 頭まわりの線の一周（仕上がり。mm、Z-03）。
pub fn head_line(m: &HatMeasurements) -> f64 {
    m.head + m.ease
}

/// トップの一周（仕上がり。mm、Z-04）。
pub fn top_round(m: &HatMeasurements) -> f64 {
    head_line(m) - m.taper
}

fn fractions() -> Vec<f64> {
    (0..ARC_POINTS)
        .map(|i| (1.0 - (std::f64::consts::PI * i as f64 / (ARC_POINTS - 1) as f64).cos()) / 2.0)
        .collect()
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// だ円の半分の点（縦の半分 `a`、横の半分 `b`、中心の高さ `cy`）: 右の端 → `s` = +1 なら前（+y）、−1 なら後ろ（−y）→ 左の端。
fn half_ellipse(a: f64, b: f64, s: f64, cy: f64) -> Vec<P> {
    fractions()
        .into_iter()
        .map(|t| {
            let th = std::f64::consts::PI * t;
            (b * th.cos(), cy + s * a * th.sin())
        })
        .collect()
}

/// トップのだ円の 縦の半分・横の半分（mm、Z-04）: 描く線の一周がトップの一周になるように決める。
pub fn top_axes(m: &HatMeasurements) -> (f64, f64) {
    let unit = spline_len(&half_ellipse(1.0, TOP_RATIO, 1.0, 0.0));
    let a = top_round(m) / 2.0 / unit;
    (a, TOP_RATIO * a)
}

/// かぶりの深さの目安（サイドの高さ + トップの横の半分。mm、Z-09）。
pub fn depth(m: &HatMeasurements) -> f64 {
    m.height + top_axes(m).1
}

/// 扇の形（円すいを切り開いた帯）の 1 枚: 内側の半径 `r`、帯の幅 `w`、角度の半分 `half`（rad）。
/// `r` が None なら長方形（幅 `flat`）。内側の辺（小さい辺）が上。`cx` はパーツの中心の x。
#[derive(Debug, Clone, Copy)]
struct Fan {
    r: Option<f64>,
    w: f64,
    half: f64,
    flat: f64,
    cx: f64,
}

impl Fan {
    /// 帯の中の点: 内側の辺から外へ `d`（0〜w）、中心線からの割合 `t`（−1〜1）。
    fn at(&self, d: f64, t: f64) -> P {
        match self.r {
            Some(r) => {
                let (rho, psi) = (r + d, self.half * t);
                (self.cx + rho * psi.sin(), r + self.w - rho * psi.cos())
            }
            None => (self.cx + self.flat / 2.0 * t, self.w - d),
        }
    }
    /// 内側の辺から `d` の線（左 → 右）。
    fn arc(&self, d: f64) -> Vec<P> {
        match self.r {
            Some(_) => fractions()
                .into_iter()
                .map(|t| self.at(d, 2.0 * t - 1.0))
                .collect(),
            None => vec![self.at(d, -1.0), self.at(d, 1.0)],
        }
    }
    /// 輪郭（外側の辺 0 → 右の端 1 → 内側の辺 2 → 左の端 3）。
    fn outline(&self, role: Role) -> Vec<Path> {
        let mut inner = self.arc(0.0);
        inner.reverse();
        vec![
            spline(role, &self.arc(self.w)),
            poly(role, &[self.at(self.w, 1.0), self.at(0.0, 1.0)]),
            spline(role, &inner),
            poly(role, &[self.at(0.0, -1.0), self.at(self.w, -1.0)]),
        ]
    }
    /// 中心線から左右の端までの幅（出来上がり線）。
    fn half_width(&self) -> f64 {
        match self.r {
            Some(r) => (r + self.w) * self.half.min(std::f64::consts::FRAC_PI_2).sin(),
            None => self.flat / 2.0,
        }
    }
    fn inner_len(&self) -> f64 {
        spline_len(&self.arc(0.0))
    }
    fn outer_len(&self) -> f64 {
        spline_len(&self.arc(self.w))
    }
}

/// サイドの 1 枚（半周）: 上の辺 = トップの一周 ÷ 2、下の辺 = 頭まわりの線 ÷ 2（Z-05）。
fn side_fan(m: &HatMeasurements) -> Fan {
    let (l, t) = (head_line(m), top_round(m));
    if m.taper < 1e-6 {
        return Fan {
            r: None,
            w: m.height,
            half: 0.0,
            flat: l / 2.0,
            cx: 0.0,
        };
    }
    // 一周の扇の角度 = (下の辺 − 上の辺) ÷ 高さ
    let phi = (l - t) / m.height;
    Fan {
        r: Some(t / phi),
        w: m.height,
        half: phi / 4.0,
        flat: 0.0,
        cx: 0.0,
    }
}

/// ブリムの 1 枚（半周）: 内側の辺 = 頭まわりの線 ÷ 2。一周の扇の角度 = 360° × cos（傾き）（Z-06）。
fn brim_fan(m: &HatMeasurements) -> Fan {
    let phi = 2.0 * std::f64::consts::PI * m.slope.to_radians().cos();
    Fan {
        r: Some(head_line(m) / phi),
        w: m.brim,
        half: phi / 4.0,
        flat: 0.0,
        cx: 0.0,
    }
}

/// かぶったときの、つばの先から先までの幅の目安（mm、Z-06）: 頭まわりの線を円とみなした直径 + つばの幅 × cos（傾き）× 2。
pub fn brim_span(m: &HatMeasurements) -> f64 {
    head_line(m) / std::f64::consts::PI + 2.0 * m.brim * m.slope.to_radians().cos()
}

/// 値を確かめる。
pub fn validate_hat(m: &HatMeasurements) -> Result<(), Fail> {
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
    range("head", m.head, "頭まわり", HEAD_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", (5.0, 15.0))?;
    range("hat_ease", m.ease, "頭まわりのゆとり", EASE_RANGE)?;
    range("hat_height", m.height, "サイドの高さ", HEIGHT_RANGE)?;
    range("hat_taper", m.taper, "トップを小さくする量", TAPER_RANGE)?;
    range("hat_brim", m.brim, "つばの幅", BRIM_RANGE)?;
    if !(SLOPE_RANGE.0..=SLOPE_RANGE.1).contains(&m.slope) {
        return Err(fail(
            "hat_slope",
            format!(
                "つばの傾きは {}〜{}° にしてください（0 が水平、大きいほど下向き）",
                SLOPE_RANGE.0, SLOPE_RANGE.1
            ),
        ));
    }
    let (l, t) = (head_line(m), top_round(m));
    if t < TOP_MIN * l {
        return Err(fail(
            "hat_taper",
            format!(
                "トップの一周 {:.1} cm が、頭まわりの線 {:.1} cm の {TOP_MIN} 倍より小さくなります（トップを小さくする量を {:.1} cm 以下にしてください）",
                t / 10.0,
                l / 10.0,
                ((1.0 - TOP_MIN) * l / 5.0).floor() * 5.0 / 10.0
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_hat(m: &HatMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_TIGHT {
        w.push(fail(
            "hat_ease",
            format!(
                "頭まわりのゆとり {:.1} cm は小さく、縫い代と裏の厚みできつくなります（{:.1} cm 以上が目安）",
                m.ease / 10.0,
                EASE_TIGHT / 10.0
            ),
        ));
    }
    let d = depth(m);
    if d < DEPTH_MIN * m.head {
        w.push(fail(
            "hat_height",
            format!(
                "かぶりの深さ（サイドの高さ + トップの横の半分）{:.1} cm は浅く、脱げやすくなります（頭まわり × {DEPTH_MIN} = {:.1} cm 以上が目安。サイドの高さを大きくするか、トップを小さくする量を減らしてください）",
                d / 10.0,
                DEPTH_MIN * m.head / 10.0
            ),
        ));
    }
    if m.brim > BRIM_SOFT {
        w.push(fail(
            "hat_brim",
            format!(
                "つばの幅 {:.1} cm は広く、芯が柔らかいと垂れて前が見えにくくなります（{:.0} cm より広いつばは、厚手の接着芯を表と裏の両方に貼り、ステッチの列を増やしてください）",
                m.brim / 10.0,
                BRIM_SOFT / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HatInfo {
    /// 頭まわりの線の一周・トップの一周（式の値）。
    pub head_line: f64,
    pub top_round: f64,
    /// トップの縦・横。
    pub top_len: f64,
    pub top_wid: f64,
    /// 描いた線の長さ（2 枚分 = 一周）: トップ、サイドの上の辺・下の辺、ブリムの内側・外側。
    pub top_edge: f64,
    pub side_top: f64,
    pub side_bottom: f64,
    pub brim_inner: f64,
    pub brim_outer: f64,
    /// かぶりの深さの目安と、つばの先から先までの幅の目安。
    pub depth: f64,
    pub span: f64,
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

fn label(at: P, en: &str, ja: &str) -> Vec<Label> {
    vec![Label {
        at: pt(at),
        text_en: en.into(),
        text_ja: ja.into(),
        height: 4.0,
    }]
}

/// 扇のパーツ: 輪郭（出来上がり線と縫い代の元線は同じ）、地の目線（中心線に平行。左の 4 分の 1 の所）、合印（辺のまん中）。
fn fan_piece(name: &str, f: &Fan, en: &str, ja: &str, both_edges: bool) -> Piece {
    let mut paths = f.outline(Role::Stitch);
    paths.extend(f.outline(Role::AllowanceBase));
    let g = f.at(f.w / 2.0, -0.5);
    paths.push(poly(
        Role::Grain,
        &[(g.0, g.1 - 0.3 * f.w), (g.0, g.1 + 0.3 * f.w)],
    ));
    // 合印: 内側（上）の辺のまん中。サイドは下の辺のまん中にも
    paths.push(notch(f.at(0.0, 0.0), (0.0, -1.0)));
    if both_edges {
        paths.push(notch(f.at(f.w, 0.0), (0.0, 1.0)));
    }
    Piece {
        name: name.into(),
        paths,
        labels: label(f.at(f.w / 2.0, 0.0), en, ja),
        outside: (f.cx, -100.0),
    }
}

/// 帽子の型紙: トップ・サイド・ブリム（Z-02）。
pub fn hat_pieces(m: &HatMeasurements) -> Result<(Vec<Piece>, HatInfo), Fail> {
    validate_hat(m)?;
    let (a, b) = top_axes(m);
    // トップ: 前の半分 0（右 → 前 → 左）・後ろの半分 1（左 → 後ろ → 右）。サイドのはぎ目は左右の端に合う
    let (front, mut back) = (half_ellipse(a, b, 1.0, a), half_ellipse(a, b, -1.0, a));
    back.reverse();
    let mut paths = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        paths.push(spline(role, &front));
        paths.push(spline(role, &back));
    }
    paths.push(poly(
        Role::Grain,
        &[(-0.5 * b, 0.5 * a), (-0.5 * b, 1.5 * a)],
    ));
    // 合印: 前・後ろ（サイドのまん中の合印と合わせる）と、左右（サイドのはぎ目と合わせる）
    paths.push(notch((0.0, 2.0 * a), (0.0, -1.0)));
    paths.push(notch((0.0, 0.0), (0.0, 1.0)));
    paths.push(notch((b, a), (-1.0, 0.0)));
    paths.push(notch((-b, a), (1.0, 0.0)));
    let top = Piece {
        name: "HatTop".into(),
        paths,
        labels: label((0.0, a), "HAT TOP", "トップ（表 1・裏 1）"),
        outside: (0.0, -100.0),
    };
    // 横に並べる: トップの右にサイド、その右にブリム
    let (mut sf, mut bf) = (side_fan(m), brim_fan(m));
    sf.cx = b + GAP + sf.half_width();
    bf.cx = sf.cx + sf.half_width() + GAP + bf.half_width();
    let side = fan_piece("HatSide", &sf, "HAT SIDE", "サイド（表 2・裏 2）", true);
    let brim = fan_piece("HatBrim", &bf, "HAT BRIM", "ブリム（表 2・裏 2）", false);
    let info = HatInfo {
        head_line: head_line(m),
        top_round: top_round(m),
        top_len: 2.0 * a,
        top_wid: 2.0 * b,
        top_edge: 2.0 * spline_len(&front),
        side_top: 2.0 * sf.inner_len(),
        side_bottom: 2.0 * sf.outer_len(),
        brim_inner: 2.0 * bf.inner_len(),
        brim_outer: 2.0 * bf.outer_len(),
        depth: depth(m),
        span: brim_span(m),
    };
    Ok((vec![top, side, brim], info))
}

#[cfg(test)]
#[path = "hat_tests.rs"]
mod tests;
