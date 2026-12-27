use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block_opening, neck_v_max};
use crate::facing::front_long_facing;
use crate::lapel;

fn vest_m() -> BodiceMeasurements {
    let mut m = BodiceMeasurements {
        bust_ease: 80.0,
        waist_ease: 60.0,
        below_waist: 100.0,
        ..BodiceMeasurements::default()
    };
    m.top_hem = m.seam_allowance;
    m.neck_v = neck_v_max(&m);
    m
}

fn front(m: &BodiceMeasurements) -> Piece {
    bodice_block_opening(m, -20.0, 20.0, 15.0, 2, 0.0).unwrap()[0].clone()
}

#[test]
fn v_line_runs_straight_from_the_neck_point_to_the_front_edge() {
    let m = vest_m();
    let plain = front(&m);
    let mut f = plain.clone();
    let v = vest_front(&mut f, POINT).unwrap();
    for role in [Role::Stitch, Role::AllowanceBase] {
        assert_eq!(f.paths.iter().filter(|p| p.role == role).count(), 6);
    }
    let o = outline::body_outline(&f, Role::Stitch).unwrap();
    let (e, n) = (geom::control_points(o.center), geom::control_points(o.neck));
    assert_eq!(e.len(), 3);
    assert_eq!(e[1], v.v_stop);
    assert_eq!(e[2], n[0]);
    // 首の横・衿ぐりの前中心・V あき止まりは一直線
    let (snp, cf, s) = (n[2], n[0], v.v_stop);
    let cross = (cf.0 - snp.0) * (s.1 - snp.1) - (cf.1 - snp.1) * (s.0 - snp.0);
    assert!(cross.abs() < 1e-6, "{cross}");
    assert!((s.0 + 15.0).abs() < 1e-9 && s.1 < cf.1);
    // 胸の線の少し下で止まる（前中心は胸の線の 3 cm 上）
    let yc = m.back_length - m.bust / 4.0;
    assert!((cf.1 - yc - 30.0).abs() < 1e-6);
    assert!(s.1 < yc && s.1 > yc - 60.0, "{} {yc}", s.1);
    // 前あきの前端として読める（見返し・裏地が使う）
    assert!(outline::front_edge(&o).is_some());
    // 袖ぐり・肩・脇は変えない
    let p = outline::body_outline(&plain, Role::Stitch).unwrap();
    for (a, b) in [
        (o.shoulder, p.shoulder),
        (o.armhole, p.armhole),
        (o.side, p.side),
    ] {
        assert_eq!(geom::control_points(a), geom::control_points(b));
    }
}

#[test]
fn hem_points_at_the_center_front() {
    let m = vest_m();
    let plain = front(&m);
    let mut f = plain.clone();
    let v = vest_front(&mut f, 40.0).unwrap();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let (o, p) = (
            outline::body_outline(&f, role).unwrap(),
            outline::body_outline(&plain, role).unwrap(),
        );
        let (h, h0) = (geom::control_points(o.hem), geom::control_points(p.hem));
        let n = h.len();
        assert_eq!(h[0], h0[0], "脇の裾はそのまま");
        assert!((h[n - 2].1 - (h0[n - 2].1 - 40.0)).abs() < 1e-9);
        assert!((h[n - 1].1 - (h0[n - 1].1 - 40.0 + 30.0)).abs() < 1e-9);
        assert_eq!(geom::control_points(o.center)[0], h[n - 1]);
    }
    let o = outline::body_outline(&f, Role::Stitch).unwrap();
    let h = geom::control_points(o.hem);
    assert_eq!(h[h.len() - 2], v.point);
    assert_eq!(h[h.len() - 1], v.edge_bottom);
    // いちばん低い点は前中心
    let low = geom::contour(&f, Role::Stitch, geom::PER)
        .iter()
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    assert!((low - v.point.1).abs() < 1e-9);
    // 裾の前中心の合印も付いてくる
    assert!(f.paths.iter().any(|p| {
        let c = geom::control_points(p);
        p.role == Role::Notch && c.len() == 2 && c[0] == v.point && c[1] == (0.0, v.point.1 + 5.0)
    }));
    // とがり 0 は裾をそのまま（V あきだけ）
    let mut g = plain.clone();
    let w = vest_front(&mut g, 0.0).unwrap();
    let (o, p) = (
        outline::body_outline(&g, Role::Stitch).unwrap(),
        outline::body_outline(&plain, Role::Stitch).unwrap(),
    );
    assert_eq!(geom::control_points(o.hem), geom::control_points(p.hem));
    assert_eq!(w.edge_bottom.1, w.point.1);
}

#[test]
fn buttons_are_spread_between_the_v_stop_and_the_edge_bottom() {
    let m = vest_m();
    let mut f = front(&m);
    let v = vest_front(&mut f, POINT).unwrap();
    let ys = button_heights(&v, 5).unwrap();
    assert_eq!(ys.len(), 5);
    assert!((ys[0] - (v.v_stop.1 - BUTTON_BELOW_V)).abs() < 1e-9);
    assert!((ys[4] - (v.edge_bottom.1 + BUTTON_ABOVE_EDGE)).abs() < 1e-9);
    let pitch: Vec<f64> = ys.windows(2).map(|w| w[0] - w[1]).collect();
    assert!(
        pitch
            .iter()
            .all(|p| (p - pitch[0]).abs() < 1e-9 && *p >= BUTTON_PITCH_MIN)
    );
    assert!(lapel::set_buttons(&mut f, &ys));
    assert!(button_heights(&v, 1).is_none());
    assert!(button_heights(&v, 40).is_none());
}

#[test]
fn rejects_bad_input_without_changing_the_piece() {
    let m = vest_m();
    let mut f = front(&m);
    let before = f.clone();
    for p in [5.0, 81.0, -10.0, f64::NAN] {
        assert_eq!(vest_front(&mut f, p).unwrap_err().0, "vest_point");
        assert_eq!(f, before);
    }
    // 前あきなしの身頃
    let mut g = bodice_block_opening(&m, 0.0, 0.0, 0.0, 0, 0.0).unwrap()[0].clone();
    assert_eq!(vest_front(&mut g, POINT).unwrap_err().0, "front_extension");
}

#[test]
fn long_facing_follows_the_vest_front() {
    let m = vest_m();
    let mut f = front(&m);
    let v = vest_front(&mut f, POINT).unwrap();
    let fac = front_long_facing(&m, 50.0, 20.0, &f, -400.0).unwrap();
    let (g, o) = (
        outline::long_facing_outline(&fac, Role::Stitch).unwrap(),
        outline::body_outline(&f, Role::Stitch).unwrap(),
    );
    let (ge, fe) = (geom::control_points(g.edge), geom::control_points(o.center));
    assert_eq!(ge.len(), fe.len());
    let dy = ge[0].1 - fe[0].1;
    for (a, b) in ge.iter().zip(&fe) {
        assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1 - dy).abs() < 1e-9);
    }
    // 見返しの裾も とがりの先 → 前端の裾
    let gh = geom::control_points(g.hem);
    assert!((gh[1].1 - dy - v.point.1).abs() < 1e-9);
    assert!((gh[2].1 - dy - v.edge_bottom.1).abs() < 1e-9);
}
