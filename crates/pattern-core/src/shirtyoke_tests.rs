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

#[test]
fn back_pleat_extends_the_centre_back() {
    for below in [0.0, 250.0] {
        let b = bodice_block(&BodiceMeasurements {
            below_waist: below,
            ..BodiceMeasurements::default()
        })
        .unwrap()
        .remove(1);
        let (y, l0) = split_shirt_yoke(&b, 70.0, 50.0).unwrap();
        let mut l = l0.clone();
        add_back_pleat(&mut l, 20.0).unwrap();
        let (s0, s1, sy) = (stitch(&l0), stitch(&l), stitch(&y));
        let len = |v: &Vec<P>| geom::length(v);
        assert!((len(&s1[1]) - len(&sy[4]) - 20.0).abs() < 1e-6);
        assert!((len(&s1[4]) - len(&s0[4]) - 20.0).abs() < 1e-6);
        assert!((s1[0][0].0 - s0[0][0].0 + 20.0).abs() < 1e-6);
        assert_eq!(s1[2], s0[2]);
        assert_eq!(s1[3], s0[3]);
        // 縫い代の元線の後ろ中心も出る
        let ab = |p: &Piece| -> f64 {
            p.paths
                .iter()
                .find(|q| q.role == Role::AllowanceBase)
                .map(geom::control_points)
                .unwrap()[0]
                .0
        };
        assert!((ab(&l0) - ab(&l) - 20.0).abs() < 1e-6);
        // 輪郭は閉じる
        for i in 0..s1.len() {
            let (a, b) = (*s1[i].last().unwrap(), s1[(i + 1) % s1.len()][0]);
            assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{below} {i}");
        }
        // 合印が 1 本増える
        let notches = |p: &Piece| p.paths.iter().filter(|q| q.role == Role::Notch).count();
        assert_eq!(notches(&l), notches(&l0) + 1);
        assert!(add_back_pleat(&mut l0.clone(), 50.0).is_err());
    }
}

#[test]
fn fit_spline_follows_a_cut_armhole() {
    let c = [
        (179.5, 343.7),
        (160.0, 258.1),
        (214.3, 184.5),
        (237.5, 172.5),
    ];
    let s = geom::spline_points(&c, geom::PER);
    let k = s.len() / 8;
    let f = super::fit_spline(&s[k..], 4);
    let dev = |f: &[P]| {
        geom::spline_points(f, geom::PER)
            .iter()
            .map(|&q| geom::nearest_on(&s, q).0)
            .fold(0.0, f64::max)
    };
    assert_eq!(f.len(), 4);
    assert_eq!(f[3], c[3]);
    assert!(dev(&f) < 0.3, "{}", dev(&f));
    assert!(dev(&crate::yoke::resample(&s[k..], 4)) > dev(&f));
}

#[test]
fn clip_square_by_line() {
    let sq = [
        poly(Role::Stitch, &[(0.0, 0.0), (0.0, 100.0)]),
        poly(Role::Stitch, &[(0.0, 100.0), (100.0, 100.0)]),
        poly(Role::Stitch, &[(100.0, 100.0), (100.0, 0.0)]),
        poly(Role::Stitch, &[(100.0, 0.0), (0.0, 0.0)]),
    ];
    let l = CutLine {
        o: (0.0, 100.0),
        u: (1.0, 0.0),
        n: (0.0, -1.0),
    };
    let (kept, pe, pi, strip) = clip_by_line(&sq, &l, 30.0, true).unwrap().unwrap();
    assert_eq!(kept.len(), 4);
    assert_eq!((pe, pi), ((0.0, 70.0), (100.0, 70.0)));
    assert_eq!(
        strip,
        vec![(0.0, 70.0), (0.0, 100.0), (100.0, 100.0), (100.0, 70.0)]
    );
    // 横切らなければ None、パーツの外なら Err
    assert!(clip_by_line(&sq, &l, -10.0, true).unwrap().is_none());
    assert!(clip_by_line(&sq, &l, 200.0, true).is_err());
}
