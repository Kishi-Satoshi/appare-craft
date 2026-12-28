//! スタイ（よだれかけ。織物で作る、首の後ろを面ファスナーで留める丸いスタイ。ベビー。仮の決め ST-01〜ST-20）。
//!
//! 独自の式の数値の製図。体の寸法は「首回り」だけを使う（号の表はベビーの表の首回りの列。ST-12）:
//! - パーツは 1 つ（左右が同じ形。表と裏を同じ型紙で 1 枚ずつ裁つ。ST-02）
//! - 衿ぐりは円。留めたときの一周 = 首回り + ゆとり（ST-03）
//! - 首に回る帯は同じ幅で、先は半円。左右の先を重ねて、面ファスナーの中心どうしを合わせて留める（ST-04）
//! - 外まわりは、帯の先から前の下の端まで、なめらかに広がる 1 本の線（ST-05）。幅は「幅」の欄に合わせる
//! - 留め具は、縫い付ける面ファスナーだけ（ST-13）。印は、型紙の左の帯の先に 1 つ（表布も裏布も「表を見て左」に付ける）
//!
//! ひも・リボン・ボタン・スナップ・金具は使わない。号で外す欄はない（ST-13）。
//!
//! 座標は mm。前の下の端が y = 0、上が +y、左右の中心が x = 0。衿ぐりの円の中心は (0, 衿ぐりの半径 + 丈)。
//! 角度は、円の中心から真下（前中心）を 0 として、左右に測る（帯の先の半円の中心は ±(180° − φ)）。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use std::f64::consts::PI;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 平らに置いたとき、左右の帯の先どうしをあける間（出来上がり線どうし。縫い代 1.2 cm でも裁ち線が重ならない。mm、ST-04）。
pub const TAB_GAP: f64 = 30.0;
/// 面ファスナーの大きさ（正方形の 1 辺。mm、ST-13）。
pub const TAPE: f64 = 25.0;
/// 面ファスナーの中心は、帯の先の半円の中心から、衿ぐりの線に沿ってこれだけ手前（mm、ST-04）。
/// 半円の中心に置くと、四角の角が出来上がり線に近すぎて縫えない。
pub const TAB_EXTRA: f64 = 6.0;
/// 外まわりの線の広がり方の指数の範囲（大きいほど細い。下限より小さいと、帯の先で線が折れる。ST-05）。
pub const Q_RANGE: (f64, f64) = (1.5, 12.0);
/// 号の表の値（ST-12）: 幅 = 首回り × これ、丈 = 身長 × `LENGTH_K` + `LENGTH_BASE`（どちらも 5 mm 単位）。
pub const WIDTH_K: f64 = 0.96;
pub const LENGTH_K: f64 = 0.1;
pub const LENGTH_BASE: f64 = 60.0;
/// 注意の境（mm、ST-09）: ゆとりがこれより小さい・これより大きい、丈がこれより長い。
pub const EASE_TIGHT: f64 = 30.0;
pub const EASE_LOOSE: f64 = 60.0;
pub const LENGTH_SOFT: f64 = 200.0;
/// 範囲（mm、ST-01）。
pub const NECK_RANGE: (f64, f64) = (200.0, 450.0);
pub const SEAM_RANGE: (f64, f64) = (5.0, 12.0);
pub const EASE_RANGE: (f64, f64) = (20.0, 80.0);
pub const LENGTH_RANGE: (f64, f64) = (80.0, 250.0);
pub const STRAP_RANGE: (f64, f64) = (40.0, 60.0);
/// 線の通過点の数（両端に寄せる。帽子の弧と同じ取り方）: 外まわり、衿ぐり、帯の先の半円。
const OUTER_POINTS: usize = 33;
const EDGE_POINTS: usize = 25;
const CAP_POINTS: usize = 9;
/// 幅を測るときの刻みの数。
const WIDTH_STEPS: usize = 360;

/// スタイの採寸値と設定（mm）。既定はベビー 80 の行の値（ST-12）。
#[derive(Debug, Clone, PartialEq)]
pub struct StaiMeasurements {
    pub neck: f64,
    pub seam_allowance: f64,
    /// 首回りのゆとり（留めたときの衿ぐりの一周 − 首回り）。
    pub ease: f64,
    /// 丈（衿ぐりの前中心から下の端まで）。
    pub length: f64,
    /// 幅（いちばん広い所）。
    pub width: f64,
    /// 首に回る帯の幅。
    pub strap: f64,
}

impl Default for StaiMeasurements {
    fn default() -> Self {
        StaiMeasurements {
            neck: 250.0,
            seam_allowance: 10.0,
            ease: 40.0,
            length: 140.0,
            width: 240.0,
            strap: 45.0,
        }
    }
}

impl StaiMeasurements {
    /// 採寸の欄: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 2] {
        [
            ("neck", self.neck, "首回り"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形の欄。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            (
                "stai_ease",
                self.ease,
                "首回りのゆとり（留めたときの衿ぐりの一周 − 首回り）",
            ),
            (
                "stai_length",
                self.length,
                "丈（衿ぐりの前中心から下の端まで）",
            ),
            ("stai_width", self.width, "幅（いちばん広い所）"),
            ("stai_strap", self.strap, "首に回る帯の幅"),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 6] {
        [
            ("neck", &mut self.neck),
            ("seam_allowance", &mut self.seam_allowance),
            ("stai_ease", &mut self.ease),
            ("stai_length", &mut self.length),
            ("stai_width", &mut self.width),
            ("stai_strap", &mut self.strap),
        ]
    }
}

fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値（mm、5 mm 単位。ST-12）: 首回りから幅、身長から丈。
pub fn width_for(neck: f64) -> f64 {
    round5(WIDTH_K * neck)
}
pub fn length_for(height: f64) -> f64 {
    round5(LENGTH_K * height + LENGTH_BASE)
}

/// 留めたときの衿ぐりの一周（仕上がり。mm、ST-03）。
pub fn neck_round(m: &StaiMeasurements) -> f64 {
    m.neck + m.ease
}

/// 形のもとになる値。
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// 衿ぐりの円の半径と、外側の円（帯の外の端）の半径。
    r: f64,
    ro: f64,
    /// 帯の先の半円の中心の角度（前中心から。= π − φ）と、面ファスナーの中心の角度。
    theta: f64,
    tape: f64,
    /// 円の中心の高さ。
    cy: f64,
    /// 帯の幅と、前の下の端で外側の円から伸ばす長さ（丈 − 帯の幅）。
    w: f64,
    drop: f64,
}

/// 衿ぐりの円の半径と、帯の先の角度（ST-03・ST-04）: 面ファスナーの中心どうしを重ねたとき、衿ぐりの一周が「首回り + ゆとり」になり、
/// 平らに置いたときは、帯の先どうしが `TAB_GAP` あく。
fn frame(m: &StaiMeasurements) -> Frame {
    // 衿ぐりの線（半円の中心から中心まで）= 首回り + ゆとり + 面ファスナーから先の分 × 2
    let (n, w) = (neck_round(m) + 2.0 * TAB_EXTRA, m.strap);
    let radius = |phi: f64| n / (2.0 * PI - 2.0 * phi);
    let (mut lo, mut hi) = (0.0_f64, 1.3_f64);
    for _ in 0..60 {
        let phi = (lo + hi) / 2.0;
        if 2.0 * (radius(phi) + w / 2.0) * phi.sin() - w - TAB_GAP > 0.0 {
            hi = phi;
        } else {
            lo = phi;
        }
    }
    let phi = (lo + hi) / 2.0;
    let r = radius(phi);
    Frame {
        r,
        ro: r + w,
        theta: PI - phi,
        tape: PI - phi - TAB_EXTRA / r,
        cy: r + m.length,
        w,
        drop: m.length - w,
    }
}

impl Frame {
    /// 円の中心から、角度 `th`・距離 `rho` の点。
    fn polar(&self, rho: f64, th: f64) -> P {
        (rho * th.sin(), self.cy - rho * th.cos())
    }
    /// 外まわりの線の、角度 `th` での中心からの距離（ST-05）: 帯の先で外側の円に接し、前中心で `drop` だけ外へ。
    fn rho(&self, th: f64, q: f64) -> f64 {
        let c = (th.abs() / self.theta * PI / 2.0).cos().max(0.0);
        self.ro + self.drop * c.powf(q)
    }
    /// 外まわりの線のいちばん広い所の幅（式の値）。
    fn width(&self, q: f64) -> f64 {
        (0..=WIDTH_STEPS)
            .map(|i| {
                let th = self.theta * i as f64 / WIDTH_STEPS as f64;
                2.0 * self.rho(th, q) * th.sin()
            })
            .fold(0.0, f64::max)
    }
    /// 帯のまん中の線の上の、角度 `th` の点。
    fn mid(&self, th: f64) -> P {
        self.polar(self.r + self.w / 2.0, th)
    }
    /// 角度 `th` での向き: 中心から外へ（`er`）と、帯が先へ伸びる向き（`et`）。
    fn axes(&self, th: f64) -> (P, P) {
        let s = th.signum();
        ((th.sin(), -th.cos()), (s * th.cos(), s * th.sin()))
    }
}

/// 作れる幅の範囲（mm、ST-05）: 細い側は帯の輪とほぼ同じ幅、広い側は帯の先で線が折れない所まで。
pub fn width_range(m: &StaiMeasurements) -> (f64, f64) {
    let f = frame(m);
    (f.width(Q_RANGE.1), f.width(Q_RANGE.0))
}

/// 「幅」になる広がり方の指数（範囲の外は None）。
fn exponent(f: &Frame, width: f64) -> Option<f64> {
    let (lo, hi) = (f.width(Q_RANGE.1), f.width(Q_RANGE.0));
    if !(lo - 1e-6..=hi + 1e-6).contains(&width) {
        return None;
    }
    // 指数が大きいほど細い
    let (mut a, mut b) = Q_RANGE;
    for _ in 0..50 {
        let q = (a + b) / 2.0;
        if f.width(q) > width {
            a = q;
        } else {
            b = q;
        }
    }
    Some((a + b) / 2.0)
}

/// 値を確かめる。
pub fn validate_stai(m: &StaiMeasurements) -> Result<(), Fail> {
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
    range("neck", m.neck, "首回り", NECK_RANGE)?;
    range("seam_allowance", m.seam_allowance, "縫い代", SEAM_RANGE)?;
    range("stai_ease", m.ease, "首回りのゆとり", EASE_RANGE)?;
    range("stai_length", m.length, "丈", LENGTH_RANGE)?;
    range("stai_strap", m.strap, "首に回る帯の幅", STRAP_RANGE)?;
    let (lo, hi) = width_range(m);
    if !(lo - 1e-6..=hi + 1e-6).contains(&m.width) {
        // 作れる範囲を 5 mm 単位で内側へ丸めて知らせる
        let (lo5, hi5) = ((lo / 5.0).ceil() * 5.0, (hi / 5.0).floor() * 5.0);
        return Err(fail(
            "stai_width",
            format!(
                "幅は {:.1}〜{:.1} cm にしてください（首回り・ゆとり・帯の幅・丈で決まる範囲。細い側は首に回る帯の輪の幅、広い側は丈を長くすると広がります）",
                lo5 / 10.0,
                hi5 / 10.0
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_stai(m: &StaiMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.ease < EASE_TIGHT {
        w.push(fail(
            "stai_ease",
            format!(
                "首回りのゆとり {:.1} cm は小さく、首がきつくなります（{:.0} cm 以上が目安。留めたとき、首との間に大人の指が 2 本入るように）",
                m.ease / 10.0,
                EASE_TIGHT / 10.0
            ),
        ));
    }
    if m.ease > EASE_LOOSE {
        w.push(fail(
            "stai_ease",
            format!(
                "首回りのゆとり {:.1} cm は大きく、あごの下にすき間ができて、よだれや食べこぼしが中へ入ります（{:.0} cm までが目安）",
                m.ease / 10.0,
                EASE_LOOSE / 10.0
            ),
        ));
    }
    if m.length > LENGTH_SOFT {
        w.push(fail(
            "stai_length",
            format!(
                "丈 {:.1} cm は長く、はいはいのときに手やひざで踏んで、首が引っぱられることがあります（{:.0} cm までが目安。長いスタイは、座って食べるときだけに）",
                m.length / 10.0,
                LENGTH_SOFT / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaiInfo {
    /// 留めたときの衿ぐりの一周（式の値）と、描いた衿ぐりの線の長さ（帯の先の半円の中心から中心まで。
    /// 留めたときの一周より、面ファスナーから先の分 `tab_extra` × 2 だけ長い）。
    pub neck_round: f64,
    pub neck_edge: f64,
    pub tab_extra: f64,
    /// 衿ぐりの円の直径。
    pub neck_dia: f64,
    /// 外まわりの線の長さ（帯の先の中心から中心まで）。
    pub outer_edge: f64,
    /// 全体の幅と高さ（出来上がり線）。
    pub width: f64,
    pub height: f64,
    /// 丈（衿ぐりの前中心から下の端まで）。
    pub length: f64,
    /// 帯の幅と、平らに置いたときの帯の先どうしの間。
    pub strap: f64,
    pub gap: f64,
    /// 面ファスナーの 1 辺。
    pub tape: f64,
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

/// 0〜1 を、両端に寄せて `n` 個に分ける。
fn fractions(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| (1.0 - (PI * i as f64 / (n - 1) as f64).cos()) / 2.0)
        .collect()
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

/// 外まわりの線: 左の帯の先 → 前の下の端 → 右の帯の先。
fn outer_points(f: &Frame, q: f64) -> Vec<P> {
    // 両端に寄せる取り方と、等しい間の取り方の中間（前の下の丸みにも点が要る）
    fractions(OUTER_POINTS)
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let t = (t + i as f64 / (OUTER_POINTS - 1) as f64) / 2.0;
            let th = f.theta * (2.0 * t - 1.0);
            f.polar(f.rho(th, q), th)
        })
        .collect()
}

/// 衿ぐりの線: 右の帯の先 → 前中心 → 左の帯の先。
fn neck_points(f: &Frame) -> Vec<P> {
    fractions(EDGE_POINTS)
        .into_iter()
        .map(|t| f.polar(f.r, f.theta * (1.0 - 2.0 * t)))
        .collect()
}

/// 帯の先の半円（`s` = +1 が右、−1 が左）: 外側の端 → 先 → 衿ぐり側の端。
fn cap_points(f: &Frame, s: f64) -> Vec<P> {
    let (c, (er, et)) = (f.mid(s * f.theta), f.axes(s * f.theta));
    fractions(CAP_POINTS)
        .into_iter()
        .map(|t| {
            let a = PI * t;
            let (u, v) = (f.w / 2.0 * a.cos(), f.w / 2.0 * a.sin());
            (c.0 + u * er.0 + v * et.0, c.1 + u * er.1 + v * et.1)
        })
        .collect()
}

/// 輪郭（外まわり 0 → 右の帯の先 1 → 衿ぐり 2 → 左の帯の先 3。反時計回り）。
fn outline(f: &Frame, q: f64, role: Role) -> Vec<Path> {
    let mut left = cap_points(f, -1.0);
    left.reverse();
    vec![
        spline(role, &outer_points(f, q)),
        spline(role, &cap_points(f, 1.0)),
        spline(role, &neck_points(f)),
        spline(role, &left),
    ]
}

/// 面ファスナーを付ける位置の四角（左の帯の先。帯の向きに合わせる。中心どうしを重ねると、衿ぐりが「首回り + ゆとり」）。
fn tape_square(f: &Frame) -> Vec<P> {
    let (c, (er, et)) = (f.mid(-f.tape), f.axes(-f.tape));
    let h = TAPE / 2.0;
    let at = |u: f64, v: f64| (c.0 + u * er.0 + v * et.0, c.1 + u * er.1 + v * et.1);
    vec![at(-h, -h), at(h, -h), at(h, h), at(-h, h), at(-h, -h)]
}

/// スタイの型紙: パーツは 1 つ（ST-02）。
pub fn stai_pieces(m: &StaiMeasurements) -> Result<(Vec<Piece>, StaiInfo), Fail> {
    validate_stai(m)?;
    let f = frame(m);
    let q = exponent(&f, m.width).ok_or_else(|| fail("stai_width", "幅が作れる範囲の外です"))?;
    let mut paths = outline(&f, q, Role::Stitch);
    paths.extend(outline(&f, q, Role::AllowanceBase));
    // 地の目線: 前の下の半分に、縦に
    let gx = -0.25 * m.width;
    paths.push(poly(
        Role::Grain,
        &[(gx, 0.3 * m.length), (gx, 0.8 * m.length)],
    ));
    // 合印: 前の下の端のまん中と、衿ぐりの前中心（表と裏を合わせる）
    paths.push(notch((0.0, 0.0), (0.0, 1.0)));
    paths.push(notch((0.0, m.length), (0.0, -1.0)));
    // 面ファスナーを付ける位置（左の帯の先）
    paths.push(poly(Role::Notch, &tape_square(&f)));
    let piece = Piece {
        name: "Stai".into(),
        paths,
        labels: vec![Label {
            at: pt((0.0, 0.45 * m.length)),
            text_en: "BABY BIB".into(),
            text_ja: "スタイ（表 1・裏 1）".into(),
            height: 4.0,
        }],
        outside: (0.0, -100.0),
    };
    let c = geom::contour(&piece, Role::Stitch, geom::PER);
    let (x0, x1, y0, y1) = c.iter().fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |b, p| (b.0.min(p.0), b.1.max(p.0), b.2.min(p.1), b.3.max(p.1)),
    );
    let info = StaiInfo {
        neck_round: neck_round(m),
        neck_edge: spline_len(&neck_points(&f)),
        tab_extra: TAB_EXTRA,
        neck_dia: 2.0 * f.r,
        outer_edge: spline_len(&outer_points(&f, q)),
        width: x1 - x0,
        height: y1 - y0,
        length: m.length,
        strap: m.strap,
        gap: TAB_GAP,
        tape: TAPE,
    };
    Ok((vec![piece], info))
}

#[cfg(test)]
#[path = "stai_tests.rs"]
mod tests;
