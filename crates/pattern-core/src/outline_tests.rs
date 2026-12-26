use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block_opening};
use crate::expr::Expr;
use crate::facing::front_long_facing;
use crate::model::Pt;

fn pts_mut(p: &mut Path) -> &mut Vec<Pt> {
    match &mut p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

/// 役割 `role` の `slot` 本目の線の、点 `i` と `i + 1` の間に点 `q` を足す。
fn insert(piece: &mut Piece, role: Role, slot: usize, i: usize, q: P) {
    let p = piece
        .paths
        .iter_mut()
        .filter(|p| p.role == role)
        .nth(slot)
        .unwrap();
    pts_mut(p).insert(
        i + 1,
        Pt {
            x: Expr::mm(q.0),
            y: Expr::mm(q.1),
        },
    );
}

fn mid(a: P, b: P) -> P {
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

/// 前端線（出来上がり線と縫い代の元線）の縦の辺と上の辺に、同じ直線上の点を 1 つずつ足す（形は同じ、点は 3 → 5）。
fn more_edge_points(front: &Piece) -> Piece {
    let mut f = front.clone();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let e = geom::control_points(body_outline(front, role).unwrap().center);
        assert_eq!(e.len(), 3);
        insert(&mut f, role, 0, 1, mid(e[1], e[2]));
        insert(&mut f, role, 0, 0, mid(e[0], e[1]));
    }
    f
}

/// 衿ぐり（通過点 3 個）に、曲線の上の点を 1 つ足す（通過点 4 個 = 袖ぐりと同じ数になる）。
fn four_point_neck(front: &Piece) -> Piece {
    let mut f = front.clone();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let n = body_outline(front, role).unwrap().neck;
        let on = geom::sample(n, 8)[4];
        insert(&mut f, role, 1, 0, on);
    }
    f
}

fn jacket_like() -> BodiceMeasurements {
    BodiceMeasurements {
        below_waist: 200.0,
        top_hem: 40.0,
        ..Default::default()
    }
}

#[test]
fn outline_names_follow_the_bodice_order() {
    let m = jacket_like();
    for ext in [0.0, 20.0] {
        let body = bodice_block_opening(&m, 0.0, 0.0, ext, 4, 0.0).unwrap();
        for (k, p) in body.iter().enumerate() {
            for (role, base) in [(Role::Stitch, 0), (Role::AllowanceBase, 6)] {
                let o = body_outline(p, role).unwrap();
                let got = [o.center, o.neck, o.shoulder, o.armhole, o.side, o.hem];
                for (i, q) in got.iter().enumerate() {
                    assert!(std::ptr::eq(*q, &p.paths[base + i]), "{} {i}", p.name);
                }
                // つながっている: 中心の終わり = 衿ぐりの始まり、…、脇の終わり = 裾の始まり
                for w in got.windows(2) {
                    let (a, b) = (geom::control_points(w[0]), geom::control_points(w[1]));
                    let (a, b) = (a[a.len() - 1], b[0]);
                    assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-9, "{}", p.name);
                }
                let fe = front_edge(&o);
                assert_eq!(fe.is_some(), k == 0 && ext > 0.0, "{} {ext}", p.name);
                if let Some(fe) = fe {
                    assert!((fe.bottom().0 + ext).abs() < 1e-9);
                    assert!((fe.min_x() + ext).abs() < 1e-9);
                    assert!(fe.neck_center().0.abs() < 1e-9);
                    assert!(fe.hem_center.0.abs() < 1e-9);
                    assert!((fe.hem_center.1 - fe.bottom().1).abs() < 1e-9);
                    assert!(fe.hem_side.0 > 100.0);
                }
            }
            assert!(std::ptr::eq(armhole_path(p).unwrap(), &p.paths[3]));
            let legacy = geom::stitch_spline_lengths(p, 4);
            assert_eq!(legacy.len(), 1);
            assert_eq!(armhole_length(p), Some(legacy[0]));
        }
    }
    // 線が 6 本ないパーツ
    let mut short = bodice_block_opening(&m, 0.0, 0.0, 20.0, 4, 0.0)
        .unwrap()
        .remove(0);
    short.paths.retain(|p| p.role != Role::AllowanceBase);
    assert!(body_outline(&short, Role::AllowanceBase).is_none());
    assert!(body_outline(&short, Role::Stitch).is_some());
}

#[test]
fn long_facing_is_the_same_with_more_points_on_the_front_edge() {
    // テーラードカラーの下準備（193）: 前端線の点が増えても、前見返しは同じ形（前端線は身頃の点をそのまま写す）
    let m = jacket_like();
    for ext in [15.0, 20.0, 30.0] {
        let front = bodice_block_opening(&m, 0.0, 0.0, ext, 4, 0.0)
            .unwrap()
            .remove(0);
        let more = more_edge_points(&front);
        // 形は同じ
        let ring = |p: &Piece| geom::contour(p, Role::Stitch, geom::PER);
        assert!((geom::signed_area(&ring(&front)) - geom::signed_area(&ring(&more))).abs() < 1e-6);
        let a = front_long_facing(&m, 50.0, 0.0, &front, -400.0).unwrap();
        let mut b = front_long_facing(&m, 50.0, 0.0, &more, -400.0).unwrap();
        for role in [Role::Stitch, Role::AllowanceBase] {
            let o = long_facing_outline(&b, role).unwrap();
            assert_eq!(geom::control_points(o.edge).len(), 5);
        }
        // 足した点（前端線の 1 番目と 3 番目）を除くと、点の座標まで同じ
        for p in b.paths.iter_mut().filter(|p| p.role != Role::Notch) {
            let v = pts_mut(p);
            if v.len() == 5
                && (v[0].x.value + ext).abs() < 1e-9
                && (v[1].x.value + ext).abs() < 1e-9
            {
                v.remove(3);
                v.remove(1);
            }
        }
        assert_eq!(a, b, "ext {ext}");
    }
}

#[test]
fn armhole_is_found_by_name_when_the_neck_has_four_points() {
    let m = jacket_like();
    let front = bodice_block_opening(&m, 0.0, 0.0, 20.0, 4, 0.0)
        .unwrap()
        .remove(0);
    let odd = more_edge_points(&four_point_neck(&front));
    // 点の数で探すと衿ぐりと袖ぐりの 2 本が当たる
    assert_eq!(geom::stitch_spline_lengths(&odd, 4).len(), 2);
    assert!(std::ptr::eq(armhole_path(&odd).unwrap(), &odd.paths[3]));
    assert_eq!(armhole_length(&odd), armhole_length(&front));
    assert_eq!(
        geom::control_points(armhole_path(&odd).unwrap()),
        geom::control_points(armhole_path(&front).unwrap())
    );
    // 前見返しも作れる: 衿ぐりは身頃の点をそのまま写し、縦線と裾は元と同じ
    let a = front_long_facing(&m, 50.0, 0.0, &front, -400.0).unwrap();
    let b = front_long_facing(&m, 50.0, 0.0, &odd, -400.0).unwrap();
    let (oa, ob) = (
        long_facing_outline(&a, Role::Stitch).unwrap(),
        long_facing_outline(&b, Role::Stitch).unwrap(),
    );
    assert_eq!(geom::control_points(ob.neck).len(), 4);
    assert_eq!(geom::control_points(ob.edge).len(), 5);
    assert_eq!(oa.drop, ob.drop);
    assert_eq!(oa.hem, ob.hem);
    assert_eq!(oa.shoulder, ob.shoulder);
}

#[test]
fn front_edge_needs_an_extension() {
    let m = jacket_like();
    let front = bodice_block_opening(&m, 0.0, 0.0, 0.0, 4, 0.0)
        .unwrap()
        .remove(0);
    let e = front_long_facing(&m, 50.0, 0.0, &front, -400.0).unwrap_err();
    assert_eq!(e.0, "facing_width");
    assert!(e.1.contains("前あきの身頃ではありません"), "{}", e.1);
}

#[test]
fn hem_side_is_the_far_end_unless_the_hem_curves_up_at_the_side() {
    // まっすぐな裾（途中の点も同じ直線の上）: 脇側の端
    let straight = [
        (300.0, 0.0),
        (200.0, -5.0),
        (100.0, -10.0),
        (0.0, -15.0),
        (-20.0, -15.0),
    ];
    assert_eq!(hem_side_of(&straight), (300.0, 0.0));
    assert_eq!(
        hem_side_of(&[(300.0, 0.0), (0.0, -15.0), (-20.0, -15.0)]),
        (300.0, 0.0)
    );
    // 脇でカーブして上がる裾（コートの裾広がり）: 前中心のとなりの点
    let curved = [
        (360.0, 8.0),
        (300.0, 1.0),
        (240.0, -3.0),
        (0.0, -15.0),
        (-20.0, -15.0),
    ];
    assert_eq!(hem_side_of(&curved), (240.0, -3.0));
}
