//! ギャザースカート（ティアード可）の製図式（独自定義、ブラウザ版用）。
//!
//! 各段は前と後ろの 2 枚の長方形。1 段目の幅 = (ウエスト + ゆとり) × ウエストのギャザー分量 / 2、
//! 2 段目以降は一つ上の段の幅 × 段ごとのギャザー分量。各段の丈 = スカート丈 / 段数。
//! 上辺（ギャザーを寄せる辺）と、上の段の下辺（受ける辺）に、同じ割合（1/4・中心・3/4）の合印を付ける。
//! y は上向き。最下段の裾が y = 0。

use crate::expr::Expr;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::sizes::SIZES;
use crate::skirt::{
    BELT_WIDTH_RANGE, HEM_ALLOWANCE_MAX, SEAM_ALLOWANCE_MAX, WAIST_EASE_MAX, check_range_cm,
};

/// ギャザースカートの採寸値と設定（mm。`gather`・`tier_gather` は倍率、`tiers` は段数）。
#[derive(Debug, Clone, PartialEq)]
pub struct GatherMeasurements {
    pub waist: f64,
    pub length: f64,
    pub waist_ease: f64,
    pub gather: f64,
    pub tier_gather: f64,
    pub tiers: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    pub belt_width: f64,
}

impl Default for GatherMeasurements {
    fn default() -> Self {
        GatherMeasurements {
            waist: 640.0,
            length: 600.0,
            waist_ease: 10.0,
            gather: 1.8,
            tier_gather: 1.5,
            tiers: 1.0,
            seam_allowance: 10.0,
            hem_allowance: 30.0,
            belt_width: 30.0,
        }
    }
}

/// 布の使える幅の目安（110 cm 幅の生地、耳を除く）。
pub const COMMON_USABLE_WIDTH: f64 = 1080.0;

/// 合印の位置（辺の長さに対する割合）。
pub const NOTCH_FRACTIONS: [f64; 3] = [0.25, 0.5, 0.75];

impl GatherMeasurements {
    /// 項目名、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 9] {
        [
            ("waist", self.waist, "ウエスト"),
            ("length", self.length, "スカート丈"),
            ("waist_ease", self.waist_ease, "ウエストのゆとり"),
            ("gather", self.gather, "ウエストのギャザー分量"),
            ("tiers", self.tiers, "段数"),
            ("tier_gather", self.tier_gather, "段ごとのギャザー分量"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
            ("belt_width", self.belt_width, "ベルト幅"),
        ]
    }

    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 9] {
        [
            ("waist", &mut self.waist),
            ("length", &mut self.length),
            ("waist_ease", &mut self.waist_ease),
            ("gather", &mut self.gather),
            ("tiers", &mut self.tiers),
            ("tier_gather", &mut self.tier_gather),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("belt_width", &mut self.belt_width),
        ]
    }

    pub fn tier_count(&self) -> usize {
        self.tiers as usize
    }

    /// 段 k（0 が一番上）の 1 枚の幅（mm）。
    pub fn tier_width(&self, k: usize) -> f64 {
        (self.waist + self.waist_ease) * self.gather / 2.0 * self.tier_gather.powi(k as i32)
    }

    /// 各段の丈（mm）。
    pub fn tier_height(&self) -> f64 {
        self.length / self.tiers
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない値を、項目名と理由で返す。
pub fn validate_gather(m: &GatherMeasurements) -> Result<(), (String, String)> {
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
    if !(1.2..=3.0).contains(&m.gather) {
        return Err(err(
            "gather",
            "ウエストのギャザー分量は 1.2〜3 倍にしてください",
        ));
    }
    if m.tiers.fract() != 0.0 || !(1.0..=3.0).contains(&m.tiers) {
        return Err(err("tiers", "段数は 1・2・3 のどれかにしてください"));
    }
    if !(1.2..=2.5).contains(&m.tier_gather) {
        return Err(err(
            "tier_gather",
            "段ごとのギャザー分量は 1.2〜2.5 倍にしてください",
        ));
    }
    if m.tier_height() < 100.0 {
        return Err(err("length", "1 段の丈が 10 cm より短くなります"));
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
    if 2.0 * m.seam_allowance >= m.tier_height() {
        return Err(err(
            "seam_allowance",
            "縫い代が 1 段の丈に対して大きすぎます",
        ));
    }
    Ok(())
}

/// 製図はできるが一般的な範囲を外れる値。
pub fn warnings_gather(m: &GatherMeasurements) -> Vec<(String, String)> {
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
    let last = m.tier_count() - 1;
    let w = m.tier_width(last) + 2.0 * m.seam_allowance;
    if w > COMMON_USABLE_WIDTH {
        let which = if m.tier_count() == 1 {
            "スカート".to_string()
        } else {
            format!("{} 段目", last + 1)
        };
        out.push(err(
            if m.tier_count() == 1 { "gather" } else { "tier_gather" },
            format!(
                "{which}の幅が縫い代込みで {:.1} cm あり、110 cm 幅の生地に入りません。はぎ合わせが必要です",
                w / 10.0
            ),
        ));
    }
    out
}

fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

fn rect(role: Role, x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)],
            closed: true,
        },
    }
}

fn notch(x: f64, y: f64, dy: f64) -> Path {
    Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: vec![pt(x, y), pt(x, y + dy)],
            closed: false,
        },
    }
}

/// ギャザースカートの型紙: 前・後ろを段の順に（前 1 段目、後ろ 1 段目、前 2 段目…）、最後にウエストベルト。
pub fn gather_skirt(m: &GatherMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate_gather(m)?;
    let n = m.tier_count();
    let h = m.tier_height();
    let gap = 100.0;
    let extra = m.hem_allowance - m.seam_allowance;
    let widest = m.tier_width(n - 1);
    let mut out = Vec::new();
    for k in 0..n {
        let w = m.tier_width(k);
        // 段 k の下端（最下段の裾が 0。間をあけて上へ積む）
        let y0 = (n - 1 - k) as f64 * (h + gap + extra);
        let y1 = y0 + h;
        for (front, dx) in [(true, 0.0), (false, widest + gap)] {
            let mut paths = vec![rect(Role::Stitch, dx, y0, dx + w, y1)];
            let bottom = if k == n - 1 { y0 - extra } else { y0 };
            paths.push(rect(Role::AllowanceBase, dx, bottom, dx + w, y1));
            for f in NOTCH_FRACTIONS {
                paths.push(notch(dx + w * f, y1, -5.0));
                if k < n - 1 {
                    paths.push(notch(dx + w * f, y0, 5.0));
                }
            }
            let gx = dx + w * 0.375;
            paths.push(Path {
                role: Role::Grain,
                curve: Curve::Polyline {
                    pts: vec![pt(gx, y0 + h * 0.2), pt(gx, y1 - h * 0.2)],
                    closed: false,
                },
            });
            let (side, ja, en) = if front {
                ("Front", "前スカート", "FRONT")
            } else {
                ("Back", "後ろスカート", "BACK")
            };
            let (text_ja, text_en) = if n == 1 {
                (ja.to_string(), en.to_string())
            } else {
                (
                    format!("{ja} {} 段目", k + 1),
                    format!("{en} TIER {}", k + 1),
                )
            };
            out.push(Piece {
                name: format!("{side}Tier{}", k + 1),
                paths,
                labels: vec![Label {
                    at: pt(dx + w * 0.5, y0 + h * 0.5),
                    text_en,
                    text_ja,
                    height: 8.0,
                }],
                outside: (dx - 100.0, y0 - extra - 100.0),
            });
        }
    }
    let belt_h = 2.0 * m.belt_width;
    // ベルト: W/8 ごとの合印。1 段目の上端の 1/4・1/2・3/4 と脇に合わせてギャザーを寄せる
    out.push(crate::belt::even_waistband(
        m.waist + m.waist_ease,
        belt_h,
        -(belt_h + extra + gap),
        8,
    ));
    Ok(out)
}

#[cfg(test)]
#[path = "gather_tests.rs"]
mod tests;
