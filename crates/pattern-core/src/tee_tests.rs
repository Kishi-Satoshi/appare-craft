use super::*;
/// ブラウザ版の号数の表（pattern-web の WEB_SIZES と同じ: 号, ウエスト, ヒップ, 胸囲, 肩幅）。
const WEB_SIZES: [(&str, f64, f64, f64, f64); 6] = [
    ("5", 580.0, 840.0, 770.0, 370.0),
    ("7", 610.0, 870.0, 800.0, 380.0),
    ("9", 640.0, 910.0, 830.0, 380.0),
    ("11", 670.0, 950.0, 860.0, 380.0),
    ("13", 700.0, 980.0, 890.0, 380.0),
    ("15", 730.0, 1010.0, 920.0, 380.0),
];

fn sized(name: &str) -> TeeMeasurements {
    let &(_, _w, h, b, sw) = WEB_SIZES.iter().find(|s| s.0 == name).unwrap();
    TeeMeasurements {
        bust: b,
        hip: h,
        shoulder_width: sw,
        ..TeeMeasurements::default()
    }
}

#[test]
fn default_tee_has_four_pieces_and_matching_cap() {
    let (ps, info) = tee_pieces(&TeeMeasurements::default()).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["FrontTee", "BackTee", "TeeSleeve", "NeckRib"]);
    // 袖山の半分の長さが前後の袖ぐりと合う（ニットなのでいせなし）
    assert!(
        (info.cap_front - info.armhole_front).abs() < 0.5,
        "{info:?}"
    );
    assert!((info.cap_back - info.armhole_back).abs() < 0.5, "{info:?}");
    assert!((info.rib_length - info.neckline * 0.85).abs() < 1e-6);
    // 袖山は低め（9〜12 cm）
    assert!((80.0..130.0).contains(&info.cap_height), "{info:?}");
    for p in &ps {
        let c = geom::contour(p, Role::Stitch, geom::PER);
        assert!(!geom::self_intersects(&c), "{}", p.name);
        let a = geom::contour(p, Role::AllowanceBase, geom::PER);
        assert!(!geom::self_intersects(&a), "{}", p.name);
    }
}

#[test]
fn every_size_drafts_without_warnings() {
    for &(name, ..) in WEB_SIZES.iter() {
        let m = sized(name);
        let (ps, info) = tee_pieces(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(ps.len(), 4);
        assert!(
            warnings_tee(&m).is_empty(),
            "{name}: {:?}",
            warnings_tee(&m)
        );
        assert!((info.cap_front - info.armhole_front).abs() < 0.5, "{name}");
    }
}

#[test]
fn out_of_range_values_name_their_field() {
    let d = TeeMeasurements::default();
    for (m, field) in [
        (
            TeeMeasurements {
                bust: 0.0,
                ..d.clone()
            },
            "bust",
        ),
        (
            TeeMeasurements {
                rib_ratio: 1.5,
                ..d.clone()
            },
            "rib_ratio",
        ),
        (
            TeeMeasurements {
                neck_drop: 120.0,
                armhole_drop: 0.0,
                back_length: 300.0,
                ..d.clone()
            },
            "neck_drop",
        ),
        (
            TeeMeasurements {
                shoulder_width: 500.0,
                bust: 700.0,
                bust_ease: -40.0,
                ..d.clone()
            },
            "shoulder_width",
        ),
        (
            TeeMeasurements {
                cuff_width: 450.0,
                ..d.clone()
            },
            "cuff_width",
        ),
        (
            TeeMeasurements {
                sleeve_length: 120.0,
                ..d.clone()
            },
            "sleeve_length",
        ),
        (
            TeeMeasurements {
                hem: 5.0,
                ..d.clone()
            },
            "hem",
        ),
    ] {
        let e = tee_pieces(&m)
            .err()
            .unwrap_or_else(|| panic!("{field} should fail"));
        assert_eq!(e.0, field, "{e:?}");
    }
}

#[test]
fn long_sleeve_and_short_body() {
    let m = TeeMeasurements {
        sleeve_length: 600.0,
        cuff_width: 200.0,
        below_waist: 120.0,
        ..TeeMeasurements::default()
    };
    let (ps, _) = tee_pieces(&m).unwrap();
    for p in &ps {
        assert!(
            !geom::self_intersects(&geom::contour(p, Role::AllowanceBase, geom::PER)),
            "{}",
            p.name
        );
    }
}
