//! 6 枚はぎの帽子（チューリップハット。織物で作る、クラウンとつばが続いた帽子。仮の決め TH-01〜TH-20）。
//!
//! 独自の式の数値の製図。体の寸法は「頭まわり」だけを使う（号の表は、バケットハットと同じ頭まわりの表。TH-12）:
//! - パーツは 1 つ: パネル（てっぺんから つばの先まで続いた、左右が同じ形の 1 枚）。同じ型紙で、表 6 枚・裏 6 枚を裁つ（TH-02）
//! - 頭まわりの線の一周 = 頭まわり + ゆとり（TH-03）。パネルの、頭まわりの線での幅 = その 6 分の 1
//! - クラウン（頭まわりの線から上）は、半球を 6 つに割った舟形（幅の半分 = b × sin（90° × s ÷ 丸みの長さ）、s はてっぺんから）と、
//!   その下のまっすぐな部分（TH-04）。丸みの長さは 頭まわりの線 ÷ 4（半球）で、クラウンの深さがそれより浅いときは深さに縮める
//! - つば（頭まわりの線から下）は、はぎ目を外へ開いていき、裾を弧にする。裾の一周 = 頭まわりの線 + 2π × つばの幅 × cos（傾き）
//!   （バケットハット Z-06 と同じ式。TH-05・TH-06）
//!
//! あごひも・あごゴム・サイズを絞るひも・ボタン・スナップ・金具は使わない。チェックの欄はなく、子どもの号で外す欄はない（TH-13）。
//!
//! 座標は mm。パネルの中心が x = 0、裾のまん中が y = 0、てっぺんが y = クラウンの深さ + つばの幅。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use std::f64::consts::PI;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// はぎ合わせるパネルの枚数（TH-02）。
pub const PANELS: usize = 6;
/// 号の表の値（TH-12）: クラウンの深さ = 頭まわり × これ、つばの幅 = 頭まわり × これ（どちらも 5 mm 単位）。
pub const CROWN_K: f64 = 0.29;
pub const BRIM_K: f64 = 0.105;
/// クラウンの深さがこれ × 頭まわり より浅いと注意、これ × 頭まわり より深いと注意（TH-09）。
pub const CROWN_SHALLOW: f64 = 0.26;
pub const CROWN_DEEP: f64 = 0.33;
/// つばの下がり（つばの幅 × sin 傾き）がこれ × 頭まわり より大きいと注意（TH-09）。
pub const DROP_SOFT: f64 = 0.115;
/// 頭まわりのゆとりがこれより小さいと注意（mm、TH-09）。
pub const EASE_TIGHT: f64 = 5.0;
/// てっぺんに集まる角の合計の上限（度、TH-04）: これを超えるクラウンの深さは断る。
pub const TIP_MAX: f64 = 360.0;
/// つばのはぎ目のうち、向きを少しずつ変える部分の割合（残りはまっすぐ。TH-05）。
pub const BLEND: f64 = 0.5;
/// 裾の弧のふくらみ（裾のまん中が、裾の角より下がる量）の上限 ÷ つばの幅（TH-06）: これを超える傾きは断る。
pub const SAG_MAX: f64 = 0.4;
/// 範囲（mm、傾きは度。TH-01）。
pub const HEAD_RANGE: (f64, f64) = (440.0, 660.0);
pub const EASE_RANGE: (f64, f64) = (0.0, 40.0);
pub const CROWN_RANGE: (f64, f64) = (110.0, 230.0);
pub const BRIM_RANGE: (f64, f64) = (40.0, 100.0);
pub const SLOPE_RANGE: (f64, f64) = (45.0, 80.0);
/// 線の通過点の数（クラウンのはぎ目・つばのはぎ目・裾の弧）。
const CROWN_POINTS: usize = 13;
const BRIM_POINTS: usize = 9;
const HEM_POINTS: usize = 9;

/// チューリップハットの採寸値と設定（mm、slope は度）。
#[derive(Debug, Clone, PartialEq)]
pub struct TulipMeasurements {
    pub head: f64,
    pub seam_allowance: f64,
    /// 頭まわりのゆとり。
    pub ease: f64,
    /// クラウンの深さ（てっぺんから頭まわりの線まで、パネルのまん中で布に沿って）。
    pub crown: f64,
    /// つばの幅（頭まわりの線から裾まで、パネルのまん中で）。
    pub brim: f64,
    /// つばの傾き（度。0 が水平、90 が真下）。
    pub slope: f64,
}

impl Default for TulipMeasurements {
    fn default() -> Self {
        TulipMeasurements {
            head: 560.0,
            seam_allowance: 10.0,
            ease: 15.0,
            crown: 160.0,
            brim: 60.0,
            slope: 60.0,
        }
    }
}

impl TulipMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 2] {
        [
            ("head", self.head, "頭まわり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            ("tulip_ease", self.ease, "頭まわりのゆとり"),
            (
                "tulip_crown",
                self.crown,
                "クラウンの深さ（てっぺんから頭まわりの線まで）",
            ),
            (
                "tulip_brim",
                self.brim,
                "つばの幅（頭まわりの線から裾まで）",
            ),
            (
                "tulip_slope",
                self.slope,
                "つばの傾き（0 が水平、大きいほど下向き）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 6] {
        [
            ("head", &mut self.head),
            ("seam_allowance", &mut self.seam_allowance),
            ("tulip_ease", &mut self.ease),
            ("tulip_crown", &mut self.crown),
            ("tulip_brim", &mut self.brim),
            ("tulip_slope", &mut self.slope),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。TH-12）: 頭まわりから、クラウンの深さとつばの幅。
pub fn crown_for(head: f64) -> f64 {
    round5(CROWN_K * head)
}
pub fn brim_for(head: f64) -> f64 {
    round5(BRIM_K * head)
}

/// 頭まわりの線の一周（仕上がり。mm、TH-03）。
pub fn head_line(m: &TulipMeasurements) -> f64 {
    m.head + m.ease
}

/// パネルの、頭まわりの線での幅の半分（mm）。
fn half_base(m: &TulipMeasurements) -> f64 {
    head_line(m) / (2 * PANELS) as f64
}

/// 裾の一周の式の値（mm、TH-06）: 頭まわりの線 + 2π × つばの幅 × cos（傾き）。
pub fn hem_target(m: &TulipMeasurements) -> f64 {
    head_line(m) + 2.0 * PI * m.brim * m.slope.to_radians().cos()
}

/// クラウンの丸みの長さ（てっぺんから、はぎ目がまっすぐ下を向く所まで。mm、TH-04）:
/// 頭まわりの線 ÷ 4（半球の 4 分の 1 周）。クラウンの深さがそれより浅いときは、クラウンの深さ。
pub fn dome(m: &TulipMeasurements) -> f64 {
    m.crown.min(head_line(m) / 4.0)
}

/// てっぺんの角（パネル 1 枚。度、TH-04）: はぎ目の向きは、てっぺんで 中心線から atan（b × π ÷ (2 × 丸みの長さ)）。
pub fn tip_angle(m: &TulipMeasurements) -> f64 {
    2.0 * (half_base(m) * PI / (2.0 * dome(m))).atan().to_degrees()
}

/// クラウンの深さの下限（mm、TH-04）: てっぺんに集まる角の合計が `TIP_MAX` になる深さ。
pub fn crown_min(m: &TulipMeasurements) -> f64 {
    let half = (TIP_MAX / (2 * PANELS) as f64).to_radians();
    half_base(m) * PI / (2.0 * half.tan())
}

/// かぶったときの、つばの先から先までの幅の目安（mm）: 頭まわりの線を円とみなした直径 + つばの幅 × cos（傾き）× 2。
pub fn brim_span(m: &TulipMeasurements) -> f64 {
    head_line(m) / PI + 2.0 * m.brim * m.slope.to_radians().cos()
}

/// つばの下がりの目安（mm、TH-09）: つばの幅 × sin（傾き）。
pub fn brim_drop(m: &TulipMeasurements) -> f64 {
    m.brim * m.slope.to_radians().sin()
}

fn spline_len(v: &[P]) -> f64 {
    geom::length(&geom::spline_points(v, geom::PER))
}

/// つばの形（TH-05・TH-06）: はぎ目の裾での向き `alpha`（中心線から。rad）、はぎ目の長さ `edge`、
/// 裾の角が外へ出る量 `flare`、裾の弧のふくらみ `sag`。
#[derive(Debug, Clone, Copy)]
struct Brim {
    b: f64,
    alpha: f64,
    edge: f64,
    flare: f64,
    sag: f64,
}

impl Brim {
    /// はぎ目の裾での向きが `alpha` のときの形: パネルのまん中のつばの幅が `w` になるように、はぎ目の長さを決める。
    fn of(b: f64, w: f64, alpha: f64) -> Option<Brim> {
        let (x, y) = Brim::unit(alpha, 1.0);
        let t = (alpha / 2.0).tan();
        let edge = (w - b * t) / (y + x * t);
        (edge > 0.0).then_some(Brim {
            b,
            alpha,
            edge,
            flare: edge * x,
            sag: (b + edge * x) * t,
        })
    }
    /// 長さ 1 のはぎ目の上の、頭まわりの線から `u`（0〜1）の点: （外へ、下へ）。
    /// 向きは、はじめの `BLEND` の間に 0 から `alpha` へ変わり、あとはまっすぐ。
    fn unit(alpha: f64, u: f64) -> P {
        if alpha < 1e-9 {
            return (0.0, u);
        }
        let k = alpha / BLEND;
        let v = u.min(BLEND);
        let (x, y) = ((1.0 - (k * v).cos()) / k, (k * v).sin() / k);
        let rest = (u - BLEND).max(0.0);
        (x + rest * alpha.sin(), y + rest * alpha.cos())
    }
    /// 裾の弧の点（左の角 → まん中 → 右の角。y は裾のまん中から上へ）。
    fn hem(&self) -> Vec<P> {
        let half = self.b + self.flare;
        if self.alpha < 1e-6 {
            return vec![(-half, 0.0), (half, 0.0)];
        }
        let rho = half / self.alpha.sin();
        (0..HEM_POINTS)
            .map(|i| {
                let phi = self.alpha * (2.0 * i as f64 / (HEM_POINTS - 1) as f64 - 1.0);
                (rho * phi.sin(), rho * (1.0 - phi.cos()))
            })
            .collect()
    }
    /// 裾の弧の長さ（描く線で測る）。
    fn hem_len(&self) -> f64 {
        spline_len(&self.hem())
    }
    /// 右のはぎ目のつばの部分（頭まわりの線 → 裾の角）。`w` はパネルのまん中のつばの幅。
    fn side(&self, w: f64) -> Vec<P> {
        (0..BRIM_POINTS)
            .map(|i| {
                let (x, y) = Brim::unit(self.alpha, i as f64 / (BRIM_POINTS - 1) as f64);
                (self.b + self.edge * x, w - self.edge * y)
            })
            .collect()
    }
}

/// つばの形を決める（TH-06）: 裾の一周（6 枚分）が式の値になる向きを 2 分法で探す。
/// 裾の弧のふくらみが つばの幅 × `SAG_MAX` を超えないと作れないときは、作れるいちばん長い裾の一周を Err で返す。
fn brim_shape(m: &TulipMeasurements) -> Result<Brim, f64> {
    let (b, w, n) = (half_base(m), m.brim, PANELS as f64);
    let ok = |a: f64| Brim::of(b, w, a).filter(|s| s.sag <= SAG_MAX * w);
    // 作れるいちばん大きい向き（ふくらみは向きとともに大きくなる）
    let (mut lo, mut hi) = (0.0, 60f64.to_radians());
    if ok(hi).is_none() {
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if ok(mid).is_some() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi = lo;
    }
    let cap = ok(hi).ok_or(head_line(m))?;
    let target = hem_target(m);
    if n * cap.hem_len() < target - 1e-6 {
        return Err(n * cap.hem_len());
    }
    let (mut lo, mut hi) = (0.0, cap.alpha);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        match ok(mid) {
            Some(s) if n * s.hem_len() < target => lo = mid,
            _ => hi = mid,
        }
    }
    ok(hi).ok_or(head_line(m))
}

/// 作れるいちばん水平に近い傾き（度。切り上げ）: 裾の一周が `round` のときの傾き。
fn slope_of(m: &TulipMeasurements, round: f64) -> f64 {
    let c = ((round - head_line(m)) / (2.0 * PI * m.brim)).clamp(0.0, 1.0);
    c.acos().to_degrees().ceil()
}

/// 値を確かめる。
pub fn validate_tulip(m: &TulipMeasurements) -> Result<(), Fail> {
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
    range("tulip_ease", m.ease, "頭まわりのゆとり", EASE_RANGE)?;
    range("tulip_crown", m.crown, "クラウンの深さ", CROWN_RANGE)?;
    range("tulip_brim", m.brim, "つばの幅", BRIM_RANGE)?;
    if !(SLOPE_RANGE.0..=SLOPE_RANGE.1).contains(&m.slope) {
        return Err(fail(
            "tulip_slope",
            format!(
                "つばの傾きは {}〜{}° にしてください（0 が水平、大きいほど下向き）",
                SLOPE_RANGE.0, SLOPE_RANGE.1
            ),
        ));
    }
    validate_shape(m)
}

/// 形の確かめ（範囲の外。TH-04・TH-06）: てっぺんの角の合計と、つばの裾が作れること。
/// ベビーの帽子（`babyhat.rs`。仮の決め BH-01）も、同じ確かめを使う（欄の名前は、呼ぶ側で読み替える）。
pub(crate) fn validate_shape(m: &TulipMeasurements) -> Result<(), Fail> {
    let lo = crown_min(m);
    if m.crown < lo {
        return Err(fail(
            "tulip_crown",
            format!(
                "クラウンの深さ {:.1} cm は、かぶり口 {:.1} cm に対して浅く、てっぺんに集まる {PANELS} 枚の角の合計が 360° を超えて波打ちます（クラウンの深さを {:.1} cm 以上にしてください）",
                m.crown / 10.0,
                head_line(m) / 10.0,
                (lo / 5.0).ceil() * 5.0 / 10.0
            ),
        ));
    }
    if let Err(round) = brim_shape(m) {
        return Err(fail(
            "tulip_slope",
            format!(
                "つばの幅 {:.1} cm・傾き {:.0}° は、{PANELS} 枚のパネルの裾では広げきれません（裾の弧が深くなりすぎます。つばの傾きを {:.0}° 以上にするか、つばの幅を大きくしてください）",
                m.brim / 10.0,
                m.slope,
                slope_of(m, round)
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_tulip(m: &TulipMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_TIGHT {
        w.push(fail(
            "tulip_ease",
            format!(
                "頭まわりのゆとり {:.1} cm は小さく、縫い代と裏の厚みできつくなります（{:.1} cm 以上が目安）",
                m.ease / 10.0,
                EASE_TIGHT / 10.0
            ),
        ));
    }
    if m.crown < CROWN_SHALLOW * m.head {
        w.push(fail(
            "tulip_crown",
            format!(
                "クラウンの深さ {:.1} cm は浅く、脱げやすくなります（頭まわり × {CROWN_SHALLOW} = {:.1} cm 以上が目安）",
                m.crown / 10.0,
                CROWN_SHALLOW * m.head / 10.0
            ),
        ));
    }
    if m.crown > CROWN_DEEP * m.head {
        w.push(fail(
            "tulip_crown",
            format!(
                "クラウンの深さ {:.1} cm は深く、かぶり口が眉や耳より下がって、つばが目にかかります（頭まわり × {CROWN_DEEP} = {:.1} cm 以下が目安）",
                m.crown / 10.0,
                CROWN_DEEP * m.head / 10.0
            ),
        ));
    }
    let drop = brim_drop(m);
    if drop > DROP_SOFT * m.head {
        w.push(fail(
            "tulip_brim",
            format!(
                "つばが、かぶり口から {:.1} cm 下がります（つばの幅 × sin 傾き）。目にかかって前が見えにくくなります（頭まわり × {DROP_SOFT} = {:.1} cm 以下が目安。つばの幅を小さくするか、傾きを小さくしてください）",
                drop / 10.0,
                DROP_SOFT * m.head / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TulipInfo {
    /// 頭まわりの線の一周（式の値）と、パネル 1 枚の頭まわりの線での幅。
    pub head_line: f64,
    pub panel_width: f64,
    /// 裾の一周: 式の値と、描いた線の長さ（6 枚分）。
    pub hem_target: f64,
    pub hem_round: f64,
    /// パネル 1 枚の裾の幅（角から角まで、まっすぐ）と、裾の弧のふくらみ。
    pub hem_width: f64,
    pub sag: f64,
    /// はぎ目の長さ（描いた線。裾の角からてっぺんまで）。
    pub seam: f64,
    /// パネルの縦の長さ（てっぺんから裾のまん中まで = クラウンの深さ + つばの幅）。
    pub length: f64,
    /// てっぺんの角（1 枚）と、6 枚の合計（度）。
    pub tip: f64,
    pub tip_total: f64,
    /// クラウンの丸みの長さと、その下のまっすぐな部分の長さ。
    pub dome: f64,
    pub straight: f64,
    /// はぎ目の裾での向き（中心線から。度）。
    pub flare_angle: f64,
    /// つばの先から先までの幅の目安と、つばの下がりの目安。
    pub span: f64,
    pub drop: f64,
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

/// クラウンの幅の半分（てっぺんから `s` の所。mm、TH-04）: 丸みの間は b × sin（90° × s ÷ 丸みの長さ）、その下は b のまま。
pub fn crown_half_width(m: &TulipMeasurements, s: f64) -> f64 {
    half_base(m) * (PI / 2.0 * (s / dome(m)).clamp(0.0, 1.0)).sin()
}

/// 右のはぎ目のクラウンの部分（頭まわりの線 → てっぺん。TH-04）。
fn crown_side(m: &TulipMeasurements) -> Vec<P> {
    let top = m.crown + m.brim;
    (0..CROWN_POINTS)
        .map(|i| {
            let s = m.crown * (1.0 - i as f64 / (CROWN_POINTS - 1) as f64);
            (crown_half_width(m, s), top - s)
        })
        .collect()
}

fn mirror(v: &[P]) -> Vec<P> {
    v.iter().rev().map(|&(x, y)| (-x, y)).collect()
}

/// 右のはぎ目（裾の角 → 頭まわりの線 → てっぺん）: つばの部分とクラウンの部分を、1 本のなめらかな線にする。
fn side(m: &TulipMeasurements, s: &Brim) -> Vec<P> {
    let mut v = s.side(m.brim);
    v.reverse();
    v.extend(crown_side(m).into_iter().skip(1));
    v
}

/// 輪郭（裾 0 → 右のはぎ目 1 → 左のはぎ目 2。反時計回り）。
fn outline(m: &TulipMeasurements, s: &Brim, role: Role) -> Vec<Path> {
    let right = side(m, s);
    vec![
        spline(role, &s.hem()),
        spline(role, &right),
        spline(role, &mirror(&right)),
    ]
}

/// チューリップハットの型紙: パーツはパネル 1 つ（TH-02）。
pub fn tulip_pieces(m: &TulipMeasurements) -> Result<(Vec<Piece>, TulipInfo), Fail> {
    validate_tulip(m)?;
    panel(m, "TulipPanel", "TULIP PANEL", "パネル（表 6・裏 6）", 4.0)
}

/// パネルを作る（値の範囲は確かめない。呼ぶ側で確かめる）。パーツの名前・ラベルの文字と高さは、呼ぶ側が決める。
pub(crate) fn panel(
    m: &TulipMeasurements,
    name: &str,
    text_en: &str,
    text_ja: &str,
    label_height: f64,
) -> Result<(Vec<Piece>, TulipInfo), Fail> {
    let s = brim_shape(m).map_err(|_| fail("tulip_slope", "つばが作れる範囲の外です"))?;
    let b = half_base(m);
    let mut paths = outline(m, &s, Role::Stitch);
    paths.extend(outline(m, &s, Role::AllowanceBase));
    // 地の目線: パネルの中心線（クラウンのまん中あたり）
    paths.push(poly(
        Role::Grain,
        &[
            (0.0, m.brim + 0.15 * m.crown),
            (0.0, m.brim + 0.6 * m.crown),
        ],
    ));
    // 合印: 頭まわりの線の高さに、左右のはぎ目から内へ（となりのパネルと合わせる）
    paths.push(notch((b, m.brim), (-1.0, 0.0)));
    paths.push(notch((-b, m.brim), (1.0, 0.0)));
    let piece = Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            // つばの部分のまん中（地の目線の下）
            at: pt((0.0, 0.5 * m.brim)),
            text_en: text_en.into(),
            text_ja: text_ja.into(),
            height: label_height,
        }],
        outside: (0.0, -100.0),
    };
    let n = PANELS as f64;
    let tip = tip_angle(m);
    let info = TulipInfo {
        head_line: head_line(m),
        panel_width: 2.0 * b,
        hem_target: hem_target(m),
        hem_round: n * s.hem_len(),
        hem_width: 2.0 * (b + s.flare),
        sag: s.sag,
        seam: spline_len(&side(m, &s)),
        length: m.crown + m.brim,
        tip,
        tip_total: n * tip,
        dome: dome(m),
        straight: m.crown - dome(m),
        flare_angle: s.alpha.to_degrees(),
        span: brim_span(m),
        drop: brim_drop(m),
    };
    Ok((vec![piece], info))
}

#[cfg(test)]
#[path = "tulip_tests.rs"]
mod tests;
