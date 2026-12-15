//! 線の役割ごとに層を分けた DXF（`export-dxf` の `style: "roles"`）。
//!
//! 形は本体の `sketch.export_dxf` の LINE と ARC から取り、役割は `sketch.inspect` の線から取る。
//! 曲線（スプラインや字形の円錐曲線）は DXF では何本もの LINE になるので、線の端点（`inspect` の
//! `start_at` / `end_at`、スプラインは最初と最後の通過点）以外ではつなぎ、つないだ線の両端を線の端点と
//! 突き合わせて役割を決める。当てはまらない図形は層 `UNKNOWN` に置き、捨てない。

use crate::pdf::raw_entities;
use serde_json::Value;
use std::collections::HashMap;

/// DXF の層。層名は英数字だけ（他の CAD で化けないように）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Cut,
    Stitch,
    Dart,
    Grain,
    Notch,
    Label,
    Annotation,
    Unknown,
}

impl Layer {
    pub const ALL: [Layer; 8] = [
        Layer::Cut,
        Layer::Stitch,
        Layer::Dart,
        Layer::Grain,
        Layer::Notch,
        Layer::Label,
        Layer::Annotation,
        Layer::Unknown,
    ];

    /// 層名の表。相手の CAD が決まったら、ここだけを替える。
    pub fn name(self) -> &'static str {
        match self {
            Layer::Cut => "CUT",
            Layer::Stitch => "STITCH",
            Layer::Dart => "DART",
            Layer::Grain => "GRAIN",
            Layer::Notch => "NOTCH",
            Layer::Label => "LABEL",
            Layer::Annotation => "ANNOTATION",
            Layer::Unknown => "UNKNOWN",
        }
    }
}

type P = (f64, f64);

/// スケッチの線 1 本の役割と両端。
#[derive(Debug, Clone, PartialEq)]
pub struct CurveEnds {
    pub layer: Layer,
    pub a: P,
    pub b: P,
    /// `inspect` の線の ID（`st1`、`s2` など）。
    pub id: String,
    /// スプラインの通過点の数（スプラインでなければ 0）。
    pub fit_points: usize,
}

fn pt(v: &Value) -> Option<P> {
    Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
}

/// `sketch.inspect` の返り値から、補助線でない線の役割と両端を読む。
///
/// 役割: 文字のリンク（`kind: "text"`）を持つ線はラベル。それ以外は、点の ID を共有してつながる線の
/// まとまりごとに、`emit` が付けた ID の頭（`st`・`dt`・`gr`・`nt`）で決める。どれも含まない
/// まとまりは縫い代のオフセットで出来た線なので裁ち線。
pub fn curve_ends(inspect: &Value) -> Vec<CurveEnds> {
    let curves: Vec<&Value> = inspect["curves"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let text_links: Vec<&str> = inspect["links"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|l| l["kind"] == "text")
                .filter_map(|l| l["id"].as_str())
                .collect()
        })
        .unwrap_or_default();
    let kept: Vec<&Value> = curves
        .into_iter()
        .filter(|c| c["construction"] != true)
        .collect();
    // 点の ID でつながるまとまり（union-find）
    let mut parent: Vec<usize> = (0..kept.len()).collect();
    fn find(p: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let point_ids = |c: &Value| -> Vec<String> {
        let mut v: Vec<String> = ["start", "end"]
            .iter()
            .filter_map(|k| c[*k].as_str().map(str::to_string))
            .collect();
        if let Some(ps) = c["points"].as_array() {
            v.extend(ps.iter().filter_map(|p| p.as_str().map(str::to_string)));
        }
        v
    };
    let mut owner: HashMap<String, usize> = HashMap::new();
    for (i, c) in kept.iter().enumerate() {
        for id in point_ids(c) {
            match owner.get(&id) {
                Some(&j) => {
                    let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                    parent[a] = b;
                }
                None => {
                    owner.insert(id, i);
                }
            }
        }
    }
    let prefix_layer = |id: &str| match id.get(..2) {
        Some("st") => Some(Layer::Stitch),
        Some("dt") => Some(Layer::Dart),
        Some("gr") => Some(Layer::Grain),
        Some("nt") => Some(Layer::Notch),
        _ => None,
    };
    let mut group_layer: HashMap<usize, Layer> = HashMap::new();
    for (i, c) in kept.iter().enumerate() {
        let linked = c["link"].as_str().is_some();
        if let (false, Some(l)) = (linked, c["id"].as_str().and_then(prefix_layer)) {
            let g = find(&mut parent, i);
            group_layer
                .entry(g)
                .and_modify(|old| {
                    if *old != l {
                        *old = Layer::Unknown
                    }
                })
                .or_insert(l);
        }
    }
    let mut out = Vec::new();
    for (i, c) in kept.iter().enumerate() {
        let layer = match c["link"].as_str() {
            Some(link) if text_links.contains(&link) => Layer::Label,
            Some(_) => Layer::Unknown,
            None => *group_layer
                .get(&find(&mut parent, i))
                .unwrap_or(&Layer::Cut),
        };
        let ends = match c["points_at"].as_array() {
            Some(ps) if !ps.is_empty() => ps.first().and_then(pt).zip(ps.last().and_then(pt)),
            _ => pt(&c["start_at"]).zip(pt(&c["end_at"])),
        };
        let fit_points = if c["type"] == "spline" {
            c["points"].as_array().map_or(0, Vec::len)
        } else {
            0
        };
        if let Some((a, b)) = ends {
            out.push(CurveEnds {
                layer,
                a,
                b,
                id: c["id"].as_str().unwrap_or_default().to_string(),
                fit_points,
            });
        }
    }
    out
}

/// DXF の LINE か ARC（ARC は中心・半径・反時計回りの開始角と終了角、度）。
#[derive(Debug, Clone, PartialEq)]
pub enum Ent {
    Line(P, P),
    Arc { c: P, r: f64, a0: f64, a1: f64 },
}

impl Ent {
    fn ends(&self) -> (P, P) {
        match *self {
            Ent::Line(a, b) => (a, b),
            Ent::Arc { c, r, a0, a1 } => {
                let at = |d: f64| {
                    (
                        c.0 + r * d.to_radians().cos(),
                        c.1 + r * d.to_radians().sin(),
                    )
                };
                (at(a0), at(a1))
            }
        }
    }

    /// 長さ（mm）。ARC は反時計回りに a0 から a1 まで。
    pub fn length(&self) -> f64 {
        match *self {
            Ent::Line(a, b) => (b.0 - a.0).hypot(b.1 - a.1),
            Ent::Arc { r, a0, a1, .. } => {
                let mut sweep = (a1 - a0).rem_euclid(360.0);
                if sweep == 0.0 {
                    sweep = 360.0;
                }
                r * sweep.to_radians()
            }
        }
    }
}

/// 既定の `sketch.export_dxf` の LINE と ARC を読む（TEXT は読み飛ばす）。
pub fn read_entities(text: &str) -> Result<Vec<Ent>, String> {
    let mut out = Vec::new();
    for (kind, codes) in raw_entities(text) {
        let g = |k: i32| codes.iter().find(|(c, _)| *c == k).map(|(_, v)| *v);
        let need = |k: i32| g(k).ok_or_else(|| format!("{kind} has no group code {k}"));
        match kind.as_str() {
            "LINE" => out.push(Ent::Line((need(10)?, need(20)?), (need(11)?, need(21)?))),
            "ARC" => out.push(Ent::Arc {
                c: (need(10)?, need(20)?),
                r: need(40)?,
                a0: need(50)?,
                a1: need(51)?,
            }),
            "TEXT" => {}
            other => return Err(format!("unsupported DXF entity {other}")),
        }
    }
    Ok(out)
}

type Key = (i64, i64);

fn key(p: P) -> Key {
    ((p.0 * 1000.0).round() as i64, (p.1 * 1000.0).round() as i64)
}

/// 図形をつないだ列と、その両端に当てはまる線（`curves` の添字）。線の端点以外でちょうど 2 本が
/// 集まる点でだけ図形をつなぎ、つないだ列の両端（閉じていればその点）を線の端点と突き合わせる。
fn chains(ents: &[Ent], curves: &[CurveEnds]) -> Vec<(Vec<usize>, Vec<usize>)> {
    let stops: std::collections::HashSet<Key> =
        curves.iter().flat_map(|c| [key(c.a), key(c.b)]).collect();
    let ends: Vec<(Key, Key)> = ents
        .iter()
        .map(|e| {
            let (a, b) = e.ends();
            (key(a), key(b))
        })
        .collect();
    let mut at: HashMap<Key, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in ends.iter().enumerate() {
        at.entry(*a).or_default().push(i);
        at.entry(*b).or_default().push(i);
    }
    let mut used = vec![false; ents.len()];
    let mut out = Vec::new();
    for start in 0..ents.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut chain = vec![start];
        let (mut head, mut tail) = ends[start];
        // 両方向へ伸ばす
        for forward in [true, false] {
            loop {
                let end = if forward { tail } else { head };
                if stops.contains(&end) {
                    break;
                }
                let Some(list) = at.get(&end).filter(|l| l.len() == 2) else {
                    break;
                };
                let Some(&next) = list.iter().find(|&&j| !used[j]) else {
                    break;
                };
                used[next] = true;
                chain.push(next);
                let (a, b) = ends[next];
                let other = if a == end { b } else { a };
                if forward {
                    tail = other;
                } else {
                    head = other;
                }
            }
        }
        let found: Vec<usize> = curves
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let (a, b) = (key(c.a), key(c.b));
                (a == head && b == tail) || (a == tail && b == head)
            })
            .map(|(i, _)| i)
            .collect();
        out.push((chain, found));
    }
    out
}

/// 各図形の層。図形の列の両端に当てはまる線の層が 1 つに決まらなければ `Unknown`。
pub fn assign_layers(ents: &[Ent], curves: &[CurveEnds]) -> Vec<Layer> {
    let mut layer = vec![Layer::Unknown; ents.len()];
    for (chain, found) in chains(ents, curves) {
        let set: std::collections::BTreeSet<Layer> =
            found.iter().map(|&i| curves[i].layer).collect();
        let l = if set.len() == 1 {
            *set.iter().next().unwrap_or(&Layer::Unknown)
        } else {
            Layer::Unknown
        };
        for i in chain {
            layer[i] = l;
        }
    }
    layer
}

/// 線ごとの長さ（mm）: 両端がその線だけに当てはまる図形の列の長さの和。当てはまる列が無ければ `None`。
pub fn curve_lengths(ents: &[Ent], curves: &[CurveEnds]) -> Vec<Option<f64>> {
    let mut out: Vec<Option<f64>> = vec![None; curves.len()];
    for (chain, found) in chains(ents, curves) {
        if let [i] = found[..] {
            let len: f64 = chain.iter().map(|&e| ents[e].length()).sum();
            *out[i].get_or_insert(0.0) += len;
        }
    }
    out
}

/// 出来上がり線のうち、通過点が `fit_points` 個のスプラインの長さ（mm）を、`inspect` の線の順にすべて返す。
/// `inspect` は `sketch.inspect`、`dxf` は同じスケッチの既定の `sketch.export_dxf`。図形が見つからない線はエラー。
pub fn stitch_spline_lengths(
    inspect: &Value,
    dxf: &str,
    fit_points: usize,
) -> Result<Vec<f64>, String> {
    let curves = curve_ends(inspect);
    let ents = read_entities(dxf)?;
    let lengths = curve_lengths(&ents, &curves);
    curves
        .iter()
        .zip(lengths)
        .filter(|(c, _)| c.layer == Layer::Stitch && c.fit_points == fit_points)
        .map(|(c, len)| len.ok_or_else(|| format!("no DXF entities found for curve {}", c.id)))
        .collect()
}

/// 出来上がり線のうち、通過点が `fit_points` 個のスプラインの長さ（mm）。身頃の袖ぐり（4 点）、衿ぐり（3 点）、
/// 袖山（7 点）を測る。当てはまる線がちょうど 1 本でなければエラー。
pub fn stitch_spline_length(inspect: &Value, dxf: &str, fit_points: usize) -> Result<f64, String> {
    match stitch_spline_lengths(inspect, dxf, fit_points)?[..] {
        [len] => Ok(len),
        ref other => Err(format!(
            "expected one stitch spline with {fit_points} fit points, found {}",
            other.len()
        )),
    }
}

/// TEXT 図形（中央揃え）。
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub at: P,
    pub height: f64,
    pub text: String,
}

fn num(v: f64) -> String {
    let v = if v.abs() < 5e-10 { 0.0 } else { v };
    format!("{v:.9}")
}

/// 層つきの R12 ASCII DXF（mm）。TABLES に使う層をすべて宣言する。文字は英数字と空白・記号だけ。
pub fn write_dxf(ents: &[(Ent, Layer)], texts: &[Text]) -> Result<String, String> {
    if let Some(t) = texts
        .iter()
        .find(|t| t.text.is_empty() || !t.text.chars().all(|c| c.is_ascii_graphic() || c == ' '))
    {
        return Err(format!("TEXT must be non-empty ASCII: {:?}", t.text));
    }
    let mut o = String::new();
    let mut put = |code: i32, v: &str| {
        o.push_str(&format!("{code}\n{v}\n"));
    };
    put(0, "SECTION");
    put(2, "HEADER");
    put(9, "$INSUNITS");
    put(70, "4");
    put(0, "ENDSEC");
    put(0, "SECTION");
    put(2, "TABLES");
    put(0, "TABLE");
    put(2, "LTYPE");
    put(70, "1");
    put(0, "LTYPE");
    put(2, "CONTINUOUS");
    put(70, "0");
    put(3, "Solid line");
    put(72, "65");
    put(73, "0");
    put(40, "0.0");
    put(0, "ENDTAB");
    put(0, "TABLE");
    put(2, "LAYER");
    put(70, &Layer::ALL.len().to_string());
    for (i, l) in Layer::ALL.iter().enumerate() {
        put(0, "LAYER");
        put(2, l.name());
        put(70, "0");
        put(62, &(i + 1).to_string());
        put(6, "CONTINUOUS");
    }
    put(0, "ENDTAB");
    put(0, "ENDSEC");
    put(0, "SECTION");
    put(2, "ENTITIES");
    for (e, l) in ents {
        match *e {
            Ent::Line(a, b) => {
                put(0, "LINE");
                put(8, l.name());
                put(10, &num(a.0));
                put(20, &num(a.1));
                put(11, &num(b.0));
                put(21, &num(b.1));
            }
            Ent::Arc { c, r, a0, a1 } => {
                put(0, "ARC");
                put(8, l.name());
                put(10, &num(c.0));
                put(20, &num(c.1));
                put(40, &num(r));
                put(50, &num(a0));
                put(51, &num(a1));
            }
        }
    }
    for t in texts {
        put(0, "TEXT");
        put(8, Layer::Annotation.name());
        put(10, &num(t.at.0));
        put(20, &num(t.at.1));
        put(40, &num(t.height));
        put(1, &t.text);
        put(72, "1");
        put(11, &num(t.at.0));
        put(21, &num(t.at.1));
    }
    put(0, "ENDSEC");
    put(0, "EOF");
    Ok(o)
}

#[cfg(test)]
#[path = "dxf_tests.rs"]
mod tests;
