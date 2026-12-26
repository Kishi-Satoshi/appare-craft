//! 身頃の輪郭の線を、役割の名前で引く。
//!
//! 身頃（`bodice::piece`）の出来上がり線と縫い代の元線は、どちらも 6 本がこの順に並ぶ:
//! 中心（前あきでは前端）→ 衿ぐり → 肩 → 袖ぐり → 脇 → 裾（ウエスト）。
//! 使う側は「何本目か」「点がいくつか」を自分で数えず、ここの名前で引く。前端・衿ぐりの点の数が変わっても
//! （ラペルなど）、ここを通した所は同じ線を指す。

use crate::geom::{self, P};
use crate::model::{Curve, Path, Piece, Role};

/// 身頃の輪郭の 6 本。
#[derive(Debug, Clone, Copy)]
pub struct BodyOutline<'a> {
    /// 中心の線（下 → 上）。前あきの前身頃では前端線（前端の裾 → … → 衿ぐりの前中心）。
    pub center: &'a Path,
    /// 衿ぐり（中心 → 首の横）。
    pub neck: &'a Path,
    /// 肩線（首の横 → 肩先）。
    pub shoulder: &'a Path,
    /// 袖ぐり（肩先 → 脇の上）。
    pub armhole: &'a Path,
    /// 脇線（脇の上 → 裾）。
    pub side: &'a Path,
    /// 裾（ウエスト）の線（脇 → … → 中心。前あきでは最後が前端）。
    pub hem: &'a Path,
}

/// 役割 `role`（出来上がり線か縫い代の元線）の輪郭。6 本そろっていなければ None。
pub fn body_outline(piece: &Piece, role: Role) -> Option<BodyOutline<'_>> {
    let mut it = piece.paths.iter().filter(|p| p.role == role);
    Some(BodyOutline {
        center: it.next()?,
        neck: it.next()?,
        shoulder: it.next()?,
        armhole: it.next()?,
        side: it.next()?,
        hem: it.next()?,
    })
}

/// 前あきの前身頃の前端まわりの点（数値）。
#[derive(Debug, Clone, PartialEq)]
pub struct FrontEdge {
    /// 前端線の点: 前端の裾 → … → 衿ぐりの前中心。3 点以上（点の数は決めない）。
    pub pts: Vec<P>,
    /// 裾（丈を伸ばさないときはウエスト）の前中心の点。
    pub hem_center: P,
    /// 裾の線の、前中心から脇へ向かう直線の脇側の点（`hem_side_of`。ふつうは裾の線の脇側の端）。
    pub hem_side: P,
}

impl FrontEdge {
    /// 前端の裾の点。
    pub fn bottom(&self) -> P {
        self.pts[0]
    }

    /// 衿ぐりの前中心の点（前端線の終わり = 衿ぐりの始まり）。
    pub fn neck_center(&self) -> P {
        self.pts[self.pts.len() - 1]
    }

    /// いちばん外（左）の x。
    pub fn min_x(&self) -> f64 {
        self.pts.iter().map(|q| q.0).fold(f64::MAX, f64::min)
    }
}

/// 前あきの前身頃の前端。前あきでない（中心の線が 2 点、または前端が前中心の外に出ていない）なら None。
/// ラペルつきの前身頃（`lapel::tailored_front`）は前端線の終わりが前中心ではなく衿の終わりなので、
/// 見返し（`facing::front_long_facing_lapel`）は `Lapel` を受け取って前端を自分で組む。
pub fn front_edge(o: &BodyOutline<'_>) -> Option<FrontEdge> {
    let pts = geom::control_points(o.center);
    let hem = geom::control_points(o.hem);
    if pts.len() < 3 || hem.len() < 3 || pts[0].0 >= pts[pts.len() - 1].0 {
        return None;
    }
    Some(FrontEdge {
        pts,
        hem_center: hem[hem.len() - 2],
        hem_side: hem_side_of(&hem),
    })
}

/// 前あきの身頃の裾の線（脇 → … → 前中心 → 前端）の、前中心から脇へ向かう直線の脇側の点。
/// ふつうは裾の線の脇側の端（途中の点も同じ直線の上）。コートの裾広がり（`bodice::flare_hem`）では脇の端が
/// 直線から外れてカーブで上がるので、前中心のとなりの点（カーブの終わり。直線の上）を返す。
pub fn hem_side_of(hem: &[P]) -> P {
    let n = hem.len();
    if n < 4 {
        return hem[0];
    }
    let (c, near, far) = (hem[n - 2], hem[n - 3], hem[0]);
    let cross = (near.0 - c.0) * (far.1 - c.1) - (near.1 - c.1) * (far.0 - c.0);
    let len = (far.0 - c.0).hypot(far.1 - c.1).max(1e-9);
    if (cross / len).abs() < 1e-6 {
        far
    } else {
        near
    }
}

fn is_spline_of(p: &Path, n: usize) -> bool {
    matches!(&p.curve, Curve::Spline { pts } if pts.len() == n)
}

/// 袖ぐりの線。輪郭の「袖ぐり」が通過点 4 個のスプラインならそれ（衿ぐりの点の数に左右されない）。
/// 輪郭の形が違うパーツ（ヨークで切った身頃など）では、これまでどおり通過点 4 個の最初のスプライン。
pub fn armhole_path(piece: &Piece) -> Option<&Path> {
    body_outline(piece, Role::Stitch)
        .map(|o| o.armhole)
        .filter(|p| is_spline_of(p, 4))
        .or_else(|| {
            piece
                .paths
                .iter()
                .find(|p| p.role == Role::Stitch && is_spline_of(p, 4))
        })
}

/// 輪郭の「袖ぐり」の長さ（細かく取る）。輪郭の袖ぐりが通過点 4 個のスプラインでなければ None
/// （使う側は `geom::stitch_spline_lengths` で探す）。
pub fn armhole_length(piece: &Piece) -> Option<f64> {
    body_outline(piece, Role::Stitch)
        .map(|o| o.armhole)
        .filter(|p| is_spline_of(p, 4))
        .map(|p| geom::length(&geom::sample(p, 200)))
}

/// 前あきの長い前見返し（`facing::front_long_facing`）の輪郭の 6 本。
#[derive(Debug, Clone, Copy)]
pub struct LongFacingOutline<'a> {
    /// 前端線（身頃の前端と同じ）。
    pub edge: &'a Path,
    /// 衿ぐり（身頃と同じ）。
    pub neck: &'a Path,
    /// 肩線（首の横 → 見返しの幅）。
    pub shoulder: &'a Path,
    /// 内側の曲線（肩 → 縦線の上）。
    pub inner: &'a Path,
    /// 内側の縦線（上 → 裾）。
    pub drop: &'a Path,
    /// 裾（縦線の下 → 前中心 → 前端）。
    pub hem: &'a Path,
}

/// 長い前見返しの輪郭。6 本そろっていなければ None。
pub fn long_facing_outline(piece: &Piece, role: Role) -> Option<LongFacingOutline<'_>> {
    let mut it = piece.paths.iter().filter(|p| p.role == role);
    Some(LongFacingOutline {
        edge: it.next()?,
        neck: it.next()?,
        shoulder: it.next()?,
        inner: it.next()?,
        drop: it.next()?,
        hem: it.next()?,
    })
}

#[cfg(test)]
#[path = "outline_tests.rs"]
mod tests;
