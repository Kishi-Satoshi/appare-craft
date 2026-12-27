//! 1 枚袖（まっすぐな袖、カフスなし）の製図式（独自定義）。
//!
//! 身頃原型の袖ぐりの通過点から袖ぐりの長さを見積もり、袖山の高さを袖ぐりの長さから決める。袖山の曲線の
//! 長さは、プラグインが実測して `sleeve_cap_adjust`（k）で合わせる。式は計画
//! `docs/superpowers/plans/2026-12-15-sleeve.md` の「製図式」のとおり。特定の原型の係数は使わない。
//!
//! 座標は身頃と同じスケッチの座標（mm、上が +y）。袖口が y = 0、袖山の頂点が (sleeve_x0, sleeve_length)。

use crate::bodice::{BodiceMeasurements, armhole_points, validate_bodice};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
use crate::skirt::check_max_mm;

/// 袖の採寸値と設定（mm）。縫い代は身頃の `seam_allowance` を使う。
#[derive(Debug, Clone, PartialEq)]
pub struct SleeveOptions {
    pub sleeve_length: f64,
    pub cuff_width: f64,
    pub cap_ease: f64,
    pub sleeve_hem_allowance: f64,
}

impl Default for SleeveOptions {
    fn default() -> Self {
        SleeveOptions {
            sleeve_length: 550.0,
            cuff_width: 240.0,
            cap_ease: 10.0,
            sleeve_hem_allowance: 30.0,
        }
    }
}

impl SleeveOptions {
    /// 項目名、値、日本語名。順はパラメータの順。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            ("sleeve_length", self.sleeve_length, "袖丈"),
            ("cuff_width", self.cuff_width, "袖口幅"),
            ("cap_ease", self.cap_ease, "袖山のいせ分"),
            (
                "sleeve_hem_allowance",
                self.sleeve_hem_allowance,
                "袖口の折り代",
            ),
        ]
    }

    /// 値の置き場所（プラグインが入力やデザインから読むとき用）。
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 4] {
        [
            ("sleeve_length", &mut self.sleeve_length),
            ("cuff_width", &mut self.cuff_width),
            ("cap_ease", &mut self.cap_ease),
            ("sleeve_hem_allowance", &mut self.sleeve_hem_allowance),
        ]
    }
}

/// 袖山の高さ = この係数 × (後ろ + 前の袖ぐりの見積もり)。
pub const CAP_HEIGHT_RATIO: f64 = 0.31;
/// 袖山の曲線の長さが k に対して変わる傾き（mm/mm）の見積もり。1 回目の補正に使う。
pub const CAP_SLOPE: f64 = -1.96;
/// 袖山の曲線の通過点: 弦の上の位置（袖下から頂点へ 0〜1）と、弦に垂直に外へずらす量（負はくぼみ）。
const BACK_BULGE: [(f64, f64); 2] = [(0.3, -2.0), (0.75, 12.0)];
const FRONT_BULGE: [(f64, f64); 2] = [(0.3, -6.0), (0.75, 13.0)];
/// 身頃の後ろの右端から袖の前の袖下までのあき。
const GAP: f64 = 100.0;

/// 袖の製図に使う式（パラメータの参照）と、そのパラメータの式。
struct Vars {
    /// (パラメータ名, パラメータの式, その値の参照)
    defs: Vec<(String, Option<String>, Expr, String)>,
}

impl Vars {
    fn get(&self, name: &str) -> Expr {
        self.defs
            .iter()
            .find(|(n, ..)| n == name)
            .map(|(_, _, e, _)| e.clone())
            .expect("known sleeve parameter")
    }
}

/// 折れ線の長さの式（`hypot` の和）。
fn polyline_length(pts: &[(Expr, Expr)]) -> Expr {
    let mut it = pts.windows(2).map(|w| {
        Expr::hypot(
            w[1].0.clone() - w[0].0.clone(),
            w[1].1.clone() - w[0].1.clone(),
        )
    });
    let first = it.next().expect("two or more points");
    it.fold(first, |acc, e| acc + e)
}

fn vars(m: &BodiceMeasurements, o: &SleeveOptions, k: f64) -> Vars {
    let mut defs: Vec<(String, Option<String>, Expr, String)> = Vec::new();
    for (name, v, ja) in o.fields() {
        defs.push((name.into(), None, Expr::param(name, v), ja.into()));
    }
    // 名前つきのパラメータにする（式は値を、参照は名前を持つ）
    let named = |defs: &mut Vec<_>, name: &str, e: Expr, ja: &str| -> Expr {
        let r = Expr::param(name, e.value);
        defs.push((name.to_string(), Some(e.text), r.clone(), ja.to_string()));
        r
    };
    let p = |n: &str, v: f64| Expr::param(n, v);
    let back_est = named(
        &mut defs,
        "sleeve_back_armhole_est",
        polyline_length(&armhole_points(m, false)),
        "後ろの袖ぐりの長さの見積もり",
    );
    let front_est = named(
        &mut defs,
        "sleeve_front_armhole_est",
        polyline_length(&armhole_points(m, true)),
        "前の袖ぐりの長さの見積もり",
    );
    let ch = named(
        &mut defs,
        "sleeve_cap_height",
        if m.shoulder_pad == 0.0 {
            (back_est.clone() + front_est.clone()).scale(CAP_HEIGHT_RATIO)
        } else {
            // 肩パッドの分（仮の決め J-13）: 肩先が上がって袖ぐりが長くなる分を袖幅に回さず、袖山を厚さの分だけ高くする
            (back_est.clone() + front_est.clone()).scale(CAP_HEIGHT_RATIO)
                + Expr::mm(m.shoulder_pad)
        },
        "袖山の高さ",
    );
    let k = Expr::param("sleeve_cap_adjust", k);
    defs.push((
        "sleeve_cap_adjust".into(),
        None,
        k.clone(),
        "袖山の長さの補正（自動）".into(),
    ));
    let half_ease = p("cap_ease", o.cap_ease).scale(0.5);
    let back_slant = named(
        &mut defs,
        "sleeve_back_slant",
        back_est + half_ease.clone() - k.clone(),
        "後ろの袖山の斜線",
    );
    let front_slant = named(
        &mut defs,
        "sleeve_front_slant",
        front_est + half_ease - k,
        "前の袖山の斜線",
    );
    let half = |s: &Expr| (s.clone() * s.clone() - ch.clone() * ch.clone()).sqrt();
    let back_half = half(&back_slant);
    let front_half = half(&front_slant);
    named(&mut defs, "sleeve_back_half", back_half, "後ろの袖幅");
    let xf = named(&mut defs, "sleeve_front_half", front_half, "前の袖幅");
    // 後ろ身頃の右端 = 2Q + 100（前身頃の幅 Q + 5、あき 100、後ろ身頃の幅 Q − 5）
    let two_q = (p("bust", m.bust) + p("bust_ease", m.bust_ease)).scale(0.5);
    named(
        &mut defs,
        "sleeve_x0",
        two_q + Expr::mm(100.0 + GAP) + xf,
        "袖山の頂点の x",
    );
    named(
        &mut defs,
        "sleeve_y0",
        p("sleeve_length", o.sleeve_length) - ch,
        "袖下の点の y",
    );
    Vars { defs }
}

/// 袖の主な寸法（mm）。検証とプラグインの返り値用。
#[derive(Debug, Clone, PartialEq)]
pub struct SleeveSizes {
    pub back_armhole_est: f64,
    pub front_armhole_est: f64,
    pub cap_height: f64,
    pub back_slant: f64,
    pub front_slant: f64,
    pub back_half: f64,
    pub front_half: f64,
}

/// 袖の主な寸法。斜線が袖山の高さより短いと袖幅は NaN になる（`validate_sleeve` が拒否する）。
pub fn sleeve_sizes(m: &BodiceMeasurements, o: &SleeveOptions, k: f64) -> SleeveSizes {
    let v = vars(m, o, k);
    let g = |n: &str| v.get(n).value;
    SleeveSizes {
        back_armhole_est: g("sleeve_back_armhole_est"),
        front_armhole_est: g("sleeve_front_armhole_est"),
        cap_height: g("sleeve_cap_height"),
        back_slant: g("sleeve_back_slant"),
        front_slant: g("sleeve_front_slant"),
        back_half: g("sleeve_back_half"),
        front_half: g("sleeve_front_half"),
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない値を、項目名と理由で返す。身頃の採寸値も検証する。
/// 袖下の長さ（袖丈 − 袖山の高さ）の下限（mm）。短めの半袖まで。
pub const MIN_UNDERARM: f64 = 80.0;
/// 袖丈の上限（mm、仮の決め V-14）。号の表は 67 cm まで。
pub const SLEEVE_LENGTH_MAX: f64 = 900.0;

pub fn validate_sleeve(
    m: &BodiceMeasurements,
    o: &SleeveOptions,
    k: f64,
) -> Result<(), (String, String)> {
    validate_bodice(m)?;
    for (name, v, ja) in o.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
    }
    if !k.is_finite() {
        return Err(err(
            "sleeve_cap_adjust",
            "袖山の長さの補正が数値ではありません",
        ));
    }
    if !(0.0..=30.0).contains(&o.cap_ease) {
        return Err(err("cap_ease", "袖山のいせ分は 0〜30 mm にしてください"));
    }
    if o.sleeve_hem_allowance <= m.seam_allowance || o.sleeve_hem_allowance > 60.0 {
        return Err(err(
            "sleeve_hem_allowance",
            format!(
                "袖口の折り代は縫い代（{} mm）より大きく 60 mm 以下にしてください",
                Expr::mm(m.seam_allowance).text
            ),
        ));
    }
    let s = sleeve_sizes(m, o, k);
    for (slant, side) in [(s.back_slant, "後ろ"), (s.front_slant, "前")] {
        if slant.is_nan() || slant <= s.cap_height + 20.0 {
            return Err(err(
                "cap_ease",
                format!("{side}の袖山の斜線が短すぎます（袖山の高さ + 20 mm 以下です）"),
            ));
        }
    }
    let min_len = s.cap_height + MIN_UNDERARM;
    if o.sleeve_length.is_nan() || o.sleeve_length < min_len {
        return Err(err(
            "sleeve_length",
            format!(
                "袖丈は {} mm 以上にしてください（袖山の高さ + 80 mm）",
                Expr::mm((min_len * 10.0).ceil() / 10.0).text
            ),
        ));
    }
    check_max_mm("sleeve_length", o.sleeve_length, "袖丈", SLEEVE_LENGTH_MAX)?;
    let max_half = s.back_half.min(s.front_half);
    let half = o.cuff_width / 2.0;
    if !(60.0..=max_half).contains(&half) {
        return Err(err(
            "cuff_width",
            format!(
                "袖口幅は 120〜{} mm にしてください（袖幅を超えない幅）",
                Expr::mm((2.0 * max_half * 10.0).floor() / 10.0).text
            ),
        ));
    }
    Ok(())
}

/// SolidCraft に足す袖のパラメータ（身頃のパラメータは既にある前提）。`k` は `sleeve_cap_adjust` の値。
pub fn sleeve_params(m: &BodiceMeasurements, o: &SleeveOptions, k: f64) -> Vec<ParamDef> {
    vars(m, o, k)
        .defs
        .into_iter()
        .map(|(name, expression, e, comment)| ParamDef {
            name,
            value_mm: e.value,
            expression,
            comment,
        })
        .collect()
}

fn pt(x: Expr, y: Expr) -> Pt {
    Pt { x, y }
}

fn polyline(role: Role, pts: Vec<Pt>) -> Path {
    Path {
        role,
        curve: Curve::Polyline { pts, closed: false },
    }
}

/// 袖の型紙（スケッチ `Sleeve`）。`k` は `sleeve_cap_adjust` の値。
pub fn sleeve_piece(
    m: &BodiceMeasurements,
    o: &SleeveOptions,
    k: f64,
) -> Result<Piece, (String, String)> {
    validate_sleeve(m, o, k)?;
    let v = vars(m, o, k);
    let x0 = v.get("sleeve_x0");
    let y0 = v.get("sleeve_y0");
    let ch = v.get("sleeve_cap_height");
    let xb = v.get("sleeve_back_half");
    let xf = v.get("sleeve_front_half");
    let len = v.get("sleeve_length");
    let half_cuff = v.get("cuff_width").scale(0.5);
    let drop = v.get("sleeve_hem_allowance") - Expr::param("seam_allowance", m.seam_allowance);
    let zero = || Expr::mm(0.0);
    // 頂点からの相対座標 (rx, ry)（ry は袖下の高さから）を絶対座標へ
    let at = |rx: Expr, ry: Expr| pt(x0.clone() + rx, y0.clone() + ry);

    // 袖山の通過点と、外向きの単位法線（式）。front: 前（左）、そうでなければ後ろ（右）
    let bulge = |front: bool, t: f64, off: f64| -> ((Expr, Expr), (Expr, Expr)) {
        let (half, slant) = if front {
            (xf.clone(), v.get("sleeve_front_slant"))
        } else {
            (xb.clone(), v.get("sleeve_back_slant"))
        };
        // 弦: 袖下 (∓half, 0) → 頂点 (0, CH)。外向きの法線は 前 (−CH, xf)/斜線、後ろ (CH, xb)/斜線
        let sign = if front { -1.0 } else { 1.0 };
        let nx = ch.clone().scale(sign) / slant.clone();
        let ny = half.clone() / slant;
        let bx = half.scale(sign * (1.0 - t));
        let by = ch.clone().scale(t);
        let p = (bx + nx.clone().scale(off), by + ny.clone().scale(off));
        (p, (nx, ny))
    };
    let f_under = at(zero() - xf.clone(), zero());
    let b_under = at(xb.clone(), zero());
    let apex = pt(x0.clone(), len.clone());
    let mut cap_pts = vec![f_under.clone()];
    for &(t, off) in &FRONT_BULGE {
        let ((px, py), _) = bulge(true, t, off);
        cap_pts.push(at(px, py));
    }
    cap_pts.push(apex.clone());
    for &(t, off) in BACK_BULGE.iter().rev() {
        let ((px, py), _) = bulge(false, t, off);
        cap_pts.push(at(px, py));
    }
    cap_pts.push(b_under.clone());
    let cap = |role: Role| Path {
        role,
        curve: Curve::Spline {
            pts: cap_pts.clone(),
        },
    };
    let cuff_l = pt(x0.clone() - half_cuff.clone(), zero());
    let cuff_r = pt(x0.clone() + half_cuff.clone(), zero());
    let mut paths = vec![
        polyline(Role::Stitch, vec![cuff_l.clone(), f_under.clone()]),
        cap(Role::Stitch),
        polyline(Role::Stitch, vec![b_under.clone(), cuff_r.clone()]),
        polyline(Role::Stitch, vec![cuff_r.clone(), cuff_l.clone()]),
    ];
    // 縫い代の元線: 袖口を drop 下げ、袖下線は袖口の線で折り返した向きに伸ばす
    let spread = |half: Expr| ((half - half_cuff.clone()) * drop.clone()) / y0.clone();
    let ext_l = pt(
        x0.clone() - half_cuff.clone() - spread(xf.clone()),
        zero() - drop.clone(),
    );
    let ext_r = pt(
        x0.clone() + half_cuff.clone() + spread(xb.clone()),
        zero() - drop.clone(),
    );
    // 袖口の線を最初に引く（`sketch.offset` は最初の線から見て外の点 `outside` で向きを決める）
    paths.extend([
        polyline(Role::AllowanceBase, vec![ext_r.clone(), ext_l.clone()]),
        polyline(Role::AllowanceBase, vec![ext_l, cuff_l, f_under]),
        cap(Role::AllowanceBase),
        polyline(Role::AllowanceBase, vec![b_under, cuff_r, ext_r]),
    ]);
    // 地の目線
    paths.push(polyline(
        Role::Grain,
        vec![
            pt(x0.clone(), Expr::mm(50.0)),
            pt(x0.clone(), len.clone() - Expr::mm(50.0)),
        ],
    ));
    // 合印: 曲線から 0.1 mm 内から 5 mm。頂点（肩線に合わせる）、前は 0.3 の点に 1 本、後ろは 2 本
    paths.push(polyline(
        Role::Notch,
        vec![
            pt(x0.clone(), len.clone() - Expr::mm(0.1)),
            pt(x0.clone(), len.clone() - Expr::mm(5.1)),
        ],
    ));
    let notch = |front: bool, t: f64, off: f64| {
        let ((px, py), (nx, ny)) = bulge(front, t, off);
        polyline(
            Role::Notch,
            vec![
                at(
                    px.clone() - nx.clone().scale(0.1),
                    py.clone() - ny.clone().scale(0.1),
                ),
                at(px - nx.scale(5.1), py - ny.scale(5.1)),
            ],
        )
    };
    paths.push(notch(true, FRONT_BULGE[0].0, FRONT_BULGE[0].1));
    for &(t, off) in &BACK_BULGE {
        paths.push(notch(false, t, off));
    }
    Ok(Piece {
        name: "Sleeve".into(),
        paths,
        labels: vec![Label {
            at: at(xb.scale(0.4), Expr::mm(-60.0)),
            text_en: "SLEEVE".into(),
            text_ja: "袖".into(),
            height: 8.0,
        }],
        outside: (x0.value, -100.0),
    })
}

/// フレア袖の袖口の広がり（片側、mm）の範囲。0 は広げない。上限は袖下の長さの 0.6 倍まで。
pub const FLARE_RANGE: (f64, f64) = (20.0, 150.0);

/// 袖口を広げたフレア袖にする（`flare` は片側の広がり）。袖下の線は袖下の上端から、長さはそのままで外へ開き、
/// 端が上端より `flare` 外に来る。袖口は両端で袖下の線に直角、中央で水平な曲線（9 点）。袖口の縫い代は
/// 他の辺と同じ（縫い代の元線 = 仕上がり線、三つ折りの細い始末）。
pub fn flare_sleeve(piece: &Piece, flare: f64) -> Result<Piece, (String, String)> {
    let fail = |r: String| Err(("sleeve_flare".to_string(), r));
    let st: Vec<&Path> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect();
    if st.len() != 4 {
        return fail("袖の線の数が違います".into());
    }
    let xy = |p: &Pt| (p.x.value, p.y.value);
    let pts = |p: &Path| match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => {
            pts.iter().map(xy).collect::<Vec<_>>()
        }
    };
    let left = pts(st[0]); // 袖口の左 → 前の袖下の上端
    let right = pts(st[2]); // 後ろの袖下の上端 → 袖口の右
    let cap = match &st[1].curve {
        Curve::Spline { pts } => pts.clone(),
        _ => return fail("袖山が曲線ではありません".into()),
    };
    let (fu, bu) = (left[1], right[0]);
    let (cl, cr) = (left[0], right[1]);
    let x0 = (cl.0 + cr.0) / 2.0;
    let y_hem = cl.1;
    let under = fu.1 - y_hem; // 袖下の長さ（縦）
    if !flare.is_finite() || !(FLARE_RANGE.0..=FLARE_RANGE.1).contains(&flare) {
        return fail(format!(
            "袖口の広がりは 0 か {:.0}〜{:.0} cm にしてください",
            FLARE_RANGE.0 / 10.0,
            FLARE_RANGE.1 / 10.0
        ));
    }
    if flare > 0.6 * under {
        return fail(format!(
            "袖口の広がりは袖下の長さの 6 割（{:.1} cm）までにしてください",
            0.6 * under / 10.0
        ));
    }
    // 端: 袖下の上端から長さ under のまま、外へ flare（sin θ = flare / under）
    let s = flare / under;
    let c = (1.0 - s * s).sqrt();
    let er = (bu.0 + flare, bu.1 - under * c);
    let el = (fu.0 - flare, fu.1 - under * c);
    let center = (x0, y_hem);
    // 右の端から中央へ: 端では袖下の線（向き (s, −c)）に直角、中央で水平
    let half = |e: P, sign: f64| -> Vec<P> {
        let p = (-sign * c, -s); // 端から中央へ向かう、袖下の線に直角な向き
        let a = (e.0 - center.0).abs() / 3.0;
        let (p0, p1, p2, p3) = (
            e,
            (e.0 + a * p.0, e.1 + a * p.1),
            (center.0 + sign * a, center.1),
            center,
        );
        [0.0, 0.06, 0.35, 0.7]
            .iter()
            .map(|&t: &f64| {
                let u = 1.0 - t;
                let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                (
                    b0 * p0.0 + b1 * p1.0 + b2 * p2.0 + b3 * p3.0,
                    b0 * p0.1 + b1 * p1.1 + b2 * p2.1 + b3 * p3.1,
                )
            })
            .collect()
    };
    let mut hem = half(er, 1.0);
    hem.push(center);
    hem.extend(half(el, -1.0).into_iter().rev());
    let mk = |p: P| Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    };
    let poly = |role: Role, v: Vec<P>| Path {
        role,
        curve: Curve::Polyline {
            pts: v.into_iter().map(mk).collect(),
            closed: false,
        },
    };
    let spl = |role: Role, v: &[P]| Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&p| mk(p)).collect(),
        },
    };
    let capp = |role: Role| Path {
        role,
        curve: Curve::Spline { pts: cap.clone() },
    };
    let mut paths = vec![
        poly(Role::Stitch, vec![el, fu]),
        capp(Role::Stitch),
        poly(Role::Stitch, vec![bu, er]),
        spl(Role::Stitch, &hem),
        // 縫い代の元線: 袖口を最初に
        spl(Role::AllowanceBase, &hem),
        poly(Role::AllowanceBase, vec![el, fu]),
        capp(Role::AllowanceBase),
        poly(Role::AllowanceBase, vec![bu, er]),
    ];
    paths.extend(
        piece
            .paths
            .iter()
            .filter(|p| p.role != Role::Stitch && p.role != Role::AllowanceBase)
            .cloned(),
    );
    // 左へ広がった分だけ右へずらし、隣のパーツに重ならないようにする
    let shift = |p: &Pt| Pt {
        x: Expr::mm(p.x.value + flare),
        y: p.y.clone(),
    };
    let paths: Vec<Path> = paths
        .into_iter()
        .map(|q| Path {
            role: q.role,
            curve: match q.curve {
                Curve::Polyline { pts, closed } => Curve::Polyline {
                    pts: pts.iter().map(shift).collect(),
                    closed,
                },
                Curve::Spline { pts } => Curve::Spline {
                    pts: pts.iter().map(shift).collect(),
                },
            },
        })
        .collect();
    let out = Piece {
        paths,
        labels: piece
            .labels
            .iter()
            .map(|l| Label {
                at: shift(&l.at),
                ..l.clone()
            })
            .collect(),
        outside: (piece.outside.0 + flare, piece.outside.1),
        ..piece.clone()
    };
    if geom::self_intersects(&geom::contour(&out, Role::Stitch, geom::PER)) {
        return fail("袖の線が交わります。袖口の広がりを小さくしてください".into());
    }
    Ok(out)
}

/// カフスの高さの範囲（mm）。0 はカフスなし。
pub const CUFF_RANGE: (f64, f64) = (40.0, 80.0);
/// カフスの袖のタック分（15 mm × 2 本）。
pub const CUFF_TUCKS: f64 = 30.0;
/// カフスの持ち出し（mm）。
pub const CUFF_OVERLAP: f64 = 20.0;

/// カフスをつける袖にする（袖は袖丈 − カフスの高さ、袖口幅 + タック分で製図済みのもの）。縫い代の元線を仕上がり線に
/// （袖口はカフスに縫い付ける）し、後ろ側の袖口の中ほどにあきの切り込み線、その前寄りにタック 2 本の合印を足す。
pub fn cuff_sleeve(piece: &Piece) -> Result<Piece, (String, String)> {
    cuff_sleeve_slit(piece, false)
}

/// 剣ボロのあきの長さ（mm、袖下 − 50 まで）と、その下限。
pub const PLACKET_SLIT: f64 = 120.0;
pub const PLACKET_SLIT_MIN: f64 = 80.0;

/// `cuff_sleeve` の、剣ボロ（`placket`）のときはあきを長く（120 mm、袖下 − 50 まで）し、タックを剣ボロの幅の外へずらす版。
pub fn cuff_sleeve_slit(piece: &Piece, placket: bool) -> Result<Piece, (String, String)> {
    let fail = |r: &str| Err(("cuff_height".to_string(), r.to_string()));
    let st: Vec<&Path> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect();
    if st.len() != 4 {
        return fail("袖の線の数が違います");
    }
    let xy = |p: &Pt| (p.x.value, p.y.value);
    let pts = |p: &Path| match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => {
            pts.iter().map(xy).collect::<Vec<_>>()
        }
    };
    let (left, right) = (pts(st[0]), pts(st[2]));
    let (cl, fu) = (left[0], left[1]);
    let (bu, cr) = (right[0], right[1]);
    let x0 = (cl.0 + cr.0) / 2.0;
    let y = cl.1;
    let hem_w = cr.0 - cl.0;
    let under = fu.1.min(bu.1) - y;
    let mk = |p: P| Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    };
    let poly = |role: Role, v: &[P]| Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p)).collect(),
            closed: false,
        },
    };
    let mut paths: Vec<Path> = piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .cloned()
        .collect();
    // 縫い代の元線: 袖口を最初に、あとは仕上がり線と同じ
    paths.push(Path {
        role: Role::AllowanceBase,
        ..st[3].clone()
    });
    for p in [st[0], st[1], st[2]] {
        paths.push(Path {
            role: Role::AllowanceBase,
            ..p.clone()
        });
    }
    paths.extend(
        piece
            .paths
            .iter()
            .filter(|p| p.role != Role::Stitch && p.role != Role::AllowanceBase)
            .cloned(),
    );
    // あき: 後ろ（+x）側、袖口の中心から袖口幅の 1/4。長さ 80 mm（袖下の半分まで）
    let sx = x0 + hem_w / 4.0;
    let slit = if placket {
        let s = PLACKET_SLIT.min(under - 50.0);
        if s < PLACKET_SLIT_MIN {
            return Err((
                "sleeve_placket".into(),
                "袖下が短いので剣ボロのあきが取れません（半袖には使えません）".into(),
            ));
        }
        s
    } else {
        80.0_f64.min(0.5 * under)
    };
    paths.push(poly(Role::Dart, &[(sx, y), (sx, y + slit)]));
    // タック: あきの前寄りに 15 mm × 2 本（あきから 20・35・50・65 mm。剣ボロのときは剣ボロの幅 25 mm の外から）
    let off = if placket { 15.0 } else { 0.0 };
    for d in [20.0, 35.0, 50.0, 65.0] {
        let x = sx - d - off;
        paths.push(poly(Role::Notch, &[(x, y + 0.1), (x, y + 5.1)]));
    }
    Ok(Piece {
        paths,
        ..piece.clone()
    })
}

/// 袖口の剣ボロ: 持ち出し側の短冊（出来上がり幅 10 mm の二つ折り、長さ あき + 10）と、上前の剣ボロ（出来上がり幅
/// 25 mm の二つ折り。表側の半分は あき + 25 の上に先の三角 12 mm、裏側の半分は あき + 10 まで）。左下が (dx, dy)。
pub fn placket_pieces(slit: f64, dx: f64, dy: f64) -> Vec<Piece> {
    let mk = |p: P, ox: f64| Pt {
        x: Expr::mm(p.0 + ox),
        y: Expr::mm(p.1 + dy),
    };
    let poly = |role: Role, v: &[P], ox: f64| Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p, ox)).collect(),
            closed: false,
        },
    };
    let ring = |v: &[P], ox: f64| -> Vec<Path> {
        let mut out = Vec::new();
        for role in [Role::Stitch, Role::AllowanceBase] {
            for i in 0..v.len() {
                out.push(poly(role, &[v[i], v[(i + 1) % v.len()]], ox));
            }
        }
        out
    };
    // 短冊
    let lu = slit + 10.0;
    let under = [(0.0, 0.0), (20.0, 0.0), (20.0, lu), (0.0, lu)];
    let mut pu = ring(&under, dx);
    pu.push(poly(Role::Dart, &[(10.0, 0.0), (10.0, lu)], dx));
    pu.push(poly(Role::Grain, &[(15.0, 0.2 * lu), (15.0, 0.8 * lu)], dx));
    // 剣ボロ（x 0〜25 が裏側の半分、25〜50 が表側の半分）
    let ox = dx + 60.0;
    let over = [
        (0.0, 0.0),
        (50.0, 0.0),
        (50.0, slit + 25.0),
        (37.5, slit + 37.0),
        (25.0, slit + 25.0),
        (25.0, slit + 10.0),
        (0.0, slit + 10.0),
    ];
    let mut po = ring(&over, ox);
    po.push(poly(Role::Dart, &[(25.0, 0.0), (25.0, slit + 10.0)], ox));
    for x in [0.0, 50.0] {
        let d = if x == 0.0 { 5.0 } else { -5.0 };
        po.push(poly(Role::Notch, &[(x, slit), (x + d, slit)], ox));
    }
    po.push(poly(
        Role::Grain,
        &[(37.5, 0.2 * slit), (37.5, 0.8 * slit)],
        ox,
    ));
    let label = |at: P, ox: f64, en: &str, ja: &str| Label {
        at: mk(at, ox),
        text_en: en.into(),
        text_ja: ja.into(),
        height: 4.0,
    };
    vec![
        Piece {
            name: "PlacketUnder".into(),
            paths: pu,
            labels: vec![label((2.0, 0.5 * lu), dx, "UNDER PLACKET", "短冊")],
            outside: (dx - 100.0, dy - 100.0),
        },
        Piece {
            name: "PlacketOver".into(),
            paths: po,
            labels: vec![label((27.0, 0.5 * slit), ox, "PLACKET", "剣ボロ")],
            outside: (ox - 100.0, dy - 100.0),
        },
    ]
}

/// カフス: 長さ = `cuff_width` + 持ち出し、幅 = 高さ × 2 の長方形を中央で二つ折り。左下が (dx, dy)。
pub fn cuff_piece(cuff_width: f64, height: f64, dx: f64, dy: f64) -> Piece {
    let l = cuff_width + CUFF_OVERLAP;
    let h2 = 2.0 * height;
    let mk = |p: P| Pt {
        x: Expr::mm(p.0 + dx),
        y: Expr::mm(p.1 + dy),
    };
    let poly = |role: Role, v: &[P]| Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p)).collect(),
            closed: false,
        },
    };
    let outline = |role: Role| {
        vec![
            poly(role, &[(0.0, 0.0), (l, 0.0)]),
            poly(role, &[(l, 0.0), (l, h2)]),
            poly(role, &[(l, h2), (0.0, h2)]),
            poly(role, &[(0.0, h2), (0.0, 0.0)]),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 折り線（中央）
    paths.push(poly(Role::Dart, &[(0.0, height), (l, height)]));
    // ボタン穴（左端から 10 mm、外側の半分の高さの中ほど、横向き 12 mm）とボタン位置（持ち出し側の右端から 10 mm）
    let by = height + height / 2.0;
    paths.push(poly(Role::Notch, &[(8.0, by), (20.0, by)]));
    paths.push(poly(
        Role::Notch,
        &[(l - 10.0 - 3.0, by), (l - 10.0 + 3.0, by)],
    ));
    paths.push(poly(
        Role::Notch,
        &[(l - 10.0, by - 3.0), (l - 10.0, by + 3.0)],
    ));
    // 持ち出しの境（袖口幅の位置）に合印
    for yy in [0.0, h2] {
        let d = if yy == 0.0 { 5.0 } else { -5.0 };
        paths.push(poly(Role::Notch, &[(cuff_width, yy), (cuff_width, yy + d)]));
    }
    paths.push(poly(
        Role::Grain,
        &[(0.25 * l, height / 2.0), (0.75 * l, height / 2.0)],
    ));
    Piece {
        name: "Cuff".into(),
        paths,
        labels: vec![Label {
            at: mk((0.4 * l, height / 2.0 + 4.0)),
            text_en: "CUFF".into(),
            text_ja: "カフス".into(),
            height: 6.0,
        }],
        outside: (dx - 100.0, dy - 100.0),
    }
}

/// 1 回目の補正: 残差 r（実際のいせ分 − cap_ease、mm）を傾き `CAP_SLOPE` で打ち消す k。
pub fn cap_adjust_step(k: f64, residual: f64) -> f64 {
    k - residual / CAP_SLOPE
}

/// 2 回目の補正（割線法）。2 点の残差が同じなら 1 回目と同じ傾きを使う。
pub fn cap_adjust_secant(k0: f64, r0: f64, k1: f64, r1: f64) -> f64 {
    if (r1 - r0).abs() < 1e-9 || (k1 - k0).abs() < 1e-9 {
        return cap_adjust_step(k1, r1);
    }
    k1 - r1 * (k1 - k0) / (r1 - r0)
}

#[cfg(test)]
#[path = "sleeve_tests.rs"]
mod tests;
