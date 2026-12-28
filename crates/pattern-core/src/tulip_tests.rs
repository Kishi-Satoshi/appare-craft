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

/// 号の表の頭まわり（mm）: 頭まわりの表 52〜62 cm と、子ども 100〜150（フレンチスリーブ F-12 と同じ式）。
/// pattern-web の表と同じ値（バケットハットと同じ表）。
const HEADS: [f64; 6] = [520.0, 540.0, 560.0, 580.0, 600.0, 620.0];
const KID_HEADS: [f64; 6] = [510.0, 520.0, 525.0, 535.0, 540.0, 550.0];

fn sizes() -> Vec<TulipMeasurements> {
    HEADS
        .iter()
        .chain(KID_HEADS.iter())
        .map(|&head| TulipMeasurements {
            head,
            crown: crown_for(head),
            brim: brim_for(head),
            ..Default::default()
        })
        .collect()
}

/// 既定、完成形「つば広のチューリップハット」（大人は 幅 7.5 cm・傾き 50°、子どもは 号の値 + 1.5 cm・傾き 50°）、
/// 深いクラウンとまっすぐ下がるつば、縫い代の端の値。
fn variants(m: &TulipMeasurements) -> Vec<TulipMeasurements> {
    vec![
        m.clone(),
        TulipMeasurements {
            brim: 75.0,
            slope: 50.0,
            ..m.clone()
        },
        TulipMeasurements {
            brim: m.brim + 15.0,
            slope: 50.0,
            ..m.clone()
        },
        TulipMeasurements {
            crown: m.crown + 20.0,
            slope: 80.0,
            ease: 30.0,
            ..m.clone()
        },
        TulipMeasurements {
            seam_allowance: 5.0,
            slope: 55.0,
            ..m.clone()
        },
        TulipMeasurements {
            seam_allowance: 15.0,
            slope: 70.0,
            brim: 40.0,
            ..m.clone()
        },
    ]
}

/// 既定のパーツと値（TH-01〜TH-06）: パネル 1 つ。ひも・ベルト・リボンのパーツはない。
#[test]
fn default_tulip_is_one_panel() {
    let m = TulipMeasurements::default();
    let (ps, info) = tulip_pieces(&m).unwrap();
    assert_eq!(ps.len(), 1);
    let p = &ps[0];
    assert_eq!(p.name, "TulipPanel");
    // 線は 裾・右のはぎ目・左のはぎ目 の 3 本。合印は頭まわりの線の左右に 2 つ
    assert_eq!(count(p, Role::Stitch), 3);
    assert_eq!(count(p, Role::AllowanceBase), 3);
    assert_eq!(count(p, Role::Notch), 2);
    assert_eq!(count(p, Role::Grain), 1);
    assert_eq!(count(p, Role::Dart), 0);
    assert_eq!(p.labels.len(), 1);
    assert_eq!(p.labels[0].text_en, "TULIP PANEL");
    assert_eq!(p.labels[0].text_ja, "パネル（表 6・裏 6）");
    // 頭まわり 56 + ゆとり 1.5 = 57.5 cm。パネルの幅はその 6 分の 1
    assert_eq!(info.head_line, 575.0);
    assert!((info.panel_width - 575.0 / 6.0).abs() < 1e-9);
    // 裾の一周 = 57.5 + 2π × 6 × cos 60° = 76.35 cm（バケットハットのブリムの外側と同じ式）
    let target = 575.0 + 2.0 * PI * 60.0 * 0.5;
    assert!((info.hem_target - target).abs() < 1e-9);
    assert!((info.hem_round - target).abs() < 0.01, "{}", info.hem_round);
    assert_eq!(info.length, 220.0);
    // クラウン: てっぺんから 14.375 cm（かぶり口 ÷ 4）が丸み、その下 1.625 cm はまっすぐ
    assert_eq!(info.dome, 143.75);
    assert_eq!(info.straight, 16.25);
    // てっぺんの角は 1 枚 55.3°、6 枚で 332°（360° より小さい = 少しとがる。半球を 6 つに割った形の角）
    assert!((info.tip - 55.27).abs() < 0.01, "{}", info.tip);
    assert!((info.tip - 2.0 * (PI / 6.0).atan().to_degrees()).abs() < 1e-9);
    assert!((info.tip_total - 6.0 * info.tip).abs() < 1e-9);
    assert!(info.tip_total < TIP_MAX);
    // はぎ目（裾の角からてっぺんまで）22.0 cm。裾の弧のふくらみ 1.2 cm、はぎ目の裾での向き 21.9°
    assert!((info.seam - 219.8).abs() < 0.1, "{}", info.seam);
    assert!((info.sag - 12.0).abs() < 0.1, "{}", info.sag);
    assert!(
        (info.flare_angle - 21.9).abs() < 0.1,
        "{}",
        info.flare_angle
    );
    assert!((info.hem_width - 124.2).abs() < 0.1, "{}", info.hem_width);
    assert!((info.span - (575.0 / PI + 60.0)).abs() < 1e-9);
    assert!((info.drop - 60.0 * 60f64.to_radians().sin()).abs() < 1e-9);
    // 輪郭: 裾のまん中が y = 0、てっぺんが y = 22 cm（クラウン 16 + つば 6）。幅は裾の角から角まで
    let c = geom::contour(p, Role::Stitch, geom::PER);
    let (x0, y0, x1, y1) = bbox(&c);
    assert!(y0.abs() < 1e-9 && (y1 - 220.0).abs() < 1e-9, "{y0} {y1}");
    assert!((x1 - x0 - info.hem_width).abs() < 1e-6 && (x0 + x1).abs() < 1e-9);
    assert_eq!(warnings_tulip(&m), vec![]);
}

/// どの号・どの形でも（TH-03〜TH-06）: 頭まわりの線での幅 = 頭まわりの線 ÷ 6、裾の一周 = 式の値。
/// 左右は同じ形で、輪郭は閉じて交わらず、縫い代の元線は出来上がり線と同じ（折り代のある辺はない）。
#[test]
fn panel_matches_the_head_line_and_hem_in_every_size_and_shape() {
    for base in sizes() {
        assert_eq!(warnings_tulip(&base), vec![], "{base:?}");
        for m in variants(&base) {
            let (ps, info) = tulip_pieces(&m).unwrap_or_else(|e| panic!("{m:?}: {e:?}"));
            assert_eq!(info.head_line, m.head + m.ease);
            let target = info.head_line + 2.0 * PI * m.brim * m.slope.to_radians().cos();
            assert!((info.hem_round - target).abs() < 0.01, "{m:?} {info:?}");
            assert!(info.tip_total < TIP_MAX, "{m:?}");
            assert!(info.sag <= SAG_MAX * m.brim + 1e-9, "{m:?}");
            let p = &ps[0];
            let st = stitch(p);
            // 線の終わりは、次の線の始まり（最後の線は最初の線へ）
            for (i, q) in st.iter().enumerate() {
                let (e, n) = (geom::sample(q, 2), geom::sample(st[(i + 1) % st.len()], 2));
                let (e, n) = (e[e.len() - 1], n[0]);
                assert!((e.0 - n.0).hypot(e.1 - n.1) < 1e-9, "{i} {m:?}");
            }
            // 頭まわりの線の高さ（裾のまん中から「つばの幅」上）で、はぎ目の間が 頭まわりの線 ÷ 6（合印の位置）
            let at = |q: &Path| {
                let v = geom::control_points(q);
                v.into_iter()
                    .find(|w| (w.1 - m.brim).abs() < 1e-9)
                    .unwrap_or_else(|| panic!("{m:?}"))
            };
            let (r, l) = (at(st[1]), at(st[2]));
            assert!((r.0 - l.0 - info.head_line / 6.0).abs() < 1e-9, "{m:?}");
            let nt: Vec<P> = p
                .paths
                .iter()
                .filter(|q| q.role == Role::Notch)
                .map(|q| geom::sample(q, 2)[0])
                .collect();
            assert!((nt[0].0 - r.0 + 0.1).abs() < 1e-9 && (nt[0].1 - m.brim).abs() < 1e-9);
            assert!((nt[1].0 - l.0 - 0.1).abs() < 1e-9 && (nt[1].1 - m.brim).abs() < 1e-9);
            // てっぺんは中心線の上
            let top = geom::sample(st[2], 2)[0];
            assert!(top.0.abs() < 1e-9 && (top.1 - m.crown - m.brim).abs() < 1e-9);
            // 左右のはぎ目は同じ長さ（となりのパネルと合う）。まん中の長さ（クラウンの深さ + つばの幅）に近い
            assert!((len_of(st[1]) - len_of(st[2])).abs() < 1e-9);
            assert!((len_of(st[1]) - info.seam).abs() < 1e-9);
            assert!((6.0 * len_of(st[0]) - info.hem_round).abs() < 1e-9);
            assert!(
                info.seam > m.crown + 0.55 * m.brim && info.seam < 1.1 * m.crown + m.brim,
                "{m:?} {info:?}"
            );
            let c = geom::contour(p, Role::Stitch, geom::PER);
            // 左右が同じ形: 輪郭の点を左右に返すと、同じ点の集まり
            for &(x, y) in &c {
                assert!(
                    c.iter().any(|q| (q.0 + x).hypot(q.1 - y) < 1e-6),
                    "{m:?} {x} {y}"
                );
            }
            // 幅は、頭まわりの線から裾へ広がる（裾の角がいちばん外）
            let (x0, y0, x1, y1) = bbox(&c);
            assert!((x1 - x0 - info.hem_width).abs() < 1e-6, "{m:?}");
            assert!(info.hem_width > info.panel_width);
            assert!(y0.abs() < 1e-9 && (y1 - info.length).abs() < 1e-9);
            assert!(!geom::self_intersects(&c), "{m:?}");
            assert_eq!(c, geom::contour(p, Role::AllowanceBase, geom::PER));
            // 縫い代を付けた裁ち線も交わらない
            assert!(geom::signed_area(&c) > 5e3);
            let cut = geom::offset(&c, m.seam_allowance);
            let b1 = bbox(&cut);
            assert!(b1.2 - b1.0 > x1 - x0 && b1.3 - b1.1 > y1 - y0, "{m:?}");
            assert!(!geom::self_intersects(&cut), "{m:?}");
            // 合印と地の目線は輪郭の中か上にある
            for q in p.paths.iter().filter(|q| q.role != Role::Stitch) {
                for (x, y) in geom::sample(q, 2) {
                    assert!(
                        x > x0 - 1e-6 && x < x1 + 1e-6 && y > y0 - 1e-6 && y < y1 + 1e-6,
                        "{m:?} {x} {y}"
                    );
                }
            }
            let lb = &p.labels[0].at;
            assert!(lb.x.value > x0 && lb.x.value < x1 && lb.y.value > y0 && lb.y.value < y1);
        }
    }
}

/// クラウンの線（TH-04）: てっぺんから 丸みの長さ（かぶり口 ÷ 4）までは 幅の半分 = b × sin（90° × s ÷ 丸みの長さ）、
/// その下はまっすぐ。クラウンの深さが丸みの長さより浅いときは、丸みを深さに縮める（浅いほど、てっぺんの角が大きい）。
/// つばの欄では変わらない。
#[test]
fn crown_is_a_sphere_gore_with_a_straight_part() {
    let m = TulipMeasurements::default();
    let (ps, info) = tulip_pieces(&m).unwrap();
    let c = geom::sample(stitch(&ps[0])[1], geom::PER);
    let b = info.panel_width / 2.0;
    for &(x, y) in c.iter().filter(|q| q.1 >= 60.0) {
        let s = 220.0 - y;
        let want = b * (PI / 2.0 * (s / 143.75).min(1.0)).sin();
        assert!((want - crown_half_width(&m, s)).abs() < 1e-12);
        assert!((x - want).abs() < 0.15, "{s}: {x} {want}");
    }
    // 丸みの長さより深いクラウンは、まっすぐな部分が伸びるだけ（てっぺんの角は同じ）。つばの形は変わらない
    for crown in [145.0, 160.0, 185.0, 230.0] {
        let d = TulipMeasurements {
            crown,
            ..Default::default()
        };
        let (_, i) = tulip_pieces(&d).unwrap();
        assert_eq!(i.dome, 143.75);
        assert_eq!(i.straight, crown - 143.75);
        assert!((i.tip - info.tip).abs() < 1e-9, "{crown}");
        assert_eq!(i.length, crown + 60.0);
        assert!((i.hem_round - info.hem_round).abs() < 0.01);
        assert!((i.sag - info.sag).abs() < 1e-9 && (i.hem_width - info.hem_width).abs() < 1e-9);
        // はぎ目の長さは、まっすぐな部分の分だけ変わる
        assert!(
            (i.seam - info.seam - (crown - 160.0)).abs() < 0.05,
            "{crown}: {} {}",
            i.seam,
            info.seam
        );
    }
    // 丸みの長さより浅いクラウンは、丸みを縮める: まっすぐな部分はなく、浅いほどてっぺんの角が大きい
    let mut last = info.tip;
    for crown in [143.0, 138.0, 133.0] {
        let d = TulipMeasurements {
            crown,
            ..Default::default()
        };
        let (_, i) = tulip_pieces(&d).unwrap();
        assert_eq!(i.dome, crown);
        assert_eq!(i.straight, 0.0);
        assert!(i.tip > last && i.tip_total < TIP_MAX, "{crown}");
        last = i.tip;
    }
    // クラウンの深さの下限: てっぺんの角の合計がちょうど 360° になる深さ（かぶり口 × 0.2267）。丸みの長さ（× 0.25）より浅い
    let lo = crown_min(&m);
    assert!((lo - 0.2267 * 575.0).abs() < 0.05, "{lo}");
    assert!(lo < 575.0 / 4.0);
    let at = TulipMeasurements {
        crown: lo,
        ..Default::default()
    };
    assert!((6.0 * tip_angle(&at) - 360.0).abs() < 1e-9);
}

/// つばの形（TH-05・TH-06）: 傾きが小さい（水平に近い）ほど裾の一周が長く、はぎ目が外へ開き、裾の弧が深い。
/// 幅を変えても、頭まわりの線での幅は同じ。
#[test]
fn brim_opens_with_a_flatter_slope() {
    let (mut hem, mut sag, mut ang) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    for slope in [50.0, 60.0, 70.0, 80.0] {
        let m = TulipMeasurements {
            slope,
            ..Default::default()
        };
        let (_, info) = tulip_pieces(&m).unwrap();
        assert!((info.panel_width - 575.0 / 6.0).abs() < 1e-9);
        assert!(info.hem_round < hem && info.sag < sag && info.flare_angle < ang);
        (hem, sag, ang) = (info.hem_round, info.sag, info.flare_angle);
        assert!(info.span > 575.0 / PI && info.span < 575.0 / PI + 120.0);
    }
    let wide = TulipMeasurements {
        brim: 75.0,
        slope: 50.0,
        ..Default::default()
    };
    let (ps, info) = tulip_pieces(&wide).unwrap();
    let target = 575.0 + 2.0 * PI * 75.0 * 50f64.to_radians().cos();
    assert!((info.hem_round - target).abs() < 0.01);
    assert_eq!(warnings_tulip(&wide), vec![]);
    // クラウンの部分は、つばの欄で変わらない（つばの幅の分だけ上へ動く。通過点で比べる）
    let (base, _) = tulip_pieces(&TulipMeasurements::default()).unwrap();
    let (a, b) = (
        geom::control_points(stitch(&ps[0])[1]),
        geom::control_points(stitch(&base[0])[1]),
    );
    assert_eq!(a.len(), 21);
    for (p, q) in a[8..].iter().zip(&b[8..]) {
        assert!((p.0 - q.0).abs() < 1e-9 && (p.1 - q.1 - 15.0).abs() < 1e-9);
    }
    // はぎ目は、頭まわりの線でまっすぐ下を向き（クラウンとつばがなめらかにつながる）、裾の角で裾の弧と直角に近い
    let st = stitch(&ps[0]);
    let s = geom::sample(st[1], geom::PER);
    let i = 8 * geom::PER;
    assert!((s[i].1 - 75.0).abs() < 1e-9);
    let (p, q) = (s[i - 1], s[i + 1]);
    assert!(((q.0 - p.0) / (q.1 - p.1)).abs() < 0.05, "{p:?} {q:?}");
    let h = geom::sample(st[0], geom::PER);
    let (h0, h1) = (h[h.len() - 2], h[h.len() - 1]);
    let (u, v) = (
        (h1.0 - h0.0, h1.1 - h0.1),
        (s[1].0 - s[0].0, s[1].1 - s[0].1),
    );
    let cos = (u.0 * v.0 + u.1 * v.1) / (u.0.hypot(u.1) * v.0.hypot(v.1));
    assert!(cos.abs() < 0.05, "{cos}");
}

/// 止める値（TH-01・TH-04・TH-06）。
#[test]
fn tulip_refuses_values_out_of_range() {
    let d = TulipMeasurements::default;
    for (m, field) in [
        (TulipMeasurements { head: 400.0, ..d() }, "head"),
        (TulipMeasurements { head: 700.0, ..d() }, "head"),
        (
            TulipMeasurements {
                head: f64::NAN,
                ..d()
            },
            "head",
        ),
        (
            TulipMeasurements {
                seam_allowance: 3.0,
                ..d()
            },
            "seam_allowance",
        ),
        (TulipMeasurements { ease: 50.0, ..d() }, "tulip_ease"),
        (TulipMeasurements { ease: -1.0, ..d() }, "tulip_ease"),
        (
            TulipMeasurements {
                crown: 100.0,
                ..d()
            },
            "tulip_crown",
        ),
        (
            TulipMeasurements {
                crown: 240.0,
                ..d()
            },
            "tulip_crown",
        ),
        // 範囲の中でも、てっぺんの角の合計が 360° を超える深さは断る
        (
            TulipMeasurements {
                crown: 125.0,
                ..d()
            },
            "tulip_crown",
        ),
        (TulipMeasurements { brim: 30.0, ..d() }, "tulip_brim"),
        (TulipMeasurements { brim: 110.0, ..d() }, "tulip_brim"),
        (TulipMeasurements { slope: 40.0, ..d() }, "tulip_slope"),
        (TulipMeasurements { slope: 85.0, ..d() }, "tulip_slope"),
        // 範囲の中でも、短いつばを水平に近くする値は、裾の弧が深くなりすぎるので断る
        (
            TulipMeasurements {
                brim: 40.0,
                slope: 45.0,
                ..d()
            },
            "tulip_slope",
        ),
    ] {
        let e = tulip_pieces(&m).unwrap_err();
        assert_eq!(e.0, field, "{m:?}: {e:?}");
    }
    let e = validate_tulip(&TulipMeasurements { head: 700.0, ..d() }).unwrap_err();
    assert_eq!(e.1, "頭まわりは 44〜66 cm にしてください");
    let e = validate_tulip(&TulipMeasurements { slope: 40.0, ..d() }).unwrap_err();
    assert_eq!(
        e.1,
        "つばの傾きは 45〜80° にしてください（0 が水平、大きいほど下向き）"
    );
    let e = validate_tulip(&TulipMeasurements {
        crown: 125.0,
        ..d()
    })
    .unwrap_err();
    assert!(
        e.1.contains("クラウンの深さ 12.5 cm は、かぶり口 57.5 cm に対して浅く")
            && e.1.contains("クラウンの深さを 13.5 cm 以上にしてください"),
        "{}",
        e.1
    );
    let e = validate_tulip(&TulipMeasurements {
        brim: 40.0,
        slope: 45.0,
        ..d()
    })
    .unwrap_err();
    assert!(
        e.1.contains("つばの幅 4.0 cm・傾き 45° は、6 枚のパネルの裾では広げきれません")
            && e.1.contains("つばの傾きを 52° 以上にするか"),
        "{}",
        e.1
    );
    // 知らせた傾きにすると作れる
    let ok = TulipMeasurements {
        brim: 40.0,
        slope: 52.0,
        ..d()
    };
    assert!(tulip_pieces(&ok).is_ok());
}

/// 注意（TH-09）: きついゆとり・浅いクラウン・深いクラウン・目にかかるつば。
#[test]
fn tulip_warns_about_tight_shallow_deep_and_low_brims() {
    let d = TulipMeasurements::default;
    assert_eq!(warnings_tulip(&d()), vec![]);
    let w = warnings_tulip(&TulipMeasurements { ease: 0.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "tulip_ease");
    assert!(w[0].1.contains("頭まわりのゆとり 0.0 cm は小さく"));
    assert_eq!(
        warnings_tulip(&TulipMeasurements { ease: 5.0, ..d() }),
        vec![]
    );
    // 浅い: 頭まわり × 0.26 = 14.56 cm より浅い
    let w = warnings_tulip(&TulipMeasurements {
        crown: 140.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "tulip_crown");
    assert!(
        w[0].1.contains("クラウンの深さ 14.0 cm は浅く、脱げやすくなります（頭まわり × 0.26 = 14.6 cm 以上が目安）"),
        "{}",
        w[0].1
    );
    assert_eq!(
        warnings_tulip(&TulipMeasurements {
            crown: 150.0,
            ..d()
        }),
        vec![]
    );
    // 深い: 頭まわり × 0.33 = 18.48 cm より深い
    let w = warnings_tulip(&TulipMeasurements {
        crown: 190.0,
        ..d()
    });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "tulip_crown");
    assert!(
        w[0].1.contains("クラウンの深さ 19.0 cm は深く"),
        "{}",
        w[0].1
    );
    assert!(w[0].1.contains("18.5 cm 以下が目安"), "{}", w[0].1);
    // つばの下がり: 8 cm × sin 60° = 6.9 cm > 頭まわり × 0.115 = 6.4 cm
    let w = warnings_tulip(&TulipMeasurements { brim: 80.0, ..d() });
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "tulip_brim");
    assert!(
        w[0].1.contains("つばが、かぶり口から 6.9 cm 下がります")
            && w[0].1.contains("6.4 cm 以下が目安"),
        "{}",
        w[0].1
    );
    // 注意の出る値でも型紙は作れる
    for m in [
        TulipMeasurements { ease: 0.0, ..d() },
        TulipMeasurements {
            crown: 140.0,
            ..d()
        },
        TulipMeasurements {
            crown: 190.0,
            ..d()
        },
        TulipMeasurements { brim: 80.0, ..d() },
    ] {
        assert!(tulip_pieces(&m).is_ok(), "{m:?}");
    }
}

/// 号の表の値（TH-12）: クラウンの深さ = 頭まわり × 0.29、つばの幅 = 頭まわり × 0.105（5 mm 単位）。
/// 既定の欄は 56 cm の行と同じ。どの行も、注意の境から離れている。
#[test]
fn size_table_values_come_from_the_head() {
    let d = TulipMeasurements::default();
    assert_eq!(crown_for(560.0), d.crown);
    assert_eq!(brim_for(560.0), d.brim);
    let crowns: Vec<f64> = HEADS.iter().map(|&h| crown_for(h)).collect();
    assert_eq!(crowns, [150.0, 155.0, 160.0, 170.0, 175.0, 180.0]);
    let brims: Vec<f64> = HEADS.iter().map(|&h| brim_for(h)).collect();
    assert_eq!(brims, [55.0, 55.0, 60.0, 60.0, 65.0, 65.0]);
    let kids: Vec<(f64, f64)> = KID_HEADS
        .iter()
        .map(|&h| (crown_for(h), brim_for(h)))
        .collect();
    assert_eq!(
        kids,
        [
            (150.0, 55.0),
            (150.0, 55.0),
            (150.0, 55.0),
            (155.0, 55.0),
            (155.0, 55.0),
            (160.0, 60.0)
        ]
    );
    // つばの幅の式は、バケットハットと同じ
    for &h in HEADS.iter().chain(KID_HEADS.iter()) {
        assert_eq!(brim_for(h), crate::hat::brim_for(h));
        let m = TulipMeasurements {
            head: h,
            crown: crown_for(h),
            brim: brim_for(h),
            ..Default::default()
        };
        assert!(m.crown > CROWN_SHALLOW * h + 5.0 && m.crown < CROWN_DEEP * h - 5.0);
        assert!(brim_drop(&m) < DROP_SOFT * h - 3.0);
        assert!(m.crown > crown_min(&m) + 10.0);
    }
}

/// 裁つ枚数（TH-02）と、範囲の端の値の組み合わせ: 作れるか、欄の名前を付けて断るかのどちらかで、
/// 作れた型紙は交わらず、裾の一周が式の値になる。
#[test]
fn tulip_cut_counts_and_extreme_values() {
    assert_eq!(marker::cut_counts("TulipPanel"), (12, false));
    assert_eq!(marker::fusible_counts("TulipPanel"), None);
    let (mut made, mut refused) = (0, 0);
    for head in [440.0, 560.0, 660.0] {
        for ease in [0.0, 40.0] {
            for crown in [110.0, 160.0, 230.0] {
                for brim in [40.0, 70.0, 100.0] {
                    for slope in [45.0, 60.0, 80.0] {
                        let m = TulipMeasurements {
                            head,
                            seam_allowance: 10.0,
                            ease,
                            crown,
                            brim,
                            slope,
                        };
                        match tulip_pieces(&m) {
                            Ok((ps, info)) => {
                                made += 1;
                                let c = geom::contour(&ps[0], Role::Stitch, geom::PER / 2);
                                assert!(!geom::self_intersects(&c), "{m:?}");
                                for sa in [5.0, 15.0] {
                                    let cut = geom::offset(&c, sa);
                                    assert!(!geom::self_intersects(&cut), "{m:?} {sa}");
                                }
                                assert!((info.hem_round - info.hem_target).abs() < 0.01);
                                assert!(info.tip_total <= TIP_MAX + 1e-9);
                                assert!(info.sag <= SAG_MAX * brim + 1e-9);
                                assert!(info.flare_angle < 60.0 + 1e-9);
                            }
                            Err((field, reason)) => {
                                refused += 1;
                                assert!(
                                    field == "tulip_crown" || field == "tulip_slope",
                                    "{m:?}: {field} {reason}"
                                );
                                assert!(reason.contains("以上に"), "{reason}");
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(made + refused, 162);
    assert!(made > 75 && refused > 10, "{made} {refused}");
}
