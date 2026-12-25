//! ニットの T シャツ・カットソー（独自定義、仮の決め）。
//!
//! 伸びる生地を前提に、ダーツなし・ゆとり少なめ・袖山低めにする。前・後ろ身頃は中心で左右対称の 1 枚
//! （わで裁つのと同じ形）、袖は左右 2 枚、衿ぐりはリブ（二つ折りの輪）で始末する。式は計画
//! `docs/superpowers/plans/2026-12-25-web-cad-123.md` のとおり。特定の原型の係数は使わない。
//!
//! 座標は身頃原型と同じ（mm、ウエストが y = 0、上が +y）。身頃は中心が x = 0。

use crate::expr::Expr;
use crate::geom::{self, P};
use crate::model::{Curve, Label, Path, Piece, Pt, Role};

type Fail = (String, String);

fn fail(field: &str, reason: impl Into<String>) -> Fail {
    (field.to_string(), reason.into())
}

/// T シャツの採寸値と設定（mm、rib_ratio は比）。
#[derive(Debug, Clone, PartialEq)]
pub struct TeeMeasurements {
    pub bust: f64,
    pub hip: f64,
    pub back_length: f64,
    pub shoulder_width: f64,
    pub neck: f64,
    pub bust_ease: f64,
    pub hip_ease: f64,
    pub below_waist: f64,
    pub neck_drop: f64,
    pub neck_widen: f64,
    pub armhole_drop: f64,
    pub sleeve_length: f64,
    pub cuff_width: f64,
    pub rib_width: f64,
    pub rib_ratio: f64,
    pub hem: f64,
    pub seam_allowance: f64,
}

impl Default for TeeMeasurements {
    fn default() -> Self {
        TeeMeasurements {
            bust: 830.0,
            hip: 910.0,
            back_length: 380.0,
            shoulder_width: 380.0,
            neck: 370.0,
            bust_ease: 40.0,
            hip_ease: 20.0,
            below_waist: 220.0,
            neck_drop: 0.0,
            neck_widen: 0.0,
            armhole_drop: 0.0,
            sleeve_length: 200.0,
            cuff_width: 320.0,
            rib_width: 20.0,
            rib_ratio: 0.85,
            hem: 25.0,
            seam_allowance: 10.0,
        }
    }
}

impl TeeMeasurements {
    /// 採寸（欄の「採寸」）: 名前、値、日本語名。
    pub fn body_fields(&self) -> [(&'static str, f64, &'static str); 8] {
        [
            ("bust", self.bust, "バスト"),
            ("hip", self.hip, "ヒップ"),
            ("back_length", self.back_length, "背丈"),
            ("shoulder_width", self.shoulder_width, "肩幅"),
            ("neck", self.neck, "首回り"),
            (
                "bust_ease",
                self.bust_ease,
                "バストのゆとり（マイナスは伸ばして着る）",
            ),
            ("hip_ease", self.hip_ease, "ヒップのゆとり"),
            ("seam_allowance", self.seam_allowance, "縫い代"),
        ]
    }
    /// 形（欄の「形」）。
    pub fn style_fields(&self) -> [(&'static str, f64, &'static str); 9] {
        [
            ("below_waist", self.below_waist, "ウエストから裾までの丈"),
            ("neck_drop", self.neck_drop, "前の衿ぐりを下げる量"),
            ("neck_widen", self.neck_widen, "衿ぐりを広げる量"),
            ("armhole_drop", self.armhole_drop, "袖ぐりを下げる量"),
            (
                "sleeve_length",
                self.sleeve_length,
                "袖丈（袖山の頂点から）",
            ),
            ("cuff_width", self.cuff_width, "袖口の一周"),
            ("rib_width", self.rib_width, "衿ぐりのリブの幅（仕上がり）"),
            ("rib_ratio", self.rib_ratio, "リブの長さ ÷ 衿ぐりの長さ"),
            ("hem", self.hem, "裾・袖口の折り代"),
        ]
    }
    pub fn fields_mut(&mut self) -> [(&'static str, &mut f64); 17] {
        [
            ("bust", &mut self.bust),
            ("hip", &mut self.hip),
            ("back_length", &mut self.back_length),
            ("shoulder_width", &mut self.shoulder_width),
            ("neck", &mut self.neck),
            ("bust_ease", &mut self.bust_ease),
            ("hip_ease", &mut self.hip_ease),
            ("seam_allowance", &mut self.seam_allowance),
            ("below_waist", &mut self.below_waist),
            ("neck_drop", &mut self.neck_drop),
            ("neck_widen", &mut self.neck_widen),
            ("armhole_drop", &mut self.armhole_drop),
            ("sleeve_length", &mut self.sleeve_length),
            ("cuff_width", &mut self.cuff_width),
            ("rib_width", &mut self.rib_width),
            ("rib_ratio", &mut self.rib_ratio),
            ("hem", &mut self.hem),
        ]
    }
}

/// 腰の高さ（ウエストから、mm）。
const HIP_DEPTH: f64 = 200.0;
/// 肩の傾き（肩線の横の長さに対する下がり）。
const SHOULDER_SLOPE: f64 = 0.36;
/// 袖山の高さ = この係数 × (前 + 後ろの袖ぐり)。
pub const TEE_CAP_RATIO: f64 = 0.22;
/// 袖ぐりの合印の位置（脇から、袖ぐりの長さに対する割合）。
const NOTCH_AT: f64 = 0.4;

/// 身頃の右半分の形（中心 x = 0）。
struct Half {
    snp: P,
    sp: P,
    center_top: P,
    neck_mid: P,
    cross: P,
    under: P,
    armpit: P,
    waist: P,
    /// 腰の高さの脇（丈が腰より短いときは None）。
    hip: Option<P>,
    hem: P,
}

fn q(m: &TeeMeasurements) -> f64 {
    (m.bust + m.bust_ease) / 4.0
}

fn half(m: &TeeMeasurements, front: bool) -> Half {
    let q = q(m);
    let snp_y = m.back_length + 20.0;
    let nw0 = m.neck / 5.0 + 12.0;
    let sx = m.shoulder_width / 2.0;
    // 肩線: 首の横 (nw0, snp_y) から肩先へ。衿ぐりを広げるときは首の横を肩線に沿って動かす
    let drop = SHOULDER_SLOPE * (sx - nw0);
    let sp = (sx, snp_y - drop);
    let run = (sx - nw0).max(1.0);
    let t = (m.neck_widen / (run.hypot(drop))).min(0.5);
    let snp = (nw0 + t * (sx - nw0), snp_y - t * drop);
    let center_top = if front {
        (0.0, snp_y - (m.neck / 5.0 + 20.0 + m.neck_drop))
    } else {
        (0.0, m.back_length)
    };
    let neck_mid = (snp.0 * 0.6, center_top.1 + (snp.1 - center_top.1) * 0.25);
    let yc = snp_y - (m.bust / 6.0 + 95.0 + m.armhole_drop);
    let cross = (
        sx - if front { 15.0 } else { 12.0 },
        yc + (sp.1 - yc) * 0.45,
    );
    let under = (q - 0.3 * (q - cross.0), yc + 0.25 * (cross.1 - yc));
    let armpit = (q, yc);
    let waist = (q - 10.0, 0.0);
    let qh = q.max((m.hip + m.hip_ease) / 4.0);
    let (hip, hem) = if m.below_waist > HIP_DEPTH {
        (Some((qh, -HIP_DEPTH)), (qh, -m.below_waist))
    } else {
        let k = m.below_waist / HIP_DEPTH;
        (None, (waist.0 + (qh - waist.0) * k, -m.below_waist))
    };
    Half {
        snp,
        sp,
        center_top,
        neck_mid,
        cross,
        under,
        armpit,
        waist,
        hip,
        hem,
    }
}

fn ptp(p: P, dx: f64) -> Pt {
    Pt {
        x: Expr::mm(p.0 + dx),
        y: Expr::mm(p.1),
    }
}

fn poly(role: Role, pts: &[P], dx: f64) -> Path {
    Path {
        role,
        curve: Curve::Polyline {
            pts: pts.iter().map(|&p| ptp(p, dx)).collect(),
            closed: false,
        },
    }
}

fn spl(role: Role, pts: &[P], dx: f64) -> Path {
    Path {
        role,
        curve: Curve::Spline {
            pts: pts.iter().map(|&p| ptp(p, dx)).collect(),
        },
    }
}

fn mir(p: P) -> P {
    (-p.0, p.1)
}

/// 折り代の下の端: 縫い目の線 (上の点 `up` → 裾の点 `hem`) を裾の線で折り返した向きに `h` 下げた点。
fn hem_corner(up: P, hem: P, h: f64) -> P {
    let (dx, dy) = (up.0 - hem.0, up.1 - hem.1);
    if dy.abs() < 1e-9 {
        return (hem.0, hem.1 - h);
    }
    (hem.0 + dx * h / dy, hem.1 - h)
}

/// 身頃の輪郭（時計回り: 左の脇の裾 → 左の袖ぐり → 肩 → 衿ぐり → 右 → 裾）。`hx` は裾を下げる量。
fn body_outline(h: &Half, role: Role, hx: f64, dx: f64) -> Vec<Path> {
    let low = if hx > 0.0 {
        let up = h.hip.unwrap_or(h.waist);
        hem_corner(up, h.hem, hx)
    } else {
        h.hem
    };
    let mut out = Vec::new();
    // 左の脇（下から上）
    match h.hip {
        Some(hp) => {
            out.push(poly(role, &[mir(low), mir(hp)], dx));
            out.push(spl(role, &[mir(hp), mir(h.waist), mir(h.armpit)], dx));
        }
        None => out.push(spl(role, &[mir(low), mir(h.waist), mir(h.armpit)], dx)),
    }
    out.push(spl(
        role,
        &[mir(h.armpit), mir(h.under), mir(h.cross), mir(h.sp)],
        dx,
    ));
    out.push(poly(role, &[mir(h.sp), mir(h.snp)], dx));
    out.push(spl(
        role,
        &[mir(h.snp), mir(h.neck_mid), h.center_top, h.neck_mid, h.snp],
        dx,
    ));
    out.push(poly(role, &[h.snp, h.sp], dx));
    out.push(spl(role, &[h.sp, h.cross, h.under, h.armpit], dx));
    match h.hip {
        Some(hp) => {
            out.push(spl(role, &[h.armpit, h.waist, hp], dx));
            out.push(poly(role, &[hp, low], dx));
        }
        None => out.push(spl(role, &[h.armpit, h.waist, low], dx)),
    }
    out.push(poly(role, &[low, mir(low)], dx));
    out
}

/// 折れ線の、始めから長さ `d` の点と、その点での向き（単位ベクトル）。
fn at_len(pts: &[P], d: f64) -> (P, P) {
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if acc + l >= d && l > 0.0 {
            let t = (d - acc) / l;
            let p = (
                w[0].0 + t * (w[1].0 - w[0].0),
                w[0].1 + t * (w[1].1 - w[0].1),
            );
            return (p, ((w[1].0 - w[0].0) / l, (w[1].1 - w[0].1) / l));
        }
        acc += l;
    }
    let n = pts.len();
    let (a, b) = (pts[n.saturating_sub(2)], pts[n - 1]);
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
    (b, ((b.0 - a.0) / l, (b.1 - a.1) / l))
}

/// 曲線の上の長さ `d` の所に、`toward` の側へ 5 mm の合印。`double` なら 6 mm 離して 2 本。
fn notches_on(pts: &[P], d: f64, toward: P, double: bool, dx: f64) -> Vec<Path> {
    let ds: Vec<f64> = if double {
        vec![d - 3.0, d + 3.0]
    } else {
        vec![d]
    };
    ds.into_iter()
        .map(|d| {
            let (p, t) = at_len(pts, d);
            let mut n = (-t.1, t.0);
            if (toward.0 - p.0) * n.0 + (toward.1 - p.1) * n.1 < 0.0 {
                n = (-n.0, -n.1);
            }
            poly(Role::Notch, &[p, (p.0 + 5.0 * n.0, p.1 + 5.0 * n.1)], dx)
        })
        .collect()
}

fn spline_len(pts: &[P]) -> f64 {
    geom::length(&geom::spline_points(pts, geom::PER))
}

/// 袖ぐり（脇 → 肩先）と衿ぐり（右半分、中心 → 首の横）の長さ。
fn half_lengths(h: &Half) -> (f64, f64) {
    let arm = spline_len(&[h.sp, h.cross, h.under, h.armpit]);
    let neck_pts = geom::spline_points(
        &[mir(h.snp), mir(h.neck_mid), h.center_top, h.neck_mid, h.snp],
        geom::PER,
    );
    (arm, geom::length(&neck_pts) / 2.0)
}

/// 値を確かめる。
pub fn validate_tee(m: &TeeMeasurements) -> Result<(), Fail> {
    let ranges: [(&str, f64, f64, f64, &str); 17] = [
        ("bust", m.bust, 600.0, 1500.0, "バストは 60〜150 cm"),
        ("hip", m.hip, 600.0, 1600.0, "ヒップは 60〜160 cm"),
        (
            "back_length",
            m.back_length,
            300.0,
            500.0,
            "背丈は 30〜50 cm",
        ),
        (
            "shoulder_width",
            m.shoulder_width,
            280.0,
            500.0,
            "肩幅は 28〜50 cm",
        ),
        ("neck", m.neck, 280.0, 500.0, "首回りは 28〜50 cm"),
        (
            "bust_ease",
            m.bust_ease,
            -40.0,
            150.0,
            "バストのゆとりは −4〜15 cm",
        ),
        (
            "hip_ease",
            m.hip_ease,
            -40.0,
            150.0,
            "ヒップのゆとりは −4〜15 cm",
        ),
        (
            "seam_allowance",
            m.seam_allowance,
            5.0,
            20.0,
            "縫い代は 0.5〜2 cm",
        ),
        (
            "below_waist",
            m.below_waist,
            100.0,
            500.0,
            "ウエストから裾までの丈は 10〜50 cm",
        ),
        (
            "neck_drop",
            m.neck_drop,
            0.0,
            120.0,
            "前の衿ぐりを下げる量は 0〜12 cm",
        ),
        (
            "neck_widen",
            m.neck_widen,
            0.0,
            40.0,
            "衿ぐりを広げる量は 0〜4 cm",
        ),
        (
            "armhole_drop",
            m.armhole_drop,
            0.0,
            60.0,
            "袖ぐりを下げる量は 0〜6 cm",
        ),
        (
            "sleeve_length",
            m.sleeve_length,
            120.0,
            650.0,
            "袖丈は 12〜65 cm",
        ),
        (
            "cuff_width",
            m.cuff_width,
            160.0,
            450.0,
            "袖口の一周は 16〜45 cm",
        ),
        ("rib_width", m.rib_width, 10.0, 40.0, "リブの幅は 1〜4 cm"),
        (
            "rib_ratio",
            m.rib_ratio,
            0.7,
            1.0,
            "リブの長さの比は 0.7〜1.0",
        ),
        (
            "hem",
            m.hem,
            m.seam_allowance,
            50.0,
            "裾・袖口の折り代は縫い代〜5 cm",
        ),
    ];
    for (f, v, lo, hi, msg) in ranges {
        if !v.is_finite() || v < lo || v > hi {
            return Err(fail(f, format!("{msg}にしてください")));
        }
    }
    let h = half(m, true);
    if h.armpit.1 < 60.0 {
        return Err(fail(
            "back_length",
            "背丈がバストに比べて短すぎます（袖ぐりがウエストに近すぎます）",
        ));
    }
    if q(m) < h.sp.0 + 10.0 {
        return Err(fail(
            "shoulder_width",
            "バストに比べて肩幅が広すぎます（袖ぐりの形が作れません）。肩幅を狭くするかゆとりを足してください",
        ));
    }
    if h.sp.0 - h.snp.0 < 60.0 {
        return Err(fail(
            "shoulder_width",
            "肩線が短すぎます（肩幅を広くするか首回り・衿ぐりの広げを小さく）",
        ));
    }
    if h.center_top.1 < h.armpit.1 + 40.0 {
        return Err(fail(
            "neck_drop",
            "前の衿ぐりが深すぎます（袖ぐりの底より 4 cm 以上上にしてください）",
        ));
    }
    Ok(())
}

/// 作れるが気を付けたい値。
pub fn warnings_tee(m: &TeeMeasurements) -> Vec<Fail> {
    let mut w = Vec::new();
    if m.bust_ease < 0.0 {
        w.push(fail(
            "bust_ease",
            "ゆとりがマイナスです。伸びが 30% 以上ある生地のときだけにしてください",
        ));
    }
    if m.rib_ratio > 0.9 || (m.rib_width > 30.0 && m.rib_ratio > 0.8) {
        w.push(fail("rib_ratio", "リブが長めです。伸びの少ないリブや幅の広いリブでは衿ぐりが浮くことがあります（0.8 前後が目安）"));
    }
    let (_, nf) = half_lengths(&half(m, true));
    let (_, nb) = half_lengths(&half(m, false));
    let nl = 2.0 * (nf + nb);
    if nl * 1.3 < 560.0 {
        w.push(fail(
            "neck",
            "衿ぐりが小さめで頭が通りにくいかもしれません（衿ぐりを広げるか下げてください）",
        ));
    }
    w
}

/// 寸法のまとめ（画面の表示とテスト用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeeInfo {
    pub armhole_front: f64,
    pub armhole_back: f64,
    pub cap_front: f64,
    pub cap_back: f64,
    pub cap_height: f64,
    pub neckline: f64,
    pub rib_length: f64,
}

/// 袖山の 7 点（後ろの袖下 → 頂点 → 前の袖下）。
fn cap_points(wb: f64, wf: f64, ch: f64, l: f64) -> [P; 7] {
    let top = (0.0, l);
    let b = (-wb, l - ch);
    let f = (wf, l - ch);
    let on = |a: P, z: P, t: f64, bulge: f64| {
        let (dx, dy) = (z.0 - a.0, z.1 - a.1);
        let len = dx.hypot(dy).max(1e-9);
        // 弦の外側（上側）への法線
        let mut n = (-dy / len, dx / len);
        if n.1 < 0.0 {
            n = (-n.0, -n.1);
        }
        (a.0 + t * dx + bulge * n.0, a.1 + t * dy + bulge * n.1)
    };
    [
        b,
        on(b, top, 0.3, -3.0),
        on(b, top, 0.72, 10.0),
        top,
        on(f, top, 0.72, 12.0),
        on(f, top, 0.3, -5.0),
        f,
    ]
}

/// 袖山の曲線の、後ろ半分と前半分の長さ。
fn cap_halves(c: &[P; 7]) -> (f64, f64) {
    let pts = geom::spline_points(c, geom::PER);
    let top_i = 3 * geom::PER;
    (geom::length(&pts[..=top_i]), geom::length(&pts[top_i..]))
}

/// 袖幅（半分）を、袖山の半分の長さが `target` になるよう二分法で合わせる。
fn solve_width(target: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (5.0, target);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// T シャツの型紙: 前身頃、後ろ身頃、袖、衿ぐりのリブ。
pub fn tee_pieces(m: &TeeMeasurements) -> Result<(Vec<Piece>, TeeInfo), Fail> {
    validate_tee(m)?;
    let hf = half(m, true);
    let hb = half(m, false);
    let (ahf, nf) = half_lengths(&hf);
    let (ahb, nb) = half_lengths(&hb);
    let hx = m.hem - m.seam_allowance;
    let width = hf.hem.0.max(hf.armpit.0).max(hf.hip.map_or(0.0, |p| p.0));
    let mut pieces = Vec::new();
    for (front, h, dx) in [(true, &hf, 0.0), (false, &hb, 2.0 * width + 100.0)] {
        let mut paths = body_outline(h, Role::Stitch, 0.0, dx);
        paths.extend(body_outline(h, Role::AllowanceBase, hx, dx));
        // 地の目線（中心）
        paths.push(poly(
            Role::Grain,
            &[(0.0, -m.below_waist + 40.0), (0.0, h.armpit.1)],
            dx,
        ));
        // ウエストの合印（両脇）
        for s in [1.0, -1.0] {
            paths.push(poly(
                Role::Notch,
                &[(s * h.waist.0, 0.0), (s * (h.waist.0 - 5.0), 0.0)],
                dx,
            ));
        }
        // 衿ぐりの中心の印
        paths.push(poly(
            Role::Notch,
            &[h.center_top, (0.0, h.center_top.1 - 5.0)],
            dx,
        ));
        // 袖ぐりの合印（前 1 本、後ろ 2 本）: 脇から袖ぐりの長さの NOTCH_AT
        let arm = geom::spline_points(&[h.armpit, h.under, h.cross, h.sp], geom::PER);
        let ah = geom::length(&arm);
        let inner = (0.0, h.armpit.1);
        for s in [1.0, -1.0] {
            let a: Vec<P> = arm.iter().map(|p| (s * p.0, p.1)).collect();
            paths.extend(notches_on(&a, NOTCH_AT * ah, inner, !front, dx));
        }
        let (en, ja, name) = if front {
            ("FRONT", "前身頃", "FrontTee")
        } else {
            ("BACK", "後ろ身頃", "BackTee")
        };
        pieces.push(Piece {
            name: name.into(),
            paths,
            labels: vec![Label {
                at: ptp((0.0, h.armpit.1 * 0.45), dx + 30.0),
                text_en: en.into(),
                text_ja: ja.into(),
                height: 8.0,
            }],
            outside: (dx, h.snp.1 + 200.0),
        });
    }

    // 袖
    let ch = TEE_CAP_RATIO * (ahf + ahb);
    let l = m.sleeve_length;
    if l - ch < 30.0 {
        return Err(fail(
            "sleeve_length",
            format!(
                "袖丈が短すぎます（袖山の高さ {:.1} cm + 3 cm 以上にしてください）",
                ch / 10.0
            ),
        ));
    }
    let (mut wb, mut wf) = (ahb * 0.9, ahf * 0.9);
    for _ in 0..6 {
        wb = solve_width(ahb, |w| cap_halves(&cap_points(w, wf, ch, l)).0);
        wf = solve_width(ahf, |w| cap_halves(&cap_points(wb, w, ch, l)).1);
    }
    let cap = cap_points(wb, wf, ch, l);
    let (cb, cf) = cap_halves(&cap);
    let half_cuff = m.cuff_width / 2.0;
    if half_cuff > wb.min(wf) - 5.0 {
        return Err(fail(
            "cuff_width",
            format!(
                "袖口が袖幅より広くなります（袖口の一周は {:.1} cm 以下にしてください）",
                2.0 * (wb.min(wf) - 5.0) / 10.0
            ),
        ));
    }
    let sx = pieces_right(width) + wb + 100.0;
    let shift = -m.below_waist;
    let s = |p: P| (p.0, p.1 + shift);
    let (bu, fu) = (s(cap[0]), s(cap[6]));
    let (bh, fh) = (s((-half_cuff, 0.0)), s((half_cuff, 0.0)));
    let capv: Vec<P> = cap.iter().map(|&p| s(p)).collect();
    let sleeve_outline = |role: Role, hx: f64| {
        let (bl, fl) = if hx > 0.0 {
            (hem_corner(bu, bh, hx), hem_corner(fu, fh, hx))
        } else {
            (bh, fh)
        };
        let mut v = vec![
            poly(role, &[bl, bu], sx),
            spl(role, &capv, sx),
            poly(role, &[fu, fl], sx),
        ];
        v.push(poly(role, &[fl, bl], sx));
        v
    };
    let mut paths = sleeve_outline(Role::Stitch, 0.0);
    paths.extend(sleeve_outline(Role::AllowanceBase, hx));
    paths.push(poly(Role::Grain, &[s((0.0, 40.0)), s((0.0, l - ch))], sx));
    // 袖山の頂点の合印と、袖下から測った袖ぐりの合印
    let top = s(cap[3]);
    paths.push(poly(Role::Notch, &[top, (top.0, top.1 - 5.0)], sx));
    let capp = geom::spline_points(&capv, geom::PER);
    let top_i = 3 * geom::PER;
    let inner = s((0.0, l - ch - 20.0));
    paths.extend(notches_on(&capp[..=top_i], NOTCH_AT * ahb, inner, true, sx));
    let front_half: Vec<P> = capp[top_i..].iter().rev().cloned().collect();
    paths.extend(notches_on(&front_half, NOTCH_AT * ahf, inner, false, sx));
    pieces.push(Piece {
        name: "TeeSleeve".into(),
        paths,
        labels: vec![Label {
            at: ptp(s((0.0, (l - ch) * 0.55)), sx),
            text_en: "SLEEVE".into(),
            text_ja: "袖（右が前）".into(),
            height: 8.0,
        }],
        outside: (sx, l + shift + 200.0),
    });

    // 衿ぐりのリブ
    let nl = 2.0 * (nf + nb);
    let rl = nl * m.rib_ratio;
    let rw = 2.0 * m.rib_width;
    let y0 = -m.below_waist - m.hem - 2.0 * m.seam_allowance - 60.0 - rw;
    let x0 = -width;
    let r = |x: f64, y: f64| (x0 + x, y0 + y);
    let rect = [r(0.0, 0.0), r(0.0, rw), r(rl, rw), r(rl, 0.0), r(0.0, 0.0)];
    let mut paths = vec![
        poly(Role::Stitch, &rect, 0.0),
        poly(Role::AllowanceBase, &rect, 0.0),
    ];
    paths.push(poly(
        Role::Grain,
        &[r(rl * 0.1, rw * 0.2), r(rl * 0.1, rw * 0.8)],
        0.0,
    ));
    // 折り山（両端の中央）と、衿ぐりに合わせる四つ割りの印（両方の端）
    paths.push(poly(
        Role::Notch,
        &[r(0.0, rw / 2.0), r(5.0, rw / 2.0)],
        0.0,
    ));
    paths.push(poly(
        Role::Notch,
        &[r(rl, rw / 2.0), r(rl - 5.0, rw / 2.0)],
        0.0,
    ));
    for k in [0.25, 0.5, 0.75] {
        paths.push(poly(Role::Notch, &[r(rl * k, 0.0), r(rl * k, 5.0)], 0.0));
        paths.push(poly(
            Role::Notch,
            &[r(rl * k, rw), r(rl * k, rw - 5.0)],
            0.0,
        ));
    }
    pieces.push(Piece {
        name: "NeckRib".into(),
        paths,
        labels: vec![Label {
            at: ptp(r(rl / 2.0, rw / 2.0 + 3.0), 0.0),
            text_en: "NECK RIB".into(),
            text_ja: "衿ぐりのリブ（二つ折りの輪）".into(),
            height: 6.0,
        }],
        outside: (x0 + rl / 2.0, y0 - 100.0),
    });
    Ok((
        pieces,
        TeeInfo {
            armhole_front: ahf,
            armhole_back: ahb,
            cap_front: cf,
            cap_back: cb,
            cap_height: ch,
            neckline: nl,
            rib_length: rl,
        },
    ))
}

/// 後ろ身頃の右端の x。
fn pieces_right(width: f64) -> f64 {
    2.0 * width + 100.0 + width
}

#[cfg(test)]
#[path = "tee_tests.rs"]
mod tests;
