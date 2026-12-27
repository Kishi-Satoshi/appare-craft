use super::*;
use crate::bodice::{BodiceMeasurements, bodice_block_opening, bodice_block_opening_upto};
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
    let l = tailored_front(&mut f, by, LAPEL_WIDTH).unwrap();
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
        let l = tailored_front(&mut f, by, LAPEL_WIDTH).unwrap();
        let ring = geom::contour(&f, Role::Stitch, geom::PER);
        assert!(!geom::self_intersects(&ring), "{name}");
        let bn = back_neck(&back);
        let up = tailored_collar(&l, bn, 1000.0, 300.0).unwrap();
        let un = tailored_under_collar(&l, bn, 2000.0, 300.0).unwrap();
        let d = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        for (c, cx) in [(&up, 1000.0), (&un, 2000.0)] {
            let (cb, sg, gn) = collar_attach_lengths(c).unwrap();
            assert!((cb - bn).abs() < 0.3, "{name}: {cb} {bn}");
            assert!((sg - d(l.snp, l.gorge)).abs() < 1e-6, "{name}");
            assert!((gn - d(l.gorge, l.notch)).abs() < 1e-6, "{name}");
            assert!((cb + sg + gn - bn - l.front_neck_length()).abs() < 0.3);
            // 半身: 後ろ中心（x = cx）がいちばん左で、縦の直線
            let ring = geom::contour(c, Role::Stitch, geom::PER);
            assert!(!geom::self_intersects(&ring), "{name}");
            let lo = ring.iter().map(|q| q.0).fold(f64::MAX, f64::min);
            assert!((lo - cx).abs() < 1e-9, "{name}");
            let st: Vec<&Path> = c.paths.iter().filter(|p| p.role == Role::Stitch).collect();
            assert_eq!(st.len(), 4);
            let cbl = geom::control_points(st[0]);
            let w = STAND
                + FALL
                + if c.name == "TailoredCollar" {
                    TURN_COLLAR
                } else {
                    0.0
                };
            assert_eq!(cbl, vec![(cx, 300.0 + w), (cx, 300.0)], "{name}");
            // 付け線と外回りは後ろ中心に直角（1° 以内。左右を合わせたとき角にならない）
            for (q, first) in [(st[1], true), (st[3], false)] {
                let v = geom::sample(q, 200);
                let (a, b) = if first {
                    (v[0], v[1])
                } else {
                    (v[v.len() - 1], v[v.len() - 2])
                };
                let ang = ((b.1 - a.1) / (b.0 - a.0)).atan().to_degrees();
                assert!(ang.abs() < 1.0, "{name} {} {ang}", c.name);
            }
            assert!(
                geom::length(&collar_outer(c).unwrap()) > cb + sg + 10.0,
                "{name}"
            );
        }
        // 付け線（後ろ中心 → 衿の終わり）は表衿と裏衿で同じ点。衿先だけ違う
        let st = |c: &Piece, k: usize| -> Vec<P> {
            let q: Vec<&Path> = c.paths.iter().filter(|p| p.role == Role::Stitch).collect();
            geom::control_points(q[k])
        };
        let moved = |v: Vec<P>| -> Vec<P> { v.iter().map(|q| (q.0 + 1000.0, q.1)).collect() };
        let near =
            |a: &[P], b: &[P]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| d(*p, *q) < 1e-9);
        assert!(near(&moved(st(&up, 1)), &st(&un, 1)), "{name}");
        assert!(near(&moved(st(&up, 2))[..3], &st(&un, 2)[..3]), "{name}");
        // 裏衿はステージ 1 の衿（左右つないだ線）の右半分と同じ線: 6 点の通過点が元の線の上にあり、間も 0.1 mm 以内
        let h = half(&l, bn);
        let old_arc = geom::spline_points(&full(&h.arc), 200);
        let old_outer = geom::spline_points(&full(&[h.outer[0], h.outer[1], h.tip]), 200);
        let un_st: Vec<&Path> = un.paths.iter().filter(|p| p.role == Role::Stitch).collect();
        for (q, old) in [(un_st[1], &old_arc), (un_st[3], &old_outer)] {
            assert_eq!(geom::control_points(q).len(), 6, "{name}");
            for p in geom::sample(q, 40) {
                let dd = geom::nearest_on(old, (p.0 - 2000.0, p.1 - 300.0)).0;
                assert!(dd < 0.1, "{name}: {dd}");
            }
        }
        // 返りの分: 表衿の外回りは裏衿の外回りから TURN_COLLAR（±0.15 mm）外。外回りも衿の前の端も、表衿が少し（3 mm 未満）長い
        let (ou, on) = (collar_outer(&up).unwrap(), collar_outer(&un).unwrap());
        let on: Vec<P> = on.iter().map(|q| (q.0 - 1000.0, q.1)).collect();
        for q in &ou {
            let dd = geom::nearest_on(&on, *q).0;
            assert!((dd - TURN_COLLAR).abs() < 0.15, "{name}: {dd}");
        }
        let (fu, fn_) = (st(&up, 2), st(&un, 2));
        let (eu, en) = (d(fu[2], fu[3]), d(fn_[2], fn_[3]));
        assert!((en - COLLAR_END).abs() < 1e-9, "{name}");
        assert!((1.5..TURN_COLLAR).contains(&(eu - en)), "{name}: {eu} {en}");
        let turn = ((fu[3].1 - fu[2].1).atan2(fu[3].0 - fu[2].0)
            - (fn_[3].1 - fn_[2].1).atan2(fn_[3].0 - fn_[2].0))
        .to_degrees();
        assert!(turn.abs() < 5.0, "{name}: {turn}");
        let longer = geom::length(&ou) - geom::length(&on);
        assert!((0.0..TURN_COLLAR).contains(&longer), "{name}: {longer}");
        // 地の目: 表衿は輪に平行（縦）、裏衿は 45°。印: 首の横の合印（付け線から 5 mm）と折り返り線
        let grain = |c: &Piece| {
            let g = c.paths.iter().find(|p| p.role == Role::Grain).unwrap();
            let v = geom::control_points(g);
            ((v[1].1 - v[0].1).atan2(v[1].0 - v[0].0).to_degrees(), v)
        };
        assert!((grain(&up).0 - 90.0).abs() < 1e-9, "{name}");
        assert!((grain(&un).0 - 45.0).abs() < 1e-9, "{name}");
        for c in [&up, &un] {
            let ring = geom::contour(c, Role::Stitch, geom::PER);
            for q in grain(c).1 {
                assert!(geom::nearest_on(&ring, q).0 > 3.0, "{name} {}", c.name);
            }
            let nt: Vec<Vec<P>> = c
                .paths
                .iter()
                .filter(|p| p.role == Role::Notch)
                .map(geom::control_points)
                .collect();
            assert_eq!(nt.len(), 2, "{name}");
            assert_eq!(nt[0][0], st(c, 2)[0], "{name}: 首の横");
            assert!((d(nt[0][0], nt[0][1]) - 5.0).abs() < 1e-9, "{name}");
        }
        assert!(up.labels[0].text_en.contains("(FOLD)") && !un.labels[0].text_en.contains("FOLD"));
    }
}

#[test]
fn under_collar_halves_mirror_at_the_centre_back() {
    // 裏衿は半身を左右 2 枚（marker の cut_counts で 2 枚目を裏返す）。裏返すと後ろ中心で合い、地の目は逆向きの 45°
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (mut f, back, by) = front_back(&m);
    let l = tailored_front(&mut f, by, LAPEL_WIDTH).unwrap();
    let un = tailored_under_collar(&l, back_neck(&back), 0.0, 0.0).unwrap();
    assert_eq!(crate::marker::cut_counts("TailoredUnderCollar"), (2, true));
    assert_eq!(crate::marker::cut_counts("TailoredCollar"), (2, false));
    assert_eq!(crate::marker::fold_counts("TailoredCollar"), (1, false));
    for n in ["TailoredCollar", "TailoredUnderCollar"] {
        assert_eq!(crate::marker::fusible_counts(n), Some((2, true)));
    }
    let ring = geom::contour(&un, Role::Stitch, geom::PER);
    let mirrored: Vec<P> = ring.iter().map(|&q| mir(q)).collect();
    // 後ろ中心の辺（x = 0）は裏返しても同じ線、ほかの点は左右対称の位置（x の符号だけ違う）
    let on_cb = |v: &[P]| -> Vec<f64> {
        let mut y: Vec<f64> = v.iter().filter(|q| q.0.abs() < 1e-9).map(|q| q.1).collect();
        y.sort_by(f64::total_cmp);
        vec![y[0], y[y.len() - 1]]
    };
    assert_eq!(on_cb(&ring), vec![0.0, STAND + FALL]);
    assert_eq!(on_cb(&ring), on_cb(&mirrored));
    assert!(ring.iter().all(|q| q.0 >= 0.0) && mirrored.iter().all(|q| q.0 <= 0.0));
    assert!(
        (geom::signed_area(&ring) + geom::signed_area(&mirrored)).abs() < 1e-6,
        "裏返した半身は同じ大きさ"
    );
    // 並べるとき: 45° の地の目線を x に向けて回し、2 枚目は上下に裏返す（地の目は同じ向きのまま）
    let g = geom::control_points(un.paths.iter().find(|p| p.role == Role::Grain).unwrap());
    let t = crate::marker::bias_turn((g[0], g[1])).unwrap();
    let (a, b) = (t(g[0]), t(g[1]));
    assert!((a.1 - b.1).abs() < 1e-9 && b.0 - a.0 > 40.0);
    assert!(crate::marker::bias_turn(((0.0, 0.0), (0.0, 50.0))).is_none());
    assert!(crate::marker::bias_turn(((0.0, 0.0), (50.0, 40.0))).is_none());
}

#[test]
fn lapel_facing_copies_the_front_edge_and_gorge() {
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, _, by) = front_back(&m);
    let mut f = plain.clone();
    let l = tailored_front(&mut f, by, LAPEL_WIDTH).unwrap();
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
    // 前端線（J-40）: 裾・折り返り止まり・衿の終わりは身頃と同じ点。ラペルの外回りは身頃の外回りから
    // 0（折り返り止まり）→ TURN_LAPEL（TURN_RAMP から先）外。ラペルの先はゴージ線の上のまま外へ
    let (be, fe) = (up(bo.center), geom::control_points(fo.edge));
    let n = be.len();
    assert_eq!(fe.len(), n);
    for i in [0, 1, n - 1] {
        assert!(close(&be[i..=i], &fe[i..=i]), "{i}");
    }
    let d = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let mut s = 0.0;
    let mut prev = 0.0;
    for i in 2..n - 1 {
        s += d(be[i], be[i - 1]);
        let off = geom::nearest_on(&be[1..n - 1], fe[i]).0;
        let dd = d(be[i], fe[i]);
        if i < n - 2 {
            assert!((off - dd).abs() < 0.02, "{i}: 外回りに直角 {off} {dd}");
        }
        assert!(off >= prev - 1e-9 && off <= TURN_LAPEL + 1e-9, "{i}: {off}");
        if s >= TURN_RAMP {
            assert!((off - TURN_LAPEL).abs() < 0.02, "{i}: {off}");
        }
        // 身頃の外（前端の外 = x の小さい側）へ
        assert!(fe[i].0 < be[i].0, "{i}");
        prev = off;
    }
    assert!(s > 2.0 * TURN_RAMP);
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    assert!(
        cross(be[n - 1], be[n - 2], fe[n - 2]).abs() < 1e-6,
        "ゴージ線の上"
    );
    let top = d(fe[n - 1], fe[n - 2]) - d(be[n - 1], be[n - 2]);
    assert!((1.0..2.0 * TURN_LAPEL).contains(&top), "{top}");
    // 身頃の前端線は変わらない（見返しだけ大きい）
    assert_eq!(facing_edge(&l, &be[..4]), be[..4].to_vec());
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
        tailored_front(&mut closed, by, LAPEL_WIDTH).unwrap_err().0,
        "tailored_collar"
    );
    // 折り返り止まりが衿ぐりに近すぎる・裾に近すぎる
    let (f, _, _) = front_back(&m);
    let top = outline::body_outline(&f, Role::Stitch)
        .map(|o| geom::control_points(o.center)[2].1)
        .unwrap();
    for y in [top - 10.0, -230.0, f64::NAN] {
        let mut g = f.clone();
        assert!(tailored_front(&mut g, y, LAPEL_WIDTH).is_err(), "{y}");
        assert_eq!(g, f, "作れないときは身頃を変えない");
    }
}

#[test]
fn button_style_heights_are_centred_on_the_waist() {
    // ボタンの型（J-43）: ウエストをまん中に 10 cm おき
    assert_eq!(style_button_heights(1, -15.0), vec![-15.0]);
    assert_eq!(style_button_heights(2, -15.0), vec![35.0, -65.0]);
    assert_eq!(style_button_heights(3, 0.0), vec![100.0, 0.0, -100.0]);
    // ボタンの印の置き換え: 線の並びの同じ所に、数だけ入れ替わる。ほかの線はそのまま
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, _, _) = front_back(&m);
    let at = plain.paths.iter().position(is_button_mark).unwrap();
    assert_eq!(plain.paths.iter().filter(|p| is_button_mark(p)).count(), 4);
    let mut f = plain.clone();
    let ys = style_button_heights(2, -15.0);
    assert!(set_buttons(&mut f, &ys));
    assert_eq!(f.paths.len(), plain.paths.len() - 2);
    assert_eq!(f.paths[..at], plain.paths[..at]);
    assert_eq!(f.paths[at + 2..], plain.paths[at + 4..]);
    for (k, y) in ys.iter().enumerate() {
        assert_eq!(
            geom::control_points(&f.paths[at + k]),
            vec![(-2.0, *y), (10.0, *y)]
        );
    }
    // 前あきのない身頃には印がないので何もしない
    let mut closed = bodice_block_opening(&m, 0.0, 0.0, 0.0, 0, 0.0).unwrap()[0].clone();
    let before = closed.clone();
    assert!(!set_buttons(&mut closed, &ys));
    assert_eq!(closed, before);
}

#[test]
fn lapel_width_and_low_break_keep_the_collar_matching() {
    // ラペルの幅（J-44）5.5〜9.5 cm × 折り返り止まり（胸の高さ・ボタンの型 1〜3）: ラペルの先は折り返り線から幅の分、
    // 衿の付け線は身頃の衿ぐりと同じ長さ、見返しも作れる。範囲の外は理由つきで作れない（身頃は変えない）
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, back, by) = front_back(&m);
    let hem =
        geom::control_points(outline::body_outline(&plain, Role::Stitch).unwrap().center)[0].1;
    let bn = back_neck(&back);
    let mut breaks = vec![by];
    for k in 1..=STYLE_BUTTONS_MAX {
        breaks.push(style_button_heights(k, hem + m.below_waist)[0] + BREAK_ABOVE_BUTTON);
    }
    for &y in &breaks {
        for w in [55.0, 65.0, 75.0, 85.0, 95.0] {
            let mut f = plain.clone();
            let l = tailored_front(&mut f, y, w).unwrap_or_else(|e| panic!("{y} {w}: {e:?}"));
            assert!((l.frame(l.peak).1 - w).abs() < 1e-9, "{y} {w}");
            assert!((l.brk.1 - y).abs() < 1e-9 && l.frame(l.brk).1.abs() < 1e-9);
            for c in [
                tailored_collar(&l, bn, 0.0, 0.0).unwrap(),
                tailored_under_collar(&l, bn, 0.0, 0.0).unwrap(),
            ] {
                let (cb, sg, gn) = collar_attach_lengths(&c).unwrap();
                assert!((cb - bn).abs() < 1.0, "{y} {w}: {cb} {bn}");
                assert!((cb + sg + gn - bn - l.front_neck_length()).abs() < 1.0);
            }
            front_long_facing_lapel(&m, 60.0, 0.0, &f, 0.0, Some(&l))
                .unwrap_or_else(|e| panic!("{y} {w}: {e:?}"));
            // 折り返したラペル（J-45）: 折り返り止まりと折り返り線の上の端は動かず、ラペルの先は折り返り線の身頃の側へ幅の分
            let fl = folded_lapel(&f).unwrap();
            assert_eq!(fl[0], l.brk);
            assert_eq!(fl[fl.len() - 1], l.roll_top);
            let pk = l.frame(fl[fl.len() - 3]);
            assert!((pk.1 + w).abs() < 1e-6 && (pk.0 - l.frame(l.peak).0).abs() < 1e-6);
            assert!(fl.iter().all(|&p| l.frame(p).1 < 1e-6), "{y} {w}");
        }
    }
    assert!(folded_lapel(&plain).is_none(), "ラペルのない身頃");
    for w in [54.0, 96.0, f64::NAN] {
        let mut g = plain.clone();
        assert_eq!(tailored_front(&mut g, by, w).unwrap_err().0, "lapel_width");
        assert_eq!(g, plain);
    }
}

#[test]
fn gorge_height_and_peaked_lapel_keep_the_collar_matching() {
    // ゴージの高さ（J-48）3〜5 cm × 刻みつき／ピークド（J-47）× 幅 × 折り返り止まり:
    // 既定（4 cm・刻みつき）は `tailored_front` と同じ。ゴージの角は首の横から折り返り線に平行にその長さ、
    // 衿の付け線は身頃の衿ぐりと同じ長さ。ピークドは衿の終わりとゴージ線はそのまま、ラペルの先だけ肩の側へ上がり、
    // 衿先はラペルの先より下で、衿はラペルの上の辺にかからない。見返しも作れる
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    let (plain, back, by) = front_back(&m);
    let hem =
        geom::control_points(outline::body_outline(&plain, Role::Stitch).unwrap().center)[0].1;
    let bn = back_neck(&back);
    let (mut a, mut b) = (plain.clone(), plain.clone());
    let la = tailored_front(&mut a, by, LAPEL_WIDTH).unwrap();
    let lb = tailored_front_spec(&mut b, by, LapelSpec::default()).unwrap();
    assert_eq!((&a, &la), (&b, &lb));
    assert_eq!(la.collar_end(), (NOTCH_ANGLE_DEG, COLLAR_END));
    let mut breaks = vec![by];
    for k in 1..=STYLE_BUTTONS_MAX {
        breaks.push(style_button_heights(k, hem + m.below_waist)[0] + BREAK_ABOVE_BUTTON);
    }
    for &y in &breaks {
        for width in [55.0, 75.0, 95.0] {
            for gorge_depth in [GORGE_DEPTH_RANGE.0, GORGE_DEPTH, GORGE_DEPTH_RANGE.1] {
                let tag = format!("{y} {width} {gorge_depth}");
                let spec = |peaked| LapelSpec {
                    width,
                    gorge_depth,
                    peaked,
                    dims: LapelDims::default(),
                };
                let (mut fn_, mut fp) = (plain.clone(), plain.clone());
                let ln = tailored_front_spec(&mut fn_, y, spec(false))
                    .unwrap_or_else(|e| panic!("{tag}: {e:?}"));
                let lp = tailored_front_spec(&mut fp, y, spec(true))
                    .unwrap_or_else(|e| panic!("{tag}: {e:?}"));
                // ゴージの角・衿の終わり・折り返り線は型で変わらない
                assert_eq!(
                    (ln.gorge, ln.notch, ln.roll_top, ln.brk),
                    (lp.gorge, lp.notch, lp.roll_top, lp.brk),
                    "{tag}"
                );
                let (s, g) = (ln.frame(ln.snp), ln.frame(ln.gorge));
                assert!(
                    (g.0 - s.0 - gorge_depth).abs() < 1e-9 && (g.1 - s.1).abs() < 1e-9,
                    "{tag}"
                );
                for (l, f) in [(&ln, &fn_), (&lp, &fp)] {
                    assert!((l.frame(l.peak).1 - width).abs() < 1e-9, "{tag}");
                    for (c, turn) in [
                        (tailored_collar(l, bn, 0.0, 0.0).unwrap(), TURN_COLLAR),
                        (tailored_under_collar(l, bn, 0.0, 0.0).unwrap(), 0.0),
                    ] {
                        let (cb, sg, gn) = collar_attach_lengths(&c).unwrap();
                        assert!((cb - bn).abs() < 1.0, "{tag}: {cb} {bn}");
                        assert!((sg - gorge_depth).abs() < 1e-6, "{tag}");
                        assert!(
                            (cb + sg + gn - bn - l.front_neck_length()).abs() < 1.0,
                            "{tag}"
                        );
                        if l.peaked {
                            assert!(
                                collar_lapel_clearance(l, bn, turn) >= PEAK_CLEAR,
                                "{tag}: {}",
                                collar_lapel_clearance(l, bn, turn)
                            );
                        }
                    }
                    front_long_facing_lapel(&m, 60.0, 0.0, f, 0.0, Some(l))
                        .unwrap_or_else(|e| panic!("{tag}: {e:?}"));
                }
                // ピークド: ラペルの先は衿の終わりより肩の側、衿先はそれより下、衿の前の端は 1.5〜2.5 cm
                let (nt, tip, pk) = collar_tip_frame(&lp);
                let (_, end) = lp.collar_end();
                assert!(
                    pk.0 < nt.0 - 15.0 && pk.0 + PEAK_ABOVE_TIP <= tip.0 + 1e-9,
                    "{tag}"
                );
                assert!(
                    (PEAK_COLLAR_END_MIN..=PEAK_COLLAR_END).contains(&end),
                    "{tag}"
                );
                assert!((pk.0 - nt.0).hypot(pk.1 - nt.1) > end + 8.0, "{tag}");
                // 折り返したラペルの先は肩線より下
                let sh = lp.frame(
                    geom::control_points(
                        outline::body_outline(&fp, Role::Stitch).unwrap().shoulder,
                    )[1],
                );
                let k = ((-width - s.1) / (sh.1 - s.1)).clamp(0.0, 1.0);
                assert!(
                    pk.0 >= s.0 + (sh.0 - s.0) * k + PEAK_BELOW_SHOULDER - 1e-9,
                    "{tag}"
                );
            }
        }
    }
    for x in [
        GORGE_DEPTH_RANGE.0 - 1.0,
        GORGE_DEPTH_RANGE.1 + 1.0,
        f64::NAN,
    ] {
        let mut g = plain.clone();
        let spec = LapelSpec {
            gorge_depth: x,
            ..LapelSpec::default()
        };
        assert_eq!(
            tailored_front_spec(&mut g, by, spec).unwrap_err().0,
            "gorge_depth"
        );
        assert_eq!(g, plain);
    }
}

#[test]
fn double_breasted_front_buttons_lapel_and_facing() {
    // ダブルの前合わせ（J-55〜J-57）: 持ち出しを広げた身頃は、狭い持ち出しでは今までの関数と同じ。
    // ボタンは 2 列の印に置き換わり、ラペルと衿・見返しがそのまま作れる
    let mut m = BodiceMeasurements::default();
    jacket(&mut m);
    // 今までの範囲の持ち出しは同じ型紙。範囲の外は、上限を広げたときだけ作れる
    for ext in [0.0, 10.0, 20.0, 30.0] {
        let n = if ext == 0.0 { 0 } else { 4 };
        assert_eq!(
            bodice_block_opening_upto(&m, 0.0, 0.0, ext, n, 0.0, DB_EXTENSION).unwrap(),
            bodice_block_opening(&m, 0.0, 0.0, ext, n, 0.0).unwrap(),
            "{ext}"
        );
    }
    assert!(bodice_block_opening(&m, 0.0, 0.0, DB_EXTENSION, 2, 20.0).is_err());
    assert!(
        bodice_block_opening_upto(&m, 0.0, 0.0, DB_EXTENSION + 1.0, 2, 20.0, DB_EXTENSION).is_err()
    );
    assert!(bodice_block_opening_upto(&m, 0.0, 0.0, 5.0, 2, 20.0, DB_EXTENSION).is_err());
    let ps = bodice_block_opening_upto(&m, 0.0, 0.0, DB_EXTENSION, 2, DB_BUTTON_IN, DB_EXTENSION)
        .unwrap();
    let (plain, back) = (ps[0].clone(), ps[1].clone());
    let narrow = bodice_block_opening(&m, 0.0, 0.0, 20.0, 2, DB_BUTTON_IN).unwrap();
    // 後ろ身頃は持ち出しに関わらない。前身頃は前端だけ外へ出る
    assert_eq!(back, narrow[1]);
    let edge =
        |f: &Piece| geom::control_points(outline::body_outline(f, Role::Stitch).unwrap().center);
    let (e, e0) = (edge(&plain), edge(&narrow[0]));
    assert_eq!(e.len(), 3);
    assert!((e[0].0 + DB_EXTENSION).abs() < 1e-9 && (e[1].0 + DB_EXTENSION).abs() < 1e-9);
    assert_eq!(e[2], e0[2]);
    assert!((e[0].1 - e0[0].1).abs() < 1e-9);
    // ボタンの印: 1 段につき 3 本（穴の線・十字の横・十字の縦）を、元の印の所に入れる
    let off = double_button_offset(DB_EXTENSION);
    assert_eq!(off, DB_EXTENSION - DB_BUTTON_IN);
    let at = plain.paths.iter().position(is_button_mark).unwrap();
    let hem = e[0].1;
    for rows in 1..=STYLE_BUTTONS_MAX {
        let ys = style_button_heights(rows, hem + m.below_waist);
        let mut f = plain.clone();
        assert!(set_buttons_double(&mut f, &ys, off));
        assert_eq!(f.paths.len(), plain.paths.len() - 2 + 3 * rows);
        assert_eq!(f.paths[..at], plain.paths[..at]);
        assert_eq!(f.paths[at + 3 * rows..], plain.paths[at + 2..]);
        assert!(!f.paths.iter().any(is_button_mark));
        let (holes, inner) = double_buttons(&f, off);
        assert_eq!(holes, ys.iter().map(|&y| (-off, y)).collect::<Vec<_>>());
        assert_eq!(inner, ys.iter().map(|&y| (off, y)).collect::<Vec<_>>());
        for (k, y) in ys.iter().enumerate() {
            assert_eq!(
                geom::control_points(&f.paths[at + 3 * k]),
                vec![(-off - 2.0, *y), (-off + 10.0, *y)]
            );
            assert_eq!(
                geom::control_points(&f.paths[at + 3 * k + 2]),
                vec![(off, *y - 5.0), (off, *y + 5.0)]
            );
        }
        // ラペル（刻みつき・ピークド）と衿、見返し。折り返り止まりは広い前端の上
        let bn = back_neck(&back);
        for peaked in [false, true] {
            let mut g = f.clone();
            let l = tailored_front_spec(
                &mut g,
                ys[0] + BREAK_ABOVE_BUTTON,
                LapelSpec {
                    peaked,
                    ..LapelSpec::default()
                },
            )
            .unwrap_or_else(|e| panic!("{rows} {peaked}: {e:?}"));
            assert!((l.brk.0 + DB_EXTENSION).abs() < 1e-9);
            assert!((l.frame(l.peak).1 - LAPEL_WIDTH).abs() < 1e-9);
            // 印は折り返り線の合印と取り違えない（折り返したラペルが読める）し、ボタンの印もそのまま
            let fl = folded_lapel(&g).unwrap();
            assert_eq!(fl[0], l.brk);
            assert_eq!(double_buttons(&g, off), (holes.clone(), inner.clone()));
            let c = tailored_collar(&l, bn, 0.0, 0.0).unwrap();
            let (cb, sg, gn) = collar_attach_lengths(&c).unwrap();
            assert!((cb + sg + gn - bn - l.front_neck_length()).abs() < 1.0);
            // 見返し幅 6 cm: 内側の縦線は前中心から 6 cm（内の列の 2 cm 内）
            let fac =
                front_long_facing_lapel(&m, off + DB_BUTTON_CLEAR, 0.0, &g, 0.0, Some(&l)).unwrap();
            let fo = outline::long_facing_outline(&fac, Role::Stitch).unwrap();
            for q in geom::control_points(fo.drop) {
                assert!((q.0 - off - DB_BUTTON_CLEAR).abs() < 1e-9);
            }
        }
    }
    // 前あきのない身頃には印がないので何もしない
    let mut closed = bodice_block_opening(&m, 0.0, 0.0, 0.0, 0, 0.0).unwrap()[0].clone();
    let before = closed.clone();
    assert!(!set_buttons_double(&mut closed, &[0.0], off));
    assert_eq!(closed, before);
}

#[test]
fn scaled_dims_keep_adult_values_and_match_the_collar_at_child_sizes() {
    // 衿とラペルの決まった長さ（S-21）: 既定と 1 倍は大人の定数そのまま
    let d = LapelDims::default();
    assert_eq!(
        (d.stand, d.fall, d.roll_in, d.gorge_drop, d.notch),
        (STAND, FALL, ROLL_IN, GORGE_DROP, NOTCH)
    );
    assert_eq!(
        (d.collar_end, d.bulge, d.roll_min),
        (COLLAR_END, LAPEL_BULGE, ROLL_MIN)
    );
    assert_eq!(d.tilt().to_bits(), tilt().to_bits());
    assert_eq!(LapelSpec::default().dims, d);
    for peaked in [false, true] {
        assert_eq!(LapelDims::scaled(1.0, peaked), d);
        assert_eq!(LapelDims::scaled(f64::NAN, peaked), d);
        assert_eq!(LapelDims::scaled(0.0, peaked), d);
    }
    // 子ども 100（肩幅 26 cm ÷ 37 cm）: 1 mm 単位。折り返り線の上の端は 衿腰 − 5 mm
    let k = LapelDims::scaled(260.0 / 370.0, false);
    assert_eq!((k.stand, k.fall, k.roll_in), (18.0, 28.0, 13.0));
    assert_eq!((k.gorge_drop, k.notch, k.collar_end), (21.0, 25.0, 22.0));
    assert_eq!((k.bulge, k.roll_min), (5.0, 70.0));
    // ピークドラペルは先の形（刻みの位置）を大人のままにする
    assert_eq!(LapelDims::scaled(260.0 / 370.0, true).notch, NOTCH);
    // ボタンの間隔と、ダブルの列を選べる形は、大人の値で今までと同じ
    assert_eq!(
        style_button_heights_pitch(3, 0.0, 65.0),
        vec![65.0, 0.0, -65.0]
    );
    for n in 1..=STYLE_BUTTONS_MAX {
        assert_eq!(
            style_button_heights_pitch(n, -15.0, BUTTON_PITCH),
            style_button_heights(n, -15.0)
        );
    }
    assert_eq!(
        double_button_offset_in(DB_EXTENSION, DB_BUTTON_IN),
        double_button_offset(DB_EXTENSION)
    );
    assert_eq!(double_button_offset_in(40.0, 15.0), 25.0);
    // 子どもの大きさの身頃: 衿の付け線は衿ぐりと同じ長さ、後ろ中心の幅は 衿腰 + 衿幅（表衿は返りの分だけ広い）
    for (name, bust, sh, bl, neck) in [
        ("100", 520.0, 260.0, 250.0, 270.0),
        ("130", 640.0, 320.0, 300.0, 300.0),
        ("150", 740.0, 360.0, 350.0, 320.0),
    ] {
        let m = BodiceMeasurements {
            bust,
            waist: bust - 56.0,
            back_length: bl,
            shoulder_width: sh,
            neck,
            bust_ease: 150.0,
            below_waist: 180.0,
            top_hem: 40.0,
            ..BodiceMeasurements::default()
        };
        let ps = bodice_block_opening(&m, 0.0, 0.0, 15.0, 2, 0.0).unwrap();
        let (plain, back) = (ps[0].clone(), ps[1].clone());
        let bn = back_neck(&back);
        for peaked in [false, true] {
            let dims = LapelDims::scaled(sh / 370.0, peaked);
            let mut f = plain.clone();
            let l = tailored_front_spec(
                &mut f,
                bl - bust / 4.0,
                LapelSpec {
                    width: 60.0,
                    gorge_depth: 35.0,
                    peaked,
                    dims,
                },
            )
            .unwrap_or_else(|e| panic!("{name} {peaked}: {e:?}"));
            assert_eq!(l.dims, dims);
            if !peaked {
                let d = (l.peak.0 - l.notch.0).hypot(l.peak.1 - l.notch.1);
                assert!((d - dims.notch).abs() < 1e-6, "{name}: {d}");
                assert_eq!(l.collar_end().1, dims.collar_end);
            }
            let up = tailored_collar(&l, bn, 1000.0, 300.0).unwrap();
            let un = tailored_under_collar(&l, bn, 2000.0, 300.0).unwrap();
            for (c, turn) in [(&up, TURN_COLLAR), (&un, 0.0)] {
                let (cb, sg, gn) = collar_attach_lengths(c).unwrap();
                assert!((cb - bn).abs() < 0.3, "{name}: {cb} {bn}");
                assert!((cb + sg + gn - bn - l.front_neck_length()).abs() < 0.3);
                let st: Vec<&Path> = c.paths.iter().filter(|p| p.role == Role::Stitch).collect();
                let cbl = geom::control_points(st[0]);
                assert!(
                    (cbl[0].1 - cbl[1].1 - dims.stand - dims.fall - turn).abs() < 1e-9,
                    "{name}"
                );
                let ring = geom::contour(c, Role::Stitch, geom::PER);
                assert!(!geom::self_intersects(&ring), "{name}");
            }
        }
    }
}
