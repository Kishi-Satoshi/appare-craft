use super::*;

fn pts(p: &Path) -> &[Pt] {
    match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

fn xy(p: &Pt) -> (f64, f64) {
    (p.x.value, p.y.value)
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn of(piece: &Piece, role: Role) -> Vec<&Path> {
    piece.paths.iter().filter(|p| p.role == role).collect()
}

fn est(m: &BodiceMeasurements, front: bool) -> f64 {
    let p = neck_points(m, front);
    p.windows(2)
        .map(|w| (w[1].0.value - w[0].0.value).hypot(w[1].1.value - w[0].1.value))
        .sum()
}

#[test]
fn key_points_follow_the_formulas() {
    let m = BodiceMeasurements::default();
    let o = CollarOptions::default();
    let k = 0.7;
    let s = collar_sizes(&m, &o, k);
    let (eb, ef) = (est(&m, false), est(&m, true));
    assert!(near(s.back_neck_est, eb, 1e-9) && near(s.front_neck_est, ef, 1e-9));
    assert!(near(s.half, eb + ef + k, 1e-9));
    assert!(near(s.straight, eb, 1e-9));
    let run = ((ef + k).powi(2) - 15f64.powi(2)).sqrt();
    assert!(near(s.front_bottom.0, eb + run, 1e-9) && near(s.front_bottom.1, 15.0, 1e-9));
    // 前端は 通過点 → Pf に垂直で、長さ 高さ − 5
    let (dx, dy) = (
        s.front_top.0 - s.front_bottom.0,
        s.front_top.1 - s.front_bottom.1,
    );
    assert!(near(dx.hypot(dy), 30.0, 1e-9));
    assert!(near(dx * 0.5 * run + dy * 0.8 * 15.0, 0.0, 1e-6));
    assert!(dy > 0.0 && dx < 0.0);
    // 既定で一般的な形: 付け線の半分 150〜250、上端は首回りより長い
    assert!((150.0..250.0).contains(&s.half), "{}", s.half);
    assert!(s.top_edge_est > m.neck, "{}", s.top_edge_est);
}

#[test]
fn params_are_named_and_short() {
    let m = BodiceMeasurements::default();
    let ps = collar_params(&m, &CollarOptions::default(), 0.0);
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "collar_height",
            "collar_rise",
            "collar_back_neck_est",
            "collar_front_neck_est",
            "collar_length_adjust",
            "collar_half",
            "collar_curve_run",
            "collar_end_norm",
            "collar_cx",
            "collar_y0",
        ]
    );
    let get = |n: &str| ps.iter().find(|p| p.name == n).unwrap().expression_text();
    assert_eq!(
        get("collar_half"),
        "((collar_back_neck_est + collar_front_neck_est) + collar_length_adjust)"
    );
    assert_eq!(get("collar_length_adjust"), "0 mm");
    assert!(get("collar_back_neck_est").contains("neck"));
    for p in &ps {
        assert!(p.expression_text().len() < 2000, "{}", p.name);
    }
}

#[test]
fn outline_closes_and_is_symmetric() {
    let m = BodiceMeasurements::default();
    let o = CollarOptions::default();
    let p = collar_piece(&m, &o, 0.0).unwrap();
    assert_eq!(p.name, "Collar");
    let st = of(&p, Role::Stitch);
    assert_eq!(st.len(), 8);
    for i in 0..8 {
        let a = pts(st[i]).last().unwrap();
        let b = pts(st[(i + 1) % 8]).first().unwrap();
        assert!(
            near(a.x.value, b.x.value, 1e-9) && near(a.y.value, b.y.value, 1e-9),
            "{i}"
        );
    }
    // 通過点の数: 上の線 4、付け線 3
    let fit: Vec<usize> = st
        .iter()
        .filter(|p| matches!(p.curve, Curve::Spline { .. }))
        .map(|p| pts(p).len())
        .collect();
    assert_eq!(fit, [4, 3, 3, 4]);
    let cx = pts(st[0])[0].x.value + collar_sizes(&m, &o, 0.0).straight;
    for (r, l) in [(1usize, 7usize), (3, 5)] {
        let mut a: Vec<(f64, f64)> = pts(st[r]).iter().map(xy).collect();
        let b: Vec<(f64, f64)> = pts(st[l]).iter().map(xy).collect();
        a.reverse();
        for (p, q) in a.iter().zip(&b) {
            assert!(near(p.0 - cx, cx - q.0, 1e-9) && near(p.1, q.1, 1e-9));
        }
    }
    // 置き場所: 左端が x ≥ 20、上端が y ≤ −150
    let all: Vec<(f64, f64)> = st.iter().flat_map(|p| pts(p).iter().map(xy)).collect();
    assert!(
        all.iter()
            .all(|p| p.0 >= 20.0 - 1e-9 && p.1 <= -150.0 + 1e-9)
    );
    // 付け線の後ろ中心の y = y0
    let y0 = -(150.0 + 35.0 + 15.0);
    assert!(near(pts(st[4])[0].y.value, y0, 1e-9));
    // 縫い代の元線: 同じ形で、最初は上の直線。外の点は上の直線の上
    let ab = of(&p, Role::AllowanceBase);
    assert_eq!(ab.len(), 8);
    assert_eq!(pts(ab[0]), pts(st[0]));
    assert!(p.outside.1 > pts(st[0])[0].y.value);
}

#[test]
fn notches_grain_and_label() {
    let m = BodiceMeasurements::default();
    let o = CollarOptions::default();
    let s = collar_sizes(&m, &o, 0.0);
    let p = collar_piece(&m, &o, 0.0).unwrap();
    let st = of(&p, Role::Stitch);
    let cx = pts(st[0])[0].x.value + s.straight;
    let y0 = pts(st[4])[0].y.value;
    let n = of(&p, Role::Notch);
    let xs: Vec<f64> = n.iter().map(|q| pts(q)[0].x.value - cx).collect();
    assert!(
        near(xs[0], 0.0, 1e-9) && near(xs[1], s.straight, 1e-9) && near(xs[2], -s.straight, 1e-9)
    );
    for q in &n {
        let a = pts(q);
        assert!(near(a[0].y.value - y0, 0.1, 1e-9) && near(a[1].y.value - y0, 5.1, 1e-9));
    }
    let g = pts(of(&p, Role::Grain)[0]);
    assert!(near(g[0].x.value, cx, 1e-9) && near(g[0].y.value - y0, 8.0, 1e-9));
    assert!(near(g[1].y.value - y0, 30.0, 1e-9));
    let l = &p.labels[0];
    assert_eq!((l.text_en.as_str(), l.text_ja.as_str()), ("COLLAR", "衿"));
    assert!(near(l.at.x.value - cx, 0.5 * s.straight, 1e-9));
    assert!(near(l.at.y.value - y0, 17.5, 1e-9));
}

#[test]
fn validation_and_warnings() {
    let m = BodiceMeasurements::default();
    let ok = CollarOptions::default();
    assert!(validate_collar(&m, &ok, 0.0).is_ok());
    let field = |o: CollarOptions| validate_collar(&m, &o, 0.0).unwrap_err().0;
    for h in [19.0, 61.0, f64::NAN] {
        assert_eq!(
            field(CollarOptions {
                collar_height: h,
                ..ok.clone()
            }),
            "collar_height"
        );
    }
    // 反り上がり: 負、衿の高さ / 2 を超える、30 を超える
    for (h, r) in [(35.0, -1.0), (30.0, 15.5), (60.0, 30.5)] {
        assert_eq!(
            field(CollarOptions {
                collar_height: h,
                collar_rise: r
            }),
            "collar_rise"
        );
    }
    assert!(
        validate_collar(
            &m,
            &CollarOptions {
                collar_height: 60.0,
                collar_rise: 30.0
            },
            0.0
        )
        .is_ok()
    );
    assert!(
        validate_collar(
            &m,
            &CollarOptions {
                collar_height: 20.0,
                collar_rise: 0.0
            },
            0.0
        )
        .is_ok()
    );
    assert_eq!(
        validate_collar(&m, &ok, f64::NAN).unwrap_err().0,
        "collar_length_adjust"
    );
    let bad = BodiceMeasurements {
        neck: 100.0,
        ..m.clone()
    };
    assert_eq!(validate_collar(&bad, &ok, 0.0).unwrap_err().0, "neck");
    assert!(collar_piece(&bad, &ok, 0.0).is_err());
    // 警告: 首回り 250・高さ 60・反り 30 で上端が短い
    assert!(
        warnings_collar(&m, &ok, 0.0).is_empty(),
        "{:?} {:?}",
        warnings_collar(&m, &ok, 0.0),
        collar_sizes(&m, &ok, 0.0)
    );
    let small = BodiceMeasurements {
        neck: 250.0,
        ..m.clone()
    };
    let hi = CollarOptions {
        collar_height: 60.0,
        collar_rise: 30.0,
    };
    if validate_collar(&small, &hi, 0.0).is_ok() {
        assert_eq!(warnings_collar(&small, &hi, 0.0).len(), 1);
    }
}

#[test]
fn every_size_and_neck_limit_drafts() {
    for neck in [250.0, 370.0, 600.0] {
        for (h, r) in [(20.0, 0.0), (35.0, 15.0), (60.0, 30.0)] {
            let m = BodiceMeasurements {
                neck,
                shoulder_width: 400.0,
                ..BodiceMeasurements::default()
            };
            let o = CollarOptions {
                collar_height: h,
                collar_rise: r,
            };
            match collar_piece(&m, &o, 0.0) {
                Ok(_) => {}
                Err((f, why)) => assert_eq!(f, "collar_rise", "{neck} {h} {r}: {why}"),
            }
        }
    }
}

#[test]
fn adjust_steps() {
    assert!(near(collar_adjust_step(0.0, 2.0), -1.0, 1e-12));
    assert!(near(collar_adjust_secant(0.0, 2.0, -1.0, 0.0), -1.0, 1e-12));
    assert!(near(collar_adjust_secant(0.0, 2.0, 0.0, 2.0), -1.0, 1e-12));
}
