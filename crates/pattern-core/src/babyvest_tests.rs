use super::*;
use crate::marker;

fn stitch(p: &Piece) -> Vec<&Path> {
    p.paths.iter().filter(|q| q.role == Role::Stitch).collect()
}

fn count(p: &Piece, role: Role) -> usize {
    p.paths.iter().filter(|q| q.role == role).count()
}

fn len_of(p: &Path) -> f64 {
    geom::length(&geom::sample(p, geom::PER))
}

fn bbox(c: &[P]) -> (f64, f64, f64, f64) {
    c.iter().fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)),
    )
}

/// 号の表の 胸囲・背丈・首回り（mm）: ベビー 50〜95 と、子ども 100〜150。pattern-web の表と同じ値
/// （首回りは製図に使わない。衿ぐりが首回りより大きいことを確かめるためだけに置く）。
const ROWS: [(f64, f64, f64); 12] = [
    (340.0, 150.0, 220.0),
    (420.0, 170.0, 230.0),
    (450.0, 190.0, 240.0),
    (480.0, 210.0, 250.0),
    (500.0, 230.0, 260.0),
    (510.0, 240.0, 265.0),
    (520.0, 250.0, 270.0),
    (560.0, 265.0, 280.0),
    (600.0, 280.0, 290.0),
    (640.0, 300.0, 300.0),
    (680.0, 320.0, 310.0),
    (740.0, 350.0, 320.0),
];

fn row(bust: f64, back_length: f64) -> BabyVestMeasurements {
    BabyVestMeasurements {
        bust,
        back_length,
        ease: ease_for(bust),
        below: below_for(back_length),
        shoulder: shoulder_for(bust),
        armhole: armhole_for(bust),
        ..Default::default()
    }
}

/// 完成形「丈の長いベビーベスト」の丈（app.js と同じ式）。
fn long_below(back_length: f64) -> f64 {
    (0.6 * back_length / 5.0).round() * 5.0
}

fn sizes() -> Vec<BabyVestMeasurements> {
    ROWS.iter().map(|&(b, l, _)| row(b, l)).collect()
}

/// 既定、完成形「丈の長いベビーベスト」（ウエストから裾まで = 背丈 × 0.6・裾の広がり 2 cm）、角ばった裾・広がりなし、
/// 大きい丸みと広がり、縫い代の端の値。
fn variants(m: &BabyVestMeasurements) -> Vec<BabyVestMeasurements> {
    vec![
        m.clone(),
        BabyVestMeasurements {
            below: long_below(m.back_length),
            flare: 20.0,
            ..m.clone()
        },
        BabyVestMeasurements {
            round: 0.0,
            flare: 0.0,
            ..m.clone()
        },
        BabyVestMeasurements {
            round: 50.0,
            flare: 30.0,
            ..m.clone()
        },
        BabyVestMeasurements {
            seam_allowance: 5.0,
            ..m.clone()
        },
        BabyVestMeasurements {
            seam_allowance: 12.0,
            ..m.clone()
        },
    ]
}

#[test]
fn default_babyvest_is_a_back_and_a_front() {
    let m = BabyVestMeasurements::default();
    // 既定はベビー 80 の行の値
    assert_eq!(m, row(480.0, 210.0));
    let (ps, info) = babyvest_pieces(&m).unwrap();
    assert_eq!(
        ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["BabyVestBack", "BabyVestFront"]
    );
    let (back, front) = (&ps[0], &ps[1]);
    // 後ろ: 裾・脇・袖ぐり・肩・衿ぐり・肩・袖ぐり・脇。前: 裾・脇・袖ぐり・肩・衿ぐり・前端・角の丸み
    assert_eq!(stitch(back).len(), 8);
    assert_eq!(stitch(front).len(), 7);
    assert_eq!(count(back, Role::AllowanceBase), 8);
    assert_eq!(count(front, Role::AllowanceBase), 7);
    assert_eq!(count(back, Role::Grain), 1);
    assert_eq!(count(front, Role::Grain), 1);
    assert_eq!(count(back, Role::Notch), 2);
    assert_eq!(count(front, Role::Notch), 0);
    assert_eq!(count(back, Role::Dart) + count(front, Role::Dart), 0);
    assert_eq!(back.labels[0].text_ja, "後ろ身頃（表 1・裏 1）");
    assert_eq!(front.labels[0].text_ja, "前身頃（表 2・裏 2）");
    assert_eq!(back.labels[0].text_en, "BABY VEST BACK");
    assert_eq!(front.labels[0].text_en, "BABY VEST FRONT");
    // 仕上がりの胸囲 60 cm・身幅 30 cm・着丈 30.5 cm
    assert_eq!(info.chest, 600.0);
    assert_eq!(info.width, 300.0);
    assert_eq!(info.length, 305.0);
    assert_eq!(info.shoulder, 230.0);
    // 衿ぐりの幅 = 2 × (胸囲 × 0.05 + 3.5 cm) = 11.8 cm
    assert!((info.neck_width - 118.0).abs() < 1e-9);
    // 肩の縫い目 = (11.5 − 5.9) ÷ cos 20°
    assert!((info.shoulder_seam - 56.0 / (20.0f64).to_radians().cos()).abs() < 1e-9);
    // 脇の長さ = 着丈 − 袖ぐりの深さ（広がりで長さは変わらない）
    assert!((info.side - 175.0).abs() < 1e-9);
    // 前の衿ぐりの下がり = (5.9 + 1.5) − 5.9 ÷ 3
    assert!((info.front_drop - (74.0 - 59.0 / 3.0)).abs() < 1e-9);
    assert!((info.front_edge - (305.0 - info.front_drop - 30.0)).abs() < 1e-9);
    // 輪郭の箱: 後ろは幅 32 cm（身幅 + 広がり × 2）、高さは 着丈 + 後ろの衿ぐりの上がり
    let c = geom::contour(back, Role::Stitch, geom::PER);
    let b = bbox(&c);
    assert!(
        (b.0 + 160.0).abs() < 0.01 && (b.2 - 160.0).abs() < 0.01,
        "{b:?}"
    );
    // （裾の曲線は、脇で少し上がる分だけ、まん中との間で 0.1 mm より小さく波打つ）
    assert!(
        b.1.abs() < 0.1 && (b.3 - (305.0 + 59.0 / 3.0)).abs() < 0.01,
        "{b:?}"
    );
    // 前は、後ろの右に、重ならないように
    let cf = geom::contour(front, Role::Stitch, geom::PER);
    let bf = bbox(&cf);
    assert!((bf.0 - (160.0 + GAP + 20.0)).abs() < 0.01, "{bf:?}");
    assert!((bf.2 - bf.0 - 160.0).abs() < 0.01, "{bf:?}");
    // 衿ぐりの一周・袖ぐりの一周は、大きすぎず小さすぎない
    assert!(
        info.neck_round > 300.0 && info.neck_round < 360.0,
        "{info:?}"
    );
    assert!(
        info.armhole_round > 270.0 && info.armhole_round < 330.0,
        "{info:?}"
    );
    assert!(info.front_armhole > info.back_armhole);
}

#[test]
fn pieces_match_each_other_in_every_size_and_shape() {
    for (base, &(_, _, neck)) in sizes().iter().zip(ROWS.iter()) {
        // 号の値では注意が出ない
        assert_eq!(warnings_babyvest(base), vec![], "{base:?}");
        for m in variants(base) {
            let (ps, info) = babyvest_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            let (back, front) = (&ps[0], &ps[1]);
            let (sb, sf) = (stitch(back), stitch(front));
            assert_eq!(sf.len(), if m.round > 0.0 { 7 } else { 6 });
            // 肩・脇は、前後で同じ長さ。左右も同じ
            assert!((len_of(sb[3]) - len_of(sf[3])).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[3]) - len_of(sb[5])).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[3]) - info.shoulder_seam).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[1]) - len_of(sf[1])).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[1]) - len_of(sb[7])).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[1]) - info.side).abs() < 1e-6, "{m:?}");
            // 脇の長さは、広がりを変えても 着丈 − 袖ぐりの深さ
            assert!(
                (info.side - (m.back_length + m.below - m.armhole)).abs() < 1e-6,
                "{m:?}"
            );
            assert!((len_of(sb[2]) - len_of(sb[6])).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[2]) - info.back_armhole).abs() < 1e-6, "{m:?}");
            assert!((len_of(sf[2]) - info.front_armhole).abs() < 1e-6, "{m:?}");
            assert!((len_of(sb[4]) - info.back_neck).abs() < 1e-6, "{m:?}");
            assert!((len_of(sf[4]) - info.front_neck).abs() < 1e-6, "{m:?}");
            assert!((len_of(sf[5]) - info.front_edge).abs() < 1e-6, "{m:?}");
            let hem = len_of(sb[0])
                + 2.0 * (len_of(sf[0]) + if m.round > 0.0 { len_of(sf[6]) } else { 0.0 });
            assert!((hem - info.hem_round).abs() < 1e-6, "{m:?}");
            // 胸の線での幅: 後ろは身幅、前は身幅の半分（4 枚で 胸囲 + ゆとり）
            let yc = m.back_length + m.below - m.armhole;
            let cb = geom::contour(back, Role::Stitch, geom::PER);
            let cf = geom::contour(front, Role::Stitch, geom::PER);
            let wide = |c: &[P]| {
                let xs: Vec<f64> = c
                    .iter()
                    .filter(|q| (q.1 - yc).abs() < 1e-6)
                    .map(|q| q.0)
                    .collect();
                xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            };
            let bb = bbox(&cb);
            let bf = bbox(&cf);
            assert!((wide(&cb) - (m.bust + m.ease) / 4.0).abs() < 1e-6, "{m:?}");
            assert!(
                (wide(&cf) - bf.0 - (m.bust + m.ease) / 4.0).abs() < 1e-6,
                "{m:?}"
            );
            assert!((info.chest - (m.bust + m.ease)).abs() < 1e-9);
            // 後ろは左右対称、裾は y = 0 から下へ出ない
            assert!((bb.0 + bb.2).abs() < 1e-6, "{m:?}");
            assert!(bb.1 > -0.5 && bf.1 > -0.5, "{m:?} {bb:?} {bf:?}");
            // 着丈: 後ろ中心で、衿ぐりから裾まで
            let ys: Vec<f64> = cb
                .iter()
                .filter(|q| q.0.abs() < 1e-6)
                .map(|q| q.1)
                .collect();
            let top = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            assert!((top - info.length).abs() < 1e-6, "{m:?}");
            // 2 つのパーツは重ならない（縫い代を付けても）
            assert!(bf.0 - bb.2 > 2.0 * m.seam_allowance + 1.0, "{m:?}");
            for p in [back, front] {
                let c = geom::contour(p, Role::Stitch, geom::PER);
                assert!(!geom::self_intersects(&c), "{m:?} {}", p.name);
                assert!(geom::signed_area(&c) > 5e3, "{m:?} {}", p.name);
                let a = geom::contour(p, Role::AllowanceBase, geom::PER);
                assert_eq!(a, c);
                let cut = geom::remove_loops(geom::offset(&c, m.seam_allowance));
                assert!(!geom::self_intersects(&cut), "{m:?} {}", p.name);
                assert!(geom::signed_area(&cut) > geom::signed_area(&c));
                // 縫い代を付ける側の点は、輪郭の外
                assert!(geom::nearest_on(&c, p.outside).0 > 50.0);
                // 文字と地の目線は、輪郭の箱の中
                let b = bbox(&c);
                let at = (p.labels[0].at.x.value, p.labels[0].at.y.value);
                assert!(
                    at.0 > b.0 && at.0 < b.2 && at.1 > b.1 && at.1 < b.3,
                    "{m:?}"
                );
            }
            // 衿ぐりの一周は、首回り + 7 cm より大きい（服の上から着る）。袖ぐりの一周は 胸囲 × 0.5 より大きい
            assert!(info.neck_round > neck + 70.0, "{m:?} {info:?}");
            assert!(info.armhole_round > 0.5 * m.bust, "{m:?} {info:?}");
            assert!(info.armhole_round < 0.72 * m.bust, "{m:?} {info:?}");
            // 肩の縫い目は 4 cm 以上（返すときに前身頃を通す）
            assert!(info.shoulder_seam >= 40.0, "{m:?} {info:?}");
        }
    }
}

#[test]
fn armhole_and_neck_follow_the_formula() {
    let m = BabyVestMeasurements::default();
    let f = frame(&m);
    // 肩の点・肩先・脇の上の点
    assert!((f.n.0 - 59.0).abs() < 1e-9 && (f.n.1 - (305.0 + 59.0 / 3.0)).abs() < 1e-9);
    assert!((f.s.0 - 115.0).abs() < 1e-9);
    assert!((f.n.1 - f.s.1 - 56.0 * (20.0f64).to_radians().tan()).abs() < 1e-9);
    assert_eq!(f.u, (150.0, 175.0));
    // 裾の脇の点: 脇の長さを変えずに 1 cm 外へ
    assert!((f.h.0 - 160.0).abs() < 1e-9);
    assert!(((f.h.0 - f.u.0).hypot(f.h.1 - f.u.1) - 175.0).abs() < 1e-9);
    assert!(f.h.1 > 0.0 && f.h.1 < 0.5);
    // 袖ぐり: 通過点 4 個。前のほうが内へえぐる。曲線は肩先より外へ出ず、脇の上の点より下がらない
    for front in [false, true] {
        let pts = armhole_points(&f, front);
        assert_eq!(pts.len(), 4);
        assert_eq!(pts[0], f.u);
        assert_eq!(pts[3], f.s);
        let scoop = if front { FRONT_SCOOP } else { BACK_SCOOP };
        assert!((pts[2].0 - (f.s.0 - scoop)).abs() < 1e-9);
        let c = geom::spline_points(&pts, geom::PER);
        let lo = c.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
        assert!(
            lo > f.s.0 - scoop - 4.0 && lo <= f.s.0 - scoop + 1e-9,
            "{lo}"
        );
        assert!(c.iter().all(|q| q.1 > f.yc - 1.5), "{front}");
        assert!(c.iter().all(|q| q.0 < f.u.0 + 1e-6), "{front}");
    }
    // 衿ぐり: 後ろはだ円の下半分（後ろ中心で着丈の高さ）、前はだ円の 4 分の 1（前中心で水平に終わる）
    let bn = back_neck_points(&f);
    assert_eq!(bn.len(), 7);
    assert!((bn[3].0).abs() < 1e-9 && (bn[3].1 - 305.0).abs() < 1e-9);
    assert!((bn[0].0 - 59.0).abs() < 1e-9 && (bn[6].0 + 59.0).abs() < 1e-9);
    let fnk = front_neck_points(&f);
    assert_eq!(fnk.len(), 5);
    assert!((fnk[4].0).abs() < 1e-9 && (fnk[4].1 - (f.n.1 - 74.0)).abs() < 1e-9);
    for q in geom::spline_points(&fnk, geom::PER) {
        let e = (q.0 / f.nw).powi(2) + ((f.n.1 - q.1) / f.fd).powi(2);
        assert!((e - 1.0).abs() < 0.02, "{q:?} {e}");
    }
    // 前の裾の角: 半径どおりの円
    for q in geom::spline_points(&corner_points(&f), geom::PER) {
        let d = (q.0 - 30.0).hypot(q.1 - 30.0);
        assert!((d - 30.0).abs() < 0.1, "{q:?} {d}");
    }
    // 袖ぐりの深さを深くすると、袖ぐりが長く、脇が短くなる。衿ぐり・肩は変わらない
    let (_, a) = babyvest_pieces(&m).unwrap();
    let (_, b) = babyvest_pieces(&BabyVestMeasurements {
        armhole: 150.0,
        ..m.clone()
    })
    .unwrap();
    assert!(b.armhole_round > a.armhole_round + 35.0);
    assert!((a.side - b.side - 20.0).abs() < 1e-9);
    assert_eq!(
        (a.neck_round, a.shoulder_seam),
        (b.neck_round, b.shoulder_seam)
    );
    // ゆとりを変えると、身幅だけが変わる（衿ぐり・肩は胸囲から）
    let (_, c) = babyvest_pieces(&BabyVestMeasurements {
        ease: 160.0,
        ..m.clone()
    })
    .unwrap();
    assert_eq!(c.width, 320.0);
    assert_eq!(
        (a.neck_round, a.shoulder_seam),
        (c.neck_round, c.shoulder_seam)
    );
}

#[test]
fn babyvest_refuses_values_out_of_range() {
    let d = BabyVestMeasurements::default();
    let err = |m: BabyVestMeasurements| match babyvest_pieces(&m) {
        Err(e) => e,
        Ok(_) => panic!("断るはず: {m:?}"),
    };
    let cases: [(&str, BabyVestMeasurements, &str); 12] = [
        (
            "bust",
            BabyVestMeasurements {
                bust: 290.0,
                ..d.clone()
            },
            "胸囲は 30〜80 cm にしてください",
        ),
        (
            "bust",
            BabyVestMeasurements {
                bust: 810.0,
                ..d.clone()
            },
            "胸囲は 30〜80 cm にしてください",
        ),
        (
            "back_length",
            BabyVestMeasurements {
                back_length: 110.0,
                ..d.clone()
            },
            "背丈は 12〜40 cm にしてください",
        ),
        (
            "seam_allowance",
            BabyVestMeasurements {
                seam_allowance: 15.0,
                ..d.clone()
            },
            "縫い代は 0.5〜1.2 cm にしてください",
        ),
        (
            "bvest_ease",
            BabyVestMeasurements {
                ease: 30.0,
                ..d.clone()
            },
            "胸囲のゆとりは 4〜25 cm にしてください",
        ),
        (
            "bvest_below",
            BabyVestMeasurements {
                below: 10.0,
                ..d.clone()
            },
            "ウエストから裾までの丈は 2〜25 cm にしてください",
        ),
        (
            "bvest_shoulder",
            BabyVestMeasurements {
                shoulder: 410.0,
                ..d.clone()
            },
            "肩幅は 15〜40 cm にしてください",
        ),
        (
            "bvest_armhole",
            BabyVestMeasurements {
                armhole: 70.0,
                ..d.clone()
            },
            "袖ぐりの深さは 8〜26 cm にしてください",
        ),
        (
            "bvest_flare",
            BabyVestMeasurements {
                flare: 35.0,
                ..d.clone()
            },
            "裾の広がりは 0〜3 cm にしてください",
        ),
        (
            "bvest_round",
            BabyVestMeasurements {
                round: 65.0,
                ..d.clone()
            },
            "前の裾の角の丸みは 0〜6 cm にしてください",
        ),
        (
            "bvest_shoulder",
            BabyVestMeasurements {
                shoulder: 160.0,
                ..d.clone()
            },
            "肩幅 16.0 cm は、衿ぐりの幅 11.8 cm（胸囲から決まります）に対して狭く、肩の縫い目がなくなります（肩幅を 17.0 cm 以上にしてください）",
        ),
        (
            "bvest_shoulder",
            BabyVestMeasurements {
                shoulder: 290.0,
                ..d.clone()
            },
            "肩幅 29.0 cm は、身幅 30.0 cm（（胸囲 + ゆとり）÷ 2）に対して広く、袖ぐりが作れません（肩幅を 28.0 cm 以下にするか、ゆとりを大きくしてください）",
        ),
    ];
    for (field, m, reason) in cases {
        let e = err(m.clone());
        assert_eq!(e, (field.to_string(), reason.to_string()), "{m:?}");
    }
    // 知らせた値にすると作れる
    for shoulder in [170.0, 280.0] {
        babyvest_pieces(&BabyVestMeasurements {
            shoulder,
            ..d.clone()
        })
        .unwrap();
    }
    // 浅すぎる袖ぐり（腕が通らない）・深すぎる袖ぐり（脇がなくなる）
    let e = err(BabyVestMeasurements {
        armhole: 80.0,
        bust: 800.0,
        shoulder: 400.0,
        ease: 100.0,
        ..d.clone()
    });
    assert_eq!(e.0, "bvest_armhole");
    assert!(e.1.contains("浅く、腕が通りません"), "{e:?}");
    let e = err(BabyVestMeasurements {
        armhole: 210.0,
        below: 20.0,
        ..d.clone()
    });
    assert_eq!(
        e,
        (
            "bvest_armhole".to_string(),
            "袖ぐりの深さ 21.0 cm は、着丈 23.0 cm（背丈 + ウエストから裾まで）に対して深く、脇の縫い目がなくなります（袖ぐりの深さを 20.0 cm 以下にするか、丈を長くしてください）".to_string()
        )
    );
    // 前の裾の角の丸みが、前端に収まらない（短い丈）
    let e = err(BabyVestMeasurements {
        round: 60.0,
        bust: 700.0,
        back_length: 120.0,
        below: 20.0,
        armhole: 100.0,
        ..d.clone()
    });
    assert_eq!(
        e,
        (
            "bvest_round".to_string(),
            "前の裾の角の丸み 6.0 cm は、前端か裾に収まりません（5.5 cm 以下にしてください）"
                .to_string()
        )
    );
    // 数値でない値・負の値
    let e = err(BabyVestMeasurements {
        ease: f64::NAN,
        ..d.clone()
    });
    assert_eq!(
        e,
        (
            "bvest_ease".into(),
            "胸囲のゆとりが数値ではありません".into()
        )
    );
    let e = err(BabyVestMeasurements {
        flare: -1.0,
        ..d.clone()
    });
    assert_eq!(
        e,
        (
            "bvest_flare".into(),
            "裾の広がりは 0 以上にしてください".into()
        )
    );
}

#[test]
fn babyvest_warns_about_tight_shallow_and_long() {
    let d = BabyVestMeasurements::default();
    assert_eq!(warnings_babyvest(&d), vec![]);
    let w = warnings_babyvest(&BabyVestMeasurements {
        ease: 60.0,
        ..d.clone()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "bvest_ease");
    assert_eq!(
        w[0].1,
        "胸囲のゆとり 6.0 cm は小さく、服の上から着せにくくなります（胸囲 × 0.15 = 7.2 cm 以上が目安。前は留めないので、はだけやすくもなります）"
    );
    let w = warnings_babyvest(&BabyVestMeasurements {
        armhole: 110.0,
        ..d.clone()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(
        w[0],
        (
            "bvest_armhole".to_string(),
            "袖ぐりの深さ 11.0 cm は浅く、服の袖の上からは腕を通しにくく、わきに当たります（胸囲 ÷ 4 − 0.5 cm = 11.5 cm 以上が目安）".to_string()
        )
    );
    let w = warnings_babyvest(&BabyVestMeasurements {
        below: 150.0,
        ..d.clone()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(
        w[0],
        (
            "bvest_below".to_string(),
            "ウエストから裾までの丈 15.0 cm は長く、おしりの下まで来ます（背丈 × 0.7 = 14.7 cm までが目安。はいはい・おむつ替えのじゃまになり、座ると裾が持ち上がって前が開きます）".to_string()
        )
    );
    // 境の値では出ない
    for m in [
        BabyVestMeasurements {
            ease: 72.0,
            ..d.clone()
        },
        BabyVestMeasurements {
            armhole: 115.0,
            ..d.clone()
        },
        BabyVestMeasurements {
            below: 147.0,
            ..d.clone()
        },
    ] {
        assert_eq!(warnings_babyvest(&m), vec![], "{m:?}");
        babyvest_pieces(&m).unwrap();
    }
    // 完成形「丈の長いベビーベスト」（背丈 × 0.6）は、どの号でも注意が出ない
    for base in sizes() {
        let m = BabyVestMeasurements {
            below: long_below(base.back_length),
            flare: 20.0,
            ..base
        };
        assert_eq!(warnings_babyvest(&m), vec![], "{m:?}");
    }
}

#[test]
fn size_table_values_come_from_the_bust_and_back_length() {
    // 胸囲のゆとり・肩幅・袖ぐりの深さは胸囲から、ウエストから裾までは背丈から（5 mm 単位）
    let want: [(f64, f64, f64, f64); 12] = [
        (85.0, 70.0, 185.0, 95.0),
        (105.0, 75.0, 210.0, 115.0),
        (115.0, 85.0, 220.0, 125.0),
        (120.0, 95.0, 230.0, 130.0),
        (125.0, 105.0, 235.0, 135.0),
        (130.0, 110.0, 240.0, 140.0),
        (130.0, 115.0, 245.0, 140.0),
        (140.0, 120.0, 255.0, 150.0),
        (150.0, 125.0, 270.0, 160.0),
        (160.0, 135.0, 285.0, 170.0),
        (170.0, 145.0, 295.0, 180.0),
        (185.0, 160.0, 315.0, 195.0),
    ];
    for (&(bust, bl, _), w) in ROWS.iter().zip(want) {
        let got = (
            ease_for(bust),
            below_for(bl),
            shoulder_for(bust),
            armhole_for(bust),
        );
        assert_eq!(got, w, "{bust} {bl}");
    }
    // 号が上がると、身幅・着丈・肩幅・袖ぐりの深さ・衿ぐり・袖ぐりの一周は、小さくならない
    let infos: Vec<BabyVestInfo> = sizes()
        .iter()
        .map(|m| babyvest_pieces(m).unwrap().1)
        .collect();
    for w in infos.windows(2) {
        assert!(w[1].chest > w[0].chest);
        assert!(w[1].length > w[0].length);
        assert!(w[1].shoulder >= w[0].shoulder);
        assert!(w[1].neck_round > w[0].neck_round);
        // 袖ぐりの一周は、5 mm 単位の丸めで、となりの号より 3 mm まで小さくなることがある（肩幅だけが 5 mm 広がる号）
        assert!(w[1].armhole_round >= w[0].armhole_round - 3.0);
        assert!(w[1].side > w[0].side);
    }
    // 注意の境から離れている: ゆとりは 胸囲 × 0.15 より 2 cm 以上大きく、袖ぐりの深さは境より 1 cm 以上深く、丈は境より 2 cm 以上短い
    for m in sizes() {
        assert!(m.ease >= EASE_SOFT * m.bust + 20.0, "{m:?}");
        assert!(m.armhole >= m.bust / 4.0 - ARMHOLE_SOFT + 10.0, "{m:?}");
        assert!(m.below + 20.0 <= BELOW_SOFT * m.back_length, "{m:?}");
    }
}

#[test]
fn babyvest_cut_counts_and_extreme_values() {
    // 表と裏を同じ型紙で: 後ろ 2 枚（左右つないだ形）、前 4 枚（左右 × 表・裏）。接着芯はない
    assert_eq!(marker::cut_counts("BabyVestBack"), (2, false));
    assert_eq!(marker::cut_counts("BabyVestFront"), (4, true));
    assert_eq!(marker::fusible_counts("BabyVestBack"), None);
    assert_eq!(marker::fusible_counts("BabyVestFront"), None);
    // 範囲の端の組み合わせ: 作れる値では、輪郭も裁ち線も交わらない。作れない値は理由つきで断る（止まらない）
    let (mut ok, mut ng) = (0, 0);
    for bust in [BUST_RANGE.0, 480.0, BUST_RANGE.1] {
        for back_length in [BACK_RANGE.0, 210.0, BACK_RANGE.1] {
            for ease in [EASE_RANGE.0, EASE_RANGE.1] {
                for below in [BELOW_RANGE.0, BELOW_RANGE.1] {
                    for armhole in [armhole_for(bust) - 20.0, armhole_for(bust) + 30.0] {
                        for shoulder in [shoulder_for(bust) - 30.0, shoulder_for(bust) + 30.0] {
                            for (flare, round) in [(0.0, 0.0), (30.0, 60.0)] {
                                let m = BabyVestMeasurements {
                                    bust,
                                    back_length,
                                    seam_allowance: 10.0,
                                    ease,
                                    below,
                                    shoulder,
                                    armhole,
                                    flare,
                                    round,
                                };
                                match babyvest_pieces(&m) {
                                    Ok((ps, _)) => {
                                        ok += 1;
                                        for p in &ps {
                                            let c = geom::contour(p, Role::Stitch, 8);
                                            assert!(!geom::self_intersects(&c), "{m:?}");
                                            for sa in [SEAM_RANGE.0, SEAM_RANGE.1] {
                                                let cut = geom::remove_loops(geom::offset(&c, sa));
                                                assert!(!geom::self_intersects(&cut), "{m:?} {sa}");
                                            }
                                        }
                                    }
                                    Err((field, reason)) => {
                                        ng += 1;
                                        assert!(field.starts_with("bvest_"), "{m:?} {field}");
                                        assert!(!reason.is_empty());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(ok > 100 && ng > 0, "{ok} {ng}");
}
