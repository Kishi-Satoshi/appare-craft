//! まっすぐなシルエットのパンツ（前パンツ、後ろパンツ、ウエストベルト）の製図式（独自定義）。
//!
//! 座標は各パーツの裾線が y = 0、上が +y、x は中心線の延長が 0（股の側が −x、脇が +x）。式は計画
//! `docs/superpowers/plans/2026-12-15-pants.md` の「製図式」のとおり。特定の原型の係数は使わない。

use crate::expr::Expr;
use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
use crate::sizes::{SIZES, size};
use crate::skirt::{
    BELT_WIDTH_RANGE, HIP_DEPTH_RANGE, HIP_RANGE, WAIST_RANGE, check_range_mm, waistband_piece,
};

/// パンツの採寸値と設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct PantsMeasurements {
    pub waist: f64,
    pub hip: f64,
    pub hip_depth: f64,
    pub crotch_depth: f64,
    pub length: f64,
    pub hem_width: f64,
    pub hip_ease: f64,
    pub waist_ease: f64,
    pub crotch_ease: f64,
    pub seam_allowance: f64,
    pub hem_allowance: f64,
    pub belt_width: f64,
}

impl Default for PantsMeasurements {
    fn default() -> Self {
        PantsMeasurements {
            waist: 640.0,
            hip: 910.0,
            hip_depth: 180.0,
            crotch_depth: 260.0,
            length: 950.0,
            hem_width: 400.0,
            hip_ease: 60.0,
            waist_ease: 10.0,
            crotch_ease: 15.0,
            seam_allowance: 10.0,
            hem_allowance: 30.0,
            belt_width: 30.0,
        }
    }
}

impl PantsMeasurements {
    /// 項目名、値、日本語名。順はパラメータの順。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 12] {
        [
            ("waist", self.waist, "ウエスト"),
            ("hip", self.hip, "ヒップ"),
            ("hip_depth", self.hip_depth, "腰丈"),
            ("crotch_depth", self.crotch_depth, "股上"),
            ("length", self.length, "パンツ丈"),
            ("hem_width", self.hem_width, "裾幅"),
            ("hip_ease", self.hip_ease, "ヒップのゆとり"),
            ("waist_ease", self.waist_ease, "ウエストのゆとり"),
            ("crotch_ease", self.crotch_ease, "股上のゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
            ("hem_allowance", self.hem_allowance, "裾の折り代"),
            ("belt_width", self.belt_width, "ベルト幅"),
        ]
    }

    /// 値の置き場所（プラグインが入力やデザインから読むとき用）。
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 12] {
        [
            ("waist", &mut self.waist),
            ("hip", &mut self.hip),
            ("hip_depth", &mut self.hip_depth),
            ("crotch_depth", &mut self.crotch_depth),
            ("length", &mut self.length),
            ("hem_width", &mut self.hem_width),
            ("hip_ease", &mut self.hip_ease),
            ("waist_ease", &mut self.waist_ease),
            ("crotch_ease", &mut self.crotch_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("hem_allowance", &mut self.hem_allowance),
            ("belt_width", &mut self.belt_width),
        ]
    }
}

/// 製図に使う式。
struct Vars {
    l: Expr,
    yh: Expr,
    yc: Expr,
    yk: Expr,
    w: Expr,
    fh: Expr,
    bh: Expr,
    ef: Expr,
    eb: Expr,
    hem_q: Expr,
    drop: Expr,
    /// 膝の半幅 − 裾の半幅（mm）。パンツは 10（P-04）、ジョガーパンツは腰まわりから決める（G-04）
    knee_add: f64,
}

impl Vars {
    fn new(m: &PantsMeasurements) -> Vars {
        let p = |n: &str, v: f64| Expr::param(n, v);
        let hip = p("hip", m.hip) + p("hip_ease", m.hip_ease);
        let h = hip.clone().scale(0.25);
        let l = p("length", m.length);
        let yc = l.clone() - (p("crotch_depth", m.crotch_depth) + p("crotch_ease", m.crotch_ease));
        let t = hip.scale(0.10) + p("crotch_depth", m.crotch_depth).scale(0.12);
        Vars {
            yh: l.clone() - p("hip_depth", m.hip_depth),
            yk: yc.clone().scale(0.55),
            yc,
            l,
            w: (p("waist", m.waist) + p("waist_ease", m.waist_ease)).scale(0.25),
            fh: h.clone() - Expr::mm(10.0),
            bh: h + Expr::mm(10.0),
            ef: t.clone().scale(0.3),
            eb: t.scale(0.7),
            hem_q: p("hem_width", m.hem_width).scale(0.25),
            drop: p("hem_allowance", m.hem_allowance) - p("seam_allowance", m.seam_allowance),
            knee_add: 10.0,
        }
    }
}

/// 前（`front`）か後ろの形を決める式。
struct Side {
    /// 幅（ヒップ線の脇の x）
    width: Expr,
    /// 股の出
    ext: Expr,
    /// 折り目線の x
    crease: Expr,
    /// 裾、膝の半幅
    hem_half: Expr,
    knee_half: Expr,
    /// つめ分、ダーツ幅、ウエストの脇の x
    take: Expr,
    dart: Expr,
    waist_side_x: Expr,
    /// ウエストの中心
    center_top: (Expr, Expr),
}

fn side(v: &Vars, front: bool) -> Side {
    side_e(v, front, false)
}

/// `elastic` ならゴム入りウエスト: ダーツなし、脇はヒップ線の脇から真上 + 10 mm、前中心のウエストは x = 0。
fn side_e(v: &Vars, front: bool, elastic: bool) -> Side {
    let (width, ext, center_top, waist_q, dart_k, dart_cap) = if front {
        (
            v.fh.clone(),
            v.ef.clone(),
            (Expr::mm(10.0), v.l.clone()),
            v.w.clone() - Expr::mm(5.0),
            0.4,
            25.0,
        )
    } else {
        (
            v.bh.clone(),
            v.eb.clone(),
            (Expr::mm(25.0), v.l.clone() + Expr::mm(15.0)),
            v.w.clone() + Expr::mm(5.0),
            0.5,
            35.0,
        )
    };
    let crease = (width.clone() - ext.clone()).scale(0.5) + Expr::mm(if front { 0.0 } else { 5.0 });
    let hem_half = v.hem_q.clone() + Expr::mm(if front { -10.0 } else { 10.0 });
    let knee_half = hem_half.clone() + Expr::mm(v.knee_add);
    let (center_top, take, dart, waist_side_x) = if elastic {
        let ct = if front {
            (Expr::mm(0.0), center_top.1)
        } else {
            center_top
        };
        (
            ct,
            Expr::mm(0.0),
            Expr::mm(0.0),
            width.clone() + Expr::mm(10.0),
        )
    } else {
        let take = width.clone() - waist_q - center_top.0.clone();
        let dart = Expr::min(take.clone().scale(dart_k), Expr::mm(dart_cap));
        let wsx = width.clone() - (take.clone() - dart.clone());
        (center_top, take, dart, wsx)
    };
    Side {
        width,
        ext,
        crease,
        hem_half,
        knee_half,
        take,
        dart,
        waist_side_x,
        center_top,
    }
}

fn err(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// 製図できない採寸値を、項目名と理由で返す。
pub fn validate_pants(m: &PantsMeasurements) -> Result<(), (String, String)> {
    validate_pants_e(m, false)
}

/// `elastic`（ゴム入りウエスト）ならウエストとヒップの差を検査しない。
pub fn validate_pants_e(m: &PantsMeasurements, elastic: bool) -> Result<(), (String, String)> {
    for (name, v, ja) in m.fields() {
        if !v.is_finite() {
            return Err(err(name, format!("{ja}が数値ではありません")));
        }
        if v < 0.0 || (v == 0.0 && name != "crotch_ease") {
            return Err(err(name, format!("{ja}は 0 より大きくしてください")));
        }
    }
    // 体の寸法とベルト幅の範囲（V-14）。号の表・既定はどれも中
    check_range_mm("waist", m.waist, "ウエスト", WAIST_RANGE)?;
    check_range_mm("hip", m.hip, "ヒップ", HIP_RANGE)?;
    check_range_mm("hip_depth", m.hip_depth, "腰丈", HIP_DEPTH_RANGE)?;
    check_range_mm("belt_width", m.belt_width, "ベルト幅", BELT_WIDTH_RANGE)?;
    if !elastic && m.hip + m.hip_ease < m.waist + m.waist_ease + 120.0 {
        return Err(err(
            "waist",
            format!(
                "ウエスト（ゆとり込み）はヒップ（ゆとり込み）より 120 mm 以上小さく、{} mm 以下にしてください",
                Expr::mm(m.hip + m.hip_ease - 120.0 - m.waist_ease).text
            ),
        ));
    }
    let v = Vars::new(m);
    let rise = m.crotch_depth + m.crotch_ease - m.hip_depth;
    let need = (2.0 * v.ef.value + 10.0).max(0.8 * v.eb.value);
    if rise < need {
        return Err(err(
            "crotch_depth",
            format!(
                "股上 + 股上のゆとり は 腰丈 + {} mm 以上にしてください",
                Expr::mm((need * 10.0).ceil() / 10.0).text
            ),
        ));
    }
    if m.length < m.crotch_depth + m.crotch_ease + 50.0 {
        return Err(err(
            "length",
            "パンツ丈は 股上 + 股上のゆとり + 50 mm 以上にしてください（股下 5 cm から）",
        ));
    }
    if m.length > 1500.0 {
        return Err(err("length", "パンツ丈は 1500 mm 以下にしてください"));
    }
    if !(200.0..=1000.0).contains(&m.hem_width) {
        return Err(err("hem_width", "裾幅は 200〜1000 mm にしてください"));
    }
    // 裾の広がり: 片側の張り出しが股下の 1/4 を越えると股下・脇の線が寝すぎる（キュロットでも 15° 前後まで）
    let inseam = m.length - m.crotch_depth - m.crotch_ease;
    let over = flare_overhang(m);
    if over > 0.25 * inseam {
        return Err(err(
            "hem_width",
            format!(
                "股下に比べて裾幅が広すぎます（裾幅を {} mm 以下にするか丈を長く）",
                Expr::mm(((m.hem_width - 4.0 * (over - 0.25 * inseam)) / 10.0).floor() * 10.0).text
            ),
        ));
    }
    if m.seam_allowance > 20.0 {
        return Err(err("seam_allowance", "縫い代は 20 mm 以下にしてください"));
    }
    if m.hem_allowance > inseam - 10.0 {
        return Err(err(
            "hem_allowance",
            "裾の折り代は股下 − 1 cm 以下にしてください",
        ));
    }
    if m.hem_allowance <= m.seam_allowance || m.hem_allowance > 60.0 {
        return Err(err(
            "hem_allowance",
            "裾の折り代は縫い代より大きく 60 mm 以下にしてください",
        ));
    }
    Ok(())
}

/// 裾の、股の点・腰の脇より外への張り出し（前後・股下側と脇側のうち大きいほう、mm）。
fn flare_overhang(m: &PantsMeasurements) -> f64 {
    let v = Vars::new(m);
    let mut over: f64 = 0.0;
    for front in [true, false] {
        let s = side(&v, front);
        let (c, h) = (s.crease.value, s.hem_half.value);
        over = over.max(h - c - s.ext.value).max(c + h - s.width.value);
    }
    over
}

/// 太ももの周り（股の高さで、前後の 幅 + 股の出 の和、mm）。
fn thigh(m: &PantsMeasurements) -> f64 {
    let v = Vars::new(m);
    [true, false]
        .into_iter()
        .map(|f| {
            let s = side(&v, f);
            s.width.value + s.ext.value
        })
        .sum()
}

/// 製図はできるが一般的な範囲を外れる値。
pub fn warnings_pants(m: &PantsMeasurements) -> Vec<(String, String)> {
    warnings_pants_e(m, false)
}

/// `elastic`（ゴム入りウエスト）なら脇のつめ分の警告を出さない。
pub fn warnings_pants_e(m: &PantsMeasurements, elastic: bool) -> Vec<(String, String)> {
    let (_, w7, h7) = SIZES[0];
    let (_, w11, h11) = SIZES[2];
    let mut out: Vec<(String, String)> = [
        ("waist", m.waist, "ウエスト", 0.7 * w7, 1.5 * w11),
        // 子どもの表（ヒップ 56 cm から）も入るように下限を下げる
        ("hip", m.hip, "ヒップ", 0.6 * h7, 1.5 * h11),
    ]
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
    .collect();
    if m.crotch_depth > m.hip_depth + 150.0 {
        out.push(err(
            "crotch_depth",
            "股上が腰丈 + 150 mm を超えています（股ぐりが深くなります）",
        ));
    }
    // 短い丈で裾が太ももより狭い（股下 30 cm 未満。短いほど許す割合を下げる、仮の決め）
    let inseam = m.length - m.crotch_depth - m.crotch_ease;
    if inseam < 300.0 && m.hem_width < thigh(m) * (0.95 - 0.25 * inseam / 300.0) {
        out.push(err(
            "hem_width",
            format!(
                "裾が太ももより狭くなります（短い丈では裾幅を {} mm 以上に）",
                Expr::mm((thigh(m) * (0.95 - 0.25 * inseam / 300.0) / 10.0).ceil() * 10.0).text
            ),
        ));
    }
    let v = Vars::new(m);
    for (front, ja) in [(true, "前"), (false, "後ろ")]
        .into_iter()
        .filter(|_| !elastic)
    {
        let s = side(&v, front);
        let at_side = s.take.value - s.dart.value;
        if at_side > 45.0 {
            out.push(err(
                "waist",
                format!(
                    "{ja}の脇のつめ分が {} mm と大きくなります",
                    Expr::mm(at_side.round()).text
                ),
            ));
        }
    }
    out
}

/// SolidCraft に足すパラメータ。先頭にサイズ表（スカートと同じ）、続いて採寸値。
pub fn pants_params(m: &PantsMeasurements, size_name: Option<&str>) -> Vec<ParamDef> {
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

fn pt(x: Expr, y: Expr) -> Pt {
    Pt { x, y }
}

/// 大きいほう（SolidCraft の式に max が無いので min で書く）。
fn emax(a: Expr, b: Expr) -> Expr {
    Expr::mm(0.0) - Expr::min(Expr::mm(0.0) - a, Expr::mm(0.0) - b)
}

/// 前後のパンツの x のずらし: 裾が腰の幅・股の出より外へ出る分を足す。
fn layout_dx(v: &Vars, gap: f64) -> (Expr, Expr) {
    let f = side(v, true);
    let b = side(v, false);
    let zero = || Expr::mm(0.0);
    let f_left = emax(
        zero(),
        zero() - v.ef.clone() - (f.crease.clone() - f.hem_half.clone()),
    );
    let f_right = emax(zero(), f.crease.clone() + f.hem_half.clone() - v.fh.clone());
    let b_left = emax(
        zero(),
        zero() - v.eb.clone() - (b.crease.clone() - b.hem_half.clone()),
    );
    let front_dx = v.ef.clone() + Expr::mm(20.0) + f_left;
    let back_dx = front_dx.clone() + v.fh.clone() + Expr::mm(gap) + v.eb.clone() + f_right + b_left;
    (front_dx, back_dx)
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

const SQRT_HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// 1 枚のパンツ。`dx` は x のずらし。
fn piece(v: &Vars, front: bool, dx: &Expr, elastic: bool) -> Piece {
    piece_h(v, front, dx, elastic, false)
}

/// `plain_hem` なら裾に折り代を付けない（裾の線がそのまま縫い代の元線。ジョガーパンツの裾はリブを縫い付ける、G-05）。
fn piece_h(v: &Vars, front: bool, dx: &Expr, elastic: bool, plain_hem: bool) -> Piece {
    let s = side_e(v, front, elastic);
    let zero = || Expr::mm(0.0);
    let at = |x: Expr, y: Expr| pt(dx.clone() + x, y);
    let c = s.crease.clone();
    let hem_in = (c.clone() - s.hem_half.clone(), zero());
    let hem_out = (c.clone() + s.hem_half.clone(), zero());
    let hip_side = (s.width.clone(), v.yh.clone());
    // 膝の脇側: 裾の半幅 + 10。裾が広いときは腰の脇の点と裾を結ぶ直線を越えない
    let knee_out = (
        Expr::min(
            c.clone() + s.knee_half.clone(),
            hem_out.0.clone()
                + ((hip_side.0.clone() - hem_out.0.clone()) * v.yk.clone()) / v.yh.clone(),
        ),
        v.yk.clone(),
    );
    let waist_side = (s.waist_side_x.clone(), v.l.clone() + Expr::mm(10.0));
    let side_pass = (
        if elastic {
            s.width.clone() + Expr::mm(5.0)
        } else {
            s.width.clone() - (s.width.clone() - s.waist_side_x.clone()).scale(0.1)
        },
        (v.yh.clone() + v.l.clone()).scale(0.5),
    );
    let ct = s.center_top.clone();
    let dart_c = (
        (waist_side.0.clone() + ct.0.clone()).scale(0.5),
        (waist_side.1.clone() + ct.1.clone()).scale(0.5),
    );
    // 股ぐり
    let (crotch_pts, center_pts, crotch_via) = if front {
        let ys = v.yc.clone() + s.ext.clone().scale(2.0);
        let d = s.ext.clone().scale(0.35 * SQRT_HALF);
        let via = (zero() - d.clone(), v.yc.clone() + d);
        (
            vec![
                (zero(), ys.clone()),
                (zero(), ys.clone() - (ys.clone() - v.yc.clone()).scale(0.3)),
                via.clone(),
                (zero() - s.ext.clone(), v.yc.clone()),
            ],
            vec![ct.clone(), (zero(), v.yh.clone()), (zero(), ys)],
            via,
        )
    } else {
        let d = (v.yh.clone() - v.yc.clone()).scale(0.3);
        let slant = (Expr::mm(25.0) * d.clone()) / (ct.1.clone() - v.yh.clone());
        let a = s.ext.clone().scale(0.45 * SQRT_HALF);
        let via = (zero() - a.clone(), v.yc.clone() + a);
        (
            vec![
                (zero(), v.yh.clone()),
                (zero() - slant, v.yh.clone() - d),
                via.clone(),
                // 後ろの股の点の下げ: 10 mm（股下が短いときは股下の 2% まで。前後の股下の長さを合わせる）
                (
                    zero() - s.ext.clone(),
                    v.yc.clone() - Expr::min(Expr::mm(10.0), v.yc.clone().scale(0.02)),
                ),
            ],
            vec![ct.clone(), (zero(), v.yh.clone())],
            via,
        )
    };
    let crotch_pt = crotch_pts.last().cloned().expect("crotch point");
    // 膝の股下側: 裾の半幅 + 10。裾が広いときは股の点と裾を結ぶ直線を越えない
    let knee_in = (
        emax(
            c.clone() - s.knee_half.clone(),
            hem_in.0.clone()
                + ((crotch_pt.0.clone() - hem_in.0.clone()) * v.yk.clone()) / crotch_pt.1.clone(),
        ),
        v.yk.clone(),
    );
    let p = |q: &(Expr, Expr)| at(q.0.clone(), q.1.clone());
    let pts_of = |qs: &[(Expr, Expr)]| qs.iter().map(p).collect::<Vec<_>>();

    // 裾より下の延長（縫い代の元線）: 膝 → 裾 の弦を裾の線で折り返した向き
    let ext_in = (
        hem_in.0.clone() + ((knee_in.0.clone() - hem_in.0.clone()) * v.drop.clone()) / v.yk.clone(),
        zero() - v.drop.clone(),
    );
    let ext_out = (
        hem_out.0.clone()
            + ((knee_out.0.clone() - hem_out.0.clone()) * v.drop.clone()) / v.yk.clone(),
        zero() - v.drop.clone(),
    );
    let rest = |role: Role| {
        vec![
            spline(
                role,
                pts_of(&[
                    hem_out.clone(),
                    knee_out.clone(),
                    hip_side.clone(),
                    side_pass.clone(),
                    waist_side.clone(),
                ]),
            ),
            spline(
                role,
                pts_of(&[waist_side.clone(), dart_c.clone(), ct.clone()]),
            ),
            polyline(role, pts_of(&center_pts)),
            spline(role, pts_of(&crotch_pts)),
            spline(
                role,
                pts_of(&[crotch_pt.clone(), knee_in.clone(), hem_in.clone()]),
            ),
        ]
    };
    // 出来上がり線: 裾 → 脇 → ウエスト → 中心 → 股ぐり → 股下
    let mut paths = vec![polyline(
        Role::Stitch,
        pts_of(&[hem_in.clone(), hem_out.clone()]),
    )];
    paths.extend(rest(Role::Stitch));
    if plain_hem {
        paths.push(polyline(
            Role::AllowanceBase,
            pts_of(&[hem_in.clone(), hem_out.clone()]),
        ));
        paths.extend(rest(Role::AllowanceBase));
    } else {
        // 縫い代の元線: 最初に下げた裾の線（`sketch.offset` は最初の線と外の点で向きを決める）
        paths.push(polyline(
            Role::AllowanceBase,
            pts_of(&[ext_in.clone(), ext_out.clone()]),
        ));
        paths.push(polyline(
            Role::AllowanceBase,
            pts_of(&[ext_out, hem_out.clone()]),
        ));
        let mut ab = rest(Role::AllowanceBase);
        ab.push(polyline(Role::AllowanceBase, pts_of(&[hem_in, ext_in])));
        paths.extend(ab);
    }
    // ダーツ（ゴム入りウエストでは無し）
    let half = s.dart.clone().scale(0.5);
    let len = Expr::mm(if front { 80.0 } else { 110.0 });
    if !elastic {
        paths.push(polyline(
            Role::Dart,
            pts_of(&[
                (dart_c.0.clone() + half.clone(), dart_c.1.clone()),
                (dart_c.0.clone(), dart_c.1.clone() - len),
                (dart_c.0.clone() - half, dart_c.1.clone()),
            ]),
        ));
    }
    // 地の目線（折り目線）
    paths.push(polyline(
        Role::Grain,
        pts_of(&[
            // 短い丈（ショートパンツ）でも長さが出るよう、裾から股下の 0.15 → 股下 − 5 cm（股下の 0.7 まで）
            (
                c.clone(),
                Expr::min(Expr::mm(100.0), v.yc.clone().scale(0.15)),
            ),
            (
                c.clone(),
                emax(v.yc.clone() - Expr::mm(50.0), v.yc.clone().scale(0.7)),
            ),
        ]),
    ));
    // 合印: 0.1 mm 内から 5 mm
    let notch = |q: &(Expr, Expr), dir: (f64, f64)| {
        polyline(
            Role::Notch,
            pts_of(&[
                (
                    q.0.clone() + Expr::mm(0.1 * dir.0),
                    q.1.clone() + Expr::mm(0.1 * dir.1),
                ),
                (
                    q.0.clone() + Expr::mm(5.1 * dir.0),
                    q.1.clone() + Expr::mm(5.1 * dir.1),
                ),
            ]),
        )
    };
    paths.push(notch(&hip_side, (-1.0, 0.0)));
    paths.push(notch(&knee_in, (1.0, 0.0)));
    if !front {
        paths.push(notch(&crotch_via, (SQRT_HALF, -SQRT_HALF)));
    }
    let (en, ja, name) = if front {
        ("FRONT PANTS", "前パンツ", "FrontPants")
    } else {
        ("BACK PANTS", "後ろパンツ", "BackPants")
    };
    Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: at(c.clone() + Expr::mm(50.0), v.yc.clone() + Expr::mm(40.0)),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 8.0,
        }],
        outside: (dx.value + c.value, -100.0),
    }
}

/// パンツの型紙: 前パンツ、後ろパンツ、ウエストベルトの順。
pub fn pants(m: &PantsMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate_pants(m)?;
    let v = Vars::new(m);
    let p = |n: &str, x: f64| Expr::param(n, x);
    let (front_dx, back_dx) = layout_dx(&v, 100.0);
    let front = piece(&v, true, &front_dx, false);
    let back = piece(&v, false, &back_dx, false);
    let belt_h = p("belt_width", m.belt_width).scale(2.0);
    let belt = waistband_piece(
        p("waist", m.waist) + p("waist_ease", m.waist_ease) + Expr::mm(30.0),
        belt_h.clone(),
        Expr::mm(0.0) - (belt_h + p("hem_allowance", m.hem_allowance) + Expr::mm(100.0)),
    );
    Ok(vec![front, back, belt])
}

/// ゴム入りウエストのパンツ: 前パンツ、後ろパンツ、ゴム通しのウエストベルトの順。ベルトの長さはウエストの開き
/// （前後のウエスト線の長さの合計 × 2）。開きがヒップ + 10 mm より短ければエラー（はけない）。
pub fn pants_elastic(m: &PantsMeasurements) -> Result<Vec<Piece>, (String, String)> {
    validate_pants_e(m, true)?;
    let v = Vars::new(m);
    let p = |n: &str, x: f64| Expr::param(n, x);
    let (front_dx, back_dx) = layout_dx(&v, 110.0);
    let front = piece(&v, true, &front_dx, true);
    let back = piece(&v, false, &back_dx, true);
    // ウエスト線は出来上がり線の 3 本目（裾 → 脇 → ウエスト）
    let waist_len = |pc: &Piece| {
        let st: Vec<&Path> = pc.paths.iter().filter(|q| q.role == Role::Stitch).collect();
        crate::geom::length(&crate::geom::sample(st[2], crate::geom::PER))
    };
    let opening = 2.0 * (waist_len(&front) + waist_len(&back));
    if opening < m.hip + 10.0 {
        return Err(err(
            "hip_ease",
            format!(
                "ゴム入りウエストの開き（{:.1} cm）がヒップ + 1 cm より短く、はけません。ヒップのゆとりを大きくしてください",
                opening / 10.0
            ),
        ));
    }
    let belt_h = p("belt_width", m.belt_width).scale(2.0);
    let belt = waistband_piece(
        Expr::mm(opening),
        belt_h.clone(),
        Expr::mm(0.0) - (belt_h + p("hem_allowance", m.hem_allowance) + Expr::mm(100.0)),
    );
    Ok(vec![front, back, belt])
}

/// ニットのゴムのウエストのパンツ（ジョガーパンツ、jogger.rs）の前パンツ・後ろパンツと、前・後ろのウエスト線の長さ（半身）。
/// ゴム入りウエストと同じ形（ダーツなし）で、膝の半幅は 裾の半幅 + `knee_add`。`plain_hem` なら裾は折り代なし
/// （リブを縫い付ける）、でなければ裾の折り代つき（裾のリブなしのスウェットパンツ、G-18）。
/// 値は確かめない（呼ぶ側で確かめる）。
pub(crate) fn knit_legs(
    m: &PantsMeasurements,
    knee_add: f64,
    plain_hem: bool,
) -> (Piece, Piece, f64, f64) {
    let mut v = Vars::new(m);
    v.knee_add = knee_add;
    let (front_dx, back_dx) = layout_dx(&v, 110.0);
    let front = piece_h(&v, true, &front_dx, true, plain_hem);
    let back = piece_h(&v, false, &back_dx, true, plain_hem);
    let waist_len = |pc: &Piece| {
        let st: Vec<&Path> = pc.paths.iter().filter(|q| q.role == Role::Stitch).collect();
        crate::geom::length(&crate::geom::sample(st[2], crate::geom::PER))
    };
    let (f, b) = (waist_len(&front), waist_len(&back));
    (front, back, f, b)
}

/// 太ももの周り（片脚、mm）。jogger.rs の確かめ用。
pub(crate) fn thigh_of(m: &PantsMeasurements) -> f64 {
    thigh(m)
}

#[cfg(test)]
#[path = "pants_tests.rs"]
mod tests;
