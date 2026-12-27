//! フレアスカート（円形・半円・1/4 円）の製図式（独自定義、ブラウザ版用）。
//!
//! 前と後ろの 2 枚の扇形とウエストベルト。各パーツの角度は全体の角度の半分。ウエスト半径
//! r = (ウエスト + ゆとり) / 全体の角度（rad）、裾の半径 R = r + 丈。扇は中心線（二等分線）が縦になる向きで、
//! 要は上、裾の最も低い点が y = 0。弧は端に寄せた通過点のスプラインで表す（自然スプラインは端で円から外れやすいため）。
//! バイアスの伸びによる裾の下がりは `bias_drop`（地の目から 45° の向きで最大、仮の決め B-30）で裾を短くして見込む。

use crate::expr::Expr;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::sizes::SIZES;
use crate::skirt::{
    BELT_WIDTH_RANGE, HEM_ALLOWANCE_MAX, SEAM_ALLOWANCE_MAX, WAIST_EASE_MAX, check_range_cm,
};

/// フレアスカートの採寸値と設定（mm、`sweep` だけ度）。
#[derive(Debug, Clone, PartialEq)]
pub struct FlareMeasurements {
    pub waist: f64,
    pub length: f64,
    pub waist_ease: f64,
    /// 全体の角度（度）。360 で円形、180 で半円。
    pub sweep: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    pub belt_width: f64,
    /// バイアスの裾の下がり（mm、0 でなし）。半径の向き φ（各パーツの中心線 = 地の目から）の裾を
    /// d·sin²(2φ) 短くする。fields() には入れない（ブラウザ版の欄）。
    pub bias_drop: f64,
}

impl Default for FlareMeasurements {
    fn default() -> Self {
        FlareMeasurements {
            waist: 640.0,
            length: 600.0,
            waist_ease: 10.0,
            sweep: 180.0,
            seam_allowance: 10.0,
            hem_allowance: 15.0,
            belt_width: 30.0,
            bias_drop: 0.0,
        }
    }
}

impl FlareMeasurements {
    /// 項目名、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 7] {
        [
            ("waist", self.waist, "ウエスト"),
            ("length", self.length, "スカート丈"),
            ("waist_ease", self.waist_ease, "ウエストのゆとり"),
            ("sweep", self.sweep, "広がりの角度"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
            ("belt_width", self.belt_width, "ベルト幅"),
        ]
    }

    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 7] {
        [
            ("waist", &mut self.waist),
            ("length", &mut self.length),
            ("waist_ease", &mut self.waist_ease),
            ("sweep", &mut self.sweep),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("belt_width", &mut self.belt_width),
        ]
    }

    /// ウエスト半径（mm）。
    pub fn waist_radius(&self) -> f64 {
        (self.waist + self.waist_ease) / self.sweep.to_radians()
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない値を、項目名と理由で返す。
pub fn validate_flare(m: &FlareMeasurements) -> Result<(), (String, String)> {
    for (name, v, ja) in m.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
        if v <= 0.0 {
            return Err(err(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    if !(400.0..=1500.0).contains(&m.waist) {
        return Err(err("waist", "ウエストは 40〜150 cm にしてください"));
    }
    if m.waist_ease > WAIST_EASE_MAX {
        return Err(err(
            "waist_ease",
            format!(
                "ウエストのゆとりは {} cm 以下にしてください",
                WAIST_EASE_MAX / 10.0
            ),
        ));
    }
    check_range_cm("belt_width", m.belt_width, "ベルト幅", BELT_WIDTH_RANGE)?;
    if !(200.0..=1200.0).contains(&m.length) {
        return Err(err("length", "スカート丈は 20〜120 cm にしてください"));
    }
    if !(90.0..=360.0).contains(&m.sweep) {
        return Err(err("sweep", "広がりの角度は 90〜360° にしてください"));
    }
    if !m.bias_drop.is_finite() || !(0.0..=BIAS_DROP_MAX).contains(&m.bias_drop) {
        return Err(err("bias_drop", "裾の下がりは 0〜3 cm にしてください"));
    }
    if m.bias_drop > m.length / 10.0 {
        return Err(err(
            "bias_drop",
            "裾の下がりはスカート丈の 1/10 以下にしてください",
        ));
    }
    if m.seam_allowance > SEAM_ALLOWANCE_MAX {
        return Err(err(
            "seam_allowance",
            format!(
                "縫い代は {} cm 以下にしてください",
                SEAM_ALLOWANCE_MAX / 10.0
            ),
        ));
    }
    if m.hem_allowance > HEM_ALLOWANCE_MAX {
        return Err(err(
            "hem_allowance",
            format!(
                "裾の折り代は縫い代（{} cm）以上 {} cm 以下にしてください",
                m.seam_allowance / 10.0,
                HEM_ALLOWANCE_MAX / 10.0
            ),
        ));
    }
    if m.seam_allowance > m.hem_allowance {
        return Err(err(
            "seam_allowance",
            "縫い代は裾の折り代以下にしてください",
        ));
    }
    if m.seam_allowance >= m.waist_radius() {
        return Err(err(
            "seam_allowance",
            "縫い代がウエストの半径より大きくなっています",
        ));
    }
    Ok(())
}

/// 製図はできるが一般的な範囲を外れる値。
pub fn warnings_flare(m: &FlareMeasurements) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (lo, hi) = (0.7 * SIZES[0].1, 1.5 * SIZES[2].1);
    if m.waist < lo || m.waist > hi {
        out.push(err("waist", "ウエストが一般的な範囲を外れています"));
    }
    if !(300.0..=1000.0).contains(&m.length) {
        out.push(err(
            "length",
            "スカート丈が一般的な範囲（30〜100 cm）を外れています",
        ));
    }
    out
}

/// 裾の下がりの上限（mm）。
pub const BIAS_DROP_MAX: f64 = 30.0;

/// 弧の通過点の割合（0〜1）。両端に寄せる（余弦の間隔）。
pub const ARC_POINTS: usize = 17;

pub(crate) fn fractions() -> Vec<f64> {
    (0..ARC_POINTS)
        .map(|i| (1.0 - (std::f64::consts::PI * i as f64 / (ARC_POINTS - 1) as f64).cos()) / 2.0)
        .collect()
}

fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

/// 扇の 1 枚。`half` はパーツの角度の半分（rad）、(cx, cy) は要。
struct Fan {
    cx: f64,
    cy: f64,
    half: f64,
    /// 裾の下がり（mm）
    drop: f64,
}

impl Fan {
    /// 半径 rho、中心線からの角度 phi（右が正）の点。
    fn at(&self, rho: f64, phi: f64) -> Pt {
        pt(self.cx + rho * phi.sin(), self.cy - rho * phi.cos())
    }

    /// 半径 rho の弧（phi0 から phi1 へ）。
    fn arc(&self, rho: f64, phi0: f64, phi1: f64) -> Vec<Pt> {
        fractions()
            .into_iter()
            .map(|t| self.at(rho, phi0 + (phi1 - phi0) * t))
            .collect()
    }

    /// 向き phi の裾の半径（rh からバイアスの下がりを引く）。
    fn hem_r(&self, rh: f64, phi: f64) -> f64 {
        rh - self.drop * (2.0 * phi).sin().powi(2)
    }

    /// 裾 → 右脇 → ウエスト → 左脇 の閉じた輪郭。
    fn outline(&self, role: Role, r: f64, rh: f64) -> Vec<Path> {
        let h = self.half;
        let path = |curve| Path { role, curve };
        let hem = fractions()
            .into_iter()
            .map(|t| {
                let phi = -h + 2.0 * h * t;
                self.at(self.hem_r(rh, phi), phi)
            })
            .collect();
        vec![
            path(Curve::Spline { pts: hem }),
            path(Curve::Polyline {
                pts: vec![self.at(self.hem_r(rh, h), h), self.at(r, h)],
                closed: false,
            }),
            path(Curve::Spline {
                pts: self.arc(r, h, -h),
            }),
            path(Curve::Polyline {
                pts: vec![self.at(r, -h), self.at(self.hem_r(rh, -h), -h)],
                closed: false,
            }),
        ]
    }
}

/// フレアスカートの型紙: 前、後ろ、ウエストベルトの順。
pub fn flare_skirt(m: &FlareMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate_flare(m)?;
    let r = m.waist_radius();
    let big = r + m.length;
    let half = m.sweep.to_radians() / 4.0; // パーツの角度の半分
    let base = big + (m.hem_allowance - m.seam_allowance);
    // パーツの左右の広がり（中心線から）
    let side = big * half.sin();
    let width = 2.0 * side;
    let mk = |name: &str, dx: f64, en: &str, ja: &str| {
        let fan = Fan {
            cx: dx + side,
            cy: big,
            half,
            drop: m.bias_drop,
        };
        let mut paths = fan.outline(Role::Stitch, r, big);
        // 縫い代の元線: 裾だけ (折り代 − 縫い代) 外へ
        paths.extend(fan.outline(Role::AllowanceBase, r, base));
        paths.push(Path {
            role: Role::Grain,
            curve: Curve::Polyline {
                pts: vec![fan.at(r + 60.0, 0.0), fan.at(big - 60.0, 0.0)],
                closed: false,
            },
        });
        // 前中心・後ろ中心の合印（ウエストの弧の真ん中から内へ 5 mm）
        paths.push(Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![fan.at(r + 0.1, 0.0), fan.at(r + 5.1, 0.0)],
                closed: false,
            },
        });
        let mid = (r + big) / 2.0;
        Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: pt(dx + side + 30.0, big - mid),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 8.0,
            }],
            outside: (dx - 100.0, -100.0),
        }
    };
    let front = mk("FrontFlare", 0.0, "FRONT", "前スカート");
    let back = mk("BackFlare", width + 100.0, "BACK", "後ろスカート");
    let belt_h = 2.0 * m.belt_width;
    // ベルト: 左脇から 前中心・右脇・後ろ中心・左脇 の合印（W/4 ごと）
    let belt = crate::belt::even_waistband(
        m.waist + m.waist_ease,
        belt_h,
        -(belt_h + m.hem_allowance + 100.0),
        4,
    );
    Ok(vec![front, back, belt])
}

#[cfg(test)]
#[path = "flare_tests.rs"]
mod tests;
