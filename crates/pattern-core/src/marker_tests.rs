use super::*;

fn rect(name: &str, w: f64, h: f64, count: u32) -> MarkerPiece {
    MarkerPiece {
        name: name.into(),
        outline: vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        grain: ((0.0, h / 2.0), (w, h / 2.0)),
        count,
        mirror_second: false,
        fold: None,
    }
}

fn assert_valid(l: &Layout, usable: f64) {
    if let Err(e) = check_layout(l, usable) {
        panic!("{e}");
    }
}

#[test]
fn two_rectangles_go_side_by_side_across_the_width() {
    let l = layout(&[rect("A", 300.0, 400.0, 2)], 1000.0, false).unwrap();
    assert_valid(&l, 1000.0);
    assert!((l.length - 300.0).abs() < 1e-9, "{}", l.length);
    assert!((l.efficiency - 2.0 * 300.0 * 400.0 / (1000.0 * 300.0)).abs() < 1e-9);
}

#[test]
fn rectangles_that_do_not_fit_across_go_along_the_length() {
    let l = layout(&[rect("A", 300.0, 600.0, 2)], 1000.0, false).unwrap();
    assert_valid(&l, 1000.0);
    assert!((l.length - 600.0).abs() < 1e-9, "{}", l.length);
}

#[test]
fn a_piece_wider_than_the_fabric_is_an_error() {
    let e = layout(&[rect("Wide", 300.0, 1200.0, 1)], 1000.0, false).unwrap_err();
    assert!(e.contains("Wide") && e.contains("入りません"), "{e}");
}

#[test]
fn trapezoids_interlock_when_turned_180_degrees() {
    // 下が 400、上が 100 の台形（高さ方向 = 幅方向に 900）。2 枚は互い違いにかみ合う
    let t = MarkerPiece {
        name: "T".into(),
        outline: vec![(0.0, 0.0), (400.0, 0.0), (250.0, 900.0), (150.0, 900.0)],
        grain: ((0.0, 0.0), (10.0, 0.0)),
        count: 2,
        mirror_second: false,
        fold: None,
    };
    let free = layout(std::slice::from_ref(&t), 1000.0, false).unwrap();
    let one_way = layout(&[t], 1000.0, true).unwrap();
    assert_valid(&free, 1000.0);
    assert_valid(&one_way, 1000.0);
    assert!(free.placed.iter().any(|p| p.rotated));
    assert!(one_way.placed.iter().all(|p| !p.rotated));
    assert!(
        free.length < one_way.length - 50.0,
        "{} vs {}",
        free.length,
        one_way.length
    );
}

#[test]
fn vertical_grain_turns_the_piece_90_degrees() {
    let mut p = rect("V", 200.0, 600.0, 1);
    p.grain = ((100.0, 0.0), (100.0, 600.0));
    let l = layout(&[p], 1000.0, false).unwrap();
    assert!((l.length - 600.0).abs() < 1e-9, "{}", l.length);
    let horizontal = layout(&[rect("H", 200.0, 600.0, 1)], 1000.0, false).unwrap();
    assert!((horizontal.length - 200.0).abs() < 1e-9);
}

#[test]
fn missing_or_slanted_grain_is_an_error() {
    let mut p = rect("S", 200.0, 600.0, 1);
    p.grain = ((0.0, 0.0), (100.0, 10.0));
    assert!(
        layout(&[p.clone()], 1000.0, false)
            .unwrap_err()
            .contains("S")
    );
    p.grain = ((0.0, 0.0), (0.0, 0.0));
    assert!(
        layout(&[p], 1000.0, false)
            .unwrap_err()
            .contains("地の目線")
    );
}

#[test]
fn the_second_copy_is_mirrored() {
    // L 字形: 反転すると y が逆になる
    let p = MarkerPiece {
        name: "L".into(),
        outline: vec![
            (0.0, 0.0),
            (300.0, 0.0),
            (300.0, 100.0),
            (100.0, 100.0),
            (100.0, 300.0),
            (0.0, 300.0),
        ],
        grain: ((0.0, 0.0), (300.0, 0.0)),
        count: 2,
        mirror_second: true,
        fold: None,
    };
    let l = layout(&[p], 1000.0, true).unwrap();
    assert_valid(&l, 1000.0);
    assert_eq!(l.placed.iter().filter(|p| p.mirrored).count(), 1);
    // 反転した 1 枚は、細い腕（x が 100〜300）が上側にある
    let m = l.placed.iter().find(|p| p.mirrored).unwrap();
    let y0 = m.outline.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
    let x0 = m.outline.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
    let arm: Vec<_> = m.outline.iter().filter(|q| q.0 - x0 > 250.0).collect();
    assert!(arm.iter().all(|q| q.1 - y0 >= 199.0), "{:?}", m.outline);
}

#[test]
fn many_pieces_never_overlap() {
    let mut ps = Vec::new();
    for (i, (w, h)) in [
        (420.0, 330.0),
        (380.0, 250.0),
        (610.0, 140.0),
        (210.0, 470.0),
        (90.0, 700.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = rect(&format!("P{i}"), w, h, 2);
        // 片側を斜めにして形を不揃いにする
        p.outline[2].0 -= w * 0.3;
        p.mirror_second = true;
        ps.push(p);
    }
    for width in [880.0, 1080.0, 1480.0] {
        let l = layout(&ps, width, false).unwrap();
        assert_valid(&l, width);
        let total: f64 = l.placed.iter().map(|p| area(&p.outline)).sum();
        assert!(l.length >= total / width - 1e-6);
        assert!((l.efficiency - total / (width * l.length)).abs() < 1e-9);
    }
}

#[test]
fn meters_round_up_to_10_cm_with_a_small_tolerance() {
    assert_eq!(meters(1372.0), 1.4);
    assert_eq!(meters(1400.0001), 1.4);
    assert_eq!(meters(1400.6), 1.5);
    assert_eq!(meters(1001.0), 1.1);
}

#[test]
fn cut_counts_follow_the_table() {
    assert_eq!(cut_counts("FrontSkirt"), (2, true));
    assert_eq!(cut_counts("Sleeve"), (2, true));
    assert_eq!(cut_counts("Collar"), (2, false));
    assert_eq!(cut_counts("Waistband"), (1, false));
}

#[test]
fn marker_pdf_is_one_landscape_page() {
    let l = layout(&[rect("A", 300.0, 400.0, 2)], 1080.0, false).unwrap();
    let pdf = marker_pdf(&l, 1100.0);
    let text = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(text.contains("/Count 1") && text.contains("841.89 595.28"));
    assert!(text.contains("length 300 mm = 0.3 m"), "{text}");
}

#[test]
fn marker_pdf_heading() {
    let l = layout(&[rect("A", 300.0, 400.0, 2)], 1080.0, false).unwrap();
    let shell = String::from_utf8_lossy(&marker_pdf(&l, 1100.0)).into_owned();
    assert!(shell.contains("(Marker: fabric width"), "{shell}");
    let lin = String::from_utf8_lossy(&marker_pdf_titled(&l, 1100.0, "Lining marker")).into_owned();
    assert!(lin.contains("(Lining marker: fabric width"), "{lin}");
}

#[test]
fn fusible_counts_table() {
    assert_eq!(fusible_counts("Waistband"), Some((1, false)));
    assert_eq!(
        fusible_counts("FrontFacing"),
        Some(cut_counts("FrontFacing"))
    );
    assert_eq!(fusible_counts("Collar"), Some((1, false)));
    assert_eq!(fusible_counts("Cuff"), Some((2, false)));
    assert_eq!(fusible_counts("PocketFlap"), Some((2, false)));
    for n in [
        "FrontSkirt",
        "Tie",
        "BeltLoop",
        "Pocket",
        "FrontYoke",
        "SidePocketFacing",
        "FrontLining",
    ] {
        assert_eq!(fusible_counts(n), None, "{n}");
    }
}

#[test]
fn matched_layout_puts_anchors_on_the_repeat() {
    let pieces = [rect("A", 210.0, 330.0, 3), rect("B", 120.0, 170.0, 2)];
    let anchors = [(37.0, 23.0), (11.0, 90.0)];
    for repeat in [(63.5, 41.0), (25.4, 0.0), (0.0, 77.0)] {
        let l = layout_matched(&pieces, &anchors, 1000.0, true, repeat).unwrap();
        assert_valid(&l, 1000.0);
        assert_eq!(l.placed.len(), 5);
        for p in &l.placed {
            let a = if p.name == "A" {
                anchors[0]
            } else {
                anchors[1]
            };
            let (x, y) = (p.outline[0].0 + a.0, p.outline[0].1 + a.1);
            let on = |v: f64, r: f64| r == 0.0 || ((v / r).round() * r - v).abs() < 1e-6;
            assert!(
                on(x, repeat.0) && on(y, repeat.1),
                "{repeat:?} {} {x} {y}",
                p.name
            );
        }
        // 柄合わせなしより短くはならない
        let plain = layout(&pieces, 1000.0, true).unwrap();
        assert!(l.length >= plain.length - 1e-9);
    }
    // 繰り返し 0 は今までと同じ
    assert_eq!(
        layout_matched(&pieces, &anchors, 1000.0, false, (0.0, 0.0)).unwrap(),
        layout(&pieces, 1000.0, false).unwrap()
    );
    // 幅方向の繰り返しが大きすぎて置けない
    let e = layout_matched(&pieces, &anchors, 400.0, true, (0.0, 390.0)).unwrap_err();
    assert!(e.contains("柄の繰り返し"), "{e}");
}

#[test]
fn matched_anchor_is_reported_and_may_lie_outside_the_piece() {
    let pieces = [rect("A", 210.0, 330.0, 2)];
    // 基準点がパーツの下（外）: 幅方向のずらしは 0 以上で、基準点の位置が繰り返しの倍数
    let anchors = [(-40.0, -150.0)];
    let l = layout_matched(&pieces, &anchors, 1000.0, true, (60.0, 100.0)).unwrap();
    assert_valid(&l, 1000.0);
    for p in &l.placed {
        let (x, y) = p.anchor.unwrap();
        let on = |v: f64, r: f64| ((v / r).round() * r - v).abs() < 1e-6;
        assert!(on(x, 60.0) && on(y, 100.0), "{x} {y}");
    }
    // いちばん下の行（ずらし 0 〜 基準点の外れ分）も候補になるので、1 枚目は使える幅の端から 50 mm 以内
    let low = l
        .placed
        .iter()
        .map(|p| p.outline.iter().map(|q| q.1).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(low < 100.0, "{low}");
    // 柄合わせなしでは基準点なし
    assert!(
        layout(&pieces, 1000.0, true)
            .unwrap()
            .placed
            .iter()
            .all(|p| p.anchor.is_none())
    );
}

#[test]
fn marker_pdf_draws_the_repeat_grid() {
    let l = layout(&[rect("A", 200.0, 300.0, 1)], 1080.0, true).unwrap();
    let plain = String::from_utf8_lossy(&marker_pdf(&l, 1100.0)).into_owned();
    assert!(!plain.contains("0.75 G") && !plain.contains("Pattern repeat"));
    let g = String::from_utf8_lossy(&marker_pdf_repeat(&l, 1100.0, "Marker", (100.0, 80.0)))
        .into_owned();
    assert!(g.contains("0.75 G") && g.contains("Pattern repeat 100 x 80 mm"));
    // 横線の 1 本目は耳の線（SELVEDGE）の高さ
    let scale = [5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0]
        .into_iter()
        .find(|s| l.length / s <= 277.0 && 1100.0 / s <= 160.0)
        .unwrap();
    let y = (15.0 + SELVEDGE / scale) * 72.0 / 25.4;
    assert!(
        g.contains(&format!("0.00 {y:.2} m"))
            || g.contains(&format!("{:.2} {y:.2} m", 10.0 * 72.0 / 25.4)),
        "{y}"
    );
}

#[test]
fn unfold_mirrors_a_half_on_the_fold() {
    // 左の辺 x = 10 が輪の半身（右へ 50、高さ 100、余分な点つき）
    let half = vec![
        (10.0, 0.0),
        (60.0, 0.0),
        (60.0, 100.0),
        (10.0, 100.0),
        (10.0, 50.0),
    ];
    let full = unfold(&half, 10.0).unwrap();
    let xs: Vec<f64> = full.iter().map(|p| p.0).collect();
    assert!((xs.iter().cloned().fold(f64::MIN, f64::max) - 60.0).abs() < 1e-9);
    assert!((xs.iter().cloned().fold(f64::MAX, f64::min) + 40.0).abs() < 1e-9);
    assert!((area(&full).abs() - 2.0 * area(&half).abs()).abs() < 1e-6);
    // 輪の辺が斜め・外に出ているとエラー
    assert!(
        unfold(
            &[(10.0, 0.0), (60.0, 0.0), (60.0, 100.0), (5.0, 100.0)],
            10.0
        )
        .is_err()
    );
    assert_eq!(fold_counts("BackBodice"), (1, false));
    assert_eq!(fold_counts("ShirtYoke"), (2, false));
}

/// 輪のパーツ: 縦の地の目、輪の線は x = `fx`（`left` なら輪が左端、でなければ右端）。台形で向きがわかる。
fn fold_piece(name: &str, count: u32, left: bool) -> MarkerPiece {
    // 輪の線（長さ 500）からの幅: 上 150、下 250
    let (fx, s) = if left { (0.0, 1.0) } else { (300.0, -1.0) };
    MarkerPiece {
        name: name.into(),
        outline: vec![
            (fx, 0.0),
            (fx + s * 250.0, 0.0),
            (fx + s * 150.0, 500.0),
            (fx, 500.0),
        ],
        grain: ((fx + s * 50.0, 50.0), (fx + s * 50.0, 450.0)),
        count,
        mirror_second: true,
        fold: Some(fx),
    }
}

#[test]
fn fold_pieces_sit_on_the_fold_unrotated() {
    for left in [true, false] {
        for one_way in [false, true] {
            for repeat in [(0.0, 0.0), (80.0, 60.0)] {
                let pieces = [fold_piece("Yoke", 2, left), rect("A", 300.0, 200.0, 3)];
                let anchors = [(0.0, 0.0), (0.0, 0.0)];
                let l = layout_matched(&pieces, &anchors, 600.0, one_way, repeat).unwrap();
                assert_valid(&l, 600.0);
                let folds: Vec<&Placed> = l.placed.iter().filter(|p| p.fold).collect();
                // 2 枚とも（輪のパーツの枚数はそのまま）折り山 y = 0 に輪の線の全長が付き、回していない
                assert_eq!(folds.len(), 2, "{left} {one_way} {repeat:?}");
                for p in folds {
                    assert!(!p.rotated);
                    let on: Vec<&P> = p.outline.iter().filter(|q| q.1.abs() < 1e-6).collect();
                    assert_eq!(on.len(), 2, "{left} {:?}", p.outline);
                    assert!((on[0].0 - on[1].0).abs() > 499.0, "{:?}", p.outline);
                    // 輪の線から離れた辺（幅 150〜250）が上
                    let top = p.outline.iter().map(|q| q.1).fold(0.0, f64::max);
                    assert!((top - 250.0).abs() < 1e-6, "{top}");
                }
                assert_eq!(l.placed.iter().filter(|p| !p.fold).count(), 3);
            }
        }
    }
}

#[test]
fn fold_piece_with_grain_across_the_fold_is_an_error() {
    let mut p = fold_piece("Bad", 1, true);
    p.grain = ((10.0, 100.0), (200.0, 100.0));
    let e = layout(&[p], 600.0, false).unwrap_err();
    assert!(e.contains("Bad"), "{e}");
}

#[test]
fn folded_pdf_mentions_the_fold() {
    let l = layout(&[fold_piece("Yoke", 1, true)], 600.0, false).unwrap();
    let pdf = String::from_utf8_lossy(&marker_pdf_folded(&l, 1220.0, "Marker", (0.0, 0.0), true))
        .to_string();
    assert!(
        pdf.contains("FOLD") && pdf.contains("usable 600 mm when folded"),
        "{}",
        pdf.len()
    );
}

#[test]
fn bias_pieces_are_turned_45_degrees() {
    // バイアスのパーツ（J-39）: 地の目線が 45° の正方形（辺 100）は、対角線が生地の縦横になるように回して並べる。
    // 2 枚目は裏返し（左右の対）。45° でも縦横でもない地の目線はエラー
    let sq = |grain: (P, P)| MarkerPiece {
        name: "Bias".into(),
        outline: vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)],
        grain,
        count: 2,
        mirror_second: true,
        fold: None,
    };
    let l = layout(&[sq(((20.0, 20.0), (60.0, 60.0)))], 1000.0, false).unwrap();
    assert_valid(&l, 1000.0);
    assert_eq!(l.placed.len(), 2);
    assert!(l.placed[1].mirrored && !l.placed[0].mirrored);
    let diag = 100.0 * std::f64::consts::SQRT_2;
    for p in &l.placed {
        let (w, h) = extent(&p.outline);
        assert!(
            (w - diag).abs() < 1e-6 && (h - diag).abs() < 1e-6,
            "{w} {h}"
        );
        assert!((area(&p.outline).abs() - 10000.0).abs() < 1e-6);
    }
    let e = layout(&[sq(((20.0, 20.0), (60.0, 40.0)))], 1000.0, false).unwrap_err();
    assert!(e.contains("Bias") && e.contains("バイアス"), "{e}");
    // 縦・横の地の目線は今までどおり（回さないか 90°）
    let l = layout(&[sq(((20.0, 20.0), (20.0, 60.0)))], 1000.0, false).unwrap();
    assert!((extent(&l.placed[0].outline).0 - 100.0).abs() < 1e-9);
}

// ---- 二つ折りで幅の広いスカートを輪で裁つ（仮の決め R-17） ----

#[test]
fn fold_half_cuts_a_symmetric_outline_at_its_centre() {
    // 縫い代込み 760 × 640 の長方形（婦人 15 号のサロペットスカートの前スカート）、地の目は縦
    let o = [
        (-10.0, -30.0),
        (750.0, -30.0),
        (750.0, 610.0),
        (-10.0, 610.0),
    ];
    let (half, cx) = fold_half(&o, ((270.0, 120.0), (270.0, 480.0))).unwrap();
    assert!((cx - 370.0).abs() < 1e-9);
    assert!((area(&half) - area(&o) / 2.0).abs() < 1e-6);
    assert!(half.iter().all(|q| q.0 >= cx - 1e-9));
    assert_eq!(half.iter().filter(|q| (q.0 - cx).abs() < 1e-9).count(), 2);
    // 半身は 74 cm の半分の幅に入り、折り山に付く
    let l = layout(
        &[MarkerPiece {
            name: "FrontTier1".into(),
            outline: half,
            grain: ((270.0, 120.0), (270.0, 480.0)),
            count: 1,
            mirror_second: false,
            fold: Some(cx),
        }],
        740.0,
        false,
    )
    .unwrap();
    assert_valid(&l, 740.0);
    assert!(l.placed[0].fold);
    assert!((l.length - 640.0).abs() < 1e-9);
    let ys: Vec<f64> = l.placed[0].outline.iter().map(|q| q.1).collect();
    assert!(ys.iter().any(|y| y.abs() < 1e-9));
    assert!(ys.iter().all(|&y| y <= 380.0 + 1e-9));
}

#[test]
fn fold_half_refuses_sideways_grain_and_lopsided_outlines() {
    let o = [(0.0, 0.0), (800.0, 0.0), (800.0, 600.0), (0.0, 600.0)];
    // 地の目が横（輪の線と平行でない）
    assert!(fold_half(&o, ((100.0, 300.0), (700.0, 300.0))).is_none());
    // 左右対称でない（片方の角を編集した）
    let lop = [(0.0, 0.0), (800.0, 0.0), (800.0, 600.0), (20.0, 600.0)];
    assert!(fold_half(&lop, ((300.0, 100.0), (300.0, 500.0))).is_none());
    // 台形（左右対称）は切れる
    let trap = [(0.0, 0.0), (800.0, 0.0), (700.0, 600.0), (100.0, 600.0)];
    let (half, cx) = fold_half(&trap, ((300.0, 100.0), (300.0, 500.0))).unwrap();
    assert!((cx - 400.0).abs() < 1e-9);
    assert!((area(&half) - area(&trap) / 2.0).abs() < 1e-6);
}

/// 入る幅の長方形のスカートも、輪にすると半分の幅が空いて、ほかのパーツが横に並ぶ（仮の決め M-08 のもと）。
#[test]
fn a_panel_that_fits_is_shorter_on_the_fold_when_others_fit_beside_it() {
    // 幅 700 × 丈 600 のスカート 2 枚と、幅 300 × 丈 500 のパーツ 2 つ。使える幅 740（150 cm 幅の二つ折り）
    let grain = ((350.0, 100.0), (350.0, 500.0));
    let panel = |name: &str, half: bool| {
        let o = vec![(0.0, 0.0), (700.0, 0.0), (700.0, 600.0), (0.0, 600.0)];
        let (outline, fold) = if half {
            let (h, cx) = fold_half(&o, grain).unwrap();
            (h, Some(cx))
        } else {
            (o, None)
        };
        MarkerPiece {
            name: name.into(),
            outline,
            grain,
            count: 1,
            mirror_second: false,
            fold,
        }
    };
    let other = MarkerPiece {
        name: "Bib".into(),
        outline: vec![(0.0, 0.0), (300.0, 0.0), (300.0, 500.0), (0.0, 500.0)],
        grain: ((150.0, 100.0), (150.0, 400.0)),
        count: 2,
        mirror_second: false,
        fold: None,
    };
    let lay = |half: bool| {
        let l = layout(
            &[
                panel("FrontTier1", half),
                panel("BackTier1", half),
                other.clone(),
            ],
            740.0,
            false,
        )
        .unwrap();
        assert_valid(&l, 740.0);
        l
    };
    let (two, fold) = (lay(false), lay(true));
    // 2 層: スカートの横は 40 mm しか空かないので、スカート 2 枚のあとに 300 のパーツ 2 つが横に並ぶ。
    // 輪: 半分の幅 350 の横に 300 のパーツが並ぶ
    assert!((two.length - 1700.0).abs() < 1e-9, "{}", two.length);
    assert!((fold.length - 1200.0).abs() < 1e-9, "{}", fold.length);
    assert_eq!(fold.placed.iter().filter(|q| q.fold).count(), 2);
    assert!(meters(fold.length) < meters(two.length));
}

/// 輪にしてよいのは 1 枚だけ裁つパーツ（仮の決め M-08）。2 枚・4 枚のパーツは 2 層で対になるので、輪にしない。
#[test]
fn only_single_cut_pieces_may_go_on_the_fold() {
    for n in [
        "FrontTier1",
        "BackTier12",
        "FrontTee",
        "BackTee",
        "HemRibBack",
        "JoggerWaistFront",
        "KangarooPocket",
        "Waistband",
    ] {
        assert!(folds_when_wide(n), "{n}");
    }
    for n in [
        "FrontSkirt",
        "HemRib",
        "Bib",
        "Sleeve",
        "PocketBag",
        "Collar",
    ] {
        assert!(!folds_when_wide(n), "{n}");
    }
}

#[test]
fn side_opening_pieces_are_single_and_fused() {
    for n in ["SideOpeningFacing", "SideOpeningUnderlap"] {
        assert_eq!(cut_counts(n), (1, false));
        assert_eq!(fusible_counts(n), Some((1, false)));
    }
}
