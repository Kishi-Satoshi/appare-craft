//! プリーツスカート（車ひだ）の製図式（独自定義、ブラウザ版用）。
//!
//! 前と後ろの 2 枚の長方形。半身の仕上がり幅 Wh = (ヒップ + ゆとり)/2 を N ひだに分け（見える幅 P = Wh/N）、
//! 各ひだで 2d（d = ひだの奥行き）を折り込む。布の幅 = Wh + 2dN。
//! 脇の縫い目はひだの奥（折り込む布 2d の真ん中）に隠す: 布の左端から d でひだ山 F_0、
//! 置き線 L_k = d + kP + (k − 1)·2d（k = 1..N、L_N は右端から d）、ひだ山 F_k = L_k + 2d（k = 1..N−1）。
//! 表から見て、ひだ山を左の置き線へ重ねてたたむ（F_0 は隣のパーツの L_N へ、脇の縫い目をまたいで）。
//! ウエストの余り e = (Wh − Ww)/N は、置き線をウエストで e だけ左へ寄せ、腰丈で元に戻して折り込む。
//! y は上向き。裾が y = 0、ウエストが y = 丈。

use crate::expr::Expr;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::sizes::SIZES;
use crate::skirt::{
    BELT_WIDTH_RANGE, HEM_ALLOWANCE_MAX, HIP_RANGE, SEAM_ALLOWANCE_MAX, SKIRT_HIP_EASE_MAX,
    check_range_cm,
};

/// プリーツスカートの採寸値と設定（mm。`pleats` は半身のひだの数）。
#[derive(Debug, Clone, PartialEq)]
pub struct PleatMeasurements {
    pub waist: f64,
    pub hip: f64,
    pub length: f64,
    pub hip_depth: f64,
    pub waist_ease: f64,
    pub hip_ease: f64,
    pub pleats: f64,
    pub pleat_depth: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    pub belt_width: f64,
}

impl Default for PleatMeasurements {
    fn default() -> Self {
        PleatMeasurements {
            waist: 640.0,
            hip: 910.0,
            length: 600.0,
            hip_depth: 180.0,
            waist_ease: 10.0,
            hip_ease: 40.0,
            pleats: 8.0,
            pleat_depth: 30.0,
            seam_allowance: 10.0,
            hem_allowance: 40.0,
            belt_width: 30.0,
        }
    }
}

impl PleatMeasurements {
    /// 項目名、値、日本語名。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 11] {
        [
            ("waist", self.waist, "ウエスト"),
            ("hip", self.hip, "ヒップ"),
            ("length", self.length, "スカート丈"),
            ("hip_depth", self.hip_depth, "腰丈（ひだを縫い止める深さ）"),
            ("waist_ease", self.waist_ease, "ウエストのゆとり"),
            ("hip_ease", self.hip_ease, "ヒップのゆとり"),
            ("pleats", self.pleats, "ひだの数（半身）"),
            ("pleat_depth", self.pleat_depth, "ひだの奥行き"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
            ("belt_width", self.belt_width, "ベルト幅"),
        ]
    }

    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 11] {
        [
            ("waist", &mut self.waist),
            ("hip", &mut self.hip),
            ("length", &mut self.length),
            ("hip_depth", &mut self.hip_depth),
            ("waist_ease", &mut self.waist_ease),
            ("hip_ease", &mut self.hip_ease),
            ("pleats", &mut self.pleats),
            ("pleat_depth", &mut self.pleat_depth),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("belt_width", &mut self.belt_width),
        ]
    }

    /// 半身の仕上がりの幅（ヒップ）。
    pub fn half_hip(&self) -> f64 {
        (self.hip + self.hip_ease) / 2.0
    }

    /// 半身の仕上がりの幅（ウエスト）。
    pub fn half_waist(&self) -> f64 {
        (self.waist + self.waist_ease) / 2.0
    }

    /// 1 ひだの見える幅。
    pub fn pitch(&self) -> f64 {
        self.half_hip() / self.pleats
    }

    /// ウエストで 1 ひだごとに余分に折り込む量。
    pub fn waist_take(&self) -> f64 {
        (self.half_hip() - self.half_waist()) / self.pleats
    }

    /// 1 枚の布の幅（出来上がり）。
    pub fn cloth_width(&self) -> f64 {
        self.half_hip() + 2.0 * self.pleat_depth * self.pleats
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない値を、項目名と理由で返す。
pub fn validate_pleat(m: &PleatMeasurements) -> Result<(), (String, String)> {
    for (name, v, ja) in m.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
        if v < 0.0 || (v == 0.0 && !["waist_ease", "hip_ease"].contains(&name)) {
            return Err(err(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    if !(400.0..=1500.0).contains(&m.waist) {
        return Err(err("waist", "ウエストは 40〜150 cm にしてください"));
    }
    check_range_cm("hip", m.hip, "ヒップ", HIP_RANGE)?;
    check_range_cm(
        "hip_ease",
        m.hip_ease,
        "ヒップのゆとり",
        (0.0, SKIRT_HIP_EASE_MAX),
    )?;
    check_range_cm("belt_width", m.belt_width, "ベルト幅", BELT_WIDTH_RANGE)?;
    if m.hip < m.waist + 50.0 {
        return Err(err(
            "hip",
            "ヒップはウエストより 5 cm 以上大きくしてください",
        ));
    }
    if !(300.0..=1200.0).contains(&m.length) {
        return Err(err("length", "スカート丈は 30〜120 cm にしてください"));
    }
    if !(100.0..=300.0).contains(&m.hip_depth) || m.hip_depth > m.length - 100.0 {
        return Err(err(
            "hip_depth",
            "腰丈は 10〜30 cm、かつスカート丈より 10 cm 以上短くしてください",
        ));
    }
    if m.pleats.fract() != 0.0 || !(4.0..=12.0).contains(&m.pleats) {
        return Err(err("pleats", "ひだの数は 4〜12 の整数にしてください"));
    }
    if !(15.0..=50.0).contains(&m.pleat_depth) {
        return Err(err(
            "pleat_depth",
            "ひだの奥行きは 1.5〜5 cm にしてください",
        ));
    }
    let e = m.waist_take();
    if e < 0.0 {
        return Err(err(
            "hip_ease",
            "ヒップ＋ゆとりがウエスト＋ゆとりより小さくなっています",
        ));
    }
    // ウエストで寄せた置き線が左のひだ山を越えないように（e < P は Ww > 0 から常に成り立つが、念のため）
    if e > m.pitch() - 10.0 {
        return Err(err(
            "pleats",
            "ウエストとヒップの差が大きく、ひだに折り込みきれません。ひだの数を増やしてください",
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
    Ok(())
}

/// 製図はできるが一般的な範囲を外れる値。
pub fn warnings_pleat(m: &PleatMeasurements) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (lo, hi) = (0.7 * SIZES[0].1, 1.5 * SIZES[2].1);
    if m.waist < lo || m.waist > hi {
        out.push(err("waist", "ウエストが一般的な範囲を外れています"));
    }
    let w = m.cloth_width() + 2.0 * m.seam_allowance;
    if w > crate::gather::COMMON_USABLE_WIDTH {
        out.push(err(
            "pleats",
            format!(
                "1 枚の幅が縫い代込みで {:.1} cm あり、110 cm 幅の生地に入りません。はぎ合わせが必要です",
                w / 10.0
            ),
        ));
    }
    // ウエストでひだの奥が隣のひだの奥と重なる
    let (p, d, e) = (m.pitch(), m.pleat_depth, m.waist_take());
    if d + e / 2.0 > p - e {
        out.push(err(
            "pleat_depth",
            "ウエストでひだの奥が隣のひだと重なります。ひだの奥行きを小さくするか、ひだの数を減らしてください",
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

fn line(role: Role, a: (f64, f64), b: (f64, f64)) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: vec![pt(a.0, a.1), pt(b.0, b.1)],
            closed: false,
        },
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

/// ひだ山と置き線の x（裾・腰丈より下で）。(ひだ山の一覧, 置き線の一覧)。
pub fn pleat_lines(m: &PleatMeasurements) -> (Vec<f64>, Vec<f64>) {
    let (p, d, n) = (m.pitch(), m.pleat_depth, m.pleats as usize);
    let place: Vec<f64> = (1..=n)
        .map(|k| d + k as f64 * p + (k - 1) as f64 * 2.0 * d)
        .collect();
    let mut folds = vec![d];
    folds.extend(place[..n - 1].iter().map(|l| l + 2.0 * d));
    (folds, place)
}

/// ファスナーの長さ（ウエストからあき止まりまで）: 20 cm、腰丈がそれより深ければ腰丈。
pub fn zip_length(m: &PleatMeasurements) -> f64 {
    m.hip_depth.max(200.0)
}

/// プリーツスカートの型紙: 前、後ろ、ウエストベルト。
pub fn pleat_skirt(m: &PleatMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate_pleat(m)?;
    let w = m.cloth_width();
    let (h, hd, e) = (m.length, m.hip_depth, m.waist_take());
    let gap = 100.0;
    let extra = m.hem_allowance - m.seam_allowance;
    let mut out = Vec::new();
    for (front, dx) in [(true, 0.0), (false, w + gap)] {
        let mut paths = vec![
            rect(Role::Stitch, dx, 0.0, dx + w, h),
            rect(Role::AllowanceBase, dx, -extra, dx + w, h),
        ];
        let (folds, place) = pleat_lines(m);
        for f in folds {
            // ひだ山: まっすぐ
            paths.push(line(Role::Dart, (dx + f, h), (dx + f, 0.0)));
            paths.push(line(Role::Notch, (dx + f, h), (dx + f, h - 5.0)));
            paths.push(line(Role::Notch, (dx + f, 0.0), (dx + f, 5.0)));
        }
        for l in place {
            // 置き線: ウエストで e 左、腰丈で元に戻る（斜め）、そこから裾までまっすぐ
            paths.push(line(Role::Dart, (dx + l - e, h), (dx + l, h - hd)));
            paths.push(line(Role::Dart, (dx + l, h - hd), (dx + l, 0.0)));
            paths.push(line(Role::Notch, (dx + l - e, h), (dx + l - e, h - 5.0)));
            paths.push(line(Role::Notch, (dx + l, 0.0), (dx + l, 5.0)));
        }
        // 左脇のあき止まり（表から見た図で、前は右の端、後ろは左の端）。腰丈より上はひだを縫い止められないので腰丈以上
        let zy = h - zip_length(m);
        let (zx, zd) = if front { (dx + w, -1.0) } else { (dx, 1.0) };
        paths.push(line(Role::Notch, (zx + 0.1 * zd, zy), (zx + 5.1 * zd, zy)));
        let gx = dx + m.pleat_depth + m.pitch() / 2.0;
        paths.push(line(Role::Grain, (gx, h * 0.2), (gx, h * 0.8)));
        let (side, ja, en) = if front {
            ("Front", "前スカート", "FRONT")
        } else {
            ("Back", "後ろスカート", "BACK")
        };
        out.push(Piece {
            name: format!("{side}Pleat"),
            paths,
            labels: vec![Label {
                at: pt(dx + w * 0.5, h * 0.5),
                text_en: en.into(),
                text_ja: format!("{ja}（表から見て、ひだ山を左の置き線へたたむ）"),
                height: 8.0,
            }],
            outside: (dx - 100.0, -extra - 100.0),
        });
    }
    let belt_h = 2.0 * m.belt_width;
    out.push(crate::belt::even_waistband(
        m.waist + m.waist_ease,
        belt_h,
        -(belt_h + extra + gap),
        4,
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_drafts() {
        let m = PleatMeasurements::default();
        let ps = pleat_skirt(&m).unwrap();
        assert_eq!(ps.len(), 3);
        // ウエストで折り込む量の合計 = 布の幅 − 仕上がりのウエスト
        let take = m.pleats * (2.0 * m.pleat_depth + m.waist_take());
        assert!((m.cloth_width() - take - m.half_waist()).abs() < 1e-9);
        // 右端から d に最後の置き線（脇の縫い目はひだの奥の真ん中）
        let (folds, place) = pleat_lines(&m);
        assert_eq!((folds.len(), place.len()), (8, 8));
        assert!((m.cloth_width() - place[7] - m.pleat_depth).abs() < 1e-9);
        // ひだ山から次の置き線までが見える幅 P
        for k in 0..8 {
            assert!((place[k] - folds[k] - m.pitch()).abs() < 1e-9);
        }
        assert_eq!(
            ps[0].paths.iter().filter(|p| p.role == Role::Dart).count(),
            24
        );
    }

    #[test]
    fn rejects_bad_values() {
        let bad = |f: &dyn Fn(&mut PleatMeasurements)| {
            let mut m = PleatMeasurements::default();
            f(&mut m);
            validate_pleat(&m).unwrap_err().0
        };
        assert_eq!(bad(&|m| m.pleats = 7.5), "pleats");
        assert_eq!(bad(&|m| m.pleats = 3.0), "pleats");
        assert_eq!(bad(&|m| m.pleat_depth = 60.0), "pleat_depth");
        assert_eq!(bad(&|m| m.hip = 600.0), "hip");
        assert_eq!(bad(&|m| m.hip_depth = 550.0), "hip_depth");
    }
}
