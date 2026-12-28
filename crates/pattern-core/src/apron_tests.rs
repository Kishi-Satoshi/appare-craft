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

/// 婦人 5〜15 号（ウエスト, バスト）と子ども 100〜150（身長, バスト, ウエスト, ヒップ, 背丈）。pattern-web の表と同じ値。
const WOMEN: [(f64, f64); 6] = [
    (580.0, 770.0),
    (610.0, 800.0),
    (640.0, 830.0),
    (670.0, 860.0),
    (700.0, 890.0),
    (730.0, 920.0),
];
const KIDS: [(f64, f64, f64, f64, f64); 6] = [
    (100.0, 520.0, 480.0, 560.0, 250.0),
    (110.0, 560.0, 500.0, 600.0, 265.0),
    (120.0, 600.0, 520.0, 650.0, 280.0),
    (130.0, 640.0, 540.0, 700.0, 300.0),
    (140.0, 680.0, 560.0, 760.0, 325.0),
    (150.0, 740.0, 590.0, 820.0, 350.0),
];

fn kid(height: f64, b: f64, w: f64, h: f64, bl: f64) -> ApronMeasurements {
    let width = kid_width(h);
    ApronMeasurements {
        waist: w,
        bust: b,
        back_length: bl,
        head: crate::french::kid_head(height),
        length: kid_length(height),
        width,
        bib_width: kid_bib_width(b),
        bib: kid_bib(bl),
        strap_width: KID_STRAP,
        pocket: kid_pocket(width),
        ..Default::default()
    }
}

fn sizes() -> Vec<(ApronMeasurements, bool)> {
    let mut v = Vec::new();
    for (w, b) in WOMEN {
        v.push((
            ApronMeasurements {
                waist: w,
                bust: b,
                ..Default::default()
            },
            false,
        ));
    }
    for (ht, b, w, h, bl) in KIDS {
        v.push((kid(ht, b, w, h, bl), true));
    }
    v
}

/// 既定（交差する肩ひも）、首ひもと腰ひも、腰エプロン、ポケットなし。
fn variants(m: &ApronMeasurements) -> Vec<ApronMeasurements> {
    vec![
        m.clone(),
        ApronMeasurements {
            tie: 1.0,
            ..m.clone()
        },
        ApronMeasurements {
            waist_only: 1.0,
            ..m.clone()
        },
        ApronMeasurements {
            pocket: 0.0,
            ..m.clone()
        },
    ]
}

fn names(ps: &[Piece]) -> Vec<&str> {
    ps.iter().map(|p| p.name.as_str()).collect()
}

/// 既定は、結ぶひものない形（E-05・E-12）: 本体・ポケット・交差する肩ひも。
#[test]
fn default_is_the_cross_back_apron_without_ties() {
    let m = ApronMeasurements::default();
    assert!(is_cross(&m) && !has_ties(&m) && !is_waist(&m));
    let (ps, info) = apron_pieces(&m).unwrap();
    assert_eq!(names(&ps), ["ApronBody", "ApronPocket", "ApronStrap"]);
    // 本体は 6 本の線で閉じる（脇・袖ぐり・上の辺・袖ぐり・脇・裾）
    let st = stitch(&ps[0]);
    assert_eq!(st.len(), 6);
    assert!((len_of(st[0]) - 550.0).abs() < 1e-9);
    assert!((len_of(st[2]) - 260.0).abs() < 1e-9);
    assert!((len_of(st[5]) - 800.0).abs() < 1e-9);
    assert!((len_of(st[1]) - len_of(st[3])).abs() < 1e-9);
    assert!((len_of(st[1]) - info.armhole).abs() < 1e-9);
    // 袖ぐりのカーブは楕円の 4 分の 1（幅 27・高さ 27 cm の円弧 = 42.4 cm）に近い
    assert!((info.armhole - 424.0).abs() < 3.0, "{}", info.armhole);
    assert_eq!(bbox(&ps[0], Role::Stitch), (-400.0, -550.0, 400.0, 270.0));
    // 縫い代の元線: 脇は縫い代だけ、裾と上の辺は 折り代 − 縫い代 だけ外（三つ折りの分、E-10）
    assert_eq!(
        bbox(&ps[0], Role::AllowanceBase),
        (-410.0, -570.0, 410.0, 290.0)
    );
    // 9 号: 肩ひも 55 cm、頭を通す輪は頭まわり + 2 cm よりずっと長い
    assert_eq!(info.strap_length, 550.0);
    assert_eq!(
        (info.neck_length, info.tie_length, info.belt_length),
        (0.0, 0.0, 0.0)
    );
    assert!(info.head_opening > info.head_need + 200.0);
    assert_eq!(info.head_need, 580.0);
    // 後ろは 6 cm 重なる（ウエスト 64 + 10 − 幅 80）
    assert_eq!(info.back_open, -60.0);
    assert_eq!(info.pocket, (300.0, 180.0, 100.0));
    assert_eq!(ps[0].labels[0].text_ja, "エプロンの本体（1 枚）");
    assert_eq!(ps[1].labels[0].text_ja, "ポケット（1 枚）");
    assert_eq!(
        ps[2].labels[0].text_ja,
        "肩ひも（2 本、二つ折り。仕上がり幅 3 cm。後ろで交差）"
    );
    // 肩ひもの帯: 長さ × 幅の 2 倍
    let b = bbox(&ps[2], Role::Stitch);
    assert!((b.2 - b.0 - 550.0).abs() < 1e-9 && (b.3 - b.1 - 60.0).abs() < 1e-9);
    assert!(warnings_apron(&m).is_empty());
}

/// 3 つの形のパーツ（E-01・E-07・E-08）。
#[test]
fn tie_and_waist_variants_have_their_own_strings() {
    let d = ApronMeasurements::default();
    let tie = ApronMeasurements {
        tie: 1.0,
        ..d.clone()
    };
    let (ps, info) = apron_pieces(&tie).unwrap();
    assert_eq!(
        names(&ps),
        ["ApronBody", "ApronPocket", "ApronNeckStrap", "ApronTie"]
    );
    assert!(has_ties(&tie) && !is_cross(&tie));
    // 本体は既定と同じ形
    let (base, _) = apron_pieces(&d).unwrap();
    assert_eq!(ps[0], base[0]);
    assert_eq!(info.strap_length, 0.0);
    assert_eq!(info.tie_length, 700.0);
    // 首ひも: 9 号で 50.5 cm。輪（首ひも + 上の辺のひもの間 20 cm）は頭まわり + 2 cm 以上
    assert_eq!(info.neck_length, 505.0);
    assert!((info.head_opening - 705.0).abs() < 1e-9);
    // 頭が大きいと、首ひもを通る長さまで伸ばす
    let big = ApronMeasurements {
        head: 640.0,
        bib: 320.0,
        bib_width: 200.0,
        ..tie.clone()
    };
    let n = neck_length(&big);
    assert!(
        n + (200.0 - 60.0) >= 640.0 + HEAD_EASE && n % 5.0 == 0.0,
        "{n}"
    );
    assert!(n - 5.0 + 140.0 < 660.0 + 1e-9);

    let waist = ApronMeasurements {
        waist_only: 1.0,
        ..d.clone()
    };
    let (ps, info) = apron_pieces(&waist).unwrap();
    assert_eq!(
        names(&ps),
        ["ApronBody", "ApronPocket", "ApronBelt", "ApronTie"]
    );
    assert!(is_waist(&waist) && has_ties(&waist));
    assert_eq!(stitch(&ps[0]).len(), 4);
    assert_eq!(bbox(&ps[0], Role::Stitch), (-400.0, -550.0, 400.0, 0.0));
    // 上の辺はベルトに縫うので縫い代だけ（元線は出来上がり線のまま）
    assert_eq!(
        bbox(&ps[0], Role::AllowanceBase),
        (-410.0, -570.0, 410.0, 0.0)
    );
    assert_eq!((info.bib, info.bib_width, info.armhole), (0.0, 0.0, 0.0));
    assert_eq!((info.head_opening, info.head_need), (0.0, 0.0));
    assert_eq!(info.belt_length, 800.0);
    assert_eq!(ps[0].labels[0].text_ja, "腰エプロンの本体（1 枚）");
    // 腰エプロンは「首ひもと腰ひも」の欄・胸当ての欄を読まない
    let both = ApronMeasurements {
        tie: 1.0,
        bib: 5.0,
        bib_width: 5.0,
        ..waist.clone()
    };
    assert_eq!(apron_pieces(&both).unwrap().0, ps);
    // ポケットなし
    let none = ApronMeasurements {
        pocket: 0.0,
        ..d.clone()
    };
    let (ps, info) = apron_pieces(&none).unwrap();
    assert_eq!(names(&ps), ["ApronBody", "ApronStrap"]);
    assert_eq!(info.pocket, (0.0, 0.0, 0.0));
}

/// どの号・どの形でも、輪郭は閉じて左右対称で、自分と交わらない。パーツどうしは重ならない。
#[test]
fn outlines_close_and_do_not_overlap_in_every_size() {
    for (m, _) in sizes() {
        for v in variants(&m) {
            let (ps, _) = apron_pieces(&v).unwrap_or_else(|e| panic!("{v:?}: {e:?}"));
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let paths: Vec<&Path> = p.paths.iter().filter(|q| q.role == role).collect();
                    // 線の終わりが次の線の始まり
                    for i in 0..paths.len() {
                        let a = geom::sample(paths[i], geom::PER);
                        let b = geom::sample(paths[(i + 1) % paths.len()], geom::PER);
                        if paths.len() > 1 {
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
            // 本体は中心で左右対称
            let c = geom::contour(&ps[0], Role::Stitch, geom::PER);
            for &(x, y) in &c {
                assert!(
                    c.iter()
                        .any(|q| (q.0 + x).abs() < 1e-6 && (q.1 - y).abs() < 1e-6)
                );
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

/// どの号でも、既定の形は頭からかぶれて、注意が出ない。肩ひもは号で長さが変わる（E-05・E-06・E-11）。
#[test]
fn every_size_slips_on_and_straps_follow_the_size() {
    let mut last = 0.0;
    for (i, (m, is_kid)) in sizes().into_iter().enumerate() {
        let (_, info) = apron_pieces(&m).unwrap();
        assert!(warnings_apron(&m).is_empty(), "{m:?}");
        assert!(info.head_opening >= info.head_need + 100.0, "{m:?}");
        assert!(info.strap_length % 5.0 == 0.0);
        if i == 6 {
            last = 0.0;
        }
        assert!(info.strap_length >= last, "{i}");
        last = info.strap_length;
        if is_kid {
            // 子どもの号: 肩ひも 2.5 cm、後ろの開きは −5〜+8 cm、肩ひもは 41〜51.5 cm
            assert_eq!(m.strap_width, 25.0);
            assert!(
                (-50.0..=80.0).contains(&info.back_open),
                "{}",
                info.back_open
            );
            assert!(
                (410.0..=515.0).contains(&info.strap_length),
                "{}",
                info.strap_length
            );
            assert!(m.tie == 0.0 && m.waist_only == 0.0);
        } else {
            assert!((530.0..=570.0).contains(&info.strap_length));
        }
        // 首ひもの形でも輪は頭が通る
        let t = ApronMeasurements { tie: 1.0, ..m };
        assert!(head_opening(&t) >= t.head + HEAD_EASE);
    }
    // 子ども 100 の値
    let k = kid(100.0, 520.0, 480.0, 560.0, 250.0);
    assert_eq!(
        (k.width, k.bib_width, k.bib, k.length, k.pocket, k.head),
        (500.0, 160.0, 175.0, 300.0, 200.0, 510.0)
    );
    assert_eq!((pocket_depth(&k), pocket_drop(&k)), (120.0, 60.0));
}

/// 肩ひもの長さの式（E-05）: 前（胸当ての上から肩）+ 後ろ（肩から反対の脇の上の角）+ 余分 3 cm を 5 mm 単位に切り上げ。
#[test]
fn strap_length_follows_the_formula() {
    let m = ApronMeasurements::default();
    let (sx, sy) = (830.0 / 24.0 + 64.0, 400.0);
    let front = (sy - 270.0_f64).hypot(sx - 115.0);
    let back = 380.0_f64.hypot(sx - 30.0);
    let want = ((front + back + 30.0) / 5.0).ceil() * 5.0;
    assert_eq!(strap_length(&m), want);
    // 本体を狭くすると後ろが開き、肩ひもは遠くまで届く長さになる
    let narrow = ApronMeasurements {
        width: 600.0,
        ..m.clone()
    };
    assert!(strap_length(&narrow) > strap_length(&m));
    assert_eq!(back_gap(&narrow), 70.0);
    // 開きが 20 cm を超えると注意
    let gap = ApronMeasurements {
        width: 500.0,
        pocket: 0.0,
        ..m.clone()
    };
    let w = warnings_apron(&gap);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "apron_width");
    assert!(w[0].1.contains("後ろが 24 cm 開きます"), "{}", w[0].1);
    // 結ぶ形には出さない
    assert!(warnings_apron(&ApronMeasurements { tie: 1.0, ..gap }).is_empty());
}

/// 止める値（E-03・E-06・E-09）。
#[test]
fn refuses_values_out_of_range() {
    let d = ApronMeasurements::default();
    let bad = |m: ApronMeasurements, field: &str| {
        let e = apron_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{e:?}");
        e.1
    };
    bad(
        ApronMeasurements {
            waist: 300.0,
            ..d.clone()
        },
        "waist",
    );
    bad(
        ApronMeasurements {
            head: 700.0,
            ..d.clone()
        },
        "head",
    );
    bad(
        ApronMeasurements {
            length: 100.0,
            ..d.clone()
        },
        "apron_length",
    );
    bad(
        ApronMeasurements {
            width: 1300.0,
            ..d.clone()
        },
        "apron_width",
    );
    let why = bad(
        ApronMeasurements {
            width: 350.0,
            pocket: 0.0,
            ..d.clone()
        },
        "apron_width",
    );
    assert!(why.contains("36 cm 以上"), "{why}");
    bad(
        ApronMeasurements {
            bib_width: 100.0,
            ..d.clone()
        },
        "apron_bib_width",
    );
    let why = bad(
        ApronMeasurements {
            bib_width: 130.0,
            strap_width: 50.0,
            ..d.clone()
        },
        "apron_bib_width",
    );
    assert!(why.contains("14 cm 以上"), "{why}");
    let why = bad(
        ApronMeasurements {
            bib: 350.0,
            ..d.clone()
        },
        "apron_bib",
    );
    assert!(why.contains("10〜34 cm"), "{why}");
    bad(
        ApronMeasurements {
            bib: 90.0,
            ..d.clone()
        },
        "apron_bib",
    );
    bad(
        ApronMeasurements {
            strap_width: 60.0,
            ..d.clone()
        },
        "apron_strap",
    );
    bad(
        ApronMeasurements {
            pocket: 50.0,
            ..d.clone()
        },
        "apron_pocket",
    );
    bad(
        ApronMeasurements {
            pocket: 400.0,
            width: 450.0,
            ..d.clone()
        },
        "apron_pocket",
    );
    let why = bad(
        ApronMeasurements {
            length: 250.0,
            ..d.clone()
        },
        "apron_pocket",
    );
    assert!(why.contains("裾にかかります"), "{why}");
    bad(
        ApronMeasurements {
            hem_allowance: 5.0,
            ..d.clone()
        },
        "hem_allowance",
    );
    bad(
        ApronMeasurements {
            hem_allowance: 60.0,
            ..d.clone()
        },
        "hem_allowance",
    );
    bad(
        ApronMeasurements {
            tie: 2.0,
            ..d.clone()
        },
        "apron_tie",
    );
    bad(
        ApronMeasurements {
            waist_only: -1.0,
            ..d.clone()
        },
        "apron_waist",
    );
    bad(
        ApronMeasurements {
            bust: f64::NAN,
            ..d.clone()
        },
        "bust",
    );
    // 腰ひもの長さは、結ぶ形のときだけ確かめる
    let long = ApronMeasurements {
        tie_length: 2000.0,
        ..d.clone()
    };
    assert!(apron_pieces(&long).is_ok());
    bad(
        ApronMeasurements {
            tie: 1.0,
            ..long.clone()
        },
        "apron_tie_length",
    );
    bad(
        ApronMeasurements {
            waist_only: 1.0,
            ..long
        },
        "apron_tie_length",
    );
    // 腰エプロンは胸当ての欄を確かめない
    assert!(
        apron_pieces(&ApronMeasurements {
            waist_only: 1.0,
            bib: 900.0,
            bib_width: 10.0,
            ..d
        })
        .is_ok()
    );
}

/// ポケットの付け位置の印は本体の中、ポケットのパーツは本体の右（E-09）。
#[test]
fn pocket_marks_sit_inside_the_body() {
    for (m, _) in sizes() {
        let (ps, info) = apron_pieces(&m).unwrap();
        let (pw, pd, drop) = info.pocket;
        assert!(pw > 0.0 && pd >= 60.0 && drop >= 40.0);
        assert!(drop + pd <= m.length - POCKET_ABOVE_HEM);
        assert!(pw <= m.width - 2.0 * POCKET_SIDE);
        let marks = ps[0].paths.iter().filter(|q| q.role == Role::Notch).count();
        // 上の辺・裾の中心 2 + ひもの内の端 2 + ポケットの印 3
        assert_eq!(marks, 7);
        let b = bbox(&ps[1], Role::Stitch);
        assert!((b.2 - b.0 - pw).abs() < 1e-9 && (b.3 - b.1 - pd).abs() < 1e-9);
        assert!(b.0 > m.width / 2.0);
    }
}
