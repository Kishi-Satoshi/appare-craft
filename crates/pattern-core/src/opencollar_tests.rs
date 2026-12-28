use super::*;

fn len(p: &Path) -> f64 {
    geom::length(&geom::sample(p, 60))
}

#[test]
fn open_collar_attach_line_matches_the_neckline_to_center_front() {
    for (bn, fnk) in [(70.0, 110.0), (80.0, 130.0), (60.0, 90.0), (100.0, 170.0)] {
        for (s, f, pl) in [(30.0, 45.0, 70.0), (25.0, 35.0, 50.0), (40.0, 70.0, 100.0)] {
            let o = OpenCollarOptions {
                stand: s,
                fall: f,
                point_length: pl,
            };
            let c =
                open_collar(&o, bn, fnk, 0.0, 0.0).unwrap_or_else(|e| panic!("{bn} {s}: {e:?}"));
            assert_eq!(c.name, "OpenCollar");
            // 付け線は後ろ中心から前中心まで（持ち出しには付かない）
            assert!((len(&c.paths[0]) / 2.0 - (bn + fnk)).abs() < 1.0);
            assert!((attach_half(&c).unwrap() - (bn + fnk)).abs() < 1.0);
            // 前の端の長さ = 衿先の長さ、左右同じ
            assert!((len(&c.paths[1]) - pl).abs() < 1e-6);
            assert!((len(&c.paths[3]) - pl).abs() < 1e-6);
            let ring = geom::contour(&c, Role::Stitch, geom::PER);
            assert!(!geom::self_intersects(&ring));
            // 左右対称で、後ろ中心の幅は 衿腰 + 衿幅
            let (lo, hi) = ring
                .iter()
                .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
            assert!((lo + hi).abs() < 1e-6);
            let out = geom::control_points(&c.paths[2]);
            assert!((out[2].0).abs() < 1e-9 && (out[2].1 - (s + f)).abs() < 1e-9);
            // 付け線は前中心で RISE 上がる
            let at = geom::control_points(&c.paths[0]);
            assert!((at[4].1 - RISE).abs() < 1e-9 && at[2] == (0.0, 0.0));
            // 点の数は寸法で変わらない（グレーディング）
            let counts: Vec<usize> = c
                .paths
                .iter()
                .map(|p| geom::control_points(p).len())
                .collect();
            assert_eq!(&counts[..4], &[5, 2, 5, 2]);
            // 合印 3 つ（後ろ中心・左右の肩）と地の目
            assert_eq!(c.paths.iter().filter(|p| p.role == Role::Notch).count(), 3);
            assert_eq!(c.paths.iter().filter(|p| p.role == Role::Grain).count(), 1);
        }
    }
}

#[test]
fn open_collar_moves_with_dx_and_top() {
    let o = OpenCollarOptions::default();
    let a = open_collar(&o, 80.0, 130.0, 0.0, 0.0).unwrap();
    let b = open_collar(&o, 80.0, 130.0, 500.0, 380.0).unwrap();
    for (p, q) in a.paths.iter().zip(&b.paths) {
        for (x, y) in geom::control_points(p).iter().zip(geom::control_points(q)) {
            assert!((x.0 + 500.0 - y.0).abs() < 1e-9 && (x.1 + 380.0 - y.1).abs() < 1e-9);
        }
    }
}

#[test]
fn open_collar_refuses_values_outside_the_ranges() {
    let o = OpenCollarOptions::default();
    let bad = |o: OpenCollarOptions| open_collar(&o, 80.0, 130.0, 0.0, 0.0).unwrap_err().0;
    assert_eq!(
        bad(OpenCollarOptions {
            stand: 20.0,
            ..o.clone()
        }),
        "stand_height"
    );
    assert_eq!(
        bad(OpenCollarOptions {
            fall: 35.0,
            ..o.clone()
        }),
        "shirt_collar_width"
    );
    assert_eq!(
        bad(OpenCollarOptions {
            fall: 75.0,
            ..o.clone()
        }),
        "shirt_collar_width"
    );
    assert_eq!(
        bad(OpenCollarOptions {
            point_length: 40.0,
            ..o.clone()
        }),
        "point_length"
    );
    assert_eq!(
        bad(OpenCollarOptions {
            point_length: f64::NAN,
            ..o.clone()
        }),
        "point_length"
    );
    // 衿ぐりが短すぎると作れない
    assert!(open_collar(&o, 10.0, 12.0, 0.0, 0.0).is_err());
    assert!(validate_first_button(FIRST_BUTTON).is_ok());
    for v in [30.0, 160.0, f64::NAN] {
        assert_eq!(validate_first_button(v).unwrap_err().0, "open_collar_first");
    }
}
