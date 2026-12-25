use super::*;

fn len_between(p: &Path) -> f64 {
    geom::length(&geom::sample(p, 60))
}

#[test]
fn stand_and_collar_lengths_match() {
    for (bn, fnk) in [(70.0, 110.0), (80.0, 130.0), (60.0, 90.0), (100.0, 170.0)] {
        for ext in [10.0, 20.0, 30.0] {
            for (h, w, pl, d) in [
                (30.0, 45.0, 70.0, 25.0),
                (25.0, 35.0, 50.0, 15.0),
                (40.0, 70.0, 100.0, 40.0),
            ] {
                let o = ShirtCollarOptions {
                    stand_height: h,
                    collar_width: w,
                    point_length: pl,
                    collar_drop: d,
                    button_down: 0.0,
                };
                let v = shirt_collar(&o, bn, fnk, ext, 0.0, 0.0)
                    .unwrap_or_else(|e| panic!("{bn} {ext} {h}: {e:?}"));
                let (s, f) = (&v[0], &v[1]);
                assert!((len_between(&s.paths[1]) / 2.0 - (bn + fnk)).abs() < 1.0);
                let stand_top = len_between(&s.paths[4]) / 2.0;
                assert!((len_between(&f.paths[0]) / 2.0 - stand_top).abs() < 1.0);
                for p in &v {
                    assert!(!geom::self_intersects(&geom::contour(
                        p,
                        Role::Stitch,
                        geom::PER
                    )));
                }
                // 点の数は寸法で変わらない
                let counts: Vec<usize> = s
                    .paths
                    .iter()
                    .map(|p| geom::control_points(p).len())
                    .collect();
                assert_eq!(&counts[..6], &[2, 5, 2, 5, 5, 5]);
            }
        }
    }
    let o = ShirtCollarOptions::default();
    assert_eq!(
        shirt_collar(&o, 80.0, 130.0, 0.0, 0.0, 0.0).unwrap_err().0,
        "front_extension"
    );
    assert_eq!(
        shirt_collar(
            &ShirtCollarOptions {
                collar_width: 35.0,
                ..o.clone()
            },
            80.0,
            130.0,
            15.0,
            0.0,
            0.0
        )
        .unwrap_err()
        .0,
        "shirt_collar_width"
    );
}
