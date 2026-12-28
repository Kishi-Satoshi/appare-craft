//! ワンピースのギャザースカート（身頃のウエストに縫い合わせる、独自定義）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-23.md`。
//! 前スカートは 1 枚（前中心で切らない）、後ろスカートは後ろ中心で切る半分（2 枚・反転、ファスナーを付ける）。

use crate::expr::Expr;
use crate::gather::NOTCH_FRACTIONS;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// スカートの項目（mm、分量は倍）。
#[derive(Debug, Clone, Copy)]
pub struct DressSkirt {
    pub length: f64,
    pub gather: f64,
    pub hem: f64,
    /// 脇の裾の広がり（片側、0 で長方形）。
    pub flare: f64,
}

impl Default for DressSkirt {
    fn default() -> Self {
        DressSkirt {
            length: 600.0,
            gather: 1.8,
            hem: 30.0,
            flare: 0.0,
        }
    }
}

/// 裾の広がりの下限（mm）と、上限のスカート丈に対する割合。
pub const FLARE_MIN: f64 = 20.0;
pub const FLARE_K: f64 = 0.3;
/// これ以上広がればギャザーなしを許す（mm）。
pub const FLARE_NO_GATHER: f64 = 150.0;

/// 後ろ中心のファスナーのあき止まり（スカートの上端から、mm）。
pub const ZIP_INTO_SKIRT: f64 = 180.0;

type Fail = (String, String);

fn err(f: &str, r: impl Into<String>) -> Fail {
    (f.to_string(), r.into())
}

pub fn validate_dress_skirt(s: &DressSkirt, seam: f64) -> Result<(), Fail> {
    if !s.length.is_finite() || !(300.0..=1200.0).contains(&s.length) {
        return Err(err(
            "skirt_length",
            "スカート丈は 30〜120 cm にしてください",
        ));
    }
    let fmax = FLARE_K * s.length;
    if !s.flare.is_finite() || (s.flare != 0.0 && !(FLARE_MIN..=fmax).contains(&s.flare)) {
        return Err(err(
            "skirt_flare",
            format!(
                "スカートの裾の広がりは 0（長方形）か {:.0}〜{:.1} cm（スカート丈の 3 割）にしてください",
                FLARE_MIN / 10.0,
                fmax / 10.0
            ),
        ));
    }
    // 裾が十分に広がるときだけギャザーなし（1.0）を許す（ヒップを通るように）
    let gmin = if s.flare >= FLARE_NO_GATHER { 1.0 } else { 1.2 };
    if !s.gather.is_finite() || !(gmin..=3.0).contains(&s.gather) {
        return Err(err(
            "skirt_gather",
            if gmin == 1.0 {
                "スカートのギャザー分量は 1〜3 倍にしてください".to_string()
            } else {
                format!(
                    "スカートのギャザー分量は 1.2〜3 倍にしてください（裾の広がりが {:.0} cm 以上なら 1 倍から）",
                    FLARE_NO_GATHER / 10.0
                )
            },
        ));
    }
    if !s.hem.is_finite() || s.hem < seam || s.hem > 60.0 {
        return Err(err(
            "skirt_hem",
            "スカートの裾の折り代は縫い代以上、6 cm 以下にしてください",
        ));
    }
    Ok(())
}

fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

fn poly(role: Role, v: &[(f64, f64)], closed: bool) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&(x, y)| pt(x, y)).collect(),
            closed,
        },
    }
}

fn spl(role: Role, v: &[(f64, f64)]) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&(x, y)| pt(x, y)).collect(),
        },
    }
}

/// 裾広がりの台形の線: 裾（3 点の曲線）、脇（または右の脇）、上辺、後ろ中心（または左の脇）。
/// `x0`..`x0 + w` が上辺、`both` なら左右とも広げる（前）。`drop` だけ裾を下げる（縫い代の元線）。
fn flared(
    role: Role,
    x0: f64,
    y0: f64,
    (w, h, f): (f64, f64, f64),
    both: bool,
    drop: f64,
) -> Vec<Path> {
    let rise = f * f / (2.0 * h);
    let top = y0 + h;
    // 裾の脇の点（出来上がり線の角）
    let yb = y0 + rise;
    let rc = (x0 + w + f, yb);
    let lc = if both { (x0 - f, yb) } else { (x0, y0) };
    // 縫い代の元線（drop > 0）: 裾より下の脇の線を、裾の脇の点での裾の接線で折り返した向きに伸ばす
    // （折り上げたとき折り代が脇の縫い代に重なる、仮の決め B-31）。接線の傾きは 2·rise / 裾の中央から角までの幅。
    let span = if both { 0.5 * w + f } else { w + f };
    let m = 2.0 * rise / span;
    let fold = |c: (f64, f64), sx: f64| {
        // 脇の線の下向き (sx·f, −(h − rise)) を接線 (1, sx·m) で折り返し、さらに下向きにする
        let (vx, vy) = (sx * f, -(h - rise));
        let (tx, ty) = (1.0, sx * m);
        let k = 2.0 * (vx * tx + vy * ty) / (tx * tx + ty * ty);
        let (ux, uy) = (-(k * tx - vx), -(k * ty - vy));
        (c.0 + ux * (-drop / uy), c.1 - drop)
    };
    let folded = drop > 0.0 && f > 0.0;
    let (r, l) = if folded {
        (
            fold(rc, 1.0),
            if both {
                fold(lc, -1.0)
            } else {
                (x0, y0 - drop)
            },
        )
    } else {
        (rc, lc)
    };
    let hem = if both {
        vec![l, (x0 + 0.5 * w, y0 - drop), r]
    } else {
        vec![l, (x0 + 0.5 * (w + f), y0 + rise / 4.0 - drop), r]
    };
    let right: Vec<(f64, f64)> = if folded {
        vec![r, rc, (x0 + w, top)]
    } else {
        vec![r, (x0 + w, top)]
    };
    let left: Vec<(f64, f64)> = if folded && both {
        vec![(x0, top), lc, l]
    } else {
        vec![(x0, top), l]
    };
    vec![
        spl(role, &hem),
        poly(role, &right, false),
        poly(role, &[(x0 + w, top), (x0, top)], false),
        poly(role, &left, false),
    ]
}

fn rect(role: Role, x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
    poly(role, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true)
}

/// 前後のスカート。`front_half` / `back_half` は身頃の半身のウエストの縫い目の長さ。上端の y が `top`。
pub fn dress_skirts(
    s: &DressSkirt,
    seam: f64,
    front_half: f64,
    back_half: f64,
    top: f64,
) -> Result<Vec<Piece>, Fail> {
    validate_dress_skirt(s, seam)?;
    Ok(build(
        s,
        seam,
        (front_half, back_half),
        top,
        ZIP_INTO_SKIRT.min(0.5 * s.length),
        false,
    ))
}

/// 前後のスカートの裏地。表の `face` から丈を `LINING_RAISE` 短く、ギャザーを 1.5 倍まで、
/// 裾の折り代を max(30, 縫い代) にする（表で確かめた値から作るので、ここでは確かめない）。
/// 後ろ中心のあき止まりは表と同じ高さ（上端から）。
pub fn dress_linings(
    face: &DressSkirt,
    seam: f64,
    front_half: f64,
    back_half: f64,
    top: f64,
) -> Vec<Piece> {
    let l = DressSkirt {
        length: face.length - crate::skirt::LINING_RAISE,
        gather: face.gather.min(1.5),
        hem: 30.0f64.max(seam),
        flare: face.flare,
    };
    build(
        &l,
        seam,
        (front_half, back_half),
        top,
        ZIP_INTO_SKIRT.min(0.5 * face.length),
        true,
    )
}

/// 前あきのワンピース（仮の決め B-37〜B-41）: いちばん下のボタンから裾まで空ける長さの下限（mm）。
pub const BUTTON_ABOVE_HEM: f64 = 150.0;
/// 前あきのワンピース: ボタンの間隔の下限（mm）。身頃の前あき（bodice.rs）と同じ。
pub const BUTTON_PITCH_MIN: f64 = 40.0;

/// 前あきのスカートに渡す値（mm）。
#[derive(Debug, Clone, Copy)]
pub struct FrontOpening {
    /// 持ち出し（前中心から前端まで）。
    pub ext: f64,
    /// スカートの見返しの幅（前端から。身頃の前見返しのウエストの幅と同じ。0 で見返しを作らない）。
    pub facing: f64,
    /// ボタンの間隔（`button_pitch`）。
    pub pitch: f64,
}

/// 前あきのワンピースのボタンの間隔: 1 個目（高さ `first_y`）から数えて `bodice_buttons` 個目が、
/// ウエストの縫い目（前中心の高さ `waist_y`）の半間隔だけ上に来る間隔（B-38）。縫い目は 2 個のボタンのまん中になる。
pub fn button_pitch(first_y: f64, waist_y: f64, bodice_buttons: usize) -> f64 {
    (first_y - waist_y) / (bodice_buttons as f64 - 0.5)
}

/// スカートのボタンの位置（ウエストの縫い目から下へ、mm）: 半間隔下から同じ間隔で、
/// 裾から `BUTTON_ABOVE_HEM` 上まで（B-38）。スカートが短くても 1 個は付ける（縫い目の半間隔下）。
pub fn skirt_button_drops(pitch: f64, length: f64) -> Vec<f64> {
    let mut out = vec![0.5 * pitch];
    while out[out.len() - 1] + pitch <= length - BUTTON_ABOVE_HEM + 1e-9 {
        out.push(out[out.len() - 1] + pitch);
    }
    out
}

/// 切り替えなしのシャツワンピース（仮の決め B-48）: 身頃のボタンの数の範囲（台衿のボタンは数えない）。
pub const STRAIGHT_BUTTONS_RANGE: (usize, usize) = (2, 14);

/// 切り替えなしのシャツワンピース（B-48）の身頃のボタンの間隔と高さ: 台衿のボタン（高さ `top_y`）から下へ同じ間隔で
/// `n` 個、いちばん下が裾（前中心の高さ `hem_y`）の `BUTTON_ABOVE_HEM` 上に来る。戻り値は（間隔, 上から順の高さ）。
/// ウエストに縫い目がないので、前あきのワンピース（B-38）の「縫い目は 2 個のまん中」は要らない。
pub fn straight_button_heights(top_y: f64, hem_y: f64, n: usize) -> (f64, Vec<f64>) {
    let pitch = (top_y - hem_y - BUTTON_ABOVE_HEM) / n.max(1) as f64;
    (pitch, (1..=n).map(|k| top_y - pitch * k as f64).collect())
}

/// 前あきのワンピースのスカート（B-37〜B-41）: 前スカートは前端までの半分（左右 2 枚）、後ろスカートは今までと同じ形で
/// ファスナーのあき止まりの印がない。`open.facing` が 0 でなければスカートの見返し（前端に縫う帯、左右 2 枚）も作る。
/// `front_half` は前身頃のウエストの縫い目（脇から前端まで。持ち出しを含む）。持ち出しの幅にはギャザーを寄せない。
pub fn dress_skirts_open(
    s: &DressSkirt,
    seam: f64,
    front_half: f64,
    back_half: f64,
    top: f64,
    open: &FrontOpening,
) -> Result<Vec<Piece>, Fail> {
    validate_dress_skirt(s, seam)?;
    if !(open.ext > 0.0 && open.ext < front_half && open.pitch >= BUTTON_PITCH_MIN) {
        return Err(err(
            "buttons",
            "ボタンの間が 4 cm より狭くなります。ボタンの数を減らしてください",
        ));
    }
    let h = s.length;
    let (y0, y1) = (top - h, top);
    let extra = s.hem - seam;
    let f = s.flare;
    let ext = open.ext;
    // 前の半分: 左の辺が前端、持ち出し（平ら）、前中心、ギャザーの幅、脇
    let wg = (front_half - ext) * s.gather;
    let fw = ext + wg;
    let bw = back_half * s.gather;
    let gap = 100.0 + 2.0 * seam;
    let bx = fw + f + gap;
    let outline = |dx: f64, w: f64| {
        if f == 0.0 {
            vec![
                rect(Role::Stitch, dx, y0, dx + w, y1),
                rect(Role::AllowanceBase, dx, y0 - extra, dx + w, y1),
            ]
        } else {
            let mut v = flared(Role::Stitch, dx, y0, (w, h, f), false, 0.0);
            v.extend(flared(Role::AllowanceBase, dx, y0, (w, h, f), false, extra));
            v
        }
    };
    let top_notch = |x: f64| poly(Role::Notch, &[(x, y1 - 0.1), (x, y1 - 5.1)], false);
    let grain = |x: f64| poly(Role::Grain, &[(x, y0 + h * 0.2), (x, y1 - h * 0.2)], false);
    let piece =
        |name: &str, en: &str, ja: &str, at: (f64, f64), x_min: f64, paths: Vec<Path>| Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: pt(at.0, at.1),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 8.0,
            }],
            outside: (x_min - 100.0, y0 - extra - 100.0),
        };
    let mut out = Vec::new();
    // 前スカート（半分）
    let mut paths = outline(0.0, fw);
    // 上端の合印: 前中心と、ギャザーの幅のまん中（身頃のウエストの合印に合う）
    paths.push(top_notch(ext));
    paths.push(top_notch(ext + 0.5 * wg));
    // 裾の前中心（裾の折り代を折る前に、左右の前中心を合わせる目印）
    paths.push(poly(
        Role::Notch,
        &[(ext, y0 + 0.1), (ext, y0 + 5.1)],
        false,
    ));
    // ボタンの位置（身頃と同じ形の印: 前中心の外 2 mm から内へ 12 mm の横線）
    for d in skirt_button_drops(open.pitch, h) {
        paths.push(poly(
            Role::Notch,
            &[(ext - 2.0, y1 - d), (ext + 10.0, y1 - d)],
            false,
        ));
    }
    paths.push(grain(ext + wg * 0.375));
    out.push(piece(
        "DressFrontSkirtHalf",
        "FRONT SKIRT",
        "前スカート（前あき、左右 2 枚）",
        (ext + wg * 0.5, y0 + h * 0.5),
        0.0,
        paths,
    ));
    // 後ろスカート（後ろ中心で切る半分。ファスナーは付けないので、あき止まりの印はない）
    let mut paths = outline(bx, bw);
    for fr in NOTCH_FRACTIONS {
        paths.push(top_notch(bx + bw * fr));
    }
    paths.push(grain(bx + bw * 0.375));
    out.push(piece(
        "DressBackSkirt",
        "BACK SKIRT",
        "後ろスカート",
        (bx + bw * 0.5, y0 + h * 0.5),
        bx,
        paths,
    ));
    // スカートの見返し: 前端に縫う帯（丈と裾の折り代はスカートと同じ）
    if open.facing > 0.0 {
        let x = bx + bw + f + gap;
        let w = open.facing;
        let mut paths = vec![
            rect(Role::Stitch, x, y0, x + w, y1),
            rect(Role::AllowanceBase, x, y0 - extra, x + w, y1),
        ];
        if ext < w {
            paths.push(top_notch(x + ext));
        }
        paths.push(grain(x + 0.5 * w));
        out.push(piece(
            "DressSkirtFacing",
            "SKIRT FACING",
            "前スカート見返し（左右 2 枚）",
            (x + 0.5 * w, y0 + h * 0.5),
            x,
            paths,
        ));
    }
    Ok(out)
}

fn build(
    s: &DressSkirt,
    seam: f64,
    halves: (f64, f64),
    top: f64,
    zip: f64,
    lining: bool,
) -> Vec<Piece> {
    let (front_half, back_half) = halves;
    let h = s.length;
    let (y0, y1) = (top - h, top);
    let extra = s.hem - seam;
    let fw = 2.0 * front_half * s.gather;
    let bw = back_half * s.gather;
    let f = s.flare;
    let mut out = Vec::new();
    for (front, w, dx) in [
        (true, fw, f),
        (false, bw, fw + 3.0 * f + 100.0 + 2.0 * seam),
    ] {
        let mut paths = if f == 0.0 {
            vec![
                rect(Role::Stitch, dx, y0, dx + w, y1),
                rect(Role::AllowanceBase, dx, y0 - extra, dx + w, y1),
            ]
        } else {
            let mut v = flared(Role::Stitch, dx, y0, (w, h, f), front, 0.0);
            v.extend(flared(Role::AllowanceBase, dx, y0, (w, h, f), front, extra));
            v
        };
        for f in NOTCH_FRACTIONS {
            let x = dx + w * f;
            paths.push(poly(Role::Notch, &[(x, y1 - 0.1), (x, y1 - 5.1)], false));
        }
        if !front {
            // 後ろ中心（左の辺）にファスナーのあき止まり
            let y = y1 - zip;
            paths.push(poly(Role::Notch, &[(dx + 0.1, y), (dx + 5.1, y)], false));
        }
        let gx = dx + w * 0.375;
        paths.push(poly(
            Role::Grain,
            &[(gx, y0 + h * 0.2), (gx, y1 - h * 0.2)],
            false,
        ));
        let (name, ja, en) = match (front, lining) {
            (true, false) => (
                "DressFrontSkirt",
                "前スカート（1 枚）".to_string(),
                "FRONT SKIRT",
            ),
            (false, false) => ("DressBackSkirt", "後ろスカート".to_string(), "BACK SKIRT"),
            (true, true) => (
                "DressFrontLining",
                format!("前スカート裏地（1 枚、ギャザー {:.1} 倍）", s.gather),
                "FRONT LINING",
            ),
            (false, true) => (
                "DressBackLining",
                format!("後ろスカート裏地（ギャザー {:.1} 倍）", s.gather),
                "BACK LINING",
            ),
        };
        out.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: pt(dx + w * 0.5, y0 + h * 0.5),
                text_en: en.into(),
                text_ja: ja,
                height: 8.0,
            }],
            outside: (dx - 100.0, y0 - extra - 100.0),
        });
    }
    out
}

#[cfg(test)]
#[path = "dress_tests.rs"]
mod tests;
