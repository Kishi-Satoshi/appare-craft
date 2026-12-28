//! サロペットスカート（胸当てと肩ひもの付いたギャザースカート、仮の決め R-01〜R-19）。
//!
//! 新しい製図式は作らず、スカートはギャザースカート（gather.rs、段なし）の前・後ろの長方形を使う。足すのは:
//! - ウエスト: 前は平らなウエストベルト（表・裏の 2 枚。上の辺のはぎ目に胸当てを挟む）、後ろは二つ折りのゴム通しのベルト
//!   （あきなし、はいて着る。R-03）。「後ろ当て」を付けるときは、一周の平らなベルト（表・裏の 2 枚、左脇あき）にする（R-10）
//! - 胸当て: 上が狭い台形を表・裏の 2 枚（R-05）。上の両角にボタン穴の印（R-08）
//! - 肩ひも: 二つ折りの帯を 2 本。後ろのベルト（か後ろ当て）に縫い付け、前はボタン 2 個で長さを変える（R-07・R-08）
//! - 胸当てのポケット（R-09）、後ろ当て（R-10）は選択。後ろ当てを付けると左脇あきになり、あきの見返しと持ち出しを足す（R-18・R-19）
//!
//! 座標は gather.rs と同じ（mm、スカートの裾が y = 0、上が +y）。ベルトと肩ひもはスカートの下、胸当ては右に置く。

use crate::gather::{self, GatherMeasurements};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::pocket;

type Fail = (String, String);
type P = (f64, f64);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// ウエストのギャザー分量の既定（倍、仮の決め R-02）。ギャザースカート（1.8）より多く、ウエストの開きをヒップより大きくする。
pub const GATHER: f64 = 2.0;
/// 背丈の既定（婦人、mm）と範囲（R-04）。肩ひもの長さを決める。
pub const BACK_LENGTH: f64 = 380.0;
pub const BACK_LENGTH_RANGE: (f64, f64) = (200.0, 520.0);
/// 胸当ての上の幅 ÷ 胸囲、高さ ÷ 背丈（号の表の値を作る比。5 mm 単位に丸める。仮の決め R-05）。
pub const BIB_WIDTH_RATIO: f64 = 0.28;
pub const BIB_HEIGHT_RATIO: f64 = 0.6;
/// 胸当ての上の幅・高さの既定（婦人 9 号: 胸囲 83 cm × 0.28、背丈 38 cm × 0.6。R-05）と範囲。
pub const BIB_WIDTH: f64 = 230.0;
pub const BIB_HEIGHT: f64 = 230.0;
pub const BIB_WIDTH_RANGE: (f64, f64) = (100.0, 350.0);
pub const BIB_HEIGHT_RANGE: (f64, f64) = (80.0, 350.0);
/// 胸当ての下の幅は上の幅 + 2 × これ（片側の広がり、mm。R-05）。
pub const BIB_FLARE: f64 = 20.0;
/// 胸当ての高さ ÷ 背丈の上限（R-05）。これより高いと首にかかる。
pub const BIB_HEIGHT_MAX_RATIO: f64 = 0.75;
/// 胸当ての下の幅と、前のウエスト（半身 × 2）の差の下限（mm、R-05）。
pub const BIB_SIDE_MIN: f64 = 20.0;
/// 肩ひもの幅（仕上がり）の既定・子どもの号の値・範囲（mm、R-06）。
pub const STRAP_WIDTH: f64 = 30.0;
pub const KID_STRAP_WIDTH: f64 = 25.0;
pub const STRAP_WIDTH_RANGE: (f64, f64) = (20.0, 50.0);
/// 肩ひもの長さの式で、前の肩からウエストまでを背丈より長く見る分（mm、R-07）。
pub const STRAP_FRONT_EXTRA: f64 = 20.0;
/// 肩ひものボタン: 先からいちばん外のボタンまで、ボタンの間隔（mm、R-08）。ボタンは 2 個。
pub const STRAP_TIP: f64 = 20.0;
pub const STRAP_STEP: f64 = 30.0;
/// ボタンの直径 ÷ 肩ひもの幅と、直径の範囲（mm、R-08）。ボタン穴の長さ = 直径 + `HOLE_EXTRA`。
pub const BUTTON_RATIO: f64 = 0.6;
pub const BUTTON_RANGE: (f64, f64) = (13.0, 20.0);
pub const HOLE_EXTRA: f64 = 3.0;
/// ボタン穴（縦）の上の端: 胸当ての上の辺から下へ（mm）。肩ひもの中心: 胸当ての上の角から内へ 肩ひもの幅 ÷ 2 + これ（mm、R-08）。
pub const HOLE_TOP: f64 = 12.0;
pub const HOLE_SIDE: f64 = 5.0;
/// 左右のボタン穴の間（肩ひもの内側の端どうし）の下限（mm、R-08）。
pub const HOLE_BETWEEN_MIN: f64 = 30.0;
/// 後ろのゴムの長さ ÷（ウエスト ÷ 2）（両端の縫い止めは別。R-03）。
pub const ELASTIC_RATIO: f64 = 0.9;
/// はけるかの目安: ウエストの開きがこれより短いと注意（ギャザースカートのゴム入りウエストと同じ式、R-03）。
pub const OPENING_RATIO: f64 = 1.45;
pub const OPENING_BASE: f64 = 20.0;
/// 胸当てのポケット: 幅 ÷ 胸当ての上の幅、深さ ÷ 胸当ての高さ、下の端 ÷ 胸当ての高さ（5 mm 単位。R-09）と、作れる下限（mm）。
pub const POCKET_WIDTH_RATIO: f64 = 0.55;
pub const POCKET_DEPTH_RATIO: f64 = 0.45;
pub const POCKET_BOTTOM_RATIO: f64 = 0.15;
pub const POCKET_MIN: (f64, f64) = (60.0, 50.0);
/// 後ろ当ての高さ ÷ 胸当ての高さ（5 mm 単位、R-10）。
pub const BACK_BIB_RATIO: f64 = 0.5;
/// 左脇あきのベルトの持ち出し（mm、R-10）。ギャザースカートのベルトと同じ。
pub const BELT_OVERLAP: f64 = 30.0;
/// 左脇あきの長さ ÷（ウエスト + ゆとり）と、長さの範囲（mm、5 mm 単位。仮の決め R-19）。スカート丈の半分までにする。
pub const SIDE_OPENING_RATIO: f64 = 0.28;
pub const SIDE_OPENING_RANGE: (f64, f64) = (120.0, 180.0);
/// 左脇あきの見返し・持ち出しの幅（仕上がり、mm。持ち出しはベルトの持ち出しと同じ）と、あき止まりから下へ伸ばす長さ（mm、R-18）。
pub const SIDE_OPENING_WIDTH: f64 = BELT_OVERLAP;
pub const SIDE_OPENING_BELOW: f64 = 20.0;
/// パーツを並べるすき間（縫い代の外から、mm）。
pub const GAP: f64 = 40.0;

/// サロペットスカートだけの設定（mm、flag は 0/1）。
#[derive(Debug, Clone, PartialEq)]
pub struct SalopetteOptions {
    pub back_length: f64,
    pub bib_width: f64,
    pub bib_height: f64,
    pub strap_width: f64,
    /// 肩ひもを後ろで交差させる（0/1）。
    pub strap_cross: f64,
    /// 胸当てにポケットを付ける（0/1）。
    pub bib_pocket: f64,
    /// 後ろ当てを付ける（0/1。1 は後ろのゴムをやめて左脇あきにする）。
    pub back_bib: f64,
}

impl Default for SalopetteOptions {
    fn default() -> Self {
        SalopetteOptions {
            back_length: BACK_LENGTH,
            bib_width: BIB_WIDTH,
            bib_height: BIB_HEIGHT,
            strap_width: STRAP_WIDTH,
            strap_cross: 1.0,
            bib_pocket: 0.0,
            back_bib: 0.0,
        }
    }
}

impl SalopetteOptions {
    /// 形の欄: 名前、値、日本語名（背丈は採寸の欄 `body_fields` に入れる）。
    pub fn fields(&self) -> [(&'static str, f64, &'static str); 6] {
        [
            ("bib_width", self.bib_width, "胸当ての幅（上の辺）"),
            ("bib_height", self.bib_height, "胸当ての高さ"),
            ("strap_width", self.strap_width, "肩ひもの幅（仕上がり）"),
            (
                "strap_cross",
                self.strap_cross,
                "肩ひもを後ろで交差させる（切るとまっすぐ）",
            ),
            ("bib_pocket", self.bib_pocket, "胸当てにポケットを付ける"),
            (
                "back_bib",
                self.back_bib,
                "後ろ当てを付ける（後ろのゴムをやめて、左脇あきにする）",
            ),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 7] {
        [
            ("back_length", &mut self.back_length),
            ("bib_width", &mut self.bib_width),
            ("bib_height", &mut self.bib_height),
            ("strap_width", &mut self.strap_width),
            ("strap_cross", &mut self.strap_cross),
            ("bib_pocket", &mut self.bib_pocket),
            ("back_bib", &mut self.back_bib),
        ]
    }
}

/// サロペットスカートの既定の採寸値（婦人 9 号。段はなし、ギャザー分量は R-02）。
pub fn default_measurements() -> GatherMeasurements {
    GatherMeasurements {
        gather: GATHER,
        ..GatherMeasurements::default()
    }
}

/// 段の欄は使わない（送られても読まない、R-01）。
pub fn unused_field(name: &str) -> bool {
    name == "tiers" || name == "tier_gather"
}

/// 採寸の欄: ギャザースカートの欄から段の 2 つを除き、スカート丈の次に背丈を入れる。
pub fn body_fields(
    m: &GatherMeasurements,
    o: &SalopetteOptions,
) -> Vec<(&'static str, f64, &'static str)> {
    let mut out = Vec::new();
    for f in m.fields() {
        if unused_field(f.0) {
            continue;
        }
        out.push(f);
        if f.0 == "length" {
            out.push(("back_length", o.back_length, "背丈"));
        }
    }
    out
}

/// 5 mm 単位に丸める。
pub fn round5(v: f64) -> f64 {
    (v / 5.0).round() * 5.0
}

/// 号の表の値: 胸囲から胸当ての上の幅、背丈から胸当ての高さ（R-05）。
pub fn bib_width_for(bust: f64) -> f64 {
    round5(BIB_WIDTH_RATIO * bust).clamp(BIB_WIDTH_RANGE.0, BIB_WIDTH_RANGE.1)
}
pub fn bib_height_for(back_length: f64) -> f64 {
    round5(BIB_HEIGHT_RATIO * back_length).clamp(BIB_HEIGHT_RANGE.0, BIB_HEIGHT_RANGE.1)
}

/// ボタンの直径の目安（mm、1 mm 単位。R-08）。
pub fn button_diameter(strap_width: f64) -> f64 {
    (BUTTON_RATIO * strap_width)
        .round()
        .clamp(BUTTON_RANGE.0, BUTTON_RANGE.1)
}

/// 後ろ当てを付けるか。
pub fn has_back_bib(o: &SalopetteOptions) -> bool {
    o.back_bib >= 0.5
}

/// スカートの段をなくした採寸値。
fn skirt_measurements(m: &GatherMeasurements) -> GatherMeasurements {
    GatherMeasurements {
        tiers: 1.0,
        tier_gather: GatherMeasurements::default().tier_gather,
        ..m.clone()
    }
}

/// 胸当ての下の幅。
pub fn bib_bottom(o: &SalopetteOptions) -> f64 {
    o.bib_width + 2.0 * BIB_FLARE
}

/// 後ろ当ての高さ（付けないときは 0）。
pub fn back_bib_height(o: &SalopetteOptions) -> f64 {
    if has_back_bib(o) {
        round5(BACK_BIB_RATIO * o.bib_height)
    } else {
        0.0
    }
}

/// 左脇あきの長さ（ウエストの縫い目からあき止まりまで、mm。後ろ当てを付けないときは 0。仮の決め R-19）:
/// （ウエスト + ゆとり）× 0.28 を 5 mm 単位に丸めて 12〜18 cm、スカート丈の半分まで。
/// ベルトを開いた一周（W + あき × 2）がヒップを通る長さ（婦人 9 号で 65 + 36 = 101 cm、ヒップ 91 cm）。
pub fn side_opening(m: &GatherMeasurements, o: &SalopetteOptions) -> f64 {
    if !has_back_bib(o) {
        return 0.0;
    }
    round5(SIDE_OPENING_RATIO * (m.waist + m.waist_ease))
        .clamp(SIDE_OPENING_RANGE.0, SIDE_OPENING_RANGE.1)
        .min((m.length / 10.0).floor() * 5.0)
}

/// 肩ひもの中心（胸当ての中心から左右へ、mm）。
pub fn strap_offset(o: &SalopetteOptions) -> f64 {
    o.bib_width / 2.0 - o.strap_width / 2.0 - HOLE_SIDE
}

/// 胸当てのポケットの幅と深さ（R-09）。
pub fn pocket_size(o: &SalopetteOptions) -> (f64, f64) {
    (
        round5(POCKET_WIDTH_RATIO * o.bib_width),
        round5(POCKET_DEPTH_RATIO * o.bib_height),
    )
}

/// 肩ひもの長さ（仕上がり、後ろの付け線から先まで。mm、R-07）: 内側のボタンで体に合い、外側のボタンで `STRAP_STEP` 長くなる。
pub fn strap_length(o: &SalopetteOptions) -> f64 {
    let dia = button_diameter(o.strap_width);
    // 前: 肩から胸当てのボタン穴の上の端にかかるボタンの中心まで
    let front = o.back_length + STRAP_FRONT_EXTRA - (o.bib_height - HOLE_TOP - dia / 2.0);
    // 後ろ: 肩からウエスト（後ろ当ての上）まで。交差は左右の付け位置の分だけ斜めに長い
    let drop = o.back_length - back_bib_height(o);
    let back = if o.strap_cross >= 0.5 {
        drop.hypot(2.0 * strap_offset(o))
    } else {
        drop
    };
    (front + back + STRAP_STEP + STRAP_TIP).round()
}

/// 値を確かめる。
pub fn validate_salopette(m: &GatherMeasurements, o: &SalopetteOptions) -> Result<(), Fail> {
    gather::validate_gather(&skirt_measurements(m))?;
    let ranges: [(&str, f64, (f64, f64), &str); 4] = [
        ("back_length", o.back_length, BACK_LENGTH_RANGE, "背丈"),
        ("bib_width", o.bib_width, BIB_WIDTH_RANGE, "胸当ての幅"),
        ("bib_height", o.bib_height, BIB_HEIGHT_RANGE, "胸当ての高さ"),
        (
            "strap_width",
            o.strap_width,
            STRAP_WIDTH_RANGE,
            "肩ひもの幅",
        ),
    ];
    for (name, v, (lo, hi), ja) in ranges {
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
        if !(lo..=hi).contains(&v) {
            return Err(fail(
                name,
                format!("{ja}は {}〜{} cm にしてください", lo / 10.0, hi / 10.0),
            ));
        }
    }
    for (name, v, ja) in [
        ("strap_cross", o.strap_cross, "肩ひもの交差"),
        ("bib_pocket", o.bib_pocket, "胸当てのポケット"),
        ("back_bib", o.back_bib, "後ろ当て"),
    ] {
        if !v.is_finite() {
            return Err(fail(name, format!("{ja}が数値ではありません")));
        }
    }
    let max_h = (BIB_HEIGHT_MAX_RATIO * o.back_length).floor();
    if o.bib_height > max_h {
        return Err(fail(
            "bib_height",
            format!(
                "胸当ての高さは背丈の 3/4（{:.1} cm）までにしてください（首にかかります）",
                max_h / 10.0
            ),
        ));
    }
    let min_w = 2.0 * (o.strap_width + HOLE_SIDE) + HOLE_BETWEEN_MIN;
    if o.bib_width < min_w {
        return Err(fail(
            "bib_width",
            format!(
                "胸当ての幅は {:.1} cm 以上にしてください（肩ひも 2 本とその間 3 cm が入る幅）",
                min_w / 10.0
            ),
        ));
    }
    let front = (m.waist + m.waist_ease) / 2.0;
    if bib_bottom(o) > front - BIB_SIDE_MIN {
        return Err(fail(
            "bib_width",
            format!(
                "胸当ての下の幅（{:.1} cm）が前のウエスト（{:.1} cm）に入りません。胸当ての幅を {:.1} cm 以下にしてください",
                bib_bottom(o) / 10.0,
                front / 10.0,
                ((front - BIB_SIDE_MIN - 2.0 * BIB_FLARE) / 5.0).floor() * 5.0 / 10.0
            ),
        ));
    }
    if o.bib_pocket >= 0.5 {
        let (w, d) = pocket_size(o);
        if w < POCKET_MIN.0 || d < POCKET_MIN.1 {
            return Err(fail(
                "bib_pocket",
                "胸当てが小さいのでポケットを付けられません（胸当ての幅 11 cm・高さ 11 cm 以上にしてください）",
            ));
        }
    }
    Ok(())
}

/// ウエストの開き（はくときに通る一周、mm）: 後ろゴムは前のベルト + 後ろスカートの上の辺、左脇あきは腰まわりより大きい。
pub fn opening(m: &GatherMeasurements) -> f64 {
    (m.waist + m.waist_ease) / 2.0 + skirt_measurements(m).tier_width(0)
}

/// 製図はできるが気を付ける値。
pub fn warnings_salopette(m: &GatherMeasurements, o: &SalopetteOptions) -> Vec<Fail> {
    let mut out = gather::warnings_gather(&skirt_measurements(m));
    if !has_back_bib(o) {
        let op = opening(m);
        if op < OPENING_RATIO * m.waist + OPENING_BASE {
            out.push(fail(
                "gather",
                format!(
                    "ウエストの開き（前のベルト + 後ろの上の辺 = {:.1} cm）が腰まわりの目安より短く、はきにくいかもしれません。ギャザー分量を大きくしてください",
                    op / 10.0
                ),
            ));
        }
    }
    out
}

/// 合わせ込みの値（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct SalopetteInfo {
    /// ウエストの開き（後ろゴムのとき。左脇あきは 0）。
    pub opening: f64,
    /// 前・後ろのベルトの長さ（左脇あきは 1 本なので、前 = ウエスト + ゆとり、後ろ = 0）。
    pub front_belt: f64,
    pub back_belt: f64,
    /// 後ろのゴムの長さ（左脇あきは 0）。
    pub elastic_length: f64,
    pub strap_length: f64,
    pub button_diameter: f64,
    pub hole_length: f64,
    pub bib_bottom: f64,
    pub back_bib_height: f64,
    /// 胸当てのポケットの幅と深さ（付けないときは 0）。
    pub pocket: (f64, f64),
    /// 左脇あきの長さ（後ろゴムは 0。R-19）。
    pub side_opening: f64,
}

fn pt(p: P) -> Pt {
    Pt {
        x: crate::expr::Expr::mm(p.0),
        y: crate::expr::Expr::mm(p.1),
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

fn label(at: P, en: &str, ja: &str, height: f64) -> Label {
    Label {
        at: pt(at),
        text_en: en.into(),
        text_ja: ja.into(),
        height,
    }
}

/// 長方形の帯（左下 (x0, y0)、長さ l、高さ h）。地の目は長さの向き。`bottom`・`top` は左端からの合印の位置。
fn band(
    name: &str,
    (en, ja): (&str, &str),
    (x0, y0): P,
    (l, h): (f64, f64),
    bottom: &[f64],
    top: &[f64],
) -> Piece {
    let rect = [(x0, y0), (x0 + l, y0), (x0 + l, y0 + h), (x0, y0 + h)];
    let inset = if l < 200.0 { 0.25 * l } else { 50.0 };
    let mut paths = vec![
        poly(Role::Stitch, &rect, true),
        poly(Role::AllowanceBase, &rect, true),
        poly(
            Role::Grain,
            &[(x0 + inset, y0 + 0.4 * h), (x0 + l - inset, y0 + 0.4 * h)],
            false,
        ),
    ];
    for &x in bottom {
        paths.push(poly(
            Role::Notch,
            &[(x0 + x, y0 + 0.1), (x0 + x, y0 + 5.1)],
            false,
        ));
    }
    for &x in top {
        paths.push(poly(
            Role::Notch,
            &[(x0 + x, y0 + h - 0.1), (x0 + x, y0 + h - 5.1)],
            false,
        ));
    }
    Piece {
        name: name.into(),
        paths,
        labels: vec![label((x0 + 0.5 * l, y0 + 0.72 * h), en, ja, 5.0)],
        outside: (x0 - 100.0, y0 - 100.0),
    }
}

/// 台形の当て（下の辺の中心 (cx, y0)、下の幅 wb、上の幅 wt、高さ h）。下の辺の中心に合印。
fn trapezoid(
    name: &str,
    (en, ja): (&str, &str),
    (cx, y0): P,
    (wb, wt, h): (f64, f64, f64),
) -> Piece {
    let shape = [
        (cx - wb / 2.0, y0),
        (cx + wb / 2.0, y0),
        (cx + wt / 2.0, y0 + h),
        (cx - wt / 2.0, y0 + h),
    ];
    Piece {
        name: name.into(),
        paths: vec![
            poly(Role::Stitch, &shape, true),
            poly(Role::AllowanceBase, &shape, true),
            poly(
                Role::Grain,
                &[(cx, y0 + 0.2 * h), (cx, y0 + 0.8 * h)],
                false,
            ),
            poly(Role::Notch, &[(cx, y0 + 0.1), (cx, y0 + 5.1)], false),
        ],
        labels: vec![label((cx, y0 + 0.07 * h), en, ja, 5.0)],
        outside: (cx - wb / 2.0 - 100.0, y0 - 100.0),
    }
}

/// サロペットスカートの型紙: 前スカート・後ろスカート・ベルト（後ろゴムは前と後ろの 2 種、左脇あきは 1 種）・
/// 胸当て・（ポケット）・（後ろ当て・脇あきの見返し・脇あきの持ち出し）・肩ひも の順。
pub fn salopette_pieces(
    m: &GatherMeasurements,
    o: &SalopetteOptions,
) -> Result<(Vec<Piece>, SalopetteInfo), Fail> {
    validate_salopette(m, o)?;
    let sm = skirt_measurements(m);
    let mut skirt = gather::gather_skirt(&sm)?;
    let seam = m.seam_allowance;
    let extra = m.hem_allowance - seam;
    let w = sm.tier_width(0);
    let waist = m.waist + m.waist_ease;
    let belt_h = 2.0 * m.belt_width;
    let y_belt = -(belt_h + extra + 100.0);
    let step = 2.0 * seam + GAP;
    let (bib_b, bib_t, bib_h) = (bib_bottom(o), o.bib_width, o.bib_height);
    let off = strap_offset(o);
    let bb_h = back_bib_height(o);
    let dia = button_diameter(o.strap_width);
    let hole = dia + HOLE_EXTRA;
    let ls = strap_length(o);

    // ギャザースカートの二つ折りのベルトは使わない（胸当てを上の辺に挟めない）
    skirt.truncate(2);
    let mut out = skirt;
    let mut info = SalopetteInfo {
        opening: 0.0,
        front_belt: waist,
        back_belt: 0.0,
        elastic_length: 0.0,
        strap_length: ls,
        button_diameter: dia,
        hole_length: hole,
        bib_bottom: bib_b,
        back_bib_height: bb_h,
        pocket: (0.0, 0.0),
        side_opening: side_opening(m, o),
    };
    if has_back_bib(o) {
        // 左脇あき（R-10）: 一周のベルトを表・裏の 2 枚（左端が左脇の前、W/4 が前中心、W/2 が右脇、3W/4 が後ろ中心、
        // 右端に持ち出し 3 cm。ギャザースカートのベルトと同じ並び）。下の辺に W/8 ごとの合印、
        // 上の辺に、胸当て・後ろ当ての両端と中心の印
        let eighths: Vec<f64> = (1..=8).map(|k| k as f64 * waist / 8.0).collect();
        let tops: Vec<f64> = [0.25 * waist, 0.75 * waist]
            .iter()
            .flat_map(|c| [c - bib_b / 2.0, *c, c + bib_b / 2.0])
            .collect();
        out.push(band(
            "SalopetteBelt",
            (
                "WAISTBAND (LEFT SIDE OPENING)",
                "ウエストベルト（表・裏の 2 枚、左脇あき）",
            ),
            (0.0, y_belt),
            (waist + BELT_OVERLAP, m.belt_width),
            &eighths,
            &tops,
        ));
        // あき止まりの印（R-18・R-19）: 左脇は、前スカートの図の右の端・後ろスカートの図の左の端
        // （右脇だけの脇ポケットの印は反対の端に付く）
        let op = info.side_opening;
        for (p, right) in out.iter_mut().take(2).zip([true, false]) {
            let x0 = if right { w } else { w + 100.0 };
            let d = if right { -1.0 } else { 1.0 };
            let y = m.length - op;
            p.paths.push(poly(
                Role::Notch,
                &[(x0 + 0.1 * d, y), (x0 + 5.1 * d, y)],
                false,
            ));
            p.labels.push(label(
                (x0 + 45.0 * d, y - 2.0),
                "OPENING END",
                "あき止まり",
                4.0,
            ));
        }
    } else {
        // 後ろゴム（R-03）: 前は平らなベルト（前スカートのギャザーを寄せて付ける）、後ろは後ろスカートの上の辺と同じ長さのゴム通し
        let (lf, lb) = (waist / 2.0, w);
        let quarters = |l: f64| [0.25 * l, 0.5 * l, 0.75 * l];
        out.push(band(
            "SalopetteFrontBelt",
            ("FRONT WAISTBAND", "前ウエストベルト（表・裏の 2 枚）"),
            (0.0, y_belt),
            (lf, m.belt_width),
            &quarters(lf),
            &[lf / 2.0 - bib_b / 2.0, lf / 2.0, lf / 2.0 + bib_b / 2.0],
        ));
        // 肩ひもの付け位置: ゴムで縮む前の長さに直す（仕上がりの位置 × 後ろのベルト ÷ 後ろのウエスト）
        let k = lb / (waist / 2.0);
        let xb = lf + step;
        let mut back = band(
            "SalopetteBackBelt",
            (
                "BACK WAISTBAND (ELASTIC CASING)",
                "後ろウエストベルト（ゴム通し）",
            ),
            (xb, y_belt),
            (lb, belt_h),
            &quarters(lb),
            &[lb / 2.0 - off * k, lb / 2.0, lb / 2.0 + off * k],
        );
        // 名前は左寄り、ゴムの長さは右寄り（どちらも上の半分。その下に地の目線）
        back.labels[0].at = pt((xb + 0.28 * lb, y_belt + 0.72 * belt_h));
        let el = (ELASTIC_RATIO * m.waist / 2.0).round();
        back.labels.push(label(
            (xb + 0.78 * lb, y_belt + 0.72 * belt_h),
            &format!("ELASTIC {el:.0} MM"),
            &format!("ゴム {:.1} cm（両端の縫い止め 1 cm ずつ別）", el / 10.0),
            5.0,
        ));
        out.push(back);
        info.opening = opening(m);
        info.front_belt = lf;
        info.back_belt = lb;
        info.elastic_length = el;
    }

    // 胸当て（R-05）: スカートの右に置く。上の両角にボタン穴（縦）の印（R-08）
    let x_bib = 2.0 * w + 100.0 + step + 100.0;
    let cx = x_bib + bib_b / 2.0;
    let mut bib = trapezoid(
        "Bib",
        ("BIB", "胸当て（表・裏の 2 枚）"),
        (cx, 0.0),
        (bib_b, bib_t, bib_h),
    );
    for s in [-1.0, 1.0] {
        let x = cx + s * off;
        bib.paths.push(poly(
            Role::Notch,
            &[(x, bib_h - HOLE_TOP), (x, bib_h - HOLE_TOP - hole)],
            false,
        ));
    }
    bib.labels.push(label(
        (cx, bib_h - HOLE_TOP - hole - 8.0),
        "BUTTONHOLE",
        &format!("ボタン穴 {:.1} cm（表の 1 枚に芯を貼る）", hole / 10.0),
        4.0,
    ));
    let mut pocket_piece = None;
    if o.bib_pocket >= 0.5 {
        let (pw, pd) = pocket_size(o);
        let yb = round5(POCKET_BOTTOM_RATIO * bib_h);
        bib.paths
            .extend(pocket::placement_marks(cx - pw / 2.0, yb + pd, pw, pd));
        let mut p = pocket::pocket_piece(pw, pd, seam, x_bib + bib_b + step, 0.0);
        p.name = "BibPocket".into();
        p.labels[0].text_en = "BIB POCKET".into();
        p.labels[0].text_ja = "胸当てのポケット".into();
        pocket_piece = Some(p);
        info.pocket = (pw, pd);
    }
    out.push(bib);
    out.extend(pocket_piece);
    if has_back_bib(o) {
        out.push(trapezoid(
            "BackBib",
            ("BACK BIB", "後ろ当て（表・裏の 2 枚）"),
            (cx, bib_h + step),
            (bib_b, bib_t, bb_h),
        ));
        // 左脇あきの見返し（前の端）と持ち出し（後ろの端、二つ折り）（R-18）: 後ろ当ての上に並べる。
        // 上の辺がウエスト、あき止まりの印から下へ 2 cm。地の目は縦（スカートの丈の向き）
        let op = info.side_opening;
        let (lp, y0) = (op + SIDE_OPENING_BELOW, bib_h + step + bb_h + step);
        let upright = |name: &str, names: (&str, &str), x0: f64, wd: f64, fold: bool| {
            let rect = [(x0, y0), (x0 + wd, y0), (x0 + wd, y0 + lp), (x0, y0 + lp)];
            let mut paths = vec![
                poly(Role::Stitch, &rect, true),
                poly(Role::AllowanceBase, &rect, true),
                poly(
                    Role::Grain,
                    &[
                        (x0 + 0.3 * wd, y0 + 0.2 * lp),
                        (x0 + 0.3 * wd, y0 + 0.8 * lp),
                    ],
                    false,
                ),
            ];
            // あき止まりの印（両方の長い辺）と、持ち出しの折り山の印（上下の端のまん中）
            let ye = y0 + SIDE_OPENING_BELOW;
            for (x, d) in [(x0, 1.0), (x0 + wd, -1.0)] {
                paths.push(poly(
                    Role::Notch,
                    &[(x + 0.1 * d, ye), (x + 5.1 * d, ye)],
                    false,
                ));
            }
            if fold {
                for (y, d) in [(y0, 1.0), (y0 + lp, -1.0)] {
                    paths.push(poly(
                        Role::Notch,
                        &[(x0 + wd / 2.0, y + 0.1 * d), (x0 + wd / 2.0, y + 5.1 * d)],
                        false,
                    ));
                }
            }
            // 幅が狭いので、名前はパーツの上に書く（その下に、付ける側。持ち出しは二つ折り）
            let labels = vec![
                label(
                    (x0 + wd / 2.0, y0 + lp + seam + 30.0),
                    names.0,
                    names.1,
                    4.0,
                ),
                label(
                    (x0 + wd / 2.0, y0 + lp + seam + 12.0),
                    if fold { "BACK, DOUBLED" } else { "FRONT" },
                    if fold {
                        "後ろ・二つ折り"
                    } else {
                        "前に付ける"
                    },
                    4.0,
                ),
            ];
            Piece {
                name: name.into(),
                paths,
                labels,
                outside: (x0 - 100.0, y0 - 100.0),
            }
        };
        out.push(upright(
            "SideOpeningFacing",
            ("SIDE OPENING FACING", "脇あきの見返し"),
            x_bib,
            SIDE_OPENING_WIDTH,
            false,
        ));
        out.push(upright(
            "SideOpeningUnderlap",
            ("SIDE OPENING UNDERLAP", "脇あきの持ち出し"),
            x_bib + SIDE_OPENING_WIDTH + step + 40.0,
            2.0 * SIDE_OPENING_WIDTH,
            true,
        ));
    }

    // 肩ひも（R-06〜R-08）: 二つ折りの帯。左の端が後ろの付け側、右の端が先。ボタンの印は下の半分（表になる側）のまん中に 2 個
    let sw = o.strap_width;
    let y_strap = y_belt - step - 2.0 * sw;
    let mut strap = band(
        "Strap",
        ("STRAP", "肩ひも（2 本、二つ折り）"),
        (0.0, y_strap),
        (ls, 2.0 * sw),
        &[],
        &[],
    );
    // 折り山の印（両端）
    for (x, d) in [(0.0, 5.0), (ls, -5.0)] {
        strap.paths.push(poly(
            Role::Notch,
            &[(x, y_strap + sw), (x + d, y_strap + sw)],
            false,
        ));
    }
    let r = 4.0;
    let by = y_strap + sw / 2.0;
    for x in [ls - STRAP_TIP, ls - STRAP_TIP - STRAP_STEP] {
        strap
            .paths
            .push(poly(Role::Notch, &[(x - r, by), (x + r, by)], false));
        strap
            .paths
            .push(poly(Role::Notch, &[(x, by - r), (x, by + r)], false));
    }
    strap.labels[0].at = pt((0.3 * ls, y_strap + 1.5 * sw));
    strap.labels.push(label(
        (0.75 * ls, y_strap + 1.5 * sw),
        "BUTTON",
        &format!("ボタン 2 個（直径 {:.1} cm、間隔 3 cm）", dia / 10.0),
        4.0,
    ));
    out.push(strap);
    Ok((out, info))
}

#[cfg(test)]
#[path = "salopette_tests.rs"]
mod tests;
