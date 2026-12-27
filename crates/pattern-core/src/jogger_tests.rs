use super::*;
use crate::geom;

fn stitch(p: &Piece) -> Vec<geom::P> {
    geom::contour(p, Role::Stitch, geom::PER)
}

fn bbox(c: &[geom::P]) -> (f64, f64, f64, f64) {
    c.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
}

/// 既定（G-01〜G-07）: 前パンツ・後ろパンツ・ウエストベルト・裾のリブ。脚はリブの幅だけ短く、裾は折り代なし。
#[test]
fn default_pieces_and_lengths() {
    let (m, o) = (default_measurements(), JoggerOptions::default());
    let (ps, info) = jogger_pieces(&m, &o).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "FrontPants",
            "BackPants",
            "JoggerWaistFront",
            "JoggerWaistBack",
            "AnkleRib"
        ]
    );
    for p in &ps[..2] {
        let b = bbox(&stitch(p));
        assert!(b.1.abs() < 1e-9);
        assert!(b.3 >= m.length - o.hem_rib + 10.0 - 1e-9);
        // 裾に折り代の延長がない: 縫い代の元線は仕上がり線と同じ
        let a = bbox(&geom::contour(p, Role::AllowanceBase, geom::PER));
        assert!((a.1 - b.1).abs() < 1e-9 && (a.3 - b.3).abs() < 1e-9);
        assert!(!p.paths.iter().any(|q| q.role == Role::Dart));
        assert!(!geom::self_intersects(&stitch(p)));
    }
    assert_eq!(info.cuff_length, 240.0);
    assert_eq!(info.elastic_length, 576.0);
    // ウエストベルトは脇ではぐ前・後ろの 2 枚（G-14）。合わせた長さは開きと 1 mm 以内
    assert_eq!(
        info.waistband_length,
        info.waistband_front + info.waistband_back
    );
    assert!((info.waistband_length - info.opening).abs() <= 1.0);
    assert!(info.opening >= m.hip + 10.0);
    assert_eq!(info.knee, 0.45 * 950.0);
    assert_eq!(info.cord_length, 0.0);
    for (p, len) in [
        (&ps[2], info.waistband_front),
        (&ps[3], info.waistband_back),
    ] {
        let w = bbox(&stitch(p));
        assert!((w.2 - w.0 - len).abs() < 1e-9);
        assert!((w.3 - w.1 - 2.0 * m.belt_width).abs() < 1e-9);
    }
    assert!(warnings_jogger(&m, &o).is_empty());
}

/// 膝（G-04）: 膝の高さの幅（前 + 後ろ）は max（0.45 ×（ヒップ + ゆとり）、裾 + 4 cm）。脚は膝から裾へ細くなる。
#[test]
fn knee_follows_the_hip_and_the_leg_tapers() {
    for (hem, want) in [(300.0, 427.5), (240.0, 427.5), (400.0, 440.0)] {
        let m = PantsMeasurements {
            hem_width: hem,
            ..default_measurements()
        };
        let o = JoggerOptions::default();
        let (ps, info) = jogger_pieces(&m, &o).unwrap();
        assert_eq!(info.knee, want);
        // 膝の点そのものの高さを避ける（点の上では交点が数えられない）
        let yk = 0.55 * (m.length - o.hem_rib - m.crotch_depth - m.crotch_ease) + 0.5;
        let width_at = |p: &Piece, y: f64| {
            let c = stitch(p);
            let mut xs = Vec::new();
            for i in 0..c.len() {
                let (a, b) = (c[i], c[(i + 1) % c.len()]);
                if (a.1 - y) * (b.1 - y) < 0.0 {
                    xs.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
                }
            }
            xs.iter().cloned().fold(f64::MIN, f64::max)
                - xs.iter().cloned().fold(f64::MAX, f64::min)
        };
        let knee = width_at(&ps[0], yk) + width_at(&ps[1], yk);
        if hem == 240.0 {
            // 裾が狭いと、膝は太もも（股の点・腰の脇）と裾を結ぶ直線までで止まる（P-04 と同じ決まり）
            assert!(knee < want && knee > 400.0, "{hem}: {knee}");
        } else {
            assert!((knee - want).abs() < 1.0, "{hem}: {knee}");
        }
        let low = width_at(&ps[0], 1.0) + width_at(&ps[1], 1.0);
        assert!((low - hem).abs() < 1.0 && low < knee, "{hem}: {low}");
    }
}

/// ウエストベルト（G-07・G-14）: リブにすると前・後ろとも × 0.8。合印は中央（前中心・後ろ中心）、両端が脇。
#[test]
fn rib_waistband_is_shorter() {
    let m = default_measurements();
    let o = JoggerOptions {
        waist_rib: 1.0,
        ..JoggerOptions::default()
    };
    let (ps, info) = jogger_pieces(&m, &o).unwrap();
    let plain = jogger_pieces(&m, &JoggerOptions::default()).unwrap().1;
    assert!((info.waistband_front - plain.waistband_front * WAIST_RIB_RATIO).abs() <= 1.0);
    assert!((info.waistband_back - plain.waistband_back * WAIST_RIB_RATIO).abs() <= 1.0);
    assert!((info.waistband_length - info.opening * WAIST_RIB_RATIO).abs() <= 1.0);
    for p in &ps[2..4] {
        assert!(p.labels[0].text_ja.contains("リブ"));
        // 折り山 2 + 合印 1 か所 × 上下
        let n = p.paths.iter().filter(|q| q.role == Role::Notch).count();
        assert_eq!(n, 4, "{}", p.name);
    }
    // ゴムの長さは後ろのベルトに書く
    assert!(
        ps[3]
            .labels
            .iter()
            .any(|l| l.text_en.starts_with("ELASTIC"))
    );
    assert!(
        !ps[2]
            .labels
            .iter()
            .any(|l| l.text_en.starts_with("ELASTIC"))
    );
}

/// 脇ではぐ（G-14）: 前は前のウエスト線 × 2、後ろは後ろのウエスト線 × 2。横に並べて重ならず、
/// 大きい体（ヒップ 104 cm + 6 cm、紳士 XXL）でも 1 枚が二つ折りの 150 cm 幅の使える幅（74 cm）より短い。
#[test]
fn waistband_is_split_at_the_side_seams() {
    for (hip, waist, ease, hd, cd, length, hem) in [
        (910.0, 640.0, 40.0, 180.0, 260.0, 920.0, 300.0),
        (1040.0, 920.0, 60.0, 220.0, 310.0, 1010.0, 400.0),
        (560.0, 480.0, 60.0, 120.0, 180.0, 540.0, 200.0),
    ] {
        let m = PantsMeasurements {
            hip,
            waist,
            hip_ease: ease,
            hip_depth: hd,
            crotch_depth: cd,
            length,
            hem_width: hem,
            ..default_measurements()
        };
        let (ps, info) = jogger_pieces(&m, &JoggerOptions::default()).unwrap();
        let waist_len = |p: &Piece| {
            let st: Vec<&crate::model::Path> =
                p.paths.iter().filter(|q| q.role == Role::Stitch).collect();
            geom::length(&geom::sample(st[2], geom::PER))
        };
        assert_eq!(info.waistband_front, (2.0 * waist_len(&ps[0])).round());
        assert_eq!(info.waistband_back, (2.0 * waist_len(&ps[1])).round());
        let (f, b) = (bbox(&stitch(&ps[2])), bbox(&stitch(&ps[3])));
        // 縫い代を付けても重ならない
        assert!(
            b.0 - f.2 >= 2.0 * m.seam_allowance + BAND_GAP - 1e-9,
            "{hip}"
        );
        assert!((f.1 - b.1).abs() < 1e-9 && (f.3 - b.3).abs() < 1e-9);
        for len in [info.waistband_front, info.waistband_back] {
            assert!(len + 2.0 * m.seam_allowance <= 740.0, "{hip}: {len}");
        }
        // 中央の合印（前中心・後ろ中心）
        for (p, bb) in [(&ps[2], f), (&ps[3], b)] {
            let mid = 0.5 * (bb.0 + bb.2);
            let n = p
                .paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .filter(|q| {
                    let c = geom::sample(q, geom::PER);
                    (c[0].0 - mid).abs() < 1e-9 && (c[1].0 - mid).abs() < 1e-9
                })
                .count();
            assert_eq!(n, 2, "{}", p.name);
        }
    }
}

/// ひも（G-08・G-09）: 大人は穴の印 2 つとひもの長さ、子どもの大きさは付けずに注意。
#[test]
fn cord_only_for_adult_sizes() {
    let o = JoggerOptions {
        waist_cord: 1.0,
        ..JoggerOptions::default()
    };
    let m = default_measurements();
    let (ps, info) = jogger_pieces(&m, &o).unwrap();
    assert_eq!(info.cord_length, 1140.0);
    assert!(ps[2].labels.iter().any(|l| l.text_en == "EYELET"));
    assert!(warnings_jogger(&m, &o).is_empty());
    assert!(!child_sized(&m));
    // 穴の印は前のベルトだけ
    assert!(!ps[3].labels.iter().any(|l| l.text_en == "EYELET"));
    // 小柄な大人（G-17）: ヒップか股上の片方だけが子どもの表の内なら断らない
    for (hip, crotch) in [
        (820.0, 260.0),
        (840.0, 250.0),
        (780.0, 255.0),
        (830.0, 240.0),
    ] {
        let small = PantsMeasurements {
            hip,
            crotch_depth: crotch,
            hip_depth: 160.0,
            ..default_measurements()
        };
        assert!(!child_sized(&small), "{hip} {crotch}");
        let (ps, info) = jogger_pieces(&small, &o).unwrap();
        assert!(info.cord_length > 0.0);
        assert!(ps[2].labels.iter().any(|l| l.text_en == "EYELET"));
        assert!(
            !warnings_jogger(&small, &o)
                .iter()
                .any(|(k, _)| k == "waist_cord")
        );
    }
    // 子どもの大きさ: ヒップも股上も子どもの表の内（150 は 82 cm・25 cm）か、ヒップが 78 cm 未満
    for kid in [
        PantsMeasurements {
            hip: 820.0,
            crotch_depth: 250.0,
            ..default_measurements()
        },
        PantsMeasurements {
            hip: 829.0,
            crotch_depth: 254.0,
            ..default_measurements()
        },
        PantsMeasurements {
            hip: 779.0,
            hip_ease: 60.0,
            ..default_measurements()
        },
    ] {
        assert!(child_sized(&kid));
        let (ps, info) = jogger_pieces(&kid, &o).unwrap();
        assert_eq!(info.cord_length, 0.0);
        assert!(!ps[2].labels.iter().any(|l| l.text_en == "EYELET"));
        let w = warnings_jogger(&kid, &o);
        assert!(
            w.iter()
                .any(|(k, r)| k == "waist_cord" && r.contains("JIS L 4129"))
        );
    }
}

#[test]
fn rejects_out_of_range_values() {
    let o = JoggerOptions::default();
    let m = default_measurements();
    let bad = |m: &PantsMeasurements, o: &JoggerOptions| jogger_pieces(m, o).unwrap_err().0;
    assert_eq!(
        bad(
            &m,
            &JoggerOptions {
                hem_rib: 20.0,
                ..o.clone()
            }
        ),
        "hem_rib"
    );
    assert_eq!(
        bad(
            &m,
            &JoggerOptions {
                leg_ratio: 0.4,
                ..o.clone()
            }
        ),
        "leg_ratio"
    );
    assert_eq!(
        bad(
            &m,
            &JoggerOptions {
                waist_cord: f64::NAN,
                ..o.clone()
            }
        ),
        "waist_cord"
    );
    for (m, f) in [
        (
            PantsMeasurements {
                hem_width: 190.0,
                ..m.clone()
            },
            "hem_width",
        ),
        (
            PantsMeasurements {
                length: 430.0,
                ..m.clone()
            },
            "length",
        ),
        (
            PantsMeasurements {
                hip_ease: 0.0,
                ..m.clone()
            },
            "hip_ease",
        ),
        (
            PantsMeasurements {
                hip: f64::INFINITY,
                ..m.clone()
            },
            "hip",
        ),
        (
            PantsMeasurements {
                seam_allowance: 0.0,
                ..m.clone()
            },
            "seam_allowance",
        ),
    ] {
        assert_eq!(bad(&m, &o), f);
    }
    // 使わない欄（ウエストのゆとり・裾の折り代）は何が入っていても同じ
    let odd = PantsMeasurements {
        waist_ease: f64::NAN,
        hem_allowance: -5.0,
        ..m.clone()
    };
    assert_eq!(
        jogger_pieces(&odd, &o).unwrap().0,
        jogger_pieces(&m, &o).unwrap().0
    );
}

/// パンツ（pants.rs）は変わらない: 膝の半幅は裾 + 1 cm のまま、裾の折り代の延長もそのまま。
#[test]
fn woven_pants_are_untouched() {
    let m = PantsMeasurements::default();
    let ps = crate::pants::pants(&m).unwrap();
    let a = bbox(&geom::contour(&ps[0], Role::AllowanceBase, geom::PER));
    assert!((a.1 + (m.hem_allowance - m.seam_allowance)).abs() < 1e-9);
}

fn plain() -> JoggerOptions {
    JoggerOptions {
        no_rib: 1.0,
        ..JoggerOptions::default()
    }
}

/// 裾のリブなし（G-18・G-19）: 裾のリブは作らず、脚は丈いっぱい、裾は 3 cm の折り代。
/// 脚の形はゴム入りウエストのパンツ（P-04）と同じ作り（膝 = 裾 + 4 cm）で、ウエストベルトはリブありと同じ。
#[test]
fn no_rib_gives_a_folded_hem_and_a_straight_leg() {
    let m = PantsMeasurements {
        hem_width: 400.0,
        ..default_measurements()
    };
    let (ps, info) = jogger_pieces(&m, &plain()).unwrap();
    let names: Vec<&str> = ps.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "FrontPants",
            "BackPants",
            "JoggerWaistFront",
            "JoggerWaistBack"
        ]
    );
    assert_eq!(info.cuff_length, 0.0);
    assert_eq!(info.knee, 440.0);
    let woven = crate::pants::pants_elastic(&PantsMeasurements {
        hem_allowance: HEM_FOLD,
        ..m.clone()
    })
    .unwrap();
    for (p, w) in ps[..2].iter().zip(&woven) {
        let b = bbox(&stitch(p));
        assert!(b.1.abs() < 1e-9);
        assert!(b.3 >= m.length + 10.0 - 1e-9);
        let a = bbox(&geom::contour(p, Role::AllowanceBase, geom::PER));
        assert!((a.1 + (HEM_FOLD - m.seam_allowance)).abs() < 1e-9);
        assert!(!geom::self_intersects(&stitch(p)));
        assert!(!p.paths.iter().any(|q| q.role == Role::Dart));
        // 形はゴム入りウエストのパンツと同じ
        assert_eq!(p.paths, w.paths);
    }
    // ウエストベルトは裾のリブの有無で変わらない（膝の幅が違っても、ウエスト線は同じ）
    let (rb, ri) = jogger_pieces(&m, &JoggerOptions::default()).unwrap();
    assert_eq!(ps[2], rb[2]);
    assert_eq!(ps[3], rb[3]);
    assert_eq!(info.opening, ri.opening);
    assert!(warnings_jogger(&m, &plain()).is_empty());
}

/// 裾のリブなしではリブの欄を使わない（範囲の外でも通り、形も変わらない）。既定（リブあり）は今までどおり断る。
#[test]
fn no_rib_ignores_the_rib_fields() {
    let m = PantsMeasurements {
        hem_width: 400.0,
        ..default_measurements()
    };
    let base = jogger_pieces(&m, &plain()).unwrap();
    let odd = JoggerOptions {
        hem_rib: 0.0,
        leg_ratio: 3.0,
        ..plain()
    };
    assert_eq!(jogger_pieces(&m, &odd).unwrap(), base);
    let ribbed = JoggerOptions {
        no_rib: 0.0,
        ..odd.clone()
    };
    assert_eq!(validate_jogger(&m, &ribbed).unwrap_err().0, "hem_rib");
    for bad in [0.5, 2.0, -1.0, f64::NAN] {
        let o = JoggerOptions {
            no_rib: bad,
            ..JoggerOptions::default()
        };
        assert_eq!(validate_jogger(&m, &o).unwrap_err().0, "no_rib");
    }
}

/// ショート丈（G-20）: 裾のリブなしなら、丈は 股上 + 股上のゆとり + 5 cm から（パンツと同じ）、裾の一周は 100 cm まで。
/// リブありは今までどおり 股下 10 cm（リブを除く）・裾 20〜50 cm。
#[test]
fn no_rib_allows_shorts_with_the_pants_limits() {
    let d = default_measurements();
    let rise = d.crotch_depth + d.crotch_ease;
    let m = PantsMeasurements {
        length: 450.0,
        hem_width: 600.0,
        ..d.clone()
    };
    let (ps, _) = jogger_pieces(&m, &plain()).unwrap();
    for p in &ps[..2] {
        assert!(!geom::self_intersects(&stitch(p)));
        assert!(!geom::self_intersects(&geom::contour(
            p,
            Role::AllowanceBase,
            geom::PER
        )));
    }
    assert!(warnings_jogger(&m, &plain()).is_empty());
    assert_eq!(
        validate_jogger(&m, &JoggerOptions::default())
            .unwrap_err()
            .0,
        "hem_width"
    );
    let at = |length: f64, hem_width: f64| {
        validate_jogger(
            &PantsMeasurements {
                length,
                hem_width,
                ..d.clone()
            },
            &plain(),
        )
    };
    assert!(at(rise + 50.0, 600.0).is_ok());
    assert_eq!(at(rise + 49.0, 600.0).unwrap_err().0, "length");
    assert_eq!(at(450.0, 190.0).unwrap_err().0, "hem_width");
    assert_eq!(at(450.0, 1010.0).unwrap_err().0, "hem_width");
    // 股下に比べて広すぎる裾はパンツと同じに断る
    assert_eq!(at(rise + 50.0, 1000.0).unwrap_err().0, "hem_width");
    // 短い丈で裾が太ももより狭いと注意（パンツと同じ）
    let narrow = PantsMeasurements {
        length: 400.0,
        hem_width: 420.0,
        ..d.clone()
    };
    let w = warnings_jogger(&narrow, &plain());
    assert!(
        w.iter()
            .any(|(k, r)| k == "hem_width" && r.contains("太もも")),
        "{w:?}"
    );
}

/// 裾のリブなしの注意（G-20）: 裾の一周がかかとの目安より狭いと注意。「脚が裾へ細くなりません」・リブの注意は出さない。
#[test]
fn no_rib_warns_about_a_hem_narrower_than_the_heel() {
    let d = default_measurements();
    let w = warnings_jogger(&d, &plain());
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].0 == "hem_width" && w[0].1.contains("かかと"));
    let wide = PantsMeasurements {
        hem_width: 420.0,
        ..d.clone()
    };
    assert!(warnings_jogger(&wide, &plain()).is_empty());
    assert_eq!(warnings_jogger(&wide, &JoggerOptions::default()).len(), 1);
    // ひもは裾のリブなしでも大人だけ
    let cord = JoggerOptions {
        waist_cord: 1.0,
        ..plain()
    };
    assert!(jogger_pieces(&wide, &cord).unwrap().1.cord_length > 0.0);
    let kid = PantsMeasurements {
        waist: 480.0,
        hip: 560.0,
        hip_depth: 120.0,
        crotch_depth: 180.0,
        length: 540.0,
        hem_width: 270.0,
        hip_ease: 60.0,
        belt_width: 30.0,
        ..d
    };
    let (_, info) = jogger_pieces(&kid, &cord).unwrap();
    assert_eq!(info.cord_length, 0.0);
    assert!(
        warnings_jogger(&kid, &cord)
            .iter()
            .any(|(k, _)| k == "waist_cord")
    );
}
