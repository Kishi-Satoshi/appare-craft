use super::*;
use crate::geom;

fn notches(p: &Piece) -> Vec<Vec<geom::P>> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .collect()
}

fn stitch(p: &Piece) -> Vec<geom::P> {
    geom::contour(p, Role::Stitch, geom::PER)
}

fn open(ext: f64, facing: f64, pitch: f64) -> FrontOpening {
    FrontOpening { ext, facing, pitch }
}

#[test]
fn waist_seam_is_midway_between_two_buttons() {
    // 1 個目が 300、ウエストが −20 で身頃に 4 個: 4 個目はウエストの半間隔上
    let p = button_pitch(300.0, -20.0, 4);
    assert!((300.0 - 3.0 * p - (-20.0) - 0.5 * p).abs() < 1e-9);
    let d = skirt_button_drops(p, 600.0);
    assert!((d[0] - 0.5 * p).abs() < 1e-9);
    for w in d.windows(2) {
        assert!((w[1] - w[0] - p).abs() < 1e-9);
    }
    // いちばん下は裾から 15 cm 以上、もう 1 個は入らない
    let last = d[d.len() - 1];
    assert!(last <= 600.0 - BUTTON_ABOVE_HEM + 1e-9);
    assert!(last + p > 600.0 - BUTTON_ABOVE_HEM);
    // 短いスカートでも 1 個
    assert_eq!(skirt_button_drops(90.0, 120.0), vec![45.0]);
    assert_eq!(skirt_button_drops(50.0, 325.0).len(), 4);
}

#[test]
fn open_skirt_pieces() {
    let s = DressSkirt::default();
    let (fh, bh, ext) = (183.0, 167.5, 15.0);
    let v = dress_skirts_open(&s, 10.0, fh, bh, -500.0, &open(ext, 65.0, 80.0)).unwrap();
    let names: Vec<&str> = v.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        ["DressFrontSkirtHalf", "DressBackSkirt", "DressSkirtFacing"]
    );
    // 前の半分の上辺 = 持ち出し（ギャザーなし）+（縫い目 − 持ち出し）× ギャザー
    let f = stitch(&v[0]);
    let (x0, x1) = f
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
    assert!((x0 - 0.0).abs() < 1e-9);
    assert!((x1 - (ext + (fh - ext) * s.gather)).abs() < 1e-9);
    // 合印: 前中心（上と裾）、ギャザーのまん中、ボタン
    let n = notches(&v[0]);
    assert_eq!(n[0][0].0, ext);
    assert!((n[1][0].0 - (ext + 0.5 * (fh - ext) * s.gather)).abs() < 1e-9);
    assert_eq!(n[2][0], (ext, -1100.0 + 0.1));
    let drops = skirt_button_drops(80.0, s.length);
    assert_eq!(n.len(), 3 + drops.len());
    for (m, d) in n[3..].iter().zip(&drops) {
        assert_eq!(m[0], (ext - 2.0, -500.0 - d));
        assert_eq!(m[1], (ext + 10.0, -500.0 - d));
    }
    // 後ろは後ろファスナーのときと同じ形で、あき止まりの印だけない
    let zip = dress_skirts(&s, 10.0, fh, bh, -500.0).unwrap();
    let (b, zb) = (&v[1], &zip[1]);
    let w = |p: &Piece| {
        let c = stitch(p);
        let (a, z) = c
            .iter()
            .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
        z - a
    };
    assert!((w(b) - w(zb)).abs() < 1e-9);
    assert_eq!(notches(b).len() + 1, notches(zb).len());
    // 見返し: 幅は渡した幅、丈と裾の折り代はスカートと同じ
    let fc = geom::contour(&v[2], Role::AllowanceBase, geom::PER);
    let (lo, hi) = fc
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.1), a.1.max(q.1)));
    assert!((w(&v[2]) - 65.0).abs() < 1e-9);
    assert!((hi - lo - (s.length + s.hem - 10.0)).abs() < 1e-9);
    // パーツは重ならない（左から 前・後ろ・見返し）
    let right = |p: &Piece| stitch(p).iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let left = |p: &Piece| stitch(p).iter().map(|q| q.0).fold(f64::MAX, f64::min);
    assert!(right(&v[0]) + 20.0 < left(&v[1]) && right(&v[1]) + 20.0 < left(&v[2]));
    // 見返しの幅 0 では見返しを作らない
    let v = dress_skirts_open(&s, 10.0, fh, bh, -500.0, &open(ext, 0.0, 80.0)).unwrap();
    assert_eq!(v.len(), 2);
}

#[test]
fn open_skirt_flares_at_the_side_only() {
    let s = DressSkirt {
        flare: 100.0,
        ..DressSkirt::default()
    };
    let (fh, ext) = (183.0, 15.0);
    let v = dress_skirts_open(&s, 10.0, fh, 167.5, 0.0, &open(ext, 65.0, 80.0)).unwrap();
    let f = stitch(&v[0]);
    // 前端（x = 0）はまっすぐ、裾は脇で広がりの分だけ外へ
    assert!(f.iter().all(|q| q.0 > -1e-9));
    let x1 = f.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    assert!((x1 - (ext + (fh - ext) * s.gather + 100.0)).abs() < 1e-9);
    // 縫い代の元線は裾の折り代の分だけ下へ
    let lo = |r: Role| {
        geom::contour(&v[0], r, geom::PER)
            .iter()
            .map(|q| q.1)
            .fold(f64::MAX, f64::min)
    };
    assert!((lo(Role::Stitch) - lo(Role::AllowanceBase) - (s.hem - 10.0)).abs() < 1e-9);
}

#[test]
fn open_skirt_refuses_bad_values() {
    let s = DressSkirt::default();
    for o in [
        open(0.0, 65.0, 80.0),
        open(200.0, 65.0, 80.0),
        open(15.0, 65.0, 39.0),
    ] {
        let e = dress_skirts_open(&s, 10.0, 183.0, 167.5, 0.0, &o).unwrap_err();
        assert_eq!(e.0, "buttons", "{o:?}");
    }
    let short = DressSkirt {
        length: 100.0,
        ..DressSkirt::default()
    };
    let e = dress_skirts_open(&short, 10.0, 183.0, 167.5, 0.0, &open(15.0, 65.0, 80.0));
    assert_eq!(e.unwrap_err().0, "skirt_length");
}

#[test]
fn open_skirt_counts() {
    use crate::marker::{cut_counts, fusible_counts};
    assert_eq!(cut_counts("DressFrontSkirtHalf"), (2, true));
    assert_eq!(cut_counts("DressSkirtFacing"), (2, true));
    assert_eq!(fusible_counts("DressSkirtFacing"), Some((2, true)));
    assert_eq!(fusible_counts("DressFrontSkirtHalf"), None);
    // 今までのパーツは変わらない
    assert_eq!(cut_counts("DressFrontSkirt"), (1, false));
    assert_eq!(cut_counts("DressBackSkirt"), (2, true));
}

/// シャツカラーの前あき（仮の決め B-43）: いちばん上のボタンは台衿にあるので、台衿のボタンを 1 個目として
/// 身頃のボタンの数 + 1 で間隔を出す。台衿から身頃・スカートまで同じ間隔で、ウエストの縫い目は 2 個のまん中のまま。
#[test]
fn pitch_from_the_stand_button_keeps_the_waist_seam_midway() {
    // 台衿のボタン（衿ぐりの前中心 320 の 15 上）、ウエスト 0、身頃のボタン 4 個
    let (top, waist, n) = (335.0, 0.0, 4);
    let p = button_pitch(top, waist, n + 1);
    assert!((p - 335.0 / 4.5).abs() < 1e-9);
    // 身頃の 1 個目は台衿のボタンの p 下で、衿ぐりより下
    let ys: Vec<f64> = (1..=n).map(|k| top - p * k as f64).collect();
    assert!(ys[0] < 320.0 - 15.0);
    // 身頃の最後は縫い目の p/2 上、スカートの 1 個目は p/2 下
    assert!((ys[n - 1] - waist - 0.5 * p).abs() < 1e-9);
    let drops = skirt_button_drops(p, 600.0);
    assert!((drops[0] - 0.5 * p).abs() < 1e-9);
    // 衿なしの前あき（1 個目が衿ぐりの 1.5 cm 下）より間隔が狭い（ボタンが 1 個多いので）
    assert!(p < button_pitch(305.0, waist, n));
}

/// 切り替えなしのシャツワンピース（仮の決め B-48）: 台衿のボタンから同じ間隔で、いちばん下が裾の 15 cm 上。
#[test]
fn straight_buttons_run_from_the_stand_to_above_the_hem() {
    // 台衿のボタン 335、裾（前中心）−600、身頃のボタン 9 個
    let (top, hem, n) = (335.0, -600.0, 9);
    let (p, ys) = straight_button_heights(top, hem, n);
    assert_eq!(ys.len(), n);
    assert!((p - (335.0 + 600.0 - BUTTON_ABOVE_HEM) / 9.0).abs() < 1e-9);
    // 1 個目は台衿のボタンの p 下、あとも同じ間隔、最後は裾の `BUTTON_ABOVE_HEM` 上
    assert!((top - ys[0] - p).abs() < 1e-9);
    assert!(ys.windows(2).all(|w| (w[0] - w[1] - p).abs() < 1e-9));
    assert!((ys[n - 1] - hem - BUTTON_ABOVE_HEM).abs() < 1e-9);
    // 数を増やすと間隔は狭くなる。丈が短いと下限（4 cm）を割る（呼ぶ側が止める）
    assert!(straight_button_heights(top, hem, 14).0 < p);
    assert!(straight_button_heights(top, -50.0, 9).0 < BUTTON_PITCH_MIN);
    assert_eq!(STRAIGHT_BUTTONS_RANGE, (2, 14));
}
