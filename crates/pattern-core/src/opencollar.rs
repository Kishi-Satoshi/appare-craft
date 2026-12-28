//! 開衿（かいきん。オープンカラー、台衿のない一枚衿。独自定義、ブラウザ版用。仮の決め B-51〜B-56）。
//!
//! シャツカラーのアイテムの衿を、台衿と上衿の代わりに 1 枚の衿にする。身頃の衿ぐりは丸首のまま変えない。
//! 衿は前中心で終わり（持ち出しには付かない）、前端の上は見返しごと外へ折り返してラペルになる。
//!
//! 座標は `shirtcollar` と同じ: 後ろ中心が x = 0、左右つないだ全体、付け線が下で外回りが上。
//! 付け線は後ろ衿ぐりの長さまで水平、そこから前中心へ `RISE` 上に反る曲線で、後ろ中心から前中心までの長さを
//! 前後の衿ぐりの長さの和に合わせる（`shirtcollar::fit_curve`）。衿の前の端は前中心から `POINT_ANGLE_DEG` 傾けて衿先へ。
//! 後ろ中心の幅は 衿腰（台衿の高さの欄）+ 衿幅（上衿の幅の欄）。

use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Role};
use crate::shirtcollar::{fit_curve, full, mir, pt};

/// 付け線の前中心の反り上がり（mm）。台衿（15 mm）より小さく、衿が寝て開く。
pub const RISE: f64 = 12.0;
/// 衿先の向き: 後ろ中心の向き（y 軸）から前へ傾ける角度。
const POINT_ANGLE_DEG: f64 = 30.0;
/// 1 個目のボタン（折り返り止まり）: 衿ぐりの前中心から下へ（mm）。既定と範囲。
pub const FIRST_BUTTON: f64 = 80.0;
pub const FIRST_BUTTON_RANGE: (f64, f64) = (40.0, 150.0);

/// 開衿の設定（mm）。
#[derive(Debug, Clone, PartialEq)]
pub struct OpenCollarOptions {
    /// 衿腰（折り返り線から付け線まで。シャツカラーの「台衿の高さ」の欄）。
    pub stand: f64,
    /// 衿幅（折り返って見える幅。シャツカラーの「上衿の幅」の欄）。
    pub fall: f64,
    pub point_length: f64,
}

impl Default for OpenCollarOptions {
    fn default() -> Self {
        OpenCollarOptions {
            stand: 30.0,
            fall: 45.0,
            point_length: 70.0,
        }
    }
}

fn err(field: &str, r: impl Into<String>) -> (String, String) {
    (field.to_string(), r.into())
}

/// 設定を確かめる。範囲はシャツカラーと同じ（チェックを入れ切りしても、欄の値はそのまま使える）。
pub fn validate_open_collar(o: &OpenCollarOptions) -> Result<(), (String, String)> {
    let range = |name: &str, v: f64, lo: f64, hi: f64, ja: &str| {
        if !v.is_finite() || !(lo..=hi).contains(&v) {
            Err(err(
                name,
                format!(
                    "{ja}は {:.1}〜{:.1} cm にしてください",
                    lo / 10.0,
                    hi / 10.0
                ),
            ))
        } else {
            Ok(())
        }
    };
    range(
        "stand_height",
        o.stand,
        25.0,
        40.0,
        "開衿の衿腰（台衿の高さ）",
    )?;
    range(
        "shirt_collar_width",
        o.fall,
        o.stand + 10.0,
        70.0,
        "開衿の衿幅（上衿の幅）",
    )?;
    range("point_length", o.point_length, 50.0, 100.0, "衿先の長さ")
}

/// 1 個目のボタンの位置（衿ぐりの前中心から下へ）を確かめる。
pub fn validate_first_button(first: f64) -> Result<(), (String, String)> {
    let (lo, hi) = FIRST_BUTTON_RANGE;
    if !first.is_finite() || !(lo..=hi).contains(&first) {
        return Err(err(
            "open_collar_first",
            format!(
                "開衿の 1 個目のボタンは、衿ぐりから {:.0}〜{:.0} cm 下にしてください",
                lo / 10.0,
                hi / 10.0
            ),
        ));
    }
    Ok(())
}

/// 開衿の衿（左右つないだ 1 枚。表衿と裏衿で 2 枚裁つ）。`back_neck`・`front_neck` は身頃の後ろ・前の衿ぐりの長さ（実測。
/// 前は前中心まで）。`dx` は後ろ中心の x、`top` は付け線の後ろ中心の y。
/// 出来上がり線の並び: 付け線 0・右の前の端 1・外回り 2・左の前の端 3。
pub fn open_collar(
    o: &OpenCollarOptions,
    back_neck: f64,
    front_neck: f64,
    dx: f64,
    top: f64,
) -> Result<Piece, (String, String)> {
    validate_open_collar(o)?;
    let half = fit_curve(back_neck, RISE, back_neck + front_neck)?;
    let attach = full(&half);
    let cf = half[2];
    let a = POINT_ANGLE_DEG.to_radians();
    let tip = (
        cf.0 + o.point_length * a.sin(),
        cf.1 + o.point_length * a.cos(),
    );
    let w = o.stand + o.fall;
    let outer = full(&[(0.0, w), (back_neck, w), tip]);
    let outer_rev: Vec<P> = outer.iter().rev().copied().collect();
    let mv = |p: P| pt((p.0 + dx, p.1 + top));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let spl = |v: &[P]| Curve::Spline {
        pts: v.iter().map(|&p| mv(p)).collect(),
    };
    let poly = |v: &[P]| Curve::Polyline {
        pts: v.iter().map(|&p| mv(p)).collect(),
        closed: false,
    };
    let outline = |role: Role| {
        vec![
            path(role, spl(&attach)),
            path(role, poly(&[cf, tip])),
            path(role, spl(&outer_rev)),
            path(role, poly(&[mir(tip), mir(cf)])),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 合印: 後ろ中心、肩（首の横。ここで衿の縫い代に切り込みを入れる）。前中心は衿の端そのもの
    let up = |p: P| poly(&[p, (p.0, p.1 + 5.0)]);
    paths.push(path(Role::Notch, up((0.0, 0.0))));
    for s in [1.0, -1.0] {
        paths.push(path(Role::Notch, up((s * half[1].0, 0.0))));
    }
    paths.push(path(Role::Grain, poly(&[(0.0, 0.25 * w), (0.0, 0.75 * w)])));
    let piece = Piece {
        name: "OpenCollar".into(),
        paths,
        labels: vec![Label {
            at: mv((back_neck * 0.5, 0.5 * w)),
            text_en: "OPEN COLLAR".into(),
            text_ja: "衿（開衿）".into(),
            height: 6.0,
        }],
        outside: (dx, top - 100.0),
    };
    let ring = geom::contour(&piece, Role::Stitch, geom::PER);
    if geom::self_intersects(&ring) || geom::signed_area(&ring).abs() < 1000.0 {
        return Err(err("shirt_collar_width", "開衿の衿の線が交わります"));
    }
    Ok(piece)
}

/// 衿の付け線の長さ（後ろ中心から前中心まで、片側）。
pub fn attach_half(collar: &Piece) -> Option<f64> {
    collar
        .paths
        .iter()
        .find(|p| p.role == Role::Stitch)
        .map(|p| geom::length(&geom::sample(p, 60)) / 2.0)
}

#[cfg(test)]
#[path = "opencollar_tests.rs"]
mod tests;
