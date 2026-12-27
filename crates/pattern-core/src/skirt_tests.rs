use super::*;
use crate::model::{Curve, Path, Piece, Pt, Role};

fn pts(p: &Path) -> &[Pt] {
    match &p.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

fn bbox(piece: &Piece, role: Role) -> ((f64, f64), (f64, f64)) {
    let mut min = (f64::MAX, f64::MAX);
    let mut max = (f64::MIN, f64::MIN);
    for p in piece.paths.iter().filter(|p| p.role == role) {
        for q in pts(p) {
            min = (min.0.min(q.x.value), min.1.min(q.y.value));
            max = (max.0.max(q.x.value), max.1.max(q.y.value));
        }
    }
    (min, max)
}

fn dart_width(p: &Path) -> f64 {
    let v = pts(p);
    let (a, b) = (&v[0], &v[2]);
    ((a.x.value - b.x.value).powi(2) + (a.y.value - b.y.value).powi(2)).sqrt()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn stitch(piece: &Piece) -> Vec<&Path> {
    piece
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect()
}

#[test]
fn front_width_and_darts_at_size_9() {
    let m = SkirtMeasurements::default();
    let p = tight_skirt(&m).unwrap();
    assert_eq!(p.len(), 3);
    assert_eq!(p[0].name, "FrontSkirt");
    let (min, max) = bbox(&p[0], Role::Stitch);
    assert!(near(max.0 - min.0, 242.5)); // H + 5 = 237.5 + 5
    assert!(near(max.1, 610.0)); // length + 10
    let darts: Vec<_> = p[0].paths.iter().filter(|x| x.role == Role::Dart).collect();
    assert_eq!(darts.len(), 2);
    assert!(near(dart_width(darts[0]), 22.5)); // 0.3 × (237.5 − 162.5)
    assert!(near(dart_width(darts[1]), 22.5));
}

#[test]
fn stitch_is_a_closed_chain_in_order() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    for piece in &p[..2] {
        let s = stitch(piece);
        for w in s.windows(2) {
            let (end, start) = (pts(w[0]).last().unwrap(), &pts(w[1])[0]);
            assert!(near(end.x.value, start.x.value) && near(end.y.value, start.y.value));
        }
        let (first, last) = (&pts(s[0])[0], pts(s[s.len() - 1]).last().unwrap());
        assert!(near(first.x.value, last.x.value) && near(first.y.value, last.y.value));
    }
}

#[test]
fn back_is_10mm_narrower_than_front() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    let (fmin, fmax) = bbox(&p[0], Role::Stitch);
    let (bmin, bmax) = bbox(&p[1], Role::Stitch);
    assert_eq!(p[1].name, "BackSkirt");
    assert!(near((fmax.0 - fmin.0) - (bmax.0 - bmin.0), 10.0));
    assert!(near(bmin.0, 242.5 + 100.0)); // 原点は Wf + 100 だけ右
    // 後ろ中心のウエストは 10 下がる
    let s = stitch(&p[1]);
    let center_top = &pts(s[s.len() - 1])[0];
    assert!(near(center_top.y.value, 590.0));
}

#[test]
fn waistband_length() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    assert_eq!(p[2].name, "Waistband");
    let (min, max) = bbox(&p[2], Role::Stitch);
    assert!(near(max.0 - min.0, 680.0)); // 640 + 10 + 30
    assert!(near(max.1 - min.1, 60.0));
    assert!(near(min.1, -(60.0 + 40.0 + 100.0)));
}

#[test]
fn allowance_base_drops_hem_by_30() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    for piece in &p[..2] {
        let (min, max) = bbox(piece, Role::AllowanceBase);
        assert!(near(min.1, -30.0));
        assert!(near(max.1, 610.0));
    }
}

#[test]
fn grain_notch_and_labels() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    let front = &p[0];
    let grain: Vec<_> = front
        .paths
        .iter()
        .filter(|x| x.role == Role::Grain)
        .collect();
    assert_eq!(grain.len(), 1);
    let g = pts(grain[0]);
    assert!(near(g[0].x.value, 121.25) && near(g[0].y.value, 150.0) && near(g[1].y.value, 450.0));
    let notch: Vec<_> = front
        .paths
        .iter()
        .filter(|x| x.role == Role::Notch)
        .collect();
    assert_eq!(notch.len(), 1);
    let n = pts(notch[0]);
    assert!(near(n[0].x.value, 242.5) && near(n[0].y.value, 420.0) && near(n[1].x.value, 237.5));
    assert_eq!(front.labels.len(), 1);
    let l = &front.labels[0];
    assert_eq!(
        (l.text_en.as_str(), l.text_ja.as_str()),
        ("FRONT", "前スカート")
    );
    assert!(near(l.at.x.value, 121.25) && near(l.at.y.value, 480.0) && near(l.height, 8.0));
    assert_eq!(p[1].labels[0].text_en, "BACK");
    assert_eq!(p[2].labels[0].text_ja, "ウエストベルト");
    assert_eq!(front.outside, (-100.0, -100.0));
}

#[test]
fn every_coordinate_text_names_only_known_params() {
    let m = SkirtMeasurements::default();
    let names: Vec<String> = params(&m, Some("9")).into_iter().map(|p| p.name).collect();
    let mut texts = Vec::new();
    for piece in tight_skirt(&m).unwrap() {
        for p in &piece.paths {
            for q in pts(p) {
                texts.push(q.x.text.clone());
                texts.push(q.y.text.clone());
            }
        }
        for l in &piece.labels {
            texts.push(l.at.x.text.clone());
            texts.push(l.at.y.text.clone());
        }
    }
    for t in texts {
        for ident in t
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
        {
            assert!(
                names.iter().any(|n| n == ident),
                "unknown name `{ident}` in `{t}`"
            );
        }
    }
}

#[test]
fn rejects_waist_not_smaller_than_hip() {
    let m = SkirtMeasurements {
        waist: 950.0,
        ..Default::default()
    };
    assert_eq!(tight_skirt(&m).unwrap_err().0, "waist");
}

#[test]
fn rejects_zero_and_oversize() {
    let m = SkirtMeasurements {
        length: 0.0,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "length");
    let m = SkirtMeasurements {
        hip: 2500.0,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "hip");
    let m = SkirtMeasurements {
        hip_depth: 600.0,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "hip_depth");
    let m = SkirtMeasurements {
        seam_allowance: 50.0,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "seam_allowance");
    let m = SkirtMeasurements {
        belt_width: f64::NAN,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "belt_width");
}

#[test]
fn curve_adjustments_default_to_no_change() {
    let m = SkirtMeasurements::default();
    assert_eq!((m.side_curve_adj, m.waist_curve_adj), (0.0, 0.0));
    let p = tight_skirt(&m).unwrap();
    let (min, max) = bbox(&p[0], Role::Stitch);
    assert!(near(max.0 - min.0, 242.5) && near(max.1, 610.0) && near(min.1, 0.0));
    // 調整値 0 ではウエスト線の通過点が両端を結ぶ直線上にある
    let waist = pts(stitch(&p[0])[2]);
    assert_eq!(waist.len(), 4);
    let (a, d) = (&waist[0], &waist[3]);
    for (k, q) in [(1.0 / 3.0, &waist[1]), (2.0 / 3.0, &waist[2])] {
        assert!(near(q.x.value, a.x.value + (d.x.value - a.x.value) * k));
        assert!(near(q.y.value, a.y.value + (d.y.value - a.y.value) * k));
    }
}

#[test]
fn side_curve_adj_moves_only_the_mid_point() {
    let base = tight_skirt(&SkirtMeasurements::default()).unwrap();
    let adj = tight_skirt(&SkirtMeasurements {
        side_curve_adj: 3.0,
        ..Default::default()
    })
    .unwrap();
    let (b, a) = (pts(stitch(&base[0])[1]), pts(stitch(&adj[0])[1]));
    assert_eq!(b.len(), 3);
    assert!(near(a[1].x.value - b[1].x.value, 3.0));
    assert!(near(a[1].y.value, b[1].y.value));
    for i in [0, 2] {
        assert!(near(a[i].x.value, b[i].x.value) && near(a[i].y.value, b[i].y.value));
    }
    assert!(a[1].x.text.contains("side_curve_adj"));
}

#[test]
fn darts_sit_on_the_waist_curve() {
    let m = SkirtMeasurements {
        waist_curve_adj: 8.0,
        ..Default::default()
    };
    for piece in &tight_skirt(&m).unwrap()[..2] {
        let waist = pts(stitch(piece)[2]);
        let darts: Vec<_> = piece
            .paths
            .iter()
            .filter(|x| x.role == Role::Dart)
            .collect();
        for (dart, pass) in darts.iter().zip([&waist[1], &waist[2]]) {
            let d = pts(dart);
            let cx = (d[0].x.value + d[2].x.value) / 2.0;
            let cy = (d[0].y.value + d[2].y.value) / 2.0;
            assert!(near(cx, pass.x.value) && near(cy, pass.y.value));
        }
    }
}

#[test]
fn dart_lengths() {
    let p = tight_skirt(&SkirtMeasurements::default()).unwrap();
    let len = |piece: &Piece| -> Vec<f64> {
        piece
            .paths
            .iter()
            .filter(|x| x.role == Role::Dart)
            .map(|d| {
                let v = pts(d);
                (v[0].y.value + v[2].y.value) / 2.0 - v[1].y.value
            })
            .collect()
    };
    // 脇側、中心側の順
    let f = len(&p[0]);
    assert!(near(f[0], 80.0) && near(f[1], 90.0));
    let b = len(&p[1]);
    assert!(near(b[0], 115.0) && near(b[1], 130.0));
}

#[test]
fn rejects_out_of_range_adjustments() {
    let d = 75.0;
    let m = SkirtMeasurements {
        side_curve_adj: 0.045 * d,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "side_curve_adj");
    let m = SkirtMeasurements {
        side_curve_adj: 0.04 * d,
        ..Default::default()
    };
    assert!(validate(&m).is_ok());
    let m = SkirtMeasurements {
        side_curve_adj: 0.06 * d,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "side_curve_adj");
    let m = SkirtMeasurements {
        side_curve_adj: -0.21 * d,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "side_curve_adj");
    let m = SkirtMeasurements {
        waist_curve_adj: 16.0,
        ..Default::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "waist_curve_adj");
    let m = SkirtMeasurements {
        waist_curve_adj: -15.0,
        side_curve_adj: -5.0,
        ..Default::default()
    };
    assert!(validate(&m).is_ok());
}

#[test]
fn size_table_params_and_references() {
    let m = SkirtMeasurements::default();
    let p = params(&m, Some("9"));
    let names: Vec<&str> = p.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(
        &names[..8],
        [
            "size7_waist",
            "size7_hip",
            "size9_waist",
            "size9_hip",
            "size11_waist",
            "size11_hip",
            "waist",
            "hip"
        ]
    );
    assert_eq!(names.len(), 6 + 11);
    let get = |n: &str| p.iter().find(|x| x.name == n).unwrap();
    assert_eq!(get("waist").expression.as_deref(), Some("size9_waist"));
    assert_eq!(get("hip").expression.as_deref(), Some("size9_hip"));
    assert_eq!(get("size11_hip").value_mm, 950.0);
    assert_eq!(get("size7_waist").comment, "7 号のウエスト");
    assert_eq!(get("hip_depth").comment, "腰丈");
    assert_eq!(get("hip_depth").expression, None);
    let custom = params(&m, None);
    assert_eq!(
        custom
            .iter()
            .find(|x| x.name == "waist")
            .unwrap()
            .expression,
        None
    );
}

#[test]
fn warns_but_drafts_for_unusual_hip() {
    let m = SkirtMeasurements {
        hip: 1500.0,
        ..Default::default()
    };
    assert!(validate(&m).is_ok());
    let w = warnings(&m);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "hip");
    assert!(w[0].1.contains("522") && w[0].1.contains("1425"));
    assert!(warnings(&SkirtMeasurements::default()).is_empty());
    let short = SkirtMeasurements {
        length: 250.0,
        hip_depth: 180.0,
        ..Default::default()
    };
    assert_eq!(warnings(&short)[0].0, "length");
}

#[test]
fn tight_skirt_commands_are_unchanged_by_the_a_line_split() {
    // 型を分ける前に pattern-script で書き出したコマンド列と 1 バイトも違わない（製図済みのファイルとの互換）
    use crate::{emit, script_json};
    let m = SkirtMeasurements::default();
    let got = script_json(&emit(
        &params(&m, Some("9")),
        &tight_skirt(&m).unwrap(),
        None,
    ));
    assert_eq!(
        got.trim_end(),
        include_str!("../tests/golden/tight-skirt-9.json").trim_end()
    );
    let m = SkirtMeasurements {
        waist: 700.0,
        hip: 1000.0,
        side_curve_adj: 2.0,
        waist_curve_adj: -5.0,
        ..SkirtMeasurements::default()
    };
    let got = script_json(&emit(
        &params(&m, None),
        &tight_skirt(&m).unwrap(),
        Some("IPAGothic"),
    ));
    assert_eq!(
        got.trim_end(),
        include_str!("../tests/golden/tight-skirt-custom.json").trim_end()
    );
}

#[test]
fn too_short_a_skirt_has_no_grain_line_and_is_refused() {
    let m = SkirtMeasurements {
        length: 349.0,
        ..SkirtMeasurements::default()
    };
    assert_eq!(validate(&m).unwrap_err().0, "length");
    let ok = SkirtMeasurements {
        length: 350.0,
        ..SkirtMeasurements::default()
    };
    assert!(validate(&ok).is_ok());
}

#[test]
fn darts_shorten_with_short_hip_depth() {
    let tips = |m: &SkirtMeasurements, ps: &[Piece]| -> Vec<(String, f64, f64)> {
        ps.iter()
            .flat_map(|p| {
                p.paths
                    .iter()
                    .filter(|q| q.role == Role::Dart)
                    .map(move |q| {
                        let c = crate::geom::control_points(q);
                        (p.name.clone(), c[0].1 - c[1].1, c[1].1)
                    })
            })
            .map(|(n, len, y)| (n, len, y - (m.length - m.hip_depth)))
            .collect()
    };
    let adult = SkirtMeasurements::default();
    let lens: Vec<f64> = tips(&adult, &tight_skirt(&adult).unwrap())
        .iter()
        .map(|t| (t.1 * 10.0).round() / 10.0)
        .collect();
    assert_eq!(lens, vec![80.0, 90.0, 115.0, 130.0]);
    let kid = SkirtMeasurements {
        waist: 480.0,
        hip: 560.0,
        hip_depth: 120.0,
        length: 350.0,
        ..Default::default()
    };
    let shell = tips(&kid, &tight_skirt(&kid).unwrap());
    let lining = tips(&kid, &skirt_linings(&kid, None));
    assert_eq!(shell.len(), 4);
    for t in shell.iter().chain(lining.iter()) {
        assert!(t.2 > 20.0, "{t:?}");
    }
    let sl: Vec<f64> = shell.iter().map(|t| t.1).collect();
    let ll: Vec<f64> = lining.iter().map(|t| t.1).collect();
    assert_eq!(sl, ll);
}

/// 縫い代は 30 mm、裾の折り代は 150 mm まで（仮の決め K-13）。
#[test]
fn allowances_have_upper_bounds() {
    let ok = SkirtMeasurements {
        seam_allowance: 30.0,
        hem_allowance: 150.0,
        ..Default::default()
    };
    assert!(validate(&ok).is_ok());
    let e = validate(&SkirtMeasurements {
        hem_allowance: 151.0,
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(e.0, "hem_allowance");
    assert_eq!(
        e.1,
        "裾の折り代は縫い代（10 mm）以上 150 mm 以下にしてください"
    );
    let e = validate(&SkirtMeasurements {
        seam_allowance: 31.0,
        hem_allowance: 40.0,
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(
        e,
        (
            "seam_allowance".into(),
            "縫い代は 30 mm 以下にしてください".into()
        )
    );
}

/// 短いベルトでも地の目線が消えない（208: ウエスト 5.7 cm 前後で長さが 0 になり用尺が止まった）。
#[test]
fn short_waistband_keeps_its_grain_line() {
    let grain = |l: f64| {
        let p = waistband_piece(Expr::mm(l), Expr::mm(60.0), Expr::mm(0.0));
        let g = p.paths.iter().find(|q| q.role == Role::Grain).unwrap();
        let v = pts(g);
        (v[0].x.value, v[1].x.value)
    };
    // 20 cm 以上は今までどおり両端から 5 cm
    assert_eq!(grain(200.0), (50.0, 150.0));
    assert_eq!(grain(670.0), (50.0, 620.0));
    for l in (40..200).map(f64::from) {
        let (a, b) = grain(l);
        assert!(a > 0.0 && b < l && (b - a - l / 2.0).abs() < 1e-9, "{l}");
    }
}

/// 209（V-14）: 体の寸法とベルト幅の範囲。プラグイン版の文は mm のまま（ブラウザ版は出口で cm に直す）。
#[test]
fn body_measurements_have_ranges() {
    let bad = |f: &dyn Fn(&mut SkirtMeasurements)| {
        let mut m = SkirtMeasurements::default();
        f(&mut m);
        validate(&m).unwrap_err()
    };
    let e = |k: &str, r: &str| (k.to_string(), r.to_string());
    let waist = e("waist", "ウエストは 400〜1500 mm にしてください");
    assert_eq!(bad(&|m| m.waist = 0.01), waist);
    assert_eq!(bad(&|m| m.waist = 399.9), waist);
    let hip = e("hip", "ヒップは 500〜2000 mm にしてください");
    assert_eq!(bad(&|m| m.hip = 2000.1), hip);
    let depth = e("hip_depth", "腰丈は 80〜300 mm にしてください");
    assert_eq!(bad(&|m| m.hip_depth = 79.9), depth);
    assert_eq!(bad(&|m| m.hip_depth = 300.1), depth);
    let ease = e("hip_ease", "ヒップゆとりは 300 mm 以下にしてください");
    assert_eq!(bad(&|m| m.hip_ease = 300.1), ease);
    let belt = e("belt_width", "ベルト幅は 10〜100 mm にしてください");
    assert_eq!(bad(&|m| m.belt_width = 9.9), belt);
    assert_eq!(bad(&|m| m.belt_width = 100.1), belt);
    // 端の値と、プラグイン版の号の表（7・9・11 号）は通る
    let mut m = SkirtMeasurements {
        waist: 400.0,
        hip: 500.0,
        hip_depth: 80.0,
        belt_width: 10.0,
        ..Default::default()
    };
    assert_eq!(validate(&m), Ok(()));
    for (_, w, h) in SIZES {
        (m.waist, m.hip) = (w, h);
        assert_eq!(validate(&m), Ok(()));
    }
}
