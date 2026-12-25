use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block};

fn back() -> Piece {
    bodice_block(&BodiceMeasurements::default())
        .unwrap()
        .remove(1)
}

fn stitch(p: &Piece) -> Vec<Vec<P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(|q| geom::sample(q, geom::PER))
        .collect()
}

#[test]
fn yoke_splits_the_back() {
    let b = back();
    let (lo, hi) = yoke_range(&b).unwrap();
    assert!(lo < 70.0 && 70.0 < hi, "{lo} {hi}");
    let lift = 50.0;
    let (y, l) = split_shirt_yoke(&b, 70.0, lift).unwrap();
    let (sb, sy, sl) = (stitch(&b), stitch(&y), stitch(&l));
    assert_eq!((sy.len(), sl.len()), (5, 5));
    // 後ろ中心の長さの和、袖ぐりの長さの和は元と同じ
    let len = |v: &Vec<P>| geom::length(v);
    assert!((len(&sy[0]) + len(&sl[0]) - len(&sb[0])).abs() < 1e-6);
    let arm = len(&sy[3]) + len(&sl[2]);
    assert!((arm - len(&sb[3])).abs() < 1.0, "{arm} {}", len(&sb[3]));
    // ヨーク線の長さは上下で同じ、ヨークは lift だけ上
    assert!((len(&sy[4]) - len(&sl[1])).abs() < 1e-6);
    assert!((sy[4][0].1 - lift - sl[1][0].1).abs() < 1e-6);
    // 取り直した袖ぐりは元の曲線から 0.3 mm 以内
    for p in sy[3]
        .iter()
        .map(|&(x, yy)| (x, yy - lift))
        .chain(sl[2].iter().copied())
    {
        let (d, _) = geom::nearest_on(&sb[3], p);
        assert!(d < 0.3, "{d}");
    }
    // 輪郭は閉じる
    for s in [&sy, &sl] {
        for i in 0..s.len() {
            let (a, b) = (*s[i].last().unwrap(), s[(i + 1) % s.len()][0]);
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{i}");
        }
    }
    // 範囲の外は断る
    assert!(split_shirt_yoke(&b, lo - 1.0, lift).is_err());
    assert!(split_shirt_yoke(&b, hi + 1.0, lift).is_err());
    // ダーツは下に残る
    assert!(l.paths.iter().any(|p| p.role == Role::Dart));
    assert!(!y.paths.iter().any(|p| p.role == Role::Dart));
}
