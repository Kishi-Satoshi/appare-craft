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

/// ラグランの縫い線（脇・袖下の端から衿ぐりまで）が、前・後ろとも身頃と袖で同じ長さ（差 0.05 mm 未満。T-19）。
/// 肩のダーツの 2 本の辺は同じ長さ（差 0.5 mm 未満）で、身頃の肩線から 2 mm 以内。
fn seams_match(m: &TeeMeasurements, ps: &[Piece], what: &str) {
    let r = raglan_seams(m, ps).unwrap_or_else(|| panic!("{what}: ラグランの線が測れない"));
    assert!(r.front > 100.0 && r.back > r.front, "{what}: {r:?}");
    assert!((r.front - r.sleeve_front).abs() < 0.05, "{what}: {r:?}");
    assert!((r.back - r.sleeve_back).abs() < 0.05, "{what}: {r:?}");
    let s: Vec<f64> = ps[2]
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(|q| geom::length(&geom::sample(q, geom::PER)))
        .collect();
    let h = half(m, false);
    let shoulder = (h.sp.0 - h.snp.0).hypot(h.sp.1 - h.snp.1);
    assert!(
        (s[4] - s[5]).abs() < 0.5,
        "{what}: ダーツ {} {}",
        s[4],
        s[5]
    );
    assert!((s[4] - shoulder).abs() < 2.0, "{what}: {} {shoulder}", s[4]);
}

/// T シャツのラグラン袖（フードなし・あり、完成形「ラグランパーカー」の値も）: どの号・ゆとり・袖ぐり・衿ぐりでも、
/// 作れたものはラグランの縫い線が身頃と袖で合う（T-19）。号の値そのまま（T シャツの既定とパーカーの値）は必ず作れる。
#[test]
fn raglan_seams_match_for_every_size_and_option() {
    let mut drawn = 0;
    for &(name, ..) in WEB_SIZES.iter() {
        for hood in [0.0, 1.0] {
            for base in [
                TeeMeasurements {
                    raglan: 1.0,
                    ..sized(name)
                },
                parka(name),
            ] {
                for ease in [-80.0, -40.0, 0.0, 60.0, 180.0] {
                    for drop in [0.0, 10.0, 30.0, 60.0] {
                        for (nd, nw) in [(0.0, 0.0), (30.0, 0.0), (0.0, 20.0), (40.0, 40.0)] {
                            let m = TeeMeasurements {
                                hood,
                                bust_ease: base.bust_ease + ease,
                                armhole_drop: base.armhole_drop + drop,
                                neck_drop: base.neck_drop + nd,
                                neck_widen: base.neck_widen + nw,
                                ..base.clone()
                            };
                            let what = format!("{name} {hood} {ease} {drop} {nd} {nw}");
                            let (ps, _) = match tee_pieces(&m) {
                                Ok(x) => x,
                                Err(e) => {
                                    // 合わせる前の形で作れたものは、合わせても作れる（長さ合わせが理由で断られない）
                                    assert!(
                                        validate_tee(&m).is_err()
                                            || tee_build_fit(&m, false).is_err(),
                                        "{what}: {e:?}"
                                    );
                                    assert!(
                                        ease != 0.0 || drop != 0.0 || nd != 0.0 || nw != 0.0,
                                        "{what}: {e:?}"
                                    );
                                    continue;
                                }
                            };
                            drawn += 1;
                            seams_match(&m, &ps, &what);
                            closed_ok(&ps);
                        }
                    }
                }
            }
        }
    }
    // 半分以上の組み合わせが作れる（断られるのは、ゆとりの範囲の外・フードが浅すぎる・肩幅が広すぎるとき）
    assert!(drawn > 1000, "{drawn}");
}

/// ふつうの袖には `raglan_seams` は値を返さない。
#[test]
fn raglan_seams_is_none_for_a_set_in_sleeve() {
    let m = TeeMeasurements::default();
    let (ps, _) = tee_pieces(&m).unwrap();
    assert_eq!(raglan_seams(&m, &ps), None);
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
                        seams_match(&m, &ps, &format!("{name} {ease} {drop} {widen} {len}"));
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
    // 袖の袖下からラグラン線の端までが、身頃の脇から A までと合う（T-19: 差 0.05 mm 未満。
    // 合わせる前の形 `fit = false` は 5 mm 未満で、228 より前の T シャツの出力）
    let hf = half(&m, true);
    let hb = half(&m, false);
    let (ahf, _) = half_lengths(&hf);
    let (ahb, _) = half_lengths(&hb);
    let ch = TEE_CAP_RATIO * (ahf + ahb);
    let (mut wb, mut wf) = (ahb * 0.9, ahf * 0.9);
    for _ in 0..6 {
        wb = solve_width(ahb, |w| cap_halves(&cap_points(w, wf, ch, 600.0, 1.0)).0);
        wf = solve_width(ahf, |w| cap_halves(&cap_points(wb, w, ch, 600.0, 1.0)).1);
    }
    let cap = cap_points(wb, wf, ch, 600.0, 1.0);
    let (rgf, rgb) = (raglan_half(&hf), raglan_half(&hb));
    let draw = |fit| sleeve_raglan(&hf, &hb, &rgf, &rgb, &cap, ahf, ahb, 600.0 - ch, fit).unwrap();
    let old = draw(false);
    let old_b = spline_len(&old.paths[0].1) - spline_len(&rgb.arm_low);
    let old_f = spline_len(&old.paths[7].1) - spline_len(&rgf.arm_low);
    assert!(old_b.abs() < 5.0 && old_f.abs() < 5.0, "{old_b} {old_f}");
    assert!(old_b.abs() > 0.05 || old_f.abs() > 0.05, "{old_b} {old_f}");
    let sl = draw(true);
    let low_b = spline_len(&sl.paths[0].1);
    let low_f = spline_len(&sl.paths[7].1);
    assert!((low_b - spline_len(&rgb.arm_low)).abs() < 0.05, "{low_b}");
    assert!((low_f - spline_len(&rgf.arm_low)).abs() < 0.05, "{low_f}");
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

/// 落とした肩（仮の決め T-14〜T-18）の見本: 13 号・ゆとり 14 cm。
fn dropped(d: f64) -> TeeMeasurements {
    TeeMeasurements {
        bust_ease: 140.0,
        hip_ease: 60.0,
        shoulder_drop: d,
        ..sized("13")
    }
}

#[test]
fn shoulder_drop_zero_is_the_same_pattern() {
    // 0 は今までと同じ: 欄を足す前の式（肩先 = 肩幅の半分、袖山 = 0.22 × 袖ぐり）のまま
    let m = TeeMeasurements::default();
    assert_eq!(m.shoulder_drop, 0.0);
    let h = half(&m, true);
    assert_eq!(h.sp.0, m.shoulder_width / 2.0);
    let (_, info) = tee_pieces(&m).unwrap();
    assert_eq!(
        info.cap_height,
        TEE_CAP_RATIO * (info.armhole_front + info.armhole_back)
    );
}

#[test]
fn shoulder_drop_moves_the_shoulder_point_along_the_shoulder_line() {
    let (m0, m) = (dropped(0.0), dropped(50.0));
    for front in [true, false] {
        let (a, b) = (half(&m0, front), half(&m, front));
        // 肩先は肩線の延長の上を 5 cm
        let d = (b.sp.0 - a.sp.0).hypot(b.sp.1 - a.sp.1);
        assert!((d - 50.0).abs() < 1e-9, "{d}");
        let slope = |p: P, q: P| (p.1 - q.1) / (q.0 - p.0);
        assert!((slope(a.snp, a.sp) - slope(a.sp, b.sp)).abs() < 1e-9);
        // 袖ぐりの底は同じ 5 cm 下がる。衿ぐりと脇・裾は変わらない
        assert!((a.armpit.1 - b.armpit.1 - 50.0).abs() < 1e-9);
        assert_eq!(
            (a.snp, a.center_top, a.waist, a.hem),
            (b.snp, b.center_top, b.waist, b.hem)
        );
        assert!(b.sp.0 + 10.0 <= b.armpit.0);
    }
}

#[test]
fn shoulder_drop_lowers_and_widens_the_sleeve_and_keeps_cap_equal_to_armhole() {
    let width = |ps: &[Piece]| {
        let c = geom::contour(
            ps.iter().find(|p| p.name == "TeeSleeve").unwrap(),
            Role::Stitch,
            geom::PER,
        );
        let (lo, hi) = c
            .iter()
            .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
        let (ylo, yhi) = c
            .iter()
            .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.1), a.1.max(q.1)));
        (hi - lo, yhi - ylo)
    };
    let (p0, i0) = tee_pieces(&dropped(0.0)).unwrap();
    let mut last = (width(&p0).0, i0.cap_height);
    for d in [20.0, 40.0, 60.0] {
        let m = dropped(d);
        let (ps, info) = tee_pieces(&m).unwrap_or_else(|e| panic!("{d}: {e:?}"));
        // ニットなのでいせなし: 袖山の半分の長さが前後の袖ぐりと合う
        assert!(
            (info.cap_front - info.armhole_front).abs() < 0.5,
            "{d} {info:?}"
        );
        assert!(
            (info.cap_back - info.armhole_back).abs() < 0.5,
            "{d} {info:?}"
        );
        let (w, len) = width(&ps);
        assert!(
            w > last.0 && info.cap_height < last.1,
            "{d}: {w} {info:?} {last:?}"
        );
        // 袖山は落とした量だけ低く（下限は袖ぐりの 0.07 倍）、袖は落とした量だけ短い
        let ah = info.armhole_front + info.armhole_back;
        let want = (TEE_CAP_RATIO * ah - d).max(DROP_CAP_MIN * ah);
        assert!((info.cap_height - want).abs() < 1e-9);
        assert!((len - (m.sleeve_length - d)).abs() < 0.5, "{d}: {len}");
        last = (w, info.cap_height);
        for p in &ps {
            for role in [Role::Stitch, Role::AllowanceBase] {
                let c = geom::contour(p, role, geom::PER);
                assert!(!geom::self_intersects(&c), "{d} {}", p.name);
            }
        }
    }
}

#[test]
fn shoulder_drop_ranges_and_combinations() {
    let err = |m: &TeeMeasurements| tee_pieces(m).unwrap_err();
    // 範囲: 0〜10 cm、子どもの大きさは 6 cm まで
    for bad in [-1.0, 101.0, f64::NAN, f64::INFINITY] {
        let e = err(&dropped(bad));
        assert_eq!(e.0, "shoulder_drop", "{bad}");
        assert!(e.1.contains("0〜10 cm"), "{e:?}");
    }
    let kid = TeeMeasurements {
        bust: 600.0,
        hip: 640.0,
        back_length: 280.0,
        shoulder_width: 290.0,
        neck: 290.0,
        bust_ease: 250.0,
        hip_ease: 200.0,
        below_waist: 150.0,
        sleeve_length: 250.0,
        cuff_width: 200.0,
        ..TeeMeasurements::default()
    };
    assert!(child_sized(&kid));
    let e = err(&TeeMeasurements {
        shoulder_drop: 61.0,
        ..kid.clone()
    });
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("子どもの大きさでは 6 cm まで"), "{e:?}");
    tee_pieces(&TeeMeasurements {
        shoulder_drop: 40.0,
        ..kid.clone()
    })
    .unwrap();
    // 身幅が足りない: 落とせる量を言う。その量なら作れる
    let e = err(&TeeMeasurements {
        bust_ease: 40.0,
        ..dropped(60.0)
    });
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("3.4 cm まで"), "{e:?}");
    tee_pieces(&TeeMeasurements {
        bust_ease: 40.0,
        ..dropped(34.0)
    })
    .unwrap();
    // ゆとりの上限: 落とすときだけ 30 cm（T-18）
    let wide = TeeMeasurements {
        bust_ease: 280.0,
        ..dropped(0.0)
    };
    assert!(err(&wide).1.contains("−4〜15 cm"));
    tee_pieces(&TeeMeasurements {
        shoulder_drop: 60.0,
        ..wide.clone()
    })
    .unwrap();
    assert!(
        err(&TeeMeasurements {
            bust_ease: 301.0,
            ..dropped(60.0)
        })
        .1
        .contains("−4〜30 cm")
    );
    // ラグラン袖とは使えない
    let e = err(&TeeMeasurements {
        raglan: 1.0,
        ..dropped(30.0)
    });
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("ラグラン袖"), "{e:?}");
    // 袖丈: 落とした分を引いても袖下が 3 cm 残ること
    let e = err(&TeeMeasurements {
        sleeve_length: 120.0,
        ..dropped(60.0)
    });
    assert_eq!(e.0, "sleeve_length");
    assert!(e.1.contains("肩を落とす量 6.0 cm"), "{e:?}");
    // 袖ぐりの底がウエストに近すぎる: 落とせる量を言う
    let short = TeeMeasurements {
        back_length: 330.0,
        armhole_drop: 20.0,
        ..dropped(60.0)
    };
    let e = err(&short);
    assert_eq!(e.0, "shoulder_drop", "{e:?}");
    assert!(e.1.contains("袖ぐりの底がウエストに近く"), "{e:?}");
}

/// 落とした肩をいろいろな値で: 作れるときは、袖山の前・後ろ半分が袖ぐりと合い（いせなし）、線が交わらない。
#[test]
fn shoulder_drop_sweep_keeps_cap_equal_to_armhole() {
    let mut seed = 12345_u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f64 / 4294967296.0
    };
    let mut ok = 0;
    for _ in 0..1500 {
        let bust = 520.0 + (rnd() * 90.0).round() * 10.0;
        let m = TeeMeasurements {
            bust,
            hip: bust + 40.0 + (rnd() * 8.0).round() * 10.0,
            back_length: (250.0 + 0.17 * (bust - 520.0) + rnd() * 40.0).round(),
            shoulder_width: (260.0 + 0.3 * (bust - 520.0) + rnd() * 30.0).round(),
            neck: (270.0 + 0.16 * (bust - 520.0)).round(),
            bust_ease: (40.0 + rnd() * 260.0).round(),
            hip_ease: (rnd() * 300.0).round(),
            armhole_drop: (rnd() * 60.0).round(),
            sleeve_length: (150.0 + rnd() * 500.0).round(),
            cuff_width: (160.0 + rnd() * 200.0).round(),
            shoulder_drop: (1.0 + rnd() * 99.0).round(),
            hood: if rnd() < 0.3 { 1.0 } else { 0.0 },
            ..TeeMeasurements::default()
        };
        let Ok((ps, info)) = tee_pieces(&m) else {
            continue;
        };
        ok += 1;
        assert!(
            (info.cap_front - info.armhole_front).abs() < 0.5
                && (info.cap_back - info.armhole_back).abs() < 0.5,
            "{m:?} {info:?}"
        );
        let ah = info.armhole_front + info.armhole_back;
        assert!(
            info.cap_height >= DROP_CAP_MIN * ah - 1e-9 && info.cap_height < TEE_CAP_RATIO * ah
        );
        for p in &ps {
            for role in [Role::Stitch, Role::AllowanceBase] {
                let c = geom::contour(p, role, geom::PER);
                assert!(!geom::self_intersects(&c), "{} {m:?}", p.name);
            }
        }
    }
    // 見本が片寄っていないこと
    assert!(ok > 150, "{ok}");
    // 大きく落とすと袖山は下限（袖ぐりの 0.07 倍）で止まる。それでも袖山と袖ぐりは合う
    let m = TeeMeasurements {
        bust_ease: 300.0,
        hip_ease: 200.0,
        back_length: 420.0,
        sleeve_length: 500.0,
        shoulder_drop: 100.0,
        ..sized("13")
    };
    let (_, info) = tee_pieces(&m).unwrap();
    let ah = info.armhole_front + info.armhole_back;
    assert!(
        (info.cap_height - DROP_CAP_MIN * ah).abs() < 1e-9,
        "{info:?}"
    );
    assert!(
        (info.cap_front - info.armhole_front).abs() < 0.5,
        "{info:?}"
    );
    assert!((info.cap_back - info.armhole_back).abs() < 0.5, "{info:?}");
}
