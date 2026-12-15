use super::*;
use crate::model::{Curve, Path, Pt, Role};

fn pts(p: &Path) -> &[Pt] {
    match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn role(piece: &Piece, r: Role) -> Vec<&Path> {
    piece.paths.iter().filter(|p| p.role == r).collect()
}

#[test]
fn front_hem_side_point_is_flared_and_raised() {
    let m = SkirtMeasurements::default();
    let p = a_line_skirt(&m, &ALineOptions::default()).unwrap();
    let st = role(&p[0], Role::Stitch);
    // 裾の曲線: 中心 (0, 0) から (242.5 + 40, rise)
    let hem = pts(st[0]);
    assert!(matches!(st[0].curve, Curve::Spline { .. }));
    let rise = 40.0 * 40.0 / (2.0 * (600.0 - 180.0));
    assert!(near(hem[0].x.value, 0.0) && near(hem[0].y.value, 0.0));
    assert!(near(hem[2].x.value, 282.5) && near(hem[2].y.value, rise));
    assert!(near(hem[1].x.value, 141.25) && near(hem[1].y.value, rise / 4.0));
    assert_eq!(
        hem[2].y.text,
        "((flare * flare) / ((length - hip_depth) * 2))"
    );
    // 脇の直線: 裾の脇からヒップ線の脇 (242.5, 420) へ
    let side = pts(st[1]);
    assert!(near(side[1].x.value, 242.5) && near(side[1].y.value, 420.0));
}

#[test]
fn allowance_base_side_is_on_the_extension_of_the_side_line() {
    let m = SkirtMeasurements::default();
    let p = a_line_skirt(&m, &ALineOptions::default()).unwrap();
    let ab = role(&p[0], Role::AllowanceBase);
    let hem = pts(ab[0]);
    let (x, y) = (hem[2].x.value, hem[2].y.value);
    let rise = 40.0 * 40.0 / 840.0;
    assert!(near(y, -30.0 + rise));
    // (242.5, 420) と (282.5, rise) を通る直線の上
    let t = (420.0 - y) / (420.0 - rise);
    assert!(near(x, 242.5 + 40.0 * t), "{x}");
    assert!(x > 282.5);
    // 中心は裾だけ下げる
    assert!(near(hem[0].x.value, 0.0) && near(hem[0].y.value, -30.0));
}

#[test]
fn back_moves_right_by_the_flare() {
    let m = SkirtMeasurements::default();
    let p = a_line_skirt(&m, &ALineOptions { flare: 60.0 }).unwrap();
    let back_center = pts(role(&p[1], Role::Stitch)[0])[0].x.value;
    assert!(near(back_center, 242.5 + 60.0 + 100.0));
    // 前の右端（縫い代込み）と後ろの左端（縫い代込み）が重ならない
    let front_right = 242.5 + 60.0 + 10.0 + 10.0;
    assert!(back_center - 10.0 > front_right);
}

#[test]
fn flare_out_of_range_is_refused() {
    let m = SkirtMeasurements::default();
    for f in [-1.0, 105.01, f64::NAN] {
        let e = a_line_skirt(&m, &ALineOptions { flare: f }).unwrap_err();
        assert_eq!(e.0, "flare", "{f}");
    }
    assert!(a_line_skirt(&m, &ALineOptions { flare: 105.0 }).is_ok());
    assert!(a_line_skirt(&m, &ALineOptions { flare: 0.0 }).is_ok());
    // 採寸値の検証も通る
    let bad = SkirtMeasurements {
        waist: 2000.0,
        ..SkirtMeasurements::default()
    };
    assert!(a_line_skirt(&bad, &ALineOptions::default()).is_err());
}

#[test]
fn params_add_flare_after_the_skirt_params() {
    let m = SkirtMeasurements::default();
    let ps = a_line_params(&m, &ALineOptions::default(), Some("9"));
    let last = ps.last().unwrap();
    assert_eq!(last.name, "flare");
    assert_eq!(last.expression_text(), "40 mm");
    assert_eq!(ps.len(), params(&m, Some("9")).len() + 1);
}
