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
    let f = neck_facings(&mm, 50.0, 0.0, back_dx, -500.0).unwrap();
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
            if validate_facing(&mm, w, 0.0).is_err() {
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
        for p in neck_facings(&mm, 50.0, 0.0, 400.0, -300.0).unwrap() {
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
    assert!(neck_facings(&mm, 0.0, 0.0, 0.0, 0.0).unwrap().is_empty());
    for w in [10.0, 90.0, f64::NAN] {
        assert_eq!(
            neck_facings(&mm, w, 0.0, 0.0, 0.0).unwrap_err().0,
            "facing_width"
        );
    }
    assert_eq!(crate::marker::cut_counts("FrontFacing"), (2, true));
}

fn arm(mm: &BodiceMeasurements, w: f64) -> (Vec<Piece>, Vec<Piece>) {
    let body = bodice_block(mm).unwrap();
    let f = armhole_facings(mm, w, 0.0, &body[0], &body[1], -400.0).unwrap();
    (body, f)
}

#[test]
fn armhole_facing_edges_match_the_bodice() {
    let mm = BodiceMeasurements::default();
    let (body, f) = arm(&mm, 40.0);
    assert_eq!(f.len(), 2);
    for (k, p) in f.iter().enumerate() {
        assert!(
            (len(&p.paths[1]) - len(&body[k].paths[3])).abs() < 0.1,
            "{}",
            p.name
        );
        assert!((len(&p.paths[0]) - 40.0).abs() < 1e-6);
        assert!((len(&p.paths[2]) - 40.0).abs() < 1e-6);
        // 肩先の高さが top
        assert!((geom::control_points(&p.paths[1])[0].1 + 400.0).abs() < 1e-6);
        // x は身頃と同じ（後ろのずらしもそのまま）
        assert!(
            (geom::control_points(&p.paths[1])[0].0 - geom::control_points(&body[k].paths[3])[0].0)
                .abs()
                < 1e-6
        );
    }
}

#[test]
fn armhole_inner_line_is_parallel_inside_and_simple() {
    for (bust, sw, neck) in [
        (780.0, 360.0, 340.0),
        (830.0, 380.0, 370.0),
        (900.0, 420.0, 400.0),
        (830.0, 300.0, 370.0),
    ] {
        let mm = BodiceMeasurements {
            bust,
            shoulder_width: sw,
            neck,
            ..Default::default()
        };
        for w in [30.0, 50.0] {
            if validate_facing(&mm, w, 0.0).is_err() {
                continue;
            }
            let (body, f) = arm(&mm, w);
            for (k, p) in f.iter().enumerate() {
                let c = geom::contour(p, Role::Stitch, PER);
                assert!(!geom::self_intersects(&c), "{bust} {sw} {w} {}", p.name);
                let base = geom::contour(p, Role::AllowanceBase, PER);
                assert!(!geom::self_intersects(&geom::offset(&base, 10.0)));
                let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
                for q in geom::control_points(g) {
                    assert!(inside(&c, q), "{bust} {sw} {w} {} grain", p.name);
                }
                // 内側の線: 袖ぐりからの距離と、身頃の内側にあること（縦のずらしを戻して比べる）
                let dy = geom::control_points(&p.paths[1])[0].1
                    - geom::control_points(&body[k].paths[3])[0].1;
                let armp = geom::sample(&body[k].paths[3], 100);
                let outline = geom::contour(&body[k], Role::Stitch, PER);
                let inner = geom::sample(&p.paths[3], 40);
                for q in &inner[4..inner.len() - 4] {
                    let q = (q.0, q.1 - dy);
                    let d = armp
                        .iter()
                        .map(|a| (a.0 - q.0).hypot(a.1 - q.1))
                        .fold(f64::MAX, f64::min);
                    assert!(
                        d > 0.6 * w && d < 1.3 * w,
                        "{bust} {sw} {w} {}: {d}",
                        p.name
                    );
                    assert!(
                        inside(&outline, q),
                        "{bust} {sw} {w} {} outside body",
                        p.name
                    );
                }
            }
            // 前後の肩・脇の長さが等しい（輪につながる）
            assert!((len(&f[0].paths[0]) - len(&f[1].paths[0])).abs() < 1e-6);
            assert!((len(&f[0].paths[2]) - len(&f[1].paths[2])).abs() < 1e-6);
        }
    }
}

#[test]
fn shoulder_overlap_is_reported() {
    let mm = BodiceMeasurements::default();
    assert!(!facings_overlap_on_shoulder(&mm, 40.0, 0.0));
    assert!(facings_overlap_on_shoulder(&mm, 70.0, 0.0));
    assert!(!facings_overlap_on_shoulder(&mm, 0.0, 0.0));
    assert_eq!(crate::marker::cut_counts("FrontArmFacing"), (2, true));
}

#[test]
fn all_in_one_facing_stays_inside_for_many_bodies() {
    use crate::bodice::bodice_block_sleeveless;
    let mut made = 0;
    let mut refused = 0;
    for (bust, waist) in [(800.0, 610.0), (830.0, 640.0), (860.0, 670.0)] {
        for sw in [360.0, 380.0, 400.0] {
            let mm = BodiceMeasurements {
                bust,
                waist,
                shoulder_width: sw,
                ..Default::default()
            };
            for narrow in [0.0, 15.0, 30.0] {
                for raise in [-30.0, 0.0, 30.0] {
                    let Ok(body) = bodice_block_sleeveless(&mm, raise, narrow) else {
                        continue;
                    };
                    for w in [30.0, 40.0, 50.0, 60.0, 70.0, 80.0] {
                        if validate_facing(&mm, w, narrow).is_err() {
                            continue;
                        }
                        match all_in_one_facings(&mm, w, narrow, &body[0], &body[1], -400.0) {
                            Ok(f) => {
                                assert_eq!(f.len(), 2);
                                for p in &f {
                                    let c = geom::contour(p, Role::Stitch, geom::PER);
                                    assert!(
                                        !geom::self_intersects(&c),
                                        "{} w {w} n {narrow} r {raise}",
                                        p.name
                                    );
                                    assert!(geom::signed_area(&c).abs() > 1000.0);
                                    // 外側の衿ぐり・袖ぐりは身頃と同じ長さ
                                    let len = |q: &Piece, i: usize| {
                                        geom::length(&geom::sample(&q.paths[i], 60))
                                    };
                                    let b = if p.name.starts_with("Front") {
                                        &body[0]
                                    } else {
                                        &body[1]
                                    };
                                    assert!((len(p, 1) - len(b, 1)).abs() < 1e-6);
                                    assert!((len(p, 3) - len(b, 3)).abs() < 1e-6);
                                    match &p.paths[5].curve {
                                        Curve::Spline { pts } => assert_eq!(pts.len(), 9),
                                        _ => panic!(),
                                    }
                                }
                                made += 1;
                            }
                            Err(e) => {
                                assert_eq!(e.0, "facing_width");
                                refused += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("made {made} refused {refused}");
    assert!(made > 200, "made {made} refused {refused}");
    // 既定の寸法と幅では作れる
    let mm = BodiceMeasurements::default();
    let body = bodice_block_sleeveless(&mm, 15.0, 20.0).unwrap();
    assert!(all_in_one_facings(&mm, 50.0, 20.0, &body[0], &body[1], -400.0).is_ok());
}

#[test]
fn long_front_facing_follows_the_front_edge() {
    use crate::bodice::bodice_block_opening;
    let mut made = 0;
    for (bust, waist) in [(800.0, 610.0), (830.0, 640.0), (860.0, 670.0)] {
        let mm = BodiceMeasurements {
            bust,
            waist,
            ..Default::default()
        };
        for ext in [10.0, 20.0, 30.0] {
            let body = bodice_block_opening(&mm, 0.0, 0.0, ext, 5, 0.0).unwrap();
            for w in [30.0, 40.0, 50.0, 60.0, 70.0] {
                match front_long_facing(&mm, w, 0.0, &body[0], -300.0) {
                    Ok(f) => {
                        let c = geom::contour(&f, Role::Stitch, geom::PER);
                        assert!(!geom::self_intersects(&c), "w {w} e {ext}");
                        let pts = |i: usize| geom::control_points(&f.paths[i]);
                        assert_eq!(pts(3).len(), 9);
                        let v = pts(4);
                        assert!((v[0].0 - w).abs() < 1e-9 && (v[1].0 - w).abs() < 1e-9);
                        assert!((pts(0)[0].0 + ext).abs() < 1e-9);
                        let len =
                            |p: &Piece, i: usize| geom::length(&geom::sample(&p.paths[i], 60));
                        assert!((len(&f, 1) - len(&body[0], 1)).abs() < 1e-6);
                        made += 1;
                    }
                    Err(e) => assert_eq!(e.0, "facing_width"),
                }
            }
        }
    }
    assert!(made >= 36, "{made}");
}
