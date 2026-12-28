use super::*;
use crate::marker;
use std::f64::consts::PI;

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn count(p: &Piece, role: Role) -> usize {
    p.paths.iter().filter(|q| q.role == role).count()
}

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

fn bbox(c: &[P]) -> (f64, f64, f64, f64) {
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

/// 号の表の頭まわり（mm）: 頭まわりの表 52〜62 cm と、子ども 100〜150（フレンチスリーブ F-12 と同じ式）。
/// pattern-web の表と同じ値。
const HEADS: [f64; 6] = [520.0, 540.0, 560.0, 580.0, 600.0, 620.0];
const KID_HEADS: [f64; 6] = [510.0, 520.0, 525.0, 535.0, 540.0, 550.0];

fn sizes() -> Vec<HatMeasurements> {
    HEADS
        .iter()
        .chain(KID_HEADS.iter())
        .map(|&head| HatMeasurements {
            head,
            height: height_for(head),
            brim: brim_for(head),
            ..Default::default()
        })
        .collect()
}

/// 既定、完成形「つばの広い日よけ帽子」（幅 + 3 cm・傾き 35°）、まっすぐなサイド、深くて細いトップ、縫い代の端の値。
fn variants(m: &HatMeasurements) -> Vec<HatMeasurements> {
    vec![
        m.clone(),
        HatMeasurements {
            brim: m.brim + 30.0,
            slope: 35.0,
            ..m.clone()
        },
        HatMeasurements {
            taper: 0.0,
            ..m.clone()
        },
        HatMeasurements {
            taper: 120.0,
            height: 110.0,
            ease: 30.0,
            ..m.clone()
        },
        HatMeasurements {
            seam_allowance: 5.0,
            slope: 15.0,
            ..m.clone()
        },
        HatMeasurements {
            seam_allowance: 15.0,
            slope: 75.0,
            brim: 30.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（Z-01〜Z-06）: トップ・サイド・ブリムの 3 つ。ひも・ベルト・リボンのパーツはない。
#[test]
fn default_hat_is_top_side_and_brim() {
    let m = HatMeasurements::default();
    let (ps, info) = hat_pieces(&m).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["HatTop", "HatSide", "HatBrim"]);
    // トップ: だ円の半分が 2 本、合印 4 つ。サイド・ブリム: 4 辺、合印 2 つ・1 つ
    for (p, edges, notches) in [(&ps[0], 2, 4), (&ps[1], 4, 2), (&ps[2], 4, 1)] {
        assert_eq!(count(p, Role::Stitch), edges, "{}", p.name);
        assert_eq!(count(p, Role::AllowanceBase), edges, "{}", p.name);
        assert_eq!(count(p, Role::Notch), notches, "{}", p.name);
        assert_eq!(count(p, Role::Grain), 1, "{}", p.name);
        assert_eq!(count(p, Role::Dart), 0);
        assert_eq!(p.labels.len(), 1);
    }
    assert_eq!(ps[0].labels[0].text_en, "HAT TOP");
    assert_eq!(ps[1].labels[0].text_en, "HAT SIDE");
    assert_eq!(ps[2].labels[0].text_en, "HAT BRIM");
    // 頭まわり 56 + ゆとり 1.5 = 57.5 cm、トップの一周はそれより 6 cm 小さい
    assert_eq!(info.head_line, 575.0);
    assert_eq!(info.top_round, 515.0);
    assert!((info.top_edge - 515.0).abs() < 1e-6, "{}", info.top_edge);
    // だ円は 横 ÷ 縦 = 0.88。Ramanujan の近似式の周長と 0.1 mm まで合う
    assert!((info.top_wid / info.top_len - TOP_RATIO).abs() < 1e-12);
    let (a, b) = (info.top_len / 2.0, info.top_wid / 2.0);
    let ram = PI * (3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt());
    assert!((ram - 515.0).abs() < 0.1, "{ram}");
    assert!((info.top_len - 174.3).abs() < 0.1, "{}", info.top_len);
    assert!((info.top_wid - 153.4).abs() < 0.1, "{}", info.top_wid);
    // サイド・ブリムの辺は、合う相手と 0.1 mm まで同じ
    assert!((info.side_top - 515.0).abs() < 0.1, "{}", info.side_top);
    assert!((info.side_bottom - 575.0).abs() < 0.1);
    assert!((info.brim_inner - 575.0).abs() < 0.1, "{}", info.brim_inner);
    // ブリムの外側 = 内側 + 2π × 幅 × cos 50°
    let outer = 575.0 + 2.0 * PI * 60.0 * 50f64.to_radians().cos();
    assert!((info.brim_outer - outer).abs() < 0.1, "{}", info.brim_outer);
    assert!((info.depth - (85.0 + b)).abs() < 1e-9);
    let span = 575.0 / PI + 120.0 * 50f64.to_radians().cos();
    assert!((info.span - span).abs() < 1e-9);
    // サイドは高さ 8.5 cm の帯（まん中で測る）、ブリムは幅 6 cm
    let c = geom::contour(&ps[1], Role::Stitch, geom::PER);
    let (_, y0, _, _) = bbox(&c);
    assert!(y0.abs() < 1e-9);
    let s = stitch(&ps[1]);
    assert!((len_of(s[1]) - 85.0).abs() < 1e-9);
    assert!((len_of(s[3]) - 85.0).abs() < 1e-9);
    let s = stitch(&ps[2]);
    assert!((len_of(s[1]) - 60.0).abs() < 1e-9);
    assert_eq!(warnings_hat(&m), vec![]);
}

/// どの号・どの形でも（Z-04〜Z-06）: トップの一周 = サイドの上の辺、サイドの下の辺 = ブリムの内側 = 頭まわりの線。
/// 輪郭は閉じて交わらず、縫い代の元線は出来上がり線と同じ（折り代のある辺はない）。
#[test]
fn hat_seams_match_in_every_size_and_shape() {
    for base in sizes() {
        for m in variants(&base) {
            let (ps, info) = hat_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            assert_eq!(info.head_line, m.head + m.ease);
            assert_eq!(info.top_round, m.head + m.ease - m.taper);
            assert!((info.top_edge - info.top_round).abs() < 1e-6, "{m:?}");
            assert!((info.side_top - info.top_round).abs() < 0.1, "{m:?}");
            assert!((info.side_bottom - info.head_line).abs() < 0.1, "{m:?}");
            assert!((info.brim_inner - info.head_line).abs() < 0.1, "{m:?}");
            let outer = info.head_line + 2.0 * PI * m.brim * m.slope.to_radians().cos();
            assert!((info.brim_outer - outer).abs() < 0.1, "{m:?}");
            for p in &ps {
                let c = geom::contour(p, Role::Stitch, geom::PER);
                // 線の終わりは、次の線の始まり（最後の線は最初の線へ）
                let st = stitch(p);
                for (i, q) in st.iter().enumerate() {
                    let (e, n) = (geom::sample(q, 2), geom::sample(st[(i + 1) % st.len()], 2));
                    let (e, n) = (e[e.len() - 1], n[0]);
                    assert!((e.0 - n.0).hypot(e.1 - n.1) < 1e-9, "{} {i} {m:?}", p.name);
                }
                assert!(!geom::self_intersects(&c), "{} {m:?}", p.name);
                assert_eq!(c, geom::contour(p, Role::AllowanceBase, geom::PER));
                // 縫い代を付けた裁ち線も交わらない
                assert!(geom::signed_area(&c).abs() > 5e3);
                let cut = geom::offset(&c, m.seam_allowance);
                let (b0, b1) = (bbox(&c), bbox(&cut));
                assert!(
                    b1.2 - b1.0 > b0.2 - b0.0 && b1.3 - b1.1 > b0.3 - b0.1,
                    "{} {m:?}",
                    p.name
                );
                assert!(!geom::self_intersects(&cut), "{} {m:?}", p.name);
                // 合印と地の目線は輪郭の中か上にある
                let (x0, y0, x1, y1) = b0;
                for q in p.paths.iter().filter(|q| q.role != Role::Stitch) {
                    for (x, y) in geom::sample(q, 2) {
                        assert!(
                            x > x0 - 1e-6 && x < x1 + 1e-6 && y > y0 - 1e-6 && y < y1 + 1e-6,
                            "{} {m:?} {x} {y} {b0:?}",
                            p.name
                        );
                    }
                }
            }
            // 3 つのパーツは横に並び、縫い代を付けても重ならない（間は 6 cm、縫い代は 1.5 cm まで）
            let bb: Vec<_> = ps
                .iter()
                .map(|p| bbox(&geom::contour(p, Role::Stitch, geom::PER)))
                .collect();
            for i in 0..2 {
                assert!(
                    (bb[i + 1].0 - bb[i].2 - GAP).abs() < 0.5,
                    "{i} {m:?} {bb:?}"
                );
            }
            for q in &bb {
                assert!(q.1.abs() < 1e-6, "{m:?} {bb:?}");
            }
            // サイドの左右の端・ブリムの左右の端は同じ長さ（はぎ目）
            for (i, w) in [(1, m.height), (2, m.brim)] {
                let s = stitch(&ps[i]);
                assert!((len_of(s[1]) - w).abs() < 1e-9);
                assert!((len_of(s[3]) - w).abs() < 1e-9);
            }
        }
    }
}

/// サイドの形（Z-05）: トップを小さくする量が 0 なら長方形、少しでもあれば扇。量が大きいほど上の辺が短く、弧が深い。
#[test]
fn side_is_a_rectangle_or_a_fan() {
    let flat = HatMeasurements {
        taper: 0.0,
        ..Default::default()
    };
    let (ps, info) = hat_pieces(&flat).unwrap();
    assert_eq!(info.top_round, 575.0);
    assert_eq!(info.side_top, 575.0);
    assert_eq!(info.side_bottom, 575.0);
    // 長方形: 幅は かぶり口 ÷ 2 = 28.75 cm、高さ 8.5 cm。トップ（横の半分 b）の右に 6 cm あけて置く
    let c = geom::contour(&ps[1], Role::Stitch, geom::PER);
    let (x0, y0, x1, y1) = bbox(&c);
    let b = top_axes(&flat).1;
    assert!((x0 - (b + GAP)).abs() < 1e-9 && (x1 - x0 - 287.5).abs() < 1e-9);
    assert_eq!((y0, y1), (0.0, 85.0));
    // ほんの少しの量では、長方形とほとんど同じ
    let near = HatMeasurements {
        taper: 0.01,
        ..Default::default()
    };
    let (qs, _) = hat_pieces(&near).unwrap();
    let b = bbox(&geom::contour(&qs[1], Role::Stitch, geom::PER));
    assert!(
        (b.2 - b.0 - 287.5).abs() < 0.01 && (b.3 - 85.0).abs() < 0.01,
        "{b:?}"
    );
    let mut last = 0.0;
    for taper in [20.0, 60.0, 100.0, 150.0] {
        let m = HatMeasurements {
            taper,
            ..Default::default()
        };
        let (ps, info) = hat_pieces(&m).unwrap();
        assert!((info.side_bottom - info.side_top - taper).abs() < 0.1);
        // 弧の深さ（左右の端が下の辺のまん中より上がる量）は、量とともに大きくなる
        let c = geom::contour(&ps[1], Role::Stitch, geom::PER);
        let rise = bbox(&c).3 - 85.0;
        assert!(rise > last, "{taper}: {rise}");
        last = rise;
    }
}

/// ブリムの形（Z-06）: 傾きが小さい（水平に近い）ほど外側の辺が長く、扇が大きく開く。幅を変えても内側の辺は同じ。
#[test]
fn brim_opens_with_a_flatter_slope() {
    let mut last = f64::INFINITY;
    for slope in [15.0, 35.0, 50.0, 75.0] {
        let m = HatMeasurements {
            slope,
            ..Default::default()
        };
        let (_, info) = hat_pieces(&m).unwrap();
        assert!((info.brim_inner - 575.0).abs() < 0.1, "{slope}");
        assert!(info.brim_outer < last);
        last = info.brim_outer;
        assert!(info.span > 575.0 / PI && info.span < 575.0 / PI + 120.0);
    }
    let wide = HatMeasurements {
        brim: 90.0,
        slope: 35.0,
        ..Default::default()
    };
    let (ps, info) = hat_pieces(&wide).unwrap();
    assert!((info.brim_inner - 575.0).abs() < 0.1);
    assert!((info.brim_outer - (575.0 + 2.0 * PI * 90.0 * 35f64.to_radians().cos())).abs() < 0.1);
    assert_eq!(warnings_hat(&wide), vec![]);
    // トップとサイドは、ブリムの欄で変わらない
    let (base, _) = hat_pieces(&HatMeasurements::default()).unwrap();
    assert_eq!(ps[0], base[0]);
    assert_eq!(ps[1], base[1]);
    assert_ne!(ps[2], base[2]);
}

/// 止める値（Z-01・Z-04）。
#[test]
fn hat_refuses_values_out_of_range() {
    let d = HatMeasurements::default;
    for (m, field) in [
        (HatMeasurements { head: 400.0, ..d() }, "head"),
        (HatMeasurements { head: 700.0, ..d() }, "head"),
        (
            HatMeasurements {
                head: f64::NAN,
                ..d()
            },
            "head",
        ),
        (
            HatMeasurements {
                seam_allowance: 3.0,
                ..d()
            },
            "seam_allowance",
        ),
        (HatMeasurements { ease: 50.0, ..d() }, "hat_ease"),
        (HatMeasurements { ease: -1.0, ..d() }, "hat_ease"),
        (
            HatMeasurements {
                height: 40.0,
                ..d()
            },
            "hat_height",
        ),
        (
            HatMeasurements {
                height: 140.0,
                ..d()
            },
            "hat_height",
        ),
        (
            HatMeasurements {
                taper: 160.0,
                ..d()
            },
            "hat_taper",
        ),
        (HatMeasurements { brim: 20.0, ..d() }, "hat_brim"),
        (HatMeasurements { brim: 130.0, ..d() }, "hat_brim"),
        (HatMeasurements { slope: 10.0, ..d() }, "hat_slope"),
        (HatMeasurements { slope: 80.0, ..d() }, "hat_slope"),
    ] {
        let e = hat_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{m:?}: {e:?}");
    }
    // 小さい頭まわりで、トップを小さくしすぎる（トップの一周が頭まわりの線の 0.7 倍より小さい）
    let m = HatMeasurements {
        head: 450.0,
        ease: 0.0,
        taper: 140.0,
        ..d()
    };
    let e = validate_hat(&m).unwrap_err();
    assert_eq!(e.0, "hat_taper");
    assert!(
        e.1.contains("トップの一周 31.0 cm が、頭まわりの線 45.0 cm の 0.7 倍より小さくなります")
            && e.1.contains("13.5 cm 以下"),
        "{}",
        e.1
    );
    let e = validate_hat(&HatMeasurements { slope: 80.0, ..d() }).unwrap_err();
    assert!(
        e.1.contains("つばの傾きは 15〜75° にしてください"),
        "{}",
        e.1
    );
    let e = validate_hat(&HatMeasurements { brim: 20.0, ..d() }).unwrap_err();
    assert_eq!(e.1, "つばの幅は 3〜12 cm にしてください");
    // 範囲の端は作れる
    for m in [
        HatMeasurements { head: 440.0, ..d() },
        HatMeasurements { head: 660.0, ..d() },
        HatMeasurements { ease: 0.0, ..d() },
        HatMeasurements {
            taper: 150.0,
            ..d()
        },
        HatMeasurements { slope: 15.0, ..d() },
        HatMeasurements { slope: 75.0, ..d() },
    ] {
        assert!(hat_pieces(&m).is_ok(), "{m:?}");
    }
}

/// 注意（Z-09）: きついゆとり・浅いかぶり・広いつば。号の表の値と完成形の値では出ない。
#[test]
fn hat_warns_about_tight_shallow_and_wide() {
    let d = HatMeasurements::default;
    let w = warnings_hat(&HatMeasurements { ease: 0.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "hat_ease");
    assert!(
        w[0].1.contains("頭まわりのゆとり 0.0 cm は小さく"),
        "{}",
        w[0].1
    );
    let w = warnings_hat(&HatMeasurements {
        height: 60.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "hat_height");
    assert!(
        w[0].1.contains("13.7 cm は浅く") && w[0].1.contains("頭まわり × 0.26 = 14.6 cm 以上"),
        "{}",
        w[0].1
    );
    let w = warnings_hat(&HatMeasurements { brim: 110.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "hat_brim");
    assert!(w[0].1.contains("つばの幅 11.0 cm は広く"), "{}", w[0].1);
    assert_eq!(
        warnings_hat(&HatMeasurements { brim: 100.0, ..d() }),
        vec![]
    );
    for base in sizes() {
        for m in &variants(&base)[..2] {
            assert_eq!(warnings_hat(m), vec![], "{m:?}");
        }
    }
}

/// 号の表の式（Z-12）: サイドの高さ = 頭まわり × 0.15、つばの幅 = 頭まわり × 0.105（5 mm 単位）。
/// 既定（頭まわり 56 cm）の欄の値と同じになる。
#[test]
fn size_table_values_come_from_the_head() {
    let d = HatMeasurements::default();
    assert_eq!(height_for(d.head), d.height);
    assert_eq!(brim_for(d.head), d.brim);
    let h: Vec<f64> = HEADS.iter().map(|&x| height_for(x)).collect();
    assert_eq!(h, [80.0, 80.0, 85.0, 85.0, 90.0, 95.0]);
    let b: Vec<f64> = HEADS.iter().map(|&x| brim_for(x)).collect();
    assert_eq!(b, [55.0, 55.0, 60.0, 60.0, 65.0, 65.0]);
    let h: Vec<f64> = KID_HEADS.iter().map(|&x| height_for(x)).collect();
    assert_eq!(h, [75.0, 80.0, 80.0, 80.0, 80.0, 85.0]);
    let b: Vec<f64> = KID_HEADS.iter().map(|&x| brim_for(x)).collect();
    assert_eq!(b, [55.0, 55.0, 55.0, 55.0, 55.0, 60.0]);
    // 子どもの頭まわりは、フレンチスリーブ（F-12）と同じ式
    let k: Vec<f64> = (0..6)
        .map(|i| crate::french::kid_head(100.0 + 10.0 * i as f64))
        .collect();
    assert_eq!(k, KID_HEADS);
    // どの号も、かぶりの深さは 頭まわり × 0.26 より深い
    for m in sizes() {
        assert!(depth(&m) > DEPTH_MIN * m.head + 5.0, "{m:?}");
    }
}

/// 枚数と接着芯（Z-02・Z-14）と、範囲の端の値を組み合わせても線が交わらないこと。
#[test]
fn hat_cut_counts_and_extreme_values() {
    assert_eq!(marker::cut_counts("HatTop"), (2, false));
    assert_eq!(marker::cut_counts("HatSide"), (4, false));
    assert_eq!(marker::cut_counts("HatBrim"), (4, false));
    assert_eq!(marker::fusible_counts("HatBrim"), Some((2, false)));
    assert_eq!(marker::fusible_counts("HatTop"), None);
    assert_eq!(marker::fusible_counts("HatSide"), None);
    let mut n = 0;
    for head in [440.0, 560.0, 660.0] {
        for ease in [0.0, 40.0] {
            for height in [50.0, 130.0] {
                for taper in [0.0, 5.0, 130.0] {
                    for brim in [30.0, 120.0] {
                        for slope in [15.0, 45.0, 75.0] {
                            for seam_allowance in [5.0, 15.0] {
                                let m = HatMeasurements {
                                    head,
                                    seam_allowance,
                                    ease,
                                    height,
                                    taper,
                                    brim,
                                    slope,
                                };
                                let (ps, info) =
                                    hat_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
                                assert!((info.side_top - info.top_edge).abs() < 0.1, "{m:?}");
                                assert!((info.side_bottom - info.brim_inner).abs() < 0.1, "{m:?}");
                                for p in &ps {
                                    let c = geom::contour(p, Role::Stitch, geom::PER);
                                    assert!(!geom::self_intersects(&c), "{} {m:?}", p.name);
                                    assert!(c.iter().all(|q| q.0.is_finite() && q.1.is_finite()));
                                }
                                n += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(n, 432);
}
