use super::*;
use crate::marker;

fn build(m: &SkirtMeasurements, o: &WrapOptions) -> (Vec<Piece>, WrapInfo) {
    wrap_pieces(m, o).unwrap()
}

fn buttons() -> WrapOptions {
    WrapOptions::default()
}

fn tied() -> WrapOptions {
    WrapOptions {
        tie: 1.0,
        ..WrapOptions::default()
    }
}

/// 子どもの表の値（100・150）と婦人 5・15 号。
fn rows() -> Vec<(SkirtMeasurements, WrapOptions)> {
    let row = |waist: f64, hip: f64, hip_depth: f64, length: f64, flare: f64, tie: f64| {
        (
            SkirtMeasurements {
                waist,
                hip,
                hip_depth,
                length,
                ..SkirtMeasurements::default()
            },
            WrapOptions {
                flare,
                tie,
                ..WrapOptions::default()
            },
        )
    };
    vec![
        row(640.0, 910.0, 180.0, 600.0, 40.0, 1.0),
        row(580.0, 840.0, 180.0, 600.0, 40.0, 1.0),
        row(730.0, 1030.0, 180.0, 700.0, 40.0, 1.0),
        row(480.0, 560.0, 120.0, 350.0, 30.0, 0.0),
        row(590.0, 820.0, 170.0, 455.0, 30.0, 0.0),
        row(640.0, 910.0, 180.0, 900.0, 0.0, 0.0),
    ]
}

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn darts(p: &Piece) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Dart)
        .map(geom::control_points)
        .collect()
}

fn bbox(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    geom::contour(p, role, geom::PER)
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
        })
}

/// ウエストの線（出来上がり線の `idx` 本目）の長さ − ダーツの口。wrap.rs の計算とは別に、パーツから測る。
fn waist_seam(p: &Piece, idx: usize) -> f64 {
    let w = geom::sample(stitch(p)[idx], 200);
    geom::length(&w)
        - darts(p)
            .iter()
            .map(|d| (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1))
            .sum::<f64>()
}

fn band_notches(p: &Piece) -> Vec<f64> {
    let (x0, y0, _, _) = bbox(p, Role::Stitch);
    let mut xs: Vec<f64> = p
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .filter(|c| c.len() == 2 && (c[0].1 - (y0 + 0.1)).abs() < 1e-6)
        .map(|c| c[0].0 - x0)
        .collect();
    xs.sort_by(f64::total_cmp);
    xs
}

#[test]
fn default_pieces_and_counts() {
    let (ps, info) = build(&SkirtMeasurements::default(), &tied());
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "WrapFront",
            "WrapBack",
            "Waistband",
            "WrapTieLong",
            "WrapTieShort"
        ]
    );
    assert_eq!(marker::cut_counts("WrapFront"), (2, true));
    for n in ["WrapBack", "Waistband", "WrapTieLong", "WrapTieShort"] {
        assert_eq!(marker::cut_counts(n), (1, false), "{n}");
    }
    assert_eq!(marker::fusible_counts("Waistband"), Some((1, false)));
    assert_eq!(marker::fusible_counts("WrapFront"), None);
    assert!(marker::folds_when_wide("WrapBack"));
    assert!(info.ties && info.button_diameter == 0.0);
    // 既定はボタンどめ（ひもは大人だけの選択）
    assert_eq!(WrapOptions::default().tie, 0.0);
    // 9 号: 前のウエストの幅 21.25 cm の半分
    assert!((info.reach - 106.25).abs() < 1e-9, "{}", info.reach);
    for p in &ps {
        for role in [Role::Stitch, Role::AllowanceBase] {
            let c = geom::contour(p, role, geom::PER);
            assert!(!geom::self_intersects(&c), "{} {role:?}", p.name);
            assert!(geom::signed_area(&c).abs() > 1000.0, "{}", p.name);
        }
        assert_eq!(
            p.paths.iter().filter(|q| q.role == Role::Grain).count(),
            1,
            "{}",
            p.name
        );
    }
}

#[test]
fn waistband_matches_the_waist_seams() {
    for (m, o) in rows() {
        let (ps, info) = build(&m, &o);
        // 前スカート（ウエストは 4 本目の線）× 2 + 後ろスカート（4 本目）
        let (f, b) = (waist_seam(&ps[0], 3), waist_seam(&ps[1], 3));
        let (x0, _, x1, _) = bbox(&ps[2], Role::Stitch);
        let belt = x1 - x0;
        assert!(
            (belt - (2.0 * f + b)).abs() < 0.05,
            "belt {belt} seams {} (waist {})",
            2.0 * f + b,
            m.waist
        );
        assert!((info.band_length - belt).abs() < 1e-9);
        assert!((info.front_seam + info.ext_seam - f).abs() < 0.05);
        assert!((info.back_seam - b).abs() < 0.05);
        // 着たときのウエスト = ウエスト + ゆとり（曲線の分だけ長い。1 cm 以内）
        let target = m.waist + m.waist_ease;
        assert!(
            info.closed_waist >= target - 0.5 && info.closed_waist < target + 10.0,
            "closed {} target {target}",
            info.closed_waist
        );
        // 合印: 下前の前中心・右脇・後ろ中心・左脇・上前の前中心
        let (e, ff, bb) = (info.ext_seam, info.front_seam, info.back_seam / 2.0);
        let want = [
            e,
            e + ff,
            e + ff + bb,
            e + ff + 2.0 * bb,
            e + 2.0 * ff + 2.0 * bb,
        ];
        let got = band_notches(&ps[2]);
        assert_eq!(got.len(), 5);
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-6, "{g} {w}");
        }
        // 左右対称: 前中心から端まで、脇から後ろ中心までが左右で同じ
        assert!((got[0] - (belt - got[4])).abs() < 1e-6);
        assert!(((got[2] - got[1]) - (got[3] - got[2])).abs() < 1e-6);
    }
}

#[test]
fn front_extends_past_center_with_mirrored_dart() {
    let m = SkirtMeasurements::default();
    let (ps, info) = build(&m, &tied());
    let front = &ps[0];
    let st = stitch(front);
    assert_eq!(st.len(), 5);
    // 前端は前中心と平行（x = −reach の縦線）
    let edge = geom::control_points(st[4]);
    assert_eq!(edge.len(), 2);
    assert!((edge[0].0 + info.reach).abs() < 1e-9 && (edge[1].0 + info.reach).abs() < 1e-9);
    assert!(edge[0].1 > m.length - 1.0 && edge[1].1.abs() < 3.0);
    // 折り代: 縫い代の元線の前端は EDGE_ALLOWANCE − 縫い代 だけ外（縫い代を足すと 2.5 cm）
    let (bx0, by0, _, _) = bbox(front, Role::AllowanceBase);
    assert!((bx0 + info.reach + EDGE_ALLOWANCE - m.seam_allowance).abs() < 1e-9);
    // 裾（縫い代の元線）は 折り代 − 縫い代 だけ下（前端の側の曲線のふくらみは 0.05 mm 以内）
    assert!(
        (by0 + m.hem_allowance - m.seam_allowance).abs() < 0.05,
        "{by0}"
    );
    // ダーツ 3 本: 脇の側・中心の側と、前中心で写した中心の側
    let d = darts(front);
    assert_eq!(d.len(), 3);
    assert!((d[2][1].0 + d[1][1].0).abs() < 1e-9 && (d[2][1].1 - d[1][1].1).abs() < 1e-9);
    let mouth = (d[2][0].0 - d[2][2].0).abs();
    // 写したダーツの口は、三つ折り（1.5 cm）より内側
    let inner = d[2][0].0.min(d[2][2].0);
    assert!(inner - (-info.reach) >= EDGE_FOLD + DART_CLEAR - 1e-9);
    assert!(mouth > 5.0);
    // ダーツの口の中心はウエストの線の上
    let ws = geom::sample(st[3], 200);
    for dd in &d {
        let c = ((dd[0].0 + dd[2].0) / 2.0, (dd[0].1 + dd[2].1) / 2.0);
        assert!(geom::nearest_on(&ws, c).0 < 0.5, "{c:?}");
    }
    // 前中心の合印（ウエストと裾）と、腰の合印
    let n: Vec<Vec<P>> = front
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .collect();
    assert_eq!(n.len(), 3);
    assert_eq!(n.iter().filter(|c| c[0].0 == 0.0).count(), 2);
    // 伸ばした分は、前の半身を前中心で写した形: 前端のウエストの高さ = 写した側の同じ x の高さ
    let right = at_x(&ws, info.reach).unwrap();
    assert!((right.1 - edge[0].1).abs() < 0.6, "{right:?} {edge:?}");
}

#[test]
fn back_is_one_symmetric_piece() {
    for (m, o) in rows() {
        let (ps, info) = build(&m, &o);
        let back = &ps[1];
        let cut = geom::offset(
            &geom::contour(back, Role::AllowanceBase, geom::PER),
            m.seam_allowance,
        );
        let g = back
            .paths
            .iter()
            .find(|q| q.role == Role::Grain)
            .map(geom::control_points)
            .unwrap();
        let (half, cx) = marker::fold_half(&cut, (g[0], g[1])).expect("左右対称で地の目が縦");
        assert!((cx - g[0].0).abs() < 1e-6 && half.len() > 3);
        assert_eq!(darts(back).len(), 4);
        // 脇の縫い目は前と同じ長さ
        let side = |p: &Piece| {
            let st = stitch(p);
            geom::length(&geom::sample(st[1], 1)) + geom::length(&geom::sample(st[2], 200))
        };
        assert!((side(&ps[0]) - side(back)).abs() < 0.01);
        assert!((side(back) - info.side_seam).abs() < 0.5);
        // 前スカートと重ならない
        assert!(
            bbox(&ps[0], Role::AllowanceBase).2 + 2.0 * m.seam_allowance
                < bbox(back, Role::AllowanceBase).0 + 1e-6
        );
    }
}

#[test]
fn ties_or_buttons() {
    let m = SkirtMeasurements::default();
    let (ps, info) = build(&m, &tied());
    // ひも: 長いひもは 下前の端 → 左脇 → 後ろ → 右脇 → 上前の端 + 結ぶ分、短いひもは結ぶ分
    let around = 2.0 * (info.front_seam - info.ext_seam) + info.back_seam;
    assert!(info.tie_long >= around + TIE_BOW && info.tie_long < around + TIE_BOW + 10.0);
    assert_eq!(info.tie_short, TIE_BOW);
    assert_eq!(info.tie_long % 10.0, 0.0);
    let (x0, y0, x1, y1) = bbox(&ps[3], Role::Stitch);
    assert!((x1 - x0 - info.tie_long).abs() < 1e-9 && (y1 - y0 - 2.0 * TIE_WIDTH).abs() < 1e-9);
    // ひも通し口: 左脇の合印の x に、表と裏の 2 本（長さ = ひもの幅 + 0.4 cm）
    let bx0 = bbox(&ps[2], Role::Stitch).0;
    let left_side = band_notches(&ps[2])[3];
    let slits: Vec<Vec<P>> = ps[2]
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .filter(|c| (c[0].1 - c[1].1).abs() > 10.0)
        .collect();
    assert_eq!(slits.len(), 2);
    for s in &slits {
        assert!((s[0].0 - bx0 - left_side).abs() < 1e-6);
        assert!(((s[0].1 - s[1].1).abs() - (TIE_WIDTH + SLIT_EXTRA)).abs() < 1e-9);
    }
    assert!(ps[2].labels.iter().any(|l| l.text_en == "TIE SLIT"));

    // ボタンどめ: ひもなし、ベルトにボタン穴 2 つとボタン 2 つ
    let (ps, info) = build(&m, &buttons());
    assert_eq!(ps.len(), 3);
    assert!(!info.ties && info.tie_long == 0.0);
    assert_eq!(info.button_diameter, 18.0);
    assert_eq!(info.hole_length, 21.0);
    let lb = |en: &str| ps[2].labels.iter().filter(|l| l.text_en == en).count();
    assert_eq!((lb("BUTTONHOLE"), lb("BUTTON"), lb("TIE SLIT")), (2, 2, 0));
    let (bx0, by0, bx1, _) = bbox(&ps[2], Role::Stitch);
    let holes: Vec<Vec<P>> = ps[2]
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .filter(|c| ((c[0].0 - c[1].0).abs() - 21.0).abs() < 1e-9)
        .collect();
    assert_eq!(holes.len(), 2);
    for h in &holes {
        // 表になる側（上の半分）で、端から 0.5 cm 以上内
        assert!(h[0].1 > by0 + m.belt_width);
        assert!(h[0].0.min(h[1].0) > bx0 + 5.0 && h[0].0.max(h[1].0) < bx1 - 5.0);
    }
    // 外のボタンは、上前の端のボタン穴が来る所: 下前の前中心から重なりの分だけ右脇の側
    let cross: Vec<P> = ps[2]
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .filter(|c| (c[0].0 - c[1].0).abs() == 6.0)
        .map(|c| ((c[0].0 + c[1].0) / 2.0 - bx0, c[0].1 - by0))
        .collect();
    assert_eq!(cross.len(), 2);
    let l = info.band_length;
    assert!((cross[0].0 - (2.0 * info.ext_seam - BUTTON_INSET)).abs() < 1e-6);
    assert!((cross[1].0 - (l - 2.0 * info.ext_seam + BUTTON_INSET)).abs() < 1e-6);
    // 外のボタンは表（上の半分）、内のボタンは裏（下の半分）
    assert!(cross[0].1 > m.belt_width && cross[1].1 < m.belt_width);
    // ボタンを掛けると前中心が合う: 上前の端の穴（端から BUTTON_INSET）と外のボタンの間 = ベルト − 重なり 2 つ分
    assert!(((l - BUTTON_INSET) - cross[0].0 - (l - 2.0 * info.ext_seam)).abs() < 1e-6);
}

#[test]
fn children_never_get_ties() {
    // 子どもの 150（ヒップ 82・腰丈 17）と 100
    for (hip, hd, waist, len) in [(820.0, 170.0, 590.0, 455.0), (560.0, 120.0, 480.0, 350.0)] {
        let m = SkirtMeasurements {
            waist,
            hip,
            hip_depth: hd,
            length: len,
            ..SkirtMeasurements::default()
        };
        assert!(child_sized(&m));
        let o = WrapOptions {
            flare: 30.0,
            ..tied()
        };
        let (ps, info) = build(&m, &o);
        assert!(!info.ties && ps.iter().all(|p| !p.name.starts_with("WrapTie")));
        assert!(info.button_diameter >= BUTTON_RANGE.0);
        assert!(warnings_wrap(&m, &o).iter().any(|w| w.0 == "wrap_tie"));
        assert!(
            warnings_wrap(&m, &WrapOptions { tie: 0.0, ..o })
                .iter()
                .all(|w| w.0 != "wrap_tie")
        );
    }
    // 婦人 5 号（84・18）と、腰丈だけ短い大人は、ひもを付けられる
    for (hip, hd) in [(840.0, 180.0), (860.0, 160.0), (800.0, 180.0)] {
        let m = SkirtMeasurements {
            waist: 580.0,
            hip,
            hip_depth: hd,
            ..SkirtMeasurements::default()
        };
        assert!(!child_sized(&m), "{hip} {hd}");
        assert!(build(&m, &tied()).1.ties);
    }
    assert!(child_sized(&SkirtMeasurements {
        hip: 770.0,
        ..SkirtMeasurements::default()
    }));
}

#[test]
fn seam_pocket_marks_on_both_sides() {
    let m = SkirtMeasurements::default();
    let o = WrapOptions {
        seam_pocket: 1.0,
        ..tied()
    };
    let (plain, _) = build(&m, &tied());
    let (ps, _) = build(&m, &o);
    let notches = |p: &Piece| p.paths.iter().filter(|q| q.role == Role::Notch).count();
    assert_eq!(notches(&ps[0]) - notches(&plain[0]), 2);
    assert_eq!(notches(&ps[1]) - notches(&plain[1]), 4);
    // 合印は出来上がり線の内側に向く
    for p in &ps[..2] {
        let c = geom::contour(p, Role::Stitch, geom::PER);
        let inside = |q: P| {
            let mut odd = false;
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)
                {
                    odd = !odd;
                }
            }
            odd
        };
        for n in p.paths.iter().filter(|q| q.role == Role::Notch) {
            let e = geom::control_points(n)[1];
            assert!(inside(e), "{} {e:?}", p.name);
        }
    }
    // 脇の上から 3 cm と 18 cm: 前の合印の 2 点の間は縫い目に沿って 15 cm
    let added: Vec<P> = ps[0].paths[plain[0].paths.len()..]
        .iter()
        .map(|q| geom::control_points(q)[0])
        .collect();
    let d = (added[0].0 - added[1].0).hypot(added[0].1 - added[1].1);
    assert!(d > 145.0 && d <= 150.0 + 1e-6, "{d}");
}

#[test]
fn validation() {
    let m = SkirtMeasurements::default();
    let bad = |m: &SkirtMeasurements, o: &WrapOptions| wrap_pieces(m, o).unwrap_err().0;
    assert_eq!(
        bad(
            &SkirtMeasurements {
                belt_width: 15.0,
                ..m.clone()
            },
            &tied()
        ),
        "belt_width"
    );
    assert_eq!(
        bad(
            &m,
            &WrapOptions {
                flare: 200.0,
                ..tied()
            }
        ),
        "flare"
    );
    assert_eq!(bad(&m, &WrapOptions { tie: 2.0, ..tied() }), "wrap_tie");
    // 短いスカートで脇ポケット: 脇の縫い目が足りないと断る
    let short = SkirtMeasurements {
        length: 350.0,
        hip_depth: 100.0,
        ..m.clone()
    };
    let o = WrapOptions {
        seam_pocket: 1.0,
        ..tied()
    };
    assert!(wrap_pieces(&short, &o).is_ok());
    // 細いベルト（2 cm）: ひもは 1 cm、ボタンは 13 mm
    let narrow = SkirtMeasurements {
        belt_width: 20.0,
        ..m.clone()
    };
    assert_eq!(build(&narrow, &tied()).1.tie_width, 10.0);
    assert_eq!(build(&narrow, &buttons()).1.button_diameter, 13.0);
    // ウエストとヒップの差がとても大きいと、ダーツが広がって前端を外へ出す。脇の側のダーツにかかる前に断る
    for hip in [1000.0, 1100.0, 1200.0, 1300.0, 1400.0] {
        let big = SkirtMeasurements {
            waist: 500.0,
            hip,
            ..m.clone()
        };
        match wrap_pieces(&big, &tied()) {
            Ok((ps, info)) => {
                let d = darts(&ps[0]);
                let inner = d[2][0].0.min(d[2][2].0);
                assert!(inner + info.reach >= EDGE_FOLD + DART_CLEAR - 1e-9, "{hip}");
                assert!(!geom::self_intersects(&geom::contour(
                    &ps[0],
                    Role::AllowanceBase,
                    geom::PER
                )));
            }
            Err((f, _)) => assert_eq!(f, "hip"),
        }
    }
}

fn lapped(lap: f64) -> WrapOptions {
    WrapOptions {
        lap,
        ..WrapOptions::default()
    }
}

fn rounded(round: f64) -> WrapOptions {
    WrapOptions {
        round,
        ..WrapOptions::default()
    }
}

/// 欄「前の重なり」「前端の裾の丸み」が 0 のときは、欄がなかったときと同じ形（仮の決め A-17・A-19）。
#[test]
fn new_fields_default_to_the_old_shape() {
    let o = WrapOptions::default();
    assert_eq!((o.lap, o.round), (0.0, 0.0));
    for (m, o) in rows() {
        let (ps, info) = build(&m, &o);
        assert_eq!(stitch(&ps[0]).len(), 5);
        assert_eq!(darts(&ps[0]).len(), 3);
        assert_eq!(info.ext_darts, 1);
        assert_eq!((info.round_arc, info.round_hem), (0.0, 0.0));
        assert_eq!(ps[0].labels.len(), 2);
    }
    // 9 号: 前の幅の半分（前中心から 10.6 cm、重なり 21.3 cm）
    let (_, info) = build(&SkirtMeasurements::default(), &o);
    assert!((info.reach - 106.3).abs() < 0.5, "{}", info.reach);
}

/// 前の重なりの欄: 前端は 前中心から 値 ÷ 2。ベルト・合印・ボタン・ひもが付いていく（A-17）。
#[test]
fn lap_field_moves_the_front_edge_and_the_band_follows() {
    let m = SkirtMeasurements::default();
    let (_, auto) = build(&m, &tied());
    for lap in [100.0, 150.0, 213.0, 300.0, 360.0, 425.0] {
        for o in [
            lapped(lap),
            WrapOptions {
                tie: 1.0,
                ..lapped(lap)
            },
        ] {
            let (ps, info) = build(&m, &o);
            assert_eq!(info.reach, lap / 2.0);
            let (x0, _, _, _) = bbox(&ps[0], Role::Stitch);
            assert!((x0 + lap / 2.0).abs() < 1e-6, "{lap}: {x0}");
            // 前端の折り代は 2.5 cm
            let (bx0, _, _, _) = bbox(&ps[0], Role::AllowanceBase);
            assert!((bx0 + lap / 2.0 + EDGE_ALLOWANCE - m.seam_allowance).abs() < 1e-6);
            // 着たときのウエストと前中心 → 脇の縫い目は、重なりを変えても同じ（0.5 mm 以内）
            assert!((info.front_seam - auto.front_seam).abs() < 0.5, "{lap}");
            assert!((info.closed_waist - auto.closed_waist).abs() < 1.0, "{lap}");
            // ベルト = パーツから測ったウエストの縫い目の合計
            let front = waist_seam(&ps[0], 3);
            let back = waist_seam(&ps[1], 3);
            assert!(
                (info.band_length - (2.0 * front + back)).abs() < 0.5,
                "{lap}: {} {}",
                info.band_length,
                2.0 * front + back
            );
            let (bx, _, bx1, _) = bbox(&ps[2], Role::Stitch);
            assert!((bx1 - bx - info.band_length).abs() < 1e-6);
            // 合印: 下前の前中心・右脇・後ろ中心・左脇・上前の前中心
            let n = band_notches(&ps[2]);
            let (e, f, b) = (info.ext_seam, info.front_seam, info.back_seam / 2.0);
            for want in [e, e + f, e + f + b, e + f + 2.0 * b, e + 2.0 * f + 2.0 * b] {
                assert!(
                    n.iter().any(|x| (x - want).abs() < 1e-6),
                    "{lap}: {want} {n:?}"
                );
            }
            if info.ties {
                assert_eq!(info.tie_short, TIE_BOW);
                assert!(info.tie_long >= 2.0 * (f - e) + 2.0 * b + TIE_BOW);
                assert!(info.tie_long < 2.0 * (f - e) + 2.0 * b + TIE_BOW + 10.0);
            } else {
                assert!(info.button_diameter > 0.0);
            }
            assert!(!geom::self_intersects(&geom::contour(
                &ps[0],
                Role::AllowanceBase,
                geom::PER
            )));
            assert!(!geom::self_intersects(&geom::contour(
                &ps[0],
                Role::Stitch,
                geom::PER
            )));
        }
    }
    // 重なりを広げるとベルトは長く、長いひもは短くなる
    let (_, a) = build(
        &m,
        &WrapOptions {
            tie: 1.0,
            ..lapped(250.0)
        },
    );
    let (_, b) = build(
        &m,
        &WrapOptions {
            tie: 1.0,
            ..lapped(300.0)
        },
    );
    assert!(b.band_length > a.band_length + 40.0 && b.tie_long < a.tie_long);
}

/// 伸ばした分のダーツ: 口と三つ折りの間が空くものだけ入れる（A-18）。
#[test]
fn lap_field_takes_only_the_darts_that_fit() {
    let m = SkirtMeasurements::default();
    let mut seen = [false; 3];
    for lap in (100..=425).step_by(5) {
        let lap = lap as f64;
        let (ps, info) = build(&m, &lapped(lap));
        let d = darts(&ps[0]);
        assert_eq!(d.len(), 2 + info.ext_darts, "{lap}");
        seen[info.ext_darts] = true;
        for dd in &d[2..] {
            // 写したダーツは前中心より前端の側にあり、口は三つ折りより内
            let inner = dd[0].0.min(dd[2].0);
            assert!(dd[1].0 < 0.0, "{lap}");
            assert!(
                inner + info.reach >= EDGE_FOLD + DART_CLEAR - 1e-9,
                "{lap}: {inner}"
            );
        }
        // 入れなかったダーツの分は、ウエストの縫い目に残る（平らなまま）
        let ws = geom::sample(stitch(&ps[0])[3], 200);
        for dd in &d {
            let c = ((dd[0].0 + dd[2].0) / 2.0, (dd[0].1 + dd[2].1) / 2.0);
            assert!(geom::nearest_on(&ws, c).0 < 0.6, "{lap}: {c:?}");
        }
    }
    assert_eq!(seen, [true, true, true]);
    // 前端が反対の脇に届く重なり（前のウエストの幅 × 2）: ダーツ 4 本、前中心 → 前端 と 前中心 → 脇 の縫い目が同じ
    let (ps, info) = build(&m, &lapped(425.0));
    assert_eq!(darts(&ps[0]).len(), 4);
    assert!((info.ext_seam - info.front_seam).abs() < 1.0);
}

#[test]
fn lap_field_range_and_warning() {
    let m = SkirtMeasurements::default();
    let bad = |o: &WrapOptions| wrap_pieces(&m, o).unwrap_err();
    for lap in [-1.0, 1.0, 99.0, 426.0, 1000.0, f64::NAN, f64::INFINITY] {
        let (f, why) = bad(&lapped(lap));
        assert_eq!(f, "wrap_lap", "{lap}");
        assert!(why.contains("10"), "{why}");
    }
    assert!(bad(&lapped(426.0)).1.contains("42.5"));
    assert!(wrap_pieces(&m, &lapped(LAP_MIN)).is_ok());
    // 子どもの 100 でも、10 cm から前のウエストの幅 × 2 まで作れる
    let kid = rows()[3].0.clone();
    assert!(wrap_pieces(&kid, &lapped(100.0)).is_ok());
    assert!(wrap_pieces(&kid, &lapped(280.0)).is_ok());
    assert_eq!(wrap_pieces(&kid, &lapped(300.0)).unwrap_err().0, "wrap_lap");
    // 15 cm より狭いと注意。既定（0）と 15 cm 以上は注意なし
    let warn = |lap: f64| {
        warnings_wrap(&m, &lapped(lap))
            .iter()
            .filter(|w| w.0 == "wrap_lap")
            .count()
    };
    assert_eq!(
        (warn(0.0), warn(100.0), warn(149.0), warn(150.0)),
        (0, 1, 1, 0)
    );
}

/// 前端の裾の丸み: 前端の線と裾の線に接する円弧。丸みの所は縫い代だけ（A-19・A-20）。
#[test]
fn round_corner_is_tangent_and_keeps_a_seam_allowance() {
    let m = SkirtMeasurements::default();
    let (sq, sq_info) = build(&m, &buttons());
    for (o, r) in [
        (rounded(30.0), 30.0),
        (rounded(50.0), 50.0),
        (rounded(96.0), 96.0),
        (
            WrapOptions {
                round: 150.0,
                tie: 1.0,
                seam_pocket: 1.0,
                ..lapped(400.0)
            },
            150.0,
        ),
    ] {
        let (ps, info) = build(&m, &o);
        let st = stitch(&ps[0]);
        assert_eq!(st.len(), 6);
        let edge = geom::control_points(st[4]);
        let arc = geom::sample(st[5], geom::PER);
        let hem = geom::sample(st[0], geom::PER);
        let (top, end) = (arc[0], arc[arc.len() - 1]);
        // つながり: 前端 → 丸み → 裾
        assert_eq!(edge[1], top);
        assert_eq!(end, hem[0]);
        assert!((top.0 + info.reach).abs() < 1e-9);
        // 円弧: 中心は前端から r 内、どの点も半径 r（0.3 mm 以内）
        let c = (-info.reach + r, top.1);
        for q in &arc {
            let d = (q.0 - c.0).hypot(q.1 - c.1);
            assert!((d - r).abs() < 0.05, "{r}: {d}");
        }
        // 接する: 始まりは縦、終わりは裾の線の向き（0.5° 以内）
        let dir = |a: P, b: P| (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
        assert!(
            (dir(arc[0], arc[1]) + 90.0).abs() < 0.5,
            "{r}: {}",
            dir(arc[0], arc[1])
        );
        let (a_end, h_start) = (dir(arc[arc.len() - 2], end), dir(hem[0], hem[1]));
        assert!((a_end - h_start).abs() < 0.5, "{r}: {a_end} {h_start}");
        // 丸みの長さはおよそ 1/4 円、短くなった裾はおよそ r
        assert!((info.round_arc - r * std::f64::consts::FRAC_PI_2).abs() < 0.05 * r);
        assert!((info.round_hem - r).abs() < 0.05 * r + 1.0);
        // 丸みは前中心の手前で終わる。前中心の合印は裾の線の上
        assert!(end.0 <= -ROUND_CF_CLEAR + 1e-6, "{r}: {end:?}");
        assert!(geom::nearest_on(&hem, (0.0, 0.0)).0 < 3.0);
        // 縫い代の元線: 丸みの所は出来上がり線と同じ（縫い代の幅だけ）、前端は 2.5 cm、裾は折り代
        let base = geom::contour(&ps[0], Role::AllowanceBase, geom::PER);
        assert!(!geom::self_intersects(&base));
        for q in arc.iter().step_by(12) {
            assert!(geom::nearest_on(&base, *q).0 < 1e-6, "{r}");
        }
        let (bx0, by0, _, _) = bbox(&ps[0], Role::AllowanceBase);
        assert!((bx0 + info.reach + EDGE_ALLOWANCE - m.seam_allowance).abs() < 1e-6);
        assert!(
            (by0 + m.hem_allowance - m.seam_allowance).abs() < 0.5,
            "{by0}"
        );
        // 元線は出来上がり線の内へ入らない（折り代が細くなる所も、縫い代は残る）
        let outline = geom::contour(&ps[0], Role::Stitch, geom::PER);
        let area = |v: &[P]| geom::signed_area(v).abs();
        assert!(area(&base) > area(&outline));
        // 合印: 丸みの始まりと終わり。文字: 丸みとバイアステープ
        let n: Vec<Vec<P>> = ps[0]
            .paths
            .iter()
            .filter(|q| q.role == Role::Notch)
            .map(geom::control_points)
            .collect();
        assert!(
            n.iter()
                .any(|c| (c[0].1 - top.1).abs() < 1e-9 && c[0].0 < 0.0)
        );
        assert!(n.iter().any(|c| (c[0].0 - end.0).abs() < 1e-9));
        assert!(ps[0].labels.iter().any(|l| l.text_en.contains("BIAS TAPE")));
        // 丸みを付けても、ウエスト・ベルト・ダーツ・後ろスカートは変わらない
        if o.lap == 0.0 {
            assert_eq!(info.band_length, sq_info.band_length);
            assert_eq!(info.closed_waist, sq_info.closed_waist);
            assert_eq!(darts(&ps[0]), darts(&sq[0]));
            assert_eq!(ps[1], sq[1]);
        }
    }
}

#[test]
fn round_corner_range() {
    let m = SkirtMeasurements::default();
    let bad = |m: &SkirtMeasurements, o: &WrapOptions| wrap_pieces(m, o).unwrap_err();
    for r in [-5.0, 1.0, 29.0, 97.0, 300.0, f64::NAN] {
        assert_eq!(bad(&m, &rounded(r)).0, "wrap_round", "{r}");
    }
    // 上限は前中心の 1 cm 手前（9 号の既定の重なりで 9.6 cm）。重なりを広げると大きくできる
    assert!(bad(&m, &rounded(97.0)).1.contains("9.6"));
    assert!(wrap_pieces(&m, &rounded(96.0)).is_ok());
    let wide = WrapOptions {
        round: 190.0,
        ..lapped(400.0)
    };
    assert!(wrap_pieces(&m, &wide).is_ok());
    // 前端の長さの半分まで
    let short = SkirtMeasurements {
        length: 350.0,
        hip_depth: 100.0,
        ..m.clone()
    };
    let o = WrapOptions {
        round: 180.0,
        ..lapped(400.0)
    };
    assert_eq!(bad(&short, &o).0, "wrap_round");
    // 縫い代を変えても作れる: 縫い代 = 裾の折り代（段なし）、縫い代が 2.5 cm 以上（前端の段なし）
    for (seam, hem) in [(10.0, 10.0), (15.0, 60.0), (30.0, 30.0), (7.0, 40.0)] {
        let mm = SkirtMeasurements {
            seam_allowance: seam,
            hem_allowance: hem,
            ..m.clone()
        };
        let (ps, _) = build(&mm, &rounded(60.0));
        let base = geom::contour(&ps[0], Role::AllowanceBase, geom::PER);
        assert!(!geom::self_intersects(&base), "{seam} {hem}");
        assert!(
            !geom::self_intersects(&geom::offset(&base, seam)),
            "{seam} {hem}"
        );
    }
    // どの号（rows）でも、半径 5 cm は入る
    for (m, o) in rows() {
        let o = WrapOptions { round: 50.0, ..o };
        let (ps, info) = build(&m, &o);
        assert_eq!(stitch(&ps[0]).len(), 6);
        assert!(info.round_arc > 70.0 && info.round_arc < 85.0);
        // 裁つ枚数は変わらない
        assert_eq!(marker::cut_counts(&ps[0].name), (2, true));
    }
}

/// グレーディングで号を重ねられるように、線の数と通過点の数は号で変わらない（丸み、ダーツの本数が同じ重なり）。
#[test]
fn new_shapes_keep_the_same_point_counts_across_sizes() {
    let shape = |ps: &[Piece]| -> Vec<Vec<usize>> {
        ps.iter()
            .map(|p| {
                p.paths
                    .iter()
                    .map(|q| geom::control_points(q).len())
                    .collect()
            })
            .collect()
    };
    let women = |waist: f64, hip: f64| SkirtMeasurements {
        waist,
        hip,
        ..SkirtMeasurements::default()
    };
    let sizes = [
        women(580.0, 840.0),
        women(610.0, 880.0),
        women(640.0, 910.0),
        women(670.0, 950.0),
        women(700.0, 990.0),
        women(730.0, 1030.0),
    ];
    for o in [
        rounded(50.0),
        rounded(88.0),
        lapped(190.0),
        lapped(250.0),
        lapped(385.0),
        WrapOptions {
            round: 110.0,
            tie: 1.0,
            ..lapped(300.0)
        },
    ] {
        let first = shape(&build(&sizes[0], &o).0);
        for m in &sizes[1..] {
            assert_eq!(shape(&build(m, &o).0), first, "{o:?} {}", m.waist);
        }
    }
}
