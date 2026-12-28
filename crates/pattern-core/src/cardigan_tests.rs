use super::*;

/// 婦人・紳士・子どもの号の値（pattern-web の表と D-15・D-16 と同じ）。
fn rows() -> Vec<(String, TeeMeasurements, CardiganOptions)> {
    let r5 = |x: f64| (x / 5.0).round() * 5.0;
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
        out.push((n.to_string(), m, CardiganOptions::default()));
    }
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
            bust_ease: 140.0,
            hip_ease: (b + 140.0 - h).max(60.0),
            below_waist: 240.0,
            sleeve_length: 610.0 + (b - 860.0) / 4.0,
            cuff_width: 240.0 + (b - 860.0) / 8.0,
            ..default_measurements()
        };
        let o = CardiganOptions {
            v_depth: r5(0.58 * bl),
            ..CardiganOptions::default()
        };
        out.push((n.to_string(), m, o));
    }
    for (n, b, h, sw, bl, nk, tl) in [
        (100.0, 520.0, 560.0, 260.0, 250.0, 270.0, 150.0),
        (130.0, 640.0, 700.0, 320.0, 300.0, 300.0, 180.0),
        (150.0, 740.0, 820.0, 360.0, 350.0, 320.0, 200.0),
    ] {
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            back_length: bl,
            neck: nk,
            bust_ease: 100.0,
            hip_ease: (b + 100.0 - h).max(40.0),
            below_waist: tl + 40.0,
            neck_drop: 10.0,
            neck_widen: 0.0,
            armhole_drop: 10.0,
            sleeve_length: r5(3.3 * n),
            cuff_width: r5(0.3 * b).max(160.0),
            ..default_measurements()
        };
        let o = CardiganOptions {
            hem_rib: 40.0,
            cuff_rib: 40.0,
            band_width: 25.0,
            v_depth: r5(0.58 * bl),
            ..CardiganOptions::default()
        };
        out.push((format!("k{n}"), m, o));
    }
    out
}

fn names(ps: &[Piece]) -> Vec<&str> {
    ps.iter().map(|p| p.name.as_str()).collect()
}

fn piece<'a>(ps: &'a [Piece], name: &str) -> &'a Piece {
    ps.iter().find(|p| p.name == name).expect(name)
}

fn bb(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    geom::contour(p, role, geom::PER)
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
        })
}

fn notches(p: &Piece) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .collect()
}

/// 既定（D-01・D-06〜D-08・D-19）: V ネック。前身頃は前中心から前立ての半分（1.5 cm）控えた半身、
/// 前立ては V あき止まりと後ろ中心ではぐ（前立て 2 枚 + 衿ぐりの帯 2 枚）。
#[test]
fn default_v_neck() {
    let (m, o) = (default_measurements(), CardiganOptions::default());
    let (ps, info) = cardigan_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontCardigan",
            "BackTee",
            "TeeSleeve",
            "CardiganBand",
            "CardiganNeckBand",
            "HemRibBack",
            "HemRibFront",
            "CuffRib"
        ]
    );
    let f = bb(piece(&ps, "FrontCardigan"), Role::Stitch);
    assert!((f.0 - 15.0).abs() < 1e-6, "{f:?}");
    // 身頃の裾はリブ 5 cm の上、前端は裾から V あき止まり（首の横 39.5 cm − 22 cm）まで
    let hf = tee::half(&body_measurements(&m, &o), true);
    let hb = tee::half(&body_measurements(&m, &o), false);
    assert!((hf.snp.1 - 394.9).abs() < 0.1);
    assert!(
        (f.1 + 170.0).abs() < 1e-6 && (f.3 - hf.snp.1).abs() < 1e-6,
        "{f:?}"
    );
    let edge = hf.snp.1 - 220.0 + 170.0;
    assert!((info.front_edge - edge).abs() < 1e-6, "{info:?}");
    // 前立て = 裾のリブ + 前端（伸ばさない）、衿ぐりの帯 = V の線 × 0.95 + 後ろの衿ぐりの半分 × 0.85（D-08・D-19）
    let slope = (hf.snp.0 - 15.0).hypot(220.0);
    let nb = tee::half_lengths(&hb).1;
    assert_eq!(info.band_length, (50.0 + edge).round());
    assert_eq!(info.neck_band_length, (0.95 * slope + 0.85 * nb).round());
    assert_eq!((info.band_length, info.neck_band_length), (395.0, 311.0));
    assert!((info.neckline - 2.0 * (slope + nb)).abs() < 1e-6);
    assert_eq!(info.neck_rib_length, 0.0);
    let band = bb(piece(&ps, "CardiganBand"), Role::Stitch);
    assert!((band.2 - band.0 - info.band_length).abs() < 1e-6);
    assert!((band.3 - band.1 - 60.0).abs() < 1e-6);
    // 前立ての合印は裾のリブの縫い目（両方の辺）、衿ぐりの帯の合印は肩（V あき止まりの端から V の線 × 0.95）
    let marks = |p: &Piece| -> Vec<f64> {
        let x0 = bb(p, Role::Stitch).0;
        let mut v: Vec<f64> = notches(p)
            .into_iter()
            .filter(|n| n[0].0 == n[1].0 && ((n[1].1 - n[0].1).abs() - 5.0).abs() < 1e-9)
            .map(|n| n[0].0 - x0)
            .collect();
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        v
    };
    assert_eq!(marks(piece(&ps, "CardiganBand")), [50.0]);
    let nbp = piece(&ps, "CardiganNeckBand");
    let nbb = bb(nbp, Role::Stitch);
    assert!((nbb.2 - nbb.0 - info.neck_band_length).abs() < 1e-6);
    assert!((nbb.3 - nbb.1 - 60.0).abs() < 1e-6);
    let mk = marks(nbp);
    assert!(
        mk.len() == 1 && (mk[0] - 0.95 * slope).abs() < 1e-6,
        "{mk:?}"
    );
    // 身幅: 前（左右）+ 後ろ + 前立ての重なり = バスト + ゆとり
    let around = 2.0 * (hf.armpit.0 - f.0) + 2.0 * hb.armpit.0 + o.band_width;
    assert!((around - 930.0).abs() < 1.0, "{around}");
    // 裾のリブ = 裾（前端から前端）× 0.9
    // 脇ではぐ: 後ろ 1 枚（後ろの裾 × 0.9）+ 前 2 枚（前端から脇 × 0.9）
    let (rb, rf) = (
        bb(piece(&ps, "HemRibBack"), Role::Stitch),
        bb(piece(&ps, "HemRibFront"), Role::Stitch),
    );
    assert_eq!(rb.2 - rb.0, (2.0 * hb.hem.0 * 0.9).round());
    assert_eq!(rf.2 - rf.0, ((hf.hem.0 - 15.0) * 0.9).round());
    assert_eq!(info.hem_rib_length, rb.2 - rb.0 + 2.0 * (rf.2 - rf.0));
    assert!((info.hem_rib_length - info.hem_around * 0.9).abs() <= 1.5);
    // 二つ折りの 150 cm 幅（使える幅 74 cm）に入る長さ
    assert!(rb.2 - rb.0 <= 720.0 && info.band_length <= 720.0 && info.neck_band_length <= 720.0);
    assert!((info.hem_around - (4.0 * hf.hem.0 - 30.0)).abs() < 1e-6);
    assert_eq!(info.cuff_rib_length, 176.0);
    assert!(warnings_cardigan(&m, &o).is_empty());
}

/// ボタン（D-10・D-11）: 既定 5 個。いちばん下は裾のリブのまん中、いちばん上は V あき止まりの 1 cm 下、間は等分。
#[test]
fn buttons_on_band() {
    let (m, o) = (default_measurements(), CardiganOptions::default());
    let (ps, info) = cardigan_pieces(&m, &o).unwrap();
    assert_eq!(info.buttons, 5);
    assert!((info.button_pitch - (50.0 + info.front_edge - 10.0 - 25.0) / 4.0).abs() < 1e-9);
    assert!((info.button_pitch - 90.0).abs() < 1.0);
    assert_eq!(info.button_diameter, 15.0);
    let band = piece(&ps, "CardiganBand");
    let b = bb(band, Role::Stitch);
    // ボタン穴の印（長さ 18 mm、帯の表に出る半分のまん中 = 前中心）
    let holes: Vec<Vec<P>> = notches(band)
        .into_iter()
        .filter(|n| ((n[1].0 - n[0].0).abs() - 18.0).abs() < 1e-6 && n[0].1 == n[1].1)
        .collect();
    assert_eq!(holes.len(), 5);
    for (i, h) in holes.iter().enumerate() {
        let x = 0.5 * (h[0].0 + h[1].0) - b.0;
        assert!((x - (25.0 + info.button_pitch * i as f64)).abs() < 1e-6);
        assert!((h[0].1 - b.1 - 15.0).abs() < 1e-6);
    }
    // いちばん上のボタン穴は、前立てのパーツの中（V あき止まりのはぎ目の 1 mm 下まで。D-19・D-20）
    let top = holes[4][0].0.max(holes[4][1].0) - b.0;
    assert!((top - (50.0 + info.front_edge - 1.0)).abs() < 1e-6, "{top}");
    assert!(top < info.band_length);
    // 太い前立て（5 cm、ボタン 2 cm・穴 2.3 cm）では、穴がはぎ目を越えないように、いちばん上のボタンを 1.25 cm 下に下げる
    for (w, below) in [(20.0, 10.0), (30.0, 10.0), (34.0, 11.0), (50.0, 12.5)] {
        let ow = CardiganOptions {
            band_width: w,
            ..o.clone()
        };
        let (ps, info) = cardigan_pieces(&m, &ow).unwrap();
        let band = piece(&ps, "CardiganBand");
        let b = bb(band, Role::Stitch);
        let hole = button_diameter(w) + HOLE_EXTRA;
        let ends: Vec<f64> = notches(band)
            .into_iter()
            .filter(|n| ((n[1].0 - n[0].0).abs() - hole).abs() < 1e-6 && n[0].1 == n[1].1)
            .map(|n| n[0].0.max(n[1].0) - b.0)
            .collect();
        assert_eq!(ends.len(), 5, "{w}");
        let last = ends.iter().fold(f64::MIN, |a, &x| a.max(x));
        let front = 50.0 + info.front_edge;
        assert!((last - (front - below + hole / 2.0)).abs() < 1e-6, "{w}");
        assert!(last <= front - HOLE_BELOW_SEAM + 1e-9 && last < info.band_length);
    }
    // 多すぎる数は、入る数を知らせて断る
    let e = cardigan_pieces(
        &m,
        &CardiganOptions {
            band_buttons: 10.0,
            ..o.clone()
        },
    )
    .unwrap_err();
    assert_eq!(e.0, "band_buttons");
    assert!(
        e.1.contains("10 個以下") || e.1.contains("9 個以下"),
        "{e:?}"
    );
    let e = cardigan_pieces(
        &m,
        &CardiganOptions {
            band_buttons: 4.5,
            ..o.clone()
        },
    )
    .unwrap_err();
    assert_eq!(e.0, "band_buttons");
    // 少ないと間隔の注意
    let o2 = CardiganOptions {
        band_buttons: 3.0,
        ..o
    };
    cardigan_pieces(&m, &o2).unwrap();
    assert!(
        warnings_cardigan(&m, &o2)
            .iter()
            .any(|w| w.0 == "band_buttons")
    );
}

/// 丸首（D-12）: 衿ぐりのリブ 1 枚（衿ぐり × 0.85）と、裾からリブの上までまっすぐな前立て 2 枚。V の深さは使わない。
#[test]
fn crew_neck() {
    let m = default_measurements();
    let o = CardiganOptions {
        v_neck: 0.0,
        band_buttons: 7.0,
        ..CardiganOptions::default()
    };
    let (ps, info) = cardigan_pieces(&m, &o).unwrap();
    assert_eq!(
        names(&ps),
        [
            "FrontCardigan",
            "BackTee",
            "TeeSleeve",
            "CardiganBand",
            "CardiganNeckRib",
            "HemRibBack",
            "HemRibFront",
            "CuffRib"
        ]
    );
    assert!((info.neck_rib_length - (info.neckline * 0.85).round()).abs() < 1e-9);
    assert!((info.band_length - (50.0 + info.front_edge + 30.0).round()).abs() < 1e-9);
    // 前端の上は、かぶりの衿ぐり（1 cm 下げた前中心 = 首の横の 10.4 cm 下）のすぐ近く
    assert!((info.front_edge - (170.0 + 296.0)).abs() < 3.0, "{info:?}");
    // いちばん上のボタンは衿ぐりのリブのまん中
    let band = piece(&ps, "CardiganBand");
    let b = bb(band, Role::Stitch);
    let top = notches(band)
        .into_iter()
        .filter(|n| ((n[1].0 - n[0].0).abs() - 18.0).abs() < 1e-6)
        .map(|n| 0.5 * (n[0].0 + n[1].0) - b.0)
        .fold(0.0, f64::max);
    assert!((top - (50.0 + info.front_edge + 15.0)).abs() < 1e-6);
    // V の深さは読まない。V ネックでは、前の衿ぐりを下げる量を読まない
    let o2 = CardiganOptions {
        v_depth: 9999.0,
        ..o.clone()
    };
    assert_eq!(cardigan_pieces(&m, &o2).unwrap().0, ps);
    let v = CardiganOptions::default();
    let m2 = TeeMeasurements {
        neck_drop: 9999.0,
        ..m.clone()
    };
    assert_eq!(
        cardigan_pieces(&m2, &v).unwrap().0,
        cardigan_pieces(&m, &v).unwrap().0
    );
    // 丸首で深く下げすぎると断る
    let m3 = TeeMeasurements {
        neck_drop: 130.0,
        ..m
    };
    assert_eq!(cardigan_pieces(&m3, &o).unwrap_err().0, "neck_drop");
}

/// ポケット（D-13）: 前端とウエストの脇のまん中、身頃の裾の 2 cm 上。幅 10.5 cm・深さ 12 cm（9 号）。
#[test]
fn patch_pockets() {
    let m = default_measurements();
    let o = CardiganOptions {
        cardigan_pocket: 1.0,
        ..CardiganOptions::default()
    };
    let (ps, info) = cardigan_pieces(&m, &o).unwrap();
    assert_eq!(names(&ps)[3], "CardiganPocket");
    assert_eq!((info.pocket_width, info.pocket_depth), (105.0, 120.0));
    let p = piece(&ps, "CardiganPocket");
    let (s, c) = (bb(p, Role::Stitch), bb(p, Role::AllowanceBase));
    assert!((s.2 - s.0 - 105.0).abs() < 1e-6 && (s.3 - s.1 - 120.0).abs() < 1e-6);
    // 口の折り返し 2.5 cm（縫い代 1 cm を含む）
    assert!((c.3 - s.3 - 15.0).abs() < 1e-6);
    // 前身頃の印は、ポケットを付けないときより 4 本多い。どれも身頃の中
    let plain = cardigan_pieces(&m, &CardiganOptions::default()).unwrap().0;
    let f = piece(&ps, "FrontCardigan");
    assert_eq!(notches(f).len(), notches(&plain[0]).len() + 4);
    let fb = bb(f, Role::Stitch);
    for n in notches(f).iter().skip(notches(&plain[0]).len()) {
        for q in n {
            assert!(q.0 > fb.0 + 20.0 && q.0 < fb.2 - 20.0 && q.1 >= -150.0 - 1e-9 && q.1 < 0.0);
        }
    }
    // 丈が短いと入らない
    let short = TeeMeasurements {
        below_waist: 150.0,
        ..m
    };
    let o3 = CardiganOptions {
        v_depth: 420.0,
        band_buttons: 2.0,
        ..o
    };
    assert_eq!(
        cardigan_pieces(&short, &o3).unwrap_err().0,
        "cardigan_pocket"
    );
}

/// 範囲（D-09 ほか）。
#[test]
fn ranges() {
    let (m, o) = (default_measurements(), CardiganOptions::default());
    let bad = |m: &TeeMeasurements, o: &CardiganOptions| cardigan_pieces(m, o).unwrap_err().0;
    for (f, v) in [
        ("band_width", 19.0),
        ("band_width", 51.0),
        ("band_ratio", 0.69),
        ("hem_rib", 29.0),
        ("cuff_ratio", 1.01),
        ("v_depth", 99.0),
        ("v_depth", 521.0),
        ("band_buttons", 1.0),
        ("band_buttons", 11.0),
        ("v_neck", 2.0),
        ("cardigan_pocket", -1.0),
        ("hem_ratio", f64::NAN),
    ] {
        let mut o2 = o.clone();
        for (k, x) in o2.fields_mut() {
            if k == f {
                *x = v;
            }
        }
        assert_eq!(bad(&m, &o2), f, "{f} {v}");
    }
    for (f, v) in [
        ("bust_ease", 19.0),
        ("below_waist", 149.0),
        ("below_waist", 551.0),
        ("sleeve_length", 169.0),
        ("neck_widen", 41.0),
    ] {
        let mut m2 = m.clone();
        for (k, x) in m2.fields_mut() {
            if k == f {
                *x = v;
            }
        }
        assert_eq!(bad(&m2, &o), f, "{f} {v}");
    }
    // V あき止まりは身頃の裾の 5 cm 上まで（9 号: 首の横 39.5 + 身頃 17 − 5 = 51.5 cm）
    let deep = CardiganOptions {
        v_depth: 510.0,
        band_buttons: 2.0,
        ..o.clone()
    };
    assert!(cardigan_pieces(&m, &deep).is_ok());
}

fn closed_simple(p: &Piece) {
    for role in [Role::Stitch, Role::AllowanceBase] {
        let c = geom::contour(p, role, geom::PER);
        assert!(c.len() >= 4, "{}", p.name);
        assert!(!geom::self_intersects(&c), "{} {role:?}", p.name);
        assert!(geom::signed_area(&c).abs() > 100.0, "{}", p.name);
    }
}

/// 号（D-15・D-16）と形の組み合わせ: どれも作れて、外形は閉じて交わらず、裁ち線の外枠が重ならない。
#[test]
fn all_rows_and_toggles() {
    for (name, m, o) in rows() {
        for v in [1.0, 0.0] {
            for pk in [0.0, 1.0] {
                for drop in [0.0, 15.0] {
                    // 丸首は完成形と同じ 7 個
                    let o2 = CardiganOptions {
                        v_neck: v,
                        cardigan_pocket: pk,
                        band_buttons: if v >= 0.5 { 5.0 } else { 7.0 },
                        ..o.clone()
                    };
                    let m2 = TeeMeasurements {
                        shoulder_drop: drop,
                        ..m.clone()
                    };
                    let (ps, info) = cardigan_pieces(&m2, &o2)
                        .unwrap_or_else(|e| panic!("{name} v{v} p{pk} d{drop}: {e:?}"));
                    for p in &ps {
                        closed_simple(p);
                    }
                    assert!(
                        info.button_pitch > 55.0 && info.button_pitch < 115.0,
                        "{name} {info:?}"
                    );
                    assert!(warnings_cardigan(&m2, &o2).is_empty(), "{name}");
                    // 前立てとリブ・ポケットは上の列の下に、互いに重ならずに並ぶ
                    let boxes: Vec<_> = ps
                        .iter()
                        .map(|p| {
                            let c = geom::contour(p, Role::AllowanceBase, geom::PER);
                            let c = geom::offset(&c, m.seam_allowance);
                            c.iter()
                                .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
                                    (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
                                })
                        })
                        .collect();
                    for i in 3..boxes.len() {
                        for j in 0..i {
                            let (a, b) = (boxes[i], boxes[j]);
                            let apart = a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1;
                            assert!(apart, "{name}: {} / {}", ps[i].name, ps[j].name);
                        }
                    }
                }
            }
        }
    }
}

/// 婦人と紳士・子どもで同じ組み立て（パーツと線の数が同じ）: グレーディングで重ねられる。
#[test]
fn same_structure_in_a_table() {
    let rs = rows();
    for group in [&rs[0..3], &rs[3..5], &rs[5..8]] {
        let shape = |m: &TeeMeasurements, o: &CardiganOptions| -> Vec<(String, usize)> {
            cardigan_pieces(m, o)
                .unwrap()
                .0
                .iter()
                .map(|p| (p.name.clone(), p.paths.len()))
                .collect()
        };
        let first = shape(&group[0].1, &group[0].2);
        for (n, m, o) in group {
            assert_eq!(shape(m, o), first, "{n}");
        }
    }
}

/// 二つ折りの 150 cm 幅（使える幅 74 cm = 縫い代込みで 74 cm まで）に、どの号・V ネックと丸首でも、
/// 地の目が幅の向きの帯（前立て・衿ぐりの帯・衿ぐりのリブ・裾のリブ・袖口のリブ）が入る（D-05・D-19）。
#[test]
fn bands_fit_folded_150() {
    let usable = crate::marker::usable_width(1500.0) / 2.0;
    assert_eq!(usable, 740.0);
    for (name, m, o) in rows() {
        for v in [1.0, 0.0] {
            let o2 = CardiganOptions {
                v_neck: v,
                band_buttons: if v >= 0.5 { 5.0 } else { 7.0 },
                ..o.clone()
            };
            let (ps, info) = cardigan_pieces(&m, &o2).unwrap();
            assert_eq!(info.neck_band_length > 0.0, v >= 0.5);
            assert_eq!(
                ps.iter().any(|p| p.name == "CardiganNeckBand"),
                v >= 0.5,
                "{name}"
            );
            for p in ps.iter().filter(|p| {
                p.name.starts_with("CardiganBand")
                    || p.name.starts_with("CardiganNeck")
                    || p.name.contains("Rib")
            }) {
                let b = bb(p, Role::AllowanceBase);
                let cut = b.2 - b.0 + 2.0 * m.seam_allowance;
                assert!(cut <= usable, "{name} v{v} {}: {cut}", p.name);
            }
        }
    }
    // 紳士 XXL: はがない 1 枚（後ろ中心まで）は 82.9 cm、肩ではいでも 73.5 cm（+ 縫い代 2 cm）で入らなかった
    let (_, m, o) = rows().into_iter().find(|r| r.0 == "XXL").unwrap();
    let info = cardigan_pieces(&m, &o).unwrap().1;
    assert_eq!((info.band_length, info.neck_band_length), (455.0, 374.0));
}

fn stitch_paths(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn path_len(q: &Path) -> f64 {
    geom::length(&geom::sample(q, geom::PER))
}

/// ラグラン袖（D-21〜D-23）: どの号でも、V ネック・丸首・ポケットの組み合わせで作れ、ラグラン線（袖ぐりの下の部分と
/// ラグラン線のそれぞれ）が身頃と袖で 0.05 mm より近く合い、衿ぐり（前身頃 + 袖の前 + 袖の後ろ + 後ろ身頃）を型紙から
/// 測った長さがまとめと合い、帯・リブの長さがその衿ぐりから決まり、パーツが交わらず重ならない。
#[test]
fn raglan_seams_and_bands_match_in_every_row_and_form() {
    for (name, m, o0) in rows() {
        for (v, pk) in [(1.0, 0.0), (1.0, 1.0), (0.0, 0.0), (0.0, 1.0)] {
            let o = CardiganOptions {
                v_neck: v,
                cardigan_pocket: pk,
                band_buttons: if v >= 0.5 { 5.0 } else { 7.0 },
                raglan: 1.0,
                ..o0.clone()
            };
            let what = format!("{name} v{v} p{pk}");
            let (ps, info) = cardigan_pieces(&m, &o).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let off = CardiganOptions {
                raglan: 0.0,
                ..o.clone()
            };
            let (ps0, info0) = cardigan_pieces(&m, &off).unwrap();
            assert_eq!(names(&ps), names(&ps0), "{what}");
            assert!(warnings_cardigan(&m, &o).is_empty(), "{what}");
            for (a, b) in [
                (info.raglan_front, info.raglan_sleeve_front),
                (info.raglan_back, info.raglan_sleeve_back),
            ] {
                assert!(a > 100.0 && (a - b).abs() < 0.05, "{what}: {a} {b}");
            }
            assert_eq!(info0.raglan_front, 0.0);
            // 後ろ身頃と袖は T シャツのラグラン（tee_build）そのまま
            let (tp, _) = tee::tee_build(&body_measurements(&m, &o)).unwrap();
            assert_eq!(ps[1], tp[1], "{what}");
            assert_eq!(ps[2], tp[2], "{what}");
            // 前身頃のラグラン線と袖ぐりの下は、かぶりの前身頃（tee_build）の右の線と同じ点
            let (fs, bs, ss, ts) = (
                stitch_paths(&ps[0]),
                stitch_paths(&ps[1]),
                stitch_paths(&ps[2]),
                stitch_paths(&tp[0]),
            );
            let tail = if m.below_waist - o.hem_rib > 200.0 {
                3
            } else {
                2
            };
            let (fi, bi, ti) = (
                fs.len() - tail - 2,
                bs.len() - tail - 2,
                ts.len() - tail - 2,
            );
            // 前身頃の仕上がり線: 前端、衿ぐり、ラグラン線、袖ぐりの下、脇、裾
            assert_eq!(fi, 2, "{what}");
            for d in 0..2 {
                assert_eq!(
                    geom::control_points(fs[fi + d]),
                    geom::control_points(ts[ti + d]),
                    "{what}"
                );
            }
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
            // 衿ぐり（左右）: 前身頃の衿ぐり + 袖の前・後ろ + 後ろ身頃
            let (nfb, sf, sb, nbb) = (
                path_len(fs[1]),
                path_len(ss[6]),
                path_len(ss[3]),
                path_len(bs[bi - 1]) / 2.0,
            );
            let around = 2.0 * (nfb + sf + sb + nbb);
            assert!(
                (around - info.neckline).abs() < 0.05,
                "{what}: {around} {}",
                info.neckline
            );
            // V の線・丸首の衿ぐりは、ラグラン線の上の点 N で終わる（首の横までは行かない）
            let neck_end = *geom::control_points(fs[1]).last().unwrap();
            let rag_top = geom::control_points(fs[2])[0];
            assert_eq!(neck_end, rag_top, "{what}");
            // 帯・リブの長さと合印
            if v >= 0.5 {
                let want = (nfb * BAND_SLOPE_RATIO + (sf + sb + nbb) * o.band_ratio).round();
                assert!((info.neck_band_length - want).abs() < 1.01, "{what}");
                // V あき止まりは同じ、帯の長さは ふつうの袖とほぼ同じ（同じ衿ぐりを切り分けただけ）
                assert_eq!(info.front_edge, info0.front_edge);
                assert_eq!(info.band_length, info0.band_length);
                assert!(
                    (info.neck_band_length - info0.neck_band_length).abs() < 12.0,
                    "{what}: {} {}",
                    info.neck_band_length,
                    info0.neck_band_length
                );
                // 合印: 両端の折り山 2 本 + （前のラグラン線・肩のダーツ・後ろのラグラン線）× 両方の端
                assert_eq!(
                    notches(piece(&ps, "CardiganNeckBand")).len(),
                    2 + 6,
                    "{what}"
                );
                assert_eq!(notches(piece(&ps0, "CardiganNeckBand")).len(), 2 + 2);
            } else {
                assert!(
                    (info.neck_rib_length - (around * o.band_ratio).round()).abs() < 1.01,
                    "{what}"
                );
                assert!(
                    (info.neck_rib_length - info0.neck_rib_length).abs() < 8.0,
                    "{what}"
                );
                assert_eq!(
                    notches(piece(&ps, "CardiganNeckRib")).len(),
                    2 + 14,
                    "{what}"
                );
            }
            for p in &ps {
                closed_simple(p);
            }
            let boxes: Vec<_> = ps
                .iter()
                .map(|p| {
                    let c = geom::contour(p, Role::AllowanceBase, geom::PER);
                    let c = geom::offset(&c, m.seam_allowance);
                    c.iter()
                        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
                            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
                        })
                })
                .collect();
            for i in 3..boxes.len() {
                for j in 0..i {
                    let (a, b) = (boxes[i], boxes[j]);
                    let apart = a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1;
                    assert!(apart, "{what}: {} / {}", ps[i].name, ps[j].name);
                }
            }
            // ボタン・リブ・ポケット・裄丈は、ふつうの袖と同じ（丸首の前端の上は、点を取り直した衿ぐりの分だけわずかに違う）
            assert!((info.front_edge - info0.front_edge).abs() < 0.2, "{what}");
            assert!(
                (info.button_pitch - info0.button_pitch).abs() < 0.2,
                "{what}"
            );
            assert_eq!(info.hem_rib_length, info0.hem_rib_length);
            assert_eq!(info.pocket_width, info0.pocket_width);
            assert_eq!(info.yuki, info0.yuki);
        }
    }
}

/// ラグラン袖と「肩を落とす量」は一緒に使えない（D-24）。欄の名前はカーディガンのもの。
#[test]
fn raglan_rejects_drop_shoulder_and_bad_flag() {
    let o = CardiganOptions {
        raglan: 1.0,
        ..CardiganOptions::default()
    };
    let m = TeeMeasurements {
        shoulder_drop: 20.0,
        bust_ease: 200.0,
        ..default_measurements()
    };
    let e = cardigan_pieces(&m, &o).unwrap_err();
    assert_eq!(e.0, "shoulder_drop");
    assert!(e.1.contains("ラグラン袖では使えません"), "{e:?}");
    let bad = CardiganOptions {
        raglan: -1.0,
        ..CardiganOptions::default()
    };
    assert_eq!(
        cardigan_pieces(&default_measurements(), &bad)
            .unwrap_err()
            .0,
        "cardigan_raglan"
    );
    let (_, info) = cardigan_pieces(&default_measurements(), &o).unwrap();
    assert!((700.0..800.0).contains(&info.yuki), "{}", info.yuki);
}
