use super::*;
use crate::marker;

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

/// ベビー 50〜95（身長 cm, 首回り）。pattern-web の表（`BABY_SIZES` の首回りの列）と同じ値。
const BABY: [(f64, f64); 6] = [
    (50.0, 220.0),
    (60.0, 230.0),
    (70.0, 240.0),
    (80.0, 250.0),
    (90.0, 260.0),
    (95.0, 265.0),
];

/// 号の行の値（pattern-web `stai_rows` と同じ式）。
fn sizes() -> Vec<StaiMeasurements> {
    BABY.iter()
        .map(|&(h, neck)| StaiMeasurements {
            neck,
            width: width_for(neck),
            length: length_for(10.0 * h),
            ..Default::default()
        })
        .collect()
}

/// 完成形「大きめのスタイ」の値（app.js `KID_STYLE` と同じ式）: 丈は号の値 + 4 cm、幅は号の値 + 3 cm。
fn large(m: &StaiMeasurements) -> StaiMeasurements {
    StaiMeasurements {
        length: m.length + 40.0,
        width: m.width + 30.0,
        ..m.clone()
    }
}

/// 既定、大きめのスタイ、太い帯と広い縫い代、細い帯と狭い縫い代。
fn variants(m: &StaiMeasurements) -> Vec<StaiMeasurements> {
    vec![
        m.clone(),
        large(m),
        StaiMeasurements {
            strap: 50.0,
            seam_allowance: 12.0,
            width: m.width + 20.0,
            ..m.clone()
        },
        StaiMeasurements {
            strap: 40.0,
            seam_allowance: 5.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（ST-01〜ST-05）: パーツは 1 つだけ。ひも・スナップのパーツや印はない。既定はベビー 80 の行。
#[test]
fn default_stai_is_one_piece() {
    let m = StaiMeasurements::default();
    assert_eq!(m, sizes()[3]);
    let (ps, info) = stai_pieces(&m).unwrap();
    assert_eq!(ps.len(), 1);
    let p = &ps[0];
    assert_eq!(p.name, "Stai");
    assert_eq!(p.labels.len(), 1);
    assert_eq!(p.labels[0].text_ja, "スタイ（表 1・裏 1）");
    assert_eq!(stitch(p).len(), 4);
    assert_eq!(count(p, Role::AllowanceBase), 4);
    assert_eq!(count(p, Role::Grain), 1);
    // 合印 2 つ（下の端のまん中・衿ぐりの前中心）と、面ファスナーの位置の四角 1 つ
    assert_eq!(count(p, Role::Notch), 3);
    assert_eq!(count(p, Role::Dart), 0);
    assert_eq!(info.neck_round, 290.0);
    assert_eq!(info.tab_extra, TAB_EXTRA);
    assert!((info.neck_edge - 302.0).abs() < 0.1, "{}", info.neck_edge);
    assert!((info.width - 240.0).abs() < 0.3, "{}", info.width);
    assert!((info.neck_dia - 114.0).abs() < 0.1, "{}", info.neck_dia);
    assert!((info.height - 289.5).abs() < 0.1, "{}", info.height);
    assert_eq!((info.length, info.strap), (140.0, 45.0));
    assert_eq!((info.gap, info.tape), (TAB_GAP, TAPE));
    assert!(warnings_stai(&m).is_empty());
    assert_eq!(marker::cut_counts("Stai"), (2, false));
    assert_eq!(marker::fusible_counts("Stai"), None);
}

/// どの号・どの形でも: 輪郭が閉じ、交わらず、衿ぐりの一周が 首回り + ゆとり、幅が欄の値、左右が同じ形、注意なし。
#[test]
fn outline_closes_and_neckline_matches_in_every_size() {
    for m0 in sizes() {
        for (k, m) in variants(&m0).into_iter().enumerate() {
            let (ps, info) = stai_pieces(&m).unwrap_or_else(|e| panic!("{k} {m:?} {e:?}"));
            let p = &ps[0];
            let st = stitch(p);
            for i in 0..4 {
                let a = geom::sample(st[i], geom::PER);
                let b = geom::sample(st[(i + 1) % 4], geom::PER);
                let (e, s) = (a[a.len() - 1], b[0]);
                assert!((e.0 - s.0).hypot(e.1 - s.1) < 1e-9, "{i} {m:?}");
            }
            // 衿ぐりの線（半円の中心から中心まで）= 首回り + ゆとり + 面ファスナーから先の分 × 2。
            // 面ファスナーの中心どうしを重ねて留めると、衿ぐりの一周が 首回り + ゆとり
            assert!((len_of(st[2]) - info.neck_edge).abs() < 1e-9);
            let closed = info.neck_edge - 2.0 * TAB_EXTRA;
            assert!((closed - (m.neck + m.ease)).abs() < 0.1, "{m:?}");
            assert!((len_of(st[0]) - info.outer_edge).abs() < 1e-9);
            // 帯の先の半円は左右で同じ長さ（半径 = 帯の幅の半分）
            assert!((len_of(st[1]) - len_of(st[3])).abs() < 1e-9);
            assert!((len_of(st[1]) - PI * m.strap / 2.0).abs() < 0.1, "{m:?}");
            let c = geom::contour(p, Role::Stitch, geom::PER);
            let s = bbox(&c);
            assert!((s.2 - s.0 - m.width).abs() < 0.3, "{k} {m:?} {s:?}");
            assert!((s.0 + s.2).abs() < 1e-6 && s.1.abs() < 1e-6, "{s:?}");
            assert!((info.width - (s.2 - s.0)).abs() < 1e-9);
            assert!((info.height - (s.3 - s.1)).abs() < 1e-9);
            // 高さ = 丈 + 衿ぐりの直径 + 帯（先は、円のてっぺんより少し低い）
            assert!(
                info.height > m.length + info.neck_dia
                    && info.height < m.length + info.neck_dia + m.strap + 1.0
            );
            // 左右が同じ形: 外まわりと衿ぐりの点が、中心線で対称
            for i in [0, 2] {
                let v = geom::control_points(st[i]);
                for (a, b) in v.iter().zip(v.iter().rev()) {
                    assert!((a.0 + b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
                }
            }
            for role in [Role::Stitch, Role::AllowanceBase] {
                let c = geom::contour(p, role, geom::PER);
                assert!(!geom::self_intersects(&c), "{role:?} {k} {m:?}");
                assert!(geom::signed_area(&c).abs() > 1e4);
            }
            // 裁ち線は交わらず、出来上がり線を縫い代の分だけ包む（左右の帯の先の裁ち線どうしも重ならない）
            let cut = geom::offset(
                &geom::contour(p, Role::AllowanceBase, geom::PER),
                m.seam_allowance,
            );
            assert!(!geom::self_intersects(&cut), "{k} {m:?}");
            let cb = bbox(&cut);
            for d in [s.0 - cb.0, cb.2 - s.2, s.1 - cb.1, cb.3 - s.3] {
                assert!((d - m.seam_allowance).abs() < 0.5, "{k} {m:?} {d}");
            }
            assert!(TAB_GAP - 2.0 * m.seam_allowance >= 6.0 - 1e-9);
            // 面ファスナーの四角（1 辺 2.5 cm）は、左の帯の先の中に入る
            let sq = p
                .paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .map(geom::control_points)
                .find(|v| v.len() == 5)
                .unwrap();
            assert!(sq.iter().all(|q| q.0 < 0.0));
            for q in &sq[..4] {
                let (d, _) = geom::nearest_on(&c, *q);
                assert!(d >= 5.0, "{k} {m:?} {d}");
            }
            assert!((sq[0].0 - sq[1].0).hypot(sq[0].1 - sq[1].1) - TAPE < 1e-9);
            // どの号の行・どの完成形でも、注意なし
            assert!(warnings_stai(&m).is_empty(), "{k} {m:?}");
        }
    }
}

/// 欄が形を決める: ゆとりは衿ぐりだけ、丈は下の端、幅は広がり方、帯の幅は帯と全体の高さ。
#[test]
fn fields_set_the_neck_length_width_and_strap() {
    let m = StaiMeasurements::default();
    let (_, a) = stai_pieces(&m).unwrap();
    let loose = StaiMeasurements {
        ease: m.ease + 10.0,
        ..m.clone()
    };
    let (_, b) = stai_pieces(&loose).unwrap();
    assert_eq!(b.neck_round - a.neck_round, 10.0);
    assert!((b.neck_edge - a.neck_edge - 10.0).abs() < 0.1);
    assert!((a.neck_edge - a.neck_round - 2.0 * TAB_EXTRA).abs() < 0.1);
    assert!(b.neck_dia > a.neck_dia + 2.5 && b.neck_dia < a.neck_dia + 4.0);
    assert!((b.width - a.width).abs() < 0.3);
    let long = StaiMeasurements {
        length: m.length + 30.0,
        ..m.clone()
    };
    let (_, c) = stai_pieces(&long).unwrap();
    assert!((c.height - a.height - 30.0).abs() < 0.3);
    assert_eq!(c.neck_dia, a.neck_dia);
    assert!((c.width - a.width).abs() < 0.3);
    let wide = StaiMeasurements {
        width: m.width + 30.0,
        ..m.clone()
    };
    let (_, d) = stai_pieces(&wide).unwrap();
    assert!((d.width - a.width - 30.0).abs() < 0.4);
    assert!((d.height - a.height).abs() < 0.3);
    assert!(d.outer_edge > a.outer_edge + 20.0);
    assert_eq!(d.neck_edge, a.neck_edge);
    let thick = StaiMeasurements {
        strap: m.strap + 10.0,
        ..m.clone()
    };
    let (_, e) = stai_pieces(&thick).unwrap();
    assert_eq!(e.strap, 55.0);
    assert!((e.neck_edge - a.neck_edge).abs() < 0.1);
    assert!(e.height > a.height + 8.0);
    // 縫い代は、出来上がり線を変えない
    let sa = StaiMeasurements {
        seam_allowance: 5.0,
        ..m.clone()
    };
    let (_, g) = stai_pieces(&sa).unwrap();
    assert_eq!(g, a);
    // 作れる幅の範囲: 細い側は帯の輪の幅（衿ぐりの直径 + 帯 × 2）に近く、広い側は丈で広がる
    let (lo, hi) = width_range(&m);
    assert!(
        lo > a.neck_dia + 2.0 * m.strap - 1.0 && lo < a.neck_dia + 2.0 * m.strap + 10.0,
        "{lo}"
    );
    assert!(hi > lo + 80.0, "{lo} {hi}");
    assert!(width_range(&long).1 > hi + 15.0);
}

/// 止める値（ST-10）。
#[test]
fn refuses_values_out_of_range() {
    let d = StaiMeasurements::default();
    let bad = |m: StaiMeasurements, field: &str, part: &str| {
        let e = stai_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{e:?}");
        assert!(e.1.contains(part), "{e:?}");
    };
    for (lo, hi, name, part) in [
        (NECK_RANGE.0, NECK_RANGE.1, "neck", "首回りは 20〜45 cm"),
        (
            SEAM_RANGE.0,
            SEAM_RANGE.1,
            "seam_allowance",
            "縫い代は 0.5〜1.2 cm",
        ),
        (
            EASE_RANGE.0,
            EASE_RANGE.1,
            "stai_ease",
            "首回りのゆとりは 2〜8 cm",
        ),
        (
            LENGTH_RANGE.0,
            LENGTH_RANGE.1,
            "stai_length",
            "丈は 8〜25 cm",
        ),
        (
            STRAP_RANGE.0,
            STRAP_RANGE.1,
            "stai_strap",
            "首に回る帯の幅は 4〜6 cm",
        ),
    ] {
        for v in [lo - 1.0, hi + 1.0] {
            let mut m = d.clone();
            for (k, slot) in m.fields_mut() {
                if k == name {
                    *slot = v;
                }
            }
            bad(m, name, part);
        }
        // 端の値は、その欄では断らない（幅が合わなくなることはある）
        for v in [lo, hi] {
            let mut m = d.clone();
            for (k, slot) in m.fields_mut() {
                if k == name {
                    *slot = v;
                }
            }
            if let Err(e) = stai_pieces(&m) {
                assert_eq!(e.0, "stai_width", "{name} {v} {e:?}");
            }
        }
    }
    for (name, _, _) in d.body_fields().into_iter().chain(d.style_fields()) {
        for (v, part) in [(f64::NAN, "数値ではありません"), (-1.0, "0 以上")] {
            let mut m = d.clone();
            for (k, slot) in m.fields_mut() {
                if k == name {
                    *slot = v;
                }
            }
            bad(m, name, part);
        }
    }
    // 幅: 帯の輪より細くはできず、丈のわりに広すぎる形（帯の先で線が折れる）も作らない。文に作れる範囲を出す
    let (lo, hi) = width_range(&d);
    assert!(
        (lo - 204.4).abs() < 0.1 && (hi - 307.9).abs() < 0.1,
        "{lo} {hi}"
    );
    bad(
        StaiMeasurements {
            width: 200.0,
            ..d.clone()
        },
        "stai_width",
        "幅は 20.5〜30.5 cm にしてください",
    );
    bad(
        StaiMeasurements {
            width: 310.0,
            ..d.clone()
        },
        "stai_width",
        "幅は 20.5〜30.5 cm にしてください",
    );
    for w in [205.0, 305.0] {
        let m = StaiMeasurements {
            width: w,
            ..d.clone()
        };
        assert!(stai_pieces(&m).is_ok(), "{w}");
    }
    // 大きい首回りでも、幅を合わせれば作れる
    let adult = StaiMeasurements {
        neck: 450.0,
        ..d.clone()
    };
    bad(adult.clone(), "stai_width", "幅は");
    let lo = width_range(&adult).0;
    let m = StaiMeasurements {
        width: (lo / 5.0).ceil() * 5.0,
        ..adult
    };
    assert!(stai_pieces(&m).is_ok());
}

/// 注意（ST-09）: きつい首・ゆるい首・長い丈。
#[test]
fn warns_on_tight_loose_or_long_values() {
    let d = StaiMeasurements::default();
    let warn = |m: &StaiMeasurements| {
        assert!(stai_pieces(m).is_ok(), "{m:?}");
        warnings_stai(m)
    };
    let tight = StaiMeasurements {
        ease: 25.0,
        ..d.clone()
    };
    let w = warn(&tight);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "stai_ease");
    assert!(w[0].1.contains("首がきつく") && w[0].1.contains("指が 2 本"));
    let loose = StaiMeasurements {
        ease: 65.0,
        ..d.clone()
    };
    let w = warn(&loose);
    assert_eq!(w.len(), 1);
    assert!(w[0].0 == "stai_ease" && w[0].1.contains("すき間"));
    let long = StaiMeasurements {
        length: 205.0,
        ..d.clone()
    };
    let w = warn(&long);
    assert_eq!(w.len(), 1);
    assert!(w[0].0 == "stai_length" && w[0].1.contains("踏んで"));
    // 境の値は注意なし
    for m in [
        StaiMeasurements {
            ease: EASE_TIGHT,
            ..d.clone()
        },
        StaiMeasurements {
            ease: EASE_LOOSE,
            ..d.clone()
        },
        StaiMeasurements {
            length: LENGTH_SOFT,
            ..d.clone()
        },
    ] {
        assert!(warn(&m).is_empty(), "{m:?}");
    }
}

/// 号の表の式（ST-12）と、号が上がると大きくなること。
#[test]
fn table_values_follow_the_formulas() {
    assert_eq!(width_for(220.0), 210.0);
    assert_eq!(width_for(250.0), 240.0);
    assert_eq!(width_for(265.0), 255.0);
    assert_eq!(length_for(500.0), 110.0);
    assert_eq!(length_for(800.0), 140.0);
    assert_eq!(length_for(950.0), 155.0);
    let mut prev: Option<StaiInfo> = None;
    for m in sizes() {
        let (_, i) = stai_pieces(&m).unwrap();
        // 留めたときの衿ぐりは、首回りより 4 cm 大きい
        assert_eq!(i.neck_round - m.neck, 40.0);
        if let Some(p) = prev {
            assert!(i.neck_round > p.neck_round && i.neck_dia > p.neck_dia);
            assert!(i.width > p.width + 4.0 && i.height > p.height + 4.0);
        }
        prev = Some(i);
    }
}

/// 範囲の端の値を組み合わせても、作れるものは線が交わらず、衿ぐりが合う（点を粗く取って確かめる）。断るのは幅（ST-10）だけ。
#[test]
fn outline_stays_simple_at_the_range_limits() {
    let (mut made, mut refused) = (0, 0);
    for neck in [200.0, 250.0, 450.0] {
        for ease in [20.0, 80.0] {
            for length in [80.0, 140.0, 250.0] {
                for strap in [40.0, 60.0] {
                    for seam_allowance in [5.0, 12.0] {
                        let base = StaiMeasurements {
                            neck,
                            seam_allowance,
                            ease,
                            length,
                            width: 0.0,
                            strap,
                        };
                        let (lo, hi) = width_range(&base);
                        assert!(hi > lo + 10.0, "{base:?} {lo} {hi}");
                        for width in [lo - 5.0, lo, (lo + hi) / 2.0, hi, hi + 5.0] {
                            let m = StaiMeasurements {
                                width,
                                ..base.clone()
                            };
                            let Ok((ps, info)) = stai_pieces(&m) else {
                                let e = validate_stai(&m).unwrap_err();
                                assert_eq!(e.0, "stai_width", "{e:?}");
                                assert!(width < lo || width > hi);
                                refused += 1;
                                continue;
                            };
                            made += 1;
                            let p = &ps[0];
                            assert!(
                                (info.neck_edge - 2.0 * TAB_EXTRA - info.neck_round).abs() < 0.1,
                                "{m:?}"
                            );
                            assert!((info.width - width).abs() < 0.5, "{m:?} {}", info.width);
                            for role in [Role::Stitch, Role::AllowanceBase] {
                                let c = geom::contour(p, role, 6);
                                assert!(!geom::self_intersects(&c), "{role:?} {m:?}");
                                assert!(c.iter().all(|q| q.0.is_finite() && q.1.is_finite()));
                            }
                            let cut = geom::offset(
                                &geom::contour(p, Role::AllowanceBase, 6),
                                m.seam_allowance,
                            );
                            assert!(!geom::self_intersects(&cut), "{m:?}");
                        }
                    }
                }
            }
        }
    }
    assert_eq!((made, refused), (216, 144));
}
