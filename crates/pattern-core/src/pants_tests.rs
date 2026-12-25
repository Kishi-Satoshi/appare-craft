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

fn of(piece: &Piece, role: Role) -> Vec<&Path> {
    piece.paths.iter().filter(|p| p.role == role).collect()
}

fn poly_len(p: &[Pt]) -> f64 {
    p.windows(2)
        .map(|w| (w[1].x.value - w[0].x.value).hypot(w[1].y.value - w[0].y.value))
        .sum()
}

struct Num {
    h: f64,
    yc: f64,
    ef: f64,
}

fn num(m: &PantsMeasurements) -> Num {
    let hip = m.hip + m.hip_ease;
    let t = 0.10 * hip + 0.12 * m.crotch_depth;
    Num {
        h: hip / 4.0,
        yc: m.length - m.crotch_depth - m.crotch_ease,
        ef: 0.3 * t,
    }
}

#[test]
fn front_key_points_follow_the_formulas() {
    let m = PantsMeasurements::default();
    let n = num(&m);
    let p = pants(&m).unwrap();
    let front = &p[0];
    assert_eq!(front.name, "FrontPants");
    let dx = n.ef + 20.0;
    let st = of(front, Role::Stitch);
    assert_eq!(st.len(), 6);
    let fh = n.h - 10.0;
    let crease = (fh - n.ef) / 2.0;
    let hem = pts(st[0]);
    assert!(
        near(hem[0].x.value - dx, crease - 90.0, 1e-9)
            && near(hem[1].x.value - dx, crease + 90.0, 1e-9)
    );
    let out = pts(st[1]);
    assert_eq!(out.len(), 5);
    assert!(
        near(out[1].y.value, 0.55 * n.yc, 1e-9) && near(out[1].x.value - dx, crease + 100.0, 1e-9)
    );
    assert!(near(out[2].x.value - dx, fh, 1e-9) && near(out[2].y.value, 950.0 - 180.0, 1e-9));
    // ウエストの脇: つめ分 Rf = Fh − (W − 5) − 10、ダーツ min(0.4 Rf, 25)
    let w = (m.waist + m.waist_ease) / 4.0;
    let rf = fh - (w - 5.0) - 10.0;
    let df = (0.4 * rf).min(25.0);
    assert!(near(out[4].x.value - dx, fh - (rf - df), 1e-9) && near(out[4].y.value, 960.0, 1e-9));
    // 股ぐり: (0, yc + 2 ef) から股の点 (−ef, yc)
    let cr = pts(st[4]);
    assert_eq!(cr.len(), 4);
    assert!(near(cr[0].x.value - dx, 0.0, 1e-9) && near(cr[0].y.value, n.yc + 2.0 * n.ef, 1e-9));
    assert!(near(cr[3].x.value - dx, -n.ef, 1e-9) && near(cr[3].y.value, n.yc, 1e-9));
    assert!(near(cr[1].x.value - dx, 0.0, 1e-9));
    // 股の点は x ≥ 20
    assert!(near(cr[3].x.value, 20.0, 1e-9));
}

#[test]
fn outlines_close_and_allowance_base_starts_at_the_hem() {
    let m = PantsMeasurements::default();
    for piece in &pants(&m).unwrap()[..2] {
        for role in [Role::Stitch, Role::AllowanceBase] {
            let ps = of(piece, role);
            for i in 0..ps.len() {
                let a = xy(pts(ps[i]).last().unwrap());
                let b = xy(pts(ps[(i + 1) % ps.len()]).first().unwrap());
                assert!(
                    near(a.0, b.0, 1e-9) && near(a.1, b.1, 1e-9),
                    "{} {role:?} {i}",
                    piece.name
                );
            }
        }
        let ab = of(piece, Role::AllowanceBase);
        let hem = pts(ab[0]);
        assert!(near(hem[0].y.value, -20.0, 1e-9) && near(hem[1].y.value, -20.0, 1e-9));
        // 裾より下は外へ広がる（膝 → 裾 の向きを折り返す）
        let st_hem = pts(of(piece, Role::Stitch)[0]);
        assert!(hem[0].x.value < st_hem[0].x.value && hem[1].x.value > st_hem[1].x.value);
        assert!(piece.outside.1 < -20.0);
    }
}

#[test]
fn front_and_back_seams_are_close_in_length() {
    for (n, w, h) in SIZES {
        let m = PantsMeasurements {
            waist: w,
            hip: h,
            ..PantsMeasurements::default()
        };
        let p = pants(&m).unwrap();
        let seam = |i: usize, k: usize| poly_len(pts(of(&p[i], Role::Stitch)[k]));
        let inseam = seam(0, 5) - seam(1, 5);
        let outseam = seam(0, 1) - seam(1, 1);
        assert!(inseam.abs() <= 12.0, "{n}: inseam {inseam}");
        assert!(outseam.abs() <= 12.0, "{n}: outseam {outseam}");
    }
}

#[test]
fn dart_grain_notches_and_label() {
    let m = PantsMeasurements::default();
    let p = pants(&m).unwrap();
    for (i, piece) in p[..2].iter().enumerate() {
        let st = of(piece, Role::Stitch);
        let waist = pts(st[2]);
        let d = pts(of(piece, Role::Dart)[0]);
        // ダーツの中心はウエスト線の通過点、口の幅はダーツ幅
        assert!(near(d[1].x.value, waist[1].x.value, 1e-9));
        assert!(near(d[0].y.value, waist[1].y.value, 1e-9));
        let len = if i == 0 { 80.0 } else { 110.0 };
        assert!(near(waist[1].y.value - d[1].y.value, len, 1e-9));
        let g = pts(of(piece, Role::Grain)[0]);
        assert!(near(g[0].x.value, g[1].x.value, 1e-9) && near(g[0].y.value, 100.0, 1e-9));
        let l = &piece.labels[0];
        assert!(near(l.at.x.value, g[0].x.value + 50.0, 1e-9));
        assert!(l.at.y.value > g[1].y.value);
        let notches = of(piece, Role::Notch);
        assert_eq!(notches.len(), if i == 0 { 2 } else { 3 });
        for q in notches {
            let a = pts(q);
            assert!(near(poly_len(a), 5.0, 1e-9));
        }
    }
    assert_eq!(p[2].name, "Waistband");
}

#[test]
fn params_reference_the_size_table() {
    let m = PantsMeasurements::default();
    let ps = pants_params(&m, Some("9"));
    let get = |n: &str| ps.iter().find(|p| p.name == n).unwrap().expression_text();
    assert_eq!(get("waist"), "size9_waist");
    assert_eq!(get("hip"), "size9_hip");
    assert_eq!(get("crotch_depth"), "260 mm");
    assert_eq!(ps.len(), 6 + 12);
    for piece in pants(&m).unwrap() {
        for path in &piece.paths {
            for q in pts(path) {
                assert!(
                    q.x.text.len() < 2500 && q.y.text.len() < 2500,
                    "{}",
                    piece.name
                );
            }
        }
    }
}

#[test]
fn validation_rejects_each_condition() {
    let ok = PantsMeasurements::default();
    assert!(validate_pants(&ok).is_ok());
    let field = |m: PantsMeasurements| validate_pants(&m).unwrap_err().0;
    assert_eq!(
        field(PantsMeasurements {
            waist: 870.0,
            ..ok.clone()
        }),
        "waist"
    );
    assert_eq!(
        field(PantsMeasurements {
            crotch_depth: 220.0,
            ..ok.clone()
        }),
        "crotch_depth"
    );
    assert_eq!(
        field(PantsMeasurements {
            length: 320.0,
            ..ok.clone()
        }),
        "length"
    );
    for hw in [190.0, 1010.0] {
        assert_eq!(
            field(PantsMeasurements {
                hem_width: hw,
                ..ok.clone()
            }),
            "hem_width"
        );
    }
    assert_eq!(
        field(PantsMeasurements {
            seam_allowance: 21.0,
            ..ok.clone()
        }),
        "seam_allowance"
    );
    for ha in [10.0, 61.0] {
        assert_eq!(
            field(PantsMeasurements {
                hem_allowance: ha,
                ..ok.clone()
            }),
            "hem_allowance"
        );
    }
    assert_eq!(
        field(PantsMeasurements {
            hip: f64::NAN,
            ..ok.clone()
        }),
        "hip"
    );
    assert!(
        validate_pants(&PantsMeasurements {
            crotch_ease: 0.0,
            crotch_depth: 280.0,
            ..ok.clone()
        })
        .is_ok()
    );
    // 境界ちょうどは通る
    let v = Vars::new(&ok);
    let need = (2.0 * v.ef.value + 10.0).max(0.8 * v.eb.value);
    let cd = ok.hip_depth + need - ok.crotch_ease + 0.5;
    assert!(
        validate_pants(&PantsMeasurements {
            crotch_depth: cd,
            ..ok.clone()
        })
        .is_ok()
    );
    assert!(warnings_pants(&ok).is_empty(), "{:?}", warnings_pants(&ok));
}

#[test]
fn every_size_drafts() {
    for (_, w, h) in SIZES {
        pants(&PantsMeasurements {
            waist: w,
            hip: h,
            ..PantsMeasurements::default()
        })
        .unwrap();
    }
}

#[test]
fn shorts_and_culottes_draft_cleanly() {
    let base = PantsMeasurements::default();
    let over = base.crotch_depth + base.crotch_ease;
    for inseam in [50.0, 150.0, 300.0, 400.0] {
        for hem in [400.0, 600.0, 860.0, 1000.0] {
            let m = PantsMeasurements {
                length: over + inseam,
                hem_width: hem,
                hem_allowance: 30.0f64.min(inseam - 10.0),
                ..base.clone()
            };
            let Ok(p) = pants(&m) else {
                // 広がりすぎは裾幅の欄の Err
                assert_eq!(
                    validate_pants(&m).unwrap_err().0,
                    "hem_width",
                    "{inseam} {hem}"
                );
                assert!(flare_overhang(&m) > 0.25 * inseam);
                continue;
            };
            for piece in &p[..2] {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = crate::geom::contour(piece, role, crate::geom::PER);
                    assert!(
                        !crate::geom::self_intersects(&c),
                        "{inseam} {hem} {}",
                        piece.name
                    );
                }
                // 地の目線は下から上へ、長さ 1 cm 以上
                let g = pts(of(piece, Role::Grain)[0]);
                assert!(g[1].y.value - g[0].y.value > 10.0, "{inseam} {hem}");
            }
            // 裾が太ももより狭くない（警告が出ない）とき、前後の股下の長さがそろう
            if warnings_pants(&m).iter().all(|w| w.0 != "hem_width") {
                let seam = |i: usize, k: usize| poly_len(pts(of(&p[i], Role::Stitch)[k]));
                assert!((seam(0, 5) - seam(1, 5)).abs() <= 12.0, "{inseam} {hem}");
            }
        }
    }
    // 股下 15 cm で裾が狭いと警告
    let short = PantsMeasurements {
        length: over + 150.0,
        hem_width: 400.0,
        ..base.clone()
    };
    assert!(warnings_pants(&short).iter().any(|w| w.0 == "hem_width"));
    let ok = PantsMeasurements {
        hem_width: 600.0,
        ..short
    };
    assert!(warnings_pants(&ok).iter().all(|w| w.0 != "hem_width"));
}
