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

fn len(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// 出来上がり線の 6 本: 中心、衿ぐり、肩線、袖ぐり、脇線、ウエスト線。
fn stitch(piece: &Piece) -> Vec<&Path> {
    piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect()
}

fn one(piece: &Piece, role: Role) -> &Path {
    piece.paths.iter().find(|p| p.role == role).unwrap()
}

/// 前と後ろ（後ろは x のずらしを引いた座標）。
fn pieces(m: &BodiceMeasurements) -> (Piece, Piece, f64) {
    let p = bodice_block(m).unwrap();
    let dx = (m.bust + m.bust_ease) / 4.0 + 105.0;
    (p[0].clone(), p[1].clone(), dx)
}

fn sizes() -> Vec<BodiceMeasurements> {
    let mut v: Vec<_> = SIZES
        .iter()
        .zip(BUST_SIZES)
        .map(|((_, w, _), (_, b))| BodiceMeasurements {
            waist: *w,
            bust: b,
            ..BodiceMeasurements::default()
        })
        .collect();
    v.push(BodiceMeasurements {
        bust: 980.0,
        waist: 800.0,
        back_length: 400.0,
        shoulder_width: 420.0,
        neck: 400.0,
        ..BodiceMeasurements::default()
    });
    v
}

#[test]
fn back_key_points_follow_the_formulas() {
    let m = BodiceMeasurements::default();
    let (_, back, dx) = pieces(&m);
    let s = stitch(&back);
    let n = 370.0 / (2.0 * std::f64::consts::PI) + 10.0;
    let snp = xy(&pts(s[1])[2]);
    assert!(
        near(snp.0 - dx, n, 1e-9) && near(snp.1, 380.0 + 0.28 * n, 1e-9),
        "{snp:?}"
    );
    let sp = xy(&pts(s[2])[1]);
    assert!(near(sp.0 - dx, 190.0, 1e-9) && near(sp.1, snp.1 - 0.36 * (190.0 - n), 1e-9));
    let under = xy(&pts(s[3])[3]);
    assert!(
        near(under.0 - dx, 227.5, 1e-9) && near(under.1, 172.5, 1e-9),
        "{under:?}"
    );
}

#[test]
fn front_centre_waist_is_lower_and_neck_is_deeper() {
    let m = BodiceMeasurements::default();
    let (front, ..) = pieces(&m);
    let c = pts(stitch(&front)[0]);
    assert!(near(c[0].y.value, -20.75, 1e-9));
    let n = 370.0 / (2.0 * std::f64::consts::PI) + 10.0;
    assert!(near(c[1].y.value, 380.0 - 1.15 * n, 1e-9));
}

#[test]
fn neck_curves_bow_away_from_their_chord() {
    let m = BodiceMeasurements::default();
    let (front, back, _) = pieces(&m);
    for (piece, min) in [(&front, 10.0), (&back, 2.0)] {
        let p = pts(stitch(piece)[1]);
        let (a, b, c) = (xy(&p[0]), xy(&p[1]), xy(&p[2]));
        // 通過点と弦 a-c の距離
        let d = ((c.0 - a.0) * (a.1 - b.1) - (a.0 - b.0) * (c.1 - a.1)).abs() / len(a, c);
        assert!(d >= min, "{}: sag {d}", piece.name);
    }
}

#[test]
fn front_dart_legs_are_equal() {
    for m in sizes() {
        let (front, back, _) = pieces(&m);
        for piece in [&front, &back] {
            let d = pts(one(piece, Role::Dart));
            let (o, a, i) = (xy(&d[0]), xy(&d[1]), xy(&d[2]));
            assert!(near(len(o, a), len(i, a), 1e-9), "{}", piece.name);
        }
    }
}

#[test]
fn side_and_shoulder_seams_match() {
    for m in sizes() {
        let (front, back, _) = pieces(&m);
        let seam = |p: &Piece, k: usize| {
            let v = pts(stitch(p)[k]);
            len(xy(&v[0]), xy(&v[1]))
        };
        assert!(
            (seam(&front, 4) - seam(&back, 4)).abs() <= 3.0,
            "side {m:?}"
        );
        assert!(
            near(seam(&front, 2), seam(&back, 2) - 3.0, 1e-6),
            "shoulder {m:?}"
        );
    }
}

#[test]
fn waist_takes_in_to_the_waist_measurement() {
    for m in sizes() {
        let (front, back, dx) = pieces(&m);
        let wq = (m.waist + m.waist_ease) / 4.0;
        // 後ろ: ウエスト線の長さ − ダーツの口の幅
        let w = pts(stitch(&back)[5]);
        let d = pts(one(&back, Role::Dart));
        let total = w[0].x.value - dx;
        let mouth = d[0].x.value - d[2].x.value;
        assert!(near(total - mouth, wq, 1e-9));
        // 前: 折れ線に沿った長さ − ダーツの口（Po から Pi の区間）
        let w = pts(stitch(&front)[5]);
        let along = len(xy(&w[0]), xy(&w[1])) + len(xy(&w[2]), xy(&w[3]));
        assert!(near(along, wq, 2.0), "front waist {along} vs {wq}");
    }
}

#[test]
fn grain_and_label_stay_clear_of_the_dart() {
    for m in sizes() {
        let (front, back, _) = pieces(&m);
        for piece in [&front, &back] {
            let d = pts(one(piece, Role::Dart));
            let (lo, hi) = (d[2].x.value, d[0].x.value);
            let apex = d[1].y.value;
            let g = pts(one(piece, Role::Grain))[0].x.value;
            assert!(g < lo - 5.0, "{}: grain {g} vs dart {lo}", piece.name);
            let l = &piece.labels[0];
            assert!(
                l.at.y.value - l.height > apex,
                "{}: label over the dart",
                piece.name
            );
            let _ = hi;
        }
    }
}

#[test]
fn invalid_measurements_name_their_field() {
    let d = BodiceMeasurements::default;
    let cases: Vec<(BodiceMeasurements, &str)> = vec![
        (BodiceMeasurements { bust: 0.0, ..d() }, "bust"),
        (
            BodiceMeasurements {
                waist: 900.0,
                ..d()
            },
            "waist",
        ),
        (
            BodiceMeasurements {
                back_length: 300.0,
                ..d()
            },
            "back_length",
        ),
        (
            BodiceMeasurements {
                shoulder_width: 200.0,
                ..d()
            },
            "shoulder_width",
        ),
        (
            BodiceMeasurements {
                shoulder_width: 420.0,
                ..d()
            },
            "shoulder_width",
        ),
        (BodiceMeasurements { neck: 200.0, ..d() }, "neck"),
        (
            BodiceMeasurements {
                seam_allowance: 31.0,
                ..d()
            },
            "seam_allowance",
        ),
        (
            BodiceMeasurements {
                bust: 2100.0,
                ..d()
            },
            "bust",
        ),
    ];
    for (m, field) in cases {
        assert_eq!(bodice_block(&m).unwrap_err().0, field, "{m:?}");
    }
    assert!(bodice_block(&d()).is_ok());
}

#[test]
fn warnings_for_unusual_values() {
    let m = BodiceMeasurements {
        bust: 1400.0,
        waist: 640.0,
        shoulder_width: 400.0,
        ..BodiceMeasurements::default()
    };
    let w: Vec<String> = warnings_bodice(&m).into_iter().map(|(f, _)| f).collect();
    assert!(
        w.contains(&"bust".to_string()) && w.contains(&"waist".to_string()),
        "{w:?}"
    );
    assert!(warnings_bodice(&BodiceMeasurements::default()).is_empty());
}

#[test]
fn params_reference_the_size_table() {
    let m = BodiceMeasurements::default();
    let ps = bodice_params(&m, Some("9"));
    let find = |n: &str| ps.iter().find(|p| p.name == n).unwrap();
    assert_eq!(find("bust").expression_text(), "size9_bust");
    assert_eq!(find("waist").expression_text(), "size9_waist");
    assert_eq!(find("size11_bust").expression_text(), "860 mm");
    assert_eq!(find("neck").expression_text(), "370 mm");
    assert!(
        ps.iter()
            .all(|p| p.name != "hip" && !p.name.ends_with("_hip"))
    );
    let custom = bodice_params(&m, None);
    assert_eq!(
        custom
            .iter()
            .find(|p| p.name == "bust")
            .unwrap()
            .expression_text(),
        "830 mm"
    );
}

#[test]
fn raised_underarm_moves_side_point_along_the_side_seam() {
    let m = BodiceMeasurements::default();
    let base = bodice_block(&m).unwrap();
    assert_eq!(
        format!(
            "{:?}",
            bodice_block_raised(&m, 0.0).unwrap()[0].paths[3].curve
        ),
        format!("{:?}", base[0].paths[3].curve)
    );
    for r in [20.0, -20.0] {
        let up = bodice_block_raised(&m, r).unwrap();
        for k in 0..2 {
            let pts = |p: &Piece, i: usize| match &p.paths[i].curve {
                Curve::Spline { pts } | Curve::Polyline { pts, .. } => pts
                    .iter()
                    .map(|q| (q.x.value, q.y.value))
                    .collect::<Vec<_>>(),
            };
            let (a0, a1) = (pts(&base[k], 3), pts(&up[k], 3));
            assert!((a1[3].1 - a0[3].1 - r).abs() < 1e-9);
            assert!((a1[2].1 - a0[2].1 - r).abs() < 1e-9);
            assert_eq!(a1[0], a0[0]);
            // 脇線の傾きは同じ、始点は袖ぐりの終点
            let (s0, s1) = (pts(&base[k], 4), pts(&up[k], 4));
            assert_eq!(s1[0], a1[3]);
            let slope = |s: &Vec<(f64, f64)>| (s[0].0 - s[1].0) / (s[0].1 - s[1].1);
            assert!((slope(&s0) - slope(&s1)).abs() < 1e-9);
            // 縫い代の元線も同じ
            assert_eq!(pts(&up[k], 9), a1);
        }
    }
    assert!(bodice_block_raised(&m, 31.0).is_err());
    assert!(bodice_block_raised(&m, -31.0).is_err());
}

#[test]
fn narrowed_shoulder_keeps_slope_and_neck_point() {
    let m = BodiceMeasurements::default();
    let base = bodice_block(&m).unwrap();
    let pts = |p: &Piece, i: usize| match &p.paths[i].curve {
        Curve::Spline { pts } | Curve::Polyline { pts, .. } => pts
            .iter()
            .map(|q| (q.x.value, q.y.value))
            .collect::<Vec<_>>(),
    };
    for (r, n) in [(0.0, 20.0), (20.0, 30.0), (-30.0, 30.0)] {
        let s = bodice_block_sleeveless(&m, r, n).unwrap();
        for k in 0..2 {
            let (a, b) = (pts(&base[k], 2), pts(&s[k], 2));
            assert_eq!(a[0], b[0]);
            let l = |q: &Vec<(f64, f64)>| (q[1].0 - q[0].0).hypot(q[1].1 - q[0].1);
            assert!((l(&a) - l(&b) - n).abs() < 1e-9);
            let sl = |q: &Vec<(f64, f64)>| (q[1].1 - q[0].1) / (q[1].0 - q[0].0);
            assert!((sl(&a) - sl(&b)).abs() < 1e-9);
            // 袖ぐりは肩先から始まり、縫い代の元線も同じ
            assert_eq!(pts(&s[k], 3)[0], b[1]);
            assert_eq!(pts(&s[k], 9), pts(&s[k], 3));
        }
    }
    assert!(bodice_block_sleeveless(&m, 0.0, -1.0).is_err());
    assert!(bodice_block_sleeveless(&m, 0.0, 31.0).is_err());
    assert_eq!(
        format!(
            "{:?}",
            bodice_block_sleeveless(&m, 0.0, 0.0).unwrap()[1].paths
        ),
        format!("{:?}", base[1].paths)
    );
}

#[test]
fn front_opening_adds_extension_and_buttons() {
    let m = BodiceMeasurements::default();
    let base = bodice_block(&m).unwrap();
    assert_eq!(
        format!(
            "{:?}",
            bodice_block_opening(&m, 0.0, 0.0, 0.0, 5, 0.0).unwrap()[0].paths
        ),
        format!("{:?}", base[0].paths)
    );
    let pts = |p: &Piece, i: usize| match &p.paths[i].curve {
        Curve::Spline { pts } | Curve::Polyline { pts, .. } => pts
            .iter()
            .map(|q| (q.x.value, q.y.value))
            .collect::<Vec<_>>(),
    };
    let o = bodice_block_opening(&m, 0.0, 0.0, 20.0, 5, 0.0).unwrap();
    let f = &o[0];
    let edge = pts(f, 0);
    assert_eq!(edge.len(), 3);
    assert!(
        (edge[0].0 + 20.0).abs() < 1e-9
            && (edge[1].0 + 20.0).abs() < 1e-9
            && edge[2].0.abs() < 1e-9
    );
    let waist = pts(f, 5);
    assert_eq!(*waist.last().unwrap(), edge[0]);
    assert_eq!(pts(f, 6), edge);
    assert!(!crate::geom::self_intersects(&crate::geom::contour(
        f,
        Role::Stitch,
        crate::geom::PER
    )));
    // 合印は元の 1 本 + 前中心 2 本 + ボタン 5 本、後ろは変わらない
    let notches = |p: &Piece| p.paths.iter().filter(|q| q.role == Role::Notch).count();
    assert_eq!(notches(f), notches(&base[0]) + 2 + 5);
    assert_eq!(format!("{:?}", o[1].paths), format!("{:?}", base[1].paths));
    assert!(bodice_block_opening(&m, 0.0, 0.0, 5.0, 5, 0.0).is_err());
    assert_eq!(
        bodice_block_opening(&m, 0.0, 0.0, 20.0, 9, 0.0)
            .unwrap_err()
            .0,
        "buttons"
    );
}

#[test]
fn long_bodice_extends_below_the_waist() {
    let p = |piece: &Piece, i: usize| -> Vec<(f64, f64)> {
        pts(stitch(piece)[i]).iter().map(xy).collect()
    };
    for l in [100.0, 200.0, 300.0] {
        for ext in [0.0, 20.0] {
            let m = BodiceMeasurements {
                below_waist: l,
                ..BodiceMeasurements::default()
            };
            let o = bodice_block_opening(&m, 0.0, 0.0, ext, 5, 0.0).unwrap();
            let (f, b) = (&o[0], &o[1]);
            let d = hip_out(&m);
            // 脇線の長さは前後で同じ、点の数は腰の高さより下なら 4
            let (sf, sb) = (p(f, 4), p(b, 4));
            let n = if l > HIP_DEPTH { 4 } else { 3 };
            assert_eq!((sf.len(), sb.len()), (n, n));
            let length = |v: &[(f64, f64)]| v.windows(2).map(|w| len(w[0], w[1])).sum::<f64>();
            // ウエストより下（足した分）は前後で同じ長さ
            assert!(near(length(&sf[1..]), length(&sb[1..]), 1e-6));
            // 裾の高さ: 脇で −L、前中心で −drop − L、後ろ中心で −L
            assert!(near(sf.last().unwrap().1, -l, 1e-9));
            let hf = p(f, 5);
            assert!(near(hf[1].1, -m.bust / 40.0 - l, 1e-9));
            assert!(near(p(b, 5)[1].1, -l, 1e-9));
            // 裾の幅の和（脇の x − 中心の x）
            let dx = b
                .paths
                .iter()
                .find(|q| q.role == Role::Stitch)
                .map(|q| pts(q)[0].x.value)
                .unwrap();
            let widths = hf[0].0 + (p(b, 5)[0].0 - dx);
            let sx_sum =
                (4.0 * (m.bust + m.bust_ease) / 4.0 + 2.0 * (m.waist + m.waist_ease) / 4.0) / 3.0;
            assert!(near(
                widths,
                sx_sum + 2.0 * d * l.min(HIP_DEPTH) / HIP_DEPTH,
                1e-6
            ));
            // フィッシュアイダーツは 5 点で閉じ、身頃の内側
            for piece in [f, b] {
                let dart: Vec<_> = pts(one(piece, Role::Dart)).iter().map(xy).collect();
                assert_eq!(dart.len(), 5);
                assert_eq!(dart[0], dart[4]);
                let ring = crate::geom::contour(piece, Role::Stitch, crate::geom::PER);
                assert!(!crate::geom::self_intersects(&ring));
                assert!(dart[3].1 > -l);
            }
            // 縫い代の線の裾は (裾の折り代 − 縫い代) だけ下
            let ab: Vec<&Path> = f
                .paths
                .iter()
                .filter(|q| q.role == Role::AllowanceBase)
                .collect();
            let a5: Vec<_> = pts(ab[5]).iter().map(xy).collect();
            assert!(near(
                a5[1].1,
                hf[1].1 - (m.top_hem - m.seam_allowance),
                1e-9
            ));
            // 前後が重ならない
            let maxf = crate::geom::contour(f, Role::AllowanceBase, crate::geom::PER)
                .iter()
                .map(|q| q.0)
                .fold(f64::MIN, f64::max);
            let minb = crate::geom::contour(b, Role::AllowanceBase, crate::geom::PER)
                .iter()
                .map(|q| q.0)
                .fold(f64::MAX, f64::min);
            assert!(maxf + 2.0 * m.seam_allowance < minb);
        }
    }
    // 範囲外
    for (bad, field) in [
        (
            BodiceMeasurements {
                below_waist: 30.0,
                ..BodiceMeasurements::default()
            },
            "below_waist",
        ),
        (
            BodiceMeasurements {
                below_waist: 100.0,
                top_hem: 5.0,
                ..BodiceMeasurements::default()
            },
            "top_hem",
        ),
        (
            BodiceMeasurements {
                below_waist: 200.0,
                hip: 480.0,
                hip_ease: 0.0,
                ..BodiceMeasurements::default()
            },
            "hip",
        ),
    ] {
        assert_eq!(
            bodice_block_opening(&bad, 0.0, 0.0, 0.0, 5, 0.0)
                .unwrap_err()
                .0,
            field
        );
    }
}

#[test]
fn square_neck_is_a_three_point_polyline() {
    for depth in [50.0, 90.0] {
        let m = BodiceMeasurements {
            neck_square: depth,
            ..BodiceMeasurements::default()
        };
        let base = bodice_block(&BodiceMeasurements::default()).unwrap();
        let p = bodice_block(&m).unwrap();
        let neck = stitch(&p[0])[1];
        assert!(matches!(neck.curve, Curve::Polyline { .. }));
        let q: Vec<_> = pts(neck).iter().map(xy).collect();
        let b: Vec<_> = pts(stitch(&base[0])[1]).iter().map(xy).collect();
        assert_eq!(q.len(), 3);
        assert!(near(q[0].1, b[0].1 - depth, 1e-9) && near(q[1].1, q[0].1, 1e-9));
        assert!(near(q[1].0, q[2].0, 1e-9) && q[2] == b[2]);
        // 後ろは変わらない
        assert_eq!(format!("{:?}", p[1].paths), format!("{:?}", base[1].paths));
        // 衿ぐりの見返し: 内側の角は外側の角から幅だけ内、内側も折れ線
        let f = crate::facing::neck_facings(&m, 40.0, 0.0, 0.0, 0.0).unwrap();
        let ff = &f[0];
        let st: Vec<&Path> = ff.paths.iter().filter(|x| x.role == Role::Stitch).collect();
        assert!(
            matches!(st[1].curve, Curve::Polyline { .. })
                && matches!(st[3].curve, Curve::Polyline { .. })
        );
        let o: Vec<_> = pts(st[1]).iter().map(xy).collect();
        let i: Vec<_> = pts(st[3]).iter().map(xy).collect();
        assert!(near(o[1].1 - i[1].1, 40.0, 1e-9) && i[1].0 > o[1].0);
        assert!(!crate::geom::self_intersects(&crate::geom::contour(
            ff,
            Role::Stitch,
            crate::geom::PER
        )));
    }
    assert_eq!(
        validate_bodice(&BodiceMeasurements {
            neck_square: 10.0,
            ..BodiceMeasurements::default()
        })
        .unwrap_err()
        .0,
        "neck_square"
    );
    assert_eq!(
        validate_bodice(&BodiceMeasurements {
            neck_square: 50.0,
            neck_v: 50.0,
            ..BodiceMeasurements::default()
        })
        .unwrap_err()
        .0,
        "neck_square"
    );
}

#[test]
fn dartless_keeps_the_dart_excess_in_the_waist() {
    for below in [0.0, 250.0] {
        let m = BodiceMeasurements {
            below_waist: below,
            ..BodiceMeasurements::default()
        };
        let d = BodiceMeasurements {
            dartless: 1.0,
            ..m.clone()
        };
        let (a, b) = (bodice_block(&m).unwrap(), bodice_block(&d).unwrap());
        for (pa, pb) in a.iter().zip(&b) {
            assert!(pa.paths.iter().any(|p| p.role == Role::Dart));
            assert!(!pb.paths.iter().any(|p| p.role == Role::Dart));
            // 脇のウエストの点は同じ（脇のしぼりはそのまま）
            let side = |p: &Piece| xy(&pts(stitch(p)[4])[1]);
            assert_eq!(side(pa), side(pb));
        }
    }
    // ダーツの幅の注意はダーツなしでは出ない
    let wide = BodiceMeasurements {
        waist: 400.0,
        ..BodiceMeasurements::default()
    };
    assert!(warnings_bodice(&wide).iter().any(|w| w.0 == "waist"));
    let wide = BodiceMeasurements {
        dartless: 1.0,
        ..wide
    };
    assert!(!warnings_bodice(&wide).iter().any(|w| w.0 == "waist"));
}

#[test]
fn flare_hem_keeps_the_seam_length_and_squares_the_corner() {
    // 裾広がり（C-14・C-15）: 脇の腰から下は長さがそのまま、裾は脇で直角に出て、まっすぐな裾の線に戻る
    for (center, base) in [
        ((0.0f64, -600.0f64), (300.0f64, -600.0f64)),
        ((0.0, -620.0), (280.0, -600.0)),
    ] {
        for flare in [10.0, 30.0, 60.0, 100.0] {
            let hip = (base.0, -200.0);
            let v = flare_hem(hip, 400.0, flare, center, base);
            assert_eq!(v.len(), HEM_FLARE_STEPS + 1);
            let s = v[0];
            assert!((s.0 - hip.0 - flare).abs() < 1e-9);
            assert!(((s.0 - hip.0).hypot(s.1 - hip.1) - 400.0).abs() < 1e-9);
            // 終わりは、まっすぐなときの脇の角から裾の線に沿って flare 入った点
            let e = v[HEM_FLARE_STEPS];
            let l = f64::hypot(center.0 - base.0, center.1 - base.1);
            let want = (
                base.0 + flare * (center.0 - base.0) / l,
                base.1 + flare * (center.1 - base.1) / l,
            );
            assert!((e.0 - want.0).abs() < 1e-9 && (e.1 - want.1).abs() < 1e-9);
            // 中心へ向かって、上がらずに進む
            assert!(
                v.windows(2)
                    .all(|w| w[1].0 < w[0].0 && w[1].1 <= w[0].1 + 1e-9)
            );
            // 脇で直角（最初の折れ線の向きで ±3°）
            let (ux, uy) = ((s.0 - hip.0) / 400.0, (s.1 - hip.1) / 400.0);
            let (hx, hy) = (v[1].0 - s.0, v[1].1 - s.1);
            assert!(((ux * hx + uy * hy) / hx.hypot(hy)).abs() < 3f64.to_radians().sin());
        }
    }
}

#[test]
fn hem_flare_is_for_the_coat_with_enough_length() {
    let mut m = BodiceMeasurements {
        below_waist: 600.0,
        hip_ease: 180.0,
        bust_ease: 200.0,
        waist_ease: 160.0,
        top_hem: 50.0,
        hem_flare: 60.0,
        ..Default::default()
    };
    // コートでなければ断る（丈とゆとりがふつうの範囲でも）
    let plain = BodiceMeasurements {
        below_waist: 300.0,
        ..m.clone()
    };
    assert_eq!(validate_long(&plain).unwrap_err().0, "hem_flare");
    assert_eq!(
        flare_rise(&BodiceMeasurements {
            hem_flare: 0.0,
            ..m.clone()
        }),
        0.0
    );
    m.coat = 1.0;
    assert!(validate_long(&m).is_ok());
    assert!((flare_rise(&m) - (400.0 - (400.0f64 * 400.0 - 3600.0).sqrt())).abs() < 1e-12);
    for bad in [5.0, 100.5, -10.0, f64::NAN] {
        m.hem_flare = bad;
        assert_eq!(validate_long(&m).unwrap_err().0, "hem_flare", "{bad}");
    }
    m.hem_flare = 60.0;
    m.below_waist = 449.0;
    assert_eq!(validate_long(&m).unwrap_err().0, "hem_flare");
    m.below_waist = 450.0;
    assert!(validate_long(&m).is_ok());
    // 既定（0）の型紙は、コートの印だけのときと同じ
    m.hem_flare = 0.0;
    let a = bodice_block(&m).unwrap();
    let b = bodice_block(&BodiceMeasurements {
        hem_flare: 60.0,
        ..m.clone()
    })
    .unwrap();
    assert_ne!(format!("{a:?}"), format!("{b:?}"));
    let c = bodice_block(&BodiceMeasurements {
        hem_flare: 0.0,
        ..m.clone()
    })
    .unwrap();
    assert_eq!(format!("{a:?}"), format!("{c:?}"));
}

/// 切り替えなしのシャツワンピース（仮の決め B-47）: 印を入れたときだけ、ウエストから下の丈を 90 cm まで伸ばせる。
/// 腰囲のゆとりの上限と裾広がり（コートだけ）は変わらない。形は印で変わらない。
#[test]
fn shirt_dress_flag_only_widens_the_length_range() {
    let mut m = BodiceMeasurements {
        below_waist: 600.0,
        ..BodiceMeasurements::default()
    };
    assert_eq!(validate_long(&m).unwrap_err().0, "below_waist");
    m.shirt_dress = 1.0;
    assert!(validate_long(&m).is_ok());
    m.below_waist = SHIRT_DRESS_BELOW_MAX;
    assert!(validate_long(&m).is_ok());
    m.below_waist = SHIRT_DRESS_BELOW_MAX + 1.0;
    assert_eq!(validate_long(&m).unwrap_err().0, "below_waist");
    m.below_waist = 600.0;
    m.hip_ease = HIP_EASE_MAX + 10.0;
    assert_eq!(validate_long(&m).unwrap_err().0, "hip_ease");
    m.hip_ease = 60.0;
    m.hem_flare = 60.0;
    assert_eq!(validate_long(&m).unwrap_err().0, "hem_flare");
    // 40 cm までの形は、印があってもなくても同じ
    let short = BodiceMeasurements {
        below_waist: 400.0,
        ..BodiceMeasurements::default()
    };
    let flagged = BodiceMeasurements {
        shirt_dress: 1.0,
        ..short.clone()
    };
    assert_eq!(
        format!("{:?}", bodice_block(&short).unwrap()),
        format!("{:?}", bodice_block(&flagged).unwrap())
    );
}

/// 脇スリットの線の番号（仮の決め B-49）: `side_slit` は 5 本目（番号 4）の脇。番号と欄の名前を渡す形は、
/// 同じ番号なら同じ形で、脇でない線を渡すと欄の名前つきで止まる。
#[test]
fn side_slit_at_takes_the_side_index_and_field() {
    use crate::slit::{side_slit, side_slit_at};
    let m = BodiceMeasurements {
        below_waist: 600.0,
        shirt_dress: 1.0,
        ..BodiceMeasurements::default()
    };
    let pieces = bodice_block(&m).unwrap();
    for name in ["FrontBodice", "BackBodice"] {
        let p = pieces.iter().find(|p| p.name == name).unwrap();
        let (mut a, mut b) = (p.clone(), p.clone());
        let ya = side_slit(&mut a, 150.0).unwrap();
        let yb = side_slit_at(&mut b, 150.0, 4, "shirt_side_slit").unwrap();
        assert_eq!(ya, yb);
        assert!((ya - (-600.0 + 150.0)).abs() < 30.0, "{name}: {ya}");
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        // 合印が 1 本増える
        assert_eq!(b.paths.len(), p.paths.len() + 1);
        let mut c = p.clone();
        let e = side_slit_at(&mut c, 150.0, 3, "shirt_side_slit").unwrap_err();
        assert_eq!(e.0, "shirt_side_slit");
        assert_eq!(format!("{c:?}"), format!("{p:?}"));
    }
}
