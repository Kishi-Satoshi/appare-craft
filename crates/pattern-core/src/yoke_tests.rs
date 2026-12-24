use super::*;
use crate::skirt::{SkirtMeasurements, tight_skirt};

fn split(depth: f64, i: usize) -> (Piece, Piece) {
    let ps = tight_skirt(&SkirtMeasurements::default()).unwrap();
    split_yoke(&ps[i], depth, 50.0, ("Y", "YOKE", "ヨーク")).unwrap()
}

fn stitch(p: &Piece) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(|q| geom::sample(q, geom::PER))
        .collect()
}

#[test]
fn seam_lengths_match_and_darts_close() {
    for i in [0, 1] {
        let orig = tight_skirt(&SkirtMeasurements::default()).unwrap()[i].clone();
        let (lower, yoke) = split(80.0, i);
        assert!(lower.paths.iter().all(|p| p.role != Role::Dart));
        let ls = stitch(&lower);
        let ys = stitch(&yoke);
        let n = ls.len();
        // ヨーク線（下のスカートの上の線）とヨークの下の線
        let d = geom::length(&ls[n - 2]) - geom::length(&ys[0]);
        assert!(d.abs() < 2.0, "{d}");
        // ヨークの脇 + 下のスカートの脇の曲線 ≒ 元の脇の曲線
        let os = stitch(&orig);
        let on = os.len();
        let d = geom::length(&ls[n - 3]) + geom::length(&ys[1]) - geom::length(&os[on - 3]);
        assert!(d.abs() < 1.0, "{d}");
        // ウエスト線 ≒ 元のウエスト線 − ダーツ分
        let darts: f64 = orig
            .paths
            .iter()
            .filter(|p| p.role == Role::Dart)
            .map(|p| {
                let v = geom::control_points(p);
                (v[0].0 - v[2].0).abs()
            })
            .sum();
        let d = geom::length(&os[on - 2]) - darts - geom::length(&ys[2]);
        assert!(d.abs() < 3.0, "{d}");
    }
}

#[test]
fn too_deep_or_too_shallow_fails() {
    let ps = tight_skirt(&SkirtMeasurements::default()).unwrap();
    let names = ("Y", "YOKE", "ヨーク");
    assert!(split_yoke(&ps[1], 155.0, 50.0, names).is_err());
    assert!(split_yoke(&ps[1], 150.0, 50.0, names).is_ok());
    assert!(split_yoke(&ps[0], 20.0, 50.0, names).is_err());
}
