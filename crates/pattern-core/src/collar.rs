//! 立ち衿（スタンドカラー、前で突き合わせ、持ち出しなし）の製図式（独自定義）。
//!
//! 身頃原型の衿ぐりの通過点から衿ぐりの長さを見積もり、衿の付け線（下の線）をその長さにする。付け線は後ろ中心
//! から肩の合印までが直線、そこから前へ上に反る曲線。曲線の長さはプラグインが実測して `collar_length_adjust`（k）
//! で合わせる。式は計画 `docs/superpowers/plans/2026-12-15-collar.md` のとおり。特定の原型の係数は使わない。
//!
//! 衿は 1 枚で、後ろ中心 (collar_cx, collar_y0) を中心に左右対称。付け線の後ろ中心が y = collar_y0。

use crate::bodice::{BodiceMeasurements, neck_points, validate_bodice};
use crate::expr::Expr;
use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};

/// 衿の設定（mm）。縫い代は身頃の `seam_allowance` を使う。
#[derive(Debug, Clone, PartialEq)]
pub struct CollarOptions {
    pub collar_height: f64,
    pub collar_rise: f64,
}

impl Default for CollarOptions {
    fn default() -> Self {
        CollarOptions {
            collar_height: 35.0,
            collar_rise: 15.0,
        }
    }
}

impl CollarOptions {
    /// 項目名、値、日本語名。順はパラメータの順。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 2] {
        [
            ("collar_height", self.collar_height, "衿の高さ"),
            ("collar_rise", self.collar_rise, "前の反り上がり"),
        ]
    }

    /// 値の置き場所（プラグインが入力やデザインから読むとき用）。
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 2] {
        [
            ("collar_height", &mut self.collar_height),
            ("collar_rise", &mut self.collar_rise),
        ]
    }
}

/// 付け線の長さが k に対して変わる傾き（mm/mm）の見積もり。曲線部の弦がちょうど 前の見積もり + k で、
/// 左右 2 本あるので約 +2。
pub const COLLAR_SLOPE: f64 = 2.0;
/// 前の上の点を後ろ中心の高さより下げる量。
const FRONT_DROP: f64 = 5.0;

struct Vars {
    defs: Vec<(String, Option<String>, Expr, String)>,
}

impl Vars {
    fn get(&self, name: &str) -> Expr {
        self.defs
            .iter()
            .find(|(n, ..)| n == name)
            .map(|(_, _, e, _)| e.clone())
            .expect("known collar parameter")
    }
}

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

fn vars(m: &BodiceMeasurements, o: &CollarOptions, k: f64) -> Vars {
    let mut defs: Vec<(String, Option<String>, Expr, String)> = Vec::new();
    for (name, v, ja) in o.fields() {
        defs.push((name.into(), None, Expr::param(name, v), ja.into()));
    }
    let named = |defs: &mut Vec<_>, name: &str, e: Expr, ja: &str| -> Expr {
        let r = Expr::param(name, e.value);
        defs.push((name.to_string(), Some(e.text), r.clone(), ja.to_string()));
        r
    };
    let back = named(
        &mut defs,
        "collar_back_neck_est",
        polyline_length(&neck_points(m, false)),
        "後ろの衿ぐりの長さの見積もり",
    );
    let front = named(
        &mut defs,
        "collar_front_neck_est",
        polyline_length(&neck_points(m, true)),
        "前の衿ぐりの長さの見積もり",
    );
    let k = Expr::param("collar_length_adjust", k);
    defs.push((
        "collar_length_adjust".into(),
        None,
        k.clone(),
        "衿の長さの補正（自動）".into(),
    ));
    let half = named(
        &mut defs,
        "collar_half",
        back.clone() + front + k,
        "衿の付け線の半分の長さ",
    );
    let rise = Expr::param("collar_rise", o.collar_rise);
    let chord = half.clone() - back;
    let run = named(
        &mut defs,
        "collar_curve_run",
        (chord.clone() * chord - rise.clone() * rise.clone()).sqrt(),
        "付け線の曲線部の横の長さ",
    );
    named(
        &mut defs,
        "collar_end_norm",
        Expr::hypot(run.scale(0.5), rise.clone().scale(0.8)),
        "前端の向きの正規化",
    );
    named(
        &mut defs,
        "collar_cx",
        half + Expr::mm(20.0),
        "衿の後ろ中心の x",
    );
    named(
        &mut defs,
        "collar_y0",
        Expr::mm(0.0) - (Expr::mm(150.0) + Expr::param("collar_height", o.collar_height) + rise),
        "衿の付け線の後ろ中心の y",
    );
    Vars { defs }
}

/// 衿の主な点（後ろ中心からの相対座標、右半分、mm）と寸法。
#[derive(Debug, Clone, PartialEq)]
pub struct CollarSizes {
    pub back_neck_est: f64,
    pub front_neck_est: f64,
    /// 付け線の半分の長さの目安 L。
    pub half: f64,
    /// 肩の合印の位置 S（= 後ろの見積もり）。
    pub straight: f64,
    pub front_bottom: (f64, f64),
    pub front_top: (f64, f64),
    /// 上の線の一周の見積もり（折れ線）。
    pub top_edge_est: f64,
}

/// 点の式（後ろ中心からの相対座標、右半分）。
struct Shape {
    s: Expr,
    h: Expr,
    /// 付け線の曲線: 通過点、前の端 Pf
    pass: (Expr, Expr),
    pf: (Expr, Expr),
    /// 上の線の曲線: 通過点 2 つ、前の上の点 Pt
    t1: (Expr, Expr),
    t2: (Expr, Expr),
    pt: (Expr, Expr),
}

fn shape(v: &Vars) -> Shape {
    let s = v.get("collar_back_neck_est");
    let h = v.get("collar_height");
    let rise = v.get("collar_rise");
    let run = v.get("collar_curve_run");
    let norm = v.get("collar_end_norm");
    let pass = (s.clone() + run.clone().scale(0.5), rise.clone().scale(0.2));
    let pf = (s.clone() + run.clone(), rise.clone());
    // 前端の向き: 付け線の 通過点 → Pf (0.5 run, 0.8 rise) に垂直で上向きの単位ベクトル
    let up = h.clone() - Expr::mm(FRONT_DROP);
    let pt = (
        pf.0.clone() - (up.clone() * rise.clone().scale(0.8)) / norm.clone(),
        pf.1.clone() + (up * run.scale(0.5)) / norm,
    );
    let dx = pt.0.clone() - s.clone();
    let dy = pt.1.clone() - h.clone();
    let t1 = (
        s.clone() + dx.clone().scale(0.35),
        h.clone() + dy.clone().scale(0.1),
    );
    let t2 = (s.clone() + dx.scale(0.7), h.clone() + dy.scale(0.39));
    Shape {
        s,
        h,
        pass,
        pf,
        t1,
        t2,
        pt,
    }
}

/// 衿の主な点と寸法。
pub fn collar_sizes(m: &BodiceMeasurements, o: &CollarOptions, k: f64) -> CollarSizes {
    let v = vars(m, o, k);
    let sh = shape(&v);
    let xy = |p: &(Expr, Expr)| (p.0.value, p.1.value);
    let d = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
    let top = [(sh.s.value, sh.h.value), xy(&sh.t1), xy(&sh.t2), xy(&sh.pt)];
    let top_curve: f64 = top.windows(2).map(|w| d(w[0], w[1])).sum();
    CollarSizes {
        back_neck_est: v.get("collar_back_neck_est").value,
        front_neck_est: v.get("collar_front_neck_est").value,
        half: v.get("collar_half").value,
        straight: sh.s.value,
        front_bottom: xy(&sh.pf),
        front_top: xy(&sh.pt),
        top_edge_est: 2.0 * (sh.s.value + top_curve),
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない値を、項目名と理由で返す。身頃の採寸値も検証する。
pub fn validate_collar(
    m: &BodiceMeasurements,
    o: &CollarOptions,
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
            "collar_length_adjust",
            "衿の長さの補正が数値ではありません",
        ));
    }
    if !(20.0..=60.0).contains(&o.collar_height) {
        return Err(err("collar_height", "衿の高さは 20〜60 mm にしてください"));
    }
    let s = collar_sizes(m, o, k);
    let chord = s.half - s.straight;
    let max_rise = 30.0f64.min(o.collar_height / 2.0).min(chord / 4.0);
    if !(0.0..=max_rise).contains(&o.collar_rise) {
        return Err(err(
            "collar_rise",
            format!(
                "前の反り上がりは 0〜{} mm にしてください（30 mm、衿の高さ / 2、前の衿ぐりの長さ / 4 のうち小さいほう）",
                Expr::mm((max_rise * 10.0).floor() / 10.0).text
            ),
        ));
    }
    if s.front_top.0.is_nan() || s.front_top.0 - s.straight < 20.0 {
        return Err(err(
            "collar_height",
            "衿が高すぎて前端が肩の合印より後ろに来ます",
        ));
    }
    Ok(())
}

/// 製図はできるが形が悪くなる値。
pub fn warnings_collar(m: &BodiceMeasurements, o: &CollarOptions, k: f64) -> Vec<(String, String)> {
    let s = collar_sizes(m, o, k);
    let mut out = Vec::new();
    if s.top_edge_est < m.neck {
        out.push(err(
            "collar_height",
            format!(
                "衿の上端の一周が約 {} mm で、首回りより短くなります（衿の高さか反り上がりを小さくしてください）",
                Expr::mm(s.top_edge_est.round()).text
            ),
        ));
    }
    out
}

/// SolidCraft に足す衿のパラメータ（身頃のパラメータは既にある前提）。`k` は `collar_length_adjust` の値。
pub fn collar_params(m: &BodiceMeasurements, o: &CollarOptions, k: f64) -> Vec<ParamDef> {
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

fn spline(role: Role, pts: Vec<Pt>) -> Path {
    Path {
        role,
        curve: Curve::Spline { pts },
    }
}

/// 衿の型紙（スケッチ `Collar`）。`k` は `collar_length_adjust` の値。
pub fn collar_piece(
    m: &BodiceMeasurements,
    o: &CollarOptions,
    k: f64,
) -> Result<Piece, (String, String)> {
    validate_collar(m, o, k)?;
    let v = vars(m, o, k);
    let sh = shape(&v);
    let cx = v.get("collar_cx");
    let y0 = v.get("collar_y0");
    // 右（sign 1）と左（sign −1）の絶対座標
    let at = |sign: f64, p: &(Expr, Expr)| {
        let x = if sign > 0.0 {
            cx.clone() + p.0.clone()
        } else {
            cx.clone() - p.0.clone()
        };
        pt(x, y0.clone() + p.1.clone())
    };
    let zero = Expr::mm(0.0);
    let top_r = (sh.s.clone(), sh.h.clone());
    let bottom_r = (sh.s.clone(), zero.clone());
    let outline = |role: Role| {
        vec![
            polyline(role, vec![at(-1.0, &top_r), at(1.0, &top_r)]),
            spline(
                role,
                vec![
                    at(1.0, &top_r),
                    at(1.0, &sh.t1),
                    at(1.0, &sh.t2),
                    at(1.0, &sh.pt),
                ],
            ),
            polyline(role, vec![at(1.0, &sh.pt), at(1.0, &sh.pf)]),
            spline(
                role,
                vec![at(1.0, &sh.pf), at(1.0, &sh.pass), at(1.0, &bottom_r)],
            ),
            polyline(role, vec![at(1.0, &bottom_r), at(-1.0, &bottom_r)]),
            spline(
                role,
                vec![at(-1.0, &bottom_r), at(-1.0, &sh.pass), at(-1.0, &sh.pf)],
            ),
            polyline(role, vec![at(-1.0, &sh.pf), at(-1.0, &sh.pt)]),
            spline(
                role,
                vec![
                    at(-1.0, &sh.pt),
                    at(-1.0, &sh.t2),
                    at(-1.0, &sh.t1),
                    at(-1.0, &top_r),
                ],
            ),
        ]
    };
    // 縫い代の元線は出来上がり線と同じ。最初の線（上の直線）と、その上の点 `outside` で向きを決める
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 合印: 付け線の 0.1 mm 上から 5 mm、後ろ中心と肩（±S）
    let notch = |x: (f64, Expr)| {
        let base = |dy: f64| (x.1.clone(), Expr::mm(dy));
        polyline(Role::Notch, vec![at(x.0, &base(0.1)), at(x.0, &base(5.1))])
    };
    paths.push(notch((1.0, zero.clone())));
    paths.push(notch((1.0, sh.s.clone())));
    paths.push(notch((-1.0, sh.s.clone())));
    paths.push(polyline(
        Role::Grain,
        vec![
            at(1.0, &(zero.clone(), Expr::mm(8.0))),
            at(1.0, &(zero, sh.h.clone() - Expr::mm(5.0))),
        ],
    ));
    Ok(Piece {
        name: "Collar".into(),
        paths,
        labels: vec![Label {
            at: at(1.0, &(sh.s.clone().scale(0.5), sh.h.clone().scale(0.5))),
            text_en: "COLLAR".into(),
            text_ja: "衿".into(),
            height: 6.0,
        }],
        outside: (cx.value, y0.value + o.collar_height + 100.0),
    })
}

/// 1 回目の補正: 残差 r（付け線 − 衿ぐり一周、mm）を傾き `COLLAR_SLOPE` で打ち消す k。
pub fn collar_adjust_step(k: f64, residual: f64) -> f64 {
    k - residual / COLLAR_SLOPE
}

/// 2 回目の補正（割線法）。2 点の残差が同じなら 1 回目と同じ傾きを使う。
pub fn collar_adjust_secant(k0: f64, r0: f64, k1: f64, r1: f64) -> f64 {
    if (r1 - r0).abs() < 1e-9 || (k1 - k0).abs() < 1e-9 {
        return collar_adjust_step(k1, r1);
    }
    k1 - r1 * (k1 - k0) / (r1 - r0)
}

#[cfg(test)]
#[path = "collar_tests.rs"]
mod tests;
