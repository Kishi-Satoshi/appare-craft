//! マーキング（一枚裁ちの自動配置）と用尺。
//!
//! 計画 `docs/superpowers/plans/2026-12-15-marking.md` のとおり。生地の長さ方向が x、幅方向が y。各パーツの
//! 裁ち線を地の目線が x に向くように 90° 単位で回し、5 mm のマスの行ごとの区間でラスタ化して、面積の大きい順に
//! 左下詰め（x 最小、次に y 最小）で置く。ラスタ化は外側に切り上げるので、置いた輪郭どうしは重ならない。

use serde_json::Value;
use std::fmt::Write as _;

use crate::dxf::{Ent, Layer, assign_layers, curve_ends, read_entities, write_dxf};
use crate::pdf::{dxf_entities, label, stroke, write_pdf_sized};

type P = (f64, f64);

/// 置き場所の候補: (比べる鍵（右端, 左端, 行, 180°）, x のずらし, 輪郭, 行ごとの区間)。
type Candidate = ((i32, i32, usize, bool), i32, Vec<P>, Vec<(i32, i32)>);

/// ラスタ化のマス（mm）。
pub const CELL: f64 = 5.0;
/// 片側の耳（使わない縁、mm）。
pub const SELVEDGE: f64 = 10.0;

/// 並べる 1 種類のパーツ。`outline` は裁ち線の閉じた輪郭（最初の点を繰り返さない）、`grain` は地の目線の両端。
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerPiece {
    pub name: String,
    pub outline: Vec<P>,
    pub grain: (P, P),
    pub count: u32,
    /// 2 枚目以降を 1 枚おきに左右反転（裏返し）するか。
    pub mirror_second: bool,
    /// 二つ折りの生地の折り山（y = 0）に付けて置く輪のパーツの、輪の線の x（パーツの座標、地の目線と平行）。
    /// `outline` は半身の形（輪の線で縫い代 0）。回さない（仮の決め M-05）。
    pub fold: Option<f64>,
}

/// 置いた 1 枚。`outline` は生地の座標（耳を除いた使える範囲の左下が原点）。
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub name: String,
    pub outline: Vec<P>,
    pub mirrored: bool,
    /// 180° 回したか。
    pub rotated: bool,
    /// 柄合わせのとき、柄の基準点の生地の上の位置（使える幅の端が y = 0）。
    pub anchor: Option<P>,
    /// 折り山（y = 0）に付けて置いた輪のパーツか。
    pub fold: bool,
}

/// 並べた結果。`length` は x の最大（mm）、`efficiency` は パーツの面積 / (使える幅 × 長さ)。
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub length: f64,
    pub efficiency: f64,
    pub placed: Vec<Placed>,
}

/// スケッチ名ごとの枚数と、2 枚目を反転するか。半身のパーツと袖は左右 2 枚、衿は表と裏の 2 枚、ベルトは 1 枚。
pub fn cut_counts(sketch: &str) -> (u32, bool) {
    match sketch {
        "FrontFacingRight" | "FrontPlacket" | "KangarooPocket" => (1, false),
        "BowTie" | "ArmholeRib" => (2, false),
        "FrontSkirt" | "BackSkirt" | "FrontBodice" | "BackBodice" | "FrontPants" | "BackPants"
        | "Sleeve" | "FrontFacing" | "BackFacing" | "FrontArmFacing" | "BackArmFacing"
        | "FrontAllFacing" | "BackAllFacing" | "FrontFacingLong" | "FrontYoke" | "BackYoke"
        | "SidePocketFacing" | "DressBackSkirt" | "DressBackLining" | "FrontKneeLining"
        | "FrontLining" | "BackLining" | "FrontBodiceLining" | "BackBodiceLining"
        | "FrontJacketLining" | "BackJacketLining" | "SleeveLining" | "SeamPocketBagOne"
        | "PeplumFront" | "PeplumBack" | "TeeSleeve" | "Hood" | "PlacketOver" | "UpperSleeve"
        | "UnderSleeve" | "UpperSleeveLining" | "UnderSleeveLining" | "ChestWeltBag" => (2, true),
        // パーカー（H-08・H-10）: 前あきの前身頃とポケットの半分は左右 2 枚、袖口のリブは同じ向きに 2 枚
        // （フードのまち HoodGusset は 1 枚）。裾のリブは脇ではぐ（H-20）: かぶりは前・後ろ同じ形の HemRib を 2 枚、
        // 前あきは後ろ HemRibBack 1 枚・前 HemRibFront 2 枚（カーディガンと同じ名前）
        "FrontHoodie" | "KangarooHalf" => (2, true),
        "CuffRib" | "HemRib" => (2, false),
        // カーディガン（D-14）: 前身頃は左右 2 枚、前立ての帯・V ネックの衿ぐりの帯（D-19）・ポケットは同じ形を 2 枚、
        // 裾のリブは脇ではぐ後ろ HemRibBack 1 枚・前 HemRibFront 2 枚（衿ぐりのリブ CardiganNeckRib は 1 枚）
        "FrontCardigan" => (2, true),
        // 巻きスカート（A-10）: 前スカートは左右 2 枚（上前と下前）。後ろスカート WrapBack・ひも WrapTieLong・WrapTieShort は 1 枚
        "WrapFront" => (2, true),
        // 前あきのワンピース（B-37・B-39）: 前スカートの半分とスカートの見返しは左右 2 枚
        "DressFrontSkirtHalf" | "DressSkirtFacing" => (2, true),
        // キャミソール（U-14）: 肩ひもは同じ形を 2 本（前身頃 CamiFront・後ろ身頃 CamiBack・見返し CamiFrontFacing・
        // CamiBackFacing は左右つないだ形を 1 枚ずつ）
        "CamiStrap" => (2, false),
        // エプロン（E-13）: 交差する肩ひも・腰ひもは同じ形を 2 本（本体 ApronBody・ポケット ApronPocket・
        // 首ひも ApronNeckStrap・ベルト ApronBelt は 1 枚ずつ）
        "ApronStrap" | "ApronTie" => (2, false),
        // スモック（X-14）: 袖は左右同じ形を 2 枚、ポケットは前の左右に 2 枚（前身頃 SmockFront・後ろ身頃 SmockBack は
        // 左右つないだ形を 1 枚ずつ）
        "SmockSleeve" | "SmockPocket" => (2, false),
        // レギンス（Y-02）: 脚のパーツは左右対称に 2 枚
        "LeggingsLeg" => (2, true),
        // かぼちゃパンツ（BL-02）: 脚のパーツは左右対称に 2 枚
        "BloomersLeg" => (2, true),
        // スタイ（ST-02）: 左右が同じ形のパーツを、表 1 + 裏 1
        "Stai" => (2, false),
        // 帽子（Z-02）: 表と裏を同じ型紙で裁つ。トップは 表 1 + 裏 1、サイド・ブリムは前後の 2 枚ずつで 表 2 + 裏 2
        "HatTop" => (2, false),
        "HatSide" | "HatBrim" => (4, false),
        // チューリップハット（TH-02）: 同じ形のパネルを、表 6 + 裏 6
        "TulipPanel" => (12, false),
        // ベビーの帽子（BH-02）: チューリップハットと同じく、同じ形のパネルを、表 6 + 裏 6
        "BabyHatPanel" => (12, false),
        // ベビーベスト（BV-02）: 表と裏を同じ型紙で裁つ。後ろ身頃は左右つないだ形を 表 1 + 裏 1、
        // 前身頃は左右 2 枚ずつで 表 2 + 裏 2
        "BabyVestBack" => (2, false),
        "BabyVestFront" => (4, true),
        "CardiganBand" | "CardiganNeckBand" | "CardiganPocket" | "HemRibFront" => (2, false),
        // サロペットスカート（R-05・R-06・R-10）: 胸当て・後ろ当ては表と裏の 2 枚、肩ひもは同じ形を 2 本
        // 平らなベルト（前 SalopetteFrontBelt・左脇あきの一周 SalopetteBelt）も表と裏の 2 枚
        // （後ろのゴム通しのベルト SalopetteBackBelt と胸当てのポケット BibPocket は 1 枚。
        // 左脇あきの見返し SideOpeningFacing・持ち出し SideOpeningUnderlap も 1 枚ずつ、R-18）
        "Bib" | "BackBib" | "Strap" | "SalopetteFrontBelt" | "SalopetteBelt" => (2, false),
        // ジョガーパンツ（G-05）: 裾のリブは同じ向きに 2 枚（ウエストベルトは前 JoggerWaistFront・後ろ JoggerWaistBack が 1 枚ずつ、G-14）
        "AnkleRib" => (2, false),
        // ベストの腰の箱ポケット（W-09）: 口布は左右 2 枚、袋布は左右 × 2 枚
        "VestWelt" => (2, true),
        "VestWeltBag" => (4, true),
        // テーラードカラーの裏衿は後ろ中心ではぐ半身を左右 2 枚（J-39）。表衿（TailoredCollar）は輪で 1 枚（fold_counts）
        "TailoredUnderCollar" => (2, true),
        "PocketBag" | "SeamPocketBag" | "ShirtYoke" => (4, true),
        // 腰のポケットのフラップ（J-63）も左右 × 表・裏の 4 枚
        "PocketFlap" | "HipFlap" => (4, false),
        "Collar" | "Pocket" | "BackPocket" | "FlatCollar" | "CollarStand" | "ShirtCollar"
        | "OpenCollar" | "TailoredCollar" | "Cuff" | "Tie" | "ChestFlap" | "Sash"
        | "PlacketUnder" => (2, false),
        _ => (1, false),
    }
}

/// 輪で裁つときの枚数: 半身の枚数の半分、同じ向き（後ろ身頃 1 枚、ヨーク 2 枚）。
pub fn fold_counts(sketch: &str) -> (u32, bool) {
    let (n, _) = cut_counts(sketch);
    ((n / 2).max(1), false)
}

/// 輪のパーツの裁ち線（輪の辺は縫い代 0 で x = `fx` の上）を、輪で裏返して全身の外形にする。
/// 輪の辺の上の点は両端だけ残し、裏返した側をつなぐ。輪の辺が x = fx の上にないときはエラー。
pub fn unfold(cut: &[P], fx: f64) -> Result<Vec<P>, String> {
    const BAD: &str = "輪の辺が縦の直線ではありません（後ろ中心の点の編集を取り消してください）";
    let n = cut.len();
    if n < 3 || cut.iter().any(|q| q.0 < fx - 1e-3) {
        return Err(BAD.into());
    }
    let on: Vec<bool> = cut.iter().map(|q| (q.0 - fx).abs() < 1e-3).collect();
    if on.iter().filter(|&&b| b).count() < 2 {
        return Err(BAD.into());
    }
    // 輪の上の連続した区間の最初（直前が輪の外）から回す
    let Some(start) = (0..n).find(|&i| on[i] && !on[(i + n - 1) % n]) else {
        return Err(BAD.into());
    };
    let rot: Vec<P> = (0..n).map(|k| cut[(start + k) % n]).collect();
    let ron: Vec<bool> = (0..n).map(|k| on[(start + k) % n]).collect();
    let mut end = 0;
    while end + 1 < n && ron[end + 1] {
        end += 1;
    }
    if end + 1 >= n || ron[end + 1..].iter().any(|&b| b) {
        return Err(BAD.into());
    }
    // rot[0] → … → rot[end] が輪の上、rot[end+1..] が片側。輪の両端を fx にそろえる
    let (a, z) = ((fx, rot[0].1), (fx, rot[end].1));
    let side: Vec<P> = rot[end + 1..].to_vec();
    let mut out = vec![z];
    out.extend(side.iter().copied());
    out.push(a);
    out.extend(side.iter().rev().map(|&(x, y)| (2.0 * fx - x, y)));
    out.dedup_by(|p, q| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9);
    Ok(out)
}

/// 二つ折りで、輪の印がなくても、型紙を中心で半分に折って折り山に付けて裁てるパーツか（仮の決め R-17・M-08）:
/// 1 枚だけ裁つパーツ（ギャザースカート・サロペットスカートの長方形のスカート、T シャツの身頃、ベルトなど）。
/// 2 枚以上のパーツは 2 層で対になるので、今までどおり。左右対称か・地の目が縦かは `fold_half` で見る。
pub fn folds_when_wide(sketch: &str) -> bool {
    cut_counts(sketch).0 == 1
}

/// 裁ち線が、地の目線と平行な中心の線で左右対称なら、その右半分（中心の線の上に輪の辺）と中心の x を返す
/// （仮の決め R-17・M-08。二つ折りの生地で、型紙を半分に折って中心を折り山に合わせる裁ち方）。
/// 地の目線が縦（y の向き）でない・左右対称でない（点を編集した）ときは None。
pub fn fold_half(outline: &[P], grain: (P, P)) -> Option<(Vec<P>, f64)> {
    const TOL: f64 = 0.01;
    let (gx, gy) = (grain.1.0 - grain.0.0, grain.1.1 - grain.0.1);
    if outline.len() < 3 || gy.abs() < 1.0 || (gx / gy).abs() > (1.0f64).to_radians().tan() {
        return None;
    }
    let lo = outline.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
    let hi = outline
        .iter()
        .map(|q| q.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let cx = (lo + hi) / 2.0;
    let symmetric = outline.iter().all(|&(x, y)| {
        outline
            .iter()
            .any(|q| (q.0 - (2.0 * cx - x)).abs() < TOL && (q.1 - y).abs() < TOL)
    });
    if !symmetric {
        return None;
    }
    // x >= cx の側で切る（Sutherland–Hodgman）
    let n = outline.len();
    let mut half: Vec<P> = Vec::new();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let (ia, ib) = (a.0 >= cx - 1e-9, b.0 >= cx - 1e-9);
        if ia {
            half.push((a.0.max(cx), a.1));
        }
        if ia != ib && (a.0 - cx).abs() > 1e-9 && (b.0 - cx).abs() > 1e-9 {
            let t = (cx - a.0) / (b.0 - a.0);
            half.push((cx, a.1 + t * (b.1 - a.1)));
        }
    }
    half.dedup_by(|p, q| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9);
    (half.len() >= 3).then_some((half, cx))
}

/// 接着芯を貼るパーツと芯の枚数（2 枚目を反転するか）。芯を貼らないパーツは None（仮の決め）。
/// 見返しは表と同じ枚数、衿は表衿だけ、カフスは二つ折りの 1 枚に全体、フラップは表側だけ。
pub fn fusible_counts(sketch: &str) -> Option<(u32, bool)> {
    match sketch {
        "FrontFacing" | "BackFacing" | "FrontArmFacing" | "BackArmFacing" | "FrontAllFacing"
        | "BackAllFacing" | "FrontFacingLong" => Some(cut_counts(sketch)),
        "FrontFacingRight" | "FrontPlacket" => Some((1, false)),
        // 前あきのワンピースのスカートの見返し（B-39）: 身頃の前見返しと同じく全体に貼る
        "DressSkirtFacing" => Some(cut_counts(sketch)),
        "Waistband" | "Collar" | "FlatCollar" | "ShirtCollar" | "CollarStand" | "OpenCollar"
        | "FlyFacing" | "FlyShield" => Some((1, false)),
        // サロペットスカートの平らなベルト（R-03・R-10）は表の 1 枚に貼る。後ろのゴム通しのベルトには貼らない
        "SalopetteFrontBelt" | "SalopetteBelt" => Some((1, false)),
        // 左脇あきの見返しと持ち出し（R-18）: 1 枚ずつ、全体に貼る（パンツの前あきの見返し・持ち出しと同じ）
        "SideOpeningFacing" | "SideOpeningUnderlap" => Some((1, false)),
        "Cuff" | "PocketFlap" | "HipFlap" => Some((2, false)),
        "PlacketOver" => Some((2, true)),
        // フレンチスリーブのトップスの衿ぐりの見返し（F-10）: 1 枚ずつ、全体に貼る
        "FrenchFrontFacing" | "FrenchBackFacing" => Some((1, false)),
        // 胸の箱ポケットの口布は 1 枚の全体に貼る（仮の決め J-53）
        "ChestFlap" | "ChestWelt" => Some((1, false)),
        // ベストの腰の箱ポケットの口布（W-09）は左右 2 枚の全体に貼る
        "VestWelt" => Some((2, true)),
        // 帽子のブリム（Z-14）: 表のブリムの 2 枚に、全体に貼る
        "HatBrim" => Some((2, false)),
        // テーラードカラーの衿は表衿・裏衿の両方に貼る（仮の決め J-36）。表衿は輪の半身なので、芯は半身を左右 2 枚（J-41）
        "TailoredCollar" | "TailoredUnderCollar" => Some((2, true)),
        _ => None,
    }
}

/// 用尺（m）: 10 cm 単位で切り上げ。0.5 mm の許容差を引いてから切り上げる。
pub fn meters(length: f64) -> f64 {
    (((length - 0.5).max(0.0)) / 100.0).ceil() / 10.0
}

/// 生地幅から耳を除いた使える幅。
pub fn usable_width(fabric_width: f64) -> f64 {
    fabric_width - 2.0 * SELVEDGE
}

/// スケッチの既定の DXF と `sketch.inspect` から、裁ち線（1 本の閉じた輪郭）と地の目線（いちばん長い線）を取る。
pub fn cut_outline(dxf: &str, inspect: &Value) -> Result<(Vec<P>, (P, P)), String> {
    let ents = read_entities(dxf)?;
    let layers = assign_layers(&ents, &curve_ends(inspect));
    let of = |want: Layer| -> Vec<(Ent, Layer)> {
        ents.iter()
            .zip(&layers)
            .filter(|(_, l)| **l == want)
            .map(|(e, l)| (e.clone(), *l))
            .collect()
    };
    let paths = dxf_entities(&write_dxf(&of(Layer::Cut), &[])?)?;
    let outline = match &paths[..] {
        [p] if p.closed && p.pts.len() >= 3 => p.pts.clone(),
        _ => {
            return Err(format!(
                "裁ち線が 1 本の閉じた線になっていません（{} 本）",
                paths.len()
            ));
        }
    };
    let grain = dxf_entities(&write_dxf(&of(Layer::Grain), &[])?)?
        .into_iter()
        .filter_map(|p| Some((*p.pts.first()?, *p.pts.last()?)))
        .max_by(|a, b| dist(*a).total_cmp(&dist(*b)))
        .ok_or("地の目線がありません")?;
    Ok((outline, grain))
}

fn dist((a, b): (P, P)) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// 多角形の面積（符号なし）。
pub fn area(pts: &[P]) -> f64 {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// 地の目線が x に向くように 90° 単位で回した輪郭。地の目線が軸から 1° より傾いていれば Err。
fn align_grain(p: &MarkerPiece) -> Result<Vec<P>, String> {
    let (a, b) = p.grain;
    let (gx, gy) = (b.0 - a.0, b.1 - a.1);
    if gx.hypot(gy) < 1.0 {
        return Err(format!("{}: 地の目線がありません", p.name));
    }
    if let Some(t) = bias_turn(p.grain) {
        return Ok(p.outline.iter().map(|&q| t(q)).collect());
    }
    let ang = gy.atan2(gx).to_degrees().rem_euclid(90.0);
    if ang.min(90.0 - ang) > 1.0 {
        return Err(format!(
            "{}: 地の目線が縦・横・バイアス（45°）のどれにもなっていません",
            p.name
        ));
    }
    Ok(if gx.abs() >= gy.abs() {
        p.outline.clone()
    } else {
        p.outline.iter().map(|&(x, y)| (y, -x)).collect()
    })
}

/// バイアスのパーツ（地の目線が縦横から 45°、1° 以内。裏衿、仮の決め J-39）なら、地の目線が x に向くように回す変換。
pub fn bias_turn(grain: (P, P)) -> Option<impl Fn(P) -> P> {
    let (gx, gy) = (grain.1.0 - grain.0.0, grain.1.1 - grain.0.1);
    let len = gx.hypot(gy);
    let ang = gy.atan2(gx).to_degrees().rem_euclid(90.0);
    if len < 1.0 || (ang - 45.0).abs() > 1.0 {
        return None;
    }
    let (c, s) = (gx / len, gy / len);
    Some(move |(x, y): P| (x * c + y * s, -x * s + y * c))
}

/// 左下を原点に寄せる。
fn to_origin(pts: Vec<P>) -> Vec<P> {
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    pts.into_iter().map(|(x, y)| (x - x0, y - y0)).collect()
}

/// 行ごとのマスの区間 [lo, hi)。輪郭の各辺を行の帯で切り、かかる x の範囲を外側のマスへ切り上げる。
fn raster(pts: &[P]) -> Vec<(i32, i32)> {
    let h = pts.iter().map(|p| p.1).fold(0.0, f64::max);
    let rows = ((h / CELL).ceil() as usize).max(1);
    let mut span = vec![(f64::INFINITY, f64::NEG_INFINITY); rows];
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (ylo, yhi) = (a.1.min(b.1), a.1.max(b.1));
        let r0 = ((ylo / CELL).floor() as usize).min(rows - 1);
        let r1 = ((yhi / CELL).floor() as usize).min(rows - 1);
        for (r, s) in span.iter_mut().enumerate().take(r1 + 1).skip(r0) {
            let (y0, y1) = (r as f64 * CELL, (r + 1) as f64 * CELL);
            let (c0, c1) = (ylo.max(y0), yhi.min(y1));
            let xs = if (b.1 - a.1).abs() < 1e-12 {
                [a.0, b.0]
            } else {
                let x_at = |y: f64| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                [x_at(c0), x_at(c1)]
            };
            for x in xs {
                s.0 = s.0.min(x);
                s.1 = s.1.max(x);
            }
        }
    }
    span.into_iter()
        .map(|(lo, hi)| {
            if lo > hi {
                (0, 0)
            } else {
                // 浮動小数の誤差（1e-9 マス）で余分な 1 マスを取らない
                (
                    (lo / CELL + 1e-9).floor() as i32,
                    (hi / CELL - 1e-9).ceil() as i32,
                )
            }
        })
        .collect()
}

/// 生地の行ごとの使用済みの区間。
struct Fabric {
    rows: Vec<Vec<(i32, i32)>>,
}

impl Fabric {
    /// 行 `oy` から置くとき、全行で重ならない最小の x のずらし。
    fn min_x(&self, shape: &[(i32, i32)], oy: usize) -> i32 {
        self.min_x_from(shape, oy, 0)
    }

    /// `min_x` と同じで、x を `start` から探す。
    fn min_x_from(&self, shape: &[(i32, i32)], oy: usize, start: i32) -> i32 {
        let mut x = start;
        loop {
            let mut moved = false;
            for (r, &(lo, hi)) in shape.iter().enumerate() {
                if lo >= hi {
                    continue;
                }
                for &(a, b) in &self.rows[oy + r] {
                    if a < hi + x && lo + x < b {
                        x = b - lo;
                        moved = true;
                    }
                }
            }
            if !moved {
                return x;
            }
        }
    }

    fn put(&mut self, shape: &[(i32, i32)], ox: i32, oy: usize) {
        for (r, &(lo, hi)) in shape.iter().enumerate() {
            if lo < hi {
                let row = &mut self.rows[oy + r];
                row.push((lo + ox, hi + ox));
                row.sort_unstable();
            }
        }
    }
}

/// パーツを使える幅 `usable_width` の生地に並べる。`one_way` なら 180° に回さない。
///
/// 置く順を 3 通り（面積、幅方向の大きさ、長さ方向の大きさの大きい順）試し、いちばん短いものを返す。
pub fn layout(pieces: &[MarkerPiece], usable_width: f64, one_way: bool) -> Result<Layout, String> {
    layout_matched(pieces, &[], usable_width, one_way, (0.0, 0.0))
}

/// 柄合わせつきの `layout`。`anchors[i]` はパーツ i の柄の基準点（パーツの座標）、`repeat` は柄の繰り返し
/// （長さ方向, 幅方向、mm、0 でなし）。基準点の生地の上の位置が、それぞれの繰り返しの倍数に来るように置く。
pub fn layout_matched(
    pieces: &[MarkerPiece],
    anchors: &[P],
    usable_width: f64,
    one_way: bool,
    repeat: (f64, f64),
) -> Result<Layout, String> {
    let mut best: Option<Layout> = None;
    for order in 0..3 {
        let l = layout_in_order(pieces, anchors, usable_width, one_way, order, repeat)?;
        if best.as_ref().is_none_or(|b| l.length < b.length - 1e-9) {
            best = Some(l);
        }
    }
    best.ok_or_else(|| "並べられませんでした".to_string())
}

/// 横（長さ方向）と縦（幅方向）の大きさ。
fn extent(pts: &[P]) -> (f64, f64) {
    let span = |f: fn(&P) -> f64| {
        let (lo, hi) = pts
            .iter()
            .map(f)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                (a.min(v), b.max(v))
            });
        hi - lo
    };
    (span(|p| p.0), span(|p| p.1))
}

/// 柄合わせの置き場所: ((右端, 左端のマス, 行, 回したか), 長さ方向のずらし, 幅方向のずらし, 輪郭, マス)。
type Matched = ((i32, i32, usize, bool), f64, f64, Vec<P>, Vec<(i32, i32)>);

/// 柄合わせで、原点に寄せた輪郭 `pts`（基準点 `an`）を置ける最も左の場所を探す。
#[allow(clippy::too_many_arguments)]
fn place_matched(
    fabric: &Fabric,
    pts: &[P],
    an: P,
    nrows: usize,
    usable: f64,
    repeat: (f64, f64),
    rotated: bool,
    on_fold: bool,
) -> Option<Matched> {
    let (ra, rc) = repeat;
    let h = pts.iter().map(|p| p.1).fold(0.0, f64::max);
    // 幅方向のずらしの候補（輪のパーツは折り山の 0 だけ。幅方向の柄は輪の線から左右対称に出る）
    let dys: Vec<f64> = if on_fold {
        vec![0.0]
    } else if rc > 0.0 {
        // 基準点がパーツの外（下）にあるときは k が負でもずらしは 0 以上になる
        let k0 = (an.1 / rc - 1e-9).ceil() as i64;
        (k0..)
            .map(|k| k as f64 * rc - an.1)
            .take_while(|dy| dy + h <= usable + 1e-9)
            .collect()
    } else {
        (0..nrows).map(|r| r as f64 * CELL).collect()
    };
    let mut best: Option<Matched> = None;
    for dy in dys {
        let row = (dy / CELL + 1e-9).floor() as usize;
        let fy = dy - row as f64 * CELL;
        let mut start = 0i32;
        loop {
            let dx = if ra > 0.0 {
                let x0 = start as f64 * CELL;
                ((x0 + an.0) / ra - 1e-9).ceil() * ra - an.0
            } else {
                start as f64 * CELL
            };
            let col = (dx / CELL + 1e-9).floor() as i32;
            let fx = dx - col as f64 * CELL;
            let shifted: Vec<P> = pts.iter().map(|&(x, y)| (x + fx, y + fy)).collect();
            let shape = raster(&shifted);
            if row + shape.len() > nrows {
                break;
            }
            let m = fabric.min_x_from(&shape, row, col);
            if m == col {
                let right = shape.iter().map(|s| s.1).max().unwrap_or(0);
                let key = (col + right, col, row, rotated);
                if best.as_ref().is_none_or(|b| key < b.0) {
                    best = Some((key, dx, dy, pts.to_vec(), shape));
                }
                break;
            }
            start = m.max(start + 1);
        }
    }
    best
}

fn layout_in_order(
    pieces: &[MarkerPiece],
    anchors: &[P],
    usable_width: f64,
    one_way: bool,
    order: u8,
    repeat: (f64, f64),
) -> Result<Layout, String> {
    let nrows = (usable_width / CELL + 1e-9).floor() as usize;
    let matching = repeat.0 > 0.0 || repeat.1 > 0.0;
    // 1 枚ずつ: (名前, 反転, 面積, 輪郭, 柄の基準点, 折り山に付けるか)
    let mut copies: Vec<(String, bool, f64, Vec<P>, P, bool)> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let mut base = align_grain(p)?;
        // 基準点も輪郭と同じく回す
        let a = anchors.get(i).copied().unwrap_or((0.0, 0.0));
        let (gx, gy) = (p.grain.1.0 - p.grain.0.0, p.grain.1.1 - p.grain.0.1);
        let mut a = match bias_turn(p.grain) {
            Some(t) => t(a),
            None if gx.abs() >= gy.abs() => a,
            None => (a.1, -a.0),
        };
        if let Some(fx) = p.fold {
            // 輪の線は地の目線と平行（縦）。回すと y = −fx になる。輪の線が y の最小になるよう、要れば上下に反転
            if gx.abs() >= gy.abs() {
                return Err(format!(
                    "{}: 輪のパーツの地の目線が輪の線と平行ではありません",
                    p.name
                ));
            }
            let fy = -fx;
            let lo = base.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
            let hi = base.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max);
            if (hi - fy).abs() < (lo - fy).abs() {
                base = base.iter().map(|&(x, y)| (x, -y)).collect();
                a = (a.0, -a.1);
            }
        }
        let on_fold = p.fold.is_some();
        for k in 0..p.count {
            // 折り山に付ける半身は裏返さない（輪の線が折り山から離れる）
            let mirrored = p.mirror_second && !on_fold && k % 2 == 1;
            let (pts, an) = if mirrored {
                (base.iter().map(|&(x, y)| (x, -y)).collect(), (a.0, -a.1))
            } else {
                (base.clone(), a)
            };
            copies.push((p.name.clone(), mirrored, area(&pts), pts, an, on_fold));
        }
    }
    // 大きい順（同じなら元の順）: 0 は面積、1 は幅方向、2 は長さ方向
    let size_of = |c: &(String, bool, f64, Vec<P>, P, bool)| match order {
        0 => c.2,
        1 => extent(&c.3).1,
        _ => extent(&c.3).0,
    };
    copies.sort_by(|a, b| size_of(b).total_cmp(&size_of(a)));
    let mut fabric = Fabric {
        rows: vec![Vec::new(); nrows],
    };
    let mut placed = Vec::new();
    let mut total_area = 0.0;
    for (name, mirrored, a, pts, an, on_fold) in copies {
        total_area += a;
        if matching {
            let mut best: Option<Matched> = None;
            let mut best_an = (0.0, 0.0);
            for rotated in [false, true] {
                // 輪のパーツは折り山に付けるので回さない
                if rotated && (one_way || on_fold) {
                    continue;
                }
                let turned: Vec<P> = if rotated {
                    pts.iter().map(|&(x, y)| (-x, -y)).collect()
                } else {
                    pts.clone()
                };
                let an2 = if rotated { (-an.0, -an.1) } else { an };
                let x0 = turned.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                let y0 = turned.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                let shape_pts = to_origin(turned);
                let an2 = (an2.0 - x0, an2.1 - y0);
                if let Some(c) = place_matched(
                    &fabric,
                    &shape_pts,
                    an2,
                    nrows,
                    usable_width,
                    repeat,
                    rotated,
                    on_fold,
                ) && best.as_ref().is_none_or(|b| c.0 < b.0)
                {
                    best = Some(c);
                    best_an = an2;
                }
            }
            let ((_, col, row, rotated), dx, dy, shape_pts, shape) = best.ok_or_else(|| {
                format!("柄の繰り返しに合わせて {name} を置ける場所がありません（生地幅か繰り返しを見直してください）")
            })?;
            fabric.put(&shape, col, row);
            placed.push(Placed {
                name,
                outline: shape_pts.iter().map(|&(x, y)| (x + dx, y + dy)).collect(),
                mirrored,
                rotated,
                anchor: Some((best_an.0 + dx, best_an.1 + dy)),
                fold: on_fold,
            });
            continue;
        }
        let mut best: Option<Candidate> = None;
        for rotated in [false, true] {
            if rotated && (one_way || on_fold) {
                continue;
            }
            let shape_pts = to_origin(if rotated {
                pts.iter().map(|&(x, y)| (-x, -y)).collect()
            } else {
                pts.clone()
            });
            let shape = raster(&shape_pts);
            if shape.len() > nrows {
                return Err(format!(
                    "{name} が使える幅 {} mm に入りません",
                    crate::Expr::mm(usable_width).text
                ));
            }
            let right = shape.iter().map(|s| s.1).max().unwrap_or(0);
            // 輪のパーツは折り山（行 0）だけ
            let last = if on_fold { 0 } else { nrows - shape.len() };
            for oy in 0..=last {
                let x = fabric.min_x(&shape, oy);
                let key = (x + right, x, oy, rotated);
                if best.as_ref().is_none_or(|b| key < b.0) {
                    best = Some((key, x, shape_pts.clone(), shape.clone()));
                }
            }
        }
        let ((_, _, oy, rotated), ox, shape_pts, shape) = best.ok_or("並べられませんでした")?;
        fabric.put(&shape, ox, oy);
        let (dx, dy) = (ox as f64 * CELL, oy as f64 * CELL);
        placed.push(Placed {
            name,
            outline: shape_pts.iter().map(|&(x, y)| (x + dx, y + dy)).collect(),
            mirrored,
            rotated,
            anchor: None,
            fold: on_fold,
        });
    }
    let length = placed
        .iter()
        .flat_map(|p| p.outline.iter().map(|q| q.0))
        .fold(0.0, f64::max);
    let efficiency = if length > 0.0 {
        total_area / (usable_width * length)
    } else {
        0.0
    };
    Ok(Layout {
        length,
        efficiency,
        placed,
    })
}

/// 点が多角形の内側（境界を除く、少し内側）にあるか。
fn strictly_inside(p: P, poly: &[P]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        // 境界から 0.01 mm 以内は外とみなす
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        if (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1) < 0.01 {
            return false;
        }
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * dx / dy {
            inside = !inside;
        }
    }
    inside
}

fn cross(a: P, b: P, c: P) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// 2 つの線分が端以外で交わるか（接するだけは除く）。
fn proper_cross(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2, d3, d4) = (
        cross(c, d, a),
        cross(c, d, b),
        cross(a, b, c),
        cross(a, b, d),
    );
    d1 * d2 < -1e-6 && d3 * d4 < -1e-6
}

/// 置いた輪郭どうしが重ならず（接するのはよい）、すべて使える幅の中にあることを確かめる。試験用。
pub fn check_layout(l: &Layout, usable: f64) -> Result<(), String> {
    for p in &l.placed {
        for q in &p.outline {
            if !(q.0 >= -1e-9 && q.1 >= -1e-9 && q.1 <= usable + 1e-9) {
                return Err(format!("{} out of the fabric: {q:?}", p.name));
            }
        }
    }
    for (i, a) in l.placed.iter().enumerate() {
        for b in &l.placed[i + 1..] {
            for q in &a.outline {
                assert!(
                    !strictly_inside(*q, &b.outline),
                    "{} inside {}",
                    a.name,
                    b.name
                );
            }
            for q in &b.outline {
                assert!(
                    !strictly_inside(*q, &a.outline),
                    "{} inside {}",
                    b.name,
                    a.name
                );
            }
            let (na, nb) = (a.outline.len(), b.outline.len());
            for i in 0..na {
                for j in 0..nb {
                    if proper_cross(
                        a.outline[i],
                        a.outline[(i + 1) % na],
                        b.outline[j],
                        b.outline[(j + 1) % nb],
                    ) {
                        return Err(format!("{} crosses {}", a.name, b.name));
                    }
                }
            }
        }
    }
    Ok(())
}

/// 並べた図の 1 ページの PDF（A4 横、縮小）。注記は英数字だけ。
pub fn marker_pdf(l: &Layout, fabric_width: f64) -> Vec<u8> {
    marker_pdf_titled(l, fabric_width, "Marker")
}

/// `marker_pdf` の見出しの語（"Marker" / "Lining marker"、英字だけ）を変えられる版。
pub fn marker_pdf_titled(l: &Layout, fabric_width: f64, heading: &str) -> Vec<u8> {
    marker_pdf_repeat(l, fabric_width, heading, (0.0, 0.0))
}

/// 柄の繰り返し `repeat`（長さ方向, 幅方向、mm、0 でなし）の格子も描く版。格子は柄合わせの基準と同じ原点
/// （長さ方向は生地の端、幅方向は使える幅の端 = 耳の線）から、細い灰色の線で。
pub fn marker_pdf_repeat(
    l: &Layout,
    fabric_width: f64,
    heading: &str,
    repeat: (f64, f64),
) -> Vec<u8> {
    marker_pdf_folded(l, fabric_width, heading, repeat, false)
}

/// `marker_pdf_repeat` に、二つ折りの生地（`folded`、仮の決め M-05）を足した版。二つ折りは生地の半分の幅を描き、
/// 下の辺が折り山（実線、耳はない）、上の辺の内に耳の線。パーツは折り山から置く。
pub fn marker_pdf_folded(
    l: &Layout,
    fabric_width: f64,
    heading: &str,
    repeat: (f64, f64),
    folded: bool,
) -> Vec<u8> {
    const PT: f64 = 72.0 / 25.4;
    // 描く生地の幅と、使える幅の下端（耳の線または折り山）
    let full = fabric_width;
    let (fabric_width, y0) = if folded {
        (full / 2.0, 0.0)
    } else {
        (full, SELVEDGE)
    };
    let (page_w, page_h) = (297.0, 210.0);
    let (area_w, area_h) = (page_w - 20.0, page_h - 50.0);
    let scale = [5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0]
        .into_iter()
        .find(|s| l.length / s <= area_w && fabric_width / s <= area_h)
        .unwrap_or(500.0);
    let (ox, oy) = (10.0, 15.0);
    let f = |(x, y): P| ((ox + x / scale) * PT, (oy + y / scale) * PT);
    let mut s = String::new();
    // 生地の外形と耳の線
    let len = l.length.max(1.0);
    s.push_str("0.6 w\n");
    stroke(
        &mut s,
        &[vec![
            (0.0, 0.0),
            (len, 0.0),
            (len, fabric_width),
            (0.0, fabric_width),
            (0.0, 0.0),
        ]],
        f,
    );
    s.push_str("0.3 w [2 2] 0 d\n");
    let mut edges = vec![vec![
        (0.0, fabric_width - SELVEDGE),
        (len, fabric_width - SELVEDGE),
    ]];
    if !folded {
        edges.push(vec![(0.0, SELVEDGE), (len, SELVEDGE)]);
    }
    stroke(&mut s, &edges, f);
    s.push_str("[] 0 d\n");
    if folded {
        // 折り山を太く
        s.push_str("1.2 w\n");
        stroke(&mut s, &[vec![(0.0, 0.0), (len, 0.0)]], f);
        s.push_str("0.4 w\n");
        let (x, y) = f((0.0, 0.0));
        label(&mut s, x + 2.0, y - 9.0, 6.0, "FOLD");
    }
    // 柄の格子（紙の上で 2 mm より詰まるときは間引く）
    let (ra, rc) = repeat;
    if ra > 0.0 || rc > 0.0 {
        let step = |r: f64| r * (2.0 * scale / r).ceil().max(1.0);
        let mut lines = Vec::new();
        if ra > 0.0 {
            let st = step(ra);
            let mut x = 0.0;
            while x <= len + 1e-9 {
                lines.push(vec![(x, y0), (x, fabric_width - SELVEDGE)]);
                x += st;
            }
        }
        if rc > 0.0 {
            let st = step(rc);
            let mut y = y0;
            while y <= fabric_width - SELVEDGE + 1e-9 {
                lines.push(vec![(0.0, y), (len, y)]);
                y += st;
            }
        }
        s.push_str("0.75 G 0.2 w\n");
        stroke(&mut s, &lines, f);
        s.push_str("0 G\n");
    }
    s.push_str("0.4 w\n");
    let shifted: Vec<Vec<P>> = l
        .placed
        .iter()
        .map(|p| {
            let mut v: Vec<P> = p.outline.iter().map(|&(x, y)| (x, y + y0)).collect();
            v.push(v[0]);
            v
        })
        .collect();
    stroke(&mut s, &shifted, f);
    for (p, pts) in l.placed.iter().zip(&shifted) {
        let n = pts.len() as f64;
        let c = (
            pts.iter().map(|q| q.0).sum::<f64>() / n,
            pts.iter().map(|q| q.1).sum::<f64>() / n,
        );
        let (x, y) = f(c);
        let name = if p.fold {
            format!("{} (FOLD)", p.name)
        } else if p.mirrored {
            format!("{} (R)", p.name)
        } else {
            p.name.clone()
        };
        label(&mut s, x - 12.0, y, 6.0, &name);
    }
    let mut text = String::new();
    let _ = write!(
        text,
        "{heading}: fabric width {} mm (usable {} mm{}), length {} mm = {:.1} m, efficiency {}%",
        full.round(),
        (usable_width(full) / if folded { 2.0 } else { 1.0 }).round(),
        if folded { " when folded" } else { "" },
        l.length.ceil(),
        meters(l.length),
        (l.efficiency * 100.0).round()
    );
    label(&mut s, 10.0 * PT, (page_h - 12.0) * PT, 10.0, &text);
    let mut note = if folded {
        format!(
            "Scale 1:{scale}. Not for cutting. Folded in half lengthwise, right sides together; fold at the bottom. Each outline cuts 2 (a mirrored pair); (FOLD) = place on the fold, cuts 1 whole piece. Grain runs left-right."
        )
    } else {
        format!(
            "Scale 1:{scale}. Not for cutting. One layer, face up. (R) = mirrored copy. Grain runs left-right."
        )
    };
    if ra > 0.0 || rc > 0.0 {
        let _ = write!(
            note,
            " Pattern repeat {} x {} mm (grey grid).",
            ra.round(),
            rc.round()
        );
    }
    label(&mut s, 10.0 * PT, (page_h - 19.0) * PT, 8.0, &note);
    write_pdf_sized(&[s], "841.89 595.28")
}

#[cfg(test)]
#[path = "marker_tests.rs"]
mod tests;
