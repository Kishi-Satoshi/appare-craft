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
