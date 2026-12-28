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

/// 婦人 5〜15 号（ウエスト, ヒップ）と子ども 100〜150（ウエスト, ヒップ, 股上, パンツ丈）。pattern-web の表と同じ値。
const WOMEN: [(f64, f64); 6] = [
    (580.0, 840.0),
    (610.0, 870.0),
    (640.0, 910.0),
    (670.0, 950.0),
    (700.0, 980.0),
    (730.0, 1010.0),
];
const KIDS: [(f64, f64, f64, f64); 6] = [
    (480.0, 560.0, 180.0, 560.0),
    (500.0, 600.0, 194.0, 630.0),
    (520.0, 650.0, 208.0, 700.0),
    (540.0, 700.0, 222.0, 770.0),
    (560.0, 760.0, 236.0, 840.0),
    (590.0, 820.0, 250.0, 910.0),
];

fn sizes() -> Vec<(LeggingsMeasurements, bool)> {
    let mut v = Vec::new();
    for (waist, hip) in WOMEN {
        v.push((
            LeggingsMeasurements {
                waist,
                hip,
                ..Default::default()
            },
            false,
        ));
    }
    for (waist, hip, cd, pl) in KIDS {
        v.push((
            LeggingsMeasurements {
                waist,
                hip,
                crotch_depth: cd,
                inseam: kid_inseam(pl, cd),
                length: kid_length(pl, cd),
                ..Default::default()
            },
            true,
        ));
    }
    v
}

/// 完成形「3 分丈のスパッツ」の値（app.js `STYLE_PRESETS`・`KID_STYLE` と同じ式）。
fn spats(m: &LeggingsMeasurements, kid: bool) -> LeggingsMeasurements {
    LeggingsMeasurements {
        length: if kid {
            round5(m.crotch_depth + 0.3 * m.inseam)
        } else {
            460.0
        },
        ..m.clone()
    }
}

/// 既定、3 分丈、裾の一周を欄で決める、体と同じ大きさ、折り代なし。
fn variants(m: &LeggingsMeasurements, kid: bool) -> Vec<LeggingsMeasurements> {
    vec![
        m.clone(),
        spats(m, kid),
        LeggingsMeasurements {
            hem: round5(0.3 * m.hip),
            ..m.clone()
        },
        LeggingsMeasurements {
            fit: 1.0,
            ..m.clone()
        },
        LeggingsMeasurements {
            hem_allowance: 15.0,
            elastic: 15.0,
            seam_allowance: 15.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（Y-01〜Y-08）: パーツは脚の 1 つだけ。ひも・ベルト・リブのパーツはない。
#[test]
fn default_leggings_is_one_leg_piece() {
    let m = LeggingsMeasurements::default();
    let (ps, info) = leggings_pieces(&m).unwrap();
    assert_eq!(ps.len(), 1);
    let p = &ps[0];
    assert_eq!(p.name, "LeggingsLeg");
    assert_eq!(p.labels.len(), 1);
    assert_eq!(p.labels[0].text_ja, "レギンス（左右対称に 2 枚）");
    assert_eq!(stitch(p).len(), 6);
    let base = p
        .paths
        .iter()
        .filter(|q| q.role == Role::AllowanceBase)
        .count();
    assert_eq!(base, 6);
    assert_eq!(p.paths.iter().filter(|q| q.role == Role::Grain).count(), 1);
    // 合印: 上の辺の脇の位置・裾の中心・前の股ぐり 1 つ・後ろの股ぐり 2 つ
    assert_eq!(p.paths.iter().filter(|q| q.role == Role::Notch).count(), 5);
    assert!(p.paths.iter().all(|q| q.role != Role::Dart));
    assert_eq!(info.hip_round, 819.0);
    assert!((info.thigh - 819.0 * 0.625).abs() < 1e-9);
    assert!((info.knee - 819.0 * 0.39).abs() < 1e-9);
    assert_eq!(info.hem, 195.0);
    assert_eq!(info.elastic, 575.0);
    assert_eq!(info.casing, 35.0);
    assert_eq!((info.length, info.leg), (900.0, 640.0));
    assert!((info.waist_edge - 754.3).abs() < 0.1, "{}", info.waist_edge);
    assert!((info.inseam - 661.3).abs() < 0.1, "{}", info.inseam);
    assert!(
        (info.crotch_front - 265.1).abs() < 0.1,
        "{}",
        info.crotch_front
    );
    assert!(
        (info.crotch_back - 320.9).abs() < 0.1,
        "{}",
        info.crotch_back
    );
    assert!((info.pull_waist - 910.0 / info.waist_edge).abs() < 1e-12);
    assert!((info.pull_hem - 307.5 / 195.0).abs() < 1e-12);
    assert!(warnings_leggings(&m).is_empty());
    // 後ろのほうが股ぐりが長く、上の辺が高い
    assert!(info.crotch_back > info.crotch_front + 40.0);
    assert_eq!(marker::cut_counts("LeggingsLeg"), (2, true));
    assert_eq!(marker::fusible_counts("LeggingsLeg"), None);
}

/// どの号・どの形でも（Y-04・Y-07）: 輪郭は閉じて交わらず、股下の前側と後ろ側は同じ長さ、
/// 後ろの股ぐりは前より長い。裾の線の長さは裾の一周、上の辺はゴムの長さ以上。
#[test]
fn outline_closes_and_inseams_match_in_every_size() {
    for (m0, kid) in sizes() {
        for (k, m) in variants(&m0, kid).into_iter().enumerate() {
            let (ps, info) = leggings_pieces(&m).unwrap_or_else(|e| panic!("{m:?} {e:?}"));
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
            assert!(info.crotch_back > info.crotch_front + 0.1 * m.crotch_depth);
            assert!((len_of(st[5]) - info.hem).abs() < 1e-9);
            assert!((2.0 * len_of(st[2]) - info.waist_edge).abs() < 1e-9);
            assert!(info.waist_edge >= info.elastic, "{k} {m:?}");
            assert!(info.hem <= info.thigh);
            // 股の高さの幅は 仕上がりのヒップ × 0.625
            assert!((info.thigh - 0.625 * m.fit * m.hip).abs() < 1e-9);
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
            // （後ろ中心の角は、傾いた上の辺と股ぐりの線の縫い代が斜めに出合うので、少し高くなる）
            let over = c.3 - s.3 - info.casing;
            assert!(
                (-0.5..0.4 * m.seam_allowance).contains(&over),
                "{k} {m:?} {c:?} {s:?}"
            );
            assert!((s.1 - c.1 - m.hem_allowance).abs() < 1e-6, "{k} {m:?}");
            assert!(c.0 < s.0 - 0.9 * m.seam_allowance && c.2 > s.2 + 0.9 * m.seam_allowance);
            // 既定と 3 分丈は、どの号でも注意なし
            if k < 2 {
                assert!(warnings_leggings(&m).is_empty(), "{k} {m:?}");
                assert!(info.pull_waist < 1.35 && info.pull_hem <= STRETCH_MAX);
            }
        }
    }
}

/// 脚の形（Y-05・Y-06）: 丈を短くすると、その高さで脚の形を切った裾になる。膝より上で切ると膝の点はなく、股下はまっすぐ。
#[test]
fn hem_follows_the_leg_shape_at_any_length() {
    let m = LeggingsMeasurements::default();
    let at = |length: f64| {
        let v = LeggingsMeasurements {
            length,
            ..m.clone()
        };
        leggings_pieces(&v).unwrap()
    };
    // くるぶしまで（股上 + 股下）: くるぶしの上の一周 = 0.9 ×（ヒップ × 0.16 + 6.5 cm）を 5 mm 単位に
    let (_, full) = at(910.0);
    assert_eq!(full.hem, 190.0);
    assert_eq!(ankle_round(&m), 190.0);
    // 膝の高さ（股から 股下 × 0.45 = 29.25 cm 下）: 膝の一周（5 mm 単位）。膝の点は、裾が 3 cm 以上下のときだけ
    let (_, knee) = at(260.0 + 292.5);
    assert_eq!(knee.hem, 320.0);
    assert_eq!(knee.knee, 0.0);
    let (_, below) = at(260.0 + 292.5 + 35.0);
    assert!((below.knee - 319.41).abs() < 1e-9);
    // 短くするほど裾は広い
    let mut prev = 0.0;
    for length in [910.0, 800.0, 700.0, 600.0, 500.0, 400.0, 290.0] {
        let (ps, info) = at(length);
        assert!(info.hem > prev, "{length}");
        prev = info.hem;
        assert_eq!(info.leg, length - 260.0);
        // 膝の点がなければ、股下の線は 2 点の直線
        let n = geom::control_points(stitch(&ps[0])[4]).len();
        assert_eq!(n, if info.knee > 0.0 { 3 } else { 2 }, "{length}");
    }
    // 3 分丈（股下 20 cm）: 股と膝の間
    let (_, s) = at(460.0);
    assert_eq!(s.hem, 380.0);
    assert!(s.hem < s.thigh && s.hem > 319.41);
    // 裾の一周を欄で決める: その値になる。膝より広い裾は、膝から下がまっすぐ（膝でくびれない）
    let wide = LeggingsMeasurements {
        hem: 400.0,
        ..m.clone()
    };
    let (ps, info) = leggings_pieces(&wide).unwrap();
    assert_eq!(info.hem, 400.0);
    assert_eq!(info.knee, 400.0);
    let c = geom::contour(&ps[0], Role::Stitch, geom::PER);
    assert!(!geom::self_intersects(&c));
    // 仕上がりの割合は、幅だけを変える（丈・股上は同じ）
    let loose = LeggingsMeasurements {
        fit: 1.0,
        ..m.clone()
    };
    let (_, l) = leggings_pieces(&loose).unwrap();
    assert_eq!(l.hip_round, 910.0);
    assert_eq!((l.length, l.leg), (900.0, 640.0));
    assert!((l.pull_waist - 910.0 / l.waist_edge).abs() < 1e-12 && l.pull_waist < 1.1);
}

/// 上の辺（Y-08）: ウエストが大きい体では、内へ寄せる量を減らして、上の辺をゴムの長さ以上にする。
#[test]
fn waist_edge_never_gets_shorter_than_the_elastic() {
    let m = LeggingsMeasurements {
        waist: 880.0,
        ..Default::default()
    };
    let (_, info) = leggings_pieces(&m).unwrap();
    assert_eq!(info.elastic, 790.0);
    assert!(
        info.waist_edge >= 790.0 && info.waist_edge < 800.0,
        "{}",
        info.waist_edge
    );
    // ふつうの体では、仕上がりのヒップ × 0.042 だけ内へ寄せる
    let d = LeggingsMeasurements::default();
    let f = frame(&d);
    assert!((f.cfi + f.cbi - 0.042 * 819.0).abs() < 1e-9);
    assert!((f.cbi - 0.7 * 0.042 * 819.0).abs() < 1e-9);
    assert_eq!((f.rise, f.drop), (25.0, 10.0));
}

/// 止める値（Y-01・Y-03・Y-06）。
#[test]
fn refuses_values_out_of_range() {
    let d = LeggingsMeasurements::default();
    let bad = |m: LeggingsMeasurements, field: &str| {
        let e = leggings_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{e:?}");
        e.1
    };
    bad(
        LeggingsMeasurements {
            waist: 300.0,
            ..d.clone()
        },
        "waist",
    );
    bad(
        LeggingsMeasurements {
            hip: 1600.0,
            ..d.clone()
        },
        "hip",
    );
    bad(
        LeggingsMeasurements {
            crotch_depth: 100.0,
            ..d.clone()
        },
        "crotch_depth",
    );
    bad(
        LeggingsMeasurements {
            inseam: 200.0,
            ..d.clone()
        },
        "inseam",
    );
    bad(
        LeggingsMeasurements {
            seam_allowance: 20.0,
            ..d.clone()
        },
        "seam_allowance",
    );
    bad(
        LeggingsMeasurements {
            hem_allowance: 5.0,
            ..d.clone()
        },
        "hem_allowance",
    );
    bad(
        LeggingsMeasurements {
            hem_allowance: 50.0,
            ..d.clone()
        },
        "hem_allowance",
    );
    bad(
        LeggingsMeasurements {
            fit: 0.7,
            ..d.clone()
        },
        "leggings_fit",
    );
    bad(
        LeggingsMeasurements {
            fit: 1.1,
            ..d.clone()
        },
        "leggings_fit",
    );
    bad(
        LeggingsMeasurements {
            elastic: 50.0,
            ..d.clone()
        },
        "leggings_elastic",
    );
    bad(
        LeggingsMeasurements {
            elastic: 0.0,
            ..d.clone()
        },
        "leggings_elastic",
    );
    bad(
        LeggingsMeasurements {
            hem: 50.0,
            ..d.clone()
        },
        "leggings_hem",
    );
    bad(
        LeggingsMeasurements {
            hem: 600.0,
            ..d.clone()
        },
        "leggings_hem",
    );
    bad(
        LeggingsMeasurements {
            hem: -1.0,
            ..d.clone()
        },
        "leggings_hem",
    );
    bad(
        LeggingsMeasurements {
            length: f64::NAN,
            ..d.clone()
        },
        "leggings_length",
    );
    let long = bad(
        LeggingsMeasurements {
            length: 950.0,
            ..d.clone()
        },
        "leggings_length",
    );
    assert!(long.contains("丈は 29〜91 cm"), "{long}");
    bad(
        LeggingsMeasurements {
            length: 280.0,
            ..d.clone()
        },
        "leggings_length",
    );
    // ウエストがヒップより大きい体で、小さく作りすぎ
    let w = bad(
        LeggingsMeasurements {
            waist: 1000.0,
            hip: 900.0,
            fit: 0.8,
            ..d.clone()
        },
        "leggings_fit",
    );
    assert!(w.contains("仕上がりのヒップ 72.0 cm"), "{w}");
    // 境の値は通る
    for m in [
        LeggingsMeasurements {
            length: 290.0,
            ..d.clone()
        },
        LeggingsMeasurements {
            length: 910.0,
            ..d.clone()
        },
        LeggingsMeasurements {
            fit: 0.75,
            ..d.clone()
        },
        LeggingsMeasurements {
            hem: 100.0,
            ..d.clone()
        },
        LeggingsMeasurements {
            hem: 511.0,
            ..d.clone()
        },
    ] {
        leggings_pieces(&m).unwrap();
    }
}

/// 注意（Y-09）: 裾をかかとに通すのに 1.7 倍より伸ばすことになる値。
#[test]
fn warns_when_the_hem_cannot_pass_the_heel() {
    let tight = LeggingsMeasurements {
        fit: 0.75,
        length: 910.0,
        ..Default::default()
    };
    let w = warnings_leggings(&tight);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "leggings_fit");
    assert!(
        w[0].1.contains("裾の一周 16.0 cm") && w[0].1.contains("1.9 倍"),
        "{}",
        w[0].1
    );
    let narrow = LeggingsMeasurements {
        hem: 150.0,
        ..Default::default()
    };
    let w = warnings_leggings(&narrow);
    assert_eq!(w[0].0, "leggings_hem");
    assert!(w[0].1.contains("裾の一周を大きく"));
    assert_eq!(heel_round(&narrow), 307.5);
    // 短い丈は裾が広いので、注意は出ない
    let short = LeggingsMeasurements {
        fit: 0.75,
        length: 460.0,
        ..Default::default()
    };
    assert!(warnings_leggings(&short).is_empty());
}

/// 子どもの号の式（Y-12）: 股下（体）= パンツ丈 − 股上 − 4 cm、丈 = 股上 + 股下 − 1 cm。大人の既定も同じ関係。
#[test]
fn kid_values_follow_the_pants_table() {
    let got: Vec<(f64, f64)> = KIDS
        .iter()
        .map(|&(_, _, cd, pl)| (kid_inseam(pl, cd), kid_length(pl, cd)))
        .collect();
    assert_eq!(
        got,
        [
            (340.0, 510.0),
            (395.0, 580.0),
            (450.0, 650.0),
            (510.0, 720.0),
            (565.0, 790.0),
            (620.0, 860.0)
        ]
    );
    let d = LeggingsMeasurements::default();
    assert_eq!(kid_inseam(950.0, d.crotch_depth), d.inseam);
    assert_eq!(d.length, d.crotch_depth + d.inseam - ABOVE_ANKLE);
    // 欄は 採寸 6 + 形 4。ひも・ボタン・金具・チェックの欄はない
    let names: Vec<&str> = d
        .body_fields()
        .iter()
        .chain(d.style_fields().iter())
        .map(|f| f.0)
        .collect();
    let mut v = d.clone();
    let muts: Vec<&str> = v.fields_mut().iter().map(|f| f.0).collect();
    assert_eq!(names, muts);
    assert_eq!(names.len(), 10);
}

/// 範囲の端の値でも（Y-18）: 作れる値では、出来上がり線・縫い代の元線・裁ち線が交わらず、股下の前後がそろう。
#[test]
fn outline_stays_simple_at_the_range_limits() {
    let mut made = 0;
    for waist in [400.0, 640.0, 1300.0] {
        for hip in [450.0, 910.0, 1500.0] {
            for crotch_depth in [150.0, 260.0, 400.0] {
                for inseam in [250.0, 650.0, 950.0] {
                    for fit in [0.75, 1.0] {
                        for k in [0.0, 0.3, 0.6, 1.0] {
                            for hem in [0.0, 100.0, 250.0] {
                                let m = LeggingsMeasurements {
                                    waist,
                                    hip,
                                    crotch_depth,
                                    inseam,
                                    fit,
                                    hem,
                                    length: crotch_depth + INSEAM_MIN + k * (inseam - INSEAM_MIN),
                                    ..Default::default()
                                };
                                let Ok((ps, info)) = leggings_pieces(&m) else {
                                    // 断るのは、仕上がりのヒップがゴムより小さい体と、股の幅より広い裾だけ
                                    let e = validate_leggings(&m).unwrap_err();
                                    assert!(
                                        e.0 == "leggings_fit" || e.0 == "leggings_hem",
                                        "{e:?}"
                                    );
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
    assert!(made > 1000, "{made}");
}
