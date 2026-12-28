use super::*;
use crate::geom;
use crate::marker;

fn stitch(p: &Piece) -> Vec<geom::P> {
    geom::contour(p, Role::Stitch, geom::PER)
}

fn bbox(c: &[geom::P]) -> (f64, f64, f64, f64) {
    c.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
}

fn names(ps: &[Piece]) -> Vec<&str> {
    ps.iter().map(|p| p.name.as_str()).collect()
}

fn notches(p: &Piece) -> Vec<Vec<geom::P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .collect()
}

/// 既定（R-01〜R-08）: 前後のスカート・前のベルト・後ろのゴム通しのベルト・胸当て・肩ひも。
#[test]
fn default_pieces_and_lengths() {
    let (m, o) = (default_measurements(), SalopetteOptions::default());
    let (ps, info) = salopette_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontTier1",
            "BackTier1",
            "SalopetteFrontBelt",
            "SalopetteBackBelt",
            "Bib",
            "Strap"
        ]
    );
    // スカートは段なしの長方形: 幅 = (64 + 1) × 2 ÷ 2 = 65 cm、丈 60 cm
    for p in &ps[..2] {
        let b = bbox(&stitch(p));
        assert!((b.2 - b.0 - 650.0).abs() < 1e-9 && (b.3 - b.1 - 600.0).abs() < 1e-9);
    }
    // 前のベルトは (ウエスト + ゆとり) ÷ 2、後ろはスカートの上の辺と同じ。開きはその合計
    let (f, b) = (bbox(&stitch(&ps[2])), bbox(&stitch(&ps[3])));
    // 前は表・裏の 2 枚なので高さはベルト幅、後ろは二つ折りなので 2 倍
    assert_eq!((f.2 - f.0, f.3 - f.1), (325.0, 30.0));
    assert_eq!((b.2 - b.0, b.3 - b.1), (650.0, 60.0));
    assert_eq!(
        (info.front_belt, info.back_belt, info.opening),
        (325.0, 650.0, 975.0)
    );
    assert_eq!(info.elastic_length, 288.0);
    // 開きは婦人 9 号のヒップ 91 cm より大きい（はける）。注意なし
    assert!(info.opening >= 910.0 + 40.0);
    assert!(warnings_salopette(&m, &o).is_empty());
    // 胸当て: 下 27 cm・上 23 cm・高さ 23 cm の台形
    let bib = stitch(&ps[4]);
    let bb = bbox(&bib);
    assert_eq!((bb.2 - bb.0, bb.3 - bb.1), (270.0, 230.0));
    let top: Vec<_> = bib.iter().filter(|q| (q.1 - bb.3).abs() < 1e-9).collect();
    let tx = top
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
    assert!((tx.1 - tx.0 - 230.0).abs() < 1e-9);
    // 肩ひも: 幅は二つ折りで 6 cm。長さ = 前 (38 + 2 − (23 − 1.2 − 0.9)) + 後ろ（交差 √(38² + 19²)）+ 3 + 2 cm
    let s = bbox(&stitch(&ps[5]));
    assert_eq!(s.3 - s.1, 60.0);
    assert_eq!(info.button_diameter, 18.0);
    assert_eq!(info.hole_length, 21.0);
    let want = (380.0 + 20.0 - (230.0 - 12.0 - 9.0) + 380.0f64.hypot(190.0) + 50.0).round();
    assert_eq!(info.strap_length, want);
    assert_eq!(s.2 - s.0, want);
    assert_eq!(want, 666.0);
    for p in &ps {
        assert!(!geom::self_intersects(&stitch(p)), "{}", p.name);
    }
}

/// 裁つ枚数と芯（R-03・R-05・R-06）。
#[test]
fn cut_counts_and_fusible() {
    assert_eq!(marker::cut_counts("Bib"), (2, false));
    assert_eq!(marker::cut_counts("BackBib"), (2, false));
    assert_eq!(marker::cut_counts("Strap"), (2, false));
    assert_eq!(marker::cut_counts("BibPocket"), (1, false));
    assert_eq!(marker::cut_counts("SalopetteFrontBelt"), (2, false));
    assert_eq!(marker::cut_counts("SalopetteBelt"), (2, false));
    assert_eq!(marker::fusible_counts("SalopetteBelt"), Some((1, false)));
    assert_eq!(marker::cut_counts("SalopetteBackBelt"), (1, false));
    assert_eq!(
        marker::fusible_counts("SalopetteFrontBelt"),
        Some((1, false))
    );
    assert_eq!(marker::fusible_counts("SalopetteBackBelt"), None);
    assert_eq!(marker::fusible_counts("Strap"), None);
}

/// ボタン穴は胸当ての上の両角、ボタンは肩ひもの先から 2 cm と 5 cm（R-08）。
#[test]
fn buttons_and_holes() {
    let (m, o) = (default_measurements(), SalopetteOptions::default());
    let (ps, info) = salopette_pieces(&m, &o).unwrap();
    let bib = &ps[4];
    let bb = bbox(&stitch(bib));
    let cx = 0.5 * (bb.0 + bb.2);
    let holes: Vec<_> = notches(bib)
        .into_iter()
        .filter(|n| n.len() == 2 && (n[0].0 - n[1].0).abs() < 1e-9 && n[0].1 > bb.1 + 50.0)
        .collect();
    assert_eq!(holes.len(), 2);
    for (h, s) in holes.iter().zip([-1.0, 1.0]) {
        // 中心から 23/2 − 3/2 − 0.5 = 9.5 cm、上の辺の 1.2 cm 下から 2.1 cm
        assert!((h[0].0 - (cx + s * 95.0)).abs() < 1e-9);
        assert!((h[0].1 - (bb.3 - 12.0)).abs() < 1e-9);
        assert!((h[0].1 - h[1].1 - info.hole_length).abs() < 1e-9);
    }
    assert_eq!(strap_offset(&o), 95.0);
    let strap = &ps[5];
    let sb = bbox(&stitch(strap));
    // 横の線（十字の横棒）の中心がボタンの位置
    let xs: Vec<f64> = notches(strap)
        .into_iter()
        .filter(|n| (n[0].1 - n[1].1).abs() < 1e-9 && (n[1].0 - n[0].0 - 8.0).abs() < 1e-9)
        .map(|n| 0.5 * (n[0].0 + n[1].0))
        .collect();
    assert_eq!(xs.len(), 2);
    assert!((sb.2 - xs[0] - STRAP_TIP).abs() < 1e-9);
    assert!((xs[0] - xs[1] - STRAP_STEP).abs() < 1e-9);
    // 先の余りは 2 cm（垂れ下がる端を作らない）。ボタンは先から直径の半分以上内
    assert!(STRAP_TIP <= 20.0 && STRAP_TIP >= BUTTON_RANGE.1 / 2.0 + 5.0);
    // 印はすべて仕上がり線の中
    for p in &ps {
        let b = bbox(&stitch(p));
        for n in notches(p) {
            for q in n {
                assert!(
                    q.0 >= b.0 - 1e-9
                        && q.0 <= b.2 + 1e-9
                        && q.1 >= b.1 - 1e-9
                        && q.1 <= b.3 + 1e-9,
                    "{} {:?}",
                    p.name,
                    q
                );
            }
        }
    }
}

/// ベルトの印: 前は胸当ての両端と中心、後ろは肩ひもの位置（ゴムで縮む前の長さに直す）（R-03・R-07）。
#[test]
fn belt_marks() {
    let (m, o) = (default_measurements(), SalopetteOptions::default());
    let (ps, _) = salopette_pieces(&m, &o).unwrap();
    let top_marks = |p: &Piece| -> Vec<f64> {
        let b = bbox(&stitch(p));
        notches(p)
            .into_iter()
            .filter(|n| n[0].1 > b.3 - 1.0)
            .map(|n| n[0].0 - b.0)
            .collect()
    };
    assert_eq!(top_marks(&ps[2]), [27.5, 162.5, 297.5]);
    // 後ろ: 中心 32.5 cm ± 9.5 cm × 2 倍
    assert_eq!(top_marks(&ps[3]), [135.0, 325.0, 515.0]);
}

/// まっすぐの肩ひもは交差より短い。後ろ当てを付けると、後ろの分だけ短い（R-07・R-10）。
#[test]
fn strap_length_variants() {
    let o = SalopetteOptions::default();
    let straight = SalopetteOptions {
        strap_cross: 0.0,
        ..o.clone()
    };
    assert_eq!(strap_length(&straight), 191.0 + 380.0 + 50.0);
    assert!(strap_length(&o) > strap_length(&straight));
    let bb = SalopetteOptions {
        back_bib: 1.0,
        strap_cross: 0.0,
        ..o.clone()
    };
    assert_eq!(back_bib_height(&bb), 115.0);
    assert_eq!(strap_length(&bb), strap_length(&straight) - 115.0);
    // 背丈を 1 cm 長くすると、まっすぐの肩ひもは 2 cm 長い
    let longer = SalopetteOptions {
        back_length: 390.0,
        ..straight.clone()
    };
    assert_eq!(strap_length(&longer), strap_length(&straight) + 20.0);
}

/// 後ろ当て（R-10）: ベルトは一周（表・裏の 2 枚、左脇あき、持ち出し 3 cm）、後ろ当ては胸当ての半分の高さ。
#[test]
fn back_bib_uses_side_opening() {
    let m = default_measurements();
    let o = SalopetteOptions {
        back_bib: 1.0,
        bib_pocket: 1.0,
        ..SalopetteOptions::default()
    };
    let (ps, info) = salopette_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontTier1",
            "BackTier1",
            "SalopetteBelt",
            "Bib",
            "BibPocket",
            "BackBib",
            "SideOpeningFacing",
            "SideOpeningUnderlap",
            "Strap"
        ]
    );
    let w = bbox(&stitch(&ps[2]));
    assert_eq!((w.2 - w.0, w.3 - w.1), (650.0 + 30.0, 30.0));
    // 下の辺に W/8 ごとの合印
    let bottoms: Vec<f64> = notches(&ps[2])
        .into_iter()
        .filter(|n| n[0].1 < w.1 + 1.0)
        .map(|n| n[0].0)
        .collect();
    assert_eq!(bottoms.len(), 8);
    assert_eq!((bottoms[1], bottoms[7]), (162.5, 650.0));
    assert_eq!(
        (info.opening, info.elastic_length, info.back_belt),
        (0.0, 0.0, 0.0)
    );
    assert_eq!(info.front_belt, 650.0);
    // 上の辺の印: 前中心 W/4・後ろ中心 3W/4 と、その左右へ胸当ての下の幅の半分
    let tops: Vec<f64> = notches(&ps[2])
        .into_iter()
        .filter(|n| n[0].1 > w.3 - 1.0)
        .map(|n| n[0].0)
        .collect();
    assert_eq!(tops, [27.5, 162.5, 297.5, 352.5, 487.5, 622.5]);
    let b = bbox(&stitch(&ps[5]));
    assert_eq!((b.2 - b.0, b.3 - b.1), (270.0, 115.0));
    // ポケット: 幅 23 × 0.55 → 12.5 cm、深さ 23 × 0.45 → 10.5 cm。胸当ての中で、ボタン穴より下
    assert_eq!(info.pocket, (125.0, 105.0));
    let p = bbox(&stitch(&ps[4]));
    assert_eq!((p.2 - p.0, p.3 - p.1), (125.0, 105.0));
    let top = round5(POCKET_BOTTOM_RATIO * o.bib_height) + info.pocket.1;
    assert!(top < o.bib_height - HOLE_TOP - info.hole_length - 10.0);
    // 後ろ当てがあっても開きの注意は出ない（左脇あき）
    let tight = GatherMeasurements {
        gather: 1.2,
        ..m.clone()
    };
    assert!(warnings_salopette(&tight, &o).is_empty());
    let el = SalopetteOptions::default();
    assert!(
        warnings_salopette(&tight, &el)
            .iter()
            .any(|w| w.0 == "gather" && w.1.contains("はきにくい"))
    );
}

/// 範囲と釣り合いのエラー（R-04〜R-06・R-09）。
#[test]
fn validation() {
    let m = default_measurements();
    let o = SalopetteOptions::default();
    let bad = |o: &SalopetteOptions| validate_salopette(&m, o).unwrap_err();
    let e = bad(&SalopetteOptions {
        bib_height: 290.0,
        ..o.clone()
    });
    assert_eq!(e.0, "bib_height");
    assert!(e.1.contains("28.5 cm"), "{}", e.1);
    let e = bad(&SalopetteOptions {
        bib_width: 270.0,
        ..o.clone()
    });
    assert_eq!(e.0, "bib_width");
    assert!(e.1.contains("26.5 cm 以下"), "{}", e.1);
    assert!(
        validate_salopette(
            &m,
            &SalopetteOptions {
                bib_width: 265.0,
                ..o.clone()
            }
        )
        .is_ok()
    );
    let e = bad(&SalopetteOptions {
        bib_width: 100.0,
        strap_width: 40.0,
        ..o.clone()
    });
    assert_eq!(e.0, "bib_width");
    assert!(e.1.contains("12.0 cm 以上"), "{}", e.1);
    for (o2, f) in [
        (
            SalopetteOptions {
                strap_width: 60.0,
                ..o.clone()
            },
            "strap_width",
        ),
        (
            SalopetteOptions {
                back_length: 600.0,
                ..o.clone()
            },
            "back_length",
        ),
        (
            SalopetteOptions {
                bib_height: f64::NAN,
                ..o.clone()
            },
            "bib_height",
        ),
        (
            SalopetteOptions {
                back_bib: f64::NAN,
                ..o.clone()
            },
            "back_bib",
        ),
        (
            SalopetteOptions {
                bib_pocket: 1.0,
                bib_height: 100.0,
                ..o.clone()
            },
            "bib_pocket",
        ),
    ] {
        assert_eq!(bad(&o2).0, f);
    }
    // スカートの値はギャザースカートの決まりで確かめる。段の値は使わない
    let e = validate_salopette(
        &GatherMeasurements {
            length: 100.0,
            ..m.clone()
        },
        &o,
    )
    .unwrap_err();
    assert_eq!(e.0, "length");
    let tiers = GatherMeasurements {
        tiers: 3.0,
        tier_gather: 9.0,
        ..m.clone()
    };
    let (ps, _) = salopette_pieces(&tiers, &o).unwrap();
    assert_eq!(names(&ps)[..2], ["FrontTier1", "BackTier1"]);
    assert_eq!(ps, salopette_pieces(&m, &o).unwrap().0);
}

/// 号の表の値を作る式（R-05）。
#[test]
fn bib_size_from_body() {
    assert_eq!(bib_width_for(830.0), 230.0);
    assert_eq!(bib_width_for(770.0), 215.0);
    assert_eq!(bib_width_for(520.0), 145.0);
    assert_eq!(bib_height_for(380.0), 230.0);
    assert_eq!(bib_height_for(250.0), 150.0);
    assert_eq!(button_diameter(25.0), 15.0);
    assert_eq!(button_diameter(20.0), 13.0);
    assert_eq!(button_diameter(50.0), 20.0);
}

/// 値を振っても、パーツは重ならず（縫い代 + 折り代の分を空けて）、線は交差しない。
#[test]
fn sweep_no_overlap() {
    let mut n = 0;
    for waist in [480.0, 640.0, 920.0, 1500.0] {
        for gather in [1.2, 2.0, 3.0] {
            for (bl, bw, bh, sw) in [
                (250.0, 145.0, 150.0, 25.0),
                (380.0, 230.0, 230.0, 30.0),
                (520.0, 200.0, 350.0, 50.0),
                (200.0, 110.0, 80.0, 20.0),
            ] {
                for flags in 0..8 {
                    for (seam, hem) in [(10.0, 30.0), (30.0, 150.0)] {
                        let m = GatherMeasurements {
                            waist,
                            gather,
                            seam_allowance: seam,
                            hem_allowance: hem,
                            ..default_measurements()
                        };
                        let o = SalopetteOptions {
                            back_length: bl,
                            bib_width: bw,
                            bib_height: bh,
                            strap_width: sw,
                            strap_cross: (flags & 1) as f64,
                            bib_pocket: ((flags >> 1) & 1) as f64,
                            back_bib: ((flags >> 2) & 1) as f64,
                        };
                        let Ok((ps, info)) = salopette_pieces(&m, &o) else {
                            continue;
                        };
                        n += 1;
                        assert!(info.strap_length > 150.0);
                        let boxes: Vec<_> = ps
                            .iter()
                            .map(|p| {
                                assert!(!geom::self_intersects(&stitch(p)));
                                let b = bbox(&geom::contour(p, Role::AllowanceBase, geom::PER));
                                (b.0 - seam, b.1 - seam, b.2 + seam, b.3 + seam)
                            })
                            .collect();
                        for i in 0..boxes.len() {
                            for j in i + 1..boxes.len() {
                                let (a, b) = (boxes[i], boxes[j]);
                                assert!(
                                    a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1,
                                    "{} / {} overlap: {m:?} {o:?}",
                                    ps[i].name,
                                    ps[j].name
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(n > 500, "{n}");
}

/// 左脇あきの長さ（R-19）: （ウエスト + ゆとり）× 0.28 を 5 mm 単位、12〜18 cm、スカート丈の半分まで。後ろゴムは 0。
#[test]
fn side_opening_length_follows_the_waist() {
    let bb = SalopetteOptions {
        back_bib: 1.0,
        ..SalopetteOptions::default()
    };
    let at = |waist: f64, length: f64| {
        side_opening(
            &GatherMeasurements {
                waist,
                length,
                ..default_measurements()
            },
            &bb,
        )
    };
    // 婦人 5・9・15 号、子ども 100・150
    assert_eq!(
        [
            at(580.0, 600.0),
            at(640.0, 600.0),
            at(730.0, 600.0),
            at(480.0, 300.0),
            at(590.0, 445.0)
        ],
        [165.0, 180.0, 180.0, 135.0, 170.0]
    );
    // とても細い・短い
    assert_eq!(at(400.0, 600.0), 120.0);
    assert_eq!(at(640.0, 200.0), 100.0);
    assert_eq!(
        side_opening(&default_measurements(), &SalopetteOptions::default()),
        0.0
    );
    // 号の表のウエスト（48〜73 cm）では、ベルトを開いた一周（W + あき × 2）が ウエスト × 1.45 + 2 cm（はけるかの目安、R-03）より長い
    for waist in [480.0, 520.0, 590.0, 640.0, 730.0] {
        let w = waist + 10.0;
        assert!(
            w + 2.0 * at(waist, 600.0) >= OPENING_RATIO * waist + OPENING_BASE,
            "{waist}"
        );
    }
}

/// 左脇あきの見返しと持ち出し（R-18）: 幅 3 cm と 二つ折りの 6 cm、長さ = あき + 2 cm。あき止まりの印は
/// 見返し・持ち出しの両方の長い辺と、前スカートの右の端・後ろスカートの左の端。後ろゴムでは作らない。
#[test]
fn side_opening_has_a_facing_and_an_underlap() {
    let m = default_measurements();
    let o = SalopetteOptions {
        back_bib: 1.0,
        ..SalopetteOptions::default()
    };
    let (ps, info) = salopette_pieces(&m, &o).unwrap();
    assert_eq!(info.side_opening, 180.0);
    let by = |n: &str| ps.iter().find(|p| p.name == n).unwrap();
    let (f, u) = (by("SideOpeningFacing"), by("SideOpeningUnderlap"));
    let (fb, ub) = (bbox(&stitch(f)), bbox(&stitch(u)));
    assert_eq!((fb.2 - fb.0, fb.3 - fb.1), (30.0, 200.0));
    assert_eq!((ub.2 - ub.0, ub.3 - ub.1), (60.0, 200.0));
    assert_eq!(f.labels[0].text_ja, "脇あきの見返し");
    assert_eq!(u.labels[0].text_ja, "脇あきの持ち出し");
    assert_eq!(u.labels[0].text_en, "SIDE OPENING UNDERLAP");
    assert_eq!(f.labels[1].text_ja, "前に付ける");
    assert_eq!(u.labels[1].text_ja, "後ろ・二つ折り");
    // あき止まりの印: 下から 2 cm、左右の辺
    for (p, b, extra) in [(f, fb, 0), (u, ub, 2)] {
        let ns = notches(p);
        assert_eq!(ns.len(), 2 + extra, "{}", p.name);
        let ends: Vec<_> = ns
            .iter()
            .filter(|n| (n[0].1 - (b.1 + 20.0)).abs() < 1e-9)
            .collect();
        assert_eq!(ends.len(), 2, "{}", p.name);
        // 地の目は縦
        let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
        let g = geom::control_points(g);
        assert_eq!(g[0].0, g[1].0);
        assert_eq!(marker::cut_counts(&p.name), (1, false));
        assert_eq!(marker::fusible_counts(&p.name), Some((1, false)));
    }
    // 持ち出しの折り山の印は幅のまん中（上下の端）
    let folds: Vec<_> = notches(u)
        .into_iter()
        .filter(|n| (n[0].0 - (ub.0 + 30.0)).abs() < 1e-9)
        .collect();
    assert_eq!(folds.len(), 2);
    // スカートのあき止まり: 前は右の端（x = 幅）、後ろは左の端。上の辺から 18 cm
    let (front, back) = (by("FrontTier1"), by("BackTier1"));
    let (b0, b1) = (bbox(&stitch(front)), bbox(&stitch(back)));
    let side = |p: &Piece, x: f64| {
        notches(p)
            .into_iter()
            .filter(|n| (n[0].0 - x).abs() < 0.2 && (n[0].1 - (m.length - 180.0)).abs() < 1e-9)
            .count()
    };
    assert_eq!((side(front, b0.2), side(front, b0.0)), (1, 0));
    assert_eq!((side(back, b1.0), side(back, b1.2)), (1, 0));
    assert_eq!(front.labels[1].text_ja, "あき止まり");
    assert_eq!(back.labels[1].text_ja, "あき止まり");
    // 後ろゴム（既定）では、見返し・持ち出し・あき止まりの印はない
    let (ps, info) = salopette_pieces(&m, &SalopetteOptions::default()).unwrap();
    assert_eq!(info.side_opening, 0.0);
    assert!(!names(&ps).iter().any(|n| n.starts_with("SideOpening")));
    assert!(ps.iter().take(2).all(|p| p.labels.len() == 1));
}
