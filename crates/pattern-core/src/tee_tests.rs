use super::*;
/// ブラウザ版の号数の表（pattern-web の WEB_SIZES と同じ: 号, ウエスト, ヒップ, 胸囲, 肩幅）。
const WEB_SIZES: [(&str, f64, f64, f64, f64); 6] = [
    ("5", 580.0, 840.0, 770.0, 370.0),
    ("7", 610.0, 870.0, 800.0, 380.0),
    ("9", 640.0, 910.0, 830.0, 380.0),
    ("11", 670.0, 950.0, 860.0, 380.0),
    ("13", 700.0, 980.0, 890.0, 380.0),
    ("15", 730.0, 1010.0, 920.0, 380.0),
];

fn sized(name: &str) -> TeeMeasurements {
    let &(_, _w, h, b, sw) = WEB_SIZES.iter().find(|s| s.0 == name).unwrap();
    TeeMeasurements {
        bust: b,
        hip: h,
        shoulder_width: sw,
        ..TeeMeasurements::default()
    }
}

#[test]
fn default_tee_has_four_pieces_and_matching_cap() {
    let (ps, info) = tee_pieces(&TeeMeasurements::default()).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["FrontTee", "BackTee", "TeeSleeve", "NeckRib"]);
    // 袖山の半分の長さが前後の袖ぐりと合う（ニットなのでいせなし）
    assert!(
        (info.cap_front - info.armhole_front).abs() < 0.5,
        "{info:?}"
    );
    assert!((info.cap_back - info.armhole_back).abs() < 0.5, "{info:?}");
    assert!((info.rib_length - info.neckline * 0.85).abs() < 1e-6);
    // 袖山は低め（9〜12 cm）
    assert!((80.0..130.0).contains(&info.cap_height), "{info:?}");
    for p in &ps {
        let c = geom::contour(p, Role::Stitch, geom::PER);
        assert!(!geom::self_intersects(&c), "{}", p.name);
        let a = geom::contour(p, Role::AllowanceBase, geom::PER);
        assert!(!geom::self_intersects(&a), "{}", p.name);
    }
}

#[test]
fn every_size_drafts_without_warnings() {
    for &(name, ..) in WEB_SIZES.iter() {
        let m = sized(name);
        let (ps, info) = tee_pieces(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(ps.len(), 4);
        assert!(
            warnings_tee(&m).is_empty(),
            "{name}: {:?}",
            warnings_tee(&m)
        );
        assert!((info.cap_front - info.armhole_front).abs() < 0.5, "{name}");
    }
}

#[test]
fn out_of_range_values_name_their_field() {
    let d = TeeMeasurements::default();
    for (m, field) in [
        (
            TeeMeasurements {
                bust: 0.0,
                ..d.clone()
            },
            "bust",
        ),
        (
            TeeMeasurements {
                rib_ratio: 1.5,
                ..d.clone()
            },
            "rib_ratio",
        ),
        (
            TeeMeasurements {
                neck_drop: 120.0,
                armhole_drop: 0.0,
                back_length: 300.0,
                ..d.clone()
            },
            "neck_drop",
        ),
        (
            TeeMeasurements {
                shoulder_width: 500.0,
                bust: 700.0,
                bust_ease: -40.0,
                ..d.clone()
            },
            "shoulder_width",
        ),
        (
            TeeMeasurements {
                cuff_width: 450.0,
                ..d.clone()
            },
            "cuff_width",
        ),
        (
            TeeMeasurements {
                sleeve_length: 120.0,
                ..d.clone()
            },
            "sleeve_length",
        ),
        (
            TeeMeasurements {
                hem: 5.0,
                ..d.clone()
            },
            "hem",
        ),
    ] {
        let e = tee_pieces(&m)
            .err()
            .unwrap_or_else(|| panic!("{field} should fail"));
        assert_eq!(e.0, field, "{e:?}");
    }
}

#[test]
fn long_sleeve_and_short_body() {
    let m = TeeMeasurements {
        sleeve_length: 600.0,
        cuff_width: 200.0,
        below_waist: 120.0,
        ..TeeMeasurements::default()
    };
    let (ps, _) = tee_pieces(&m).unwrap();
    for p in &ps {
        assert!(
            !geom::self_intersects(&geom::contour(p, Role::AllowanceBase, geom::PER)),
            "{}",
            p.name
        );
    }
}

fn parka(name: &str) -> TeeMeasurements {
    TeeMeasurements {
        raglan: 1.0,
        hood: 1.0,
        sleeve_length: 600.0,
        cuff_width: 220.0,
        below_waist: 260.0,
        bust_ease: 120.0,
        ..sized(name)
    }
}

fn closed_ok(ps: &[Piece]) {
    for p in ps {
        for role in [Role::Stitch, Role::AllowanceBase] {
            let c = geom::contour(p, role, geom::PER);
            assert!(!geom::self_intersects(&c), "{} {role:?}", p.name);
        }
    }
}

#[test]
fn raglan_and_hood_draft_for_every_size_and_option() {
    for &(name, ..) in WEB_SIZES.iter() {
        for ease in [40.0, 120.0, 150.0] {
            for drop in [0.0, 60.0] {
                for widen in [0.0, 40.0] {
                    for len in [200.0, 600.0] {
                        let m = TeeMeasurements {
                            bust_ease: ease,
                            armhole_drop: drop,
                            neck_widen: widen,
                            sleeve_length: len,
                            cuff_width: 220.0,
                            ..parka(name)
                        };
                        let (ps, _) = tee_pieces(&m).unwrap_or_else(|e| {
                            panic!("{name} {ease} {drop} {widen} {len}: {e:?}")
                        });
                        let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
                        assert_eq!(names, ["FrontTee", "BackTee", "TeeSleeve", "Hood"]);
                        closed_ok(&ps);
                    }
                }
            }
        }
    }
}

#[test]
fn raglan_lines_and_necklines_match() {
    let m = parka("9");
    for front in [true, false] {
        let h = half(&m, front);
        let rg = raglan_half(&h);
        let (ah, nh) = half_lengths(&h);
        // 身頃に残る衿ぐり（半分）+ 袖へ移す衿ぐり = もとの衿ぐりの半分
        let body = spline_len(&rg.neck_body) / 2.0;
        let sl = spline_len(&rg.neck_sleeve_pts);
        assert!(
            (body + sl - nh).abs() < 1.0,
            "{front}: {body} + {sl} vs {nh}"
        );
        assert!((sl - rg.sleeve_neck).abs() < 1.0);
        // 袖ぐりの下の部分は脇から NOTCH_AT
        assert!((spline_len(&rg.arm_low) - NOTCH_AT * ah).abs() < 1.0);
    }
    // 袖の袖下からラグラン線の端までが、身頃の脇から A までと合う（差 5 mm 未満）
    let hf = half(&m, true);
    let hb = half(&m, false);
    let (ahf, _) = half_lengths(&hf);
    let (ahb, _) = half_lengths(&hb);
    let ch = TEE_CAP_RATIO * (ahf + ahb);
    let (mut wb, mut wf) = (ahb * 0.9, ahf * 0.9);
    for _ in 0..6 {
        wb = solve_width(ahb, |w| cap_halves(&cap_points(w, wf, ch, 600.0)).0);
        wf = solve_width(ahf, |w| cap_halves(&cap_points(wb, w, ch, 600.0)).1);
    }
    let cap = cap_points(wb, wf, ch, 600.0);
    let (rgf, rgb) = (raglan_half(&hf), raglan_half(&hb));
    let sl = sleeve_raglan(&hf, &hb, &rgf, &rgb, &cap, ahf, ahb, 600.0 - ch).unwrap();
    let low_b = spline_len(&sl.paths[0].1);
    let low_f = spline_len(&sl.paths[7].1);
    assert!((low_b - spline_len(&rgb.arm_low)).abs() < 5.0, "{low_b}");
    assert!((low_f - spline_len(&rgf.arm_low)).abs() < 5.0, "{low_f}");
    // ラグラン線は回して移すだけなので長さが同じ
    assert!((spline_len(&sl.paths[1].1) - spline_len(&rgb.rag)).abs() < 0.1);
    // 肩のダーツが開いている（前と後ろの首の横が離れている）
    let (p, q) = (sl.paths[3].1[0], sl.paths[4].1[1]);
    assert!((p.0 - q.0).hypot(p.1 - q.1) > 15.0, "{p:?} {q:?}");
}

#[test]
fn hood_base_matches_half_neckline_and_rib_is_dropped() {
    let m = parka("9");
    let (ps, info) = tee_pieces(&m).unwrap();
    let hood = ps.iter().find(|p| p.name == "Hood").unwrap();
    // 付け線（最後から 2 本目の縫い線のスプライン）の長さ = 衿ぐりの半分
    let base = hood
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .nth(2)
        .unwrap();
    let pts: Vec<P> = match &base.curve {
        Curve::Spline { pts } => pts.iter().map(|p| (p.x.value, p.y.value)).collect(),
        _ => panic!(),
    };
    assert!((spline_len(&pts) - info.neckline / 2.0).abs() < 0.5);
    assert!(ps.iter().all(|p| p.name != "NeckRib"));
    // 前の衿ぐりを深くするとフードが浅すぎて作れない
    let deep = TeeMeasurements {
        neck_drop: 90.0,
        neck_widen: 40.0,
        hood_width: 200.0,
        ..m
    };
    assert_eq!(tee_pieces(&deep).unwrap_err().0, "hood_width");
}

/// 袖丈が袖山の高さに近い袖でも、地の目線が消えない（208: 110 号・胸囲 67.2 cm で用尺が止まった）。
#[test]
fn short_underarm_sleeve_keeps_its_grain_line() {
    // ふつうの袖は今までどおり（袖口の 4 cm 上から袖下まで）
    assert_eq!(sleeve_grain(200.0, 100.0), (40.0, 100.0));
    assert_eq!(sleeve_grain(190.0, 100.0), (40.0, 90.0));
    for raglan in [0.0, 1.0] {
        for bust in [770.0, 830.0, 920.0, 1000.0] {
            let base = TeeMeasurements {
                bust,
                hip: bust + 80.0,
                raglan,
                ..TeeMeasurements::default()
            };
            let mut drawn = 0;
            for len in (60..=400).step_by(3).map(f64::from) {
                let Ok((ps, _)) = tee_pieces(&TeeMeasurements {
                    sleeve_length: len,
                    ..base.clone()
                }) else {
                    continue;
                };
                drawn += 1;
                let sl = ps.iter().find(|p| p.name == "TeeSleeve").unwrap();
                let g = sl.paths.iter().find(|p| p.role == Role::Grain).unwrap();
                let pts = geom::control_points(g);
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                assert_eq!(a.0, b.0, "bust {bust} len {len}");
                assert!(b.1 - a.1 >= 49.9, "bust {bust} len {len}: {a:?} {b:?}");
                // 袖口より上、袖山の頂点より下（袖の中心の線の上）
                let ys: Vec<f64> = sl
                    .paths
                    .iter()
                    .filter(|p| p.role == Role::Stitch)
                    .flat_map(geom::control_points)
                    .filter(|q| (q.0 - a.0).abs() < 1e-6)
                    .map(|q| q.1)
                    .collect();
                let top = ys.iter().cloned().fold(f64::MIN, f64::max);
                let cuff = sl
                    .paths
                    .iter()
                    .filter(|p| p.role == Role::Stitch)
                    .flat_map(geom::control_points)
                    .map(|q| q.1)
                    .fold(f64::MAX, f64::min);
                assert!(
                    a.1 > cuff + 10.0 && b.1 < top - 5.0,
                    "bust {bust} len {len}"
                );
            }
            assert!(drawn > 30, "bust {bust}: {drawn}");
        }
    }
}
