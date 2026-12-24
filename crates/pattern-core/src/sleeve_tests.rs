use super::*;

fn pts(p: &Path) -> &[Pt] {
    match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

fn xy(p: &Pt) -> (f64, f64) {
    (p.x.value, p.y.value)
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn of(piece: &Piece, role: Role) -> Vec<&Path> {
    piece.paths.iter().filter(|p| p.role == role).collect()
}

fn param<'a>(ps: &'a [ParamDef], name: &str) -> &'a ParamDef {
    ps.iter().find(|p| p.name == name).unwrap()
}

/// 袖ぐりの通過点を結ぶ折れ線の長さ（数値）。
fn est(m: &BodiceMeasurements, front: bool) -> f64 {
    let p = armhole_points(m, front);
    p.windows(2)
        .map(|w| dist((w[0].0.value, w[0].1.value), (w[1].0.value, w[1].1.value)))
        .sum()
}

#[test]
fn key_sizes_follow_the_formulas() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions::default();
    let k = 1.5;
    let s = sleeve_sizes(&m, &o, k);
    let (eb, ef) = (est(&m, false), est(&m, true));
    assert!(near(s.back_armhole_est, eb, 1e-9) && near(s.front_armhole_est, ef, 1e-9));
    let ch = 0.31 * (eb + ef);
    assert!(near(s.cap_height, ch, 1e-9));
    assert!(near(s.back_slant, eb + 5.0 - k, 1e-9));
    assert!(near(s.front_slant, ef + 5.0 - k, 1e-9));
    assert!(near(
        s.back_half,
        (s.back_slant.powi(2) - ch * ch).sqrt(),
        1e-9
    ));
    assert!(near(
        s.front_half,
        (s.front_slant.powi(2) - ch * ch).sqrt(),
        1e-9
    ));
    // 既定の採寸値で一般的な形（袖山の高さ 100〜180、袖幅 300〜400）
    assert!((100.0..180.0).contains(&ch), "{ch}");
    let width = s.back_half + s.front_half;
    assert!((300.0..400.0).contains(&width), "{width}");
}

#[test]
fn params_are_named_and_reference_each_other() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions::default();
    let ps = sleeve_params(&m, &o, 0.0);
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "sleeve_length",
            "cuff_width",
            "cap_ease",
            "sleeve_hem_allowance",
            "sleeve_back_armhole_est",
            "sleeve_front_armhole_est",
            "sleeve_cap_height",
            "sleeve_cap_adjust",
            "sleeve_back_slant",
            "sleeve_front_slant",
            "sleeve_back_half",
            "sleeve_front_half",
            "sleeve_x0",
            "sleeve_y0",
        ]
    );
    assert_eq!(param(&ps, "sleeve_length").expression_text(), "550 mm");
    assert_eq!(param(&ps, "sleeve_cap_adjust").expression_text(), "0 mm");
    let est = param(&ps, "sleeve_back_armhole_est").expression_text();
    assert!(
        est.starts_with("((hypot(") && est.contains("shoulder_width"),
        "{est}"
    );
    assert_eq!(
        param(&ps, "sleeve_cap_height").expression_text(),
        "((sleeve_back_armhole_est + sleeve_front_armhole_est) * 0.31)"
    );
    assert_eq!(
        param(&ps, "sleeve_back_slant").expression_text(),
        "((sleeve_back_armhole_est + (cap_ease * 0.5)) - sleeve_cap_adjust)"
    );
    assert_eq!(
        param(&ps, "sleeve_front_half").expression_text(),
        "sqrt(((sleeve_front_slant * sleeve_front_slant) - (sleeve_cap_height * sleeve_cap_height)))"
    );
    assert_eq!(
        param(&ps, "sleeve_x0").expression_text(),
        "((((bust + bust_ease) * 0.5) + 200) + sleeve_front_half)"
    );
    assert_eq!(
        param(&ps, "sleeve_y0").expression_text(),
        "(sleeve_length - sleeve_cap_height)"
    );
    // 式は SolidCraft の上限（約 4096 文字）より十分短い
    for p in &ps {
        assert!(
            p.expression_text().len() < 2000,
            "{} {}",
            p.name,
            p.expression_text().len()
        );
    }
    // x0 は後ろ身頃の右端 + 100 + xf
    let s = sleeve_sizes(&m, &o, 0.0);
    let back_right = (m.bust + m.bust_ease) / 2.0 + 100.0;
    assert!(near(
        param(&ps, "sleeve_x0").value_mm,
        back_right + 100.0 + s.front_half,
        1e-9
    ));
}

#[test]
fn outline_cap_underarms_and_cuff() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions::default();
    let s = sleeve_sizes(&m, &o, 0.0);
    let p = sleeve_piece(&m, &o, 0.0).unwrap();
    assert_eq!(p.name, "Sleeve");
    let x0 = (m.bust + m.bust_ease) / 2.0 + 200.0 + s.front_half;
    let y0 = o.sleeve_length - s.cap_height;
    let st = of(&p, Role::Stitch);
    assert_eq!(st.len(), 4);
    // 前の袖下線: 袖口の左 → 前の袖下
    let f = pts(st[0]);
    assert!(near(f[0].x.value, x0 - 120.0, 1e-9) && near(f[0].y.value, 0.0, 1e-9));
    assert!(near(f[1].x.value, x0 - s.front_half, 1e-9) && near(f[1].y.value, y0, 1e-9));
    // 袖山: 7 点、頂点は (x0, 袖丈)
    let cap = pts(st[1]);
    assert!(matches!(st[1].curve, Curve::Spline { .. }));
    assert_eq!(cap.len(), 7);
    assert_eq!(xy(&cap[0]), xy(&f[1]));
    assert!(near(cap[3].x.value, x0, 1e-9) && near(cap[3].y.value, 550.0, 1e-9));
    assert!(near(cap[6].x.value, x0 + s.back_half, 1e-9) && near(cap[6].y.value, y0, 1e-9));
    // 通過点は弦から決めた量だけ離れる（前 0.3 で −6 = くぼみ、後ろ 0.75 で +12）
    let chord_offset = |a: (f64, f64), b: (f64, f64), q: (f64, f64)| {
        // a→b の左側を正（前は袖下→頂点で左が外、後ろは頂点→袖下で左が外）
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        (dx * (q.1 - a.1) - dy * (q.0 - a.0)) / dx.hypot(dy)
    };
    let apex = xy(&cap[3]);
    assert!(near(
        chord_offset(xy(&cap[0]), apex, xy(&cap[1])),
        -6.0,
        1e-9
    ));
    assert!(near(
        chord_offset(xy(&cap[0]), apex, xy(&cap[2])),
        13.0,
        1e-9
    ));
    assert!(near(
        chord_offset(apex, xy(&cap[6]), xy(&cap[4])),
        12.0,
        1e-9
    ));
    assert!(near(
        chord_offset(apex, xy(&cap[6]), xy(&cap[5])),
        -2.0,
        1e-9
    ));
    // 後ろの袖下線と袖口がつながって閉じる
    let b = pts(st[2]);
    assert_eq!(xy(&b[0]), xy(&cap[6]));
    assert!(near(b[1].x.value, x0 + 120.0, 1e-9) && near(b[1].y.value, 0.0, 1e-9));
    let cuff = pts(st[3]);
    assert_eq!(xy(&cuff[0]), xy(&b[1]));
    assert_eq!(xy(&cuff[1]), xy(&f[0]));
}

#[test]
fn allowance_base_mirrors_the_underarm_below_the_cuff() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions::default();
    let s = sleeve_sizes(&m, &o, 0.0);
    let p = sleeve_piece(&m, &o, 0.0).unwrap();
    let ab = of(&p, Role::AllowanceBase);
    assert_eq!(ab.len(), 4);
    let drop = o.sleeve_hem_allowance - m.seam_allowance;
    let y0 = o.sleeve_length - s.cap_height;
    let f = pts(ab[1]);
    assert_eq!(f.len(), 3);
    // 袖口より下は、袖下線を袖口の線で折り返した向き（外へ広がる）
    let slope_up = (s.front_half - 120.0) / y0;
    assert!(near(f[0].y.value, -drop, 1e-9));
    assert!(near(f[1].x.value - f[0].x.value, slope_up * drop, 1e-9));
    let b = pts(ab[3]);
    assert!(near(
        b[2].x.value - b[1].x.value,
        (s.back_half - 120.0) / y0 * drop,
        1e-9
    ));
    // 最初の線は袖口（縫い代を付ける向きをこの線と袖口より下の点で決める）
    let hem = pts(ab[0]);
    assert_eq!(xy(&hem[0]), xy(&b[2]));
    assert_eq!(xy(&hem[1]), xy(&f[0]));
    assert_eq!(pts(ab[2]), pts(of(&p, Role::Stitch)[1]));
    assert!(near(p.outside.1, -100.0, 1e-9));
}

#[test]
fn grain_notches_and_label() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions::default();
    let s = sleeve_sizes(&m, &o, 0.0);
    let p = sleeve_piece(&m, &o, 0.0).unwrap();
    let cap = pts(of(&p, Role::Stitch)[1]).to_vec();
    let x0 = cap[3].x.value;
    let g = pts(of(&p, Role::Grain)[0]);
    assert_eq!(xy(&g[0]), (x0, 50.0));
    assert!(near(g[1].y.value, 500.0, 1e-9) && near(g[1].x.value, x0, 1e-9));
    let n = of(&p, Role::Notch);
    assert_eq!(n.len(), 4);
    // 頂点から下へ
    let a = pts(n[0]);
    assert!(near(a[0].y.value, 549.9, 1e-9) && near(a[1].y.value, 544.9, 1e-9));
    // 前 0.3 の点、後ろ 0.3・0.75 の点から、0.1 mm 内で始まり 5 mm 続く
    for (notch, fit) in [(n[1], &cap[1]), (n[2], &cap[5]), (n[3], &cap[4])] {
        let q = pts(notch);
        assert!(near(dist(xy(&q[0]), xy(fit)), 0.1, 1e-9));
        assert!(near(dist(xy(&q[0]), xy(&q[1])), 5.0, 1e-9));
        // 内側（頂点の真下の点に近づく向き）
        let inside = (x0, 300.0);
        assert!(dist(xy(&q[1]), inside) < dist(xy(fit), inside));
    }
    let l = &p.labels[0];
    assert_eq!((l.text_en.as_str(), l.text_ja.as_str()), ("SLEEVE", "袖"));
    assert!(near(l.at.x.value, x0 + 0.4 * s.back_half, 1e-9));
    assert!(near(
        l.at.y.value,
        o.sleeve_length - s.cap_height - 60.0,
        1e-9
    ));
}

#[test]
fn validation_rejects_each_condition() {
    let m = BodiceMeasurements::default();
    let ok = SleeveOptions::default();
    assert!(validate_sleeve(&m, &ok, 0.0).is_ok());
    let field = |o: SleeveOptions, k: f64| validate_sleeve(&m, &o, k).unwrap_err().0;
    let s = sleeve_sizes(&m, &ok, 0.0);
    assert_eq!(
        field(
            SleeveOptions {
                sleeve_length: s.cap_height + 79.0,
                ..ok.clone()
            },
            0.0
        ),
        "sleeve_length"
    );
    assert!(
        validate_sleeve(
            &m,
            &SleeveOptions {
                sleeve_length: s.cap_height + 80.5,
                ..ok.clone()
            },
            0.0
        )
        .is_ok()
    );
    let (_, why) = validate_sleeve(
        &m,
        &SleeveOptions {
            cuff_width: 2.0 * s.back_half.min(s.front_half) + 1.0,
            ..ok.clone()
        },
        0.0,
    )
    .unwrap_err();
    assert!(why.contains("120〜"), "{why}");
    assert_eq!(
        field(
            SleeveOptions {
                cuff_width: 110.0,
                ..ok.clone()
            },
            0.0
        ),
        "cuff_width"
    );
    assert_eq!(
        field(
            SleeveOptions {
                cap_ease: 31.0,
                ..ok.clone()
            },
            0.0
        ),
        "cap_ease"
    );
    assert_eq!(
        field(
            SleeveOptions {
                cap_ease: -1.0,
                ..ok.clone()
            },
            0.0
        ),
        "cap_ease"
    );
    for hem in [10.0, 61.0] {
        assert_eq!(
            field(
                SleeveOptions {
                    sleeve_hem_allowance: hem,
                    ..ok.clone()
                },
                0.0
            ),
            "sleeve_hem_allowance"
        );
    }
    assert_eq!(
        field(
            SleeveOptions {
                sleeve_length: f64::NAN,
                ..ok.clone()
            },
            0.0
        ),
        "sleeve_length"
    );
    // 斜線が袖山の高さ + 20 以下になる補正
    let k = s.back_slant.min(s.front_slant) - s.cap_height - 19.0;
    assert_eq!(field(ok.clone(), k), "cap_ease");
    assert_eq!(field(ok.clone(), f64::INFINITY), "sleeve_cap_adjust");
    // 身頃の採寸値も検証する
    let bad = BodiceMeasurements {
        neck: 100.0,
        ..m.clone()
    };
    assert_eq!(validate_sleeve(&bad, &ok, 0.0).unwrap_err().0, "neck");
    assert!(sleeve_piece(&bad, &ok, 0.0).is_err());
}

#[test]
fn every_size_drafts_and_the_cap_grows_with_the_armhole() {
    let o = SleeveOptions::default();
    let mut last = 0.0;
    for (_, b) in crate::sizes::BUST_SIZES {
        let m = BodiceMeasurements {
            bust: b,
            ..BodiceMeasurements::default()
        };
        sleeve_piece(&m, &o, 0.0).unwrap();
        let s = sleeve_sizes(&m, &o, 0.0);
        assert!(s.cap_height > last);
        last = s.cap_height;
    }
}

#[test]
fn cap_adjust_steps() {
    // 残差 +2 mm（袖山が長すぎる）→ k を増やして斜線を短くする
    assert!(near(cap_adjust_step(0.0, 1.96), 1.0, 1e-12));
    assert!(near(cap_adjust_step(1.0, -0.98), 0.5, 1e-12));
    // 割線法: r = −2 (k − 1) なら 1 回で k = 1
    assert!(near(cap_adjust_secant(0.0, 2.0, 0.5, 1.0), 1.0, 1e-12));
    // 残差が変わらなければ 1 回目と同じ傾き
    assert!(near(cap_adjust_secant(0.0, 1.96, 0.0, 1.96), 1.0, 1e-12));
}

#[test]
fn flared_sleeve_opens_outward_with_square_hem() {
    let m = BodiceMeasurements::default();
    let o = SleeveOptions {
        cuff_width: 120.0,
        ..SleeveOptions::default()
    };
    let base = sleeve_piece(&m, &o, 0.0).unwrap();
    let pts = |p: &Piece, i: usize| match &p.paths[i].curve {
        Curve::Spline { pts } | Curve::Polyline { pts, .. } => pts
            .iter()
            .map(|q| (q.x.value, q.y.value))
            .collect::<Vec<_>>(),
    };
    for f in [20.0, 80.0, 150.0] {
        let p = flare_sleeve(&base, f).unwrap();
        let (l, r, hem) = (pts(&p, 0), pts(&p, 2), pts(&p, 3));
        assert!((l[1].0 - l[0].0 - f).abs() < 1e-9 && (r[1].0 - r[0].0 - f).abs() < 1e-9);
        // 袖下の長さはそのまま
        let under = l[1].1 - pts(&base, 0)[0].1;
        assert!(((l[1].0 - l[0].0).hypot(l[1].1 - l[0].1) - under).abs() < 1e-6);
        assert_eq!(hem.len(), 9);
        assert_eq!(hem[0], r[1]);
        assert_eq!(hem[8], l[0]);
        // 端で袖下の線に直角
        let s = geom::spline_points(&hem, 48);
        let dir = |a: P, b: P| {
            let d = ((b.0 - a.0), (b.1 - a.1));
            let n = d.0.hypot(d.1);
            (d.0 / n, d.1 / n)
        };
        let (h0, sr) = (dir(s[0], s[1]), dir(r[0], r[1]));
        let k = s.len();
        let (h1, sl) = (dir(s[k - 2], s[k - 1]), dir(l[0], l[1]));
        assert!((h0.0 * sr.0 + h0.1 * sr.1).abs() < 0.05, "{f}");
        assert!((h1.0 * sl.0 + h1.1 * sl.1).abs() < 0.05, "{f}");
        // 縫い代の元線 = 仕上がり線（袖口が最初）
        assert_eq!(pts(&p, 4), hem);
        assert!(!geom::self_intersects(&geom::contour(
            &p,
            Role::Stitch,
            geom::PER
        )));
        // 袖山（7 点）はそのまま 1 本
        assert_eq!(
            p.paths
                .iter()
                .filter(|q| q.role == Role::Stitch
                    && matches!(&q.curve, Curve::Spline { pts } if pts.len() == 7))
                .count(),
            1
        );
    }
    assert!(flare_sleeve(&base, 10.0).is_err());
    assert!(flare_sleeve(&base, 151.0).is_err());
    // 半袖の丈では袖下の 6 割まで
    let s = sleeve_sizes(&m, &o, 0.0);
    let short = sleeve_piece(
        &m,
        &SleeveOptions {
            sleeve_length: s.cap_height + 100.0,
            ..o.clone()
        },
        0.0,
    )
    .unwrap();
    assert!(flare_sleeve(&short, 60.0).is_ok());
    assert_eq!(flare_sleeve(&short, 61.0).unwrap_err().0, "sleeve_flare");
}
