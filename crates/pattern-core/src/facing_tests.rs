use super::*;
use crate::bodice::bodice_block;
use crate::geom::PER;

fn m(neck: f64) -> BodiceMeasurements {
    BodiceMeasurements {
        neck,
        ..Default::default()
    }
}

fn len(p: &Path) -> f64 {
    geom::length(&geom::sample(p, 200))
}

fn angle(a: P, b: P) -> f64 {
    let d = (a.0 * b.0 + a.1 * b.1) / (a.0.hypot(a.1) * b.0.hypot(b.1));
    d.clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn edges_match_the_bodice() {
    let mm = BodiceMeasurements::default();
    let body = bodice_block(&mm).unwrap();
    let back_dx = body[1].outside.0 + 100.0;
    let f = neck_facings(&mm, 50.0, back_dx, -500.0).unwrap();
    assert_eq!(f.len(), 2);
    for (k, p) in f.iter().enumerate() {
        // 衿ぐりの長さが身頃と同じ
        let neck_b = len(&body[k].paths[1]);
        assert!((len(&p.paths[1]) - neck_b).abs() < 0.1, "{}", p.name);
        // 肩線・中心線の長さ = 幅
        assert!((len(&p.paths[2]) - 50.0).abs() < 1e-6);
        assert!((len(&p.paths[0]) - 50.0).abs() < 1e-6);
        // 衿ぐりの点は身頃を平行移動したもの
        let a = geom::control_points(&p.paths[1]);
        let b = geom::control_points(&body[k].paths[1]);
        let (dx, dy) = (a[0].0 - b[0].0, a[0].1 - b[0].1);
        for (x, y) in a.iter().zip(&b) {
            assert!((x.0 - y.0 - dx).abs() < 1e-6 && (x.1 - y.1 - dy).abs() < 1e-6);
        }
        assert!((a[2].1 + 500.0).abs() < 1e-6, "top at y = -500");
    }
}

#[test]
fn inner_line_runs_parallel_and_meets_edges_square() {
    for neck in [250.0, 370.0, 600.0] {
        for w in [30.0, 50.0, 80.0] {
            let mm = m(neck);
            if validate_facing(&mm, w).is_err() {
                continue;
            }
            for front in [true, false] {
                let (inner, n) = facing_points(&mm, front, w);
                // 法線の向き: 身頃の内側（+x/−y）
                let mid = inner[3];
                assert!(mid.0 > n[1].0 - 1.0 && mid.1 < n[1].1, "{neck} {w} {front}");
                // 内側の線と衿ぐりの距離
                let path = |pts: &[P]| Path {
                    role: Role::Stitch,
                    curve: Curve::Spline {
                        pts: pts.iter().map(|&p| pt(p)).collect(),
                    },
                };
                let ns = geom::sample(&path(&n), 100);
                let is = geom::sample(&path(&inner), 40);
                for q in &is[5..is.len() - 5] {
                    let d = ns
                        .iter()
                        .map(|a| (a.0 - q.0).hypot(a.1 - q.1))
                        .fold(f64::MAX, f64::min);
                    assert!(d > 0.7 * w && d < 1.3 * w, "{neck} {w} {front}: {d}");
                }
                // 中心線（縦）にほぼ直角 = 水平に入る
                let k = is.len() - 1;
                let end = (is[k].0 - is[k - 1].0, is[k].1 - is[k - 1].1);
                assert!(
                    angle(end, (-1.0, 0.0)) < 10.0,
                    "{neck} {w} {front}: cf {}",
                    angle(end, (-1.0, 0.0))
                );
                // 肩線にほぼ直角
                let sp = val(&armhole_points(&mm, front)[0]);
                let u = unit(n[2], sp);
                let start = (is[1].0 - is[0].0, is[1].1 - is[0].1);
                let a = angle(start, u);
                assert!((a - 90.0).abs() < 25.0, "{neck} {w} {front}: shoulder {a}");
            }
        }
    }
}

#[test]
fn outline_and_cut_line_are_simple_and_grain_inside() {
    for neck in [250.0, 370.0, 600.0] {
        let mm = m(neck);
        for p in neck_facings(&mm, 50.0, 400.0, -300.0).unwrap() {
            let c = geom::contour(&p, Role::Stitch, PER);
            assert!(!geom::self_intersects(&c), "{neck} {}", p.name);
            let base = geom::contour(&p, Role::AllowanceBase, PER);
            assert!(
                !geom::self_intersects(&geom::offset(&base, 10.0)),
                "{neck} {}",
                p.name
            );
            let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
            for q in geom::control_points(g) {
                assert!(inside(&c, q), "{neck} {} grain {q:?}", p.name);
            }
        }
    }
}

fn inside(poly: &[P], q: P) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            c = !c;
        }
    }
    c
}

#[test]
fn width_zero_and_bad_widths() {
    let mm = BodiceMeasurements::default();
    assert!(neck_facings(&mm, 0.0, 0.0, 0.0).unwrap().is_empty());
    for w in [10.0, 90.0, f64::NAN] {
        assert_eq!(
            neck_facings(&mm, w, 0.0, 0.0).unwrap_err().0,
            "facing_width"
        );
    }
    assert_eq!(crate::marker::cut_counts("FrontFacing"), (2, true));
}
