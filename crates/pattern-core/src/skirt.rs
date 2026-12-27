//! タイトスカートの製図式（独自定義）。
//!
//! 座標は各パーツの左下を原点に、x は右、y は上、裾線が y = 0。すべての座標は採寸パラメータの式で
//! 組み立てるので、製図後に SolidCraft で採寸値を変えると型紙が追従する。

use crate::expr::Expr;
use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
use crate::sizes::{SIZES, size};

/// スカート（タイト・A ライン・フレア・ギャザー・プリーツ）の縫い代の上限（mm、仮の決め K-13。身頃原型と同じ）。
pub const SEAM_ALLOWANCE_MAX: f64 = 30.0;
/// スカート（タイト・A ライン・フレア・ギャザー・プリーツ）の裾の折り代の上限（mm、仮の決め K-13）。
pub const HEM_ALLOWANCE_MAX: f64 = 150.0;

/// ウエスト（体の寸法）の範囲（mm、仮の決め V-14）。スカート・パンツ・身頃で同じ。号の表は 48〜92 cm。
pub const WAIST_RANGE: (f64, f64) = (400.0, 1500.0);
/// ヒップ（体の寸法）の範囲（mm、仮の決め V-14）。タイト・A ライン・プリーツ・パンツで同じ。号の表は 56〜104 cm。
pub const HIP_RANGE: (f64, f64) = (500.0, 2000.0);
/// 腰丈（体の寸法）の範囲（mm、仮の決め V-14）。タイト・A ライン・パンツで同じ。号の表は 12〜22 cm。
pub const HIP_DEPTH_RANGE: (f64, f64) = (80.0, 300.0);
/// スカート（タイト・A ライン・プリーツ）のヒップのゆとりの上限（mm、仮の決め V-14）。既定は 4 cm。
pub const SKIRT_HIP_EASE_MAX: f64 = 300.0;
/// フレア・ギャザーのウエストのゆとりの上限（mm、仮の決め V-14）。既定は 1 cm。
pub const WAIST_EASE_MAX: f64 = 200.0;
/// ベルト幅の範囲（mm、仮の決め V-14）。スカートとパンツで同じ。既定は 3 cm。
pub const BELT_WIDTH_RANGE: (f64, f64) = (10.0, 100.0);

/// 値が範囲の外なら「（項目名）は A〜B mm にしてください」で止める（ブラウザ版は出口で cm に直す。V-13）。
pub fn check_range_mm(
    name: &str,
    v: f64,
    ja: &str,
    (lo, hi): (f64, f64),
) -> Result<(), (String, String)> {
    if (lo..=hi).contains(&v) {
        return Ok(());
    }
    let (lo, hi) = (Expr::mm(lo).text, Expr::mm(hi).text);
    Err(err(name, format!("{ja}は {lo}〜{hi} mm にしてください")))
}

/// [`check_range_mm`] の、文を cm で書く版（ブラウザ版だけの製図: フレア・ギャザー・プリーツ）。
pub fn check_range_cm(
    name: &str,
    v: f64,
    ja: &str,
    (lo, hi): (f64, f64),
) -> Result<(), (String, String)> {
    if (lo..=hi).contains(&v) {
        return Ok(());
    }
    let (lo, hi) = (lo / 10.0, hi / 10.0);
    Err(err(name, format!("{ja}は {lo}〜{hi} cm にしてください")))
}

/// 値が上限を超えたら「（項目名）は B mm 以下にしてください」で止める。
pub fn check_max_mm(name: &str, v: f64, ja: &str, hi: f64) -> Result<(), (String, String)> {
    if v <= hi {
        return Ok(());
    }
    let hi = Expr::mm(hi).text;
    Err(err(name, format!("{ja}は {hi} mm 以下にしてください")))
}

/// タイトスカートの採寸値と製図の設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct SkirtMeasurements {
    pub waist: f64,
    pub hip: f64,
    pub hip_depth: f64,
    pub length: f64,
    pub hip_ease: f64,
    pub waist_ease: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    pub belt_width: f64,
    /// 脇の曲線の中間点を外へ動かす量（R5）。上限 0.04 × D は、脇の線がヒップ線より外へふくらまない範囲
    /// （solidcraft-cli 0.65.0 で 0.044 × D から 0.003 mm はみ出した）。
    pub side_curve_adj: f64,
    /// ウエスト線の中間点を上へ動かす量（R5）。
    pub waist_curve_adj: f64,
}

impl Default for SkirtMeasurements {
    fn default() -> Self {
        SkirtMeasurements {
            waist: 640.0,
            hip: 910.0,
            hip_depth: 180.0,
            length: 600.0,
            hip_ease: 40.0,
            waist_ease: 10.0,
            seam_allowance: 10.0,
            hem_allowance: 40.0,
            belt_width: 30.0,
            side_curve_adj: 0.0,
            waist_curve_adj: 0.0,
        }
    }
}

impl SkirtMeasurements {
    /// 項目名、値、日本語名（パラメータの comment と理由の文に使う）。順はパラメータの順。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 11] {
        [
            ("waist", self.waist, "ウエスト"),
            ("hip", self.hip, "ヒップ"),
            ("hip_depth", self.hip_depth, "腰丈"),
            ("length", self.length, "スカート丈"),
            ("hip_ease", self.hip_ease, "ヒップゆとり"),
            ("waist_ease", self.waist_ease, "ウエストゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
            ("belt_width", self.belt_width, "ベルト幅"),
            ("side_curve_adj", self.side_curve_adj, "脇の曲線の調整"),
            ("waist_curve_adj", self.waist_curve_adj, "ウエスト線の調整"),
        ]
    }

    /// 値の置き場所（ブラウザ版が入力から読むとき用）。
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 11] {
        [
            ("waist", &mut self.waist),
            ("hip", &mut self.hip),
            ("hip_depth", &mut self.hip_depth),
            ("length", &mut self.length),
            ("hip_ease", &mut self.hip_ease),
            ("waist_ease", &mut self.waist_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("belt_width", &mut self.belt_width),
            ("side_curve_adj", &mut self.side_curve_adj),
            ("waist_curve_adj", &mut self.waist_curve_adj),
        ]
    }

    /// `H − W`（1/4 身頃あたりのヒップとウエストの差）。
    fn d(&self) -> f64 {
        (self.hip + self.hip_ease) / 4.0 - (self.waist + self.waist_ease) / 4.0
    }
}

const ADJUSTMENTS: [&str; 2] = ["side_curve_adj", "waist_curve_adj"];

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない採寸値を、項目名と理由で返す。
pub fn validate(m: &SkirtMeasurements) -> Result<(), (String, String)> {
    for (name, v, ja) in m.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
        if v <= 0.0 && !ADJUSTMENTS.contains(&name) {
            return Err(err(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    // 体の寸法とベルト幅の範囲（V-14）。号の表・既定はどれも中
    check_range_mm("waist", m.waist, "ウエスト", WAIST_RANGE)?;
    check_range_mm("hip", m.hip, "ヒップ", HIP_RANGE)?;
    check_range_mm("hip_depth", m.hip_depth, "腰丈", HIP_DEPTH_RANGE)?;
    check_max_mm("hip_ease", m.hip_ease, "ヒップゆとり", SKIRT_HIP_EASE_MAX)?;
    check_range_mm("belt_width", m.belt_width, "ベルト幅", BELT_WIDTH_RANGE)?;
    if m.waist + m.waist_ease >= m.hip + m.hip_ease {
        return Err(err(
            "waist",
            "ウエスト（ゆとり込み）はヒップ（ゆとり込み）より小さくしてください",
        ));
    }
    if m.hip_depth >= m.length {
        return Err(err("hip_depth", "腰丈はスカート丈より短くしてください"));
    }
    // 地の目線は裾から 150 の高さから 丈 − 150 まで引くので、丈が短すぎると線にならない
    if m.length < 350.0 {
        return Err(err("length", "スカート丈は 350 mm 以上にしてください"));
    }
    if m.length > 1500.0 {
        return Err(err("length", "スカート丈は 1500 mm 以下にしてください"));
    }
    if m.seam_allowance > SEAM_ALLOWANCE_MAX {
        return Err(err(
            "seam_allowance",
            format!("縫い代は {SEAM_ALLOWANCE_MAX} mm 以下にしてください"),
        ));
    }
    if m.hem_allowance > HEM_ALLOWANCE_MAX {
        return Err(err(
            "hem_allowance",
            format!(
                "裾の折り代は縫い代（{} mm）以上 {HEM_ALLOWANCE_MAX} mm 以下にしてください",
                Expr::mm(m.seam_allowance).text
            ),
        ));
    }
    if m.seam_allowance > m.hem_allowance {
        return Err(err(
            "seam_allowance",
            "縫い代は裾の折り代以下にしてください",
        ));
    }
    let d = m.d();
    if m.side_curve_adj < -0.2 * d || m.side_curve_adj > 0.04 * d {
        return Err(err(
            "side_curve_adj",
            format!(
                "脇の曲線の調整は {:.1}〜{:.1} mm にしてください",
                -0.2 * d,
                0.04 * d
            ),
        ));
    }
    if m.waist_curve_adj.abs() > 15.0 {
        return Err(err(
            "waist_curve_adj",
            "ウエスト線の調整は −15〜15 mm にしてください",
        ));
    }
    Ok(())
}

/// 製図はできるが一般的な範囲を外れる値（R3）。範囲は 7 号の 0.7 倍から 11 号の 1.5 倍（ヒップの下限は子どもの表も入る 0.6 倍）、丈は 300〜1000 mm。
pub fn warnings(m: &SkirtMeasurements) -> Vec<(String, String)> {
    let (_, w7, h7) = SIZES[0];
    let (_, w11, h11) = SIZES[2];
    let checks = [
        ("waist", m.waist, "ウエスト", 0.7 * w7, 1.5 * w11),
        // 子どもの表（ヒップ 56 cm から）も入るように下限を下げる（パンツと同じ）
        ("hip", m.hip, "ヒップ", 0.6 * h7, 1.5 * h11),
        ("length", m.length, "スカート丈", 300.0, 1000.0),
    ];
    checks
        .into_iter()
        .filter(|&(_, v, _, lo, hi)| v < lo || v > hi)
        .map(|(name, _, ja, lo, hi)| {
            err(
                name,
                format!(
                    "{ja}が一般的な範囲（{}〜{} mm）を外れています",
                    Expr::mm(lo).text,
                    Expr::mm(hi).text
                ),
            )
        })
        .collect()
}

/// SolidCraft に足すパラメータ。先頭にサイズ表の 6 つ、続いて採寸値の項目。
/// `size` が表にある号なら `waist` と `hip` はその号のパラメータを参照する。`None` か表に無い号なら数値のまま。
pub fn params(m: &SkirtMeasurements, size_name: Option<&str>) -> Vec<ParamDef> {
    let mut out = Vec::new();
    for (n, w, h) in SIZES {
        out.push(ParamDef {
            name: format!("size{n}_waist"),
            value_mm: w,
            expression: None,
            comment: format!("{n} 号のウエスト"),
        });
        out.push(ParamDef {
            name: format!("size{n}_hip"),
            value_mm: h,
            expression: None,
            comment: format!("{n} 号のヒップ"),
        });
    }
    let sized = size_name.filter(|s| size(s).is_some());
    for (name, v, ja) in m.fields() {
        let expression = match (name, sized) {
            ("waist" | "hip", Some(s)) => Some(format!("size{s}_{name}")),
            _ => None,
        };
        out.push(ParamDef {
            name: name.to_string(),
            value_mm: v,
            expression,
            comment: ja.to_string(),
        });
    }
    out
}

/// 製図に使う式。
struct Vars {
    length: Expr,
    hip_depth: Expr,
    hem_drop: Expr,
    seam: Expr,
    d: Expr,
    side_adj: Expr,
    waist_adj: Expr,
    belt_len: Expr,
    belt_h: Expr,
    belt_y0: Expr,
    wf: Expr,
    wb: Expr,
}

impl Vars {
    fn new(m: &SkirtMeasurements) -> Vars {
        let p = |n: &str, v: f64| Expr::param(n, v);
        let h = (p("hip", m.hip) + p("hip_ease", m.hip_ease)).scale(0.25);
        let w = (p("waist", m.waist) + p("waist_ease", m.waist_ease)).scale(0.25);
        let belt_h = p("belt_width", m.belt_width).scale(2.0);
        Vars {
            length: p("length", m.length),
            hip_depth: p("hip_depth", m.hip_depth),
            seam: p("seam_allowance", m.seam_allowance),
            hem_drop: Expr::mm(0.0)
                - (p("hem_allowance", m.hem_allowance) - p("seam_allowance", m.seam_allowance)),
            d: h.clone() - w,
            side_adj: p("side_curve_adj", m.side_curve_adj),
            waist_adj: p("waist_curve_adj", m.waist_curve_adj),
            belt_len: p("waist", m.waist) + p("waist_ease", m.waist_ease) + Expr::mm(30.0),
            belt_y0: Expr::mm(0.0)
                - (belt_h.clone() + p("hem_allowance", m.hem_allowance) + Expr::mm(100.0)),
            belt_h,
            wf: h.clone() + Expr::mm(5.0),
            wb: h - Expr::mm(5.0),
        }
    }
}

fn pt(x: Expr, y: Expr) -> Pt {
    Pt { x, y }
}

fn polyline(role: Role, pts: Vec<Pt>, closed: bool) -> Path {
    Path {
        role,
        curve: Curve::Polyline { pts, closed },
    }
}

fn spline(role: Role, pts: Vec<Pt>) -> Path {
    Path {
        role,
        curve: Curve::Spline { pts },
    }
}

/// 身頃 1 枚の形。
struct Body {
    name: &'static str,
    width: Expr,
    /// 中心のウエストの高さ（前は length、後ろは length − 10）。
    center_top: Expr,
    /// x のずらし（後ろは Wf + 100）。
    dx: Expr,
    /// ダーツの長さ: 脇側、中心側。
    darts: (f64, f64),
    label: (&'static str, &'static str),
    /// A ラインの裾の脇の広がり（`None` ならタイトスカート）。
    flare: Option<Expr>,
    /// 裏地なら裾を `LINING_RAISE` 上げ、裾の縫い代を `LINING_HEM` にする。
    lining: bool,
}

/// 裏地の裾は表地の裾から 25 mm 上、裾の縫い代 30 mm（三つ折り）。
pub const LINING_RAISE: f64 = 25.0;
pub const LINING_HEM: f64 = 30.0;

fn body(v: &Vars, b: Body) -> Piece {
    let x = |e: Expr| {
        if b.dx.text == "0" {
            e
        } else {
            b.dx.clone() + e
        }
    };
    let at = |ex: Expr, ey: Expr| pt(x(ex), ey);
    let zero = || Expr::mm(0.0);
    let hip_y = v.length.clone() - v.hip_depth.clone();
    let side_top_x = b.width.clone() - v.d.clone().scale(0.4);
    let side_top_y = v.length.clone() + Expr::mm(10.0);

    // ウエスト線: 脇端 S から中心端 C へ、1/3 点と 2/3 点を waist_curve_adj だけ上げる
    let (sx, sy) = (side_top_x.clone(), side_top_y.clone());
    let (cx, cy) = (zero(), b.center_top.clone());
    let pass = |k: f64| {
        let px = sx.clone() + (cx.clone() - sx.clone()).scale(k);
        let py = sy.clone() + (cy.clone() - sy.clone()).scale(k) + v.waist_adj.clone();
        (px, py)
    };
    let (p1x, p1y) = pass(1.0 / 3.0);
    let (p2x, p2y) = pass(2.0 / 3.0);

    let side_curve = |role: Role| {
        spline(
            role,
            vec![
                at(b.width.clone(), hip_y.clone()),
                at(
                    b.width.clone() - v.d.clone().scale(0.1) + v.side_adj.clone(),
                    v.length.clone() - v.hip_depth.clone().scale(0.5),
                ),
                at(sx.clone(), sy.clone()),
            ],
        )
    };
    let waist_line = |role: Role| {
        spline(
            role,
            vec![
                at(sx.clone(), sy.clone()),
                at(p1x.clone(), p1y.clone()),
                at(p2x.clone(), p2y.clone()),
                at(cx.clone(), cy.clone()),
            ],
        )
    };
    // 裾 → 脇直線 → 脇曲線 → ウエスト線 → 中心。hem_y は裾の高さ。
    let outline = |role: Role, hem_y: Expr, hem_s0: Expr| {
        let mut first = match &b.flare {
            None => vec![polyline(
                role,
                vec![
                    at(zero(), hem_y.clone()),
                    at(b.width.clone(), hem_y.clone()),
                    at(b.width.clone(), hip_y.clone()),
                ],
                false,
            )],
            Some(flare) => {
                let rise = (flare.clone() * flare.clone()) / hip_y.clone().scale(2.0);
                let drop = hip_y.clone() - rise.clone();
                let on_side = |y: &Expr| {
                    if y.text == "0" {
                        (b.width.clone() + flare.clone(), rise.clone())
                    } else {
                        (
                            b.width.clone()
                                + (flare.clone() * (drop.clone() - y.clone())) / drop.clone(),
                            y.clone() + rise.clone(),
                        )
                    }
                };
                let (cx, cy) = on_side(&hem_s0);
                let (side_x, side_y) = if role == Role::Stitch {
                    (cx.clone(), cy.clone())
                } else {
                    let m = rise.clone().scale(2.0) / cx.clone();
                    let ut = m.clone() * drop.clone() - flare.clone();
                    let den = Expr::mm(1.0) + m.clone() * m.clone();
                    let ux = ut.clone().scale(2.0) / den.clone() + flare.clone();
                    let uy = (m.clone() * ut).scale(2.0) / den - drop.clone();
                    (
                        cx.clone() + (ux * (hem_y.clone() - hem_s0.clone())) / uy,
                        hem_y.clone() + rise.clone(),
                    )
                };
                let mut side = vec![at(side_x.clone(), side_y.clone())];
                if role != Role::Stitch {
                    side.push(at(cx.clone(), cy.clone()));
                }
                side.push(at(b.width.clone(), hip_y.clone()));
                vec![
                    spline(
                        role,
                        vec![
                            at(zero(), hem_y.clone()),
                            at(
                                side_x.clone().scale(0.5),
                                if hem_y.text == "0" {
                                    rise.clone().scale(0.25)
                                } else {
                                    hem_y.clone() + rise.clone().scale(0.25)
                                },
                            ),
                            at(side_x.clone(), side_y.clone()),
                        ],
                    ),
                    polyline(role, side, false),
                ]
            }
        };
        first.extend([
            side_curve(role),
            waist_line(role),
            polyline(
                role,
                vec![at(zero(), b.center_top.clone()), at(zero(), hem_y)],
                false,
            ),
        ]);
        first
    };
    let (hem_s, hem_a) = if b.lining {
        (
            Expr::mm(LINING_RAISE),
            Expr::mm(LINING_RAISE - LINING_HEM) + v.seam.clone(),
        )
    } else {
        (zero(), v.hem_drop.clone())
    };
    let mut paths = outline(Role::Stitch, hem_s.clone(), hem_s.clone());
    paths.extend(outline(Role::AllowanceBase, hem_a, hem_s));

    // ダーツ: ウエスト線の通過点を口の中心に、幅 0.3 × D
    let half = v.d.clone().scale(0.15);
    for ((px, py), len) in [((p1x, p1y), b.darts.0), ((p2x, p2y), b.darts.1)] {
        paths.push(polyline(
            Role::Dart,
            vec![
                at(px.clone() + half.clone(), py.clone()),
                at(px.clone(), py.clone() - Expr::mm(len)),
                at(px - half.clone(), py),
            ],
            false,
        ));
    }

    let mid = b.width.clone().scale(0.5);
    paths.push(polyline(
        Role::Grain,
        vec![
            at(mid.clone(), Expr::mm(150.0)),
            at(mid.clone(), v.length.clone() - Expr::mm(150.0)),
        ],
        false,
    ));
    paths.push(polyline(
        Role::Notch,
        vec![
            at(b.width.clone(), hip_y.clone()),
            at(b.width.clone() - Expr::mm(5.0), hip_y.clone()),
        ],
        false,
    ));

    let label = Label {
        at: at(mid, hip_y + Expr::mm(60.0)),
        text_en: b.label.0.to_string(),
        text_ja: b.label.1.to_string(),
        height: 8.0,
    };
    Piece {
        name: b.name.to_string(),
        paths,
        labels: vec![label],
        outside: (b.dx.value - 100.0, -100.0),
    }
}

fn waistband(v: &Vars) -> Piece {
    waistband_piece(v.belt_len.clone(), v.belt_h.clone(), v.belt_y0.clone())
}

/// ウエストベルト（長さ `l`、高さ `h`、下端の y が `y0` の長方形）。スカートとパンツで使う。
pub fn waistband_piece(l: Expr, h: Expr, y0: Expr) -> Piece {
    let zero = || Expr::mm(0.0);
    let rect = |role: Role| {
        polyline(
            role,
            vec![
                pt(zero(), y0.clone()),
                pt(l.clone(), y0.clone()),
                pt(l.clone(), y0.clone() + h.clone()),
                pt(zero(), y0.clone() + h.clone()),
            ],
            true,
        )
    };
    // 地の目線は横。ラベルと重ならないよう下半分の中央に引く。
    // 両端から 5 cm 内まで。ベルトが 20 cm より短いとき（ウエストがごく小さい）は両端から長さの 1/4 内まで
    // （5 cm のままだと、長さが 10 cm 前後で線が消えて用尺が止まる）
    let gy = y0.clone() + h.clone().scale(0.25);
    let inset = if l.value < 200.0 {
        l.clone().scale(0.25)
    } else {
        Expr::mm(50.0)
    };
    let grain = polyline(
        Role::Grain,
        vec![pt(inset.clone(), gy.clone()), pt(l.clone() - inset, gy)],
        false,
    );
    let label = Label {
        at: pt(l.clone().scale(0.5), y0.clone() + h.clone().scale(0.5)),
        text_en: "WAISTBAND".into(),
        text_ja: "ウエストベルト".into(),
        height: 8.0,
    };
    Piece {
        name: "Waistband".into(),
        paths: vec![rect(Role::Stitch), rect(Role::AllowanceBase), grain],
        labels: vec![label],
        outside: (-100.0, y0.value - 100.0),
    }
}

/// ダーツの長さの倍率（仮の決め B-25）: 大人の既定の腰丈 180 mm より短いと、比例して短くする（子どもの号でダーツの先が腰の線を越えない）。
/// 腰丈は数値で使う（プラグインのパラメータ式にはしない）。
pub(crate) fn dart_scale(m: &SkirtMeasurements) -> f64 {
    (m.hip_depth / 180.0).min(1.0)
}

/// タイトスカートの型紙: 前スカート、後ろスカート、ウエストベルトの順。
pub fn tight_skirt(m: &SkirtMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate(m)?;
    Ok(skirt_pieces(m, None))
}

/// スカートの 3 パーツ。`flare` があれば A ライン（`crate::aline`）。
pub(crate) fn skirt_pieces(m: &SkirtMeasurements, flare: Option<Expr>) -> Vec<Piece> {
    let v = Vars::new(m);
    let k = dart_scale(m);
    let front = body(
        &v,
        Body {
            name: "FrontSkirt",
            width: v.wf.clone(),
            center_top: v.length.clone(),
            dx: Expr::mm(0.0),
            darts: (80.0 * k, 90.0 * k),
            label: ("FRONT", "前スカート"),
            flare: flare.clone(),
            lining: false,
        },
    );
    let back = body(
        &v,
        Body {
            name: "BackSkirt",
            width: v.wb.clone(),
            center_top: v.length.clone() - Expr::mm(10.0),
            dx: match &flare {
                None => v.wf.clone() + Expr::mm(100.0),
                Some(f) => v.wf.clone() + f.clone() + Expr::mm(100.0),
            },
            darts: (115.0 * k, 130.0 * k),
            label: ("BACK", "後ろスカート"),
            flare,
            lining: false,
        },
    );
    vec![front, back, waistband(&v)]
}

#[cfg(test)]
#[path = "skirt_tests.rs"]
mod tests;

/// 前・後ろスカートの裏地（タイト / A ライン）。表地と同じ位置に作る（置き場所は呼ぶ側で動かす）。
pub fn skirt_linings(m: &SkirtMeasurements, flare: Option<f64>) -> Vec<Piece> {
    let v = Vars::new(m);
    let k = dart_scale(m);
    let flare = flare.map(|f| Expr::param("flare", f));
    vec![
        body(
            &v,
            Body {
                name: "FrontLining",
                width: v.wf.clone(),
                center_top: v.length.clone(),
                dx: Expr::mm(0.0),
                darts: (80.0 * k, 90.0 * k),
                label: ("FRONT LINING", "前スカート裏地"),
                flare: flare.clone(),
                lining: true,
            },
        ),
        body(
            &v,
            Body {
                name: "BackLining",
                width: v.wb.clone(),
                center_top: v.length.clone() - Expr::mm(10.0),
                dx: match &flare {
                    None => v.wf.clone() + Expr::mm(100.0),
                    Some(f) => v.wf.clone() + f.clone() + Expr::mm(100.0),
                },
                darts: (115.0 * k, 130.0 * k),
                label: ("BACK LINING", "後ろスカート裏地"),
                flare,
                lining: true,
            },
        ),
    ]
}
