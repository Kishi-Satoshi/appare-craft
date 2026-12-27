//! ベスト（仮の決め W-01〜）: 前あきの袖なしの前身頃（V ネック・腰丈）を、ベストの前身頃に作り替える。
//!
//! - V あき（W-04）: V ネックの線（首の横 → 衿ぐりの前中心）を、そのまま前端まで延ばす。前端線は
//!   「前端の裾 → V あき止まり（前端の上）→ 衿ぐりの前中心」の 3 点のまま（最後の区間が V の線の続き）なので、
//!   見返し・裏地は輪郭の名前（`outline`）でこれまでどおり引ける
//! - 前の裾（W-05）: 前中心を `point` だけ下げてとがらせ、前端の裾はそこから `POINT_CUT` の割合だけ上げる
//! - ボタン（W-06）: 1 個目は V あき止まりの `BUTTON_BELOW_V` 下、最後は前端の裾の `BUTTON_ABOVE_EDGE` 上、その間を等分

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Path, Piece, Pt, Role};
use crate::outline;

/// 前中心のとがりの既定（裾の前中心をまっすぐな裾より下げる量、mm。仮の決め W-05）と範囲。0 でとがらせない。
pub const POINT: f64 = 40.0;
pub const POINT_RANGE: (f64, f64) = (10.0, 80.0);
/// 前端の裾を、とがった前中心から上げる量（とがりに対する割合、W-05）。
pub const POINT_CUT: f64 = 0.75;
/// 1 個目のボタンは V あき止まりからこれだけ下（mm、W-06。テーラードカラーの折り返り止まりと同じ）。
pub const BUTTON_BELOW_V: f64 = 15.0;
/// 最後のボタンは前端の裾からこれだけ上（mm、W-06）。
pub const BUTTON_ABOVE_EDGE: f64 = 20.0;
/// ボタンの間隔の下限（mm、W-06）。
pub const BUTTON_PITCH_MIN: f64 = 35.0;

/// 作り替えた前身頃の前端まわりの点（前身頃の座標）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VestFront {
    /// V あき止まり（前端の上）。
    pub v_stop: P,
    /// 前端の裾。
    pub edge_bottom: P,
    /// 裾の前中心（とがりの先）。
    pub point: P,
}

fn err(field: &str, r: impl Into<String>) -> (String, String) {
    (field.to_string(), r.into())
}

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v
                .iter()
                .map(|&p| Pt {
                    x: Expr::mm(p.0),
                    y: Expr::mm(p.1),
                })
                .collect(),
            closed: false,
        },
    }
}

/// とがりの量を確かめる。
pub fn validate_point(point: f64) -> Result<(), (String, String)> {
    if !point.is_finite() || (point != 0.0 && !(POINT_RANGE.0..=POINT_RANGE.1).contains(&point)) {
        return Err(err(
            "vest_point",
            format!(
                "前の裾のとがりは 0（まっすぐ）か {:.0}〜{:.0} cm にしてください",
                POINT_RANGE.0 / 10.0,
                POINT_RANGE.1 / 10.0
            ),
        ));
    }
    Ok(())
}

/// 前あき・V ネック・腰丈の前身頃 `front` を、ベストの前身頃に作り替える（出来上がり線と縫い代の元線、裾の前中心の合印）。
/// `point` は前中心のとがり（0 でまっすぐ）。ボタンの印は変えない（`button_heights` と `lapel::set_buttons` で置き換える）。
pub fn vest_front(front: &mut Piece, point: f64) -> Result<VestFront, (String, String)> {
    validate_point(point)?;
    const NEED: &str = "ベストには前あきの持ち出しが要ります（持ち出しを入れてください）";
    let (edge, neck, hem) = {
        let Some(o) = outline::body_outline(front, Role::Stitch) else {
            return Err(err("front_extension", "前身頃の線が足りません"));
        };
        (
            geom::control_points(o.center),
            geom::control_points(o.neck),
            geom::control_points(o.hem),
        )
    };
    if edge.len() != 3 || neck.len() != 3 || hem.len() < 3 || edge[0].0 >= edge[2].0 {
        return Err(err("front_extension", NEED));
    }
    let (cf, snp) = (edge[2], neck[2]);
    if snp.0 <= cf.0 + 1.0 || snp.1 <= cf.1 {
        return Err(err("front_extension", "衿ぐりの線が思った形ではありません"));
    }
    // V の線（首の横 → 衿ぐりの前中心）を前端まで延ばした点
    let ext = cf.0 - edge[0].0;
    let vy = cf.1 - ext * (snp.1 - cf.1) / (snp.0 - cf.0);
    let rise = POINT_CUT * point;
    let cb = hem[hem.len() - 2];
    let out = VestFront {
        v_stop: (edge[0].0, vy),
        edge_bottom: (edge[0].0, edge[0].1 - point + rise),
        point: (cb.0, cb.1 - point),
    };
    if out.v_stop.1 - BUTTON_BELOW_V < out.edge_bottom.1 + BUTTON_ABOVE_EDGE + BUTTON_PITCH_MIN {
        return Err(err(
            "below_waist",
            "前端が短すぎて、ベストの前あきを作れません（丈を長くしてください）",
        ));
    }
    let mut work = front.clone();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let idx: Vec<usize> = work
            .paths
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == role)
            .map(|(k, _)| k)
            .take(6)
            .collect();
        let [ke, _, _, _, _, kh] = idx[..] else {
            return Err(err("front_extension", "前身頃の線が足りません"));
        };
        let mut e = geom::control_points(&work.paths[ke]);
        let mut h = geom::control_points(&work.paths[kh]);
        let n = h.len();
        if e.len() != 3 || n < 3 {
            return Err(err("front_extension", NEED));
        }
        e[0].1 += rise - point;
        e[1].1 = vy;
        h[n - 2].1 -= point;
        h[n - 1].1 += rise - point;
        work.paths[ke] = poly(role, &e);
        work.paths[kh] = poly(role, &h);
    }
    // 裾の前中心の合印（前中心から 5 mm 上へ）をとがりの先へ
    for p in work.paths.iter_mut().filter(|p| p.role == Role::Notch) {
        let c = geom::control_points(p);
        if c.len() == 2
            && (c[0].0 - cb.0).abs() < 1e-6
            && (c[0].1 - cb.1).abs() < 1e-6
            && (c[1].0 - cb.0).abs() < 1e-6
        {
            *p = poly(
                Role::Notch,
                &[(c[0].0, c[0].1 - point), (c[1].0, c[1].1 - point)],
            );
        }
    }
    if geom::self_intersects(&geom::contour(&work, Role::Stitch, geom::PER)) {
        return Err(err(
            "vest_point",
            "前端の線が身頃の線と交わります（丈かとがりを確かめてください）",
        ));
    }
    *front = work;
    Ok(out)
}

/// ボタンの高さ（上から、前身頃の座標）。`n` 個を、V あき止まりの下から前端の裾の上までに等分する。
/// 間隔が `BUTTON_PITCH_MIN` より狭くなる数は None。
pub fn button_heights(v: &VestFront, n: usize) -> Option<Vec<f64>> {
    let (top, low) = (
        v.v_stop.1 - BUTTON_BELOW_V,
        v.edge_bottom.1 + BUTTON_ABOVE_EDGE,
    );
    if n < 2 || (top - low) / ((n - 1) as f64) < BUTTON_PITCH_MIN {
        return None;
    }
    Some(
        (0..n)
            .map(|k| top - (top - low) * k as f64 / (n - 1) as f64)
            .collect(),
    )
}

#[cfg(test)]
#[path = "vest_tests.rs"]
mod tests;
