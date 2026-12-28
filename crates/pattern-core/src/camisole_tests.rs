use super::*;

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

fn bbox(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    let c = geom::contour(p, role, geom::PER);
    let f = |g: fn(f64, f64) -> f64, i: usize, init: f64| {
        c.iter()
            .map(|q| if i == 0 { q.0 } else { q.1 })
            .fold(init, g)
    };
    (
        f(f64::min, 0, f64::INFINITY),
        f(f64::min, 1, f64::INFINITY),
        f(f64::max, 0, f64::NEG_INFINITY),
        f(f64::max, 1, f64::NEG_INFINITY),
    )
}

/// 婦人 5〜15 号（バスト, ヒップ）と子ども 100〜150（バスト, ヒップ, 背丈, 丈）。子どもは pattern-web の表に近い値。
const WOMEN: [(f64, f64); 6] = [
    (770.0, 840.0),
    (800.0, 870.0),
    (830.0, 910.0),
    (860.0, 950.0),
    (890.0, 980.0),
    (920.0, 1010.0),
];
const KIDS: [(f64, f64, f64, f64); 6] = [
    (520.0, 560.0, 250.0, 150.0),
    (560.0, 600.0, 265.0, 160.0),
    (600.0, 650.0, 280.0, 170.0),
    (640.0, 700.0, 300.0, 180.0),
    (680.0, 760.0, 325.0, 195.0),
    (740.0, 820.0, 350.0, 210.0),
];

fn sizes() -> Vec<CamisoleMeasurements> {
    let mut v = Vec::new();
    for (b, h) in WOMEN {
        v.push(CamisoleMeasurements {
            bust: b,
            hip: h,
            ..Default::default()
        });
    }
    for (b, h, bl, l) in KIDS {
        v.push(CamisoleMeasurements {
            bust: b,
            hip: h,
            back_length: bl,
            below_waist: l,
            rise: rise_for(bl),
            dip: 20.0,
            dart: 0.0,
            strap_width: KID_STRAP_WIDTH,
            ..Default::default()
        });
    }
    v
}

fn variants(m: &CamisoleMeasurements) -> Vec<CamisoleMeasurements> {
    let mut v = vec![m.clone()];
    v.push(CamisoleMeasurements {
        below_waist: 2.0 * m.back_length,
        flare: 40.0,
        bias: 1.0,
        bust_ease: 40.0,
        ..m.clone()
    });
    v.push(CamisoleMeasurements {
        dip: 0.0,
        dart: 0.0,
        hem_allowance: m.seam_allowance,
        ..m.clone()
    });
    v
}

#[test]
fn default_pieces_and_names() {
    let m = CamisoleMeasurements::default();
    assert_eq!((m.rise, m.dart), (85.0, 20.0));
    let (ps, info) = camisole_pieces(&m).unwrap();
    let names: Vec<_> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "CamiFront",
            "CamiBack",
            "CamiFrontFacing",
            "CamiBackFacing",
            "CamiStrap"
        ]
    );
    // 仕上がりのバスト = バスト + ゆとり、ヒップは ヒップ + ゆとり 以上
    assert!((info.bust_round - 910.0).abs() < 1e-9);
    assert!(info.hip_round >= 910.0 + 80.0 - 1e-9, "{}", info.hip_round);
    assert!(info.hem_round > info.hip_round);
    // 肩ひも: 9 号で 35.5 cm（余分 3 cm を含む）
    assert_eq!(info.strap_length, 355.0);
    assert_eq!(info.strap_width, 10.0);
    assert_eq!(stitch(&ps[0]).len(), 8);
    assert_eq!(stitch(&ps[1]).len(), 6);
    let darts = ps[0].paths.iter().filter(|q| q.role == Role::Dart).count();
    assert_eq!(darts, 2);
    assert!(ps[1].paths.iter().all(|q| q.role != Role::Dart));
}

#[test]
fn side_seams_and_facings_match_in_every_size() {
    for base in sizes() {
        for m in variants(&base) {
            let (ps, info) = camisole_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            // 脇: 前（ダーツを縫ったあと）= 後ろ
            assert!(
                (info.side_front - info.side_back).abs() < 1e-6,
                "{} {}",
                info.side_front,
                info.side_back
            );
            // パーツの線でも確かめる: 脇は最初の線（左）と上端のあとの線（右）
            let (f, b) = (stitch(&ps[0]), stitch(&ps[1]));
            assert!((len_of(f[0]) - len_of(f[6])).abs() < 1e-6);
            assert!((len_of(f[0]) - m.dart - len_of(b[0])).abs() < 1e-6);
            assert!((len_of(b[0]) - len_of(b[4])).abs() < 1e-6);
            // 見返し: 上端は身頃と同じ線、脇は前後で同じ長さ（見返し幅）
            let (ff, bf) = (stitch(&ps[2]), stitch(&ps[3]));
            let top = |v: &[&Path], n: usize| v[1..=n].iter().map(|p| len_of(p)).sum::<f64>();
            assert!((top(&f, 5) - top(&ff, 5)).abs() < 1e-6);
            assert!((top(&b, 3) - top(&bf, 3)).abs() < 1e-6);
            assert!((top(&f, 5) - info.top_front).abs() < 1e-6);
            assert!((top(&b, 3) - info.top_back).abs() < 1e-6);
            assert!((info.facing_side_front - FACING).abs() < 1e-6);
            assert!((info.facing_side_back - FACING).abs() < 1e-6);
            assert!((len_of(ff[0]) - len_of(bf[0])).abs() < 1e-6);
            // 裾: 前後の裾の脇の高さは同じ（脇の長さが合う）
            let (bf_, bb_) = (bbox(&ps[0], Role::Stitch), bbox(&ps[1], Role::Stitch));
            assert!((bf_.1 - bb_.1).abs() < 1e-6);
        }
    }
}

#[test]
fn outlines_are_closed_symmetric_and_simple() {
    for base in sizes() {
        for m in variants(&base) {
            let (ps, _) = camisole_pieces(&m).unwrap();
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(c.len() > 3, "{}", p.name);
                    assert!(!geom::self_intersects(&c), "{} {role:?}", p.name);
                    // 線は端どうしがつながる
                    let v: Vec<_> = p.paths.iter().filter(|q| q.role == role).collect();
                    for w in v.windows(2) {
                        let (a, b) = (geom::control_points(w[0]), geom::control_points(w[1]));
                        let (z, s) = (a[a.len() - 1], b[0]);
                        assert!((z.0 - s.0).hypot(z.1 - s.1) < 1e-9, "{}", p.name);
                    }
                }
                // 左右対称（肩ひも以外は中心の線で）
                if p.name != "CamiStrap" {
                    let b = bbox(p, Role::Stitch);
                    let cx = (b.0 + b.2) / 2.0;
                    let c = geom::contour(p, Role::Stitch, geom::PER);
                    for q in &c {
                        let (d, _) = geom::nearest_on(&c, (2.0 * cx - q.0, q.1));
                        assert!(d < 0.05, "{} {d}", p.name);
                    }
                }
            }
            // パーツどうしは重ならない（縫い代の元線の外形 + 縫い代）
            let s = m.seam_allowance;
            let bb: Vec<_> = ps.iter().map(|p| bbox(p, Role::AllowanceBase)).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    let apart = a.2 + 2.0 * s + 1.0 < b.0
                        || b.2 + 2.0 * s + 1.0 < a.0
                        || a.3 + 2.0 * s + 1.0 < b.1
                        || b.3 + 2.0 * s + 1.0 < a.1;
                    assert!(apart, "{} {}", ps[i].name, ps[j].name);
                }
            }
        }
    }
}

#[test]
fn bust_dart_has_equal_legs_and_clears_the_facing() {
    for (b, h) in WOMEN {
        let m = CamisoleMeasurements {
            bust: b,
            hip: h,
            ..Default::default()
        };
        let (ps, _) = camisole_pieces(&m).unwrap();
        let d: Vec<Vec<P>> = ps[0]
            .paths
            .iter()
            .filter(|q| q.role == Role::Dart)
            .map(geom::control_points)
            .collect();
        assert_eq!(d.len(), 2);
        let leg = |a: P, z: P| (a.0 - z.0).hypot(a.1 - z.1);
        for x in &d {
            assert!((leg(x[0], x[1]) - leg(x[2], x[1])).abs() < 1e-6);
            assert!(leg(x[0], x[1]) >= DART_MIN_LENGTH);
        }
        // 口の幅 = 胸ダーツの幅。先は肩ひもの位置（胸の高い点）より脇の側
        assert!((leg(d[0][0], d[0][2]) - m.dart).abs() < 1e-6);
        assert!(d[0][1].0 > STRAP_X_FRONT * b + DART_SHORT - 1.0);
        // 見返しの下の端はダーツの上の足より上（見返しは同じ高さに作ってから下の段へ動かす）
        let f = frame(&m);
        let hf = half(&m, &f, true);
        assert!(hf.facing.1 >= d[0][0].1 + FACING_CLEAR - 1e-6);
        // 前の脇の上端は、後ろより胸ダーツの幅だけ上（脇の線に沿って）
        let hb = half(&m, &f, false);
        assert!((hf.top.1 - hb.top.1 - m.dart / f.k).abs() < 1e-9);
    }
    // 胸ダーツの幅を変えても、前後の脇は合う
    for d in [8.0, 30.0] {
        let m = CamisoleMeasurements {
            dart: d,
            ..Default::default()
        };
        let (_, info) = camisole_pieces(&m).unwrap();
        assert!((info.side_front - info.side_back).abs() < 1e-6);
        assert_eq!(info.dart, d);
    }
}

#[test]
fn grain_follows_bias_option() {
    let dir = |p: &Piece| {
        let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
        let c = geom::control_points(g);
        ((c[1].0 - c[0].0), (c[1].1 - c[0].1))
    };
    let (ps, _) = camisole_pieces(&CamisoleMeasurements::default()).unwrap();
    for p in &ps[..4] {
        let (dx, dy) = dir(p);
        assert!(dx.abs() < 1e-9 && dy > 10.0, "{}", p.name);
    }
    let (dx, dy) = dir(&ps[4]);
    assert!(dy.abs() < 1e-9 && dx > 10.0);
    let m = CamisoleMeasurements {
        bias: 1.0,
        ..Default::default()
    };
    let (ps, _) = camisole_pieces(&m).unwrap();
    for p in &ps[..4] {
        let (dx, dy) = dir(p);
        assert!((dx - dy).abs() < 1e-9 && dx > 5.0, "{}", p.name);
        assert!(p.labels[0].text_ja.contains("バイアス裁ち"));
    }
    // 肩ひもはバイアス裁ちでもたて地（伸びないように）
    let (dx, dy) = dir(&ps[4]);
    assert!(dy.abs() < 1e-9 && dx > 10.0);
}

#[test]
fn refuses_values_that_cannot_be_worn_or_drafted() {
    let d = CamisoleMeasurements::default;
    let field = |m: CamisoleMeasurements| validate_camisole(&m).unwrap_err().0;
    // かぶって着るので、ゆとりは 6 cm から（バイアス裁ちは 3 cm から）
    let tight = CamisoleMeasurements {
        bust_ease: 40.0,
        ..d()
    };
    let e = validate_camisole(&tight).unwrap_err();
    assert_eq!(e.0, "bust_ease");
    assert!(
        e.1.contains("6 cm") && e.1.contains("バイアス裁ち"),
        "{}",
        e.1
    );
    assert!(
        validate_camisole(&CamisoleMeasurements {
            bias: 1.0,
            ..tight.clone()
        })
        .is_ok()
    );
    assert_eq!(
        field(CamisoleMeasurements {
            bias: 1.0,
            bust_ease: 20.0,
            ..d()
        }),
        "bust_ease"
    );
    assert_eq!(
        field(CamisoleMeasurements {
            hip_ease: 20.0,
            ..d()
        }),
        "hip_ease"
    );
    assert_eq!(field(CamisoleMeasurements { dip: 70.0, ..d() }), "cami_dip");
    assert_eq!(
        field(CamisoleMeasurements { rise: 130.0, ..d() }),
        "cami_rise"
    );
    assert_eq!(
        field(CamisoleMeasurements { dart: 5.0, ..d() }),
        "cami_dart"
    );
    assert_eq!(
        field(CamisoleMeasurements { dart: 35.0, ..d() }),
        "cami_dart"
    );
    // 背丈が短いと、胸ダーツが見返しにかかる
    let short = CamisoleMeasurements {
        back_length: 250.0,
        rise: 55.0,
        dip: 20.0,
        ..d()
    };
    assert_eq!(field(short.clone()), "cami_dart");
    assert!(validate_camisole(&CamisoleMeasurements { dart: 0.0, ..short }).is_ok());
    assert_eq!(
        field(CamisoleMeasurements {
            flare: 150.0,
            below_waist: 100.0,
            ..d()
        }),
        "cami_flare"
    );
    assert_eq!(
        field(CamisoleMeasurements {
            strap_width: 50.0,
            ..d()
        }),
        "cami_strap"
    );
    assert_eq!(
        field(CamisoleMeasurements {
            hem_allowance: 50.0,
            ..d()
        }),
        "hem_allowance"
    );
    assert_eq!(
        field(CamisoleMeasurements {
            bust: f64::NAN,
            ..d()
        }),
        "bust"
    );
    assert_eq!(
        field(CamisoleMeasurements {
            below_waist: 0.0,
            ..d()
        }),
        "below_waist"
    );
    assert_eq!(field(CamisoleMeasurements { bias: 2.0, ..d() }), "bias_cut");
}

#[test]
fn warns_about_a_narrow_long_hem_and_bias_darts() {
    assert!(warnings_camisole(&CamisoleMeasurements::default()).is_empty());
    let long = CamisoleMeasurements {
        below_waist: 900.0,
        ..Default::default()
    };
    let w = warnings_camisole(&long);
    assert!(w.iter().any(|x| x.0 == "cami_flare"), "{w:?}");
    let wide = CamisoleMeasurements {
        flare: 80.0,
        ..long
    };
    assert!(warnings_camisole(&wide).is_empty());
    let bias = CamisoleMeasurements {
        bias: 1.0,
        ..Default::default()
    };
    assert!(warnings_camisole(&bias).iter().any(|x| x.0 == "cami_dart"));
}

#[test]
fn strap_length_follows_back_length_and_rise() {
    let d = CamisoleMeasurements::default();
    let higher = CamisoleMeasurements {
        rise: 100.0,
        ..d.clone()
    };
    assert_eq!(strap_length(&d) - strap_length(&higher), 15.0);
    let kid = CamisoleMeasurements {
        back_length: 250.0,
        rise: rise_for(250.0),
        ..d.clone()
    };
    assert_eq!(strap_length(&kid), 245.0);
    // 肩ひものパーツ: 長さ × 幅の 2 倍
    let (ps, info) = camisole_pieces(&d).unwrap();
    let b = bbox(&ps[4], Role::Stitch);
    assert!((b.2 - b.0 - info.strap_length).abs() < 1e-9);
    assert!((b.3 - b.1 - 2.0 * info.strap_width).abs() < 1e-9);
}

/// 新しい欄の既定（オフ）は、欄がなかったときと同じ型紙・同じ寸法（仮の決め U-21・U-23）。
#[test]
fn new_options_are_off_by_default() {
    let d = CamisoleMeasurements::default();
    assert_eq!((d.binding, d.adjuster), (0.0, 0.0));
    assert!(!is_binding(&d) && !is_adjuster(&d));
    let (_, info) = camisole_pieces(&d).unwrap();
    assert_eq!(
        (
            info.tape_neck,
            info.tape_round,
            info.adjuster_size,
            info.strap_run,
            info.strap_loop
        ),
        (0.0, 0.0, 0.0, 0.0, 0.0)
    );
    let names: Vec<&str> = d.style_fields().iter().map(|f| f.0).collect();
    assert_eq!(names[6..], ["cami_binding", "cami_adjuster"]);
}

/// バイアステープの始末（仮の決め U-21・U-22）: 見返しがなくなり、身頃は見返しのときと同じ形。
/// テープは 前の衿ぐり と 残り の 2 本で、合わせた長さは上端の一周 + 余分。
#[test]
fn binding_drops_the_facings_and_reports_tape_lengths() {
    for base in sizes() {
        for m in variants(&base) {
            let (plain, pi) = camisole_pieces(&m).unwrap();
            let b = CamisoleMeasurements {
                binding: 1.0,
                ..m.clone()
            };
            let (ps, info) = camisole_pieces(&b).unwrap();
            let names: Vec<_> = ps.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(names, ["CamiFront", "CamiBack", "CamiStrap"]);
            // 身頃は同じ（上端は縫い代の幅のまま）
            assert_eq!(ps[0], plain[0]);
            assert_eq!(ps[1], plain[1]);
            // 肩ひもは同じ大きさで、身頃のすぐ下の段（身頃の裁ち切り線と重ならない）
            let (sb, pb) = (bbox(&ps[2], Role::Stitch), bbox(&plain[4], Role::Stitch));
            assert!((sb.2 - sb.0 - (pb.2 - pb.0)).abs() < 1e-9);
            assert!(sb.3 > pb.3);
            let low = bbox(&ps[0], Role::AllowanceBase)
                .1
                .min(bbox(&ps[1], Role::AllowanceBase).1);
            assert!(
                sb.3 + m.seam_allowance <= low - m.seam_allowance - 1.0,
                "{sb:?} {low}"
            );
            // テープの長さ: cm 単位で、上端の一周 + 2 × 余分 以上、+ 2 cm 未満
            let top = pi.top_front + pi.top_back;
            let sum = info.tape_neck + info.tape_round;
            assert!(sum >= top + 2.0 * TAPE_EXTRA - 1e-9 && sum < top + 2.0 * TAPE_EXTRA + 20.0);
            assert_eq!(info.tape_neck % 10.0, 0.0);
            assert_eq!(info.tape_round % 10.0, 0.0);
            // 前の衿ぐりは、左右の肩ひもの内の端の間より長く、前の上端より短い
            let chord = 2.0 * (STRAP_X_FRONT * m.bust - m.strap_width / 2.0);
            assert!(info.tape_neck >= chord + TAPE_EXTRA && info.tape_neck < pi.top_front);
            assert_eq!((info.top_front, info.top_back), (pi.top_front, pi.top_back));
            assert_eq!(info.side_front, pi.side_front);
        }
    }
    // 9 号: 前の衿ぐり 21 cm、残り 82 cm
    let (_, info) = camisole_pieces(&CamisoleMeasurements {
        binding: 1.0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!((info.tape_neck, info.tape_round), (210.0, 820.0));
}

/// バイアステープの始末では、背丈が短くても胸ダーツを入れられる（見返しの下の端がないので。仮の決め U-21）。
#[test]
fn binding_lets_a_short_back_length_keep_its_dart() {
    let m = CamisoleMeasurements {
        back_length: 250.0,
        rise: 55.0,
        dip: 20.0,
        ..Default::default()
    };
    assert_eq!(validate_camisole(&m).unwrap_err().0, "cami_dart");
    let b = CamisoleMeasurements { binding: 1.0, ..m };
    let (ps, _) = camisole_pieces(&b).unwrap();
    assert_eq!(
        ps[0].paths.iter().filter(|q| q.role == Role::Dart).count(),
        2
    );
    for (field, bad) in [("cami_binding", 2.0), ("cami_binding", -1.0)] {
        let m = CamisoleMeasurements {
            binding: bad,
            ..Default::default()
        };
        assert_eq!(validate_camisole(&m).unwrap_err().0, field);
    }
}

/// 長さを変える金具（仮の決め U-23・U-24）: 肩ひもの帯は、基準の長さ − ループ 1.5 cm + 二重の分 6 cm + 折り返し 2 cm に、
/// 切り取るループ（2 ×（1.5 cm + 縫い代））から帯の端の縫い代 1 つ分を引いた長さを足す。身頃と見返しは変わらない。
#[test]
fn adjuster_lengthens_the_strap_and_picks_a_ring_size() {
    for base in sizes() {
        for m in variants(&base) {
            let (plain, pi) = camisole_pieces(&m).unwrap();
            let a = CamisoleMeasurements {
                adjuster: 1.0,
                ..m.clone()
            };
            let (ps, info) = camisole_pieces(&a).unwrap();
            assert_eq!(ps.len(), 5);
            assert_eq!(ps[..4], plain[..4]);
            let want = strap_run(&m) - RING_LOOP + ADJUST_RANGE + SLIDER_FOLD + strap_loop(&m)
                - m.seam_allowance;
            assert!(info.strap_length >= want && info.strap_length < want + 5.0);
            assert_eq!(info.strap_length % 5.0, 0.0);
            assert!(info.strap_length > pi.strap_length);
            assert_eq!(info.strap_run, strap_run(&m));
            assert_eq!(info.strap_loop, 2.0 * (RING_LOOP + m.seam_allowance));
            assert!(info.adjuster_size >= m.strap_width && info.adjuster_size <= 25.0);
            let b = bbox(&ps[4], Role::Stitch);
            assert!((b.2 - b.0 - info.strap_length).abs() < 1e-9);
            assert!(ps[4].labels[0].text_ja.contains("リングのループ"));
            assert!(!plain[4].labels[0].text_ja.contains("リング"));
        }
    }
    // 9 号: 帯 43 cm（基準 32.3 cm）、ループ 5 cm、金具 10 mm
    let (_, info) = camisole_pieces(&CamisoleMeasurements {
        adjuster: 1.0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        (info.strap_length, info.strap_loop, info.adjuster_size),
        (430.0, 50.0, 10.0)
    );
    assert!((info.strap_run - 322.8).abs() < 1e-9);
    // 金具の幅: 肩ひもの幅以上でいちばん小さいもの。2.5 cm を超える肩ひもには付けない
    for (w, s) in [
        (6.0, 6.0),
        (7.0, 8.0),
        (10.0, 10.0),
        (13.0, 15.0),
        (25.0, 25.0),
    ] {
        assert_eq!(adjuster_size(w), Some(s));
    }
    assert_eq!(adjuster_size(26.0), None);
    let wide = CamisoleMeasurements {
        adjuster: 1.0,
        strap_width: 30.0,
        ..Default::default()
    };
    let e = validate_camisole(&wide).unwrap_err();
    assert_eq!(e.0, "cami_strap");
    assert!(e.1.contains("2.5 cm"), "{}", e.1);
    assert!(
        validate_camisole(&CamisoleMeasurements {
            adjuster: 0.0,
            ..wide.clone()
        })
        .is_ok()
    );
    let bad = CamisoleMeasurements {
        adjuster: 3.0,
        ..Default::default()
    };
    assert_eq!(validate_camisole(&bad).unwrap_err().0, "cami_adjuster");
}

/// 両方を選んだ形（完成形「アジャスターつきキャミソール」）: どの号でも作れて、輪郭は閉じている。
#[test]
fn binding_and_adjuster_together_in_every_size() {
    for base in sizes() {
        for m in variants(&base) {
            let both = CamisoleMeasurements {
                binding: 1.0,
                adjuster: 1.0,
                ..m
            };
            let (ps, info) = camisole_pieces(&both).unwrap();
            assert_eq!(ps.len(), 3);
            assert!(info.tape_round > info.tape_neck && info.adjuster_size > 0.0);
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(c.len() > 3, "{}", p.name);
                }
            }
            assert!(
                warnings_camisole(&both).len()
                    == warnings_camisole(&CamisoleMeasurements {
                        binding: 0.0,
                        adjuster: 0.0,
                        ..both.clone()
                    })
                    .len()
            );
        }
    }
}
