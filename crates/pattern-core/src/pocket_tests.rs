use super::*;
use crate::geom::{self, PER};

#[test]
fn pocket_shape_and_fold() {
    let p = pocket_piece(140.0, 150.0, 10.0, 0.0, 0.0);
    let c = geom::contour(&p, Role::Stitch, PER);
    let (x0, x1) = (
        c.iter().map(|q| q.0).fold(f64::MAX, f64::min),
        c.iter().map(|q| q.0).fold(f64::MIN, f64::max),
    );
    let (y0, y1) = (
        c.iter().map(|q| q.1).fold(f64::MAX, f64::min),
        c.iter().map(|q| q.1).fold(f64::MIN, f64::max),
    );
    assert!((x1 - x0 - 140.0).abs() < 1e-9 && (y1 - y0 - 150.0).abs() < 1e-9);
    assert_eq!(c.len(), 6);
    let base = geom::contour(&p, Role::AllowanceBase, PER);
    let top = base.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    assert!(
        (top - 150.0 - 20.0).abs() < 1e-9,
        "fold 30 = base + 20 + seam 10"
    );
    let cut = geom::offset(&base, 10.0);
    assert!(!geom::self_intersects(&cut));
}

#[test]
fn bad_sizes() {
    assert!(validate_pocket(0.0, 150.0).is_ok());
    assert_eq!(validate_pocket(50.0, 150.0).unwrap_err().0, "pocket_width");
    assert_eq!(validate_pocket(140.0, 400.0).unwrap_err().0, "pocket_depth");
    assert_eq!(
        validate_pocket(f64::NAN, 150.0).unwrap_err().0,
        "pocket_width"
    );
}

#[test]
fn marks_sit_inside_the_pocket() {
    let m = placement_marks(100.0, 500.0, 140.0, 150.0);
    for p in &m {
        for q in geom::control_points(p) {
            assert!(
                q.0 > 100.0 && q.0 < 240.0 && q.1 < 500.0 && q.1 > 350.0,
                "{q:?}"
            );
        }
    }
}

#[test]
fn round_bottom_keeps_size_and_is_smooth() {
    let mut p = pocket_piece(100.0, 100.0, 10.0, 0.0, 0.0);
    round_bottom(&mut p, ROUND_R);
    assert_eq!(p.paths.iter().filter(|q| q.role == Role::Stitch).count(), 6);
    let c = geom::contour(&p, Role::Stitch, PER);
    let bb = |c: &[(f64, f64)]| {
        (
            c.iter().map(|q| q.0).fold(f64::MAX, f64::min),
            c.iter().map(|q| q.0).fold(f64::MIN, f64::max),
            c.iter().map(|q| q.1).fold(f64::MAX, f64::min),
            c.iter().map(|q| q.1).fold(f64::MIN, f64::max),
        )
    };
    let (x0, x1, y0, y1) = bb(&c);
    assert!(
        (x1 - x0 - 100.0).abs() < 0.5 && (y1 - y0 - 100.0).abs() < 0.5,
        "{x0} {x1} {y0} {y1}"
    );
    // 円弧の点は中心から半径 ± 0.3 mm
    for q in c.iter().filter(|q| q.0 < ROUND_R && q.1 < ROUND_R) {
        let d = ((q.0 - ROUND_R).powi(2) + (q.1 - ROUND_R).powi(2)).sqrt();
        assert!((d - ROUND_R).abs() < 0.3, "{q:?} {d}");
    }
    let base = geom::contour(&p, Role::AllowanceBase, PER);
    assert!((bb(&base).3 - 120.0).abs() < 1e-9);
    assert!(!geom::self_intersects(&geom::offset(&base, 10.0)));
}
