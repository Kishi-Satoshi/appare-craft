use super::*;
use crate::model::Curve;

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, 80))
}

#[test]
fn neckline_length_matches_bodice_and_outline_is_clean() {
    for (bust, neck, sw) in [
        (800.0, 350.0, 370.0),
        (830.0, 370.0, 380.0),
        (860.0, 385.0, 390.0),
        (760.0, 320.0, 350.0),
    ] {
        let m = BodiceMeasurements {
            bust,
            neck,
            shoulder_width: sw,
            ..Default::default()
        };
        let neck_len = |front: bool| {
            let p = neck_points(&m, front);
            let path = Path {
                role: Role::Stitch,
                curve: Curve::Spline {
                    pts: p.iter().map(|q| pt(val(q))).collect(),
                },
            };
            len_of(&path)
        };
        let want = 2.0 * (neck_len(true) + neck_len(false));
        for w in [40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
            let c = flat_collar(&m, w, 0.0, 0.0).unwrap_or_else(|e| panic!("{bust} w {w}: {e:?}"));
            let got = len_of(&c.paths[0]);
            assert!((got - want).abs() < 2.0, "neck {want} collar {got}");
            let ring = geom::contour(&c, Role::Stitch, geom::PER);
            assert!(!geom::self_intersects(&ring));
            // 後ろ中心の幅 = 衿幅
            let pts = |i: usize| match &c.paths[i].curve {
                Curve::Spline { pts } | Curve::Polyline { pts, .. } => pts
                    .iter()
                    .map(|q| (q.x.value, q.y.value))
                    .collect::<Vec<_>>(),
            };
            let inner = pts(0);
            let outer = pts(3);
            assert!((inner[4].1 - outer[4].1 - w).abs() < 1e-6);
            assert!(outer[4].0.abs() < 1e-9 && inner[4].0.abs() < 1e-9);
            // 左右対称
            assert!((inner[0].0 + inner[8].0).abs() < 1e-9);
        }
    }
    assert!(flat_collar(&BodiceMeasurements::default(), 30.0, 0.0, 0.0).is_err());
    assert!(flat_collar(&BodiceMeasurements::default(), 101.0, 0.0, 0.0).is_err());
}
