//! ベスト（仮の決め W-01〜）: 前あきの袖なしの前身頃（V ネック・腰丈）を、ベストの前身頃に作り替える。
//!
//! - V あき（W-04・W-14）: 首の横から V あき止まり（前端の上、ウエストの線から `v_height` 上）までの直線。衿ぐりの線は
//!   「首の横 → 前中心」、前端線は「前端の裾 → V あき止まり → 衿ぐりの前中心」の 3 点のまま（最後の区間が V の線の続き）
//!   なので、見返し・裏地は輪郭の名前（`outline`）でこれまでどおり引ける
//! - 前の裾（W-05）: 前中心を `point` だけ下げてとがらせ、前端の裾はそこから `POINT_CUT` の割合だけ上げる
//! - ボタン（W-06・W-15）: 1 個目は V あき止まりの高さ、最後は前端の裾の `BUTTON_ABOVE_EDGE` 上、その間を等分
//! - 後ろのベルト（W-17）: 尾錠つきの 2 本のベルト（`back_belt`）と、後ろ身頃の付け位置の印（`belt_mark`）

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::outline;

/// 前中心のとがりの既定（裾の前中心をまっすぐな裾より下げる量、mm。仮の決め W-05）と範囲。0 でとがらせない。
pub const POINT: f64 = 40.0;
pub const POINT_RANGE: (f64, f64) = (10.0, 80.0);
/// 前端の裾を、とがった前中心から上げる量（とがりに対する割合、W-05）。
pub const POINT_CUT: f64 = 0.75;
/// V あき止まりの高さの既定（ウエストの線から上へ、mm。仮の決め W-14）と下限。上限は胸の線の高さ。
pub const V_HEIGHT: f64 = 100.0;
pub const V_HEIGHT_MIN: f64 = 40.0;
/// 1 個目のボタンは V あき止まりからこれだけ下（mm、W-15。0 = V あき止まりの高さ）。
pub const BUTTON_BELOW_V: f64 = 0.0;
/// 最後のボタンは前端の裾からこれだけ上（mm、W-06）。
pub const BUTTON_ABOVE_EDGE: f64 = 20.0;
/// ボタンの間隔の下限（mm、W-06）。
pub const BUTTON_PITCH_MIN: f64 = 35.0;

/// 後ろのベルト（尾錠つき、仮の決め W-17）: 出来上がりの幅、付け位置から後ろ中心を越えて延びる長さ（剣先の側）、
/// 尾錠をくるんで折り返す長さ（尾錠の側）、後ろ中心の手前で止める長さ（尾錠の側）、付け位置の端を四角く縫い止める長さ（mm）。
pub const BELT_WIDTH: f64 = 20.0;
pub const BELT_PAST_CENTER: f64 = 60.0;
pub const BELT_BUCKLE_FOLD: f64 = 30.0;
pub const BELT_BUCKLE_SHORT: f64 = 30.0;
pub const BELT_BOX: f64 = 20.0;
/// 後ろのベルトの付け位置から後ろ中心までの長さの下限（mm、W-17）。
pub const BELT_REACH_MIN: f64 = 60.0;

/// 裏地の布で裁つ表のパーツ（後ろ身頃・後ろのベルト、W-16）のラベルに入れる英字。用尺はこの字で裏地に数える。
pub const LINING_CLOTH_TAG: &str = "LINING CLOTH";

/// ベストの前身頃の決まり。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VestSpec {
    /// 前中心のとがり（0 でまっすぐ）。
    pub point: f64,
    /// V あき止まりの高さ（ウエストの線 = 前身頃の座標の y = 0 から上へ）。
    pub v_height: f64,
    /// 胸の線の高さ（前身頃の座標）。V あき止まりの上限。
    pub chest_y: f64,
}

/// 作り替えた前身頃の前端まわりの点（前身頃の座標）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VestFront {
    /// V あき止まり（前端の上）。
    pub v_stop: P,
    /// 前端の裾。
    pub edge_bottom: P,
    /// 裾の前中心（とがりの先）。
    pub point: P,
}

fn err(field: &str, r: impl Into<String>) -> (String, String) {
    (field.to_string(), r.into())
}

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v
                .iter()
                .map(|&p| Pt {
                    x: Expr::mm(p.0),
                    y: Expr::mm(p.1),
                })
                .collect(),
            closed: false,
        },
    }
}

/// とがりの量を確かめる。
pub fn validate_point(point: f64) -> Result<(), (String, String)> {
    if !point.is_finite() || (point != 0.0 && !(POINT_RANGE.0..=POINT_RANGE.1).contains(&point)) {
        return Err(err(
            "vest_point",
            format!(
                "前の裾のとがりは 0（まっすぐ）か {:.0}〜{:.0} cm にしてください",
                POINT_RANGE.0 / 10.0,
                POINT_RANGE.1 / 10.0
            ),
        ));
    }
    Ok(())
}

/// 前あき・腰丈の前身頃 `front`（衿ぐりは丸首でも V ネックでもよい）を、ベストの前身頃に作り替える
/// （出来上がり線と縫い代の元線、裾の前中心の合印）。ボタンの印は変えない（`button_heights` と `lapel::set_buttons` で置き換える）。
pub fn vest_front(front: &mut Piece, spec: &VestSpec) -> Result<VestFront, (String, String)> {
    let point = spec.point;
    validate_point(point)?;
    const NEED: &str = "ベストには前あきの持ち出しが要ります（持ち出しを入れてください）";
    let (edge, neck, hem) = {
        let Some(o) = outline::body_outline(front, Role::Stitch) else {
            return Err(err("front_extension", "前身頃の線が足りません"));
        };
        (
            geom::control_points(o.center),
            geom::control_points(o.neck),
            geom::control_points(o.hem),
        )
    };
    if edge.len() != 3 || neck.len() != 3 || hem.len() < 3 || edge[0].0 >= edge[2].0 {
        return Err(err("front_extension", NEED));
    }
    let (cf, snp) = (edge[2], neck[2]);
    if snp.0 <= cf.0 + 1.0 || snp.1 <= cf.1 {
        return Err(err("front_extension", "衿ぐりの線が思った形ではありません"));
    }
    // V あき止まり（前端の上）: ウエストの線から `v_height` 上。胸の線まで
    let top = spec.chest_y;
    let vh = spec.v_height;
    if !vh.is_finite() || !top.is_finite() || vh < V_HEIGHT_MIN || vh > top + 1e-9 {
        return Err(err(
            "vest_v",
            if top.is_finite() && top >= V_HEIGHT_MIN {
                format!(
                    "V あき止まりの高さは {:.0}〜{:.1} cm にしてください（ウエストから上へ。胸の線まで）",
                    V_HEIGHT_MIN / 10.0,
                    (top / 10.0 * 10.0).floor() / 10.0
                )
            } else {
                "背丈が短くて、ベストの V あきを作れません（背丈と胸囲を確かめてください）"
                    .to_string()
            },
        ));
    }
    let vy = vh;
    // V の線（首の横 → V あき止まり）が前中心を通る点（衿ぐりの前中心）
    let cfy = vy + (cf.0 - edge[0].0) * (snp.1 - vy) / (snp.0 - edge[0].0);
    if snp.1 <= cfy + 1.0 {
        return Err(err("front_extension", "衿ぐりの線が思った形ではありません"));
    }
    let rise = POINT_CUT * point;
    let cb = hem[hem.len() - 2];
    let out = VestFront {
        v_stop: (edge[0].0, vy),
        edge_bottom: (edge[0].0, edge[0].1 - point + rise),
        point: (cb.0, cb.1 - point),
    };
    if out.v_stop.1 - BUTTON_BELOW_V < out.edge_bottom.1 + BUTTON_ABOVE_EDGE + BUTTON_PITCH_MIN {
        return Err(err(
            "below_waist",
            "前端が短すぎて、ベストの前あきを作れません（丈を長くするか、V あき止まりを高くしてください）",
        ));
    }
    let mut work = front.clone();
    for role in [Role::Stitch, Role::AllowanceBase] {
        let idx: Vec<usize> = work
            .paths
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == role)
            .map(|(k, _)| k)
            .take(6)
            .collect();
        let [ke, kn, _, _, _, kh] = idx[..] else {
            return Err(err("front_extension", "前身頃の線が足りません"));
        };
        let mut e = geom::control_points(&work.paths[ke]);
        let mut h = geom::control_points(&work.paths[kh]);
        let n = h.len();
        if e.len() != 3 || n < 3 {
            return Err(err("front_extension", NEED));
        }
        let nk = geom::control_points(&work.paths[kn]);
        if nk.len() != 3 {
            return Err(err("front_extension", NEED));
        }
        e[0].1 += rise - point;
        e[1].1 = vy;
        e[2].1 = cfy;
        // 衿ぐり: 衿ぐりの前中心 → 首の横の直線（通過点を直線の上に置くと 3 点のスプラインは直線になる）
        let (a, b) = ((nk[0].0, cfy), nk[2]);
        let pass = (a.0 + (b.0 - a.0) * 0.7, a.1 + (b.1 - a.1) * 0.7);
        work.paths[kn] = Path {
            role,
            curve: Curve::Spline {
                pts: [a, pass, b]
                    .iter()
                    .map(|&p| Pt {
                        x: Expr::mm(p.0),
                        y: Expr::mm(p.1),
                    })
                    .collect(),
            },
        };
        h[n - 2].1 -= point;
        h[n - 1].1 += rise - point;
        work.paths[ke] = poly(role, &e);
        work.paths[kh] = poly(role, &h);
    }
    // 裾の前中心の合印（前中心から 5 mm 上へ）をとがりの先へ、衿ぐりの前中心の合印（5 mm 下へ）を V の線の上へ
    for p in work.paths.iter_mut().filter(|p| p.role == Role::Notch) {
        let c = geom::control_points(p);
        if c.len() == 2
            && (c[0].0 - cf.0).abs() < 1e-6
            && (c[0].1 - cf.1).abs() < 1e-6
            && (c[1].0 - cf.0).abs() < 1e-6
        {
            *p = poly(
                Role::Notch,
                &[(c[0].0, cfy), (c[1].0, c[1].1 - c[0].1 + cfy)],
            );
            continue;
        }
        if c.len() == 2
            && (c[0].0 - cb.0).abs() < 1e-6
            && (c[0].1 - cb.1).abs() < 1e-6
            && (c[1].0 - cb.0).abs() < 1e-6
        {
            *p = poly(
                Role::Notch,
                &[(c[0].0, c[0].1 - point), (c[1].0, c[1].1 - point)],
            );
        }
    }
    if geom::self_intersects(&geom::contour(&work, Role::Stitch, geom::PER)) {
        return Err(err(
            "vest_point",
            "前端の線が身頃の線と交わります（丈・とがり・V あき止まりの高さを確かめてください）",
        ));
    }
    *front = work;
    Ok(out)
}

/// ボタンの高さ（上から、前身頃の座標）。`n` 個を、V あき止まりの高さから前端の裾の上までに等分する。
/// 間隔が `BUTTON_PITCH_MIN` より狭くなる数は None。
pub fn button_heights(v: &VestFront, n: usize) -> Option<Vec<f64>> {
    let (top, low) = (
        v.v_stop.1 - BUTTON_BELOW_V,
        v.edge_bottom.1 + BUTTON_ABOVE_EDGE,
    );
    if n < 2 || (top - low) / ((n - 1) as f64) < BUTTON_PITCH_MIN {
        return None;
    }
    Some(
        (0..n)
            .map(|k| top - (top - low) * k as f64 / (n - 1) as f64)
            .collect(),
    )
}

/// 後ろのベルト（尾錠つき、W-17）の 2 本。`reach` は付け位置（ベルトの端を縫い止める所の、後ろ中心に近い端）から
/// 後ろ中心までの長さ。どちらも幅の 2 倍の帯で、まん中の合印の線で二つ折りにする。左の端が付け側。
/// - 剣先の側（`VestBeltTongue`）: 出来上がりの長さは 縫い止め + `reach` + `BELT_PAST_CENTER`
/// - 尾錠の側（`VestBeltBuckle`）: 出来上がりの長さは 縫い止め + `reach` − `BELT_BUCKLE_SHORT` + `BELT_BUCKLE_FOLD`
///
/// `x0`・`top` は置く所（左の端と、縫い代の元線の上の端）、`gap` は 2 本の間（縫い代 2 つ分より広く）。
///
/// `lining` は裏地の布で裁つとき（後ろ身頃を裏地の布で裁つとき、W-16）。ラベルに書く。
pub fn back_belt(
    reach: f64,
    x0: f64,
    top: f64,
    gap: f64,
    lining: bool,
) -> Result<Vec<Piece>, (String, String)> {
    if !reach.is_finite() || reach < BELT_REACH_MIN {
        return Err(err(
            "vest_belt",
            "後ろ身頃のウエストが狭くて、後ろのベルトを付けられません",
        ));
    }
    let lens = belt_lengths(reach);
    let h = 2.0 * BELT_WIDTH;
    let m = |x: f64, y: f64| Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    };
    let mut out = Vec::new();
    let mut x = x0;
    let (cloth_en, cloth_ja) = if lining {
        (format!(" ({LINING_CLOTH_TAG})"), "裏地の布で ")
    } else {
        (String::new(), "")
    };
    for (len, name, en, ja) in [
        (lens.0, "VestBeltTongue", "VEST BELT TONGUE", "剣先の側"),
        (lens.1, "VestBeltBuckle", "VEST BELT BUCKLE", "尾錠の側"),
    ] {
        let y0 = top - h;
        let rect = || vec![m(x, y0), m(x + len, y0), m(x + len, y0 + h), m(x, y0 + h)];
        let line = |role: Role, a: (f64, f64), b: (f64, f64)| Path {
            role,
            curve: Curve::Polyline {
                pts: vec![m(a.0, a.1), m(b.0, b.1)],
                closed: false,
            },
        };
        let ym = y0 + BELT_WIDTH;
        let mut paths = vec![
            Path {
                role: Role::Stitch,
                curve: Curve::Polyline {
                    pts: rect(),
                    closed: true,
                },
            },
            Path {
                role: Role::AllowanceBase,
                curve: Curve::Polyline {
                    pts: rect(),
                    closed: true,
                },
            },
            // 地の目は長さの方向
            line(
                Role::Grain,
                (x + len * 0.15, y0 + BELT_WIDTH * 1.5),
                (x + len * 0.85, y0 + BELT_WIDTH * 1.5),
            ),
            // 折り山（わ）の両端に合印
            line(Role::Notch, (x, ym), (x + 5.0, ym)),
            line(Role::Notch, (x + len, ym), (x + len - 5.0, ym)),
            // 付け側の端を縫い止める長さ
            line(Role::Notch, (x + BELT_BOX, y0), (x + BELT_BOX, y0 + 5.0)),
        ];
        if name == "VestBeltBuckle" {
            // 尾錠をくるんで折り返す所
            let xf = x + len - BELT_BUCKLE_FOLD;
            paths.push(line(Role::Notch, (xf, y0), (xf, y0 + 5.0)));
        }
        out.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: m(x + len * 0.5, y0 + BELT_WIDTH * 0.5),
                text_en: format!("{en}{cloth_en}"),
                text_ja: format!(
                    "後ろのベルト {ja}（{cloth_ja}1 枚、合印の線で二つ折り、左が付け側）"
                ),
                height: 3.0,
            }],
            outside: (x - 100.0, y0 - 100.0),
        });
        x += len + gap;
    }
    Ok(out)
}

/// 後ろのベルトの出来上がりの長さ（剣先の側, 尾錠の側）。
pub fn belt_lengths(reach: f64) -> (f64, f64) {
    (
        BELT_BOX + reach + BELT_PAST_CENTER,
        BELT_BOX + reach - BELT_BUCKLE_SHORT + BELT_BUCKLE_FOLD,
    )
}

/// 後ろ身頃の、後ろのベルトの付け位置の印（W-17）: ベルトの端を縫い止める四角（幅 `BELT_BOX` × 高さ `BELT_WIDTH`、
/// ウエストの高さ `y` をまん中に）の、後ろ中心に近い辺が `x`、脇へ向かう向きが `dir`（+1 か −1）。コの字の 1 本の折れ線。
pub fn belt_mark(x: f64, y: f64, dir: f64) -> Path {
    let (h, w) = (BELT_WIDTH / 2.0, BELT_BOX * dir);
    poly(
        Role::Notch,
        &[(x + w, y + h), (x, y + h), (x, y - h), (x + w, y - h)],
    )
}

#[cfg(test)]
#[path = "vest_tests.rs"]
mod tests;
