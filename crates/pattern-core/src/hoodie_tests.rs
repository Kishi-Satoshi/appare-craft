use super::*;

/// 婦人（号, ヒップ, 胸囲, 肩幅）・紳士・子どもの号の値（pattern-web の表と H-14・H-15 と同じ）。
fn rows() -> Vec<(String, TeeMeasurements, HoodieOptions)> {
    let mut out = Vec::new();
    for (n, h, b, sw) in [
        ("5", 840.0, 770.0, 370.0),
        ("9", 910.0, 830.0, 380.0),
        ("15", 1010.0, 920.0, 380.0),
    ] {
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            ..default_measurements()
        };
        out.push((n.to_string(), m, HoodieOptions::default()));
    }
    // 紳士: 胸囲, ヒップ, 肩幅, 背丈, 首回り
    for (n, b, h, sw, bl, nk) in [
        ("S", 860.0, 880.0, 410.0, 440.0, 370.0),
        ("XXL", 1020.0, 1040.0, 470.0, 480.0, 410.0),
    ] {
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            back_length: bl,
            neck: nk,
            bust_ease: 180.0,
            hip_ease: (b + 180.0 - h).max(100.0),
            below_waist: 250.0,
            sleeve_length: 630.0 + (b - 860.0) / 4.0,
            cuff_width: 270.0 + (b - 860.0) / 8.0,
            hood_height: 360.0,
            hood_width: 260.0,
            ..default_measurements()
        };
        out.push((n.to_string(), m, HoodieOptions::default()));
    }
    // 子ども: 身長, 胸囲, ヒップ, 肩幅, 背丈, 首回り, T シャツの丈
    for (n, b, h, sw, bl, nk, tl) in [
        (100.0, 520.0, 560.0, 260.0, 250.0, 270.0, 150.0),
        (130.0, 640.0, 700.0, 320.0, 300.0, 300.0, 180.0),
        (150.0, 740.0, 820.0, 360.0, 350.0, 320.0, 200.0),
    ] {
        let r5 = |x: f64| (x / 5.0).round() * 5.0;
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            back_length: bl,
            neck: nk,
            bust_ease: 120.0,
            hip_ease: (b + 120.0 - h).max(40.0),
            below_waist: tl + 40.0,
            neck_drop: 30.0,
            neck_widen: 0.0,
            armhole_drop: 10.0,
            sleeve_length: r5(3.4 * n),
            cuff_width: r5(0.3 * b).max(160.0),
            hood_height: r5(280.0 + 0.8 * (n - 100.0)),
            hood_width: r5(200.0 + 0.4 * (n - 100.0)),
            ..default_measurements()
        };
        let o = HoodieOptions {
            hem_rib: 40.0,
            cuff_rib: 40.0,
            ..HoodieOptions::default()
        };
        out.push((format!("k{n}"), m, o));
    }
    out
}

fn names(ps: &[Piece]) -> Vec<&str> {
    ps.iter().map(|p| p.name.as_str()).collect()
}

fn piece<'a>(ps: &'a [Piece], name: &str) -> &'a Piece {
    ps.iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("{name} がない"))
}

fn stitch_len(p: &Piece, i: usize) -> f64 {
    let q = p
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .nth(i)
        .unwrap();
    geom::length(&geom::sample(q, geom::PER))
}

fn bounds(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    geom::contour(p, role, geom::PER)
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
        })
}

#[test]
fn default_hoodie_has_hood_pocket_and_ribs() {
    let (m, o) = (default_measurements(), HoodieOptions::default());
    let (ps, info) = hoodie_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontTee",
            "BackTee",
            "TeeSleeve",
            "Hood",
            "KangarooPocket",
            "HemRib",
            "CuffRib"
        ]
    );
    assert!(warnings_hoodie(&m, &o).is_empty());
    for p in &ps {
        for role in [Role::Stitch, Role::AllowanceBase] {
            let c = geom::contour(p, role, geom::PER);
            assert!(!geom::self_intersects(&c), "{}", p.name);
        }
    }
    // 丈と袖丈はリブを含む（H-04）: 身頃の裾はウエストから 25 − 6 cm 下、袖は 60 − 6 cm。裾と袖口に折り代はない
    let back = piece(&ps, "BackTee");
    assert!((bounds(back, Role::Stitch).1 + 190.0).abs() < 1e-6);
    assert!((bounds(back, Role::AllowanceBase).1 + 190.0).abs() < 1e-6);
    let sl = bounds(piece(&ps, "TeeSleeve"), Role::Stitch);
    assert!((sl.3 - sl.1 - 540.0).abs() < 0.1, "{sl:?}");
    // リブ（H-05）: 裾は身頃の裾の一周 × 0.85、袖口は袖口の一周 × 0.8。幅は仕上がりの 2 倍
    // 裾のリブは脇ではぐ（H-20）: 前・後ろ同じ形の 2 枚（1 枚 = 裾の半周 × 0.85 を mm に丸める）、合印はまん中
    assert_eq!(
        info.hem_rib_length,
        2.0 * (info.hem_around / 2.0 * 0.85).round()
    );
    assert!((info.hem_rib_length - info.hem_around * 0.85).abs() <= 1.0);
    assert!((info.cuff_rib_length - 192.0).abs() < 1e-9);
    let hr = bounds(piece(&ps, "HemRib"), Role::Stitch);
    assert!((hr.2 - hr.0 - info.hem_rib_length / 2.0).abs() < 1e-6);
    assert!((hr.3 - hr.1 - 120.0).abs() < 1e-6);
    assert_eq!(crate::marker::cut_counts("HemRib"), (2, false));
    let mid: Vec<f64> = piece(&ps, "HemRib")
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(|q| geom::sample(q, geom::PER))
        .filter(|n| n[0].0 == n[1].0)
        .map(|n| n[0].0 - hr.0)
        .collect();
    assert_eq!(mid, [(hr.2 - hr.0) / 2.0; 2]);
    let cr = bounds(piece(&ps, "CuffRib"), Role::Stitch);
    assert!((cr.2 - cr.0 - 192.0).abs() < 1e-6 && (cr.3 - cr.1 - 120.0).abs() < 1e-6);
    // 身頃の裾の一周は前後の裾幅の和
    let fr = bounds(piece(&ps, "FrontTee"), Role::Stitch);
    assert!(info.hem_around <= 2.0 * (fr.2 - fr.0) + 1e-6);
    assert_eq!(info.zip_length, 0.0);
    assert_eq!(info.cord_length, 0.0);
}

/// フードの付け線は衿ぐりに合う（H-06）: 2 枚はぎは衿ぐりの半分、3 枚はぎは脇 + まちの半分。前あきでも同じ。
#[test]
fn hood_seam_matches_the_neckline_in_every_form() {
    for (name, m, o0) in rows() {
        for (zip, g) in [(0.0, 0.0), (1.0, 0.0), (0.0, 60.0), (1.0, 100.0)] {
            let o = HoodieOptions {
                front_zip: zip,
                hood_gusset: g,
                ..o0.clone()
            };
            let (ps, info) =
                hoodie_pieces(&m, &o).unwrap_or_else(|e| panic!("{name} {zip} {g}: {e:?}"));
            // 型紙から測る: フードの仕上がり線の 3 本目が付け線
            let base = stitch_len(piece(&ps, "Hood"), 2);
            assert!(
                (2.0 * base + g - info.neckline).abs() < 0.2,
                "{name} {zip} {g}: {base} {}",
                info.neckline
            );
            assert!((info.hood_base - info.neckline).abs() < 1e-9);
            // 衿ぐりも型紙から測る: 後ろは仕上がり線の 4 本目（左右）、前はかぶりが 4 本目、前あきが 2 本目（半分）
            let nb = stitch_len(
                piece(&ps, "BackTee"),
                if m.below_waist - o.hem_rib > 200.0 {
                    4
                } else {
                    3
                },
            );
            let nf = if zip >= 0.5 {
                2.0 * stitch_len(piece(&ps, "FrontHoodie"), 1)
            } else {
                stitch_len(
                    piece(&ps, "FrontTee"),
                    if m.below_waist - o.hem_rib > 200.0 {
                        4
                    } else {
                        3
                    },
                )
            };
            assert!(
                (nf + nb - info.neckline).abs() < 0.2,
                "{name} {zip} {g}: {nf} {nb} {}",
                info.neckline
            );
            assert!(warnings_hoodie(&m, &o).is_empty(), "{name} {zip} {g}");
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(!geom::self_intersects(&c), "{name} {zip} {g}: {}", p.name);
                }
            }
            // 上の列と下の列のパーツは重ならない（縫い代の元線の外枠）
            let bb: Vec<_> = ps.iter().map(|p| bounds(p, Role::AllowanceBase)).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a.2.min(b.2) - a.0.max(b.0) <= 0.0 || a.3.min(b.3) - a.1.max(b.1) <= 0.0,
                        "{name} {zip} {g}: {} と {}",
                        ps[i].name,
                        ps[j].name
                    );
                }
            }
        }
    }
}

/// 3 枚はぎ（H-07）: まちの長さは脇の後ろの線と同じ、フードの高さと奥行きはまちの半分だけ脇が小さくなる。
#[test]
fn gusset_hood_keeps_the_finished_height_and_depth() {
    let m = default_measurements();
    let two = hoodie_pieces(&m, &HoodieOptions::default()).unwrap().0;
    let o = HoodieOptions {
        hood_gusset: 80.0,
        ..HoodieOptions::default()
    };
    let (ps, info) = hoodie_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontTee",
            "BackTee",
            "TeeSleeve",
            "Hood",
            "HoodGusset",
            "KangarooPocket",
            "HemRib",
            "CuffRib"
        ]
    );
    let (a, b) = (
        bounds(piece(&two, "Hood"), Role::Stitch),
        bounds(piece(&ps, "Hood"), Role::Stitch),
    );
    assert!(
        ((a.3 - a.1) - (b.3 - b.1) - 40.0).abs() < 1.0,
        "{a:?} {b:?}"
    );
    assert!(
        ((a.2 - a.0) - (b.2 - b.0) - 40.0).abs() < 1.0,
        "{a:?} {b:?}"
    );
    let side = stitch_len(piece(&ps, "Hood"), 1);
    assert!((side - info.gusset_length).abs() < 1e-9);
    let gs = bounds(piece(&ps, "HoodGusset"), Role::Stitch);
    assert!((gs.2 - gs.0 - 80.0).abs() < 1e-6);
    assert!((gs.3 - gs.1 - side).abs() < 1e-6);
    // 前の端の折り代はまちにも付く（上の端）
    let ga = bounds(piece(&ps, "HoodGusset"), Role::AllowanceBase);
    assert!((ga.3 - gs.3 - (m.hem - m.seam_allowance)).abs() < 1e-6);
    assert!((ga.1 - gs.1).abs() < 1e-9);
    // まちの幅は 0 か 6〜10 cm
    for g in [30.0, 59.0, 101.0, -10.0, f64::NAN] {
        let e = hoodie_pieces(
            &m,
            &HoodieOptions {
                hood_gusset: g,
                ..HoodieOptions::default()
            },
        )
        .unwrap_err();
        assert_eq!(e.0, "hood_gusset", "{g}");
    }
}

/// 前あきのファスナー（H-08）: 前身頃は前中心で分けた半分（左右 2 枚）、ポケットも半分。ファスナーは裾のリブの下から衿ぐりまで。
#[test]
fn zip_front_is_half_of_the_pullover_front() {
    let m = default_measurements();
    let full = hoodie_pieces(&m, &HoodieOptions::default()).unwrap();
    let o = HoodieOptions {
        front_zip: 1.0,
        ..HoodieOptions::default()
    };
    let (ps, info) = hoodie_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontHoodie",
            "BackTee",
            "TeeSleeve",
            "Hood",
            "KangarooHalf",
            "HemRibBack",
            "HemRibFront",
            "CuffRib"
        ]
    );
    let (a, b) = (
        bounds(piece(&full.0, "FrontTee"), Role::Stitch),
        bounds(piece(&ps, "FrontHoodie"), Role::Stitch),
    );
    assert!(b.0.abs() < 1e-9 && (b.2 - a.2).abs() < 1e-6, "{a:?} {b:?}");
    assert!((b.1 - a.1).abs() < 1e-9 && (b.3 - a.3).abs() < 1e-9);
    // 前中心の辺は縦の直線（仕上がり線の 1 本目）
    let cf = geom::sample(
        piece(&ps, "FrontHoodie")
            .paths
            .iter()
            .find(|q| q.role == Role::Stitch)
            .unwrap(),
        geom::PER,
    );
    assert!(cf.iter().all(|q| q.0.abs() < 1e-9));
    let cf_len = geom::length(&cf);
    assert!((info.zip_length - (cf_len + 60.0)).abs() < 1e-9);
    // 衿ぐりは、かぶりの前身頃の半分と同じ長さ（0.5 mm 以内）
    assert!((info.neckline - full.1.neckline).abs() < 1.0);
    // 袖ぐりと脇は同じ線（長さが同じ）
    for (i, j) in [(3, 5), (4, 6)] {
        let (x, y) = (
            stitch_len(piece(&ps, "FrontHoodie"), i),
            stitch_len(piece(&full.0, "FrontTee"), j),
        );
        assert!((x - y).abs() < 1e-6, "{i} {j}: {x} {y}");
    }
    // ポケットは半分
    let (pa, pb) = (
        bounds(piece(&full.0, "KangarooPocket"), Role::Stitch),
        bounds(piece(&ps, "KangarooHalf"), Role::Stitch),
    );
    assert!(((pa.2 - pa.0) / 2.0 - (pb.2 - pb.0)).abs() < 1e-6);
    assert!(((pa.3 - pa.1) - (pb.3 - pb.1)).abs() < 1e-6);
    // 裾のリブは脇ではぐ後ろ 1 枚 + 前 2 枚（H-20。後ろはかぶりの 1 枚と同じ、前はその半分を mm に丸める）
    let (rb, rf) = (
        bounds(piece(&ps, "HemRibBack"), Role::Stitch),
        bounds(piece(&ps, "HemRibFront"), Role::Stitch),
    );
    assert_eq!(rb.2 - rb.0, full.1.hem_rib_length / 2.0);
    assert_eq!(rf.2 - rf.0, (info.hem_around / 4.0 * 0.85).round());
    assert_eq!(info.hem_rib_length, rb.2 - rb.0 + 2.0 * (rf.2 - rf.0));
    assert!((info.hem_rib_length - full.1.hem_rib_length).abs() <= 1.0);
    assert!(rf.0 > rb.2 + 2.0 * m.seam_allowance);
}

/// 前のポケット（H-09）: 幅は裾幅の 0.6 倍、深さは身頃の丈の 0.3 倍（22 cm まで）。印は前身頃の中にあり、切ると印もパーツもない。
#[test]
fn kangaroo_pocket_fits_the_front_in_every_size() {
    for (name, m, o) in rows() {
        let (ps, info) = hoodie_pieces(&m, &o).unwrap();
        let front = piece(&ps, "FrontTee");
        let fb = bounds(front, Role::Stitch);
        let pk = bounds(piece(&ps, "KangarooPocket"), Role::Stitch);
        let (w, h) = (pk.2 - pk.0, pk.3 - pk.1);
        assert!(
            (w - (0.6 * info.hem_around / 2.0).round()).abs() < 1e-6,
            "{name}"
        );
        assert!((100.0..=220.0).contains(&h), "{name}: {h}");
        let marks: Vec<_> = front
            .paths
            .iter()
            .filter(|q| q.role == Role::Notch)
            .collect();
        // 最後の 4 本がポケットの印（下の両端・上の角）
        for q in &marks[marks.len() - 4..] {
            for p in geom::control_points(q) {
                assert!(p.0.abs() <= w / 2.0 + 1e-6, "{name}");
                assert!(p.1 >= fb.1 - 1e-6 && p.1 <= fb.1 + h + 1e-6, "{name}");
                assert!(p.0 > fb.0 && p.0 < fb.2, "{name}");
            }
        }
        let off = HoodieOptions {
            kangaroo: 0.0,
            ..o.clone()
        };
        let (qs, _) = hoodie_pieces(&m, &off).unwrap();
        assert!(!names(&qs).iter().any(|n| n.starts_with("Kangaroo")));
        let n0 = piece(&qs, "FrontTee").paths.len();
        assert_eq!(front.paths.len(), n0 + 4, "{name}");
    }
}

/// フードのひも（H-12・H-13）: 大人だけ。子どもの大きさでは印を付けずに注意を出す。
#[test]
fn hood_cord_is_for_adult_sizes_only() {
    let cord = |o: &HoodieOptions| HoodieOptions {
        hood_cord: 1.0,
        ..o.clone()
    };
    for (name, m, o) in rows() {
        let o = cord(&o);
        let (ps, info) = hoodie_pieces(&m, &o).unwrap();
        let hood = piece(&ps, "Hood");
        let eyelet = hood.labels.iter().any(|l| l.text_en == "EYELET");
        let kid = name.starts_with('k');
        assert_eq!(eyelet, !kid, "{name}");
        assert_eq!(info.cord_length > 0.0, !kid, "{name}");
        let w = warnings_hoodie(&m, &o);
        assert_eq!(w.iter().any(|x| x.0 == "hood_cord"), kid, "{name}: {w:?}");
        if !kid {
            // 顔まわり + 両側 25 cm ずつ
            let want = 2.0 * (m.hood_height - EYELET_UP) + 2.0 * CORD_TAIL;
            assert!((info.cord_length - want).abs() <= 5.0, "{name}");
            // 穴の印は前端の折り代の中（折り山から折り代の半分）
            let hb = bounds(hood, Role::Stitch);
            let cross: Vec<_> = hood.paths[hood.paths.len() - 2..]
                .iter()
                .flat_map(geom::control_points)
                .collect();
            let hx = m.hem - m.seam_allowance;
            assert!(
                cross.iter().all(|p| p.0 > hb.0 && p.0 < hb.0 + hx),
                "{name}"
            );
        }
    }
    // 子どもの大きさの境: 婦人 5 号（胸囲 77・背丈 38）は大人、胸囲 75.9 や背丈 35.9 は子ども
    let m = default_measurements();
    assert!(!child_sized(&TeeMeasurements {
        bust: 770.0,
        ..m.clone()
    }));
    assert!(child_sized(&TeeMeasurements {
        bust: 759.0,
        ..m.clone()
    }));
    assert!(child_sized(&TeeMeasurements {
        back_length: 359.0,
        ..m.clone()
    }));
    // ひもを通すには前端の折り代が縫い代 + 1.5 cm 要る（子どもの大きさでは、ひもを付けないので止めない）
    let thin = TeeMeasurements { hem: 20.0, ..m };
    let e = hoodie_pieces(&thin, &cord(&HoodieOptions::default())).unwrap_err();
    assert_eq!(e.0, "hem");
    assert!(hoodie_pieces(&thin, &HoodieOptions::default()).is_ok());
}

#[test]
fn out_of_range_values_name_their_field() {
    let (m, o) = (default_measurements(), HoodieOptions::default());
    let bad_m: [(&str, TeeMeasurements); 8] = [
        (
            "bust_ease",
            TeeMeasurements {
                bust_ease: 30.0,
                ..m.clone()
            },
        ),
        (
            "bust_ease",
            TeeMeasurements {
                bust_ease: 310.0,
                ..m.clone()
            },
        ),
        (
            "hip_ease",
            TeeMeasurements {
                hip_ease: -10.0,
                ..m.clone()
            },
        ),
        // 丈はリブを含む: 既定のリブ 6 cm では 16〜56 cm
        (
            "below_waist",
            TeeMeasurements {
                below_waist: 150.0,
                ..m.clone()
            },
        ),
        (
            "below_waist",
            TeeMeasurements {
                below_waist: 570.0,
                ..m.clone()
            },
        ),
        (
            "sleeve_length",
            TeeMeasurements {
                sleeve_length: 170.0,
                ..m.clone()
            },
        ),
        (
            "hem",
            TeeMeasurements {
                hem: 5.0,
                ..m.clone()
            },
        ),
        (
            "hood_width",
            TeeMeasurements {
                hood_width: 190.0,
                ..m.clone()
            },
        ),
    ];
    for (f, x) in bad_m {
        assert_eq!(hoodie_pieces(&x, &o).unwrap_err().0, f);
    }
    let bad_o: [(&str, HoodieOptions); 6] = [
        (
            "hem_rib",
            HoodieOptions {
                hem_rib: 20.0,
                ..o.clone()
            },
        ),
        (
            "cuff_rib",
            HoodieOptions {
                cuff_rib: 110.0,
                ..o.clone()
            },
        ),
        (
            "hem_ratio",
            HoodieOptions {
                hem_ratio: 0.6,
                ..o.clone()
            },
        ),
        (
            "cuff_ratio",
            HoodieOptions {
                cuff_ratio: 1.1,
                ..o.clone()
            },
        ),
        (
            "front_zip",
            HoodieOptions {
                front_zip: 2.0,
                ..o.clone()
            },
        ),
        (
            "kangaroo",
            HoodieOptions {
                kangaroo: f64::NAN,
                ..o.clone()
            },
        ),
    ];
    for (f, x) in bad_o {
        assert_eq!(hoodie_pieces(&m, &x).unwrap_err().0, f);
    }
    // ゆとりは T シャツより広い範囲（T シャツは 15 cm まで）
    let wide = TeeMeasurements {
        bust_ease: 300.0,
        hip_ease: 300.0,
        ..m.clone()
    };
    assert!(hoodie_pieces(&wide, &o).is_ok());
    assert!(crate::tee::validate_tee(&wide).is_err());
    // 丈の文は、リブを含む範囲を書く
    let e = hoodie_pieces(
        &TeeMeasurements {
            below_waist: 150.0,
            ..m.clone()
        },
        &o,
    )
    .unwrap_err();
    assert!(e.1.contains("16.0〜56.0 cm"), "{}", e.1);
    // 浅いフードは、3 枚はぎで足りなくなる奥行きを知らせる
    let shallow = TeeMeasurements {
        hood_width: 200.0,
        neck_drop: 80.0,
        ..m
    };
    let e = hoodie_pieces(
        &shallow,
        &HoodieOptions {
            hood_gusset: 100.0,
            ..o
        },
    )
    .unwrap_err();
    assert_eq!(e.0, "hood_width");
}

/// T シャツの製図は変わらない: 検査を分けても、`tee_pieces` は検査のあと同じ形を作る。
#[test]
fn tee_pieces_still_validates_before_building() {
    let m = TeeMeasurements::default();
    assert_eq!(
        crate::tee::tee_pieces(&m).unwrap(),
        crate::tee::tee_build(&m).unwrap()
    );
    let bad = TeeMeasurements {
        bust_ease: 160.0,
        ..m
    };
    assert_eq!(crate::tee::tee_pieces(&bad).unwrap_err().0, "bust_ease");
}

/// 落とした肩（仮の決め H-17〜H-19）: ビッグシルエット（ゆとり 28 cm・肩 6 cm、子どもは 20 cm・2 cm・袖ぐりを下げる量 0）がどの号でも作れ、
/// 袖山と袖ぐりが合い、線が交わらない。
#[test]
fn drop_shoulder_big_silhouette_on_every_row() {
    for (name, m, o) in rows() {
        let kid = child_sized(&m);
        let big = TeeMeasurements {
            bust_ease: if kid { 200.0 } else { 280.0 },
            shoulder_drop: if kid { 20.0 } else { 60.0 },
            armhole_drop: if kid { 0.0 } else { m.armhole_drop },
            ..m.clone()
        };
        for zip in [0.0, 1.0] {
            let o = HoodieOptions {
                front_zip: zip,
                ..o.clone()
            };
            let (ps, info) = hoodie_pieces(&big, &o).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let (_, base) = hoodie_pieces(
                &TeeMeasurements {
                    shoulder_drop: 0.0,
                    ..big.clone()
                },
                &o,
            )
            .unwrap();
            let t = info.tee;
            assert!((t.cap_front - t.armhole_front).abs() < 0.5, "{name} {t:?}");
            assert!((t.cap_back - t.armhole_back).abs() < 0.5, "{name} {t:?}");
            assert!(
                t.cap_height < base.tee.cap_height - 0.8 * big.shoulder_drop,
                "{name} {t:?}"
            );
            // 衿ぐり・フード・裾のリブ・ファスナーは変わらない
            assert_eq!(
                (
                    info.neckline,
                    info.hood_base,
                    info.hem_rib_length,
                    info.zip_length
                ),
                (
                    base.neckline,
                    base.hood_base,
                    base.hem_rib_length,
                    base.zip_length
                ),
                "{name}"
            );
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(!geom::self_intersects(&c), "{name} {}", p.name);
                }
            }
        }
    }
}

#[test]
fn drop_shoulder_errors_are_japanese_and_name_the_field() {
    let m = default_measurements();
    let o = HoodieOptions::default();
    let err = |m: TeeMeasurements| hoodie_pieces(&m, &o).unwrap_err();
    // 既定のゆとり 16 cm では 4.9 cm まで
    let e = err(TeeMeasurements {
        shoulder_drop: 60.0,
        ..m.clone()
    });
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("4.9 cm まで"), "{e:?}");
    hoodie_pieces(
        &TeeMeasurements {
            shoulder_drop: 49.0,
            ..m.clone()
        },
        &o,
    )
    .unwrap();
    for bad in [-5.0, 100.5, f64::NAN] {
        let e = err(TeeMeasurements {
            shoulder_drop: bad,
            bust_ease: 300.0,
            ..m.clone()
        });
        assert_eq!(e.0, "shoulder_drop");
        assert!(e.1.contains("0〜10 cm"), "{e:?}");
    }
    // ラグランの値が送られても、パーカーはセットイン袖なので落とせる
    hoodie_pieces(
        &TeeMeasurements {
            raglan: 1.0,
            shoulder_drop: 40.0,
            ..m
        },
        &o,
    )
    .unwrap();
}

/// 裾のリブは脇ではぐ（H-20）: どの号・かぶりと前あきでも、地の目が幅の向きのリブ（裾・袖口）は
/// 二つ折りの 150 cm 幅（使える幅 74 cm、縫い代込み）に入り、互いに重ならない。1 本のままでは大人の号は入らなかった。
#[test]
fn hem_rib_is_split_at_the_sides_and_fits_folded_150() {
    let usable = crate::marker::usable_width(1500.0) / 2.0;
    assert_eq!(usable, 740.0);
    for (name, m, o) in rows() {
        for zip in [0.0, 1.0] {
            let o2 = HoodieOptions {
                front_zip: zip,
                ..o.clone()
            };
            let (ps, info) = hoodie_pieces(&m, &o2).unwrap();
            let ribs: Vec<&Piece> = ps.iter().filter(|p| p.name.contains("Rib")).collect();
            let want: &[&str] = if zip >= 0.5 {
                &["HemRibBack", "HemRibFront", "CuffRib"]
            } else {
                &["HemRib", "CuffRib"]
            };
            assert_eq!(
                ribs.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
                want,
                "{name}"
            );
            let mut total = 0.0;
            let mut boxes = Vec::new();
            for p in &ribs {
                let b = bounds(p, Role::AllowanceBase);
                let s = m.seam_allowance;
                assert!(b.2 - b.0 + 2.0 * s <= usable, "{name} {}", p.name);
                boxes.push((b.0 - s, b.1 - s, b.2 + s, b.3 + s));
                if p.name.starts_with("HemRib") {
                    total += (b.2 - b.0) * f64::from(crate::marker::cut_counts(&p.name).0);
                }
            }
            assert_eq!(total, info.hem_rib_length, "{name}");
            assert!(
                (total - info.hem_around * o2.hem_ratio).abs() <= 1.5,
                "{name}"
            );
            for i in 0..boxes.len() {
                for j in 0..i {
                    let (a, b) = (boxes[i], boxes[j]);
                    assert!(
                        a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1,
                        "{name}: {} / {}",
                        ribs[i].name,
                        ribs[j].name
                    );
                }
            }
            // 1 本のままの長さ（縫い代込み）は、大人の号では使える幅を超える
            if m.bust >= 760.0 {
                assert!(
                    info.hem_rib_length + 2.0 * m.seam_allowance > usable,
                    "{name}"
                );
            }
        }
    }
}

fn stitch_paths(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn path_len(q: &Path) -> f64 {
    geom::length(&geom::sample(q, geom::PER))
}

/// ラグラン袖（H-21〜H-23）: どの号でも、かぶり・前あき・3 枚はぎ・ポケットなしの組み合わせで作れ、ラグラン線
/// （袖ぐりの下の部分とラグラン線のそれぞれ）が身頃と袖で 0.05 mm より近く合い、フードの付け線は
/// 型紙から測った衿ぐり（前身頃 + 袖の前 + 袖の後ろ + 後ろ身頃）に合い、パーツが交わらず重ならない。
#[test]
fn raglan_seams_and_hood_match_in_every_row_and_form() {
    for (name, m, o0) in rows() {
        for (zip, g, k) in [
            (0.0, 0.0, 1.0),
            (1.0, 0.0, 1.0),
            (0.0, 60.0, 0.0),
            (1.0, 100.0, 1.0),
            (1.0, 80.0, 0.0),
        ] {
            let o = HoodieOptions {
                front_zip: zip,
                hood_gusset: g,
                kangaroo: k,
                raglan: 1.0,
                ..o0.clone()
            };
            let what = format!("{name} zip{zip} g{g} k{k}");
            let (ps, info) = hoodie_pieces(&m, &o).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let off = HoodieOptions {
                raglan: 0.0,
                ..o.clone()
            };
            let (ps0, info0) = hoodie_pieces(&m, &off).unwrap();
            // パーツの名前と並びは、ふつうの袖と同じ
            assert_eq!(names(&ps), names(&ps0), "{what}");
            assert!(warnings_hoodie(&m, &o).is_empty(), "{what}");
            // ラグラン線: まとめの長さ
            for (a, b) in [
                (info.raglan_front, info.raglan_sleeve_front),
                (info.raglan_back, info.raglan_sleeve_back),
            ] {
                assert!(a > 100.0 && (a - b).abs() < 0.05, "{what}: {a} {b}");
            }
            assert_eq!(info0.raglan_front, 0.0);
            // 型紙から 1 本ずつ測る。身頃の仕上がり線の終わりは …、衿ぐり、ラグラン線、袖ぐりの下、脇（1〜2 本）、裾
            let front = &ps[0];
            assert_eq!(
                front.name,
                if zip >= 0.5 {
                    "FrontHoodie"
                } else {
                    "FrontTee"
                }
            );
            let (fs, bs, ss) = (
                stitch_paths(front),
                stitch_paths(piece(&ps, "BackTee")),
                stitch_paths(piece(&ps, "TeeSleeve")),
            );
            let tail = if m.below_waist - o.hem_rib > 200.0 {
                3
            } else {
                2
            };
            let (fi, bi) = (fs.len() - tail - 2, bs.len() - tail - 2);
            assert_eq!(ss.len(), 11, "{what}");
            for (body, sleeve, label) in [
                (fs[fi], ss[7], "前のラグラン線"),
                (fs[fi + 1], ss[8], "前の袖ぐりの下"),
                (bs[bi], ss[2], "後ろのラグラン線"),
                (bs[bi + 1], ss[1], "後ろの袖ぐりの下"),
            ] {
                let (x, y) = (path_len(body), path_len(sleeve));
                assert!((x - y).abs() < 0.05, "{what} {label}: {x} {y}");
            }
            // 前あきの前身頃のラグラン線は、かぶりの前身頃（tee_build）の右のラグラン線と同じ点
            if zip >= 0.5 {
                let pull = HoodieOptions {
                    front_zip: 0.0,
                    ..o.clone()
                };
                let (pp, _) = hoodie_pieces(&m, &pull).unwrap();
                let ps_ = stitch_paths(&pp[0]);
                let pi = ps_.len() - tail - 2;
                for d in 0..2 {
                    assert_eq!(
                        geom::control_points(fs[fi + d]),
                        geom::control_points(ps_[pi + d]),
                        "{what}"
                    );
                }
            }
            // 衿ぐり: 前身頃（かぶりは左右、前あきは半分）+ 袖の前・後ろ（左右）+ 後ろ身頃
            let nf = if zip >= 0.5 {
                2.0 * path_len(fs[1])
            } else {
                path_len(fs[fi - 1])
            };
            let around = nf + 2.0 * (path_len(ss[3]) + path_len(ss[6])) + path_len(bs[bi - 1]);
            assert!(
                (around - info.neckline).abs() < 0.05,
                "{what}: {around} {}",
                info.neckline
            );
            assert!((info.hood_base - info.neckline).abs() < 1e-9, "{what}");
            let base = stitch_len(piece(&ps, "Hood"), 2);
            assert!(
                (2.0 * base + g - info.neckline).abs() < 0.2,
                "{what}: {base}"
            );
            // 衿ぐりは、ふつうの袖の衿ぐり（同じ線を切り分けたもの）とほぼ同じ長さ
            assert!((info.neckline - info0.neckline).abs() < 3.0, "{what}");
            // フードの付け線の合印: ふつうの袖は肩の 1 本、ラグラン袖は前のラグラン線・肩のダーツ・後ろのラグラン線
            // （3 枚はぎで後ろのラグラン線がまちにかかるときは 2 本）
            let marks = |ps: &[Piece]| {
                piece(ps, "Hood")
                    .paths
                    .iter()
                    .filter(|q| q.role == Role::Notch)
                    .count()
            };
            let extra = marks(&ps) - marks(&ps0);
            assert!(extra == 2 || (g > 0.0 && extra == 1), "{what}: {extra}");
            if g == 0.0 {
                assert_eq!(extra, 2, "{what}");
            }
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(!geom::self_intersects(&c), "{what}: {}", p.name);
                    assert!(geom::signed_area(&c).abs() > 100.0, "{what}: {}", p.name);
                }
            }
            let bb: Vec<_> = ps.iter().map(|p| bounds(p, Role::AllowanceBase)).collect();
            for i in 0..bb.len() {
                for j in i + 1..bb.len() {
                    let (a, b) = (bb[i], bb[j]);
                    assert!(
                        a.2.min(b.2) - a.0.max(b.0) <= 0.0 || a.3.min(b.3) - a.1.max(b.1) <= 0.0,
                        "{what}: {} と {}",
                        ps[i].name,
                        ps[j].name
                    );
                }
            }
            // 裄丈・リブ・ファスナーは、ふつうの袖と同じ
            assert_eq!(info.yuki, info0.yuki);
            assert_eq!(info.hem_rib_length, info0.hem_rib_length);
            assert_eq!(info.zip_length, info0.zip_length);
        }
    }
}

/// ラグラン袖の既定の形（H-21・H-22）: 後ろ身頃と袖は T シャツのラグラン（tee_build）そのまま、前あきの前身頃は
/// かぶりの前身頃の右半分（前中心がまっすぐ）。裄丈は 後ろ中心 → 首の横 → 肩先 → 袖口。
#[test]
fn raglan_hoodie_reuses_the_fitted_tee_raglan() {
    let m = default_measurements();
    let o = HoodieOptions {
        raglan: 1.0,
        ..HoodieOptions::default()
    };
    let (ps, info) = hoodie_pieces(&m, &o).unwrap();
    let b = body_measurements(&m, &o);
    assert_eq!(b.raglan, 1.0);
    let (tp, _) = tee::tee_build(&b).unwrap();
    assert_eq!(ps[1], tp[1]);
    assert_eq!(ps[2], tp[2]);
    assert!(ps[2].labels[0].text_ja.contains("ラグラン袖"));
    assert!((700.0..800.0).contains(&info.yuki), "{}", info.yuki);
    let zip = HoodieOptions {
        front_zip: 1.0,
        ..o.clone()
    };
    let (zs, zi) = hoodie_pieces(&m, &zip).unwrap();
    let (x0, _, x1, y1) = bounds(&zs[0], Role::Stitch);
    let (px0, _, px1, py1) = bounds(&ps[0], Role::Stitch);
    assert!(x0.abs() < 1e-9 && (x1 - px1).abs() < 1e-6 && (px0 + px1).abs() < 1e-6);
    // ラグランの前身頃は首の横まで届かない（その先の衿ぐりは袖の上）
    assert!((y1 - py1).abs() < 1e-6);
    let (_, _, _, y_set) = bounds(
        &hoodie_pieces(
            &m,
            &HoodieOptions {
                front_zip: 1.0,
                ..HoodieOptions::default()
            },
        )
        .unwrap()
        .0[0],
        Role::Stitch,
    );
    assert!(y1 < y_set - 10.0, "{y1} {y_set}");
    assert!(
        (zi.neckline - info.neckline).abs() < 1.0,
        "{} {}",
        zi.neckline,
        info.neckline
    );
    assert!(zi.zip_length > 400.0);
}

/// ラグラン袖と「肩を落とす量」は一緒に使えない（H-24）。欄の名前はパーカーのもの。
#[test]
fn raglan_rejects_drop_shoulder_and_bad_flag() {
    let o = HoodieOptions {
        raglan: 1.0,
        ..HoodieOptions::default()
    };
    let m = TeeMeasurements {
        shoulder_drop: 30.0,
        bust_ease: 280.0,
        ..default_measurements()
    };
    let e = hoodie_pieces(&m, &o).unwrap_err();
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("ラグラン袖では使えません"), "{e:?}");
    let bad = HoodieOptions {
        raglan: 2.0,
        ..HoodieOptions::default()
    };
    let e = hoodie_pieces(&default_measurements(), &bad).unwrap_err();
    assert_eq!(e.0, "hoodie_raglan");
    // ラグラン線が袖下より下になる形は、パーカーの欄の名前で断る
    let short = TeeMeasurements {
        sleeve_length: 200.0,
        ..default_measurements()
    };
    if let Err(e) = hoodie_pieces(&short, &o) {
        assert_ne!(e.0, "raglan", "{e:?}");
    }
}
