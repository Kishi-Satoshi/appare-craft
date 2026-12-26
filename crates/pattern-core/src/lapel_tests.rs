use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block_opening};
use crate::facing::{front_long_facing, front_long_facing_lapel};

fn jacket(m: &mut BodiceMeasurements) {
    m.bust_ease = 140.0;
    m.below_waist = 220.0;
    m.top_hem = 40.0;
}

fn front_back(m: &BodiceMeasurements) -> (Piece, Piece, f64) {
    let break_y = m.back_length - m.bust / 4.0;
    let ps = bodice_block_opening(m, 0.0, 0.0, 20.0, 4, 100.0).unwrap();
    (ps[0].clone(), ps[1].clone(), break_y)
}

fn back_neck(back: &Piece) -> f64 {
    let o = outline::body_outline(back, Role::Stitch).unwrap();
    geom::length(&geom::sample(o.neck, 200))
}

#[test]
fn lapel_keeps_the_outline_order_and_joins() {
    // 前端線 → 衿ぐり → 肩 … の 6 本のまま。前端線の終わり = 衿ぐりの始まり = 衿の終わり、衿ぐりは首の横で肩線につながる
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, _, by) = front_back(&m);
    let mut f = plain.clone();
    let l = tailored_front(&mut f, by).unwrap();
    for role in [Role::Stitch, Role::AllowanceBase] {
        assert_eq!(
            f.paths.iter().filter(|p| p.role == role).count(),
            6,
            "{role:?}"
        );
        let (o, p) = (
            outline::body_outline(&f, role).unwrap(),
            outline::body_outline(&plain, role).unwrap(),
        );
        let (e, n) = (geom::control_points(o.center), geom::control_points(o.neck));
        assert_eq!(e[0], geom::control_points(p.center)[0], "裾の点はそのまま");
        assert_eq!(e[1], l.brk);
        assert_eq!(e[e.len() - 2], l.peak);
        assert_eq!(e[e.len() - 1], l.notch);
        assert_eq!(n, vec![l.notch, l.gorge, l.snp]);
        assert_eq!(geom::control_points(o.shoulder)[0], l.snp);
        // 肩・袖ぐり・脇・裾はそのまま
        assert_eq!(o.shoulder, p.shoulder);
        assert_eq!(o.armhole, p.armhole);
        assert_eq!(o.side, p.side);
        assert_eq!(o.hem, p.hem);
    }
    // ゴージ線はまっすぐ（ラペルの先・衿の終わり・ゴージの角が一直線）で、折り返り線はその上から折り返り止まりへ
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    assert!(cross(l.peak, l.notch, l.gorge).abs() < 1e-6);
    assert!(cross(l.peak, l.roll_top, l.gorge).abs() < 1e-6);
    let d = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    assert!((d(l.peak, l.notch) - NOTCH).abs() < 1e-9);
    assert!((d(l.gorge, l.snp) - GORGE_DEPTH).abs() < 1e-9);
    // ラペルの先は折り返り線から LAPEL_WIDTH
    let (b, r) = (l.brk, l.roll_top);
    assert!((cross(b, r, l.peak).abs() / d(b, r) - LAPEL_WIDTH).abs() < 1e-6);
    // 衿ぐりの前中心の合印は外れ、折り返り線と名前が足される
    let has_cf = |p: &Piece| {
        p.paths
            .iter()
            .any(|q| q.role == Role::Notch && geom::control_points(q)[0] == l.cf_neck)
    };
    assert!(has_cf(&plain) && !has_cf(&f));
    assert_eq!(f.paths.len(), plain.paths.len());
    assert_eq!(
        geom::control_points(f.paths.last().unwrap()),
        vec![l.brk, l.roll_top]
    );
    assert_eq!(f.labels.len(), 2);
    assert_eq!(f.labels[1].text_en, "ROLL LINE");
}

#[test]
fn collar_neck_edge_matches_the_neckline_at_every_size() {
    // 衿の付け線: 後ろ（円弧）は後ろ衿ぐり、首の横〜ゴージの角・ゴージの角〜衿の終わりは前身頃の衿ぐりの 2 辺と同じ長さ
    for (name, bust, bl) in [
        ("5", 770.0, 370.0),
        ("9", 830.0, 380.0),
        ("15", 920.0, 395.0),
        ("M", 900.0, 450.0),
        ("XXL", 1080.0, 480.0),
    ] {
        let mut m = BodiceMeasurements {
            bust,
            waist: bust - 180.0,
            back_length: bl,
            shoulder_width: 0.3 * bust + 131.0,
            neck: 0.25 * bust + 162.5,
            ..BodiceMeasurements::default()
        };
        jacket(&mut m);
        let (mut f, back, by) = front_back(&m);
        let l = tailored_front(&mut f, by).unwrap();
        let ring = geom::contour(&f, Role::Stitch, geom::PER);
        assert!(!geom::self_intersects(&ring), "{name}");
        let bn = back_neck(&back);
        let c = tailored_collar(&l, bn, 1000.0, 300.0).unwrap();
        let (cb, sg, gn) = collar_attach_lengths(&c).unwrap();
        let d = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        assert!((cb - bn).abs() < 0.3, "{name}: {cb} {bn}");
        assert!((sg - d(l.snp, l.gorge)).abs() < 1e-6, "{name}");
        assert!((gn - d(l.gorge, l.notch)).abs() < 1e-6, "{name}");
        assert!((cb + sg + gn - bn - l.front_neck_length()).abs() < 0.3);
        // 左右対称で、後ろ中心の幅は 衿腰 + 衿幅。外回りは付け線の後ろより長い
        let ring = geom::contour(&c, Role::Stitch, geom::PER);
        let (lo, hi) = ring
            .iter()
            .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
        assert!((lo + hi - 2000.0).abs() < 1e-6, "{name}");
        let st: Vec<&Path> = c.paths.iter().filter(|p| p.role == Role::Stitch).collect();
        let outer = geom::sample(st[3], 60);
        let mid = outer[outer.len() / 2];
        assert!((mid.0 - 1000.0).abs() < 1e-6 && (mid.1 - 300.0 - STAND - FALL).abs() < 1e-6);
        assert!(geom::length(&outer) / 2.0 > cb + sg + 10.0, "{name}");
    }
}

#[test]
fn lapel_facing_copies_the_front_edge_and_gorge() {
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, _, by) = front_back(&m);
    let mut f = plain.clone();
    let l = tailored_front(&mut f, by).unwrap();
    let fac = front_long_facing_lapel(&m, 60.0, 0.0, &f, -400.0, Some(&l)).unwrap();
    let (bo, fo) = (
        outline::body_outline(&f, Role::Stitch).unwrap(),
        outline::long_facing_outline(&fac, Role::Stitch).unwrap(),
    );
    let dy = geom::control_points(fo.shoulder)[0].1 - l.snp.1;
    let up = |p: &Path| -> Vec<P> {
        geom::control_points(p)
            .iter()
            .map(|q| (q.0, q.1 + dy))
            .collect()
    };
    let close = |a: &[P], b: &[P]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9)
    };
    assert!(close(&up(bo.center), &geom::control_points(fo.edge)));
    assert!(close(&up(bo.neck), &geom::control_points(fo.neck)));
    assert!(matches!(fo.neck.curve, Curve::Polyline { .. }));
    // ラペルなしの見返しは今までどおり（衿ぐりは曲線）
    let old = front_long_facing(&m, 60.0, 0.0, &plain, -400.0).unwrap();
    let same = front_long_facing_lapel(&m, 60.0, 0.0, &plain, -400.0, None).unwrap();
    assert_eq!(old, same);
    let oo = outline::long_facing_outline(&old, Role::Stitch).unwrap();
    assert!(matches!(oo.neck.curve, Curve::Spline { .. }));
    // 内側の線・縦線・裾はラペルなしと同じ高さの基準（元の衿ぐりの前中心）から作る
    assert_eq!(fo.drop, oo.drop);
    assert_eq!(fo.hem, oo.hem);
}

#[test]
fn lapel_needs_an_opening_and_room() {
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let by = m.back_length - m.bust / 4.0;
    // 前あきなし
    let mut closed = bodice_block_opening(&m, 0.0, 0.0, 0.0, 0, 0.0).unwrap()[0].clone();
    assert_eq!(
        tailored_front(&mut closed, by).unwrap_err().0,
        "tailored_collar"
    );
    // 折り返り止まりが衿ぐりに近すぎる・裾に近すぎる
    let (f, _, _) = front_back(&m);
    let top = outline::body_outline(&f, Role::Stitch)
        .map(|o| geom::control_points(o.center)[2].1)
        .unwrap();
    for y in [top - 10.0, -230.0, f64::NAN] {
        let mut g = f.clone();
        assert!(tailored_front(&mut g, y).is_err(), "{y}");
        assert_eq!(g, f, "作れないときは身頃を変えない");
    }
}
