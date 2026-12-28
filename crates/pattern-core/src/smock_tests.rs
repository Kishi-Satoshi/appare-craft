use super::*;

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

fn bbox(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    let c = geom::contour(p, role, geom::PER);
    c.iter().fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)),
    )
}

/// 婦人 5〜15 号（バスト, ヒップ）と子ども 100〜150（身長, バスト, ヒップ, 背丈, 首回り）。pattern-web の表と同じ値。
const WOMEN: [(f64, f64); 6] = [
    (770.0, 840.0),
    (800.0, 870.0),
    (830.0, 910.0),
    (860.0, 950.0),
    (890.0, 980.0),
    (920.0, 1010.0),
];
const KIDS: [(f64, f64, f64, f64, f64); 6] = [
    (100.0, 520.0, 560.0, 250.0, 270.0),
    (110.0, 560.0, 600.0, 265.0, 280.0),
    (120.0, 600.0, 650.0, 280.0, 290.0),
    (130.0, 640.0, 700.0, 300.0, 300.0),
    (140.0, 680.0, 760.0, 320.0, 310.0),
    (150.0, 740.0, 820.0, 350.0, 320.0),
];

fn kid(height: f64, b: f64, hip: f64, bl: f64, neck: f64) -> SmockMeasurements {
    SmockMeasurements {
        bust: b,
        hip,
        back_length: bl,
        neck,
        head: crate::french::kid_head(height),
        below_waist: kid_length(height),
        bust_ease: KID_BUST_EASE,
        sleeve: kid_sleeve(height),
        cuff: kid_cuff(b),
        pocket: kid_pocket(b),
        ..Default::default()
    }
}

/// 完成形「半袖のスモック」の値（app.js `STYLE_PRESETS`・`KID_STYLE` と同じ式）。
fn short(m: &SmockMeasurements, height: Option<f64>) -> SmockMeasurements {
    let (sleeve, cuff) = match height {
        Some(h) => (round5(2.2 * h), round5(0.3 * m.bust + 100.0)),
        None => (330.0, 340.0),
    };
    SmockMeasurements {
        sleeve,
        cuff,
        cuff_elastic: 0.0,
        ..m.clone()
    }
}

fn sizes() -> Vec<(SmockMeasurements, Option<f64>)> {
    let mut v = Vec::new();
    for (b, hip) in WOMEN {
        v.push((
            SmockMeasurements {
                bust: b,
                hip,
                ..Default::default()
            },
            None,
        ));
    }
    for (ht, b, hip, bl, neck) in KIDS {
        v.push((kid(ht, b, hip, bl, neck), Some(ht)));
    }
    v
}

/// 既定、半袖（袖口のゴムなし）、ポケットなし、裾の広がりなし。
fn variants(m: &SmockMeasurements, height: Option<f64>) -> Vec<SmockMeasurements> {
    vec![
        m.clone(),
        short(m, height),
        SmockMeasurements {
            pocket: 0.0,
            ..m.clone()
        },
        SmockMeasurements {
            flare: 0.0,
            hem_allowance: m.seam_allowance,
            cuff_elastic: 0.0,
            ..m.clone()
        },
    ]
}

fn names(ps: &[Piece]) -> Vec<&str> {
    ps.iter().map(|p| p.name.as_str()).collect()
}

/// 既定のパーツと値（X-01〜X-10）: 前身頃・後ろ身頃・袖・ポケット。ひも・見返し・金具のパーツはない。
#[test]
fn default_smock_has_bodies_a_sleeve_and_pockets() {
    let m = SmockMeasurements::default();
    let (ps, info) = smock_pieces(&m).unwrap();
    assert_eq!(
        names(&ps),
        ["SmockFront", "SmockBack", "SmockSleeve", "SmockPocket"]
    );
    for p in &ps[..3] {
        assert_eq!(stitch(p).len(), 6, "{}", p.name);
    }
    // 9 号: 仕上がりのバスト 107 cm、後ろ中心の丈 63.5 cm、袖幅 38.6 cm
    assert_eq!(info.bust_round, 1070.0);
    assert_eq!(info.back_length, 635.0);
    assert!((info.sleeve_width - 385.6).abs() < 1e-9);
    assert_eq!((info.sleeve, info.cuff), (650.0, 280.0));
    // 衿ぐり: 平らに伸ばした一周 87.3 cm、ゴムは 48 cm（首回り 37 × 1.3）、テープは 一周 + 3 cm を 5 mm 単位に切り上げ
    assert!((info.neck_round - 873.5).abs() < 0.5, "{}", info.neck_round);
    assert_eq!(info.head_need, 580.0);
    assert_eq!(info.neck_elastic, 480.0);
    assert_eq!(info.tape, 905.0);
    assert_eq!(info.cuff_elastic, 195.0);
    assert_eq!(info.pocket, (140.0, 155.0, 40.0));
    // 身頃: 幅は裾で 57.4 cm、上は衿ぐりの端（背丈 + 1.5 cm）
    let b = bbox(&ps[0], Role::Stitch);
    assert!((b.3 - 395.0).abs() < 1e-9 && (b.1 + 250.0).abs() < 1e-9);
    assert!((b.2 + b.0).abs() < 1e-9 && (b.2 - 287.1).abs() < 0.1);
    // 縫い代の元線: 裾だけ 折り代 − 縫い代 だけ下
    let a = bbox(&ps[0], Role::AllowanceBase);
    assert!((a.1 + 270.0).abs() < 1e-9 && (a.3 - b.3).abs() < 1e-9);
    assert!(a.2 <= b.2 + 1e-9);
    assert_eq!(ps[0].labels[0].text_ja, "前身頃（1 枚）");
    assert_eq!(ps[1].labels[0].text_ja, "後ろ身頃（1 枚）");
    assert_eq!(ps[2].labels[0].text_ja, "袖（2 枚）");
    assert_eq!(ps[3].labels[0].text_ja, "ポケット（2 枚）");
    assert!(warnings_smock(&m).is_empty());
    assert_eq!(crate::marker::cut_counts("SmockSleeve"), (2, false));
    assert_eq!(crate::marker::cut_counts("SmockPocket"), (2, false));
    assert_eq!(crate::marker::cut_counts("SmockFront"), (1, false));
}

/// どの号でも、ラグラン線は身頃（前・後ろ）と袖で同じ長さ、前後の脇も同じ長さ（X-03・X-05）。
#[test]
fn raglan_and_side_seams_match_in_every_size() {
    for (m, h) in sizes() {
        for v in variants(&m, h) {
            let (ps, info) = smock_pieces(&v).unwrap_or_else(|e| panic!("{v:?}: {e:?}"));
            let (f, b, s) = (stitch(&ps[0]), stitch(&ps[1]), stitch(&ps[2]));
            for i in [1, 3] {
                assert!((len_of(f[i]) - info.raglan).abs() < 1e-6);
                assert!((len_of(b[i]) - info.raglan).abs() < 1e-6);
                assert!((len_of(s[i]) - info.raglan).abs() < 1e-6, "{v:?}");
            }
            for i in [0, 4] {
                assert!((len_of(f[i]) - info.side).abs() < 1e-6);
                assert!((len_of(b[i]) - info.side).abs() < 1e-6);
                assert!((len_of(s[i]) - info.underarm).abs() < 1e-6);
            }
            // 衿ぐりの一周 = 前 + 後ろ + 袖の上の辺 × 2。前は後ろより深い
            let round = len_of(f[2]) + len_of(b[2]) + 2.0 * len_of(s[2]);
            assert!((round - info.neck_round).abs() < 1e-6);
            assert!(len_of(f[2]) > len_of(b[2]));
            assert!((len_of(s[5]) - v.cuff).abs() < 1e-6);
            // 裾の一周
            assert!((len_of(f[5]) + len_of(b[5]) - info.hem_round).abs() < 1e-6);
        }
    }
}

/// どの号・どの形でも、輪郭は閉じて左右対称で、自分と交わらない。パーツどうしは重ならない。
#[test]
fn outlines_close_and_do_not_overlap_in_every_size() {
    for (m, h) in sizes() {
        for v in variants(&m, h) {
            let (ps, _) = smock_pieces(&v).unwrap_or_else(|e| panic!("{v:?}: {e:?}"));
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let paths: Vec<&Path> = p.paths.iter().filter(|q| q.role == role).collect();
                    if paths.len() > 1 {
                        for i in 0..paths.len() {
                            let a = geom::sample(paths[i], geom::PER);
                            let b = geom::sample(paths[(i + 1) % paths.len()], geom::PER);
                            let (z, s) = (a[a.len() - 1], b[0]);
                            assert!((z.0 - s.0).hypot(z.1 - s.1) < 1e-6, "{} {i}", p.name);
                        }
                    }
                    let c = geom::contour(p, role, geom::PER);
                    assert!(!geom::self_intersects(&c), "{}", p.name);
                    assert!(geom::signed_area(&c).abs() > 100.0);
                }
                let cut = geom::remove_loops(geom::offset(
                    &geom::contour(p, Role::AllowanceBase, geom::PER),
                    v.seam_allowance,
                ));
                assert!(!geom::self_intersects(&cut), "{} cut", p.name);
            }
            // 身頃と袖は、それぞれの中心で左右対称
            for p in &ps[..3] {
                let c = geom::contour(p, Role::Stitch, geom::PER);
                let b = bbox(p, Role::Stitch);
                let mid = (b.0 + b.2) / 2.0;
                for &(x, y) in &c {
                    assert!(
                        c.iter()
                            .any(|q| (q.0 + x - 2.0 * mid).abs() < 1e-6 && (q.1 - y).abs() < 1e-6),
                        "{}",
                        p.name
                    );
                }
            }
            // 縫い代の外の箱どうしが重ならない
            let boxes: Vec<_> = ps
                .iter()
                .map(|p| {
                    let b = bbox(p, Role::AllowanceBase);
                    let s = v.seam_allowance;
                    (b.0 - s, b.1 - s, b.2 + s, b.3 + s)
                })
                .collect();
            for i in 0..boxes.len() {
                for j in i + 1..boxes.len() {
                    let (a, b) = (boxes[i], boxes[j]);
                    assert!(
                        a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1,
                        "{} {}",
                        ps[i].name,
                        ps[j].name
                    );
                }
            }
        }
    }
}

/// どの号でも頭からかぶれて、ゴムで絞るとギャザーが寄り、注意が出ない（X-07・X-08・X-12）。
#[test]
fn every_size_slips_on_and_gathers() {
    let mut last = (0.0, 0.0);
    for (i, (m, h)) in sizes().into_iter().enumerate() {
        let (_, info) = smock_pieces(&m).unwrap();
        assert!(warnings_smock(&m).is_empty(), "{m:?}");
        // 頭まわり + 2 cm より 8 cm 以上長い
        assert!(info.neck_round >= info.head_need + 80.0, "{m:?}");
        // ギャザーの倍率は 1.6〜2 倍
        let ratio = info.neck_round / info.neck_elastic;
        assert!((1.6..=2.0).contains(&ratio), "{i} {ratio}");
        // ゴムは首回りよりいつも長い（首を締めない）
        assert!(info.neck_elastic >= m.neck + 80.0);
        assert!(info.neck_elastic % 5.0 == 0.0 && info.tape % 5.0 == 0.0);
        assert!(info.tape >= info.neck_round + TAPE_EXTRA && info.tape < info.neck_round + 35.0);
        if i == 6 {
            last = (0.0, 0.0);
        }
        assert!(info.neck_round > last.0 && info.bust_round > last.1);
        last = (info.neck_round, info.bust_round);
        // 袖口: ゴムの目安は袖口の一周より短く、手が通る（一周は 18 cm 以上）
        assert!(info.cuff_elastic < m.cuff && m.cuff >= 180.0);
        if h.is_some() {
            assert_eq!(m.bust_ease, 220.0);
            // 半袖の完成形の値でも作れる
            let s = short(&m, h);
            let (_, si) = smock_pieces(&s).unwrap();
            assert_eq!(si.cuff_elastic, 0.0);
            assert!(si.underarm >= 60.0);
        }
    }
    // 子ども 110 の値: 丈 22 cm（後ろ中心 49 cm）・袖丈 45 cm・袖口 20 cm・ポケット 9.5 cm・ゴム 36.5 cm
    let k = kid(110.0, 560.0, 600.0, 265.0, 280.0);
    assert_eq!(
        (k.below_waist, k.sleeve, k.cuff, k.pocket, k.head),
        (220.0, 450.0, 200.0, 95.0, 520.0)
    );
    let (_, info) = smock_pieces(&k).unwrap();
    assert_eq!(
        (
            info.back_length,
            info.bust_round,
            info.neck_elastic,
            info.cuff_elastic
        ),
        (490.0, 780.0, 365.0, 140.0)
    );
}

/// 袖の式（X-05・X-06）: 袖幅 = 胸囲 × 0.32 + 12 cm、上の辺は袖幅 × 0.3、ラグラン線は身頃と同じ長さ。
#[test]
fn sleeve_follows_the_formula() {
    let m = SmockMeasurements::default();
    let f = frame(&m);
    assert!((2.0 * f.a - (0.32 * 830.0 + 120.0)).abs() < 1e-9);
    assert!((f.t - 0.3 * f.a).abs() < 1e-9);
    assert!((f.r.0 - 0.58 * 267.5).abs() < 1e-9);
    assert_eq!(f.r.1, 395.0);
    // 脇の上の端: 胸の線（背丈 × 0.45）から 背丈 × 0.08（5 mm 単位）下
    assert_eq!(f.u, (267.5, 171.0 - 30.0));
    assert_eq!(f.front_drop, 35.0);
    assert!(((f.a - f.t).hypot(f.cap) - f.raglan).abs() < 1e-9);
    // 袖口の折り代は、袖口の線で折り返した向きに広がる（折り上げると袖下に沿う）
    let (ps, _) = smock_pieces(&m).unwrap();
    let s = bbox(&ps[2], Role::Stitch);
    let a = bbox(&ps[2], Role::AllowanceBase);
    assert!((s.1 - a.1 - 20.0).abs() < 1e-9);
    let base: Vec<&Path> = ps[2]
        .paths
        .iter()
        .filter(|q| q.role == Role::AllowanceBase)
        .collect();
    let hem = geom::sample(base[5], geom::PER);
    let taper = (f.a - f.c) / (f.r.1 - f.cap - f.yc);
    assert!(((hem[0].0 - hem[1].0).abs() - 2.0 * (f.c + taper * 20.0)).abs() < 1e-6);
    // 袖丈を短くすると袖下だけが短くなる。ラグラン線の下に 3 cm 残らない袖丈は断る
    let min = up5(f.cap - f.dip + UNDER_MIN);
    assert_eq!(min, 260.0);
    let ok = SmockMeasurements {
        sleeve: min,
        cuff: 340.0,
        ..m.clone()
    };
    assert!(smock_pieces(&ok).is_ok());
    let e = validate_smock(&SmockMeasurements {
        sleeve: min - 5.0,
        ..m.clone()
    })
    .unwrap_err();
    assert_eq!(e.0, "smock_sleeve");
    assert!(e.1.contains("袖丈は 26 cm 以上"), "{}", e.1);
}

/// 止める値（X-08・X-11・X-18）。
#[test]
fn rejects_values_that_cannot_be_worn_or_drawn() {
    let d = SmockMeasurements::default();
    let err = |m: SmockMeasurements| validate_smock(&m).unwrap_err();
    // 頭が通らない: 小さいバストに大きい頭
    let e = err(SmockMeasurements {
        bust: 450.0,
        hip: 450.0,
        bust_ease: 120.0,
        head: 600.0,
        neck: 250.0,
        cuff: 200.0,
        pocket: 0.0,
        ..d.clone()
    });
    assert_eq!(e.0, "bust_ease");
    assert!(e.1.contains("かぶれません"), "{}", e.1);
    // 首回りが大きすぎてギャザーが寄らない
    let e = err(SmockMeasurements {
        bust: 600.0,
        hip: 600.0,
        bust_ease: 120.0,
        head: 450.0,
        neck: 500.0,
        cuff: 200.0,
        pocket: 0.0,
        ..d.clone()
    });
    assert_eq!(e.0, "neck");
    assert!(e.1.contains("ギャザーが寄りません"), "{}", e.1);
    // ヒップが通らない
    let e = err(SmockMeasurements {
        hip: 1100.0,
        bust_ease: 150.0,
        ..d.clone()
    });
    assert_eq!(e.0, "bust_ease");
    assert!(e.1.contains("ヒップ + 6 cm より小さく"), "{}", e.1);
    // 裾がヒップより上なら、ヒップは見ない
    assert!(
        validate_smock(&SmockMeasurements {
            hip: 1100.0,
            bust_ease: 150.0,
            below_waist: 150.0,
            pocket: 0.0,
            ..d.clone()
        })
        .is_ok()
    );
    // ヒップのゆとりが少ないと注意
    let tight = SmockMeasurements {
        hip: 1050.0,
        ..d.clone()
    };
    assert!(validate_smock(&tight).is_ok());
    let w = warnings_smock(&tight);
    assert_eq!(w.len(), 1);
    assert!(w[0].1.contains("ヒップまわりのゆとりが 9 cm"), "{}", w[0].1);
    for (name, m) in [
        (
            "bust",
            SmockMeasurements {
                bust: 400.0,
                ..d.clone()
            },
        ),
        (
            "neck",
            SmockMeasurements {
                neck: 200.0,
                ..d.clone()
            },
        ),
        (
            "head",
            SmockMeasurements {
                head: 700.0,
                ..d.clone()
            },
        ),
        (
            "bust_ease",
            SmockMeasurements {
                bust_ease: 100.0,
                ..d.clone()
            },
        ),
        (
            "below_waist",
            SmockMeasurements {
                below_waist: 900.0,
                ..d.clone()
            },
        ),
        (
            "hem_allowance",
            SmockMeasurements {
                hem_allowance: 15.0,
                ..d.clone()
            },
        ),
        (
            "hem_allowance",
            SmockMeasurements {
                hem_allowance: 50.0,
                ..d.clone()
            },
        ),
        (
            "smock_sleeve",
            SmockMeasurements {
                sleeve: 800.0,
                ..d.clone()
            },
        ),
        (
            "smock_cuff",
            SmockMeasurements {
                cuff: 150.0,
                ..d.clone()
            },
        ),
        (
            "smock_cuff",
            SmockMeasurements {
                cuff: 400.0,
                ..d.clone()
            },
        ),
        (
            "smock_cuff_elastic",
            SmockMeasurements {
                cuff_elastic: 2.0,
                ..d.clone()
            },
        ),
        (
            "smock_flare",
            SmockMeasurements {
                flare: 160.0,
                ..d.clone()
            },
        ),
        (
            "smock_flare",
            SmockMeasurements {
                flare: 150.0,
                below_waist: 100.0,
                pocket: 0.0,
                ..d.clone()
            },
        ),
        (
            "smock_pocket",
            SmockMeasurements {
                pocket: 70.0,
                ..d.clone()
            },
        ),
        (
            "smock_pocket",
            SmockMeasurements {
                below_waist: 150.0,
                ..d.clone()
            },
        ),
        (
            "smock_sleeve",
            SmockMeasurements {
                sleeve: f64::NAN,
                ..d.clone()
            },
        ),
    ] {
        let e = validate_smock(&m).unwrap_err();
        assert_eq!(e.0, name, "{}", e.1);
    }
    // 折り代 1.5 cm は、袖口のゴムを切れば作れる（ゴム通しの幅が要るのはゴムのときだけ）
    assert!(
        validate_smock(&SmockMeasurements {
            hem_allowance: 15.0,
            cuff_elastic: 0.0,
            ..d.clone()
        })
        .is_ok()
    );
    // 袖口は袖幅まで
    let e = err(SmockMeasurements {
        cuff: 400.0,
        ..d.clone()
    });
    assert!(e.1.contains("38.5 cm 以下"), "{}", e.1);
    // ポケットは中心と脇の間に収まる幅まで
    let e = err(SmockMeasurements {
        bust: 500.0,
        hip: 500.0,
        bust_ease: 120.0,
        neck: 260.0,
        head: 500.0,
        cuff: 200.0,
        pocket: 150.0,
        ..d.clone()
    });
    assert_eq!(e.0, "smock_pocket");
    assert!(e.1.contains("11.5 cm 以下"), "{}", e.1);
}

/// ポケットの印は前身頃だけに、左右対称に付く（X-10）。袖口のゴムを切ると、形は変わらず目安だけが消える（X-09）。
#[test]
fn pocket_marks_and_cuff_elastic() {
    let d = SmockMeasurements::default();
    let (ps, _) = smock_pieces(&d).unwrap();
    let none = SmockMeasurements {
        pocket: 0.0,
        ..d.clone()
    };
    let (qs, info) = smock_pieces(&none).unwrap();
    assert_eq!(names(&qs), ["SmockFront", "SmockBack", "SmockSleeve"]);
    assert_eq!(info.pocket, (0.0, 0.0, 0.0));
    // 印は 3 本 × 左右
    assert_eq!(ps[0].paths.len(), qs[0].paths.len() + 6);
    assert_eq!(ps[1], qs[1]);
    assert_eq!(ps[2], qs[2]);
    let marks: Vec<P> = ps[0].paths[qs[0].paths.len()..]
        .iter()
        .flat_map(geom::control_points)
        .collect();
    for &(x, y) in &marks {
        // 口はウエストの 4 cm 下、底は口から 15.5 cm 下。中心と脇の間
        assert!((-195.0..=-40.0).contains(&y), "{y}");
        assert!((60.0..=210.0).contains(&x.abs()), "{x}");
        assert!(
            marks
                .iter()
                .any(|q| (q.0 + x).abs() < 1e-9 && (q.1 - y).abs() < 1e-9)
        );
    }
    let b = bbox(&ps[3], Role::Stitch);
    assert!((b.2 - b.0 - 140.0).abs() < 1e-9 && (b.3 - b.1 - 155.0).abs() < 1e-9);
    let plain = SmockMeasurements {
        cuff_elastic: 0.0,
        ..d.clone()
    };
    let (rs, info) = smock_pieces(&plain).unwrap();
    assert_eq!(rs, ps);
    assert_eq!(info.cuff_elastic, 0.0);
    assert!(!has_cuff_elastic(&plain) && has_cuff_elastic(&d));
}
