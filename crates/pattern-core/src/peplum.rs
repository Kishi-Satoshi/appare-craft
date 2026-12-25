//! ペプラム: ウエスト丈の身頃のウエストに付ける円形のフリル（半身ごとの扇形、仮の決め）。

use crate::expr::Expr;
use crate::flare::fractions;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

/// ペプラムの丈の範囲（mm）と、広がり（全体の角度、度）の範囲と既定。
pub const PEPLUM_RANGE: (f64, f64) = (50.0, 300.0);
pub const PEPLUM_SWEEP_RANGE: (f64, f64) = (90.0, 360.0);
pub const PEPLUM_SWEEP: f64 = 180.0;

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// 丈と広がりを確かめる（丈 0 は「なし」で、広がりは見ない）。
pub fn validate_peplum(length: f64, sweep: f64) -> Result<(), Fail> {
    if !length.is_finite()
        || !(length == 0.0 || (PEPLUM_RANGE.0..=PEPLUM_RANGE.1).contains(&length))
    {
        return Err(fail(
            "peplum",
            format!(
                "ペプラムの丈は 0（なし）か {:.0}〜{:.0} cm にしてください",
                PEPLUM_RANGE.0 / 10.0,
                PEPLUM_RANGE.1 / 10.0
            ),
        ));
    }
    if length != 0.0
        && (!sweep.is_finite() || !(PEPLUM_SWEEP_RANGE.0..=PEPLUM_SWEEP_RANGE.1).contains(&sweep))
    {
        return Err(fail(
            "peplum_sweep",
            format!(
                "ペプラムの広がりは {:.0}〜{:.0} 度にしてください（360 で円形）",
                PEPLUM_SWEEP_RANGE.0, PEPLUM_SWEEP_RANGE.1
            ),
        ));
    }
    Ok(())
}

fn pt(p: (f64, f64)) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

/// 前後の半身のペプラム。`front_half` / `back_half` は半身のウエストの縫い目の長さ（前は前端まで）、
/// `ext` は前あきの持ち出し（前中心の合印を前端から ext の所に打つ）。上端の y が `top`、左端の x が 0。
pub fn peplum_pieces(
    length: f64,
    sweep: f64,
    front_half: f64,
    back_half: f64,
    ext: f64,
    top: f64,
) -> Result<Vec<Piece>, Fail> {
    validate_peplum(length, sweep)?;
    if length == 0.0 {
        return Ok(Vec::new());
    }
    let theta = sweep.to_radians() / 4.0;
    let mut out = Vec::new();
    let mut x0 = 0.0;
    for (half, name, en, ja, notch_at) in [
        (
            front_half,
            "PeplumFront",
            "PEPLUM FRONT",
            "ペプラム 前（左右 2 枚）",
            ext,
        ),
        (
            back_half,
            "PeplumBack",
            "PEPLUM BACK",
            "ペプラム 後ろ（左右 2 枚）",
            0.0,
        ),
    ] {
        let r = half / theta;
        let big = r + length;
        // 中心（φ = 0、真下）が左の縦の直線。φ は右回り（脇へ）
        let cx = x0;
        // いちばん高いのはウエストの弧の脇の端（θ ≤ 90°）
        let cy = top + r * theta.cos();
        let at = |rho: f64, phi: f64| (cx + rho * phi.sin(), cy - rho * phi.cos());
        let arc = |rho: f64, a: f64, b: f64| -> Vec<Pt> {
            fractions()
                .into_iter()
                .map(|t| pt(at(rho, a + (b - a) * t)))
                .collect()
        };
        let outline = |role: Role| {
            let path = |curve| Path { role, curve };
            vec![
                path(Curve::Polyline {
                    pts: vec![pt(at(big, 0.0)), pt(at(r, 0.0))],
                    closed: false,
                }),
                path(Curve::Spline {
                    pts: arc(r, 0.0, theta),
                }),
                path(Curve::Polyline {
                    pts: vec![pt(at(r, theta)), pt(at(big, theta))],
                    closed: false,
                }),
                path(Curve::Spline {
                    pts: arc(big, theta, 0.0),
                }),
            ]
        };
        let mut paths = outline(Role::Stitch);
        paths.extend(outline(Role::AllowanceBase));
        // 地の目: 中心の直線と平行に 3 cm 内
        paths.push(Path {
            role: Role::Grain,
            curve: Curve::Polyline {
                pts: vec![
                    pt((cx + 30.0, cy - r - 20.0)),
                    pt((cx + 30.0, cy - big + 20.0)),
                ],
                closed: false,
            },
        });
        // 合印: ウエストの弧の真ん中（前は前中心から脇までの真ん中）と、前あきの前中心
        let mut marks = vec![(notch_at + (half - notch_at) / 2.0) / r];
        if notch_at > 0.0 {
            marks.push(notch_at / r);
        }
        for phi in marks {
            paths.push(Path {
                role: Role::Notch,
                curve: Curve::Polyline {
                    pts: vec![pt(at(r + 0.1, phi)), pt(at(r + 5.1, phi))],
                    closed: false,
                },
            });
        }
        let mid = at((r + big) / 2.0, theta / 2.0);
        out.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: pt((mid.0 - 20.0, mid.1)),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 6.0,
            }],
            outside: (cx - 100.0, top + 100.0),
        });
        // 次のパーツは右へ（扇の右端 + 10 cm）
        let right = (0..=20)
            .map(|i| at(big, theta * i as f64 / 20.0).0)
            .fold(f64::MIN, f64::max);
        x0 = right + 100.0;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom;

    #[test]
    fn inner_arc_matches_the_waist_and_pieces_are_clean() {
        for sweep in [90.0, 180.0, 360.0] {
            for len in [50.0, 150.0, 300.0] {
                let p = peplum_pieces(len, sweep, 200.0, 180.0, 15.0, -500.0).unwrap();
                assert_eq!(p.len(), 2);
                for (piece, half) in p.iter().zip([200.0, 180.0]) {
                    let st: Vec<&Path> = piece
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Stitch)
                        .collect();
                    let inner = geom::length(&geom::sample(st[1], geom::PER));
                    assert!((inner - half).abs() < 0.5, "{sweep} {len} {inner} {half}");
                    let ring = geom::contour(piece, Role::Stitch, geom::PER);
                    assert!(!geom::self_intersects(&ring));
                    assert!(ring.iter().all(|q| q.1 <= -500.0 + 1e-6));
                }
            }
        }
        assert!(
            peplum_pieces(0.0, 0.0, 200.0, 180.0, 0.0, 0.0)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            peplum_pieces(30.0, 180.0, 1.0, 1.0, 0.0, 0.0)
                .unwrap_err()
                .0,
            "peplum"
        );
        assert_eq!(
            peplum_pieces(100.0, 400.0, 1.0, 1.0, 0.0, 0.0)
                .unwrap_err()
                .0,
            "peplum_sweep"
        );
    }
}
