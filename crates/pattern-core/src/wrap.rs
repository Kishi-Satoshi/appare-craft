//! 巻きスカート（ラップスカート、織物。仮の決め A-01〜A-21）。
//!
//! 新しい製図式は作らず、A ラインスカート（skirt.rs・aline.rs）の半身の前・後ろを数値で作り替える:
//! - 後ろスカート: 半身を後ろ中心で左右に開いた 1 枚（後ろ中心の縫い目とファスナーはない。A-02）
//! - 前スカート: 半身の前を、前中心から反対の側へ「前の重なり」だけ伸ばした形を左右対称に 2 枚
//!   （着る人の右が下前、左が上前。A-03）。伸ばした分は前の半身を前中心で写した形（ウエストの線・裾の線・
//!   中心の側のダーツ）で、前端は前中心と平行なまっすぐな線（三つ折りの折り代つき、A-04）
//! - ウエストベルト: 下前の前端から上前の前端までの 1 本（長さ = パーツのウエストの縫い目の合計、A-05）
//! - 留め方: ボタン 2 個（既定。子どもはいつもボタン、A-07・A-08）か、ひも 2 本（大人だけの選択、A-06）
//! - 欄「前の重なり」（0 で今までどおり前の幅の半分、A-17・A-18）と「前端の裾の丸み」（0 で角、A-19・A-20）
//!
//! 座標は skirt.rs と同じ（mm、裾が y = 0、上が +y）。前スカートは前中心が x = 0、脇が +x、前端が −x。

use crate::aline::{ALineOptions, validate_a_line};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::skirt::{self, SkirtMeasurements, skirt_pieces, waistband_piece};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 前の重なり（前中心から前端まで）÷ 前のウエストの幅（前中心から脇まで。仮の決め A-03）。
/// 0.5 で、前スカート 1 枚が前の 3/4 を覆い、上前と下前は前の半分（9 号で 21 cm）重なる。
pub const REACH_RATIO: f64 = 0.5;
/// 前端の折り代（mm、1 cm + 1.5 cm の三つ折り。仮の決め A-04）。
pub const EDGE_ALLOWANCE: f64 = 25.0;
/// 前端の三つ折りの仕上がり幅（mm、A-04）。
pub const EDGE_FOLD: f64 = 15.0;
/// 前端（三つ折りの内側の端）と、伸ばした分のダーツの口の間に空ける長さ（mm、A-03）。
pub const DART_CLEAR: f64 = 5.0;
/// ひもの幅（仕上がり、mm。ベルト幅が 3 cm より狭いときは ベルト幅 − 1 cm。A-06）。
pub const TIE_WIDTH: f64 = 20.0;
/// ひもの結ぶ分の長さ（片方、mm。A-06）。
pub const TIE_BOW: f64 = 400.0;
/// ひも通し口の長さ = ひもの幅 + これ（mm、A-06）。
pub const SLIT_EXTRA: f64 = 4.0;
/// ベルト幅の下限（mm、A-05。ひも通し口とボタン穴が入る幅）。
pub const BELT_WIDTH_MIN: f64 = 20.0;
/// ボタンの直径 ÷ ベルト幅（A-07）。
pub const BUTTON_RATIO: f64 = 0.6;
/// ボタンの直径の範囲（mm、A-07）。
pub const BUTTON_RANGE: (f64, f64) = (13.0, 20.0);
/// ボタン穴の長さ = 直径 + これ（mm、A-07）。
pub const HOLE_EXTRA: f64 = 3.0;
/// ベルトの端からボタン（ボタン穴のまん中）まで（mm、A-07）。
pub const BUTTON_INSET: f64 = 20.0;
/// 子どもの大きさとみなすヒップ（mm、ヒップも腰丈もこれより小さいとひもを付けない。仮の決め A-08）。
/// 子どもの表はヒップ 82 cm・腰丈 17 cm まで、婦人 5 号は 84 cm・18 cm。
pub const CHILD_HIP: f64 = 830.0;
/// 子どもの大きさとみなす腰丈（mm、A-08）。
pub const CHILD_HIP_DEPTH: f64 = 175.0;
/// ヒップがこれより小さいと、腰丈にかかわらず子どもの大きさとみなす（mm、A-08。ジョガーパンツの G-17 と同じ線）。
pub const CHILD_HIP_SURE: f64 = 780.0;
/// 脇ポケット（縫い目）の口: ウエストの脇の点から縫い目に沿って（mm、A-09。ほかのスカートと同じ）。
pub const SEAM_POCKET: (f64, f64) = (30.0, 180.0);
/// 前スカートと後ろスカートの間（出来上がり線どうし、mm）。
pub const GAP: f64 = 100.0;
/// 欄「前の重なり」（上前と下前が重なる幅 = 前中心から前端まで × 2）の下限（mm、仮の決め A-17）。
/// 上限は前のウエストの幅 × 2（前端が反対の脇に届くまで）。0 は「前の幅の半分」（`REACH_RATIO`）。
pub const LAP_MIN: f64 = 100.0;
/// 前の重なりがこれより狭いと、開きやすいという注意を出す（mm、A-17）。
pub const LAP_NARROW: f64 = 150.0;
/// 欄「前端の裾の丸み」（半径）の下限（mm、仮の決め A-19。これより小さいとバイアステープで始末しにくい）。
pub const ROUND_MIN: f64 = 30.0;
/// 丸みの終わり（裾の側）と前中心の間に空ける長さ（mm、A-19）。
pub const ROUND_CF_CLEAR: f64 = 10.0;
/// 丸みの半径 ÷ 前端の長さ の上限（A-19）。
pub const ROUND_EDGE_RATIO: f64 = 0.5;
/// 丸みを始末するバイアステープの長さ = 丸みの長さ + これ（mm、1 枚分。仮の決め A-20）。
pub const ROUND_TAPE_EXTRA: f64 = 60.0;
/// 丸みの曲線を分ける数（通過点は約 5° おき）。
const ROUND_STEPS: usize = 18;

/// 巻きスカートだけの設定（mm、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct WrapOptions {
    /// 1/4 身頃あたりの裾の脇の広がり（A ラインと同じ）。
    pub flare: f64,
    /// ひもで結ぶ（0/1。既定は 0 = ボタンどめ。子どもの号では画面が既定を送るので、既定をひもなしにする）。
    pub tie: f64,
    /// 脇ポケット（縫い目、0/1）。
    pub seam_pocket: f64,
    /// 前の重なり（上前と下前が重なる幅、mm。0 で前の幅の半分 = 今までどおり。仮の決め A-17）。
    pub lap: f64,
    /// 前端の裾の丸み（半径、mm。0 で角。仮の決め A-19）。
    pub round: f64,
}

impl Default for WrapOptions {
    fn default() -> Self {
        WrapOptions {
            flare: ALineOptions::default().flare,
            tie: 0.0,
            seam_pocket: 0.0,
            lap: 0.0,
            round: 0.0,
        }
    }
}

impl WrapOptions {
    /// 形の欄: 名前、値、日本語名（脇ポケットの欄はほかのスカートと同じ場所に出す）。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 4] {
        [
            ("flare", self.flare, "裾の広がり"),
            (
                "wrap_lap",
                self.lap,
                "前の重なり（上前と下前が重なる幅。0 で前の幅の半分）",
            ),
            ("wrap_round", self.round, "前端の裾の丸み（半径。0 で角）"),
            (
                "wrap_tie",
                self.tie,
                "ひもで結ぶ（切ってあると、ボタン 2 個で留める）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 5] {
        [
            ("flare", &mut self.flare),
            ("wrap_lap", &mut self.lap),
            ("wrap_round", &mut self.round),
            ("wrap_tie", &mut self.tie),
            ("seam_pocket", &mut self.seam_pocket),
        ]
    }
}

/// 子どもの大きさか（ひもを付けない、A-08）: ヒップも腰丈も子どもの表の内か、ヒップが 78 cm 未満。
pub fn child_sized(m: &SkirtMeasurements) -> bool {
    (m.hip < CHILD_HIP && m.hip_depth < CHILD_HIP_DEPTH) || m.hip < CHILD_HIP_SURE
}

/// ひもで結ぶか（子どもの大きさではいつもボタン、A-08）。
pub fn has_ties(m: &SkirtMeasurements, o: &WrapOptions) -> bool {
    o.tie >= 0.5 && !child_sized(m)
}

/// ひもの幅（仕上がり、mm。A-06）。
pub fn tie_width(m: &SkirtMeasurements) -> f64 {
    TIE_WIDTH.min(m.belt_width - 10.0).max(10.0)
}

/// ボタンの直径の目安（mm、1 mm 単位。A-07）。
pub fn button_diameter(m: &SkirtMeasurements) -> f64 {
    (BUTTON_RATIO * m.belt_width)
        .round()
        .clamp(BUTTON_RANGE.0, BUTTON_RANGE.1)
}

/// 値を確かめる（A ラインの決まりに、ベルト幅の下限と flag を足す）。
pub fn validate_wrap(m: &SkirtMeasurements, o: &WrapOptions) -> Result<(), Fail> {
    validate_a_line(m, &ALineOptions { flare: o.flare })?;
    skirt::check_range_cm(
        "belt_width",
        m.belt_width,
        "巻きスカートのベルト幅",
        (BELT_WIDTH_MIN, skirt::BELT_WIDTH_RANGE.1),
    )?;
    for (f, v, ja) in [
        ("wrap_tie", o.tie, "ひもで結ぶ"),
        ("seam_pocket", o.seam_pocket, "脇ポケット"),
    ] {
        if !v.is_finite() || !(0.0..=1.0).contains(&v) {
            return Err(fail(f, format!("{ja}は 0 か 1 にしてください")));
        }
    }
    // 上限は製図してから決まる（前の重なりは前のウエストの幅、丸みは前端の位置と長さ）ので `wrap_pieces` で確かめる
    if !o.lap.is_finite() || o.lap < 0.0 || (o.lap > 0.0 && o.lap < LAP_MIN) {
        return Err(fail(
            "wrap_lap",
            format!(
                "前の重なりは {:.0} cm 以上にしてください（0 にすると前の幅の半分）",
                LAP_MIN / 10.0
            ),
        ));
    }
    if !o.round.is_finite() || o.round < 0.0 || (o.round > 0.0 && o.round < ROUND_MIN) {
        return Err(fail(
            "wrap_round",
            format!(
                "前端の裾の丸みは {:.0} cm 以上にしてください（0 にすると角）",
                ROUND_MIN / 10.0
            ),
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_wrap(m: &SkirtMeasurements, o: &WrapOptions) -> Vec<Fail> {
    let mut w = skirt::warnings(m);
    if o.tie >= 0.5 && child_sized(m) {
        w.push(fail(
            "wrap_tie",
            "子どもの大きさなので、ひもは付けずにボタンで留める形にしました（外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）",
        ));
    }
    if o.lap > 0.0 && o.lap < LAP_NARROW {
        w.push(fail(
            "wrap_lap",
            format!(
                "前の重なりが {:.0} cm より狭いと、歩いたり座ったりしたときに前が開きやすくなります",
                LAP_NARROW / 10.0
            ),
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用、mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrapInfo {
    /// 前の重なり: 前中心から前端まで（ウエストの高さで、出来上がり）。上前と下前の重なりはこの 2 倍。
    pub reach: f64,
    /// ウエストの縫い目（ダーツを縫ったあと）: 前スカートの 前中心 → 脇、前端 → 前中心、後ろスカートの全体。
    pub front_seam: f64,
    pub ext_seam: f64,
    pub back_seam: f64,
    /// ウエストベルトの長さ（= 2 ×（front_seam + ext_seam）+ back_seam）。
    pub band_length: f64,
    /// 着たときのウエスト一周（= 2 × front_seam + back_seam）。
    pub closed_waist: f64,
    /// ひもで結ぶか。長いひも・短いひもの長さと幅（ボタンどめは 0）。
    pub ties: bool,
    pub tie_long: f64,
    pub tie_short: f64,
    pub tie_width: f64,
    /// ボタンの直径とボタン穴の長さ（ひもで結ぶときは 0）。
    pub button_diameter: f64,
    pub hole_length: f64,
    /// 脇の縫い目の長さ（前・後ろで同じ）。
    pub side_seam: f64,
    /// 伸ばした分（前中心 → 前端）に入れたダーツの本数（欄「前の重なり」が 0 なら 1）。
    pub ext_darts: usize,
    /// 前端の裾の丸み: 曲線の長さと、丸みで短くなった裾の線の長さ（丸みなしは 0）。
    pub round_arc: f64,
    pub round_hem: f64,
}

fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, v: &[P], closed: bool) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| pt(p)).collect(),
            closed,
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

fn label(at: P, en: &str, ja: &str, height: f64) -> Label {
    Label {
        at: pt(at),
        text_en: en.into(),
        text_ja: ja.into(),
        height,
    }
}

fn notch(a: P, b: P) -> Path {
    poly(Role::Notch, &[a, b], false)
}

fn mx(p: P) -> P {
    (-p.0, p.1)
}

/// パーツを (dx, dy) だけ動かす（数値にする）。
fn shift(p: &mut Piece, dx: f64, dy: f64) {
    let mv = |q: &mut Pt| *q = pt((q.x.value + dx, q.y.value + dy));
    for path in &mut p.paths {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in &mut p.labels {
        mv(&mut l.at);
    }
    p.outside = (p.outside.0 + dx, p.outside.1 + dy);
}

/// A ラインの半身（中心が x = 0）の 1 つの役割の線: 裾（中心 → 脇）、脇の直線（裾 → 腰）、脇の曲線（腰 → ウエスト）、
/// ウエスト（脇 → 中心）の通過点。
struct Half {
    hem: Vec<P>,
    side: Vec<P>,
    curve: Vec<P>,
    waist: Vec<P>,
}

fn half_of(p: &Piece, role: Role, dx: f64) -> Result<Half, Fail> {
    let v: Vec<Vec<P>> = p
        .paths
        .iter()
        .filter(|q| q.role == role)
        .map(|q| {
            geom::control_points(q)
                .into_iter()
                .map(|(x, y)| (x - dx, y))
                .collect()
        })
        .collect();
    if v.len() != 5 || v[0].len() != 3 || v[2].len() != 3 || v[3].len() != 4 {
        return Err(fail("", "A ラインの半身の線の並びが変わっています"));
    }
    let mut it = v.into_iter();
    let mut next = || it.next().unwrap_or_default();
    Ok(Half {
        hem: next(),
        side: next(),
        curve: next(),
        waist: next(),
    })
}

fn darts_of(p: &Piece, dx: f64) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Dart)
        .map(|q| {
            geom::control_points(q)
                .into_iter()
                .map(|(x, y)| (x - dx, y))
                .collect()
        })
        .collect()
}

fn mouth(d: &[P]) -> f64 {
    (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1)
}

/// x が単調な折れ線の、x = `x` の点。
fn at_x(line: &[P], x: f64) -> Option<P> {
    line.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
        if x < lo || x > hi || hi - lo < 1e-12 {
            return None;
        }
        let t = (x - a.0) / (b.0 - a.0);
        Some((x, a.1 + (b.1 - a.1) * t))
    })
}

/// 左右対称の全体の線（左の脇 → 中心 → 右の脇）の通過点。半身の線は 中心 → 脇 の順。
fn full_line(center_to_side: &[P]) -> Vec<P> {
    let mut v: Vec<P> = center_to_side.iter().rev().map(|&p| mx(p)).collect();
    v.extend(center_to_side.iter().skip(1).copied());
    v
}

/// 脇の線（ウエストの脇の点 → 腰 → 裾の脇の点）。
fn side_line(h: &Half) -> Vec<P> {
    let mut line = geom::spline_points(&h.curve, geom::PER);
    line.reverse();
    line.extend(h.side.iter().rev().skip(1).copied());
    line
}

/// 線（上 → 下）に沿って、上から `at` の各距離に、内向き（`inward_x` の符号の側）の合印を作る。
fn marks_along(line: &[P], at: &[f64], inward_x: f64) -> Option<Vec<Path>> {
    let mut out = Vec::new();
    for &s in at {
        let mut acc = 0.0;
        let mut found = None;
        for w in line.windows(2) {
            let len = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            if len > 1e-9 && acc + len >= s {
                let t = (s - acc) / len;
                let q = (
                    w[0].0 + (w[1].0 - w[0].0) * t,
                    w[0].1 + (w[1].1 - w[0].1) * t,
                );
                let mut n = ((w[1].1 - w[0].1) / len, -(w[1].0 - w[0].0) / len);
                if n.0 * inward_x < 0.0 {
                    n = (-n.0, -n.1);
                }
                found = Some(notch(
                    (q.0 + 0.1 * n.0, q.1 + 0.1 * n.1),
                    (q.0 + 5.1 * n.0, q.1 + 5.1 * n.1),
                ));
                break;
            }
            acc += len;
        }
        out.push(found?);
    }
    Some(out)
}

/// 前の重なり（前中心から前端まで、mm。A-03）: 前のウエストの幅 × `REACH_RATIO`。伸ばした分に入る中心の側のダーツと
/// 三つ折りが重ならないように外へ出し、脇の側のダーツにかかるときは作れない。
fn reach_of(waist: &[P], darts: &[Vec<P>]) -> Result<f64, Fail> {
    let sx = waist[0].0;
    let (side_dart, center_dart) = (&darts[0], &darts[1]);
    let min = center_dart[1].0 + mouth(center_dart) / 2.0 + EDGE_FOLD + DART_CLEAR;
    let max = side_dart[1].0 - mouth(side_dart) / 2.0 - DART_CLEAR;
    let reach = (REACH_RATIO * sx).max(min);
    if reach > max {
        return Err(fail(
            "hip",
            "ウエストとヒップの差が大きく、前端がダーツにかかるので巻きスカートを作れません（ヒップを小さくするか、ウエストを大きくしてください）",
        ));
    }
    Ok(reach)
}

/// 前の重なりの決め方: 前中心から前端までと、伸ばした分に入れるダーツの本数（中心の側から）。
struct Lap {
    reach: f64,
    ext_darts: usize,
}

/// 欄「前の重なり」が 0 なら今までどおり（`reach_of`、ダーツ 1 本）。値があれば 前中心から前端まで = 値 ÷ 2 で、
/// 伸ばした分のダーツは、口と三つ折りの間が空くものだけを入れる（前端がダーツの位置やその手前に来るときは、
/// そのダーツと脇の側のダーツは入れない = 伸ばした分は平らなまま。仮の決め A-17・A-18）。
fn lap_of(o: &WrapOptions, waist: &[P], darts: &[Vec<P>]) -> Result<Lap, Fail> {
    if o.lap <= 0.0 {
        return Ok(Lap {
            reach: reach_of(waist, darts)?,
            ext_darts: 1,
        });
    }
    let max = (2.0 * waist[0].0).floor();
    if o.lap < LAP_MIN || o.lap > max {
        return Err(fail(
            "wrap_lap",
            format!(
                "前の重なりは {:.0}〜{:.1} cm（前のウエストの幅の 2 倍 = 前端が反対の脇に届くまで）にしてください（0 にすると前の幅の半分）",
                LAP_MIN / 10.0,
                max / 10.0
            ),
        ));
    }
    let reach = o.lap / 2.0;
    let ext_darts = [&darts[1], &darts[0]]
        .iter()
        .take_while(|d| reach >= d[1].0 + mouth(d) / 2.0 + EDGE_FOLD + DART_CLEAR)
        .count();
    Ok(Lap { reach, ext_darts })
}

/// 折れ線の上の、点 `q` にいちばん近い点: (距離, 点, 始点からの長さ)。
fn nearest(line: &[P], q: P) -> (f64, P, f64) {
    let mut best = (f64::MAX, line[0], 0.0);
    let mut acc = 0.0;
    for w in line.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 1e-18 {
            (((q.0 - w[0].0) * dx + (q.1 - w[0].1) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p = (w[0].0 + dx * t, w[0].1 + dy * t);
        let d = (q.0 - p.0).hypot(q.1 - p.1);
        if d < best.0 {
            best = (d, p, acc + l2.sqrt() * t);
        }
        acc += l2.sqrt();
    }
    best
}

/// 前端の裾の丸み: 前端の線（x = −reach の縦の線）と裾の線の両方に接する半径 `r` の円弧。
struct Round {
    /// 丸みの始まり（前端の線の上）と終わり（裾の線の上）。
    top: P,
    end: P,
    /// 曲線の通過点（始まり → 終わり）。
    arc: Vec<P>,
    arc_len: f64,
    /// 丸みで短くなった裾の線の長さ（角 → 終わり）。
    hem_cut: f64,
}

/// `hem` は丸みなしの裾の線（前端の角 → 脇）の点列。半径は `ROUND_MIN` から、前中心の 1 cm 手前・前端の長さの半分まで（A-19）。
fn round_of(r: f64, reach: f64, e_top: P, hem: &[P]) -> Result<Round, Fail> {
    let corner = hem[0];
    let max = (reach - ROUND_CF_CLEAR)
        .min(ROUND_EDGE_RATIO * (e_top.1 - corner.1))
        .floor();
    if r < ROUND_MIN || r > max {
        return Err(fail(
            "wrap_round",
            format!(
                "前端の裾の丸みは {:.0}〜{:.1} cm にしてください（丸みは前中心の {:.0} cm 手前まで、前端の長さの半分まで。0 にすると角）",
                ROUND_MIN / 10.0,
                max.max(ROUND_MIN) / 10.0,
                ROUND_CF_CLEAR / 10.0
            ),
        ));
    }
    // 円の中心は前端から r 内。裾の線までの距離が r になる高さを二分法で探す
    let cx = -reach + r;
    let (mut lo, mut hi) = (corner.1 - r, corner.1 + 3.0 * r);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        let (d, p, _) = nearest(hem, (cx, mid));
        if d < r || p.1 > mid {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let cy = 0.5 * (lo + hi);
    let (_, end, hem_cut) = nearest(hem, (cx, cy));
    let top = (-reach, cy);
    let pi = std::f64::consts::PI;
    let mut a1 = (end.1 - cy).atan2(end.0 - cx);
    if a1 < pi {
        a1 += 2.0 * pi;
    }
    let sweep = a1 - pi;
    if !(0.25 * pi..=0.75 * pi).contains(&sweep) || top.1 >= e_top.1 {
        return Err(fail("wrap_round", "前端の裾の丸みを作れません"));
    }
    // 通過点は 18 等分（約 5° おき。数を号で変えない）。両端のすぐ内（1°）にも置いて、曲線の端の向きを
    // 前端の線・裾の線にそろえる（スプラインは端で曲がりが 0 になるので、端の区間が長いと向きがずれる）
    let n = ROUND_STEPS;
    let lead = 1f64.to_radians();
    let mut at: Vec<f64> = (0..=n).map(|i| sweep * i as f64 / n as f64).collect();
    at.insert(1, lead);
    at.insert(n + 1, sweep - lead);
    let n = at.len() - 1;
    let mut arc: Vec<P> = at
        .iter()
        .map(|t| (cx + r * (pi + t).cos(), cy + r * (pi + t).sin()))
        .collect();
    arc[0] = top;
    arc[n] = end;
    Ok(Round {
        top,
        end,
        arc,
        arc_len: r * sweep,
        hem_cut,
    })
}

/// 同じ点が続かない折れ線にする。
fn dedup(v: &[P]) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for &p in v {
        if out
            .last()
            .is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) > 1e-6)
        {
            out.push(p);
        }
    }
    out
}

/// 巻きスカートの型紙: 前スカート（2 枚）、後ろスカート、ウエストベルト、（ひも 2 本）の順。
pub fn wrap_pieces(m: &SkirtMeasurements, o: &WrapOptions) -> Result<(Vec<Piece>, WrapInfo), Fail> {
    validate_wrap(m, o)?;
    let halves = skirt_pieces(m, Some(Expr::param("flare", o.flare)));
    let (hf, hb) = (&halves[0], &halves[1]);
    // 後ろの半身は右へずらして作ってある。中心の線（出来上がり線の最後の線）の x を引く
    let bdx = hb
        .paths
        .iter()
        .rfind(|q| q.role == Role::Stitch)
        .map(|q| geom::control_points(q)[0].0)
        .unwrap_or(0.0);
    let seam = m.seam_allowance;
    let ties = has_ties(m, o);

    // ---- 前スカート ----
    let (fs, fb) = (
        half_of(hf, Role::Stitch, 0.0)?,
        half_of(hf, Role::AllowanceBase, 0.0)?,
    );
    let fd = darts_of(hf, 0.0);
    if fd.len() != 2 || fd.iter().any(|d| d.len() != 3) {
        return Err(fail("", "前スカートのダーツがありません"));
    }
    let lap = lap_of(o, &fs.waist, &fd)?;
    let (reach, auto) = (lap.reach, o.lap <= 0.0);
    // 前中心で写した全体の線の上で、x の点を取る（前端は x = −reach）
    let rev = |v: &[P]| v.iter().rev().copied().collect::<Vec<P>>();
    let on_x = |center_to_side: &[P], x: f64| {
        at_x(
            &geom::spline_points(&full_line(center_to_side), geom::PER),
            x,
        )
        .ok_or_else(|| fail("", "前端の点を決められません"))
    };
    let on = |center_to_side: &[P]| on_x(center_to_side, -reach);
    let waist_cs = rev(&fs.waist);
    let (e_top, e_hem, e_hem_b) = (on(&waist_cs)?, on(&fs.hem)?, on(&fb.hem)?);
    // 伸ばした分のダーツ（前の半身のダーツを前中心で写す。中心の側から）
    let ext: Vec<Vec<P>> = [&fd[1], &fd[0]]
        .iter()
        .take(lap.ext_darts)
        .map(|d| d.iter().rev().map(|&p| mx(p)).collect())
        .collect();
    // ウエスト: 脇 → 1/3 → 2/3 → 前中心 → 写した 2/3 → 前端。欄「前の重なり」に値があるときは、写した線の上の
    // 2 点（前中心から前端までの 1/3・2/3）を通す。通過点の数を号で変えない（グレーディングで形をそろえる）
    let mut waist = fs.waist.clone();
    if auto {
        waist.push(mx(fs.waist[2]));
    } else {
        waist.push(on_x(&waist_cs, -reach / 3.0)?);
        waist.push(on_x(&waist_cs, -reach * 2.0 / 3.0)?);
    }
    waist.push(e_top);
    // 裾: 始まりの点（前端の角か、丸みの終わり）→（値があるときは、写した線の上の中間の点）→ 前中心 → 脇
    let hem = |h: &Half, e: P| -> Result<Vec<P>, Fail> {
        let mut v = vec![e];
        if !auto {
            v.push(on_x(&h.hem, e.0 / 2.0)?);
        }
        v.extend(h.hem.iter().copied());
        Ok(v)
    };
    let xe = -reach - (EDGE_ALLOWANCE - seam).max(0.0);
    // 前端の裾の丸み（A-19・A-20）: 丸みの所の縫い代は縫い代の幅（バイアステープで始末）。前端と裾の折り代は、
    // 丸みの始まり・終わりの手前で 45° に細くする
    let round = if o.round > 0.0 {
        let line = geom::spline_points(&hem(&fs, e_hem)?, geom::PER);
        Some(round_of(o.round, reach, e_top, &line)?)
    } else {
        None
    };
    let (stitch_tail, base_tail, hem_s, hem_b) = match &round {
        None => (
            vec![poly(Role::Stitch, &[e_top, e_hem], false)],
            vec![poly(
                Role::AllowanceBase,
                &[e_top, (xe, e_top.1), (xe, e_hem_b.1), e_hem_b],
                false,
            )],
            hem(&fs, e_hem)?,
            hem(&fb, e_hem_b)?,
        ),
        Some(r) => {
            // 細くする斜めの線は、丸みの始まり・終わりから縫い代の幅だけ手前で終える（丸みの曲線とじかに
            // つなぐと、ずらした線の角が曲線の細かい辺にかかって、裁ち切り線にひげが出る）
            let dx = -reach - xe;
            let edge = dedup(&[
                e_top,
                (xe, e_top.1),
                (xe, r.top.1 + seam + dx),
                (-reach, r.top.1 + seam),
                r.top,
            ]);
            let mut base = vec![
                poly(Role::AllowanceBase, &edge, false),
                spline(Role::AllowanceBase, &r.arc),
            ];
            let hem_s = hem(&fs, r.end)?;
            let drop = r.end.1 - on_x(&fb.hem, r.end.0)?.1;
            let hem_b = if drop > 0.5 {
                let line = geom::spline_points(&hem_s, geom::PER);
                let flat = at_x(&line, r.end.0 + seam)
                    .ok_or_else(|| fail("wrap_round", "前端の裾の丸みを作れません"))?;
                // 裾の折り代の線は、細くなった先から脇まで。前中心の通過点の代わりに、元の線の上の中間の点を通す
                // （細くなった先が前中心に近くても、通過点の数が変わらない）
                let pb = on_x(&fb.hem, flat.0 + drop)?;
                base.push(poly(Role::AllowanceBase, &[r.end, flat, pb], false));
                let via = on_x(&fb.hem, (pb.0 + fb.hem[1].0) / 2.0)?;
                vec![pb, via, fb.hem[1], fb.hem[2]]
            } else {
                hem_s.clone()
            };
            (
                vec![
                    poly(Role::Stitch, &[e_top, r.top], false),
                    spline(Role::Stitch, &r.arc),
                ],
                base,
                hem_s,
                hem_b,
            )
        }
    };
    let mut paths = vec![
        spline(Role::Stitch, &hem_s),
        poly(Role::Stitch, &fs.side, false),
        spline(Role::Stitch, &fs.curve),
        spline(Role::Stitch, &waist),
    ];
    paths.extend(stitch_tail);
    paths.extend([
        spline(Role::AllowanceBase, &hem_b),
        poly(Role::AllowanceBase, &fb.side, false),
        spline(Role::AllowanceBase, &fb.curve),
        spline(Role::AllowanceBase, &waist),
    ]);
    paths.extend(base_tail);
    let mut front = Piece {
        name: "WrapFront".into(),
        paths,
        labels: Vec::new(),
        outside: (xe - 100.0, -100.0),
    };
    for d in [&fd[0], &fd[1]].into_iter().chain(&ext) {
        front.paths.push(poly(Role::Dart, d, false));
    }
    front.paths.extend(
        hf.paths
            .iter()
            .filter(|q| q.role == Role::Grain || q.role == Role::Notch)
            .cloned(),
    );
    // 前中心の合印（ウエストと裾）。上前と下前は、前中心どうしを合わせて重ねる
    let (cf_top, cf_hem) = (fs.waist[3], fs.hem[0]);
    front
        .paths
        .push(notch((0.0, cf_top.1 - 0.1), (0.0, cf_top.1 - 5.1)));
    front
        .paths
        .push(notch((0.0, cf_hem.1 + 0.1), (0.0, cf_hem.1 + 5.1)));
    let hip_y = m.length - m.hip_depth;
    let wf = fs.side[fs.side.len() - 1].0;
    front.labels.push(label(
        (0.5 * wf, hip_y + 60.0),
        "WRAP FRONT",
        "前スカート（左右 2 枚。前端は 1 + 1.5 cm の三つ折り）",
        8.0,
    ));
    front
        .labels
        .push(label((0.0, cf_top.1 - 20.0), "CENTER FRONT", "前中心", 4.0));
    if let Some(r) = &round {
        // 丸みの始まりと終わりの合印（折り代はここから細くなり、間はバイアステープで始末する）
        front
            .paths
            .push(notch((r.top.0 + 0.1, r.top.1), (r.top.0 + 5.1, r.top.1)));
        front
            .paths
            .push(notch((r.end.0, r.end.1 + 0.1), (r.end.0, r.end.1 + 5.1)));
        front.labels.push(label(
            (r.end.0 + 5.0, r.end.1 + 15.0),
            "ROUND HEM (BIAS TAPE)",
            &format!(
                "丸み {:.1} cm（縫い代で裁ち、バイアステープで始末）",
                o.round / 10.0
            ),
            4.0,
        ));
    }
    let fline = side_line(&fs);
    let side_seam = geom::length(&fline);
    let pocket = o.seam_pocket >= 0.5;
    let short = || {
        fail(
            "seam_pocket",
            "脇の縫い目が短いので脇ポケットを付けられません",
        )
    };
    let at = [SEAM_POCKET.0, SEAM_POCKET.1];
    if pocket {
        front
            .paths
            .extend(marks_along(&fline, &at, -1.0).ok_or_else(short)?);
    }
    // ウエストの縫い目: 脇 → 前中心（ダーツ 2 本を引く）、前中心 → 前端（写したダーツ 1 本を引く）
    let ws = geom::spline_points(&waist, geom::PER);
    let k = 3 * geom::PER;
    let front_seam = geom::length(&ws[..=k]) - mouth(&fd[0]) - mouth(&fd[1]);
    let ext_seam = geom::length(&ws[k..]) - ext.iter().map(|d| mouth(d)).sum::<f64>();

    // ---- 後ろスカート（後ろ中心で開いた 1 枚）----
    let (bs, bb) = (
        half_of(hb, Role::Stitch, bdx)?,
        half_of(hb, Role::AllowanceBase, bdx)?,
    );
    let bd = darts_of(hb, bdx);
    if bd.len() != 2 || bd.iter().any(|d| d.len() != 3) {
        return Err(fail("", "後ろスカートのダーツがありません"));
    }
    let outline = |role: Role, h: &Half| {
        let mirrored = |v: &[P]| v.iter().rev().map(|&p| mx(p)).collect::<Vec<P>>();
        vec![
            spline(role, &full_line(&h.hem)),
            poly(role, &h.side, false),
            spline(role, &h.curve),
            spline(role, &rev(&full_line(&rev(&h.waist)))),
            spline(role, &mirrored(&h.curve)),
            poly(role, &mirrored(&h.side), false),
        ]
    };
    let mut paths = outline(Role::Stitch, &bs);
    paths.extend(outline(Role::AllowanceBase, &bb));
    for d in &bd {
        paths.push(poly(Role::Dart, d, false));
        let md: Vec<P> = d.iter().rev().map(|&p| mx(p)).collect();
        paths.push(poly(Role::Dart, &md, false));
    }
    let (cb_top, cb_hem) = (bs.waist[3], bs.hem[0]);
    paths.push(poly(
        Role::Grain,
        &[(0.0, 150.0), (0.0, m.length - 150.0)],
        false,
    ));
    let wb = bs.side[bs.side.len() - 1].0;
    for s in [1.0, -1.0] {
        paths.push(notch((s * wb, hip_y), (s * (wb - 5.0), hip_y)));
    }
    paths.push(notch((0.0, cb_top.1 - 0.1), (0.0, cb_top.1 - 5.1)));
    paths.push(notch((0.0, cb_hem.1 + 0.1), (0.0, cb_hem.1 + 5.1)));
    let bline = side_line(&bs);
    if pocket {
        paths.extend(marks_along(&bline, &at, -1.0).ok_or_else(short)?);
        let left: Vec<P> = bline.iter().map(|&p| mx(p)).collect();
        paths.extend(marks_along(&left, &at, 1.0).ok_or_else(short)?);
    }
    let bws = geom::spline_points(&full_line(&rev(&bs.waist)), geom::PER);
    let back_seam = geom::length(&bws) - 2.0 * (mouth(&bd[0]) + mouth(&bd[1]));
    let mut back = Piece {
        name: "WrapBack".into(),
        paths,
        labels: vec![label(
            (0.5 * wb, hip_y - 30.0),
            "WRAP BACK",
            "後ろスカート（1 枚。後ろ中心は縫い目なし）",
            8.0,
        )],
        outside: (-wb - 100.0, -100.0),
    };
    let f_right = fs.hem[2].0.max(wf);
    let b_half = bs.hem[2].0.max(wb);
    shift(&mut back, f_right + GAP + b_half, 0.0);

    // ---- ウエストベルト: 下前の前端 → 前中心 → 右脇 → 後ろ中心 → 左脇 → 前中心 → 上前の前端 ----
    let (e, f, b) = (ext_seam, front_seam, back_seam / 2.0);
    let band_length = 2.0 * (e + f + b);
    let bw = m.belt_width;
    let y0 = -(2.0 * bw + m.hem_allowance + 100.0);
    let mut belt = waistband_piece(Expr::mm(band_length), Expr::mm(2.0 * bw), Expr::mm(y0));
    let marks = [e, e + f, e + f + b, e + f + 2.0 * b, e + 2.0 * f + 2.0 * b];
    for x in marks {
        belt.paths.push(notch((x, y0 + 0.1), (x, y0 + 5.1)));
    }
    let (outer_y, inner_y) = (y0 + 1.5 * bw, y0 + 0.5 * bw);
    let tw = tie_width(m);
    let (dia, hole) = if ties {
        (0.0, 0.0)
    } else {
        let d = button_diameter(m);
        (d, d + HOLE_EXTRA)
    };
    let (mut tie_long, mut tie_short) = (0.0, 0.0);
    if ties {
        // ひも通し口: 左脇の位置に、表になる側と裏になる側の両方（二つ折りにすると重なる）
        let xs = marks[3];
        let half = (tw + SLIT_EXTRA) / 2.0;
        for y in [outer_y, inner_y] {
            belt.paths
                .push(poly(Role::Notch, &[(xs, y - half), (xs, y + half)], false));
        }
        belt.labels.push(label(
            (xs + 55.0, y0 + 1.3 * bw),
            "TIE SLIT",
            &format!(
                "ひも通し口 {:.1} cm（左脇。表と裏の両方）",
                2.0 * half / 10.0
            ),
            4.0,
        ));
        // 長いひも: 下前の端 → 左脇の通し口 → 後ろ → 右脇 → 上前の端まで回して結ぶ。短いひも: 上前の端
        tie_long = ((2.0 * (f - e) + 2.0 * b + TIE_BOW) / 10.0).ceil() * 10.0;
        tie_short = TIE_BOW;
    } else {
        // 外のボタン: 上前の端のボタン穴と、その下に来る下前のベルト（前中心から重なりの分だけ右脇の側）のボタン
        // 内のボタン: 下前の端のボタン穴と、上前のベルトの裏（前中心から重なりの分だけ左脇の側）のボタン
        let cross = |x: f64, y: f64| {
            [
                poly(Role::Notch, &[(x - 3.0, y), (x + 3.0, y)], false),
                poly(Role::Notch, &[(x, y - 3.0), (x, y + 3.0)], false),
            ]
        };
        let hole_at = |x: f64, y: f64| {
            poly(
                Role::Notch,
                &[(x - hole / 2.0, y), (x + hole / 2.0, y)],
                false,
            )
        };
        let (x_hole_o, x_btn_o) = (band_length - BUTTON_INSET, 2.0 * e - BUTTON_INSET);
        let (x_hole_i, x_btn_i) = (BUTTON_INSET, band_length - 2.0 * e + BUTTON_INSET);
        belt.paths.push(hole_at(x_hole_o, outer_y));
        belt.paths.push(hole_at(x_hole_i, outer_y));
        belt.paths.extend(cross(x_btn_o, outer_y));
        belt.paths.extend(cross(x_btn_i, inner_y));
        let hole_ja = format!("ボタン穴 {:.1} cm", hole / 10.0);
        belt.labels.push(label(
            (x_hole_o - 45.0, y0 + 1.3 * bw),
            "BUTTONHOLE",
            &hole_ja,
            4.0,
        ));
        // 重なりを狭くすると、表のボタンが下前の端のボタン穴に近づく。文字が重なるときは、ボタン穴の文字を下の段に
        let low = !auto && x_btn_o < x_hole_i + 105.0;
        belt.labels.push(label(
            (x_hole_i + 45.0, y0 + if low { 0.25 } else { 1.3 } * bw),
            "BUTTONHOLE",
            &hole_ja,
            4.0,
        ));
        belt.labels.push(label(
            (x_btn_o, y0 + 1.3 * bw),
            "BUTTON",
            "ボタン（表）",
            4.0,
        ));
        belt.labels.push(label(
            (x_btn_i, y0 + 0.25 * bw),
            "BUTTON",
            "ボタン（裏）",
            4.0,
        ));
    }
    for l in belt.labels.iter_mut().take(1) {
        l.text_ja = "ウエストベルト（左端が下前、右端が上前）".into();
    }
    shift(&mut belt, xe, 0.0);

    let mut out = vec![front, back, belt];
    if ties {
        let step = 2.0 * seam + 40.0;
        let mut y = y0;
        for (name, en, ja, l) in [
            (
                "WrapTieLong",
                "TIE (LONG)",
                "長いひも（1 本、二つ折り。下前のベルトの端に付ける）",
                tie_long,
            ),
            (
                "WrapTieShort",
                "TIE (SHORT)",
                "短いひも（1 本、二つ折り。上前のベルトの端に付ける）",
                tie_short,
            ),
        ] {
            y -= step + 2.0 * tw;
            let mut t = waistband_piece(Expr::mm(l), Expr::mm(2.0 * tw), Expr::mm(y));
            t.name = name.into();
            for lb in &mut t.labels {
                lb.text_en = en.into();
                lb.text_ja = ja.into();
                lb.height = 5.0;
            }
            shift(&mut t, xe, 0.0);
            out.push(t);
        }
    }
    Ok((
        out,
        WrapInfo {
            reach,
            front_seam,
            ext_seam,
            back_seam,
            band_length,
            closed_waist: 2.0 * front_seam + back_seam,
            ties,
            tie_long,
            tie_short,
            tie_width: if ties { tw } else { 0.0 },
            button_diameter: dia,
            hole_length: hole,
            side_seam,
            ext_darts: lap.ext_darts,
            round_arc: round.as_ref().map_or(0.0, |r| r.arc_len),
            round_hem: round.as_ref().map_or(0.0, |r| r.hem_cut),
        },
    ))
}

#[cfg(test)]
#[path = "wrap_tests.rs"]
mod tests;
