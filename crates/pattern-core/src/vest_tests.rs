use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block_opening};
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
    m
}

fn spec(m: &BodiceMeasurements, point: f64) -> VestSpec {
    VestSpec {
        point,
        v_height: V_HEIGHT,
        chest_y: m.back_length - m.bust / 4.0,
    }
}

fn front(m: &BodiceMeasurements) -> Piece {
    bodice_block_opening(m, -20.0, 20.0, 15.0, 2, 0.0).unwrap()[0].clone()
}

#[test]
fn v_line_runs_straight_from_the_neck_point_to_the_front_edge() {
    let m = vest_m();
    let plain = front(&m);
    let mut f = plain.clone();
    let v = vest_front(&mut f, &spec(&m, POINT)).unwrap();
    for role in [Role::Stitch, Role::AllowanceBase] {
        assert_eq!(f.paths.iter().filter(|p| p.role == role).count(), 6);
    }
    let o = outline::body_outline(&f, Role::Stitch).unwrap();
    let (e, n) = (geom::control_points(o.center), geom::control_points(o.neck));
    assert_eq!(e.len(), 3);
    assert_eq!(e[1], v.v_stop);
    assert_eq!(e[2], n[0]);
    // 首の横・衿ぐりの通過点・衿ぐりの前中心・V あき止まりは一直線
    let (snp, cf, s) = (n[2], n[0], v.v_stop);
    for q in [cf, n[1]] {
        let cross = (q.0 - snp.0) * (s.1 - snp.1) - (q.1 - snp.1) * (s.0 - snp.0);
        assert!(cross.abs() < 1e-6, "{cross}");
    }
    assert!((s.0 + 15.0).abs() < 1e-9 && s.1 < cf.1 && cf.0 == 0.0);
    // V あき止まりはウエストの線から 10 cm 上（胸の線より下）。首の横は身頃原型のまま
    let yc = m.back_length - m.bust / 4.0;
    assert_eq!(s.1, V_HEIGHT);
    assert!(s.1 < yc - 50.0 && cf.1 < yc, "{} {} {yc}", s.1, cf.1);
    let pn = geom::control_points(outline::body_outline(&plain, Role::Stitch).unwrap().neck);
    assert_eq!(snp, pn[2]);
    // 衿ぐりの前中心の合印は V の線の上へ移る（もとの丸首の前中心には残らない）
    let at = |y: f64| {
        f.paths.iter().any(|p| {
            let c = geom::control_points(p);
            p.role == Role::Notch && c.len() == 2 && c[0] == (0.0, y) && c[1] == (0.0, y - 5.0)
        })
    };
    assert!(at(cf.1) && !at(pn[0].1));
    // 縫い代の元線も同じ形
    let a = outline::body_outline(&f, Role::AllowanceBase).unwrap();
    assert_eq!(geom::control_points(a.neck), n);
    assert_eq!(geom::control_points(a.center), e);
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
    let v = vest_front(&mut f, &spec(&m, 40.0)).unwrap();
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
    let w = vest_front(&mut g, &spec(&m, 0.0)).unwrap();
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
    let v = vest_front(&mut f, &spec(&m, POINT)).unwrap();
    let ys = button_heights(&v, 5).unwrap();
    assert_eq!(ys.len(), 5);
    // 1 個目は V あき止まりの高さ（W-15）
    assert_eq!(BUTTON_BELOW_V, 0.0);
    assert!((ys[0] - v.v_stop.1).abs() < 1e-9);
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
        assert_eq!(
            vest_front(&mut f, &spec(&m, p)).unwrap_err().0,
            "vest_point"
        );
        assert_eq!(f, before);
    }
    // V あき止まりの高さ: 4 cm から胸の線まで
    let yc = m.back_length - m.bust / 4.0;
    for vh in [39.0, yc + 0.5, -10.0, f64::NAN, f64::INFINITY] {
        let e = vest_front(
            &mut f,
            &VestSpec {
                v_height: vh,
                ..spec(&m, POINT)
            },
        )
        .unwrap_err();
        assert_eq!(e.0, "vest_v", "{vh}");
        assert!(e.1.contains("4〜"), "{}", e.1);
        assert_eq!(f, before);
    }
    // 低い V あき止まりで前端が短すぎるとき
    let e = vest_front(
        &mut f,
        &VestSpec {
            v_height: 40.0,
            ..spec(&m, 0.0)
        },
    );
    assert!(e.is_ok());
    let mut short = BodiceMeasurements {
        below_waist: 50.0,
        ..vest_m()
    };
    short.top_hem = short.seam_allowance;
    let mut g = front(&short);
    // 丈 5 cm・とがり 0 でも、ボタン 2 個分（3.5 cm）は取れる。胸の線が低すぎるときは理由を出す
    assert!(
        vest_front(
            &mut g,
            &VestSpec {
                v_height: 40.0,
                ..spec(&short, 0.0)
            }
        )
        .is_ok()
    );
    let mut g = front(&short);
    let e = vest_front(
        &mut g,
        &VestSpec {
            chest_y: 30.0,
            ..spec(&short, 0.0)
        },
    )
    .unwrap_err();
    assert_eq!(e.0, "vest_v");
    assert!(e.1.contains("背丈"), "{}", e.1);
    // 前あきなしの身頃
    let mut g = bodice_block_opening(&m, 0.0, 0.0, 0.0, 0, 0.0).unwrap()[0].clone();
    assert_eq!(
        vest_front(&mut g, &spec(&m, POINT)).unwrap_err().0,
        "front_extension"
    );
}

#[test]
fn long_facing_follows_the_vest_front() {
    let m = vest_m();
    let mut f = front(&m);
    let v = vest_front(&mut f, &spec(&m, POINT)).unwrap();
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

#[test]
fn v_stop_height_moves_only_the_neckline_and_the_front_edge() {
    let m = vest_m();
    let yc = m.back_length - m.bust / 4.0;
    let mut a = front(&m);
    let va = vest_front(&mut a, &spec(&m, POINT)).unwrap();
    for vh in [V_HEIGHT_MIN, 60.0, 150.0, yc] {
        let mut b = front(&m);
        let vb = vest_front(
            &mut b,
            &VestSpec {
                v_height: vh,
                ..spec(&m, POINT)
            },
        )
        .unwrap();
        assert_eq!(vb.v_stop, (va.v_stop.0, vh));
        assert_eq!((vb.edge_bottom, vb.point), (va.edge_bottom, va.point));
        let (oa, ob) = (
            outline::body_outline(&a, Role::Stitch).unwrap(),
            outline::body_outline(&b, Role::Stitch).unwrap(),
        );
        for (x, y) in [
            (oa.shoulder, ob.shoulder),
            (oa.armhole, ob.armhole),
            (oa.side, ob.side),
            (oa.hem, ob.hem),
        ] {
            assert_eq!(geom::control_points(x), geom::control_points(y));
        }
        assert!(!geom::self_intersects(&geom::contour(
            &b,
            Role::Stitch,
            geom::PER
        )));
        // ボタンは V あき止まりから
        let ys = button_heights(&vb, 2).unwrap();
        assert_eq!(ys[0], vh);
    }
}

#[test]
fn back_belt_makes_a_tongue_and_a_buckle_strap() {
    let b = back_belt(100.0, 0.0, -500.0, 120.0, false).unwrap();
    assert_eq!(b.len(), 2);
    assert_eq!(
        (b[0].name.as_str(), b[1].name.as_str()),
        ("VestBeltTongue", "VestBeltBuckle")
    );
    let bb = |p: &Piece| {
        geom::contour(p, Role::Stitch, geom::PER)
            .iter()
            .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
                (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
            })
    };
    let (t, k) = (bb(&b[0]), bb(&b[1]));
    // 剣先の側は後ろ中心を 6 cm 越え、尾錠の側は 3 cm 手前で止めて 3 cm 折り返す。幅は二つ折りで 2 cm
    assert_eq!(belt_lengths(100.0), (180.0, 120.0));
    assert!((t.2 - t.0 - 180.0).abs() < 1e-9 && (k.2 - k.0 - 120.0).abs() < 1e-9);
    for r in [t, k] {
        assert!((r.3 - r.1 - 2.0 * BELT_WIDTH).abs() < 1e-9 && (r.3 + 500.0).abs() < 1e-9);
    }
    assert!((k.0 - t.2 - 120.0).abs() < 1e-9);
    for p in &b {
        assert_eq!(
            geom::contour(p, Role::Stitch, geom::PER),
            geom::contour(p, Role::AllowanceBase, geom::PER)
        );
        assert_eq!(p.paths.iter().filter(|q| q.role == Role::Grain).count(), 1);
        assert!(!p.labels[0].text_en.contains(LINING_CLOTH_TAG));
        assert!(p.labels[0].text_ja.contains("（1 枚"));
    }
    // 折り山の合印 2 つ・縫い止めの合印 1 つ。尾錠の側は折り返しの合印も
    let notches = |p: &Piece| p.paths.iter().filter(|q| q.role == Role::Notch).count();
    assert_eq!((notches(&b[0]), notches(&b[1])), (3, 4));
    // 裏地の布で裁つときはラベルに書く
    for p in back_belt(100.0, 0.0, 0.0, 120.0, true).unwrap() {
        assert!(p.labels[0].text_en.ends_with("(LINING CLOTH)"));
        assert!(p.labels[0].text_ja.contains("裏地の布で 1 枚"));
    }
    for r in [59.0, 0.0, -5.0, f64::NAN] {
        assert_eq!(
            back_belt(r, 0.0, 0.0, 120.0, false).unwrap_err().0,
            "vest_belt"
        );
    }
}

#[test]
fn belt_mark_is_an_open_box_toward_the_side() {
    let c = geom::control_points(&belt_mark(100.0, 0.0, 1.0));
    assert_eq!(
        c,
        vec![(120.0, 10.0), (100.0, 10.0), (100.0, -10.0), (120.0, -10.0)]
    );
    let c = geom::control_points(&belt_mark(100.0, 5.0, -1.0));
    assert_eq!(c[0], (80.0, 15.0));
    assert_eq!(c[3], (80.0, -5.0));
}
