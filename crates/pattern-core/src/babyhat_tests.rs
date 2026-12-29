use super::*;
use crate::geom::{self, P};
use crate::marker;
use crate::model::{Path, Role};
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

/// ベビーの表（身長 50・60・70・80・90・95 cm）の頭まわりの列（mm）。pattern-web の `BABY_SIZES` と同じ値（BH-12）。
const HEADS: [f64; 6] = [340.0, 410.0, 445.0, 470.0, 490.0, 500.0];

fn sizes() -> Vec<BabyHatMeasurements> {
    HEADS
        .iter()
        .map(|&head| BabyHatMeasurements {
            head,
            crown: crown_for(head),
            brim: brim_for(head),
            ..Default::default()
        })
        .collect()
}

/// 号の値、完成形「つば広のベビーの帽子」（号の値 + 1 cm・傾き 50°）、深いクラウンとまっすぐ下がるつば、縫い代の端の値。
fn variants(m: &BabyHatMeasurements) -> Vec<BabyHatMeasurements> {
    vec![
        m.clone(),
        BabyHatMeasurements {
            brim: m.brim + 10.0,
            slope: 50.0,
            ..m.clone()
        },
        BabyHatMeasurements {
            crown: m.crown + 15.0,
            slope: 80.0,
            ease: 30.0,
            ..m.clone()
        },
        BabyHatMeasurements {
            seam_allowance: 5.0,
            slope: 55.0,
            ..m.clone()
        },
        BabyHatMeasurements {
            seam_allowance: 15.0,
            slope: 70.0,
            brim: m.brim - 10.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（BH-01〜BH-06）: パネル 1 つ。形は、同じ値のチューリップハットのパネルと同じ（名前とラベルだけが違う）。
#[test]
fn default_babyhat_is_one_tulip_panel() {
    let m = BabyHatMeasurements::default();
    let (ps, info) = babyhat_pieces(&m).unwrap();
    assert_eq!(ps.len(), 1);
    let p = &ps[0];
    assert_eq!(p.name, "BabyHatPanel");
    assert_eq!(count(p, Role::Stitch), 3);
    assert_eq!(count(p, Role::AllowanceBase), 3);
    assert_eq!(count(p, Role::Notch), 2);
    assert_eq!(count(p, Role::Grain), 1);
    assert_eq!(count(p, Role::Dart), 0);
    assert_eq!(p.labels.len(), 1);
    assert_eq!(p.labels[0].text_en, "BABY HAT PANEL");
    assert_eq!(p.labels[0].text_ja, "パネル（表 6・裏 6）");
    assert_eq!(p.labels[0].height, 3.0);
    // 頭まわり 47 + ゆとり 1.5 = 48.5 cm。パネルの幅はその 6 分の 1
    assert_eq!(info.head_line, 485.0);
    assert_eq!(head_line(&m), 485.0);
    assert!((info.panel_width - 485.0 / 6.0).abs() < 1e-9);
    // 裾の一周 = 48.5 + 2π × 4 × cos 60° = 61.07 cm
    let target = 485.0 + 2.0 * PI * 40.0 * 0.5;
    assert!((info.hem_target - target).abs() < 1e-9);
    assert!((info.hem_round - target).abs() < 0.01, "{}", info.hem_round);
    assert_eq!(info.length, 165.0);
    // クラウン: てっぺんから 12.125 cm（かぶり口 ÷ 4）が丸み、その下 0.375 cm はまっすぐ（かぶり口は、頭まわりの線のすぐ下）
    assert_eq!(info.dome, 121.25);
    assert_eq!(info.straight, 3.75);
    assert!((info.tip_total - 331.6).abs() < 0.1, "{}", info.tip_total);
    assert!((info.seam - 164.7).abs() < 0.1, "{}", info.seam);
    assert!((info.hem_width - 99.2).abs() < 0.1, "{}", info.hem_width);
    assert!((info.drop - 40.0 * 60f64.to_radians().sin()).abs() < 1e-9);
    assert!((brim_drop(&m) - info.drop).abs() < 1e-12);
    assert_eq!(warnings_babyhat(&m), vec![]);
    // 同じ値のチューリップハット（47 cm は、チューリップハットの範囲 44〜66 cm にも入る）と、線が同じ
    let (tp, ti) = tulip::tulip_pieces(&m.as_tulip()).unwrap();
    assert_eq!(tp[0].paths, p.paths);
    assert_eq!(ti, info);
    assert_eq!(tp[0].name, "TulipPanel");
    assert_eq!(tp[0].labels[0].text_en, "TULIP PANEL");
    assert_eq!(tp[0].labels[0].height, 4.0);
    assert_eq!(tp[0].labels[0].at, p.labels[0].at);
}

/// どの号・どの形でも（BH-03〜BH-06）: 頭まわりの線での幅 = 頭まわりの線 ÷ 6、裾の一周 = 式の値。
/// 左右は同じ形で、輪郭は閉じて交わらず、縫い代を付けた裁ち線も交わらない。ラベルの文字はパネルの中に入る。
#[test]
fn panel_matches_the_head_line_and_hem_in_every_size_and_shape() {
    for base in sizes() {
        assert_eq!(warnings_babyhat(&base), vec![], "{base:?}");
        for (vi, m) in variants(&base).into_iter().enumerate() {
            let (ps, info) = babyhat_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            // 完成形「つば広のベビーの帽子」も、どの号でも注意なし
            if vi == 1 {
                assert_eq!(warnings_babyhat(&m), vec![], "{m:?}");
            }
            assert_eq!(info.head_line, m.head + m.ease);
            let target = info.head_line + 2.0 * PI * m.brim * m.slope.to_radians().cos();
            assert!((info.hem_round - target).abs() < 0.01, "{m:?} {info:?}");
            assert!(info.tip_total < tulip::TIP_MAX, "{m:?}");
            assert!(info.sag <= tulip::SAG_MAX * m.brim + 1e-9, "{m:?}");
            let p = &ps[0];
            let st = stitch(p);
            for (i, q) in st.iter().enumerate() {
                let (e, n) = (geom::sample(q, 2), geom::sample(st[(i + 1) % st.len()], 2));
                let (e, n) = (e[e.len() - 1], n[0]);
                assert!((e.0 - n.0).hypot(e.1 - n.1) < 1e-9, "{i} {m:?}");
            }
            // 頭まわりの線の高さで、はぎ目の間が 頭まわりの線 ÷ 6（合印の位置）
            let at = |q: &Path| {
                let v = geom::control_points(q);
                v.into_iter()
                    .find(|w| (w.1 - m.brim).abs() < 1e-9)
                    .unwrap_or_else(|| panic!("{m:?}"))
            };
            let (r, l) = (at(st[1]), at(st[2]));
            assert!((r.0 - l.0 - info.head_line / 6.0).abs() < 1e-9, "{m:?}");
            assert!((len_of(st[1]) - len_of(st[2])).abs() < 1e-9);
            assert!((len_of(st[1]) - info.seam).abs() < 1e-9);
            assert!((6.0 * len_of(st[0]) - info.hem_round).abs() < 1e-9);
            let c = geom::contour(p, Role::Stitch, geom::PER);
            for &(x, y) in &c {
                assert!(
                    c.iter().any(|q| (q.0 + x).hypot(q.1 - y) < 1e-6),
                    "{m:?} {x} {y}"
                );
            }
            let (x0, y0, x1, y1) = bbox(&c);
            assert!((x1 - x0 - info.hem_width).abs() < 1e-6, "{m:?}");
            assert!(info.hem_width > info.panel_width);
            assert!(y0.abs() < 1e-9 && (y1 - info.length).abs() < 1e-9);
            assert!(!geom::self_intersects(&c), "{m:?}");
            assert_eq!(c, geom::contour(p, Role::AllowanceBase, geom::PER));
            assert!(geom::signed_area(&c) > 3e3);
            let cut = geom::offset(&c, m.seam_allowance);
            let b1 = bbox(&cut);
            assert!(b1.2 - b1.0 > x1 - x0 && b1.3 - b1.1 > y1 - y0, "{m:?}");
            assert!(!geom::self_intersects(&cut), "{m:?}");
            for q in p.paths.iter().filter(|q| q.role != Role::Stitch) {
                for (x, y) in geom::sample(q, 2) {
                    assert!(
                        x > x0 - 1e-6 && x < x1 + 1e-6 && y > y0 - 1e-6 && y < y1 + 1e-6,
                        "{m:?} {x} {y}"
                    );
                }
            }
            // 地の目線は 3 cm 以上（小さいパネルでも矢印が描ける）
            let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
            assert!(len_of(g) >= 30.0, "{m:?}");
            // ラベル（高さ 3 mm × 11 文字 = 幅 3.3 cm ほど）は、つばのまん中の高さで、頭まわりの線での幅より狭い
            let lb = &p.labels[0];
            assert!(lb.at.x.value == 0.0 && lb.at.y.value > y0 && lb.at.y.value < m.brim);
            let chars = lb.text_ja.chars().count() as f64;
            assert!(chars * lb.height < info.panel_width - 15.0, "{m:?}");
        }
    }
}

/// 止める値（BH-01）: 範囲はベビー用（頭まわり 32〜54 cm ほか）。形の確かめ（てっぺんの角・つばの裾）は
/// チューリップハットと同じで、欄の名前はベビーの帽子のもの。
#[test]
fn babyhat_refuses_values_out_of_range() {
    let d = BabyHatMeasurements::default;
    for (m, field) in [
        (BabyHatMeasurements { head: 310.0, ..d() }, "head"),
        (BabyHatMeasurements { head: 560.0, ..d() }, "head"),
        (
            BabyHatMeasurements {
                head: f64::NAN,
                ..d()
            },
            "head",
        ),
        (
            BabyHatMeasurements {
                seam_allowance: 3.0,
                ..d()
            },
            "seam_allowance",
        ),
        (BabyHatMeasurements { ease: 50.0, ..d() }, "bhat_ease"),
        (BabyHatMeasurements { ease: -1.0, ..d() }, "bhat_ease"),
        (BabyHatMeasurements { crown: 70.0, ..d() }, "bhat_crown"),
        (
            BabyHatMeasurements {
                crown: 175.0,
                ..d()
            },
            "bhat_crown",
        ),
        // 範囲の中でも、てっぺんの角の合計が 360° を超える深さは断る
        (
            BabyHatMeasurements {
                crown: 105.0,
                ..d()
            },
            "bhat_crown",
        ),
        (BabyHatMeasurements { brim: 15.0, ..d() }, "bhat_brim"),
        (BabyHatMeasurements { brim: 80.0, ..d() }, "bhat_brim"),
        (BabyHatMeasurements { slope: 40.0, ..d() }, "bhat_slope"),
        (BabyHatMeasurements { slope: 85.0, ..d() }, "bhat_slope"),
        // 範囲の中でも、短いつばを水平に近くする値は、裾の弧が深くなりすぎるので断る
        (
            BabyHatMeasurements {
                brim: 30.0,
                slope: 50.0,
                ..d()
            },
            "bhat_slope",
        ),
    ] {
        let e = babyhat_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{m:?}: {e:?}");
    }
    let e = validate_babyhat(&BabyHatMeasurements { head: 560.0, ..d() }).unwrap_err();
    assert_eq!(
        e.1,
        "頭まわりは 32〜54 cm にしてください（ベビーの帽子。これより大きい頭まわりは、アイテム「帽子（6 枚はぎのチューリップハット）」で作れます）"
    );
    let e = validate_babyhat(&BabyHatMeasurements { slope: 40.0, ..d() }).unwrap_err();
    assert_eq!(
        e.1,
        "つばの傾きは 45〜80° にしてください（0 が水平、大きいほど下向き）"
    );
    let e = validate_babyhat(&BabyHatMeasurements {
        crown: 105.0,
        ..d()
    })
    .unwrap_err();
    assert!(
        e.1.contains("クラウンの深さ 10.5 cm は、かぶり口 48.5 cm に対して浅く")
            && e.1.contains("クラウンの深さを 11.0 cm 以上にしてください"),
        "{}",
        e.1
    );
    let e = validate_babyhat(&BabyHatMeasurements {
        brim: 30.0,
        slope: 50.0,
        ..d()
    })
    .unwrap_err();
    assert!(
        e.1.contains("つばの幅 3.0 cm・傾き 50° は、6 枚のパネルの裾では広げきれません")
            && e.1.contains("つばの傾きを 55° 以上にするか"),
        "{}",
        e.1
    );
    let ok = BabyHatMeasurements {
        brim: 30.0,
        slope: 55.0,
        ..d()
    };
    assert!(babyhat_pieces(&ok).is_ok());
    // ベビーの表のいちばん小さい行（頭まわり 34 cm）は作れる。チューリップハットは、今までどおり 44 cm より小さい頭まわりを断る
    let small = BabyHatMeasurements {
        head: 340.0,
        crown: 90.0,
        brim: 30.0,
        ..d()
    };
    assert!(babyhat_pieces(&small).is_ok());
    assert_eq!(tulip::HEAD_RANGE, (440.0, 660.0));
    assert_eq!(tulip::CROWN_RANGE, (110.0, 230.0));
    assert_eq!(tulip::BRIM_RANGE, (40.0, 100.0));
    let e = tulip::tulip_pieces(&small.as_tulip()).unwrap_err();
    assert_eq!(e.0, "head");
    assert_eq!(e.1, "頭まわりは 44〜66 cm にしてください");
}

/// 注意（BH-09）: きついゆとり・大きすぎるゆとり・浅いクラウン・深いクラウン・目にかかるつば・広すぎるつば。
#[test]
fn babyhat_warns_about_fit_crown_and_brim() {
    let d = BabyHatMeasurements::default;
    assert_eq!(warnings_babyhat(&d()), vec![]);
    let w = warnings_babyhat(&BabyHatMeasurements { ease: 0.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_ease");
    assert!(w[0].1.contains("頭まわりのゆとり 0.0 cm は小さく"));
    let w = warnings_babyhat(&BabyHatMeasurements { ease: 30.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_ease");
    assert!(
        w[0].1
            .contains("頭まわりのゆとり 3.0 cm は大きく、帽子がずれて顔にかかりやすくなります"),
        "{}",
        w[0].1
    );
    for ease in [5.0, 25.0] {
        assert_eq!(
            warnings_babyhat(&BabyHatMeasurements { ease, ..d() }),
            vec![]
        );
    }
    // 浅い: 頭まわり × 0.24 = 11.28 cm より浅い
    let w = warnings_babyhat(&BabyHatMeasurements {
        crown: 110.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_crown");
    assert!(
        w[0].1.contains("クラウンの深さ 11.0 cm は浅く、脱げやすくなります（頭まわり × 0.24 = 11.3 cm 以上が目安）"),
        "{}",
        w[0].1
    );
    // 深い: 頭まわり × 0.3 = 14.1 cm より深い（チューリップハットの号の値 × 0.29 = 13.6 cm は、注意の手前）
    assert_eq!(
        warnings_babyhat(&BabyHatMeasurements {
            crown: tulip::crown_for(470.0),
            ..d()
        }),
        vec![]
    );
    let w = warnings_babyhat(&BabyHatMeasurements {
        crown: 150.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_crown");
    assert!(
        w[0].1.contains("クラウンの深さ 15.0 cm は深く") && w[0].1.contains("14.1 cm 以下が目安"),
        "{}",
        w[0].1
    );
    // つばの下がり: 5.5 cm × sin 60° = 4.8 cm > 頭まわり × 0.095 = 4.5 cm（幅は 頭まわり × 0.125 = 5.9 cm より狭い）
    let w = warnings_babyhat(&BabyHatMeasurements { brim: 55.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_brim");
    assert!(
        w[0].1.contains("つばが、かぶり口から 4.8 cm 下がります")
            && w[0].1.contains("ベビーの目にかかります")
            && w[0].1.contains("4.5 cm 以下が目安"),
        "{}",
        w[0].1
    );
    // 広いつば: 6 cm > 5.9 cm。傾き 45° なら下がりは 4.2 cm で、幅の注意だけ
    let w = warnings_babyhat(&BabyHatMeasurements {
        brim: 60.0,
        slope: 45.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bhat_brim");
    assert!(
        w[0].1.contains("つばの幅 6.0 cm は広く") && w[0].1.contains("5.9 cm 以下が目安"),
        "{}",
        w[0].1
    );
    // 同じ値でも、チューリップハット（大人・子ども）の注意の境はゆるい（変えていない）
    assert_eq!(
        tulip::warnings_tulip(
            &BabyHatMeasurements {
                brim: 60.0,
                slope: 45.0,
                ease: 30.0,
                ..d()
            }
            .as_tulip()
        ),
        vec![]
    );
    for m in [
        BabyHatMeasurements { ease: 0.0, ..d() },
        BabyHatMeasurements { ease: 30.0, ..d() },
        BabyHatMeasurements {
            crown: 110.0,
            ..d()
        },
        BabyHatMeasurements {
            crown: 150.0,
            ..d()
        },
        BabyHatMeasurements { brim: 55.0, ..d() },
        BabyHatMeasurements {
            brim: 60.0,
            slope: 45.0,
            ..d()
        },
    ] {
        assert!(babyhat_pieces(&m).is_ok(), "{m:?}");
    }
}

/// 号の表の値（BH-12）: クラウンの深さ = 頭まわり × 0.27、つばの幅 = 頭まわり × 0.09（5 mm 単位）。
/// 既定の欄は ベビー 80（頭まわり 47 cm）の行と同じ。どの行も、範囲の端と注意の境から離れている。
#[test]
fn size_table_values_come_from_the_head() {
    let d = BabyHatMeasurements::default();
    assert_eq!(d.head, HEADS[3]);
    assert_eq!(crown_for(d.head), d.crown);
    assert_eq!(brim_for(d.head), d.brim);
    let crowns: Vec<f64> = HEADS.iter().map(|&h| crown_for(h)).collect();
    assert_eq!(crowns, [90.0, 110.0, 120.0, 125.0, 130.0, 135.0]);
    let brims: Vec<f64> = HEADS.iter().map(|&h| brim_for(h)).collect();
    assert_eq!(brims, [30.0, 35.0, 40.0, 40.0, 45.0, 45.0]);
    for m in sizes() {
        let h = m.head;
        // つばは、同じ頭まわりのチューリップハットの式（× 0.105）より短い
        assert!(m.brim < 0.105 * h);
        // クラウンは、同じ頭まわりのチューリップハットの式（× 0.29）より 1 cm 浅く、丸みの長さ（かぶり口 ÷ 4）より少しだけ深い
        assert_eq!(m.crown, tulip::crown_for(h) - 10.0);
        let straight = m.crown - head_line(&m) / 4.0;
        assert!(straight > 0.0 && straight < 8.0, "{m:?}");
        assert!(h >= HEAD_RANGE.0 + 20.0 && h <= HEAD_RANGE.1 - 20.0);
        assert!(m.crown >= CROWN_RANGE.0 + 10.0 && m.crown <= CROWN_RANGE.1 - 20.0);
        assert!(m.brim >= BRIM_RANGE.0 + 10.0 && m.brim <= BRIM_RANGE.1 - 20.0);
        assert!(m.crown > CROWN_SHALLOW * h + 5.0 && m.crown < CROWN_DEEP * h - 5.0);
        assert!(brim_drop(&m) < DROP_SOFT * h - 3.0);
        assert!(m.brim < BRIM_WIDE * h - 10.0);
        assert!(m.crown > tulip::crown_min(&m.as_tulip()) + 8.0);
        assert!(m.ease > EASE_TIGHT && m.ease < EASE_LOOSE);
    }
}

/// 裁つ枚数（BH-02）と、範囲の端の値の組み合わせ: 作れるか、欄の名前を付けて断るかのどちらかで、
/// 作れた型紙は交わらず、裾の一周が式の値になる。
#[test]
fn babyhat_cut_counts_and_extreme_values() {
    assert_eq!(PANELS, 6);
    assert_eq!(marker::cut_counts("BabyHatPanel"), (12, false));
    assert_eq!(marker::fusible_counts("BabyHatPanel"), None);
    let (mut made, mut refused) = (0, 0);
    for head in [320.0, 470.0, 540.0] {
        for ease in [0.0, 40.0] {
            for crown in [75.0, 125.0, 170.0] {
                for brim in [20.0, 45.0, 70.0] {
                    for slope in [45.0, 60.0, 80.0] {
                        let m = BabyHatMeasurements {
                            head,
                            seam_allowance: 10.0,
                            ease,
                            crown,
                            brim,
                            slope,
                        };
                        match babyhat_pieces(&m) {
                            Ok((ps, info)) => {
                                made += 1;
                                let c = geom::contour(&ps[0], Role::Stitch, geom::PER / 2);
                                assert!(!geom::self_intersects(&c), "{m:?}");
                                for sa in [5.0, 15.0] {
                                    let cut = geom::offset(&c, sa);
                                    assert!(!geom::self_intersects(&cut), "{m:?} {sa}");
                                }
                                assert!((info.hem_round - info.hem_target).abs() < 0.01);
                                assert!(info.tip_total <= tulip::TIP_MAX + 1e-9);
                                assert!(info.sag <= tulip::SAG_MAX * brim + 1e-9);
                            }
                            Err((field, reason)) => {
                                refused += 1;
                                assert!(
                                    field == "bhat_crown" || field == "bhat_slope",
                                    "{m:?}: {field} {reason}"
                                );
                                assert!(reason.contains("以上に"), "{reason}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(made + refused, 162);
    assert!(made > 60 && refused > 10, "{made} {refused}");
}
