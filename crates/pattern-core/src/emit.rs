//! 型紙（`Piece`）を SolidCraft のコマンド列に変換する。
//!
//! 1 パーツが 1 スケッチになる。スケッチ内の順は次のとおり（後から引く線が前の線の ID を参照するため）。
//!
//! 1. 出来上がり線（`Role::Stitch`）: 閉じた輪郭。直線の ID は `st1…`、スプラインは `s1…`。
//! 2. ダーツ `dt…`、地の目線 `gr…`、合印 `nt…`。
//! 3. 縫い代の元線（`Role::AllowanceBase`、補助線）: 直線の ID は `ab1…`。出来上がり線と同じ位置に重なる点が
//!    出来上がり線の点とつながらないよう、直線は `connect: false` で引く。
//! 4. `sketch.offset`（元線 `ab1` からつながる輪郭全体を `seam_allowance` だけ外へ）。
//! 5. ラベル。
//!
//! 直線は ID を指定して引く。スプラインは ID を指定できないので、スケッチごとに `s1`、`s2`… と数える
//! （オフセットとラベルより前に引くので、番号はこのコマンド列だけで決まる）。

use crate::model::{Curve, Label, ParamDef, Path, Piece, Pt, Role};
use serde_json::{Value, json};

/// SolidCraft のコマンド 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub command: String,
    pub params: Value,
}

fn cmd(command: &str, params: Value) -> Command {
    Command {
        command: command.to_string(),
        params,
    }
}

/// パラメータと各パーツのスケッチを作るコマンド列。`label_font` が `None` か空文字ならラベルは英字で
/// 標準フォント、そうでなければ日本語でそのフォント。
pub fn emit(params: &[ParamDef], pieces: &[Piece], label_font: Option<&str>) -> Vec<Command> {
    let font = label_font.filter(|f| !f.trim().is_empty());
    let mut out: Vec<Command> = params
        .iter()
        .map(|p| {
            cmd(
                "parameters.add",
                json!({"name": p.name, "expression": p.expression_text(), "comment": p.comment}),
            )
        })
        .collect();
    for piece in pieces {
        emit_piece(&mut out, piece, font);
    }
    out
}

/// `{"commands": [...]}`（`solidcraft run` のスクリプト）。
pub fn script_json(cmds: &[Command]) -> String {
    let list: Vec<Value> = cmds
        .iter()
        .map(|c| json!({"command": c.command, "params": c.params}))
        .collect();
    json!({"commands": list}).to_string()
}

fn point(p: &Pt) -> Value {
    json!([p.x.text, p.y.text])
}

/// スケッチ内の ID を数える。
struct Ids {
    splines: usize,
    lines: std::collections::HashMap<&'static str, usize>,
}

impl Ids {
    fn line_ids(&mut self, prefix: &'static str, n: usize) -> Vec<String> {
        let k = self.lines.entry(prefix).or_default();
        let ids = (*k + 1..=*k + n).map(|i| format!("{prefix}{i}")).collect();
        *k += n;
        ids
    }

    fn spline_id(&mut self) -> String {
        self.splines += 1;
        format!("s{}", self.splines)
    }
}

fn emit_piece(out: &mut Vec<Command>, piece: &Piece, font: Option<&str>) {
    let mut ids = Ids {
        splines: 0,
        lines: Default::default(),
    };
    out.push(cmd(
        "sketch.create",
        json!({"plane": "XY", "name": piece.name}),
    ));

    let of = |role: Role| piece.paths.iter().filter(move |p| p.role == role);
    emit_contour(
        out,
        &mut ids,
        &of(Role::Stitch).collect::<Vec<_>>(),
        "st",
        false,
    );
    for (role, prefix) in [(Role::Dart, "dt"), (Role::Grain, "gr"), (Role::Notch, "nt")] {
        for path in of(role) {
            emit_open(out, &mut ids, path, prefix);
        }
    }
    let base = of(Role::AllowanceBase).collect::<Vec<_>>();
    if let Some(first) = emit_contour(out, &mut ids, &base, "ab", true) {
        out.push(cmd(
            "sketch.offset",
            json!({
                "curves": [first],
                "distance": "seam_allowance",
                "side": [piece.outside.0, piece.outside.1],
                "param": format!("sa_{}", piece.name.to_lowercase()),
            }),
        ));
    }
    for label in &piece.labels {
        out.push(text(label, font));
    }
    out.push(cmd("sketch.finish", json!({})));
}

fn text(label: &Label, font: Option<&str>) -> Command {
    let mut p = json!({
        "text": if font.is_some() { &label.text_ja } else { &label.text_en },
        "at": point(&label.at),
        "height": label.height,
        "align": "center",
        "vertical_align": "middle",
    });
    if let Some(f) = font {
        p["font"] = json!(f);
    }
    cmd("sketch.text", p)
}

/// 線の点。
fn pts(path: &Path) -> &[Pt] {
    match &path.curve {
        Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts,
    }
}

/// つながった輪郭を引く。各線の始点は前の線の終点 ID、最後の線の終点は最初の線の始点 ID にする。
/// 1 本だけの閉じた折れ線は `closed: true` で引く。最初の線の ID を返す。
fn emit_contour(
    out: &mut Vec<Command>,
    ids: &mut Ids,
    paths: &[&Path],
    prefix: &'static str,
    construction: bool,
) -> Option<String> {
    let mut first: Option<String> = None;
    let mut prev_end: Option<String> = None;
    let n = paths.len();
    for (i, path) in paths.iter().enumerate() {
        let mut points: Vec<Value> = pts(path).iter().map(point).collect();
        if let (Some(end), Some(p0)) = (&prev_end, points.first_mut()) {
            *p0 = json!(end);
        }
        if let (true, Some(f), Some(last)) = (i + 1 == n && n > 1, &first, points.last_mut()) {
            *last = json!(format!("{f}.start"));
        }
        let (command, curve_ids, mut params) = match &path.curve {
            Curve::Polyline { pts, closed } => {
                let segs = if *closed {
                    pts.len()
                } else {
                    pts.len().saturating_sub(1)
                };
                let line_ids = ids.line_ids(prefix, segs);
                let mut p = json!({"points": points, "ids": line_ids});
                if *closed {
                    p["closed"] = json!(true);
                }
                if construction {
                    p["connect"] = json!(false);
                }
                ("sketch.line", line_ids, p)
            }
            Curve::Spline { .. } => {
                let id = ids.spline_id();
                (
                    "sketch.spline.fit_point",
                    vec![id],
                    json!({"points": points}),
                )
            }
        };
        if construction {
            params["construction"] = json!(true);
        }
        out.push(cmd(command, params));
        if first.is_none() {
            first = curve_ids.first().cloned();
        }
        prev_end = curve_ids.last().map(|id| format!("{id}.end"));
    }
    first
}

/// 1 本の開いた線（ダーツ、地の目線、合印）。
fn emit_open(out: &mut Vec<Command>, ids: &mut Ids, path: &Path, prefix: &'static str) {
    let points: Vec<Value> = pts(path).iter().map(point).collect();
    match &path.curve {
        Curve::Polyline { pts, closed } => {
            let segs = if *closed {
                pts.len()
            } else {
                pts.len().saturating_sub(1)
            };
            let mut p = json!({"points": points, "ids": ids.line_ids(prefix, segs)});
            if *closed {
                p["closed"] = json!(true);
            }
            out.push(cmd("sketch.line", p));
        }
        Curve::Spline { .. } => {
            ids.spline_id();
            out.push(cmd("sketch.spline.fit_point", json!({"points": points})));
        }
    }
}

#[cfg(test)]
#[path = "emit_tests.rs"]
mod tests;
