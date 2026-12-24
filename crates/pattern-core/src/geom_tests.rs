use super::*;
use crate::skirt::{SkirtMeasurements, tight_skirt};
use crate::{
    ALineOptions, BodiceMeasurements, CollarOptions, PantsMeasurements, SleeveOptions,
    a_line_skirt, bodice_block, collar_piece, pants, sleeve_piece,
};

fn all_pieces() -> Vec<Piece> {
    let b = BodiceMeasurements::default();
    let mut v = tight_skirt(&SkirtMeasurements::default()).unwrap();
    v.extend(a_line_skirt(&SkirtMeasurements::default(), &ALineOptions::default()).unwrap());
    v.extend(bodice_block(&b).unwrap());
    v.push(sleeve_piece(&b, &SleeveOptions::default(), 0.0).unwrap());
    v.push(collar_piece(&b, &CollarOptions::default(), 0.0).unwrap());
    v.extend(pants(&PantsMeasurements::default()).unwrap());
    v
}

#[test]
fn spline_passes_through_points() {
    let pts = [(0.0, 0.0), (50.0, 30.0), (100.0, 10.0), (160.0, 40.0)];
    let s = spline_points(&pts, 10);
    for (i, p) in pts.iter().enumerate() {
        let q = s[i * 10];
        assert!((p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9);
    }
}

#[test]
fn two_points_are_a_line() {
    assert_eq!(spline_points(&[(0.0, 0.0), (3.0, 4.0)], 10).len(), 2);
}

#[test]
fn length_is_stable_under_sampling() {
    for piece in all_pieces() {
        for p in piece
            .paths
            .iter()
            .filter(|p| matches!(p.curve, Curve::Spline { .. }))
        {
            let (a, b) = (length(&sample(p, 200)), length(&sample(p, 400)));
            assert!((a - b).abs() < 0.01, "{}: {a} vs {b}", piece.name);
        }
    }
}

#[test]
fn square_offset() {
    let sq = [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0)]; // 時計回り
    let o = offset(&sq, 2.0);
    assert!(signed_area(&o) > 0.0);
    assert!((signed_area(&o) - 196.0).abs() < 1e-6);
}

#[test]
fn concave_loop_is_removed() {
    // へこみのある細い L 字。大きくずらすと内側の角で輪ができる。
    let l = [
        (0.0, 0.0),
        (100.0, 0.0),
        (100.0, 10.0),
        (12.0, 10.0),
        (12.0, 100.0),
        (0.0, 100.0),
    ];
    let o = offset(&l, 8.0);
    assert!(!self_intersects(&o));
}

#[test]
fn every_cut_line_is_simple_and_outside() {
    for piece in all_pieces() {
        let base = contour(&piece, Role::AllowanceBase, PER);
        assert!(base.len() > 3, "{} has no allowance base", piece.name);
        let cut = offset(&base, 10.0);
        assert!(
            !self_intersects(&cut),
            "{} cut line crosses itself",
            piece.name
        );
        assert!(
            signed_area(&cut).abs() > signed_area(&base).abs(),
            "{}",
            piece.name
        );
    }
}

#[test]
fn offset_var_matches_offset_and_handles_winding_and_steps() {
    let sq = vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    assert_eq!(offset_var(&sq, &[10.0; 4]), offset(&sq, 10.0));
    // 下の辺だけ 30
    let o = offset_var(&sq, &[30.0, 10.0, 10.0, 10.0]);
    assert!(o.iter().any(|q| (q.1 + 30.0).abs() < 1e-9));
    assert!(o.iter().all(|q| q.1 >= -30.0 - 1e-9 && q.0 <= 110.0 + 1e-9));
    // 時計回りでも同じ辺に効く（下の辺 = 点 0 → 1 のまま）
    let cw: Vec<P> = vec![(0.0, 0.0), (0.0, 100.0), (100.0, 100.0), (100.0, 0.0)];
    // 時計回りでは下の辺は 点 3 → 0
    let o = offset_var(&cw, &[10.0, 10.0, 10.0, 30.0]);
    assert!(o.iter().any(|q| (q.1 + 30.0).abs() < 1e-9), "{o:?}");
    // 一直線上で d が変わると段差
    let line = vec![
        (0.0, 0.0),
        (50.0, 0.0),
        (100.0, 0.0),
        (100.0, 100.0),
        (0.0, 100.0),
    ];
    let o = offset_var(&line, &[10.0, 30.0, 10.0, 10.0, 10.0]);
    assert!(
        o.contains(&(50.0, -10.0)) && o.contains(&(50.0, -30.0)),
        "{o:?}"
    );
    assert!(!self_intersects(&o));
}
