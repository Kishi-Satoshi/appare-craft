//! タイトスカートの後ろスリット（持ち出し）と、ファスナーのあき止まりの印（独自定義、数値で作る）。
//! 計画 `docs/superpowers/plans/2026-12-24-web-cad-21.md`。ヨークで分けた後の下のスカートにも使える
//! （後ろ中心の線は出来上がり線・縫い代の元線とも最後の線で、上 → 裾の 2 点）。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Path, Piece, Pt, Role};

/// スリットの持ち出しの幅（mm）。
pub const SLIT_EXT: f64 = 40.0;
/// スリットの長さの下限（mm）。
pub const SLIT_MIN: f64 = 100.0;

fn mk(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, v: &[P]) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&p| mk(p)).collect(),
            closed: false,
        },
    }
}

fn last_index(piece: &Piece, role: Role) -> Option<usize> {
    piece.paths.iter().rposition(|p| p.role == role)
}

/// 後ろ中心の線（出来上がり線の最後の線）の上端と裾。
fn center(piece: &Piece) -> Option<(P, P)> {
    let i = last_index(piece, Role::Stitch)?;
    let v = geom::control_points(&piece.paths[i]);
    (v.len() == 2).then(|| (v[0], v[1]))
}

/// 後ろ中心の裾から `length` の高さまでのスリット。持ち出しは外（中心の線の −x 側）へ SLIT_EXT。
pub fn back_slit(piece: &mut Piece, length: f64) -> Result<(), (String, String)> {
    let bad = || {
        (
            "slit_length".to_string(),
            "後ろ中心の線が見つかりません".to_string(),
        )
    };
    let (top, hem) = center(piece).ok_or_else(bad)?;
    let x = hem.0;
    let l = hem.1 + length;
    let e = SLIT_EXT;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let i = last_index(piece, role).ok_or_else(bad)?;
        let v = geom::control_points(&piece.paths[i]);
        if v.len() != 2 {
            return Err(bad());
        }
        let h = v[1].1;
        piece.paths[i] = poly(role, &[top, (x, l), (x - e, l - e), (x - e, h), (x, h)]);
    }
    // スリット止まりの合印（内側 5 mm）と、持ち出しの折り山（後ろ中心の線の延長）
    piece
        .paths
        .push(poly(Role::Notch, &[(x + 0.1, l), (x + 5.1, l)]));
    piece.paths.push(poly(Role::Dart, &[(x, l), hem]));
    Ok(())
}

/// ジャケットの後ろのベンツ（仮の決め J-16・J-17）の持ち出しの幅と、長さの下限（mm）。
pub const VENT_EXT: f64 = 40.0;
pub const VENT_MIN: f64 = 100.0;

/// ジャケットの後ろ中心のベンツ: 後ろ身頃の後ろ中心（出来上がり線・縫い代の元線とも 1 本目で、裾 → 衿ぐりの縦の 2 点）に、
/// 裾から `length` の高さまで外（−x 側）へ VENT_EXT の持ち出しを付ける（上は 45° で後ろ中心へ戻る）。
/// 左右同じ形で 2 枚裁ち、片方は後ろ中心で折って見返しに、もう片方は伸ばしたまま持ち出しにする。
/// ベンツ止まりの合印（内側 5 mm）と、後ろ中心の折り山の線を最後に足す。
pub fn back_vent(piece: &mut Piece, length: f64) -> Result<(), (String, String)> {
    let bad = || {
        (
            "back_vent".to_string(),
            "後ろ中心が縦の直線ではないので、ベンツを作れません（後ろ中心の点の編集を取り消してください）"
                .to_string(),
        )
    };
    let first = |piece: &Piece, role: Role| piece.paths.iter().position(|p| p.role == role);
    let i = first(piece, Role::Stitch).ok_or_else(bad)?;
    let v = geom::control_points(&piece.paths[i]);
    if v.len() != 2 || (v[0].0 - v[1].0).abs() > 1e-6 || v[0].1 >= v[1].1 {
        return Err(bad());
    }
    let (hem, top) = (v[0], v[1]);
    let x = hem.0;
    let l = hem.1 + length;
    let e = VENT_EXT;
    for role in [Role::Stitch, Role::AllowanceBase] {
        let i = first(piece, role).ok_or_else(bad)?;
        let v = geom::control_points(&piece.paths[i]);
        if v.len() != 2 || (v[0].0 - x).abs() > 1e-6 || (v[1].0 - x).abs() > 1e-6 {
            return Err(bad());
        }
        let h = v[0].1;
        piece.paths[i] = poly(role, &[(x, h), (x - e, h), (x - e, l - e), (x, l), top]);
    }
    piece
        .paths
        .push(poly(Role::Notch, &[(x + 0.1, l), (x + 5.1, l)]));
    piece.paths.push(poly(Role::Dart, &[(x, l), hem]));
    Ok(())
}

/// コートの脇のスリット（仮の決め C-21・C-22）の見返し（折り返す持ち出し）の幅と、長さの範囲（mm）。
pub const SIDE_SLIT_EXT: f64 = 40.0;
pub const SIDE_SLIT_RANGE: (f64, f64) = (100.0, 400.0);

/// コートの脇のスリット（仮の決め C-21・C-22）: 身頃（前・後ろとも脇は +x 側）の脇の裾から `length` の高さまでを
/// 縫い残し、脇線を折り山にして裏へ折り返す見返し（幅 SIDE_SLIT_EXT）を、縫い代の元線だけに付ける。
/// 出来上がり線（脇線・裾線）は変えないので、仕上がり寸法・ポケットの位置・裏地の元の線はそのまま。
///
/// 見返しは、スリット止まりの SIDE_SLIT_EXT 上で脇線を離れ、45° で広がってスリット止まりの高さで幅いっぱいになり、
/// 裾の折り代の下端まで下りる。下の辺は、裾の線を脇線で折り返した向き（折ると裾の折り代に重なる）。
/// 前後とも同じ決まりなので、左右・前後で鏡の形になる。スリット止まりの合印（脇線から内へ 5 mm）を最後に足す。
/// 脇線の裾の側が、止まりの SIDE_SLIT_EXT 上まで縦の直線であること（コートの腰から下。裾広がりとは一緒に使えない）。
/// 戻り値はスリット止まりの高さ（y）。
pub fn side_slit(piece: &mut Piece, length: f64) -> Result<f64, (String, String)> {
    side_slit_at(piece, length, 4, "coat_side_slit")
}

/// `side_slit` の、脇の線の番号（出来上がり線・縫い代の元線の `si` 本目が脇、`si + 1` 本目が裾）と、エラーの欄の名前を
/// 渡す形（仮の決め B-49）。ヨークで切った後ろ身頃（後ろ中心 → ヨーク線 → 袖ぐり → 脇 → 裾）は `si` = 3。
pub fn side_slit_at(
    piece: &mut Piece,
    length: f64,
    si: usize,
    field: &str,
) -> Result<f64, (String, String)> {
    let bad = || {
        (
            field.to_string(),
            "脇の裾の側が縦の直線ではないので、脇のスリットを作れません（脇・裾の点の編集を取り消してください）"
                .to_string(),
        )
    };
    // 輪郭の 6 本（中心 → 衿ぐり → 肩 → 袖ぐり → 脇 → 裾）の 5 本目が脇、6 本目が裾
    let nth = |piece: &Piece, role: Role, k: usize| {
        piece
            .paths
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == role)
            .nth(k)
            .map(|(i, _)| i)
    };
    let e = SIDE_SLIT_EXT;
    let sp = nth(piece, Role::Stitch, si).ok_or_else(bad)?;
    let s = geom::control_points(&piece.paths[sp]);
    let n = s.len();
    if n < 2 || !matches!(piece.paths[sp].curve, Curve::Polyline { .. }) {
        return Err(bad());
    }
    let (above, hem) = (s[n - 2], s[n - 1]);
    let stop = hem.1 + length;
    if (above.0 - hem.0).abs() > 1e-6 || above.1 < stop + e - 1e-6 {
        return Err(bad());
    }
    let x = hem.0;
    let (ai, hi) = (
        nth(piece, Role::AllowanceBase, si).ok_or_else(bad)?,
        nth(piece, Role::AllowanceBase, si + 1).ok_or_else(bad)?,
    );
    let mut a = geom::control_points(&piece.paths[ai]);
    let h = geom::control_points(&piece.paths[hi]);
    let m = a.len();
    if m < 2
        || h.len() < 2
        || !matches!(piece.paths[ai].curve, Curve::Polyline { .. })
        || (a[m - 1].0 - x).abs() > 1e-6
        || (a[m - 2].0 - x).abs() > 1e-6
        || a[m - 2].1 < stop + e - 1e-6
        || (h[0].0 - x).abs() > 1e-6
        || h[1].0 > x - e
    {
        return Err(bad());
    }
    // 裾の線（脇 → 中心）の、脇から e 入った所の高さ（折り返すとここに見返しの下の角が重なる）
    let low = a[m - 1];
    let ym = low.1 + (h[1].1 - low.1) * e / (x - h[1].0);
    a.truncate(m - 1);
    a.extend([(x, stop + e), (x + e, stop), (x + e, ym), low]);
    piece.paths[ai] = poly(Role::AllowanceBase, &a);
    piece
        .paths
        .push(poly(Role::Notch, &[(x - 0.1, stop), (x - 5.1, stop)]));
    Ok(stop)
}

/// 後ろ中心の線上、高さ `y`（上端から 10 mm 以内なら 10 mm 下げる）にあき止まりの合印（内側 5 mm）。
pub fn zip_stop(piece: &mut Piece, y: f64) {
    if let Some((top, _)) = center(piece) {
        let y = y.min(top.1 - 10.0);
        let x = top.0;
        piece
            .paths
            .push(poly(Role::Notch, &[(x + 0.1, y), (x + 5.1, y)]));
    }
}

/// パーツ全体を x 方向へずらす。
pub fn shift_x(piece: &mut Piece, dx: f64) {
    let mv = |p: &mut Pt| p.x = Expr::mm(p.x.value + dx);
    for path in &mut piece.paths {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in &mut piece.labels {
        mv(&mut l.at);
    }
    piece.outside.0 += dx;
}
