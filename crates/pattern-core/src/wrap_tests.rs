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
                seam_pocket: 0.0,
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
