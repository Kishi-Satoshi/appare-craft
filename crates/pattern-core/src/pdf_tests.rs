use super::*;

const PT_100: &str = "283.46";

fn rect(x0: f64, y0: f64, w: f64, h: f64) -> Vec<(f64, f64)> {
    vec![
        (x0, y0),
        (x0 + w, y0),
        (x0 + w, y0 + h),
        (x0, y0 + h),
        (x0, y0),
    ]
}

fn text(pdf: &[u8]) -> String {
    String::from_utf8_lossy(pdf).into_owned()
}

/// ページの内容（ストリーム）を順に。
fn streams(pdf: &[u8]) -> Vec<String> {
    let t = text(pdf);
    t.split(">>\nstream\n")
        .skip(1)
        .filter_map(|s| s.split("endstream").next())
        .map(str::to_string)
        .collect()
}

fn line(kind: &str, codes: &[(i32, f64)]) -> String {
    let mut s = format!("0\n{kind}\n8\n0\n");
    for (c, v) in codes {
        s.push_str(&format!("{c}\n{v}\n"));
    }
    s
}

fn dxf(entities: &[String]) -> String {
    format!(
        "0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n",
        entities.concat()
    )
}

fn dline(a: (f64, f64), b: (f64, f64)) -> String {
    line("LINE", &[(10, a.0), (20, a.1), (11, b.0), (21, b.1)])
}

#[test]
fn front_skirt_tiles_to_2_by_3_pages() {
    let (_, t) = tiled_pdf(&[rect(-10.0, -40.0, 262.5, 660.0)]);
    assert_eq!((t.cols, t.rows), (2, 3));
    assert!(t.pages <= 7 && t.pages >= 2, "{t:?}");
}

#[test]
fn pdf_starts_and_ends_correctly_and_page_is_a4() {
    let (pdf, t) = tiled_pdf(&[rect(0.0, 0.0, 50.0, 50.0)]);
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    let s = text(&pdf);
    assert!(s.contains("/MediaBox [0 0 595.28 841.89]"));
    assert_eq!(s.matches("/Type /Page ").count(), t.pages);
    // xref の位置が startxref と合う
    let start: usize = s
        .rsplit("startxref\n")
        .next()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(s[start..].starts_with("xref"));
}

#[test]
fn check_square_is_100mm() {
    let (pdf, _) = tiled_pdf(&[rect(0.0, 0.0, 50.0, 50.0)]);
    let page = &streams(&pdf)[1];
    assert!(
        page.lines()
            .any(|l| l.ends_with(" re S") && l.contains(&format!("{PT_100} {PT_100} re"))),
        "{page}"
    );
    assert!(page.contains("(100 mm) Tj"));
    assert!(page.contains("(Print at 100% / Actual size) Tj"));
    assert!(page.contains("(1-1) Tj"));
}

#[test]
fn first_page_is_the_page_map() {
    let (pdf, t) = tiled_pdf(&[rect(-10.0, -40.0, 262.5, 660.0)]);
    let map = &streams(&pdf)[0];
    assert!(map.contains("(Page map) Tj"));
    for c in 1..=t.cols {
        for r in 1..=t.rows {
            assert!(map.contains(&format!("({c}-{r}) Tj")), "missing {c}-{r}");
        }
    }
}

#[test]
fn pages_without_lines_are_left_out() {
    // L 字: 右上のタイルには線が掛からない
    let l = vec![(0.0, 500.0), (0.0, 0.0), (350.0, 0.0)];
    let (pdf, t) = tiled_pdf(&[l]);
    assert_eq!((t.cols, t.rows), (2, 2));
    assert_eq!(t.pages, 1 + 3);
    let s = streams(&pdf);
    assert!(!s[1..].iter().any(|p| p.contains("(2-2) Tj")));
    assert!(!s[0].contains("(2-2) Tj"));
}

#[test]
fn hundred_mm_line_is_283_46pt() {
    let (pdf, _) = tiled_pdf(&[vec![(20.0, 150.0), (120.0, 150.0)]]);
    let page = &streams(&pdf)[1];
    let found = page.lines().any(|l| {
        let n: Vec<f64> = l
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        l.ends_with(" l S") && n.len() == 4 && ((n[2] - n[0]) - 283.46).abs() < 0.01 && n[1] == n[3]
    });
    assert!(found, "{page}");
}

#[test]
fn empty_input_gives_page_map_and_one_page_with_check_square_only() {
    let (pdf, t) = tiled_pdf(&[]);
    assert_eq!(t.pages, 2);
    assert!(streams(&pdf)[1].contains(&format!("{PT_100} {PT_100} re")));
}

#[test]
fn dxf_entities_joins_line_entities() {
    let d = dxf(&[
        dline((0.0, 0.0), (10.0, 0.0)),
        dline((10.0, 0.0), (10.0, 5.0)),
    ]);
    let p = dxf_entities(&d).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].pts, vec![(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
    assert!(!p[0].closed);
}

#[test]
fn dxf_entities_joins_reversed_lines() {
    let d = dxf(&[
        dline((0.0, 0.0), (10.0, 0.0)),
        dline((10.0, 5.0), (10.0, 0.0)),
    ]);
    let p = dxf_entities(&d).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].pts.len(), 3);
}

#[test]
fn dxf_entities_splits_at_t_junctions() {
    let sq = [
        dline((0.0, 0.0), (10.0, 0.0)),
        dline((10.0, 0.0), (10.0, 10.0)),
        dline((10.0, 10.0), (0.0, 10.0)),
        dline((0.0, 10.0), (0.0, 0.0)),
        dline((10.0, 0.0), (5.0, 0.0)),
    ];
    // 最後の線は角 (10,0) から出る短い線: その角は 3 本が集まるので連結しない
    let p = dxf_entities(&dxf(&sq)).unwrap();
    let closed: Vec<_> = p.iter().filter(|x| x.closed).collect();
    let open: Vec<_> = p.iter().filter(|x| !x.closed).collect();
    assert_eq!(closed.len(), 0, "{p:?}");
    assert!(
        open.iter()
            .any(|x| x.pts.len() == 2 && x.pts.contains(&(5.0, 0.0)))
    );
    // 四角の 4 辺は、(10,0) で切れた 1 本の開いた線になる
    assert!(open.iter().any(|x| x.pts.len() == 5));
}

#[test]
fn dxf_entities_closes_a_square() {
    let sq = [
        dline((0.0, 0.0), (10.0, 0.0)),
        dline((10.0, 0.0), (10.0, 10.0)),
        dline((10.0, 10.0), (0.0, 10.0)),
        dline((0.0, 10.0), (0.0, 0.0)),
        dline((5.0, 5.0), (6.0, 5.0)),
    ];
    let p = dxf_entities(&dxf(&sq)).unwrap();
    assert_eq!(p.len(), 2);
    let sq = p.iter().find(|x| x.closed).unwrap();
    assert_eq!(sq.pts.len(), 4);
}

#[test]
fn dxf_entities_reads_arcs() {
    let d = dxf(&[line(
        "ARC",
        &[(10, 0.0), (20, 0.0), (40, 10.0), (50, 0.0), (51, 90.0)],
    )]);
    let p = dxf_entities(&d).unwrap();
    assert_eq!(p.len(), 1);
    let pts = &p[0].pts;
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    assert!((a.0 - 10.0).abs() < 1e-3 && a.1.abs() < 1e-3);
    assert!(b.0.abs() < 1e-3 && (b.1 - 10.0).abs() < 1e-3);
    for w in pts.windows(2) {
        let m = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
        assert!(10.0 - (m.0 * m.0 + m.1 * m.1).sqrt() <= 0.1);
    }
}

#[test]
fn dxf_entities_reads_arcs_across_zero_degrees() {
    let d = dxf(&[line(
        "ARC",
        &[(10, 0.0), (20, 0.0), (40, 10.0), (50, 270.0), (51, 90.0)],
    )]);
    let p = dxf_entities(&d).unwrap();
    // 270° → 360° → 90° を反時計回りに通るので、右側 (10, 0) を通る
    assert!(
        p[0].pts
            .iter()
            .any(|q| (q.0 - 10.0).abs() < 0.1 && q.1.abs() < 1.0)
    );
}

#[test]
fn dxf_entities_joins_lines_and_arcs_into_closed_path() {
    // 角を丸めた四角（半径 2）
    let e = [
        dline((2.0, 0.0), (8.0, 0.0)),
        line(
            "ARC",
            &[(10, 8.0), (20, 2.0), (40, 2.0), (50, 270.0), (51, 360.0)],
        ),
        dline((10.0, 2.0), (10.0, 8.0)),
        line(
            "ARC",
            &[(10, 8.0), (20, 8.0), (40, 2.0), (50, 0.0), (51, 90.0)],
        ),
        dline((8.0, 10.0), (2.0, 10.0)),
        line(
            "ARC",
            &[(10, 2.0), (20, 8.0), (40, 2.0), (50, 90.0), (51, 180.0)],
        ),
        dline((0.0, 8.0), (0.0, 2.0)),
        line(
            "ARC",
            &[(10, 2.0), (20, 2.0), (40, 2.0), (50, 180.0), (51, 270.0)],
        ),
    ];
    let p = dxf_entities(&dxf(&e)).unwrap();
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].closed);
}

#[test]
fn dxf_entities_reports_unknown_entities() {
    let d = dxf(&[dline((0.0, 0.0), (1.0, 0.0)), line("SPLINE", &[(10, 0.0)])]);
    assert!(dxf_entities(&d).unwrap_err().contains("SPLINE"));
    let d = dxf(&[line("POINT", &[(10, 0.0)])]);
    assert!(dxf_entities(&d).unwrap_err().contains("POINT"));
    // 文字図形は線ではないので読み飛ばす
    let d = dxf(&[dline((0.0, 0.0), (1.0, 0.0)), line("TEXT", &[(10, 0.0)])]);
    assert_eq!(dxf_entities(&d).unwrap().len(), 1);
}

#[test]
fn dxf_entities_reads_solidcraft_padding() {
    // solidcraft の既定出力はグループコードに前置きの空白が無いが、他の書き手は "  0" のように揃える
    let d = "  0\nSECTION\n  2\nENTITIES\n  0\nLINE\n  8\n0\n 10\n0.0\n 20\n0.0\n 11\n3.0\n 21\n4.0\n  0\nENDSEC\n  0\nEOF\n";
    let p = dxf_entities(d).unwrap();
    assert_eq!(p[0].pts, vec![(0.0, 0.0), (3.0, 4.0)]);
}

#[test]
fn a3_pages_are_a3_and_fewer() {
    let r = [rect(-10.0, -40.0, 262.5, 660.0)];
    let (pdf, t) = tiled_pdf_paper(&r, &[], "", Paper::A3);
    let s = text(&pdf);
    assert!(
        s.contains("/MediaBox [0 0 841.89 1190.55]"),
        "{}",
        &s[..400]
    );
    // 範囲 277 × 400 mm: 262.5 → 1 列、660 → 2 行
    assert_eq!((t.cols, t.rows), (1, 2));
    // 四角はページ配置図に必ず
    assert!(streams(&pdf)[0].contains(&format!("{PT_100} {PT_100} re")));
}

#[test]
fn overlap_shares_a_strip_and_draws_glue_lines() {
    // 幅 380 mm: のりしろなしの A4（範囲 190）なら 2 列、のりしろ 10 mm（間隔 180）なら 3 列
    let r = [rect(0.0, 0.0, 380.0, 100.0)];
    let (_, t0) = tiled_pdf_paper(&r, &[], "", Paper::A4);
    assert_eq!(t0.cols, 2);
    let p = Paper {
        overlap: 10.0,
        ..Paper::A4
    };
    let (pdf, t) = tiled_pdf_paper(&r, &[], "", p);
    assert_eq!((t.cols, t.rows), (3, 1));
    let s = streams(&pdf);
    // 1-1 には右隣への破線（x = (10 + 180) mm）と glue 2-1、最後の列には無い
    let x = format!("{:.2}", 190.0 * PT);
    assert!(
        s[1].contains("[3 2] 0 d") && s[1].contains(&format!("{x} 28.35 m")),
        "{}",
        s[1]
    );
    assert!(s[1].contains("(glue 2-1) Tj"));
    assert!(!s[3].contains("glue"));
    assert!(s[0].contains("Overlap 10 mm"));
    // 100 mm の線は 283.46 pt のまま
    let (pdf, _) = tiled_pdf_paper(&[vec![(20.0, 150.0), (120.0, 150.0)]], &[], "", p);
    assert!(streams(&pdf)[1].contains("28.35 28.35 m 311.81 28.35 l S"));
}

#[test]
fn overlap_strip_alone_does_not_make_a_page() {
    // 2 列目（間隔 180〜360）には線がなく、3 列目の線（365〜）が 2 列目のページの端の帯にだけ掛かる: 2 列目は印刷しない
    let p = Paper {
        overlap: 10.0,
        ..Paper::A4
    };
    let r = [rect(0.0, 0.0, 185.0, 100.0), rect(0.0, 0.0, 380.0, 1.0)];
    let (_, t) = tiled_pdf_paper(&r[..1], &[], "", p);
    assert_eq!(t.cols, 1);
    let l = [
        vec![(0.0, 0.0), (0.0, 100.0)],
        vec![(365.0, 50.0), (400.0, 50.0)],
    ];
    let (_, t) = tiled_pdf_paper(&l, &[], "", p);
    assert_eq!(t.cols, 3);
    assert_eq!(t.pages, 1 + 2, "{t:?}");
}

#[test]
fn single_page_fits_the_pattern() {
    let r = [rect(-10.0, -40.0, 600.0, 900.0)];
    let (pdf, (w, h)) = single_pdf(&r, &[], "note").unwrap();
    // 型紙の中に四角を置ける角がないので、紙を右に 106 mm 広げて型紙の右に置く
    assert_eq!((w, h), (726.0, 920.0));
    assert!(streams(&pdf)[0].contains(&format!(
        "{:.2} {:.2} {PT_100} {PT_100} re",
        (600.0 + 3.0 + 10.0) * PT,
        (3.0 + 10.0) * PT
    )));
    let s = text(&pdf);
    assert_eq!(s.matches("/Type /Page ").count(), 1);
    assert!(s.contains(&format!(
        "/MediaBox [0 0 {:.2} {:.2}]",
        726.0 * PT,
        920.0 * PT
    )));
    let page = &streams(&pdf)[0];
    assert!(
        page.contains(&format!("{PT_100} {PT_100} re"))
            && page.contains("(1-1) Tj")
            && page.contains("(note) Tj")
    );
    // 小さい型紙でも A4 より小さくしない
    let (_, (w, h)) = single_pdf(&[rect(0.0, 0.0, 50.0, 50.0)], &[], "").unwrap();
    assert_eq!((w, h), (210.0, 297.0));
    assert!(single_pdf(&[rect(0.0, 0.0, 6000.0, 10.0)], &[], "").is_err());
}

#[test]
fn lettering_images_are_shared_xobjects() {
    let img = Img {
        cols: 16,
        rows: 2,
        hex: "FF00FF00".into(),
        w: 8.0,
        h: 1.0,
        descent: 0.2,
    };
    let lt = Lettering {
        texts: vec![
            PdfText {
                at: (50.0, 50.0),
                text: "FRONT".into(),
                img: Some(0),
            },
            PdfText {
                at: (60.0, 70.0),
                text: "BACK".into(),
                img: Some(7),
            },
        ],
        note: "note".into(),
        note_img: Some(0),
        ui: HashMap::new(),
        imgs: vec![
            img.clone(),
            Img {
                hex: "F".into(),
                ..img.clone()
            },
        ],
    };
    let r = [rect(0.0, 0.0, 400.0, 100.0)];
    let (pdf, t) = tiled_pdf_lettered(&r, &lt, Paper::A4);
    let s = text(&pdf);
    // 絵は 1 つずつ（ページごとに繰り返さない）。中身の合わない絵は空の 1×1
    assert_eq!(s.matches("/Subtype /Image").count(), 2);
    assert!(s.contains("/Width 16 /Height 2 /ImageMask true /BitsPerComponent 1 /Decode [1 0] /Filter /ASCIIHexDecode /Length 9 >>\nstream\nFF00FF00>\nendstream"));
    assert!(s.contains("/Width 1 /Height 1 "));
    assert_eq!(
        s.matches("/XObject << /Im0 4 0 R /Im1 5 0 R >>").count(),
        t.pages
    );
    let pages: Vec<String> = streams(&pdf)
        .into_iter()
        .filter(|p| !p.ends_with(">\n"))
        .collect();
    assert_eq!(pages.len(), t.pages);
    // 注記は全ページに絵で、英字は出さない
    assert!(
        pages
            .iter()
            .all(|p| p.contains("/Im0 Do") && !p.contains("(note) Tj"))
    );
    // 番号が範囲の外の文字は英字に戻る
    assert!(pages.iter().any(|p| p.contains("(BACK) Tj")));
    assert!(!pages.iter().any(|p| p.contains("(FRONT) Tj")));
    // xref の位置が合っている
    let xref: usize = s
        .rsplit("startxref\n")
        .next()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(s[xref..].starts_with("xref"));
    for (i, l) in s[xref..].lines().skip(3).take(5).enumerate() {
        let off: usize = l[..10].parse().unwrap();
        assert!(s[off..].starts_with(&format!("{} 0 obj", i + 1)), "{i}");
    }
}

#[test]
fn img_valid_checks_size() {
    let ok = Img {
        cols: 9,
        rows: 1,
        hex: "FF80".into(),
        w: 1.0,
        h: 1.0,
        descent: 0.0,
    };
    assert!(ok.valid());
    assert!(
        !Img {
            hex: "FF8".into(),
            ..ok.clone()
        }
        .valid()
    );
    assert!(
        !Img {
            hex: "FFZZ".into(),
            ..ok.clone()
        }
        .valid()
    );
    assert!(
        !Img {
            cols: IMG_MAX_COLS + 1,
            ..ok.clone()
        }
        .valid()
    );
    assert!(!Img { w: f64::NAN, ..ok }.valid());
}

/// 四角（"… re S" の 100 mm の行）の位置（pt）。
fn squares(page: &str) -> Vec<(f64, f64)> {
    page.lines()
        .filter(|l| l.ends_with(" re S") && l.contains(&format!("{PT_100} {PT_100} re")))
        .map(|l| {
            let n: Vec<f64> = l
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            (n[1], n[2])
        })
        .collect()
}

#[test]
fn test_square_avoids_pattern_lines() {
    // 大きな L 字と小さな四角: 四角はどれも線に掛からず、パーツ（L 字）の中にもない
    let l = vec![
        (0.0, 0.0),
        (500.0, 0.0),
        (500.0, 120.0),
        (120.0, 120.0),
        (120.0, 600.0),
        (0.0, 600.0),
        (0.0, 0.0),
    ];
    let small = rect(300.0, 400.0, 60.0, 40.0);
    let paths = [l.clone(), small.clone()];
    let (pdf, t) = tiled_pdf_paper(&paths, &[((60.0, 300.0), "FRONT".into())], "", Paper::A4);
    let pages = streams(&pdf);
    assert_eq!(squares(&pages[0]).len(), 1, "page map always has one");
    let (pw, ph) = Paper::A4.pitch();
    let mut placed = 0;
    for (i, page) in pages.iter().enumerate().skip(1) {
        let (c, r) = ((i - 1) % t.cols, (i - 1) / t.cols);
        for (x, y) in squares(page) {
            placed += 1;
            let (gx, gy) = (
                x / PT - MARGIN + c as f64 * pw,
                y / PT - MARGIN + r as f64 * ph,
            );
            assert!(
                !paths
                    .iter()
                    .any(|p| touches(p, gx, gy, gx + 100.0, gy + 100.0)),
                "page {i}: {gx} {gy}"
            );
            assert!(
                !enclosed(&paths, (gx + 50.0, gy + 50.0)),
                "inside a piece on page {i}"
            );
        }
    }
    assert!(placed >= 1);
    // 線で埋まったページには描かない
    let full: Vec<Vec<(f64, f64)>> = (0..=110)
        .map(|k| vec![(0.0, k as f64 * 5.0), (380.0, k as f64 * 5.0)])
        .collect();
    let (pdf, _) = tiled_pdf(&full);
    assert!(streams(&pdf).iter().skip(1).all(|p| squares(p).is_empty()));
    assert_eq!(squares(&streams(&pdf)[0]).len(), 1);
}

#[test]
fn ui_phrases_use_images_when_given() {
    let img = Img {
        cols: 8,
        rows: 1,
        hex: "FF".into(),
        w: 30.0,
        h: 3.0,
        descent: 0.5,
    };
    let keys = ui_texts_ja(10.0);
    assert_eq!(keys.len(), 5);
    assert_eq!(ui_texts_ja(0.0).len(), 4);
    let mut lt = Lettering::default();
    for (i, (k, _)) in keys.iter().enumerate() {
        lt.imgs.push(img.clone());
        lt.ui.insert(k.to_string(), i);
    }
    let r = [rect(0.0, 0.0, 400.0, 100.0)];
    let p = Paper {
        overlap: 10.0,
        ..Paper::A4
    };
    let (pdf, _) = tiled_pdf_lettered(&r, &lt, p);
    let s = text(&pdf);
    for en in [
        "(Page map)",
        "pages after this one",
        "Overlap 10 mm",
        "Print at 100%",
        "Test square",
    ] {
        assert!(!s.contains(en), "{en}");
    }
    let (pdf, _) = tiled_pdf_lettered(&r, &Lettering::default(), p);
    let s = text(&pdf);
    for en in [
        "(Page map)",
        "pages after this one",
        "Overlap 10 mm",
        "Print at 100%",
        "Test square",
    ] {
        assert!(s.contains(en), "{en}");
    }
}

#[test]
fn page_map_frames_do_not_overlap_with_glue() {
    let r = [rect(0.0, 0.0, 500.0, 700.0)];
    let p = Paper {
        overlap: 10.0,
        ..Paper::A4
    };
    let (pdf, t) = tiled_pdf_paper(&r, &[], "", p);
    let map = &streams(&pdf)[0];
    // 0.8 w の後の枠（re S）。隣の枠の左端 = 前の枠の右端
    let frames: Vec<Vec<f64>> = map
        .split("0 G 0.8 w")
        .nth(1)
        .unwrap()
        .lines()
        .filter(|l| l.ends_with(" re S") && !l.contains("283.46"))
        .map(|l| {
            l.split_whitespace()
                .take(4)
                .map(|w| w.parse().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(frames.len(), t.pages - 1);
    let (a, b) = (&frames[0], &frames[1]);
    assert!((a[0] + a[2] - b[0]).abs() < 0.02, "{a:?} {b:?}");
    assert!(map.contains("re f 0 g") && map.contains("0.6 G"));
}
