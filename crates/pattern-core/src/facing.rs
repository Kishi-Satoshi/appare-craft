//! 身頃の衿ぐりの見返し（独自定義、ブラウザ版用）。
//!
//! 前と後ろの衿ぐりから、決まった幅の帯を取る。外側は身頃の衿ぐりと同じ 3 点のスプライン、肩側は肩線に沿って幅の分、
//! 内側は衿ぐりを細かく取った点を局所の法線（身頃の内側向き）で幅だけずらした点を通るスプライン。
//! 中心線と肩線にほぼ直角に入るよう、両端の手前に点を足す。y は上向き。

use crate::bodice::{BodiceMeasurements, armhole_points, neck_points};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// 見返し幅の範囲（mm）。0 は作らない。
pub const WIDTH_RANGE: (f64, f64) = (30.0, 80.0);

fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn val(e: &(Expr, Expr)) -> P {
    (e.0.value, e.1.value)
}

fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    (dx / l, dy / l)
}

/// 肩線の長さ（mm）。`front` で前。
pub fn shoulder_length(m: &BodiceMeasurements, front: bool) -> f64 {
    let n = val(&neck_points(m, front)[2]);
    let s = val(&armhole_points(m, front)[0]);
    (s.0 - n.0).hypot(s.1 - n.1)
}

/// 見返し幅を確かめる（0 は可）。
pub fn validate_facing(m: &BodiceMeasurements, width: f64) -> Result<(), (String, String)> {
    let e = |r: String| Err(("facing_width".to_string(), r));
    if !width.is_finite() {
        return e("見返し幅が数値ではありません".into());
    }
    if width == 0.0 {
        return Ok(());
    }
    if !(WIDTH_RANGE.0..=WIDTH_RANGE.1).contains(&width) {
        return e("見返し幅は 0（作らない）か 3〜8 cm にしてください".into());
    }
    let sl = shoulder_length(m, true).min(shoulder_length(m, false));
    if width > sl - 10.0 {
        return e(format!(
            "見返し幅は肩線の長さ（{:.1} cm）より 1 cm 以上短くしてください",
            sl / 10.0
        ));
    }
    Ok(())
}

/// 内側の線の通過点（肩側 → 中心側）と、外側の衿ぐりの 3 点。パーツの座標（ずらす前）。
pub fn facing_points(m: &BodiceMeasurements, front: bool, w: f64) -> (Vec<P>, [P; 3]) {
    let np = neck_points(m, front);
    let n = [val(&np[0]), val(&np[1]), val(&np[2])];
    let sp = val(&armhole_points(m, front)[0]);
    let neck = Path {
        role: Role::Stitch,
        curve: Curve::Spline {
            pts: n.iter().map(|&p| pt(p)).collect(),
        },
    };
    let s = geom::sample(&neck, 60); // 中心 → 首の横
    let last = s.len() - 1;
    let u = unit(n[2], sp); // 肩線の向き
    // 肩線に直角で身頃の内側（下）向き
    let down = if u.0 > 0.0 { (u.1, -u.0) } else { (-u.1, u.0) };
    let s1 = (n[2].0 + w * u.0, n[2].1 + w * u.1);
    let mut inner = vec![s1, (s1.0 + 0.15 * w * down.0, s1.1 + 0.15 * w * down.1)];
    for f in [0.7, 0.55, 0.4, 0.25] {
        let i = (f * last as f64).round() as usize;
        let t = unit(s[i - 1], s[i + 1]);
        let nn = (t.1, -t.0); // y 上向きで身頃の内側（+x/−y）
        inner.push((s[i].0 + w * nn.0, s[i].1 + w * nn.1));
    }
    let c = (0.0, n[0].1 - w);
    inner.push((0.12 * n[2].0, c.1));
    inner.push(c);
    (inner, n)
}

fn piece(m: &BodiceMeasurements, front: bool, w: f64, dx: f64, dy: f64) -> Piece {
    let (inner, n) = facing_points(m, front, w);
    let mv = |p: P| pt((p.0 + dx, p.1 + dy));
    let outline = |role: Role| {
        vec![
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![mv(*inner.last().unwrap()), mv(n[0])],
                    closed: false,
                },
            },
            Path {
                role,
                curve: Curve::Spline {
                    pts: n.iter().map(|&p| mv(p)).collect(),
                },
            },
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![mv(n[2]), mv(inner[0])],
                    closed: false,
                },
            },
            Path {
                role,
                curve: Curve::Spline {
                    pts: inner.iter().map(|&p| mv(p)).collect(),
                },
            },
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 地の目: 中心と平行の短い線
    let gx = 0.6 * n[2].0;
    let neck = &paths[1];
    let top = geom::sample(neck, 200)
        .iter()
        .min_by(|a, b| (a.0 - gx - dx).abs().total_cmp(&(b.0 - gx - dx).abs()))
        .map(|q| q.1 - dy)
        .unwrap_or(n[1].1);
    let mid = top - w / 2.0;
    paths.push(Path {
        role: Role::Grain,
        curve: Curve::Polyline {
            pts: vec![mv((gx, mid - 15.0)), mv((gx, mid + 15.0))],
            closed: false,
        },
    });
    // 合印: 肩線の中ほど
    let u = unit(n[2], inner[0]);
    let h = (n[2].0 + u.0 * w / 2.0, n[2].1 + u.1 * w / 2.0);
    let down = if u.0 > 0.0 { (u.1, -u.0) } else { (-u.1, u.0) };
    paths.push(Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: vec![mv(h), mv((h.0 + 5.0 * down.0, h.1 + 5.0 * down.1))],
            closed: false,
        },
    });
    let (name, en, ja) = if front {
        ("FrontFacing", "FRONT FACING", "前見返し")
    } else {
        ("BackFacing", "BACK FACING", "後ろ見返し")
    };
    let min_y = inner
        .iter()
        .chain(n.iter())
        .map(|p| p.1)
        .fold(f64::MAX, f64::min);
    Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: mv(((n[1].0 + inner[3].0) / 2.0, (n[1].1 + inner[3].1) / 2.0)),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 6.0,
        }],
        outside: (dx - 100.0, min_y + dy - 100.0),
    }
}

/// 前と後ろの見返し。`back_dx` は後ろ身頃と同じ x のずらし、`top` は見返しの上端（首の横の高さ）を置く y。
/// 幅 0 なら空。
pub fn neck_facings(
    m: &BodiceMeasurements,
    width: f64,
    back_dx: f64,
    top: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_facing(m, width)?;
    if width == 0.0 {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (front, dx) in [(true, 0.0), (false, back_dx)] {
        let snp_y = neck_points(m, front)[2].1.value;
        out.push(piece(m, front, width, dx, top - snp_y));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "facing_tests.rs"]
mod tests;
