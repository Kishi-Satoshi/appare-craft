//! A4・A3 分割（のりしろ付きも）と大判 1 枚の実寸 PDF と、その元になる DXF の読み取り。
//!
//! 線はすべて `sketch.export_dxf` の既定の出力（`LINE` と `ARC`）から読む。ラベルも字形の輪郭線として
//! 来るので、PDF にそのまま載る。PDF 自身が書く注記だけが標準フォント Helvetica の英数字。

use std::collections::HashMap;
use std::fmt::Write as _;

/// 1 mm を pt に。
const PT: f64 = 72.0 / 25.4;
/// 余白（mm）。
const MARGIN: f64 = 10.0;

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

/// 紙の大きさ（mm）と、隣のページと重ねる幅（のりしろ、mm）。余白は `MARGIN`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub w: f64,
    pub h: f64,
    pub overlap: f64,
}

impl Paper {
    /// A4 縦、のりしろなし。
    pub const A4: Paper = Paper {
        w: 210.0,
        h: 297.0,
        overlap: 0.0,
    };
    /// A3 縦、のりしろなし。
    pub const A3: Paper = Paper {
        w: 297.0,
        h: 420.0,
        overlap: 0.0,
    };
    /// 余白の内側（線を描く範囲）の幅と高さ。
    fn area(&self) -> (f64, f64) {
        (self.w - 2.0 * MARGIN, self.h - 2.0 * MARGIN)
    }
    /// タイルの間隔（範囲 − のりしろ）。
    fn pitch(&self) -> (f64, f64) {
        let (aw, ah) = self.area();
        (aw - self.overlap, ah - self.overlap)
    }
    fn media(&self) -> String {
        format!("{:.2} {:.2}", self.w * PT, self.h * PT)
    }
}

/// 文字の絵（1 bit の画像マスク）。日本語の文字をブラウザで絵にしたもの。
/// `hex` は 1 = 墨、各行の左が上位ビット、行はバイト単位で詰め、上の行から。`w`・`h` は紙の上の大きさ（mm）、
/// `descent` は絵の下端から文字の基準線までの高さ（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct Img {
    pub cols: usize,
    pub rows: usize,
    pub hex: String,
    pub w: f64,
    pub h: f64,
    pub descent: f64,
}

/// 1 枚の絵の大きさの上限（ピクセル）。
pub const IMG_MAX_COLS: usize = 2400;
pub const IMG_MAX_ROWS: usize = 120;

impl Img {
    /// 大きさと中身の長さが合っているか。
    pub fn valid(&self) -> bool {
        self.cols > 0
            && self.rows > 0
            && self.cols <= IMG_MAX_COLS
            && self.rows <= IMG_MAX_ROWS
            && self.hex.len() == self.rows * self.cols.div_ceil(8) * 2
            && self.hex.bytes().all(|b| b.is_ascii_hexdigit())
            && self.w > 0.0
            && self.h > 0.0
            && self.w.is_finite()
            && self.h.is_finite()
            && self.descent.is_finite()
    }
}

/// PDF に置く文字 1 つ。`img` は `imgs` の番号（あれば絵で、無ければ `text` を英字で）。
#[derive(Debug, Clone, PartialEq)]
pub struct PdfText {
    pub at: (f64, f64),
    pub text: String,
    pub img: Option<usize>,
}

/// 絵つきの文字と注記で作る PDF の材料。
#[derive(Debug, Clone, Default)]
pub struct Lettering {
    pub texts: Vec<PdfText>,
    pub note: String,
    pub note_img: Option<usize>,
    pub imgs: Vec<Img>,
    /// 決まり文句（キーは `ui_texts_ja` のもの）→ 絵の番号。無いものは英字。
    pub ui: HashMap<String, usize>,
}

/// 決まり文句の日本語（キー, 文）。`overlap` が 0 ならのりしろの説明は入れない。ページ数は入れない。
pub fn ui_texts_ja(overlap: f64) -> Vec<(&'static str, String)> {
    let mut v = vec![
        ("page_map", "ページ配置図".to_string()),
        (
            "map_help",
            "実際のサイズ（100%）で印刷し、各ページ右上の「列-行」の番号のとおりに並べて、十字を重ねて貼ります。".into(),
        ),
        ("print_100", "実際のサイズ（100%）で印刷".into()),
        (
            "square_help",
            "↓ 試し刷りの四角（実寸）: 先にこのページだけ印刷して 100 mm を測ります。".into(),
        ),
    ];
    if overlap > 0.0 {
        v.push((
            "overlap_help",
            format!("のりしろ {overlap:.0} mm: 次のページの左と下の余白を切り、端を破線（glue）に合わせて貼ります。"),
        ));
    }
    v
}

impl Lettering {
    fn plain(texts: &[((f64, f64), String)], note: &str) -> Self {
        Lettering {
            texts: texts
                .iter()
                .map(|(at, t)| PdfText {
                    at: *at,
                    text: t.clone(),
                    img: None,
                })
                .collect(),
            note: note.into(),
            note_img: None,
            imgs: Vec::new(),
            ui: HashMap::new(),
        }
    }
    /// 決まり文句を書く。絵があれば `ja_at`（pt、左下の基準線）に絵、無ければ (x, y) に英字。
    fn ui_label(
        &self,
        s: &mut String,
        key: &str,
        (x, y): (f64, f64),
        size: f64,
        en: &str,
        ja_at: Option<(f64, f64)>,
    ) {
        if let Some((i, m)) = self.img(self.ui.get(key).copied()) {
            let (jx, jy) = ja_at.unwrap_or((x, y));
            place_img(s, i, m, jx, jy - m.descent * PT);
        } else {
            label(s, x, y, size, en);
        }
    }
    /// 番号が範囲の外か、中身の合わない絵は使わない（英字に戻す）。
    fn img(&self, i: Option<usize>) -> Option<(usize, &Img)> {
        let i = i?;
        self.imgs.get(i).filter(|m| m.valid()).map(|m| (i, m))
    }
    fn foot(&self, s: &mut String) {
        if let Some((i, m)) = self.img(self.note_img) {
            place_img(s, i, m, MARGIN * PT, (4.0 - m.descent) * PT);
        } else if !self.note.is_empty() {
            label(s, MARGIN * PT, 4.0 * PT, 8.0, &pdf_text(&self.note));
        }
    }
}

/// 絵 `i` を左下 (x, y)（pt）に置く。
fn place_img(s: &mut String, i: usize, m: &Img, x: f64, y: f64) {
    let _ = writeln!(
        s,
        "q 0 g {:.3} 0 0 {:.3} {x:.2} {y:.2} cm /Im{i} Do Q",
        m.w * PT,
        m.h * PT
    );
}

/// 大判 1 枚の紙の上限（mm）。PDF のページは 200 インチまで。
pub const SINGLE_MAX: f64 = 5000.0;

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
    tiled_pdf_paper(paths, texts, note, Paper::A4)
}

fn bounds(paths: &[Vec<(f64, f64)>]) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in paths.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        (x0, y0, x1, y1)
    }
}

/// 紙 `paper` に分割した実寸の PDF。のりしろがあると、隣のページと `overlap` だけ重ねて分ける。
pub fn tiled_pdf_paper(
    paths: &[Vec<(f64, f64)>],
    texts: &[((f64, f64), String)],
    note: &str,
    paper: Paper,
) -> (Vec<u8>, Tiling) {
    tiled_pdf_lettered(paths, &Lettering::plain(texts, note), paper)
}

/// `tiled_pdf_paper` の、文字に絵（日本語）を使えるもの。
pub fn tiled_pdf_lettered(
    paths: &[Vec<(f64, f64)>],
    lt: &Lettering,
    paper: Paper,
) -> (Vec<u8>, Tiling) {
    let (x0, y0, x1, y1) = bounds(paths);
    let (aw, ah) = paper.area();
    let (pw, ph) = paper.pitch();
    let o = paper.overlap;
    let cols = ((((x1 - x0) - o) / pw).ceil() as usize).max(1);
    let rows = ((((y1 - y0) - o) / ph).ceil() as usize).max(1);
    let tile = |c: usize, r: usize| (x0 + c as f64 * pw, y0 + r as f64 * ph);
    // そのタイルが受け持つ範囲（重なりは前のタイルのもの。最後の列・行は範囲いっぱい）
    let owned = |c: usize, r: usize| {
        let (tx, ty) = tile(c, r);
        let w = if c + 1 == cols { aw } else { pw };
        let h = if r + 1 == rows { ah } else { ph };
        (tx, ty, tx + w, ty + h)
    };

    let mut tiles = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let (xa, ya, xb, yb) = owned(c, r);
            if paths.is_empty() || paths.iter().any(|p| touches(p, xa, ya, xb, yb)) {
                tiles.push((c, r));
            }
        }
    }

    let foot = |s: &mut String| lt.foot(s);
    let boxes = lt.boxes();
    let mut first = page_map(paths, (x0, y0), cols, rows, &tiles, paper, lt);
    foot(&mut first);
    let mut contents = vec![first];
    for &(c, r) in &tiles {
        let (tx, ty) = tile(c, r);
        // 四角はタイルの間隔の内側（十字から 6 mm 離す。のりしろの線にも掛からない）
        let spot = square_spot(
            paths,
            &boxes,
            (tx + 3.0, ty + 3.0, tx + pw - 3.0, ty + ph - 3.0),
        );
        let mut s = tile_page(
            paths,
            (tx, ty),
            paper,
            &format!("{}-{}", c + 1, r + 1),
            spot,
            lt,
        );
        if o > 0.0 {
            glue_lines(&mut s, paper, c, r, &tiles);
        }
        let (xa, ya, xb, yb) = owned(c, r);
        put_texts(&mut s, lt, (tx, ty), (xa, ya, xb, yb));
        foot(&mut s);
        contents.push(s);
    }
    let pages = contents.len();
    (
        write_pdf_images(&contents, &paper.media(), &lt.imgs),
        Tiling { pages, cols, rows },
    )
}

/// 大判 1 枚の実寸 PDF（コピー店・プロッター向け）。紙は型紙全体 + 余白（A4 より小さくはしない）。
/// 戻り値は PDF と紙の幅・高さ（mm）。紙が `SINGLE_MAX` を越えるときは Err。
pub fn single_pdf(
    paths: &[Vec<(f64, f64)>],
    texts: &[((f64, f64), String)],
    note: &str,
) -> Result<(Vec<u8>, (f64, f64)), String> {
    single_pdf_lettered(paths, &Lettering::plain(texts, note))
}

/// `single_pdf` の、文字に絵（日本語）を使えるもの。
pub fn single_pdf_lettered(
    paths: &[Vec<(f64, f64)>],
    lt: &Lettering,
) -> Result<(Vec<u8>, (f64, f64)), String> {
    let (x0, y0, x1, y1) = bounds(paths);
    let mut w = (x1 - x0 + 2.0 * MARGIN).max(Paper::A4.w).ceil();
    let h = (y1 - y0 + 2.0 * MARGIN).max(Paper::A4.h).ceil();
    // 四角は型紙の空いた角に。無ければ紙を右に広げて、型紙の右に置く
    let boxes = lt.boxes();
    let spot = square_spot(
        paths,
        &boxes,
        (x0, y0, x0 + w - 2.0 * MARGIN, y0 + h - 2.0 * MARGIN),
    )
    .unwrap_or_else(|| {
        w = w.max(x1 - x0 + SQ + 2.0 * SQ_PAD + 2.0 * MARGIN).ceil();
        (x1 + SQ_PAD, y0 + SQ_PAD)
    });
    if w > SINGLE_MAX || h > SINGLE_MAX {
        return Err(format!(
            "紙が {:.0} × {:.0} cm になり、PDF の上限（{:.0} cm）を越えます",
            w / 10.0,
            h / 10.0,
            SINGLE_MAX / 10.0
        ));
    }
    let paper = Paper { w, h, overlap: 0.0 };
    let mut s = tile_page(paths, (x0, y0), paper, "1-1", Some(spot), lt);
    put_texts(
        &mut s,
        lt,
        (x0, y0),
        (f64::MIN, f64::MIN, f64::MAX, f64::MAX),
    );
    lt.foot(&mut s);
    Ok((write_pdf_images(&[s], &paper.media(), &lt.imgs), (w, h)))
}

/// 受け持つ範囲にある文字を、そのページに 1 回だけ置く。
fn put_texts(
    s: &mut String,
    lt: &Lettering,
    (tx, ty): (f64, f64),
    (xa, ya, xb, yb): (f64, f64, f64, f64),
) {
    for PdfText {
        at: (x, y),
        text: t,
        img,
    } in &lt.texts
    {
        if *x >= xa && *x < xb && *y >= ya && *y < yb {
            if let Some((i, m)) = lt.img(*img) {
                place_img(
                    s,
                    i,
                    m,
                    (x - tx + MARGIN - m.w / 2.0) * PT,
                    (y - ty + MARGIN - m.descent) * PT,
                );
                continue;
            }
            let t = pdf_text(t);
            let w = t.len() as f64 * 14.0 * 0.55;
            label(
                s,
                (x - tx + MARGIN) * PT - w / 2.0,
                (y - ty + MARGIN) * PT,
                14.0,
                &t,
            );
        }
    }
}

/// のりしろの線: 右隣と上隣のページがあるとき、そのページの描く範囲の端が来る所（範囲の端から
/// `overlap` 内側）に破線と「glue c-r」。隣のページの左と下の余白を切り落とし、端をこの線に合わせて貼る。
fn glue_lines(s: &mut String, paper: Paper, c: usize, r: usize, tiles: &[(usize, usize)]) {
    let (aw, ah) = paper.area();
    let (pw, ph) = paper.pitch();
    let m = MARGIN * PT;
    s.push_str("q 0.4 w [3 2] 0 d\n");
    if tiles.contains(&(c + 1, r)) {
        let x = (MARGIN + pw) * PT;
        let _ = writeln!(s, "{x:.2} {m:.2} m {x:.2} {:.2} l S", m + ah * PT);
        label(
            s,
            x + 2.0,
            m + ah * PT / 2.0,
            7.0,
            &format!("glue {}-{}", c + 2, r + 1),
        );
    }
    if tiles.contains(&(c, r + 1)) {
        let y = (MARGIN + ph) * PT;
        let _ = writeln!(s, "{m:.2} {y:.2} m {:.2} {y:.2} l S", m + aw * PT);
        label(
            s,
            m + aw * PT / 2.0,
            y + 2.0,
            7.0,
            &format!("glue {}-{}", c + 1, r + 2),
        );
    }
    s.push_str("Q\n");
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
/// 試し刷りの四角の 1 辺と、まわりに空ける幅（mm）。
const SQ: f64 = 100.0;
const SQ_PAD: f64 = 3.0;

impl Lettering {
    /// 文字の占める矩形（型紙の座標、mm）。
    fn boxes(&self) -> Vec<(f64, f64, f64, f64)> {
        self.texts
            .iter()
            .map(|t| {
                let (x, y) = t.at;
                if let Some((_, m)) = self.img(t.img) {
                    (
                        x - m.w / 2.0,
                        y - m.descent,
                        x + m.w / 2.0,
                        y - m.descent + m.h,
                    )
                } else {
                    let w = pdf_text(&t.text).len() as f64 * 14.0 * 0.55 / PT;
                    (x - w / 2.0, y - 1.5, x + w / 2.0, y + 14.0 / PT)
                }
            })
            .collect()
    }
}

/// 点がパーツの中らしいか: 上下左右の 4 方向へ伸ばした線が、どれも型紙の線に当たる（閉じていない線でも使える控えめな判定）。
fn enclosed(paths: &[Vec<(f64, f64)>], (x, y): (f64, f64)) -> bool {
    let far = 1e7;
    [
        (x - far, y, x, y),
        (x, y, x + far, y),
        (x, y - far, x, y),
        (x, y, x, y + far),
    ]
    .iter()
    .all(|&(xa, ya, xb, yb)| paths.iter().any(|p| touches(p, xa, ya, xb, yb)))
}

/// 試し刷りの四角を置ける左下の点（型紙の座標、mm）。範囲 `(xa, ya, xb, yb)` の 4 つの角を左下・右下・左上・右上の順に試し、
/// 線にも文字にも掛からず、パーツの中でもない最初の所。どこも駄目なら None。
fn square_spot(
    paths: &[Vec<(f64, f64)>],
    boxes: &[(f64, f64, f64, f64)],
    (xa, ya, xb, yb): (f64, f64, f64, f64),
) -> Option<(f64, f64)> {
    let need = SQ + 2.0 * SQ_PAD;
    if xb - xa < need || yb - ya < need {
        return None;
    }
    let (l, r, b, t) = (xa + SQ_PAD, xb - SQ_PAD - SQ, ya + SQ_PAD, yb - SQ_PAD - SQ);
    [(l, b), (r, b), (l, t), (r, t)]
        .into_iter()
        .find(|&(x, y)| {
            let (bx0, by0, bx1, by1) = (x - SQ_PAD, y - SQ_PAD, x + SQ + SQ_PAD, y + SQ + SQ_PAD);
            !paths.iter().any(|p| touches(p, bx0, by0, bx1, by1))
                && !boxes
                    .iter()
                    .any(|&(a, c, e, f)| a < bx1 && e > bx0 && c < by1 && f > by0)
                && ![
                    (bx0, by0),
                    (bx1, by0),
                    (bx0, by1),
                    (bx1, by1),
                    (x + SQ / 2.0, y + SQ / 2.0),
                ]
                .iter()
                .any(|&q| enclosed(paths, q))
        })
}

/// 100 mm の確認用正方形を左下 (x, y)（pt）に。
fn draw_square(s: &mut String, x: f64, y: f64) {
    let side = SQ * PT;
    let _ = writeln!(s, "0.5 w {x:.2} {y:.2} {side:.2} {side:.2} re S");
    label(s, x + 3.0 * PT, y + 3.0 * PT, 9.0, "100 mm");
}

/// ページの型紙の線・十字・番号。`square` は試し刷りの四角の左下（型紙の座標、mm）。
fn tile_page(
    paths: &[Vec<(f64, f64)>],
    (tx, ty): (f64, f64),
    paper: Paper,
    name: &str,
    square: Option<(f64, f64)>,
    lt: &Lettering,
) -> String {
    let mut s = String::new();
    let (aw, ah) = paper.area();
    let (pw, ph) = paper.pitch();
    let (m, w, h) = (MARGIN * PT, aw * PT, ah * PT);
    // 型紙の線（余白の内側だけ）
    let _ = writeln!(s, "q {m:.2} {m:.2} {w:.2} {h:.2} re W n 0.6 w");
    // このページに掛かる線だけを描く（全ページに全部の線を書くと PDF が何倍にもなる）
    let here: Vec<Vec<(f64, f64)>> = paths
        .iter()
        .filter(|p| touches(p, tx, ty, tx + aw, ty + ah))
        .cloned()
        .collect();
    stroke(&mut s, &here, |(x, y)| {
        ((x - tx + MARGIN) * PT, (y - ty + MARGIN) * PT)
    });
    s.push_str("Q\n");
    // 貼り合わせ用十字マーク（長さ 10 mm）。タイルの間隔の四隅なので、のりしろがあっても隣のページの十字と重なる
    let arm = 5.0 * PT;
    s.push_str("0.3 w\n");
    let (cw, ch) = (pw * PT, ph * PT);
    for (x, y) in [(m, m), (m + cw, m), (m, m + ch), (m + cw, m + ch)] {
        let _ = writeln!(s, "{:.2} {y:.2} m {:.2} {y:.2} l S", x - arm, x + arm);
        let _ = writeln!(s, "{x:.2} {:.2} m {x:.2} {:.2} l S", y - arm, y + arm);
    }
    // 100 mm の確認用正方形（型紙の線に掛からない所があるときだけ）
    if let Some((x, y)) = square {
        draw_square(&mut s, (x - tx + MARGIN) * PT, (y - ty + MARGIN) * PT);
    }
    // ページ番号と注意書き
    let top = (paper.h - 7.0) * PT;
    lt.ui_label(
        &mut s,
        "print_100",
        (m, top),
        9.0,
        "Print at 100% / Actual size",
        Some((m, (paper.h - 8.0) * PT)),
    );
    label(&mut s, (paper.w - MARGIN - 15.0) * PT, top, 12.0, name);
    s
}

/// ページ配置図: 全体を縮小し、印刷するページの枠と番号を重ねる。
fn page_map(
    paths: &[Vec<(f64, f64)>],
    (x0, y0): (f64, f64),
    cols: usize,
    rows: usize,
    tiles: &[(usize, usize)],
    paper: Paper,
    lt: &Lettering,
) -> String {
    let mut s = String::new();
    let (aw, ah) = paper.area();
    let (pw, ph) = paper.pitch();
    let (gw, gh) = ((cols - 1) as f64 * pw + aw, (rows - 1) as f64 * ph + ah);
    // 下に試し刷りの四角（実寸）を置く帯を空ける
    let k = ((aw - 10.0) / gw).min((ah - 36.0 - SQ - 10.0) / gh);
    let (ox, oy) = (MARGIN + 5.0, MARGIN + 5.0 + SQ + 10.0);
    draw_square(&mut s, (MARGIN + 5.0) * PT, (MARGIN + 5.0) * PT);
    lt.ui_label(
        &mut s,
        "square_help",
        ((MARGIN + 5.0 + SQ + 5.0) * PT, (MARGIN + 8.0) * PT),
        9.0,
        "<- Test square (actual size): measure 100 mm before printing the rest.",
        Some(((MARGIN + 5.0) * PT, (MARGIN + 5.0 + SQ + 3.5) * PT)),
    );
    let f = |(x, y): (f64, f64)| ((ox + (x - x0) * k) * PT, (oy + (y - y0) * k) * PT);
    // 型紙は灰色、枠と番号を濃く
    s.push_str("0.3 w 0.6 G\n");
    stroke(&mut s, paths, f);
    s.push_str("0 G 0.8 w\n");
    for &(c, r) in tiles {
        // そのページが受け持つ範囲（のりしろがあっても枠が重ならない）
        let (a, b) = f((x0 + c as f64 * pw, y0 + r as f64 * ph));
        let w = if c + 1 == cols { aw } else { pw } * k * PT;
        let h = if r + 1 == rows { ah } else { ph } * k * PT;
        let _ = writeln!(s, "{a:.2} {b:.2} {w:.2} {h:.2} re S");
        // 番号は枠の中央に、白い下地の上に
        let name = format!("{}-{}", c + 1, r + 1);
        let n = name.len() as f64;
        let size = (h * 0.4)
            .clamp(8.0, 14.0)
            .min(w / (n * 0.55 + 0.5))
            .max(5.0);
        let tw = n * size * 0.55;
        let (cx, cy) = (a + w / 2.0, b + h / 2.0);
        let _ = writeln!(
            s,
            "1 g {:.2} {:.2} {:.2} {:.2} re f 0 g",
            cx - tw / 2.0 - 1.0,
            cy - size / 2.0 - 1.0,
            tw + 2.0,
            size + 2.0
        );
        label(&mut s, cx - tw / 2.0, cy - 0.36 * size, size, &name);
    }
    lt.ui_label(
        &mut s,
        "page_map",
        (MARGIN * PT, (paper.h - 12.0) * PT),
        14.0,
        "Page map",
        None,
    );
    let n = tiles.len();
    lt.ui_label(
        &mut s,
        "map_help",
        (MARGIN * PT, (paper.h - 18.0) * PT),
        9.0,
        &format!(
            "{n} pages after this one. Print at 100% / Actual size, then tape them by column-row."
        ),
        None,
    );
    if paper.overlap > 0.0 {
        lt.ui_label(
            &mut s,
            "overlap_help",
            (MARGIN * PT, (paper.h - 23.0) * PT),
            9.0,
            &format!(
                "Overlap {:.0} mm: trim the left and bottom margins, lay the edge on the dashed glue line.",
                paper.overlap
            ),
            None,
        );
    }
    s
}

/// ページの内容を並べた PDF 1.4。`media` は MediaBox の幅と高さ（pt）。
pub(crate) fn write_pdf_sized(contents: &[String], media: &str) -> Vec<u8> {
    write_pdf_images(contents, media, &[])
}

/// `write_pdf_sized` に、文字の絵（画像マスク）を足したもの。絵は各ページから /Im0, /Im1 … で使える。
/// 中身の合わない絵も番号をずらさないように置く（空の 1×1）。
pub(crate) fn write_pdf_images(contents: &[String], media: &str, imgs: &[Img]) -> Vec<u8> {
    let n = contents.len();
    let k = imgs.len();
    // 1: Catalog, 2: Pages, 3: Font, 4..4+k: 絵, その後に Page と Contents を交互に
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {n} >>",
            (0..n)
                .map(|i| format!("{} 0 R", 4 + k + 2 * i))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    for m in imgs {
        let (c, r, hex) = if m.valid() {
            (m.cols, m.rows, m.hex.as_str())
        } else {
            (1, 1, "00")
        };
        let data = format!("{hex}>");
        objs.push(format!(
            "<< /Type /XObject /Subtype /Image /Width {c} /Height {r} /ImageMask true \
             /BitsPerComponent 1 /Decode [1 0] /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        ));
    }
    let xobj = if k == 0 {
        String::new()
    } else {
        format!(
            " /XObject << {} >>",
            (0..k)
                .map(|i| format!("/Im{i} {} 0 R", 4 + i))
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    for (i, c) in contents.iter().enumerate() {
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {media}] \
             /Resources << /Font << /F1 3 0 R >>{xobj} >> /Contents {} 0 R >>",
            5 + k + 2 * i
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
