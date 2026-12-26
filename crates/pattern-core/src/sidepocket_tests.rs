use super::*;
use crate::pants::{PantsMeasurements, pants, pants_elastic};

fn len_of(p: &Piece, k: usize) -> f64 {
    let i = stitch_idx(p, Role::Stitch, k).unwrap();
    geom::length(&geom::sample(&p.paths[i], geom::PER))
}

#[test]
fn recut_front_and_pieces() {
    for elastic in [false, true] {
        let m = PantsMeasurements::default();
        let ps = if elastic {
            pants_elastic(&m)
        } else {
            pants(&m)
        }
        .unwrap();
        let orig = ps[0].clone();
        let mut f = orig.clone();
        let (bag, facing) = side_pocket(&mut f, 1.0, f64::INFINITY).unwrap();
        let n = |p: &Piece| p.paths.iter().filter(|q| q.role == Role::Stitch).count();
        assert_eq!(n(&f), n(&orig) + 1);
        // 新しい脇 + 口の上の脇（170）≒ 元の脇
        let d = len_of(&f, 1) + MOUTH_S - len_of(&orig, 1);
        assert!(d.abs() < 1.0, "{d}");
        // 口の長さ
        let m = len_of(&f, 2);
        assert!(m > 150.0 && m < 190.0, "{m}");
        // ウエスト: 新しい + 40 ≒ 元
        let d = len_of(&f, 3) + MOUTH_W - len_of(&orig, 2);
        assert!(d.abs() < 0.5, "{d}");
        assert_eq!(n(&facing), 3);
        assert_eq!(n(&bag), 4);
        // 向こう布・袋布の脇の線 = 元の脇の上の部分
        assert!((len_of(&facing, 0) - 210.0).abs() < 1.0);
        assert!((len_of(&bag, 0) - 240.0).abs() < 1.0);
    }
}
