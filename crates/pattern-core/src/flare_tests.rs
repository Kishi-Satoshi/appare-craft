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
