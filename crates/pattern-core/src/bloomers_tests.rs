use super::*;
use crate::marker;

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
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

/// ベビー 50〜95 と子ども 100〜150（身長 cm, ウエスト, ヒップ, 股上）。pattern-web の表と同じ値。
const BABY: [(f64, f64, f64, f64); 6] = [
    (50.0, 330.0, 340.0, 115.0),
    (60.0, 400.0, 410.0, 130.0),
    (70.0, 420.0, 440.0, 140.0),
    (80.0, 450.0, 470.0, 155.0),
    (90.0, 470.0, 510.0, 170.0),
    (95.0, 475.0, 535.0, 175.0),
];
const KIDS: [(f64, f64, f64, f64); 6] = [
    (100.0, 480.0, 560.0, 180.0),
    (110.0, 500.0, 600.0, 194.0),
    (120.0, 520.0, 650.0, 208.0),
    (130.0, 540.0, 700.0, 222.0),
    (140.0, 560.0, 760.0, 236.0),
    (150.0, 590.0, 820.0, 250.0),
];

/// 号の行の値（pattern-web `bloomers_rows` と同じ式）。2 つめは身長（cm）、3 つめはベビーの表か。
fn sizes() -> Vec<(BloomersMeasurements, f64, bool)> {
    let mut v = Vec::new();
    for (rows, baby) in [(BABY, true), (KIDS, false)] {
        for (h, waist, hip, cd) in rows {
            v.push((
                BloomersMeasurements {
                    waist,
                    hip,
                    crotch_depth: cd,
                    ease: ease_for(hip, baby),
                    rise_add: rise_add_for(baby),
                    inseam: inseam_for(10.0 * h),
                    ..Default::default()
                },
                h,
                baby,
            ));
        }
    }
    v
}

/// 完成形「すっきりしたブルマ」の値（app.js `KID_STYLE` と同じ式）: ゆとりは号の値 − 6 cm、股下は号の値 − 1.5 cm。
fn slim(m: &BloomersMeasurements) -> BloomersMeasurements {
    BloomersMeasurements {
        ease: m.ease - 60.0,
        inseam: m.inseam - 15.0,
        ..m.clone()
    }
}

/// 既定、すっきりしたブルマ、太いゴムと広い縫い代、細いゴムと狭い縫い代。
fn variants(m: &BloomersMeasurements) -> Vec<BloomersMeasurements> {
    vec![
        m.clone(),
        slim(m),
        BloomersMeasurements {
            elastic: 30.0,
            seam_allowance: 15.0,
            ..m.clone()
        },
        BloomersMeasurements {
            elastic: 10.0,
            seam_allowance: 5.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（BL-01〜BL-08）: パーツは脚の 1 つだけ。ひも・ベルト・フリルのパーツはない。既定はベビー 80 の行。
#[test]
fn default_bloomers_is_one_leg_piece() {
    let m = BloomersMeasurements::default();
    assert_eq!(m, sizes()[3].0);
    let (ps, info) = bloomers_pieces(&m).unwrap();
    assert_eq!(ps.len(), 1);
    let p = &ps[0];
    assert_eq!(p.name, "BloomersLeg");
    assert_eq!(p.labels.len(), 1);
    assert_eq!(p.labels[0].text_ja, "かぼちゃパンツ（左右対称に 2 枚）");
    assert_eq!(stitch(p).len(), 6);
    let base = p
        .paths
        .iter()
        .filter(|q| q.role == Role::AllowanceBase)
        .count();
    assert_eq!(base, 6);
    assert_eq!(p.paths.iter().filter(|q| q.role == Role::Grain).count(), 1);
    // 合印: 上の辺の脇の位置・裾の脇の位置・前の股ぐり 1 つ・後ろの股ぐり 2 つ
    assert_eq!(p.paths.iter().filter(|q| q.role == Role::Notch).count(), 5);
    assert!(p.paths.iter().all(|q| q.role != Role::Dart));
    assert_eq!(info.hip_round, 705.0);
    assert!((info.thigh - 705.0 * 0.65).abs() < 1e-9);
    assert!((info.hem - (705.0 * 0.65 - 2.0 * 0.3 * 40.0)).abs() < 1e-9);
    assert_eq!(info.elastic, 405.0);
    assert_eq!(info.leg_elastic, 275.0);
    assert_eq!((info.casing, info.hem_fold), (30.0, 20.0));
    assert_eq!((info.rise, info.side), (205.0, 245.0));
    assert!(
        (info.waist_edge - 707.9).abs() < 0.1,
        "{} {} {} {}",
        info.waist_edge,
        info.inseam,
        info.crotch_front,
        info.crotch_back
    );
    assert!((info.inseam - 41.8).abs() < 0.1, "{}", info.inseam);
    assert!(
        (info.crotch_front - 211.0).abs() < 0.1,
        "{}",
        info.crotch_front
    );
    assert!(
        (info.crotch_back - 256.7).abs() < 0.1,
        "{}",
        info.crotch_back
    );
    assert!(warnings_bloomers(&m).is_empty());
    // 左右対称に 2 枚。接着芯は使わない
    assert_eq!(marker::cut_counts("BloomersLeg"), (2, true));
    assert_eq!(marker::fusible_counts("BloomersLeg"), None);
}

/// どの号・どの形でも、輪郭が閉じて交わらず、股下の前後が同じ長さ（BL-06）で、はけて（BL-10）、注意が出ない。
#[test]
fn outline_closes_and_inseams_match_in_every_size() {
    for (m0, _, baby) in sizes() {
        for (k, m) in variants(&m0).into_iter().enumerate() {
            let (ps, info) = bloomers_pieces(&m).unwrap_or_else(|e| panic!("{m:?} {e:?}"));
            let p = &ps[0];
            let st = stitch(p);
            for i in 0..6 {
                let a = geom::sample(st[i], geom::PER);
                let b = geom::sample(st[(i + 1) % 6], geom::PER);
                let (e, s) = (a[a.len() - 1], b[0]);
                assert!((e.0 - s.0).hypot(e.1 - s.1) < 1e-9, "{i} {m:?}");
            }
            assert!((len_of(st[0]) - len_of(st[4])).abs() < 1e-9);
            assert!((len_of(st[4]) - info.inseam).abs() < 1e-9);
            assert!((len_of(st[3]) - info.crotch_front).abs() < 1e-9);
            assert!((len_of(st[1]) - info.crotch_back).abs() < 1e-9);
            // 後ろの股ぐりは前より長い（おしり・おむつの分）
            assert!(info.crotch_back > info.crotch_front + 0.1 * info.rise);
            assert!((len_of(st[5]) - info.hem).abs() < 1e-9);
            assert!((2.0 * len_of(st[2]) - info.waist_edge).abs() < 1e-9);
            // 上の辺は、ゴムより長く、ヒップとおなかを通る
            assert!(info.waist_edge >= info.elastic + WAIST_MARGIN, "{k} {m:?}");
            assert!(info.waist_edge >= m.hip + EASE_RANGE.0);
            assert!(info.waist_edge >= info.hip_round);
            // 裾は、裾のゴムより大きく、股の高さの幅より小さい
            assert!(info.hem >= info.leg_elastic + HEM_MARGIN && info.hem < info.thigh);
            assert!((info.thigh - 0.65 * (m.hip + m.ease)).abs() < 1e-9);
            assert_eq!(info.side, m.inseam + m.crotch_depth + m.rise_add);
            for role in [Role::Stitch, Role::AllowanceBase] {
                let c = geom::contour(p, role, geom::PER);
                assert!(!geom::self_intersects(&c), "{role:?} {k} {m:?}");
                assert!(geom::signed_area(&c).abs() > 1e4);
            }
            let cut = geom::offset(
                &geom::contour(p, Role::AllowanceBase, geom::PER),
                m.seam_allowance,
            );
            assert!(!geom::self_intersects(&cut), "{k} {m:?}");
            // 裁ち線は出来上がり線を包む: 上はゴム通しの折り代、下は裾の折り代
            let (s, c) = (bbox(&geom::contour(p, Role::Stitch, geom::PER)), bbox(&cut));
            let over = c.3 - s.3 - info.casing;
            assert!(
                (-0.5..0.4 * m.seam_allowance).contains(&over),
                "{k} {m:?} {c:?} {s:?}"
            );
            assert!((s.1 - c.1 - HEM_FOLD).abs() < 1e-6, "{k} {m:?}");
            assert!(c.0 < s.0 - 0.9 * m.seam_allowance && c.2 > s.2 + 0.9 * m.seam_allowance);
            // どの号の行・どの完成形でも、注意なし
            assert!(warnings_bloomers(&m).is_empty(), "{k} {baby} {m:?}");
        }
    }
}

/// 形（BL-03〜BL-06）: ゆとり・股上に足す量・股下の欄が、幅・高さ・裾を決める。
#[test]
fn fields_set_the_width_rise_and_leg() {
    let m = BloomersMeasurements::default();
    let (_, a) = bloomers_pieces(&m).unwrap();
    let wide = BloomersMeasurements {
        ease: m.ease + 40.0,
        ..m.clone()
    };
    let (_, b) = bloomers_pieces(&wide).unwrap();
    assert_eq!(b.hip_round - a.hip_round, 40.0);
    assert!((b.hem - a.hem - 0.65 * 40.0).abs() < 1e-9);
    assert_eq!(b.side, a.side);
    let deep = BloomersMeasurements {
        rise_add: m.rise_add + 20.0,
        ..m.clone()
    };
    let (ps, c) = bloomers_pieces(&deep).unwrap();
    assert_eq!((c.rise - a.rise, c.side - a.side), (20.0, 20.0));
    assert!(c.crotch_front > a.crotch_front + 15.0 && c.crotch_back > a.crotch_back + 15.0);
    assert_eq!(c.hem, a.hem);
    // 後ろ中心は脇より高く、前中心は脇より低い（5 mm 単位）
    let s = bbox(&geom::contour(&ps[0], Role::Stitch, geom::PER));
    assert_eq!(s.3 - c.side, round5(BACK_RISE * c.rise));
    assert_eq!(round5(FRONT_DROP * c.rise), 10.0);
    let long = BloomersMeasurements {
        inseam: 80.0,
        ..m.clone()
    };
    let (_, d) = bloomers_pieces(&long).unwrap();
    assert_eq!(d.side - a.side, 40.0);
    assert!((a.hem - d.hem - 2.0 * LEG_IN * 40.0).abs() < 1e-9);
    assert!(d.inseam > a.inseam + 39.0);
    // ゴムの幅は、ゴム通しの折り代だけを変える（形は同じ）
    let thick = BloomersMeasurements {
        elastic: 25.0,
        ..m.clone()
    };
    let (_, e) = bloomers_pieces(&thick).unwrap();
    assert_eq!(e.casing, 40.0);
    assert_eq!((e.hip_round, e.side, e.hem), (a.hip_round, a.side, a.hem));
}

/// 止める値（BL-10）。
#[test]
fn refuses_values_out_of_range() {
    let d = BloomersMeasurements::default();
    let bad = |m: BloomersMeasurements, field: &str, part: &str| {
        let e = bloomers_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{e:?}");
        assert!(e.1.contains(part), "{e:?}");
    };
    for (lo, hi, name, part) in [
        (
            WAIST_RANGE.0,
            WAIST_RANGE.1,
            "waist",
            "ウエストは 30〜80 cm",
        ),
        (HIP_RANGE.0, HIP_RANGE.1, "hip", "ヒップは 30〜100 cm"),
        (
            CROTCH_RANGE.0,
            CROTCH_RANGE.1,
            "crotch_depth",
            "股上は 10〜30 cm",
        ),
        (5.0, 15.0, "seam_allowance", "縫い代は 0.5〜1.5 cm"),
        (
            EASE_RANGE.0,
            EASE_RANGE.1,
            "bloomers_ease",
            "ヒップのゆとりは 8〜40 cm",
        ),
        (
            RISE_ADD_RANGE.0,
            RISE_ADD_RANGE.1,
            "bloomers_rise",
            "股上に足す量は 0〜10 cm",
        ),
        (
            INSEAM_RANGE.0,
            INSEAM_RANGE.1,
            "bloomers_inseam",
            "股下は 1〜12 cm",
        ),
        (
            ELASTIC_RANGE.0,
            ELASTIC_RANGE.1,
            "bloomers_elastic",
            "ウエストのゴムの幅は 1〜3 cm",
        ),
    ] {
        for v in [lo - 1.0, hi + 1.0] {
            let mut m = d.clone();
            for (k, slot) in m.fields_mut() {
                if k == name {
                    *slot = v;
                }
            }
            if v < 0.0 {
                bad(m, name, "0 以上");
            } else {
                bad(m, name, part);
            }
        }
        // 範囲の端は作れる（ほかの欄は、端でも作れる大きさにそろえる）
        for v in [lo, hi] {
            let mut m = BloomersMeasurements {
                waist: 300.0,
                hip: 420.0,
                ease: 300.0,
                ..d.clone()
            };
            for (k, slot) in m.fields_mut() {
                if k == name {
                    *slot = v;
                }
            }
            if name == "waist" && v == hi {
                m.hip = 800.0;
            }
            bloomers_pieces(&m).unwrap_or_else(|e| panic!("{name} {v} {e:?}"));
        }
    }
    for v in [f64::NAN, f64::INFINITY] {
        bad(
            BloomersMeasurements {
                hip: v,
                ..d.clone()
            },
            "hip",
            "数値ではありません",
        );
    }
    // おなかが通らない（上の辺の一周 < ウエスト + 4 cm）
    bad(
        BloomersMeasurements {
            waist: 600.0,
            hip: 500.0,
            ease: 100.0,
            ..d.clone()
        },
        "bloomers_ease",
        "おなかを通りません（ヒップのゆとりを 14.0 cm 以上",
    );
    // 裾がゴムより小さくなる（股下が長すぎる）
    bad(
        BloomersMeasurements {
            hip: 500.0,
            ease: 80.0,
            inseam: 120.0,
            ..d.clone()
        },
        "bloomers_inseam",
        "裾の一周 30.5 cm が、裾のゴムの長さの目安 29 cm",
    );
}

/// 注意（BL-09）: ゆとりが小さい、股上に足す量が小さい、裾のギャザーが多い。
#[test]
fn warns_on_tight_low_or_bulky_values() {
    let d = BloomersMeasurements::default();
    let w = warnings_bloomers(&BloomersMeasurements {
        ease: 115.0,
        ..d.clone()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bloomers_ease");
    assert!(w[0].1.contains("ふくらみが出にくく"), "{w:?}");
    assert!(w[0].1.contains("11.8 cm 以上"), "{w:?}");
    assert!(
        warnings_bloomers(&BloomersMeasurements {
            ease: 120.0,
            ..d.clone()
        })
        .is_empty()
    );
    let w = warnings_bloomers(&BloomersMeasurements {
        rise_add: 15.0,
        ..d.clone()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bloomers_rise");
    assert!(w[0].1.contains("後ろが下がりやすく"), "{w:?}");
    assert!(
        warnings_bloomers(&BloomersMeasurements {
            rise_add: 20.0,
            ..d.clone()
        })
        .is_empty()
    );
    let m = BloomersMeasurements {
        waist: 300.0,
        hip: 300.0,
        ease: 400.0,
        inseam: 20.0,
        ..d.clone()
    };
    bloomers_pieces(&m).unwrap();
    let w = warnings_bloomers(&m);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bloomers_ease");
    assert!(w[0].1.contains("ギャザーが多く"), "{w:?}");
}

/// 号の表の式（BL-12）: ゆとり・股上に足す量・股下。ベビーはおむつの分で、子どもより大きい。
#[test]
fn table_values_follow_the_formulas() {
    assert_eq!(ease_for(470.0, true), 235.0);
    assert_eq!(ease_for(340.0, true), 170.0);
    assert_eq!(ease_for(535.0, true), 270.0);
    assert_eq!(ease_for(560.0, false), 225.0);
    assert_eq!(ease_for(820.0, false), 330.0);
    assert_eq!((rise_add_for(true), rise_add_for(false)), (50.0, 30.0));
    assert_eq!(inseam_for(500.0), 25.0);
    assert_eq!(inseam_for(800.0), 40.0);
    assert_eq!(inseam_for(950.0), 50.0);
    assert_eq!(inseam_for(1000.0), 50.0);
    assert_eq!(inseam_for(1500.0), 75.0);
    // 号が上がると、仕上がりのヒップ・脇の丈・ゴムの長さが小さくならない（ベビー 95 → 子ども 100 の境も）
    let mut prev: Option<BloomersInfo> = None;
    for (m, h, _) in sizes() {
        let (_, i) = bloomers_pieces(&m).unwrap();
        if let Some(p) = prev {
            assert!(i.elastic >= p.elastic, "{h}");
            assert!(i.leg_elastic >= p.leg_elastic, "{h}");
            // ベビー 95 → 子ども 100 は、おむつの分がなくなるので、仕上がりのヒップと脇の丈は小さくなってよい
            if h != 100.0 {
                assert!(i.hip_round > p.hip_round, "{h}");
                assert!(i.side > p.side, "{h} {} {}", i.side, p.side);
            }
        }
        prev = Some(i);
    }
}

/// 範囲の端の値を組み合わせても、作れるものは線が交わらない。断るのは BL-10 の 2 つだけ。
#[test]
fn outline_stays_simple_at_the_range_limits() {
    let (mut made, mut refused) = (0, 0);
    for waist in [300.0, 450.0, 800.0] {
        for hip in [300.0, 470.0, 1000.0] {
            for crotch_depth in [100.0, 155.0, 300.0] {
                for ease in [80.0, 235.0, 400.0] {
                    for rise_add in [0.0, 50.0, 100.0] {
                        for inseam in [10.0, 40.0, 120.0] {
                            for (elastic, seam_allowance) in
                                [(10.0, 5.0), (15.0, 10.0), (30.0, 15.0)]
                            {
                                let m = BloomersMeasurements {
                                    waist,
                                    hip,
                                    crotch_depth,
                                    seam_allowance,
                                    ease,
                                    rise_add,
                                    inseam,
                                    elastic,
                                };
                                let Ok((ps, info)) = bloomers_pieces(&m) else {
                                    let e = validate_bloomers(&m).unwrap_err();
                                    assert!(
                                        e.0 == "bloomers_ease" || e.0 == "bloomers_inseam",
                                        "{e:?}"
                                    );
                                    refused += 1;
                                    continue;
                                };
                                made += 1;
                                let p = &ps[0];
                                let st = stitch(p);
                                assert!((len_of(st[0]) - len_of(st[4])).abs() < 1e-9);
                                assert!(info.waist_edge >= info.elastic, "{m:?}");
                                assert!(info.crotch_back > info.crotch_front);
                                for role in [Role::Stitch, Role::AllowanceBase] {
                                    let c = geom::contour(p, role, geom::PER);
                                    assert!(!geom::self_intersects(&c), "{role:?} {m:?}");
                                }
                                let cut = geom::offset(
                                    &geom::contour(p, Role::AllowanceBase, geom::PER),
                                    m.seam_allowance,
                                );
                                assert!(!geom::self_intersects(&cut), "{m:?}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(made > 1500 && refused > 0, "{made} {refused}");
}
