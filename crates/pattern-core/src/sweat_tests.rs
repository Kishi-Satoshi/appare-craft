use super::*;

/// 婦人・紳士・子どものすべての号の値（pattern-web の表と Q-09・Q-10 と同じ）。
fn rows() -> Vec<(String, TeeMeasurements, SweatOptions)> {
    let mut out = Vec::new();
    // 婦人: 号, ヒップ, 胸囲, 肩幅
    for (n, h, b, sw) in [
        ("5", 840.0, 770.0, 370.0),
        ("7", 870.0, 800.0, 380.0),
        ("9", 910.0, 830.0, 380.0),
        ("11", 950.0, 860.0, 380.0),
        ("13", 980.0, 890.0, 380.0),
        ("15", 1010.0, 920.0, 380.0),
    ] {
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            ..default_measurements()
        };
        out.push((n.to_string(), m, SweatOptions::default()));
    }
    // 紳士: 胸囲, ヒップ, 肩幅, 背丈, 首回り
    for (n, b, h, sw, bl, nk) in [
        ("S", 860.0, 880.0, 410.0, 440.0, 370.0),
        ("M", 900.0, 920.0, 425.0, 450.0, 380.0),
        ("L", 940.0, 960.0, 440.0, 460.0, 390.0),
        ("XL", 980.0, 1000.0, 455.0, 470.0, 400.0),
        ("XXL", 1020.0, 1040.0, 470.0, 480.0, 410.0),
    ] {
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            back_length: bl,
            neck: nk,
            bust_ease: 160.0,
            hip_ease: (b + 160.0 - h).max(80.0),
            below_waist: 250.0,
            sleeve_length: 610.0 + (b - 860.0) / 4.0,
            cuff_width: 260.0 + (b - 860.0) / 8.0,
            ..default_measurements()
        };
        out.push((n.to_string(), m, SweatOptions::default()));
    }
    // 子ども: 身長, 胸囲, ヒップ, 肩幅, 背丈, 首回り, T シャツの丈
    for (n, b, h, sw, bl, nk, tl) in [
        (100.0, 520.0, 560.0, 260.0, 250.0, 270.0, 150.0),
        (110.0, 560.0, 600.0, 280.0, 265.0, 280.0, 160.0),
        (120.0, 600.0, 650.0, 300.0, 280.0, 290.0, 170.0),
        (130.0, 640.0, 700.0, 320.0, 300.0, 300.0, 180.0),
        (140.0, 680.0, 760.0, 340.0, 320.0, 310.0, 190.0),
        (150.0, 740.0, 820.0, 360.0, 350.0, 320.0, 200.0),
    ] {
        let r5 = |x: f64| (x / 5.0).round() * 5.0;
        let m = TeeMeasurements {
            bust: b,
            hip: h,
            shoulder_width: sw,
            back_length: bl,
            neck: nk,
            bust_ease: 100.0,
            hip_ease: (b + 100.0 - h).max(40.0),
            below_waist: tl + 40.0,
            neck_drop: 30.0,
            neck_widen: 0.0,
            armhole_drop: 10.0,
            sleeve_length: r5(3.3 * n),
            cuff_width: r5(0.3 * b).max(160.0),
            rib_width: 20.0,
            ..default_measurements()
        };
        let o = SweatOptions {
            hem_rib: 40.0,
            cuff_rib: 40.0,
            ..SweatOptions::default()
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

/// パーツの仕上がり線（描いた順）。
fn stitches(p: &Piece) -> Vec<&crate::model::Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn len_of(p: &crate::model::Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

fn stitch_len(p: &Piece, i: usize) -> f64 {
    len_of(stitches(p)[i])
}

fn bounds(p: &Piece, role: Role) -> (f64, f64, f64, f64) {
    geom::contour(p, role, geom::PER)
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.min(q.1), a.2.max(q.0), a.3.max(q.1))
        })
}

const RAGLAN_PIECES: [&str; 6] = [
    "FrontTee",
    "BackTee",
    "TeeSleeve",
    "NeckRib",
    "HemRib",
    "CuffRib",
];

#[test]
fn default_sweatshirt_is_raglan_with_three_kinds_of_rib() {
    let (m, o) = (default_measurements(), SweatOptions::default());
    let (ps, info) = sweat_pieces(&m, &o).unwrap();
    assert_eq!(names(&ps), RAGLAN_PIECES);
    assert!(warnings_sweat(&m, &o).is_empty());
    for p in &ps {
        for role in [Role::Stitch, Role::AllowanceBase] {
            let c = geom::contour(p, role, geom::PER);
            assert!(!geom::self_intersects(&c), "{}", p.name);
        }
    }
    assert_eq!(
        piece(&ps, "TeeSleeve").labels[0].text_ja,
        "ラグラン袖（右が前）"
    );
    // 丈と袖丈はリブを含む（Q-03）: 身頃の裾はウエストから 24 − 6 cm 下。裾に折り代はない
    let back = piece(&ps, "BackTee");
    assert!((bounds(back, Role::Stitch).1 + 180.0).abs() < 1e-6);
    assert!((bounds(back, Role::AllowanceBase).1 + 180.0).abs() < 1e-6);
    // 袖は袖口から袖山の頂点（肩先）まで 58 − 6 cm（袖のいちばん上は首の横なので、それより長い）
    let sl = bounds(piece(&ps, "TeeSleeve"), Role::Stitch);
    assert!(sl.3 - sl.1 > 520.0 + 50.0, "{sl:?}");
    // リブ（Q-04・Q-05）: 裾は前・後ろ 2 枚で 裾の一周 × 0.85、袖口は 24 × 0.8、衿ぐりは 衿ぐり × 0.8、幅は仕上がりの 2 倍
    assert_eq!(
        info.hem_rib_length,
        2.0 * (info.hem_around / 2.0 * 0.85).round()
    );
    assert!((info.cuff_rib_length - 192.0).abs() < 1e-9);
    assert!((info.neck_rib_length - 0.8 * info.neckline).abs() < 1e-6);
    let b = |n: &str| bounds(piece(&ps, n), Role::Stitch);
    let (hr, cr, nr) = (b("HemRib"), b("CuffRib"), b("NeckRib"));
    assert!((hr.2 - hr.0 - info.hem_rib_length / 2.0).abs() < 1e-6);
    assert!((hr.3 - hr.1 - 120.0).abs() < 1e-6);
    assert!((cr.2 - cr.0 - 192.0).abs() < 1e-6 && (cr.3 - cr.1 - 120.0).abs() < 1e-6);
    assert!((nr.2 - nr.0 - info.neck_rib_length).abs() < 1e-6);
    assert!((nr.3 - nr.1 - 2.0 * NECK_RIB).abs() < 1e-6);
    // 裄丈 = 後ろの衿ぐりの半分の幅 + 肩線 + 袖丈（9 号で 77〜78 cm）
    assert!((760.0..790.0).contains(&info.yuki), "{}", info.yuki);
}

/// ラグラン線（袖下・脇から衿ぐりまで）の長さが、どの号でも前・後ろとも身頃と袖で合う（Q-07）。
/// 袖の肩のダーツの 2 本の辺も同じ長さで、ダーツは開いている。衿ぐりは身頃と袖に分かれても合計が変わらない。
#[test]
fn raglan_lines_match_between_body_and_sleeve_for_every_size() {
    let mut drawn = 0;
    for (n, m, o) in rows() {
        for (ease, drop, widen) in [(0.0, 0.0, 0.0), (60.0, 20.0, 0.0), (-40.0, -10.0, 10.0)] {
            let m = TeeMeasurements {
                bust_ease: m.bust_ease + ease,
                hip_ease: m.hip_ease + ease,
                armhole_drop: m.armhole_drop + drop,
                neck_widen: m.neck_widen + widen,
                ..m.clone()
            };
            // 号の値そのままは必ず作れる。振った値は、作れないと断られてもよい（子どもの小さい号で袖ぐりを下げるなど）
            let (ps, i) = match sweat_pieces(&m, &o) {
                Ok(x) => x,
                Err(e) => {
                    assert!(ease != 0.0, "{n}: {e:?}");
                    continue;
                }
            };
            drawn += 1;
            assert_eq!(names(&ps), RAGLAN_PIECES, "{n}");
            assert!(
                i.raglan_front > 150.0 && i.raglan_back > i.raglan_front,
                "{n}"
            );
            assert!(
                (i.raglan_front - i.raglan_sleeve_front).abs() < 0.05,
                "{n} {ease} 前: {} {}",
                i.raglan_front,
                i.raglan_sleeve_front
            );
            assert!(
                (i.raglan_back - i.raglan_sleeve_back).abs() < 0.05,
                "{n} {ease} 後ろ: {} {}",
                i.raglan_back,
                i.raglan_sleeve_back
            );
            // 身頃の左右のラグラン線は同じ長さ（左右対称）
            let (front, back, sl) = (
                piece(&ps, "FrontTee"),
                piece(&ps, "BackTee"),
                piece(&ps, "TeeSleeve"),
            );
            for (p, want) in [(front, i.raglan_front), (back, i.raglan_back)] {
                let s = stitches(p);
                let k = s.len()
                    - if m.below_waist - o.hem_rib > 200.0 {
                        3
                    } else {
                        2
                    };
                let left = len_of(s[k - 4]) + len_of(s[k - 5]);
                assert!((left - want).abs() < 1e-6, "{n} {}", p.name);
            }
            // 肩のダーツの辺（後ろ・前）: 同じ長さ（差 0.5 mm 未満）で、身頃の肩線の長さから 2 mm 以内
            let (db, df) = (stitch_len(sl, 4), stitch_len(sl, 5));
            let h = tee::half(&body_measurements(&m, &o), false);
            let shoulder = (h.sp.0 - h.snp.0).hypot(h.sp.1 - h.snp.1);
            assert!((db - df).abs() < 0.5, "{n} {ease}: ダーツ {db} {df}");
            assert!((db - shoulder).abs() < 2.0, "{n} {ease}: {db} {shoulder}");
            // 衿ぐり: 身頃の前 + 後ろ + 袖の 2 枚分（前後）= 衿ぐりの一周
            let nk = |p: &Piece, has_hip: bool| {
                let s = stitches(p);
                len_of(s[s.len() - if has_hip { 6 } else { 5 }])
            };
            let hip = m.below_waist - o.hem_rib > 200.0;
            let around =
                nk(front, hip) + nk(back, hip) + 2.0 * (stitch_len(sl, 3) + stitch_len(sl, 6));
            assert!(
                (around - i.neckline).abs() < 2.0,
                "{n}: {around} {}",
                i.neckline
            );
            assert!(warnings_sweat(&m, &o).is_empty() || ease != 0.0, "{n}");
            for p in &ps {
                for role in [Role::Stitch, Role::AllowanceBase] {
                    let c = geom::contour(p, role, geom::PER);
                    assert!(!geom::self_intersects(&c), "{n} {ease} {}", p.name);
                }
            }
        }
    }
    assert!(drawn >= 17 + 2 * 12, "{drawn}");
}

/// 袖下の側を合わせる直し（T-19・Q-07）は袖だけを変える。228 から T シャツのラグラン袖にも掛かる
/// （`tee_build` は合わせた形。合わせる前の形 `tee_build_fit(.., false)` はどのアイテムも使わない）。
#[test]
fn fit_only_changes_the_sleeve_and_tee_build_is_fitted() {
    let (m, o) = (default_measurements(), SweatOptions::default());
    let b = body_measurements(&m, &o);
    let (plain, _) = tee::tee_build_fit(&b, false).unwrap();
    let (fit, _) = tee::tee_build_fit(&b, true).unwrap();
    let (built, _) = tee::tee_build(&b).unwrap();
    assert_eq!(built, fit);
    for (a, z) in plain.iter().zip(&fit) {
        assert_eq!(a == z, a.name != "TeeSleeve", "{}", a.name);
    }
    // 直さないと 9 号で 1 mm 以上の差が残る（袖のほうが長い）
    let r = tee::raglan_seams(&b, &plain).unwrap();
    let (sb, sf, rb, rf) = (r.sleeve_back, r.sleeve_front, r.back, r.front);
    assert!(sb - rb > 1.0 && sf - rf > 1.0, "{sb} {rb} {sf} {rf}");
    // 直す量は小さい: 袖の外枠は 5 mm も変わらない
    let (p, f) = (
        bounds(&plain[2], Role::Stitch),
        bounds(&fit[2], Role::Stitch),
    );
    for (a, z) in [(p.0, f.0), (p.1, f.1), (p.2, f.2), (p.3, f.3)] {
        assert!((a - z).abs() < 5.0, "{p:?} {f:?}");
    }
}

#[test]
fn set_in_sleeve_when_raglan_is_off() {
    let m = default_measurements();
    let o = SweatOptions {
        raglan: 0.0,
        ..SweatOptions::default()
    };
    let (ps, i) = sweat_pieces(&m, &o).unwrap();
    assert_eq!(names(&ps), RAGLAN_PIECES);
    assert_eq!(piece(&ps, "TeeSleeve").labels[0].text_ja, "袖（右が前）");
    assert_eq!(
        [
            i.raglan_front,
            i.raglan_sleeve_front,
            i.raglan_back,
            i.raglan_sleeve_back
        ],
        [0.0; 4]
    );
    // 袖山と袖ぐりは合う（いせなし）
    assert!((i.tee.cap_front - i.tee.armhole_front).abs() < 0.5);
    assert!((i.tee.cap_back - i.tee.armhole_back).abs() < 0.5);
    // 袖は袖口から袖山の頂点まで 58 − 6 cm
    let sl = bounds(piece(&ps, "TeeSleeve"), Role::Stitch);
    assert!((sl.3 - sl.1 - 520.0).abs() < 0.1, "{sl:?}");
    // 落とした肩はふつうの袖のときだけ（裄丈は変わらない）
    let d = TeeMeasurements {
        shoulder_drop: 40.0,
        ..m.clone()
    };
    let (_, id) = sweat_pieces(&d, &o).unwrap();
    assert!((id.yuki - i.yuki).abs() < 1e-6);
    assert_eq!(
        sweat_pieces(&d, &SweatOptions::default()).unwrap_err().0,
        "shoulder_drop"
    );
}

#[test]
fn rejects_values_out_of_range_with_the_sweatshirt_field_names() {
    let (m, o) = (default_measurements(), SweatOptions::default());
    let bad = |m: TeeMeasurements, o: SweatOptions| sweat_pieces(&m, &o).unwrap_err();
    let e = bad(
        TeeMeasurements {
            bust_ease: 20.0,
            ..m.clone()
        },
        o.clone(),
    );
    assert_eq!(e.0, "bust_ease");
    assert!(e.1.contains("4〜30 cm"), "{}", e.1);
    let e = bad(
        TeeMeasurements {
            below_waist: 150.0,
            ..m.clone()
        },
        o.clone(),
    );
    assert_eq!(e.0, "below_waist");
    assert!(e.1.contains("16.0〜56.0 cm"), "{}", e.1);
    let e = bad(
        TeeMeasurements {
            sleeve_length: 150.0,
            ..m.clone()
        },
        o.clone(),
    );
    assert_eq!(e.0, "sleeve_length");
    for (f, o2) in [
        (
            "hem_rib",
            SweatOptions {
                hem_rib: 20.0,
                ..o.clone()
            },
        ),
        (
            "cuff_ratio",
            SweatOptions {
                cuff_ratio: 0.5,
                ..o.clone()
            },
        ),
        (
            "sweat_raglan",
            SweatOptions {
                raglan: 2.0,
                ..o.clone()
            },
        ),
    ] {
        assert_eq!(bad(m.clone(), o2).0, f);
    }
    let e = bad(
        TeeMeasurements {
            rib_width: 50.0,
            ..m.clone()
        },
        o.clone(),
    );
    assert_eq!(e.0, "rib_width");
    // 衿ぐりのリブが長すぎると知らせる（Q-05）。既定は知らせなし
    let long = TeeMeasurements {
        rib_ratio: 0.95,
        ..m.clone()
    };
    assert_eq!(warnings_sweat(&long, &o)[0].0, "rib_ratio");
    assert!(warnings_sweat(&m, &o).is_empty());
}
