use super::*;
use crate::geom::{self, PER};

fn m(tiers: f64) -> GatherMeasurements {
    GatherMeasurements {
        tiers,
        ..Default::default()
    }
}

fn bbox(p: &Piece) -> (f64, f64, f64, f64) {
    let c = geom::contour(p, Role::Stitch, PER);
    let f = |g: fn(&(f64, f64)) -> f64, min: bool| {
        c.iter()
            .map(g)
            .fold(if min { f64::MAX } else { f64::MIN }, |a, b| {
                if min { a.min(b) } else { a.max(b) }
            })
    };
    (
        f(|q| q.0, true),
        f(|q| q.1, true),
        f(|q| q.0, false),
        f(|q| q.1, false),
    )
}

fn notches(p: &Piece, y: f64) -> Vec<f64> {
    let (x0, _, x1, _) = bbox(p);
    let mut v: Vec<f64> = p
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(|q| geom::sample(q, 2))
        .filter(|s| (s[0].1 - y).abs() < 1e-6)
        .map(|s| (s[0].0 - x0) / (x1 - x0))
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

#[test]
fn tier_sizes_follow_the_ratios() {
    for t in [1.0, 2.0, 3.0] {
        let mm = m(t);
        let p = gather_skirt(&mm).unwrap();
        assert_eq!(p.len(), 2 * t as usize + 1);
        assert_eq!(p.last().unwrap().name, "Waistband");
        let mut total = 0.0;
        for k in 0..t as usize {
            for side in 0..2 {
                let (x0, y0, x1, y1) = bbox(&p[2 * k + side]);
                assert!((x1 - x0 - mm.tier_width(k)).abs() < 1e-6);
                assert!((y1 - y0 - mm.length / t).abs() < 1e-6);
                if side == 0 {
                    total += y1 - y0;
                }
            }
        }
        assert!((total - mm.length).abs() < 1e-6);
        // 1 段目の上辺 2 枚 = (ウエスト + ゆとり) × ギャザー分量
        let top = 2.0 * mm.tier_width(0);
        assert!((top - (mm.waist + mm.waist_ease) * mm.gather).abs() < 1e-6);
        if t > 1.0 {
            assert!((mm.tier_width(1) / mm.tier_width(0) - mm.tier_gather).abs() < 1e-9);
        }
    }
}

#[test]
fn notches_match_across_each_seam() {
    let p = gather_skirt(&m(3.0)).unwrap();
    for k in 0..3 {
        for side in 0..2 {
            let piece = &p[2 * k + side];
            let (_, y0, _, y1) = bbox(piece);
            assert_eq!(
                notches(piece, y1),
                NOTCH_FRACTIONS.to_vec(),
                "top {}",
                piece.name
            );
            if k < 2 {
                // 受ける辺（下辺）の割合 = 下の段の上辺の割合
                assert_eq!(
                    notches(piece, y0),
                    notches(&p[2 * (k + 1) + side], bbox(&p[2 * (k + 1) + side]).3)
                );
            } else {
                assert!(notches(piece, y0).is_empty());
            }
        }
    }
}

#[test]
fn pieces_do_not_overlap_and_cut_lines_are_simple() {
    for t in [1.0, 2.0, 3.0] {
        let p = gather_skirt(&m(t)).unwrap();
        let boxes: Vec<_> = p
            .iter()
            .map(|q| {
                let c = geom::offset(&geom::contour(q, Role::AllowanceBase, PER), 10.0);
                assert!(!geom::self_intersects(&c), "{t} {}", q.name);
                let xs = c.iter().map(|a| a.0);
                let ys = c.iter().map(|a| a.1);
                (
                    xs.clone().fold(f64::MAX, f64::min),
                    ys.clone().fold(f64::MAX, f64::min),
                    xs.fold(f64::MIN, f64::max),
                    ys.fold(f64::MIN, f64::max),
                )
            })
            .collect();
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i], boxes[j]);
                let apart = a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1;
                assert!(apart, "{t}: {} and {}", p[i].name, p[j].name);
            }
        }
    }
}

#[test]
fn hem_allowance_only_on_the_bottom_tier() {
    let mm = m(2.0);
    let p = gather_skirt(&mm).unwrap();
    let base = |q: &Piece| {
        let c = geom::contour(q, Role::AllowanceBase, PER);
        c.iter().map(|a| a.1).fold(f64::MAX, f64::min)
    };
    let extra = mm.hem_allowance - mm.seam_allowance;
    assert!((bbox(&p[2]).1 - base(&p[2]) - extra).abs() < 1e-6);
    assert!((bbox(&p[0]).1 - base(&p[0])).abs() < 1e-6);
}

#[test]
fn bad_values_name_the_field() {
    assert_eq!(gather_skirt(&m(1.5)).unwrap_err().0, "tiers");
    assert_eq!(gather_skirt(&m(4.0)).unwrap_err().0, "tiers");
    let g = GatherMeasurements {
        gather: 1.0,
        ..Default::default()
    };
    assert_eq!(gather_skirt(&g).unwrap_err().0, "gather");
    let tg = GatherMeasurements {
        tiers: 2.0,
        tier_gather: 3.0,
        ..Default::default()
    };
    assert_eq!(gather_skirt(&tg).unwrap_err().0, "tier_gather");
    let short = GatherMeasurements {
        tiers: 3.0,
        length: 250.0,
        ..Default::default()
    };
    assert_eq!(gather_skirt(&short).unwrap_err().0, "length");
}

#[test]
fn wide_bottom_tier_warns() {
    assert!(warnings_gather(&m(1.0)).is_empty());
    let w = warnings_gather(&m(3.0));
    assert!(
        w.iter()
            .any(|(f, r)| f == "tier_gather" && r.contains("はぎ合わせ")),
        "{w:?}"
    );
}
