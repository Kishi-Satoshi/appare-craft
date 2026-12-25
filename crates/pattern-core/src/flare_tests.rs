use super::*;
use crate::geom::{self, PER};

fn m(sweep: f64) -> FlareMeasurements {
    FlareMeasurements {
        sweep,
        ..Default::default()
    }
}

#[test]
fn arcs_stay_on_their_circles() {
    for sweep in [90.0, 180.0, 270.0, 360.0] {
        for length in [200.0, 600.0, 1200.0] {
            let mm = FlareMeasurements {
                sweep,
                length,
                ..Default::default()
            };
            let p = &flare_skirt(&mm).unwrap()[0];
            let r = mm.waist_radius();
            let big = r + length;
            let (cx, cy) = (big * (sweep.to_radians() / 4.0).sin(), big);
            for (path, rho) in p
                .paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .zip([big, 0.0, r, 0.0])
            {
                if rho == 0.0 {
                    continue;
                }
                for q in geom::sample(path, PER) {
                    let d = (q.0 - cx).hypot(q.1 - cy) - rho;
                    assert!(d.abs() <= 0.5, "sweep {sweep} length {length}: off by {d}");
                }
            }
        }
    }
}

#[test]
fn waist_arcs_add_up_to_waist_plus_ease() {
    for sweep in [90.0, 180.0, 360.0] {
        let mm = m(sweep);
        let pieces = flare_skirt(&mm).unwrap();
        let waist: f64 = pieces[..2]
            .iter()
            .map(|p| geom::length(&geom::sample(&p.paths[2], 200)))
            .sum();
        assert!(
            (waist - (mm.waist + mm.waist_ease)).abs() < 0.5,
            "{sweep}: {waist}"
        );
    }
}

#[test]
fn hem_is_at_zero_and_pieces_do_not_overlap() {
    let p = flare_skirt(&m(360.0)).unwrap();
    let f = geom::contour(&p[0], Role::Stitch, PER);
    let b = geom::contour(&p[1], Role::Stitch, PER);
    let min_y = f.iter().map(|q| q.1).fold(f64::MAX, f64::min);
    assert!(min_y.abs() < 1e-6);
    let fx = f.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let bx = b.iter().map(|q| q.0).fold(f64::MAX, f64::min);
    assert!(bx > fx + 50.0);
}

#[test]
fn cut_line_is_simple() {
    for sweep in [90.0, 180.0, 360.0] {
        for p in flare_skirt(&m(sweep)).unwrap() {
            let base = geom::contour(&p, Role::AllowanceBase, PER);
            assert!(
                !geom::self_intersects(&geom::offset(&base, 10.0)),
                "{sweep} {}",
                p.name
            );
        }
    }
}

#[test]
fn bad_values_name_the_field() {
    assert_eq!(flare_skirt(&m(30.0)).unwrap_err().0, "sweep");
    let short = FlareMeasurements {
        length: 100.0,
        ..Default::default()
    };
    assert_eq!(flare_skirt(&short).unwrap_err().0, "length");
    let seam = FlareMeasurements {
        seam_allowance: 20.0,
        hem_allowance: 15.0,
        ..Default::default()
    };
    assert_eq!(flare_skirt(&seam).unwrap_err().0, "seam_allowance");
}

#[test]
fn bias_drop_shortens_the_hem_at_45_degrees() {
    for sweep in [90.0, 180.0, 270.0, 360.0] {
        for (role_i, role) in [(0, Role::Stitch), (1, Role::AllowanceBase)] {
            let d = 20.0;
            let mm = FlareMeasurements {
                sweep,
                bias_drop: d,
                ..Default::default()
            };
            let p = &flare_skirt(&mm).unwrap()[0];
            let r = mm.waist_radius();
            let big = r
                + mm.length
                + if role_i == 1 {
                    mm.hem_allowance - mm.seam_allowance
                } else {
                    0.0
                };
            let half = sweep.to_radians() / 4.0;
            let (cx, cy) = ((r + mm.length) * half.sin(), r + mm.length);
            let paths: Vec<&Path> = p.paths.iter().filter(|q| q.role == role).collect();
            // 裾の線の上の点: 中心線からの角度 φ で半径 = big − d·sin²(2φ)（スプラインの誤差 0.5 mm まで）
            for q in geom::sample(paths[0], PER) {
                let phi = (q.0 - cx).atan2(cy - q.1);
                let want = big - d * (2.0 * phi).sin().powi(2);
                let got = (q.0 - cx).hypot(q.1 - cy);
                assert!(
                    (got - want).abs() <= 0.5,
                    "sweep {sweep} {role:?} phi {phi}: {got} {want}"
                );
            }
            // 脇の線の裾の端は、裾の線の端と同じ点（輪郭が閉じる）
            let hem = geom::control_points(paths[0]);
            let side = geom::control_points(paths[1]);
            let (a, b) = (hem[hem.len() - 1], side[0]);
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "sweep {sweep}");
        }
    }
    // 中心線（地の目）では短くしない
    let base = flare_skirt(&m(180.0)).unwrap();
    let dropped = flare_skirt(&FlareMeasurements {
        bias_drop: 20.0,
        ..m(180.0)
    })
    .unwrap();
    let mid = |p: &Piece| geom::control_points(&p.paths[0])[ARC_POINTS / 2];
    let (a, b) = (mid(&base[0]), mid(&dropped[0]));
    assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
}

#[test]
fn bias_drop_limits() {
    for (d, len) in [
        (-1.0, 600.0),
        (31.0, 600.0),
        (f64::NAN, 600.0),
        (25.0, 240.0),
    ] {
        let e = flare_skirt(&FlareMeasurements {
            bias_drop: d,
            length: len,
            ..m(180.0)
        })
        .unwrap_err();
        assert_eq!(e.0, "bias_drop", "{d} {len}");
    }
    assert!(
        flare_skirt(&FlareMeasurements {
            bias_drop: 30.0,
            ..m(360.0)
        })
        .is_ok()
    );
}
