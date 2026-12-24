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
