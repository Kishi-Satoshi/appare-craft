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

/// 婦人 5〜15 号（バスト, ヒップ, 肩幅）と子ども 100〜150（身長, バスト, ヒップ, 肩幅, 背丈, 丈）。pattern-web の表と同じ値。
const WOMEN: [(f64, f64, f64); 6] = [
    (770.0, 840.0, 370.0),
    (800.0, 870.0, 380.0),
    (830.0, 910.0, 380.0),
    (860.0, 950.0, 380.0),
    (890.0, 980.0, 380.0),
    (920.0, 1010.0, 380.0),
];
const KIDS: [(f64, f64, f64, f64, f64, f64); 6] = [
    (100.0, 520.0, 560.0, 260.0, 250.0, 150.0),
    (110.0, 560.0, 600.0, 280.0, 265.0, 160.0),
    (120.0, 600.0, 650.0, 300.0, 280.0, 170.0),
    (130.0, 640.0, 700.0, 320.0, 300.0, 180.0),
    (140.0, 680.0, 760.0, 340.0, 325.0, 190.0),
    (150.0, 740.0, 820.0, 360.0, 350.0, 200.0),
];

fn kid(height: f64, b: f64, h: f64, sw: f64, bl: f64, l: f64) -> FrenchMeasurements {
    let mut m = FrenchMeasurements {
        bust: b,
        hip: h,
        shoulder_width: sw,
        back_length: bl,
        head: kid_head(height),
        below_waist: l,
        bust_ease: KID_BUST_EASE,
        neck_width: kid_neck_width(b),
        neck_front: kid_neck_front(bl),
        neck_back: KID_NECK_BACK,
        sleeve: KID_SLEEVE,
        drop: KID_DROP,
        front_drop: KID_FRONT_DROP,
        ..Default::default()
    };
    m.slit = slit_for(&m);
    m
}

fn sizes() -> Vec<FrenchMeasurements> {
    let mut v = Vec::new();
    for (b, h, sw) in WOMEN {
        v.push(FrenchMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            ..Default::default()
        });
    }
    for (ht, b, h, sw, bl, l) in KIDS {
        v.push(kid(ht, b, h, sw, bl, l));
    }
    v
}

/// チュニックの丈と裾の広がり、後ろあきつきの狭い衿ぐり（かぶれる長さのあき）。
fn variants(m: &FrenchMeasurements) -> Vec<FrenchMeasurements> {
    let mut v = vec![m.clone()];
    v.push(FrenchMeasurements {
        below_waist: 1.3 * m.back_length,
        flare: 40.0,
        ..m.clone()
    });
    let mut narrow = FrenchMeasurements {
        neck_width: ((neck_base(m.bust) + NECK_WIDEN_MIN) / 5.0).ceil() * 5.0 + 5.0,
        neck_front: (0.2 * m.back_length / 5.0).round() * 5.0,
        neck_back: 20.0,
        slit: 0.0,
        front_drop: 0.0,
        ..m.clone()
    };
    narrow.slit = slit_for(&narrow);
    v.push(narrow);
    v
}

#[test]
fn default_pieces_and_names() {
    let m = FrenchMeasurements::default();
    let (ps, info) = french_pieces(&m).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "FrenchFront",
            "FrenchBack",
            "FrenchFrontFacing",
            "FrenchBackFacing"
        ]
    );
    // 身頃は 8 本、見返しは 4 本の線で閉じる
    assert_eq!(stitch(&ps[0]).len(), 8);
    assert_eq!(stitch(&ps[1]).len(), 8);
    assert_eq!(stitch(&ps[2]).len(), 4);
    assert_eq!(stitch(&ps[3]).len(), 4);
    // 9 号: 仕上がりのバスト 99 cm、あきなしでかぶれる（開き 58 cm 以上）
    assert!((info.bust_round - 990.0).abs() < 1e-9);
    assert_eq!(info.slit, 0.0);
    assert!(info.opening >= m.head + HEAD_EASE, "{}", info.opening);
    assert!(info.opening < m.head + HEAD_EASE + 20.0, "{}", info.opening);
    // 袖口の一周は 40〜44 cm
    assert!(
        (400.0..440.0).contains(&info.armhole_round),
        "{}",
        info.armhole_round
    );
    // 着丈（後ろ中心の衿ぐりから）= 背丈 + 2.3 − 3 + 丈
    assert!((info.back_length - (380.0 + 23.0 - 30.0 + 200.0)).abs() < 1e-9);
    assert!((info.nape_length - 580.0).abs() < 1e-9);
    assert_eq!(ps[0].labels[0].text_ja, "前身頃（1 枚）");
    assert_eq!(ps[3].labels[0].text_ja, "後ろ見返し（1 枚）");
    // 後ろあきなし: 切り込みの線はない
    assert!(
        ps.iter()
            .all(|p| p.paths.iter().all(|q| q.role != Role::Dart))
    );
}

/// 前後の脇・肩・袖口は同じ長さ、見返しの衿ぐりは身頃の衿ぐりと同じ線（F-02・F-10）。
#[test]
fn seams_match_in_every_size() {
    for base in sizes() {
        for m in variants(&base) {
            let (ps, info) = french_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            let (f, b) = (stitch(&ps[0]), stitch(&ps[1]));
            for i in [0, 1, 2, 4, 5, 6] {
                assert!((len_of(f[i]) - len_of(b[i])).abs() < 1e-6, "{i}");
            }
            // 左右も同じ
            for (i, j) in [(0, 6), (1, 5), (2, 4)] {
                assert!((len_of(f[i]) - len_of(f[j])).abs() < 1e-6);
            }
            assert!((len_of(f[0]) - info.side).abs() < 1e-6);
            assert!((len_of(f[2]) - info.shoulder).abs() < 1e-6);
            assert!((len_of(f[3]) - info.neck_front).abs() < 1e-6);
            assert!((len_of(b[3]) - info.neck_back).abs() < 1e-6);
            assert!((2.0 * len_of(f[1]) - info.armhole_round).abs() < 1e-6);
            let (ff, bf) = (stitch(&ps[2]), stitch(&ps[3]));
            assert!((len_of(ff[1]) - len_of(f[3])).abs() < 1e-6);
            assert!((len_of(bf[1]) - len_of(b[3])).abs() < 1e-6);
            // 見返しの肩は見返しの幅
            for q in [ff[0], ff[2], bf[0], bf[2]] {
                assert!((len_of(q) - FACING).abs() < 1e-6);
            }
            // かぶって着られる・腕が通る
            assert!(info.opening >= m.head + HEAD_EASE - 1e-9, "{m:?}");
            assert!(info.armhole_round >= ARM_RATIO * m.bust + ARM_EASE);
            assert!((info.bust_round - (m.bust + m.bust_ease)).abs() < 1e-9);
            assert!(warnings_french(&m).is_empty(), "{m:?}");
        }
    }
}

#[test]
fn outlines_are_closed_symmetric_and_simple() {
    for base in sizes() {
        for m in variants(&base) {
            let (ps, _) = french_pieces(&m).unwrap();
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(c.len() > 3, "{}", p.name);
                    assert!(!geom::self_intersects(&c), "{} {role:?}", p.name);
                    let v: Vec<_> = p.paths.iter().filter(|q| q.role == role).collect();
                    for w in v.windows(2) {
                        let (a, b) = (geom::control_points(w[0]), geom::control_points(w[1]));
                        let (z, s) = (a[a.len() - 1], b[0]);
                        assert!((z.0 - s.0).hypot(z.1 - s.1) < 1e-9, "{}", p.name);
                    }
                    let (a, z) = (
                        geom::control_points(v[0]),
                        geom::control_points(v[v.len() - 1]),
                    );
                    let (s, e) = (a[0], z[z.len() - 1]);
                    assert!((s.0 - e.0).hypot(s.1 - e.1) < 1e-9, "{}", p.name);
                }
                let b = bbox(p, Role::Stitch);
                let cx = (b.0 + b.2) / 2.0;
                let c = geom::contour(p, Role::Stitch, geom::PER);
                for q in &c {
                    let (d, _) = geom::nearest_on(&c, (2.0 * cx - q.0, q.1));
                    assert!(d < 0.05, "{} {d}", p.name);
                }
                // 地の目線と合印は出来上がり線の箱の中
                for q in p.paths.iter().filter(|q| q.role == Role::Grain) {
                    for g in geom::control_points(q) {
                        assert!(
                            g.0 > b.0 && g.0 < b.2 && g.1 > b.1 && g.1 < b.3,
                            "{}",
                            p.name
                        );
                    }
                }
            }
            // 見返しの幅: 中心では見返しの幅以上（後ろあきは、あき止まりの 2.5 cm 下まで）
            let (ff, bf) = (bbox(&ps[2], Role::Stitch), bbox(&ps[3], Role::Stitch));
            assert!(ff.3 - ff.1 >= FACING);
            assert!(bf.3 - bf.1 >= FACING);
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

/// 袖は肩線の先（F-03・F-04）: 袖口の上の端は肩先から袖の長さだけ先、肩線の傾きのまま。前下がりは前の裾の中心だけ下げる。
#[test]
fn sleeve_extends_the_shoulder_line_and_front_hem_dips() {
    let m = FrenchMeasurements::default();
    let (ps, _) = french_pieces(&m).unwrap();
    let f = stitch(&ps[0]);
    let sh = geom::control_points(f[4]);
    let (n, e) = (sh[0], sh[1]);
    assert!((n.0 - m.neck_width).abs() < 1e-9);
    assert!(((n.1 - e.1) / (e.0 - n.0) - SHOULDER_SLOPE).abs() < 1e-9);
    let k = SHOULDER_SLOPE.hypot(1.0);
    assert!(((e.0 - m.shoulder_width / 2.0) * k - m.sleeve).abs() < 1e-9);
    // 首の横の点は、首の付け根（背丈 + 2.3 cm）から肩線に沿って下がる
    let n0 = neck_base(m.bust);
    assert!(
        (n.1 - (m.back_length + NECK_RISE - SHOULDER_SLOPE * (m.neck_width - n0))).abs() < 1e-9
    );
    // 袖ぐりの底は胸の線（背丈 × 0.45）から 3 cm 下、幅は (バスト + ゆとり) ÷ 4
    let arm = geom::control_points(f[5]);
    let a = arm[arm.len() - 1];
    assert!((a.1 - (BUST_UP * m.back_length - m.drop)).abs() < 1e-9);
    assert!((a.0 - (m.bust + m.bust_ease) / 4.0).abs() < 1e-9);
    let low = |p: &Piece| bbox(p, Role::Stitch).1;
    assert!((low(&ps[0]) - (-m.below_waist - m.front_drop)).abs() < 0.05);
    assert!((low(&ps[1]) + m.below_waist).abs() < 0.05);
    // 丈を変えても袖・衿ぐりは同じ
    let (long, _) = french_pieces(&FrenchMeasurements {
        below_waist: 500.0,
        ..m.clone()
    })
    .unwrap();
    assert_eq!(stitch(&long[0])[1..6], f[1..6]);
}

/// 後ろあき（F-09）: 後ろ身頃と後ろ見返しに切り込みの線とあき止まりの印。見返しはあき止まりの 2.5 cm 下まで。開きは あき × 2 だけ長い。
#[test]
fn back_slit_marks_and_deepens_the_facing() {
    let base = FrenchMeasurements {
        neck_width: 90.0,
        neck_front: 75.0,
        neck_back: 25.0,
        ..Default::default()
    };
    // あきなしでは頭が通らない
    let e = french_pieces(&base).unwrap_err();
    assert_eq!(e.0, "french_neck_width");
    assert!(e.1.contains("後ろあきの長さを"), "{}", e.1);
    let need = slit_for(&base);
    assert!(need >= SLIT_RANGE.0 && need % 5.0 == 0.0, "{need}");
    let m = FrenchMeasurements {
        slit: need,
        ..base.clone()
    };
    let (ps, info) = french_pieces(&m).unwrap();
    assert_eq!(info.slit, need);
    assert!((info.opening - (neck_round(&base) + 2.0 * need)).abs() < 1e-9);
    // 5 mm 短いと足りない
    let short = FrenchMeasurements {
        slit: need - 5.0,
        ..base.clone()
    };
    if short.slit >= SLIT_RANGE.0 {
        assert_eq!(french_pieces(&short).unwrap_err().0, "french_slit");
    }
    for (i, dx) in [(1usize, true), (3, true)] {
        let d: Vec<_> = ps[i]
            .paths
            .iter()
            .filter(|q| q.role == Role::Dart)
            .collect();
        assert_eq!(d.len(), 1, "{}", ps[i].name);
        let c = geom::control_points(d[0]);
        assert!((c[0].1 - c[1].1 - need).abs() < 1e-9);
        assert!((c[0].0 - c[1].0).abs() < 1e-9 && dx);
    }
    // 前にはない
    assert!(ps[0].paths.iter().all(|q| q.role != Role::Dart));
    assert!(ps[2].paths.iter().all(|q| q.role != Role::Dart));
    // 後ろ見返しは、あき止まりの 2.5 cm 下まで
    let bf = bbox(&ps[3], Role::Stitch);
    let top_to_low = bf.3 - bf.1;
    let side_drop = SHOULDER_SLOPE * (m.neck_width - neck_base(m.bust));
    assert!((top_to_low - (m.neck_back - side_drop + need + SLIT_BELOW)).abs() < 0.05);
    // あきなしの身頃と、外形は同じ（印が増えるだけ）
    let wide = FrenchMeasurements::default();
    let with = FrenchMeasurements {
        slit: 80.0,
        ..wide.clone()
    };
    let (a, _) = french_pieces(&wide).unwrap();
    let (b, _) = french_pieces(&with).unwrap();
    assert_eq!(stitch(&a[1]), stitch(&b[1]));
    assert_eq!(a[0], b[0]);
    assert_ne!(stitch(&a[3]), stitch(&b[3]));
}

#[test]
fn refuses_values_that_cannot_be_worn_or_drafted() {
    let d = FrenchMeasurements::default();
    let bad = |m: FrenchMeasurements| french_pieces(&m).unwrap_err();
    for (m, field) in [
        (
            FrenchMeasurements {
                bust: 400.0,
                ..d.clone()
            },
            "bust",
        ),
        (
            FrenchMeasurements {
                head: 700.0,
                ..d.clone()
            },
            "head",
        ),
        (
            FrenchMeasurements {
                below_waist: 900.0,
                ..d.clone()
            },
            "below_waist",
        ),
        (
            FrenchMeasurements {
                bust_ease: 40.0,
                ..d.clone()
            },
            "bust_ease",
        ),
        (
            FrenchMeasurements {
                hem_allowance: 50.0,
                ..d.clone()
            },
            "hem_allowance",
        ),
        (
            FrenchMeasurements {
                neck_width: 70.0,
                ..d.clone()
            },
            "french_neck_width",
        ),
        (
            FrenchMeasurements {
                neck_width: 170.0,
                ..d.clone()
            },
            "french_neck_width",
        ),
        (
            FrenchMeasurements {
                neck_front: 30.0,
                ..d.clone()
            },
            "french_neck_front",
        ),
        (
            FrenchMeasurements {
                neck_front: 200.0,
                ..d.clone()
            },
            "french_neck_front",
        ),
        (
            FrenchMeasurements {
                neck_back: 20.0,
                ..d.clone()
            },
            "french_neck_back",
        ),
        (
            FrenchMeasurements {
                neck_back: 110.0,
                ..d.clone()
            },
            "french_neck_back",
        ),
        (
            FrenchMeasurements {
                slit: 40.0,
                ..d.clone()
            },
            "french_slit",
        ),
        (
            FrenchMeasurements {
                slit: 190.0,
                ..d.clone()
            },
            "french_slit",
        ),
        (
            FrenchMeasurements {
                sleeve: 10.0,
                ..d.clone()
            },
            "french_sleeve",
        ),
        (
            FrenchMeasurements {
                sleeve: 130.0,
                ..d.clone()
            },
            "french_sleeve",
        ),
        (
            FrenchMeasurements {
                drop: 90.0,
                ..d.clone()
            },
            "french_drop",
        ),
        (
            FrenchMeasurements {
                flare: 160.0,
                ..d.clone()
            },
            "french_flare",
        ),
        (
            FrenchMeasurements {
                below_waist: 50.0,
                flare: 150.0,
                ..d.clone()
            },
            "french_flare",
        ),
        (
            FrenchMeasurements {
                front_drop: 50.0,
                ..d.clone()
            },
            "french_front_drop",
        ),
        (
            FrenchMeasurements {
                head: 600.0,
                ..d.clone()
            },
            "french_neck_width",
        ),
        (
            FrenchMeasurements {
                sleeve: f64::NAN,
                ..d.clone()
            },
            "french_sleeve",
        ),
        (
            FrenchMeasurements {
                bust: 1000.0,
                hip: 1000.0,
                shoulder_width: 230.0,
                ..d.clone()
            },
            "shoulder_width",
        ),
    ] {
        let e = bad(m.clone());
        assert_eq!(e.0, field, "{m:?}: {}", e.1);
    }
    // 頭が通らないときは、要るあきの長さを言う
    let e = bad(FrenchMeasurements {
        head: 600.0,
        ..d.clone()
    });
    assert!(e.1.contains("頭まわり + 2 cm（62.0 cm）"), "{}", e.1);
    // 見返し（4 cm）は、衿ぐりがいちばん広く袖がいちばん短くても肩線に収まる
    let m = FrenchMeasurements {
        shoulder_width: 320.0,
        neck_width: 130.0,
        sleeve: SLEEVE_RANGE.0,
        ..d.clone()
    };
    let (_, info) = french_pieces(&m).unwrap();
    assert!(info.shoulder > FACING, "{}", info.shoulder);
    // 腕が通らない袖口（袖ぐりの底が高く、胸囲が大きい）
    let e = bad(FrenchMeasurements {
        bust: 1300.0,
        hip: 1300.0,
        drop: 0.0,
        sleeve: 20.0,
        back_length: 300.0,
        neck_front: 70.0,
        ..d.clone()
    });
    assert_eq!(e.0, "french_drop", "{}", e.1);
}

#[test]
fn warns_about_tight_long_sleeves_and_wide_necks() {
    assert!(warnings_french(&FrenchMeasurements::default()).is_empty());
    let w = warnings_french(&FrenchMeasurements {
        sleeve: 100.0,
        drop: 10.0,
        ..Default::default()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "french_drop");
    let w = warnings_french(&FrenchMeasurements {
        neck_width: 155.0,
        ..Default::default()
    });
    assert_eq!(w[0].0, "french_neck_width");
    assert!(w[0].1.contains("3.7 cm"), "{}", w[0].1);
}

/// 子どもの号の値（F-12）: 頭まわりは身長から、後ろあきは頭が通る長さに。
#[test]
fn kid_values_follow_height_and_need_a_slit() {
    assert_eq!(kid_head(100.0), 510.0);
    assert_eq!(kid_head(120.0), 525.0);
    assert_eq!(kid_head(150.0), 550.0);
    for (ht, b, h, sw, bl, l) in KIDS {
        let m = kid(ht, b, h, sw, bl, l);
        assert!(
            m.slit >= SLIT_RANGE.0 && m.slit <= 120.0,
            "{ht}: {}",
            m.slit
        );
        let (_, info) = french_pieces(&m).unwrap();
        assert!(info.opening >= m.head + HEAD_EASE);
        assert!(info.opening < m.head + HEAD_EASE + 10.0 + 1e-9, "{ht}");
        // 後ろあきがないと通らない
        assert!(french_pieces(&FrenchMeasurements { slit: 0.0, ..m }).is_err());
    }
}
