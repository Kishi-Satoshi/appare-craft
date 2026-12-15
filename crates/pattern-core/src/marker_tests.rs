use super::*;

fn rect(name: &str, w: f64, h: f64, count: u32) -> MarkerPiece {
    MarkerPiece {
        name: name.into(),
        outline: vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
        grain: ((0.0, h / 2.0), (w, h / 2.0)),
        count,
        mirror_second: false,
    }
}

/// 点が多角形の内側（境界を除く、少し内側）にあるか。
fn strictly_inside(p: P, poly: &[P]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        // 境界から 0.01 mm 以内は外とみなす
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        if (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1) < 0.01 {
            return false;
        }
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) * dx / dy {
            inside = !inside;
        }
    }
    inside
}

fn cross(a: P, b: P, c: P) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// 2 つの線分が端以外で交わるか（接するだけは除く）。
fn proper_cross(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2, d3, d4) = (
        cross(c, d, a),
        cross(c, d, b),
        cross(a, b, c),
        cross(a, b, d),
    );
    d1 * d2 < -1e-6 && d3 * d4 < -1e-6
}

/// 置いた輪郭どうしが重ならず、すべて使える幅の中にあることを確かめる。
pub(crate) fn assert_valid(l: &Layout, usable: f64) {
    for p in &l.placed {
        for q in &p.outline {
            assert!(
                q.0 >= -1e-9 && q.1 >= -1e-9 && q.1 <= usable + 1e-9,
                "{} out of the fabric: {q:?}",
                p.name
            );
        }
    }
    for (i, a) in l.placed.iter().enumerate() {
        for b in &l.placed[i + 1..] {
            for q in &a.outline {
                assert!(
                    !strictly_inside(*q, &b.outline),
                    "{} inside {}",
                    a.name,
                    b.name
                );
            }
            for q in &b.outline {
                assert!(
                    !strictly_inside(*q, &a.outline),
                    "{} inside {}",
                    b.name,
                    a.name
                );
            }
            let (na, nb) = (a.outline.len(), b.outline.len());
            for i in 0..na {
                for j in 0..nb {
                    assert!(
                        !proper_cross(
                            a.outline[i],
                            a.outline[(i + 1) % na],
                            b.outline[j],
                            b.outline[(j + 1) % nb]
                        ),
                        "{} crosses {}",
                        a.name,
                        b.name
                    );
                }
            }
        }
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
