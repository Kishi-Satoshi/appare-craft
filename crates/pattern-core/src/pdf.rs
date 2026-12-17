//! A4 分割の実寸 PDF と、その元になる DXF の読み取り。
//!
//! 線はすべて `sketch.export_dxf` の既定の出力（`LINE` と `ARC`）から読む。ラベルも字形の輪郭線として
//! 来るので、PDF にそのまま載る。PDF 自身が書く注記だけが標準フォント Helvetica の英数字。

use std::collections::HashMap;
use std::fmt::Write as _;

/// 1 mm を pt に。
const PT: f64 = 72.0 / 25.4;
/// A4 縦（mm）。
const PAGE_W: f64 = 210.0;
const PAGE_H: f64 = 297.0;
/// 余白（mm）と、1 ページに載る範囲。
const MARGIN: f64 = 10.0;
const AREA_W: f64 = PAGE_W - 2.0 * MARGIN;
const AREA_H: f64 = PAGE_H - 2.0 * MARGIN;

/// 分割の結果。`pages` はページ配置図を含む全ページ数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tiling {
    pub pages: usize,
    pub cols: usize,
    pub rows: usize,
}

/// DXF から読んだ 1 本の線（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct DxfPath {
    pub pts: Vec<(f64, f64)>,
    pub closed: bool,
}

/// 既定の `sketch.export_dxf` の出力を読み、つながった線ごとの折れ線にする。
///
/// `LINE` と `ARC` だけを読み（`ARC` は弦の誤差 0.1 mm 以下の折れ線にする）、ちょうど 2 本の線が集まる点
/// （誤差 0.001 mm）でだけ線を連結する。3 本以上が集まる点では切る。それ以外の図形はその種類名を `Err` で返す。
pub fn dxf_entities(text: &str) -> Result<Vec<DxfPath>, String> {
    let mut pieces: Vec<Vec<(f64, f64)>> = Vec::new();
    for (kind, codes) in raw_entities(text) {
        let g = |k: i32| codes.iter().find(|(c, _)| *c == k).map(|(_, v)| *v);
        let need = |k: i32| g(k).ok_or_else(|| format!("{kind} has no group code {k}"));
        match kind.as_str() {
            "LINE" => pieces.push(vec![(need(10)?, need(20)?), (need(11)?, need(21)?)]),
            "ARC" => pieces.push(arc_points(
                need(10)?,
                need(20)?,
                need(40)?,
                need(50)?,
                need(51)?,
            )),
            // 文字図形は線ではないので読み飛ばす（役割別の DXF のパーツ名）
            "TEXT" => {}
            other => return Err(format!("unsupported DXF entity {other}")),
        }
    }
    Ok(join(pieces))
}

/// ENTITIES 節の図形: 種類と、数値として読めたグループコードの値。
pub(crate) fn raw_entities(text: &str) -> Vec<(String, Vec<(i32, f64)>)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut out: Vec<(String, Vec<(i32, f64)>)> = Vec::new();
    let mut inside = false;
    for pair in lines.chunks(2) {
        let [code, value] = pair else { break };
        let Ok(code) = code.parse::<i32>() else {
            continue;
        };
        if code == 2 && *value == "ENTITIES" {
            inside = true;
        } else if inside && code == 0 {
            if *value == "ENDSEC" {
                break;
            }
            out.push((value.to_string(), Vec::new()));
        } else if inside && let (Some(e), Ok(v)) = (out.last_mut(), value.parse::<f64>()) {
            e.1.push((code, v));
        }
    }
    out
}

/// 反時計回りの円弧を、弦の誤差 0.1 mm 以下の折れ線に。
fn arc_points(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Vec<(f64, f64)> {
    let mut sweep = (a1 - a0).rem_euclid(360.0);
    if sweep == 0.0 {
        sweep = 360.0;
    }
    let step = if r > 0.1 {
        2.0 * (1.0 - 0.1 / r).acos().to_degrees()
    } else {
        sweep
    };
    let n = ((sweep / step).ceil() as usize).max(1);
    (0..=n)
        .map(|i| {
            let t = (a0 + sweep * i as f64 / n as f64).to_radians();
            (cx + r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

type Key = (i64, i64);

fn key(p: (f64, f64)) -> Key {
    ((p.0 * 1000.0).round() as i64, (p.1 * 1000.0).round() as i64)
}

/// 端がちょうど 2 本で共有される点でだけ線をつなぐ。
fn join(pieces: Vec<Vec<(f64, f64)>>) -> Vec<DxfPath> {
    let ends = |p: &Vec<(f64, f64)>| (key(p[0]), key(p[p.len() - 1]));
    let mut at: HashMap<Key, Vec<usize>> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        let (a, b) = ends(p);
        at.entry(a).or_default().push(i);
        at.entry(b).or_default().push(i);
    }
    let mut used = vec![false; pieces.len()];
    let mut out = Vec::new();
    for start in 0..pieces.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut pts = pieces[start].clone();
        // 前へ、次に後ろへ伸ばす
        for forward in [true, false] {
            loop {
                let end = if forward {
                    key(pts[pts.len() - 1])
                } else {
                    key(pts[0])
                };
                let Some(list) = at.get(&end).filter(|l| l.len() == 2) else {
                    break;
                };
                let Some(&next) = list.iter().find(|&&j| !used[j]) else {
                    break;
                };
                used[next] = true;
                let mut q = pieces[next].clone();
                let (a, _) = ends(&q);
                if forward {
                    if a != end {
                        q.reverse();
                    }
                    pts.extend(q.into_iter().skip(1));
                } else {
                    if a == end {
                        q.reverse();
                    }
                    q.pop();
                    q.extend(pts);
                    pts = q;
                }
            }
        }
        let (a, b) = (key(pts[0]), key(pts[pts.len() - 1]));
        let closed = pts.len() > 2 && a == b && at.get(&a).is_some_and(|l| l.len() == 2);
        if closed {
            pts.pop();
        }
        out.push(DxfPath { pts, closed });
    }
    out
}

/// 折れ線（mm）を A4 縦に分割した実寸の PDF。1 ページ目はページ配置図。
pub fn tiled_pdf(paths: &[Vec<(f64, f64)>]) -> (Vec<u8>, Tiling) {
    tiled_pdf_with(paths, &[], "")
}

/// `tiled_pdf` に、パーツ名などの文字（中央の点と英数字の文字列）と、全ページの下に入れる注記を足したもの。
pub fn tiled_pdf_with(
    paths: &[Vec<(f64, f64)>],
    texts: &[((f64, f64), String)],
    note: &str,
) -> (Vec<u8>, Tiling) {
    let all = paths.iter().flatten();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in all {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 {
        (x0, y0, x1, y1) = (0.0, 0.0, 0.0, 0.0);
    }
    let cols = (((x1 - x0) / AREA_W).ceil() as usize).max(1);
    let rows = (((y1 - y0) / AREA_H).ceil() as usize).max(1);
    let tile = |c: usize, r: usize| (x0 + c as f64 * AREA_W, y0 + r as f64 * AREA_H);

    let mut tiles = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let (tx, ty) = tile(c, r);
            let hit = paths
                .iter()
                .any(|p| touches(p, tx, ty, tx + AREA_W, ty + AREA_H));
            if hit || paths.is_empty() {
                tiles.push((c, r));
            }
        }
    }

    let foot = |s: &mut String| {
        if !note.is_empty() {
            label(s, MARGIN * PT, 4.0 * PT, 8.0, &pdf_text(note));
        }
    };
    let mut first = page_map(paths, (x0, y0), cols, rows, &tiles);
    foot(&mut first);
    let mut contents = vec![first];
    for &(c, r) in &tiles {
        let (tx, ty) = tile(c, r);
        let mut s = tile_page(paths, (tx, ty), c, r);
        for ((x, y), t) in texts {
            if *x >= tx && *x < tx + AREA_W && *y >= ty && *y < ty + AREA_H {
                let t = pdf_text(t);
                let w = t.len() as f64 * 14.0 * 0.55;
                label(
                    &mut s,
                    (x - tx + MARGIN) * PT - w / 2.0,
                    (y - ty + MARGIN) * PT,
                    14.0,
                    &t,
                );
            }
        }
        foot(&mut s);
        contents.push(s);
    }
    let pages = contents.len();
    (write_pdf(&contents), Tiling { pages, cols, rows })
}

/// 線分のどれかが矩形に掛かるか（Liang–Barsky の切り取り）。
fn touches(p: &[(f64, f64)], xa: f64, ya: f64, xb: f64, yb: f64) -> bool {
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        for (pp, q) in [
            (-dx, a.0 - xa),
            (dx, xb - a.0),
            (-dy, a.1 - ya),
            (dy, yb - a.1),
        ] {
            if pp == 0.0 {
                if q < 0.0 {
                    return false;
                }
            } else {
                let t = q / pp;
                if pp < 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
            }
        }
        t0 <= t1
    };
    match p {
        [only] => seg(*only, *only),
        _ => p.windows(2).any(|w| seg(w[0], w[1])),
    }
}

/// PDF の文字列に入れられる形（ASCII の表示文字だけ、括弧と \\ はエスケープ）。
fn pdf_text(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if c.is_ascii_graphic() || c == ' ' => o.push(c),
            _ => o.push('?'),
        }
    }
    o
}

pub(crate) fn label(s: &mut String, x: f64, y: f64, size: f64, text: &str) {
    let _ = writeln!(s, "BT /F1 {size} Tf {x:.2} {y:.2} Td ({text}) Tj ET");
}

/// 線を pt の座標で描く。`f` は mm の点を pt に写す。
pub(crate) fn stroke(
    s: &mut String,
    paths: &[Vec<(f64, f64)>],
    f: impl Fn((f64, f64)) -> (f64, f64),
) {
    for p in paths.iter().filter(|p| !p.is_empty()) {
        let pts: Vec<(f64, f64)> = p.iter().map(|&q| f(q)).collect();
        if pts.len() == 2 {
            let _ = writeln!(
                s,
                "{:.2} {:.2} m {:.2} {:.2} l S",
                pts[0].0, pts[0].1, pts[1].0, pts[1].1
            );
            continue;
        }
        for (i, q) in pts.iter().enumerate() {
            let _ = writeln!(
                s,
                "{:.2} {:.2} {}",
                q.0,
                q.1,
                if i == 0 { "m" } else { "l" }
            );
        }
        s.push_str("S\n");
    }
}

/// 型紙の 1 ページ。原点 (tx, ty) の範囲を、余白の内側に 1:1 で描く。
fn tile_page(paths: &[Vec<(f64, f64)>], (tx, ty): (f64, f64), c: usize, r: usize) -> String {
    let mut s = String::new();
    let (m, w, h) = (MARGIN * PT, AREA_W * PT, AREA_H * PT);
    // 型紙の線（余白の内側だけ）
    let _ = writeln!(s, "q {m:.2} {m:.2} {w:.2} {h:.2} re W n 0.6 w");
    // このページに掛かる線だけを描く（全ページに全部の線を書くと PDF が何倍にもなる）
    let here: Vec<Vec<(f64, f64)>> = paths
        .iter()
        .filter(|p| touches(p, tx, ty, tx + AREA_W, ty + AREA_H))
        .cloned()
        .collect();
    stroke(&mut s, &here, |(x, y)| {
        ((x - tx + MARGIN) * PT, (y - ty + MARGIN) * PT)
    });
    s.push_str("Q\n");
    // 四隅の貼り合わせ用十字マーク（長さ 10 mm）
    let arm = 5.0 * PT;
    s.push_str("0.3 w\n");
    for (x, y) in [(m, m), (m + w, m), (m, m + h), (m + w, m + h)] {
        let _ = writeln!(s, "{:.2} {y:.2} m {:.2} {y:.2} l S", x - arm, x + arm);
        let _ = writeln!(s, "{x:.2} {:.2} m {x:.2} {:.2} l S", y - arm, y + arm);
    }
    // 100 mm の確認用正方形
    let (sx, sy, side) = (m + 5.0 * PT, m + 5.0 * PT, 100.0 * PT);
    let _ = writeln!(s, "0.5 w {sx:.2} {sy:.2} {side:.2} {side:.2} re S");
    label(&mut s, sx + 3.0 * PT, sy + 3.0 * PT, 9.0, "100 mm");
    // ページ番号と注意書き
    label(
        &mut s,
        m,
        (PAGE_H - 7.0) * PT,
        9.0,
        "Print at 100% / Actual size",
    );
    label(
        &mut s,
        (PAGE_W - MARGIN - 15.0) * PT,
        (PAGE_H - 7.0) * PT,
        12.0,
        &format!("{}-{}", c + 1, r + 1),
    );
    s
}

/// ページ配置図: 全体を縮小し、印刷するページの枠と番号を重ねる。
fn page_map(
    paths: &[Vec<(f64, f64)>],
    (x0, y0): (f64, f64),
    cols: usize,
    rows: usize,
    tiles: &[(usize, usize)],
) -> String {
    let mut s = String::new();
    let (gw, gh) = (cols as f64 * AREA_W, rows as f64 * AREA_H);
    let k = ((AREA_W - 10.0) / gw).min((AREA_H - 30.0) / gh);
    let (ox, oy) = (MARGIN + 5.0, MARGIN + 5.0);
    let f = |(x, y): (f64, f64)| ((ox + (x - x0) * k) * PT, (oy + (y - y0) * k) * PT);
    s.push_str("0.3 w\n");
    stroke(&mut s, paths, f);
    s.push_str("0.8 w\n");
    for &(c, r) in tiles {
        let (a, b) = f((x0 + c as f64 * AREA_W, y0 + r as f64 * AREA_H));
        let _ = writeln!(
            s,
            "{a:.2} {b:.2} {:.2} {:.2} re S",
            AREA_W * k * PT,
            AREA_H * k * PT
        );
        label(
            &mut s,
            a + 3.0,
            b + 3.0,
            10.0,
            &format!("{}-{}", c + 1, r + 1),
        );
    }
    label(&mut s, MARGIN * PT, (PAGE_H - 12.0) * PT, 14.0, "Page map");
    let n = tiles.len();
    label(
        &mut s,
        MARGIN * PT,
        (PAGE_H - 18.0) * PT,
        9.0,
        &format!(
            "{n} pages after this one. Print at 100% / Actual size, then tape them by column-row."
        ),
    );
    s
}

/// ページの内容を並べた PDF 1.4（A4 縦）。
fn write_pdf(contents: &[String]) -> Vec<u8> {
    write_pdf_sized(contents, "595.28 841.89")
}

/// ページの内容を並べた PDF 1.4。`media` は MediaBox の幅と高さ（pt）。
pub(crate) fn write_pdf_sized(contents: &[String], media: &str) -> Vec<u8> {
    let n = contents.len();
    // 1: Catalog, 2: Pages, 3: Font, 4..: Page と Contents を交互に
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {n} >>",
            (0..n)
                .map(|i| format!("{} 0 R", 4 + 2 * i))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    for (i, c) in contents.iter().enumerate() {
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {media}] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        objs.push(format!("<< /Length {} >>\nstream\n{c}endstream", c.len()));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for off in offsets {
        let _ = writeln!(out, "{off:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    );
    out.into_bytes()
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
