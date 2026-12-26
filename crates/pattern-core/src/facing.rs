//! 身頃の衿ぐりの見返し（独自定義、ブラウザ版用）。
//!
//! 前と後ろの衿ぐりから、決まった幅の帯を取る。外側は身頃の衿ぐりと同じ 3 点のスプライン、肩側は肩線に沿って幅の分、
//! 内側は衿ぐりを細かく取った点を局所の法線（身頃の内側向き）で幅だけずらした点を通るスプライン。
//! 中心線と肩線にほぼ直角に入るよう、両端の手前に点を足す。y は上向き。

use crate::bodice::{BodiceMeasurements, armhole_points, neck_points};
use crate::expr::Expr;
use crate::geom::{self, P};
use crate::lapel::Lapel;
use crate::model::{Curve, Label, Path, Piece, Pt, Role};
use crate::outline;

/// 見返し幅の範囲（mm）。0 は作らない。
pub const WIDTH_RANGE: (f64, f64) = (30.0, 80.0);

fn pt(p: P) -> Pt {
    Pt {
        x: Expr::mm(p.0),
        y: Expr::mm(p.1),
    }
}

fn val(e: &(Expr, Expr)) -> P {
    (e.0.value, e.1.value)
}

fn unit(a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    (dx / l, dy / l)
}

/// 肩線の長さ（mm）。`front` で前。`narrow` は袖なしで肩を狭めた量（肩線に沿うのでそのまま短くなる）。
pub fn shoulder_length(m: &BodiceMeasurements, front: bool, narrow: f64) -> f64 {
    let n = val(&neck_points(m, front)[2]);
    let s = val(&armhole_points(m, front)[0]);
    (s.0 - n.0).hypot(s.1 - n.1) - narrow
}

/// 見返し幅を確かめる（0 は可）。
pub fn validate_facing(
    m: &BodiceMeasurements,
    width: f64,
    narrow: f64,
) -> Result<(), (String, String)> {
    let e = |r: String| Err(("facing_width".to_string(), r));
    if !width.is_finite() {
        return e("見返し幅が数値ではありません".into());
    }
    if width == 0.0 {
        return Ok(());
    }
    if !(WIDTH_RANGE.0..=WIDTH_RANGE.1).contains(&width) {
        return e("見返し幅は 0（作らない）か 3〜8 cm にしてください".into());
    }
    let sl = shoulder_length(m, true, narrow).min(shoulder_length(m, false, narrow));
    if width > sl - 10.0 {
        return e(format!(
            "見返し幅は肩線の長さ（{:.1} cm）より 1 cm 以上短くしてください",
            sl / 10.0
        ));
    }
    if m.neck_square != 0.0 {
        // スクエアネックの見返しの内側の角: 胸幅の点より 1 cm 以上内、ダーツの先（胸の線 − 3 cm）より 1 cm 以上上
        let (inner, _) = facing_points(m, true, width);
        let corner = inner[1];
        let cross = val(&armhole_points(m, true)[1]);
        let yc = m.back_length - m.bust / 4.0;
        if corner.0 + 10.0 > cross.0 || corner.1 < yc - 20.0 {
            return e("スクエアネックの見返しが袖ぐりかダーツの先にかかります。見返し幅かスクエアネックの深さを小さくしてください".into());
        }
    }
    Ok(())
}

/// 内側の線の通過点（肩側 → 中心側）と、外側の衿ぐりの 3 点。パーツの座標（ずらす前）。
pub fn facing_points(m: &BodiceMeasurements, front: bool, w: f64) -> (Vec<P>, [P; 3]) {
    let np = neck_points(m, front);
    let n = [val(&np[0]), val(&np[1]), val(&np[2])];
    let sp = val(&armhole_points(m, front)[0]);
    if front && m.neck_square != 0.0 {
        // スクエアネック: 内側も角のある折れ線（肩線上の点の真下で角、前中心まで横）
        let u = unit(n[2], sp);
        let s1 = (n[2].0 + w * u.0, n[2].1 + w * u.1);
        let y = n[0].1 - w;
        return (vec![s1, (s1.0, y), (0.0, y)], n);
    }
    let neck = Path {
        role: Role::Stitch,
        curve: Curve::Spline {
            pts: n.iter().map(|&p| pt(p)).collect(),
        },
    };
    let s = geom::sample(&neck, 60); // 中心 → 首の横
    let last = s.len() - 1;
    let u = unit(n[2], sp); // 肩線の向き
    // 肩線に直角で身頃の内側（下）向き
    let down = if u.0 > 0.0 { (u.1, -u.0) } else { (-u.1, u.0) };
    let s1 = (n[2].0 + w * u.0, n[2].1 + w * u.1);
    let mut inner = vec![s1, (s1.0 + 0.15 * w * down.0, s1.1 + 0.15 * w * down.1)];
    for f in [0.7, 0.55, 0.4, 0.25] {
        let i = (f * last as f64).round() as usize;
        let t = unit(s[i - 1], s[i + 1]);
        let nn = (t.1, -t.0); // y 上向きで身頃の内側（+x/−y）
        inner.push((s[i].0 + w * nn.0, s[i].1 + w * nn.1));
    }
    let c = (0.0, n[0].1 - w);
    inner.push((0.12 * n[2].0, c.1));
    inner.push(c);
    (inner, n)
}

fn piece(m: &BodiceMeasurements, front: bool, w: f64, dx: f64, dy: f64) -> Piece {
    let (inner, n) = facing_points(m, front, w);
    let mv = |p: P| pt((p.0 + dx, p.1 + dy));
    let square = front && m.neck_square != 0.0;
    let curve = |pts: Vec<Pt>| {
        if square {
            Curve::Polyline { pts, closed: false }
        } else {
            Curve::Spline { pts }
        }
    };
    let outline = |role: Role| {
        vec![
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![mv(*inner.last().unwrap()), mv(n[0])],
                    closed: false,
                },
            },
            Path {
                role,
                curve: curve(n.iter().map(|&p| mv(p)).collect()),
            },
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![mv(n[2]), mv(inner[0])],
                    closed: false,
                },
            },
            Path {
                role,
                curve: curve(inner.iter().map(|&p| mv(p)).collect()),
            },
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 地の目: 中心と平行の短い線
    let gx = 0.6 * n[2].0;
    let neck = &paths[1];
    let top = geom::sample(neck, 200)
        .iter()
        .min_by(|a, b| (a.0 - gx - dx).abs().total_cmp(&(b.0 - gx - dx).abs()))
        .map(|q| q.1 - dy)
        .unwrap_or(n[1].1);
    let mid = top - w / 2.0;
    paths.push(Path {
        role: Role::Grain,
        curve: Curve::Polyline {
            pts: vec![mv((gx, mid - 15.0)), mv((gx, mid + 15.0))],
            closed: false,
        },
    });
    // 合印: 肩線の中ほど
    let u = unit(n[2], inner[0]);
    let h = (n[2].0 + u.0 * w / 2.0, n[2].1 + u.1 * w / 2.0);
    let down = if u.0 > 0.0 { (u.1, -u.0) } else { (-u.1, u.0) };
    paths.push(Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: vec![mv(h), mv((h.0 + 5.0 * down.0, h.1 + 5.0 * down.1))],
            closed: false,
        },
    });
    let (name, en, ja) = if front {
        ("FrontFacing", "FRONT FACING", "前見返し")
    } else {
        ("BackFacing", "BACK FACING", "後ろ見返し")
    };
    let min_y = inner
        .iter()
        .chain(n.iter())
        .map(|p| p.1)
        .fold(f64::MAX, f64::min);
    Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: {
                let q = if square { inner[1] } else { inner[3] };
                mv(((n[1].0 + q.0) / 2.0, (n[1].1 + q.1) / 2.0))
            },
            text_en: en.into(),
            text_ja: ja.into(),
            height: 6.0,
        }],
        outside: (dx - 100.0, min_y + dy - 100.0),
    }
}

/// 前と後ろの見返し。`back_dx` は後ろ身頃と同じ x のずらし、`top` は見返しの上端（首の横の高さ）を置く y。
/// 幅 0 なら空。
pub fn neck_facings(
    m: &BodiceMeasurements,
    width: f64,
    narrow: f64,
    back_dx: f64,
    top: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_facing(m, width, narrow)?;
    if width == 0.0 {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (front, dx) in [(true, 0.0), (false, back_dx)] {
        let snp_y = neck_points(m, front)[2].1.value;
        out.push(piece(m, front, width, dx, top - snp_y));
    }
    Ok(out)
}

/// 袖ぐりの見返し 1 枚。`body` は身頃のパーツ（仕上がり線の 2 = 肩線、3 = 袖ぐり、4 = 脇線）。`dy` は縦のずらし。
fn arm_piece(body: &Piece, front: bool, w: f64, dy: f64) -> Option<Piece> {
    let st: Vec<&Path> = body
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect();
    if st.len() < 5 {
        return None;
    }
    let sh = geom::control_points(st[2]); // 首の横 → 肩先
    let arm = geom::control_points(st[3]); // 肩先 → … → 脇の上
    let side = geom::control_points(st[4]); // 脇の上 → ウエストの脇
    let (sp, top) = (arm[0], arm[arm.len() - 1]);
    let to_neck = unit(sp, sh[0]);
    let down = unit(top, side[1]);
    let s1 = (sp.0 + w * to_neck.0, sp.1 + w * to_neck.1);
    let b1 = (top.0 + w * down.0, top.1 + w * down.1);
    let s = geom::sample(st[3], 60);
    let last = s.len() - 1;
    // 肩線に直角で身頃の内側（下）向き
    let perp = |u: P| {
        if u.1 > 0.0 || (u.1 == 0.0 && u.0 < 0.0) {
            (u.1, -u.0)
        } else {
            (-u.1, u.0)
        }
    };
    let ps = perp(to_neck);
    let ps = if ps.1 > 0.0 { (-ps.0, -ps.1) } else { ps };
    let mut inner = vec![b1];
    // 脇側は袖ぐりと脇線が直角でないので、ずらした点は手前 30% までで止める
    for f in [0.7, 0.55, 0.4, 0.25, 0.1] {
        let i = (f * last as f64).round() as usize;
        let t = unit(s[i - 1], s[i + 1]);
        let nn = (t.1, -t.0); // y 上向きで身頃の内側
        inner.push((s[i].0 + w * nn.0, s[i].1 + w * nn.1));
    }
    inner.push((s1.0 + 0.15 * w * ps.0, s1.1 + 0.15 * w * ps.1));
    inner.push(s1);
    let mv = |p: P| pt((p.0, p.1 + dy));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let poly = |a: P, b: P| Curve::Polyline {
        pts: vec![mv(a), mv(b)],
        closed: false,
    };
    let outline = |role: Role| {
        vec![
            path(role, poly(s1, sp)),
            path(
                role,
                Curve::Spline {
                    pts: arm.iter().map(|&p| mv(p)).collect(),
                },
            ),
            path(role, poly(top, b1)),
            path(
                role,
                Curve::Spline {
                    pts: inner.iter().map(|&p| mv(p)).collect(),
                },
            ),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 地の目: 縦の短い線を、袖ぐりの中ほどとその内側の点の間に
    let k = 2;
    let mid = (
        (s[last / 2].0 + inner[k + 1].0) / 2.0,
        (s[last / 2].1 + inner[k + 1].1) / 2.0,
    );
    paths.push(path(
        Role::Grain,
        poly((mid.0, mid.1 - 12.0), (mid.0, mid.1 + 12.0)),
    ));
    // 合印: 肩と脇の幅の半分
    for (a, u) in [(sp, to_neck), (top, down)] {
        let h = (a.0 + u.0 * w / 2.0, a.1 + u.1 * w / 2.0);
        let n = perp(u);
        let n = if n.0 * (mid.0 - h.0) + n.1 * (mid.1 - h.1) < 0.0 {
            (-n.0, -n.1)
        } else {
            n
        };
        paths.push(path(
            Role::Notch,
            poly(h, (h.0 + 5.0 * n.0, h.1 + 5.0 * n.1)),
        ));
    }
    let (name, en, ja) = if front {
        ("FrontArmFacing", "FRONT ARMHOLE FACING", "前袖ぐり見返し")
    } else {
        ("BackArmFacing", "BACK ARMHOLE FACING", "後ろ袖ぐり見返し")
    };
    let lab = (
        (s[(last * 3) / 4].0 + inner[2].0) / 2.0,
        (s[(last * 3) / 4].1 + inner[2].1) / 2.0,
    );
    let min_x = arm
        .iter()
        .chain(inner.iter())
        .map(|p| p.0)
        .fold(f64::MAX, f64::min);
    let min_y = arm
        .iter()
        .chain(inner.iter())
        .map(|p| p.1)
        .fold(f64::MAX, f64::min);
    Some(Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: mv(lab),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 6.0,
        }],
        outside: (min_x - 100.0, min_y + dy - 100.0),
    })
}

/// 袖ぐりの見返し（袖なしの身頃用）。`front`/`back` は身頃のパーツ、`top` は見返しの上端（肩先の高さ）を置く y。
/// 幅 0 なら空。
pub fn armhole_facings(
    m: &BodiceMeasurements,
    width: f64,
    narrow: f64,
    front: &Piece,
    back: &Piece,
    top: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_facing(m, width, narrow)?;
    if width == 0.0 {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (body, f) in [(front, true), (back, false)] {
        // 肩先の高さは身頃のパーツから（肩を狭めると採寸値からの点と違う）
        let sp_y = match body.paths.get(3).map(|p| &p.curve) {
            Some(Curve::Spline { pts }) if !pts.is_empty() => pts[0].y.value,
            _ => armhole_points(m, f)[0].1.value,
        };
        if let Some(p) = arm_piece(body, f, width, top - sp_y) {
            out.push(p);
        }
    }
    Ok(out)
}

/// 一枚見返しの内側の線の通過点の数（グレーディングや点の追加で形の比較に使うので固定）。
const ALL_INNER_PTS: usize = 9;

/// 弧長で等間隔に `n` 点取る。
fn resample(pts: &[P], n: usize) -> Vec<P> {
    let total = geom::length(pts);
    let mut out = vec![pts[0]];
    let (mut acc, mut k) = (0.0, 1);
    for i in 1..n - 1 {
        let target = total * i as f64 / (n - 1) as f64;
        while k < pts.len() - 1 {
            let l = (pts[k].0 - pts[k - 1].0).hypot(pts[k].1 - pts[k - 1].1);
            if acc + l >= target {
                break;
            }
            acc += l;
            k += 1;
        }
        let (a, b) = (pts[k - 1], pts[k]);
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-12);
        let t = ((target - acc) / l).clamp(0.0, 1.0);
        out.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// 衿ぐりと袖ぐりを一枚でつないだ見返し 1 枚（袖なし用）。`body` は身頃のパーツ（仕上がり線の 0 = 中心線、
/// 1 = 衿ぐり、2 = 肩線、3 = 袖ぐり、4 = 脇線）。内側の線は、袖ぐり・肩線の中点・衿ぐりを幅だけ内へずらした
/// 候補から、どの外側の線からも幅の 0.97 倍以上離れた点だけを残してつなぎ、決まった数の点に取り直す。
fn all_piece(body: &Piece, front: bool, w: f64, dy: f64) -> Result<Piece, (String, String)> {
    let fail = |r: &str| Err(("facing_width".to_string(), r.to_string()));
    let st: Vec<&Path> = body
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .collect();
    if st.len() < 5 {
        return fail("身頃の線が足りません");
    }
    let cf = geom::control_points(st[0]); // 中心の下 → 衿ぐりの中心
    let neck_c = geom::control_points(st[1]); // 中心 → 首の横
    let sh = geom::control_points(st[2]); // 首の横 → 肩先
    let arm_c = geom::control_points(st[3]); // 肩先 → 脇の上
    let side = geom::control_points(st[4]); // 脇の上 → ウエストの脇
    let ct = cf[cf.len() - 1];
    let top = arm_c[arm_c.len() - 1];
    let down = unit(top, side[1]);
    let b1 = (top.0 + w * down.0, top.1 + w * down.1);
    let c = (ct.0, ct.1 - w);
    let (snp, sp) = (sh[0], sh[sh.len() - 1]);
    let e = (ct.0 + 0.12 * (snp.0 - ct.0), c.1);
    let sa = geom::sample(st[3], 60);
    let sn = geom::sample(st[1], 60);
    let off = |s: &[P], f: f64| {
        let last = s.len() - 1;
        let i = ((f * last as f64).round() as usize).clamp(1, last - 1);
        let t = unit(s[i - 1], s[i + 1]);
        (s[i].0 + w * t.1, s[i].1 - w * t.0)
    };
    // 身頃の内側は、袖ぐり（肩先 → 脇）・衿ぐり（中心 → 首の横）の進む向きの右側（y 上向き）
    let mut cand: Vec<P> = [0.85, 0.7, 0.55, 0.4, 0.25, 0.1]
        .iter()
        .map(|&f| off(&sa, f))
        .collect();
    let u = unit(snp, sp);
    let dn = (u.1, -u.0);
    let mid = ((snp.0 + sp.0) / 2.0, (snp.1 + sp.1) / 2.0);
    cand.push((mid.0 + w * dn.0, mid.1 + w * dn.1));
    // 衿ぐりは中心 → 首の横の向きなので、首の横側から
    for f in [0.9, 0.7, 0.55, 0.4, 0.25] {
        cand.push(off(&sn, f));
    }
    let shl = [snp, sp];
    let dist = |q: P, s: &[P]| geom::nearest_on(s, q).0;
    let toward_cf = |q: P| (q.0 - ct.0).abs() > (e.0 - ct.0).abs() + 0.3 * w;
    let keep: Vec<P> = cand
        .into_iter()
        .filter(|&q| {
            dist(q, &sa) >= 0.97 * w
                && dist(q, &sn) >= 0.97 * w
                && dist(q, &shl) >= 0.97 * w
                && toward_cf(q)
                && (q.0 - b1.0).hypot(q.1 - b1.1) > 0.4 * w
        })
        .collect();
    let mut chain = vec![b1];
    for q in keep {
        let l = chain[chain.len() - 1];
        if (q.0 - l.0).hypot(q.1 - l.1) > 0.6 * w {
            chain.push(q);
        }
    }
    chain.push(e);
    chain.push(c);
    let inner = resample(&geom::spline_points(&chain, 24), ALL_INNER_PTS);
    // 検査: 閉じた輪郭が自己交差しない、内側の線が外側から 0.7w 以上離れる、ダーツの先から 1 cm 以上上
    let si = geom::spline_points(&inner, 24);
    let mut ring = vec![c];
    ring.extend(sn.iter().copied());
    ring.extend(sa.iter().copied());
    ring.extend(si.iter().skip(1).take(si.len() - 2).copied());
    if geom::self_intersects(&ring) {
        return fail("見返しの内側の線が外側の線と交わります。見返し幅を狭くしてください");
    }
    let inner_mid = &si[2..si.len() - 2];
    if inner_mid
        .iter()
        .any(|&q| dist(q, &sa).min(dist(q, &sn)).min(dist(q, &shl)) < 0.7 * w)
    {
        return fail("見返しが細くなりすぎる所があります。見返し幅を狭くしてください");
    }
    if let Some(apex) = body
        .paths
        .iter()
        .find(|p| p.role == Role::Dart)
        .map(geom::control_points)
        .and_then(|d| d.get(1).copied())
    {
        let below = si.windows(2).any(|s| {
            let (a, b) = (s[0], s[1]);
            a.0.min(b.0) <= apex.0 && apex.0 <= a.0.max(b.0) && (a.1 + b.1) / 2.0 < apex.1 + 10.0
        });
        if below {
            return fail("見返しがダーツの先にかかります。見返し幅を狭くしてください");
        }
    }
    let mv = |p: P| pt((p.0, p.1 + dy));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let poly = |a: P, b: P| Curve::Polyline {
        pts: vec![mv(a), mv(b)],
        closed: false,
    };
    let spl = |v: &[P]| Curve::Spline {
        pts: v.iter().map(|&p| mv(p)).collect(),
    };
    let outline = |role: Role| {
        vec![
            path(role, poly(c, ct)),
            path(role, spl(&neck_c)),
            path(role, poly(snp, sp)),
            path(role, spl(&arm_c)),
            path(role, poly(top, b1)),
            path(role, spl(&inner)),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    // 地の目: 中心と平行に、肩線の中点の下
    let gm = (mid.0 + 0.5 * w * dn.0, mid.1 + 0.5 * w * dn.1);
    paths.push(path(
        Role::Grain,
        poly((gm.0, gm.1 - 12.0), (gm.0, gm.1 + 12.0)),
    ));
    // 合印: 肩線の中点、内へ 5
    paths.push(path(
        Role::Notch,
        poly(mid, (mid.0 + 5.0 * dn.0, mid.1 + 5.0 * dn.1)),
    ));
    let (name, en, ja) = if front {
        (
            "FrontAllFacing",
            "FRONT FACING (ONE PIECE)",
            "前見返し（一枚）",
        )
    } else {
        (
            "BackAllFacing",
            "BACK FACING (ONE PIECE)",
            "後ろ見返し（一枚）",
        )
    };
    let all: Vec<P> = neck_c
        .iter()
        .chain(arm_c.iter())
        .chain(inner.iter())
        .copied()
        .collect();
    let min_x = all.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    let min_y = all.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let lab = inner[ALL_INNER_PTS / 2];
    let lab = ((lab.0 + mid.0) / 2.0, (lab.1 + mid.1) / 2.0);
    Ok(Piece {
        name: name.into(),
        paths,
        labels: vec![Label {
            at: mv(lab),
            text_en: en.into(),
            text_ja: ja.into(),
            height: 6.0,
        }],
        outside: (min_x - 100.0, min_y + dy - 100.0),
    })
}

/// 前あきの前見返し（前端に沿ってウエストまで）。`body` は持ち出しつきの前身頃（線は `outline::body_outline` の
/// 名前で引く: 前端線 [前端の下, …, 衿ぐりの前中心]、衿ぐり、肩線、ウエスト線。前端線の点の数は決めない）。内側は衿ぐりの見返しと同じく
/// 衿ぐりを幅だけずらした点を通り、前中心から幅 w の縦線（衿ぐりの前中心から 1.5w 下から）でウエストまで下りる。
pub fn front_long_facing(
    m: &BodiceMeasurements,
    w: f64,
    narrow: f64,
    body: &Piece,
    top: f64,
) -> Result<Piece, (String, String)> {
    front_long_facing_lapel(m, w, narrow, body, top, None)
}

/// ラペルつきの前身頃（`lapel::tailored_front`）にも使える前見返し。`lapel` があれば:
/// 前端線（ラペルの外回り・刻みまで）は身頃を写してラペルの外回りだけ返りの分を外へ出し（`lapel::facing_edge`、J-40）、
/// 衿ぐり（ゴージ線の折れ線）は身頃をそのまま写し、内側の縦線の上の高さは
/// 元の衿ぐりの前中心から測り、衿ぐりの前中心の合印の代わりに折り返り線を描く。
pub fn front_long_facing_lapel(
    m: &BodiceMeasurements,
    w: f64,
    narrow: f64,
    body: &Piece,
    top: f64,
    lapel: Option<&Lapel>,
) -> Result<Piece, (String, String)> {
    validate_facing(m, w, narrow)?;
    let fail = |r: String| Err(("facing_width".to_string(), r));
    // 前端・衿ぐり・肩・裾は輪郭の名前で引く（前端の点の数は決めない）
    let Some(ol) = outline::body_outline(body, Role::Stitch) else {
        return fail("身頃の線が足りません".into());
    };
    let neck_c = geom::control_points(ol.neck);
    let sh = geom::control_points(ol.shoulder);
    let fe = match lapel {
        // ラペルつき: 前端線の終わりは衿の終わり（刻みの奥）で、前中心ではない
        Some(l) => {
            let (pts, hem) = (
                geom::control_points(ol.center),
                geom::control_points(ol.hem),
            );
            if pts.len() < 3 || hem.len() < 3 {
                return fail("前あきの身頃ではありません".into());
            }
            // ラペルの外回りは返りの分だけ身頃より外へ（J-40）
            let pts = crate::lapel::facing_edge(l, &pts);
            outline::FrontEdge {
                pts,
                hem_center: hem[hem.len() - 2],
                hem_side: outline::hem_side_of(&hem),
            }
        }
        None => match outline::front_edge(&ol) {
            Some(fe) => fe,
            None => return fail("前あきの身頃ではありません".into()),
        },
    };
    let ct = lapel.map_or(fe.neck_center(), |l| l.cf_neck);
    let neck_is_spline = matches!(ol.neck.curve, Curve::Spline { .. });
    let eb = fe.bottom();
    let cb = fe.hem_center; // ウエスト（丈を伸ばしたときは裾）の前中心
    // ダーツの口の内側の点（ダーツの線の 2 番目の点）より 10 mm 以上前中心側
    let dart_in = body
        .paths
        .iter()
        .find(|p| p.role == Role::Dart)
        .map(geom::control_points)
        .and_then(|d| d.get(2).copied())
        // ダーツなしの身頃: ダーツがあったときの口の内側の位置（前中心から 0.45 Q − 余り / 3）で同じ上限にする
        .unwrap_or_else(|| {
            let q = (m.bust + m.bust_ease) / 4.0;
            let excess = q + 5.0 - (m.waist + m.waist_ease) / 4.0;
            (0.45 * q - excess / 3.0, cb.1)
        });
    // 丈を伸ばしたとき、身頃の縫い代の線は裾だけ下がっている。見返しの裾も同じだけ下げる
    let hem_extra = outline::body_outline(body, Role::AllowanceBase)
        .map(|o| geom::control_points(o.hem))
        .and_then(|a| a.get(a.len().wrapping_sub(2)).map(|q| cb.1 - q.1))
        .unwrap_or(0.0)
        .max(0.0);
    if w > dart_in.0 - cb.0 - 10.0 {
        return fail(format!(
            "前あきの見返し幅は {:.1} cm 以下にしてください（ダーツにかからない幅）",
            (dart_in.0 - cb.0 - 10.0) / 10.0
        ));
    }
    let side = fe.hem_side;
    let wy = cb.1 + (side.1 - cb.1) * (w / (side.0 - cb.0));
    let (snp, sp) = (sh[0], sh[sh.len() - 1]);
    let u = unit(snp, sp);
    let s1 = (snp.0 + w * u.0, snp.1 + w * u.1);
    let down = if u.0 > 0.0 { (u.1, -u.0) } else { (-u.1, u.0) };
    let j = (cb.0 + w, ct.1 - 1.5 * w);
    let sn = geom::sample(ol.neck, 60);
    let last = sn.len() - 1;
    let mut chain = vec![s1, (s1.0 + 0.15 * w * down.0, s1.1 + 0.15 * w * down.1)];
    for f in [0.7, 0.55, 0.4] {
        let i = (f * last as f64).round() as usize;
        let t = unit(sn[i - 1], sn[i + 1]);
        let q = (sn[i].0 + w * t.1, sn[i].1 - w * t.0);
        let prev = chain[chain.len() - 1];
        if q.0 > j.0 + 0.3 * w && q.1 > j.1 + 0.3 * w && q.0 < prev.0 - 0.2 * w {
            chain.push(q);
        }
    }
    chain.push((j.0, j.1 + 0.3 * w));
    chain.push(j);
    let inner = resample(&geom::spline_points(&chain, 24), ALL_INNER_PTS);
    let mv = |p: P| pt((p.0, p.1 + top - snp.1));
    let path = |role: Role, curve: Curve| Path { role, curve };
    let poly = |v: &[P]| Curve::Polyline {
        pts: v.iter().map(|&p| mv(p)).collect(),
        closed: false,
    };
    let spl = |v: &[P]| Curve::Spline {
        pts: v.iter().map(|&p| mv(p)).collect(),
    };
    let outline = |role: Role| {
        let e = if role == Role::AllowanceBase {
            hem_extra
        } else {
            0.0
        };
        let dn = |p: P| (p.0, p.1 - e);
        // 前端線は身頃の点をそのまま写す（裾の点だけ下げる）
        let mut edge = fe.pts.clone();
        edge[0] = dn(eb);
        vec![
            path(role, poly(&edge)),
            path(
                role,
                if neck_is_spline {
                    spl(&neck_c)
                } else {
                    poly(&neck_c)
                },
            ),
            path(role, poly(&[snp, s1])),
            path(role, spl(&inner)),
            path(role, poly(&[j, dn((j.0, wy))])),
            path(role, poly(&[dn((j.0, wy)), dn(cb), dn(eb)])),
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    let probe = Piece {
        name: String::new(),
        paths: paths.clone(),
        labels: vec![],
        outside: (0.0, 0.0),
    };
    let ring = geom::contour(&probe, Role::Stitch, geom::PER);
    if geom::self_intersects(&ring) {
        return fail("前見返しの内側の線が交わります。見返し幅を変えてください".into());
    }
    let si = geom::spline_points(&inner, 24);
    if si[1..si.len() - 1]
        .iter()
        .any(|&q| geom::nearest_on(&sn, q).0 < 0.7 * w)
    {
        return fail("前見返しが細くなりすぎる所があります。見返し幅を変えてください".into());
    }
    // 地の目: 前中心と平行に、縦線と前端の間
    let gx = (cb.0 + j.0) / 2.0;
    paths.push(path(
        Role::Grain,
        poly(&[
            (gx, (j.1 + cb.1) / 2.0 - 40.0),
            (gx, (j.1 + cb.1) / 2.0 + 40.0),
        ]),
    ));
    // 合印: 肩線の中ほど、前中心（衿ぐりとウエスト）
    let hm = (snp.0 + u.0 * w / 2.0, snp.1 + u.1 * w / 2.0);
    paths.push(path(
        Role::Notch,
        poly(&[hm, (hm.0 + 5.0 * down.0, hm.1 + 5.0 * down.1)]),
    ));
    match lapel {
        Some(l) => paths.push(path(Role::Notch, poly(&[l.brk, l.roll_top]))),
        None => paths.push(path(Role::Notch, poly(&[ct, (ct.0, ct.1 - 5.0)]))),
    }
    paths.push(path(Role::Notch, poly(&[cb, (cb.0, cb.1 + 5.0)])));
    if m.below_waist > 0.0 {
        // ウエストの位置（前中心のウエストは −胸囲/40）の合印を前端に
        let wc = -m.bust / 40.0;
        paths.push(path(Role::Notch, poly(&[(eb.0, wc), (eb.0 + 5.0, wc)])));
    }
    let min_x = fe.min_x();
    let min_y = cb.1.min(wy);
    Ok(Piece {
        name: "FrontFacingLong".into(),
        paths,
        labels: vec![Label {
            at: mv((gx + 6.0, (j.1 + cb.1) / 2.0 + 60.0)),
            text_en: "FRONT FACING".into(),
            text_ja: "前見返し（前あき）".into(),
            height: 6.0,
        }],
        outside: (min_x - 100.0, min_y + top - snp.1 - 100.0),
    })
}

/// 衿ぐりと袖ぐりを一枚でつないだ前後の見返し（袖なし用）。`top` は見返しの上端（首の横の高さ）を置く y。幅 0 なら空。
pub fn all_in_one_facings(
    m: &BodiceMeasurements,
    width: f64,
    narrow: f64,
    front: &Piece,
    back: &Piece,
    top: f64,
) -> Result<Vec<Piece>, (String, String)> {
    validate_facing(m, width, narrow)?;
    if width == 0.0 {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (body, f) in [(front, true), (back, false)] {
        let snp_y = body
            .paths
            .get(2)
            .map(geom::control_points)
            .and_then(|v| v.first().map(|p| p.1))
            .unwrap_or(0.0);
        out.push(all_piece(body, f, width, top - snp_y)?);
    }
    Ok(out)
}

/// 袖なしで衿ぐりと袖ぐりの見返しが肩で重なるか（2 × 幅 > 肩線 − 10 mm）。
pub fn facings_overlap_on_shoulder(m: &BodiceMeasurements, width: f64, narrow: f64) -> bool {
    width > 0.0
        && 2.0 * width
            > shoulder_length(m, true, narrow).min(shoulder_length(m, false, narrow)) - 10.0
}

#[cfg(test)]
#[path = "facing_tests.rs"]
mod tests;
