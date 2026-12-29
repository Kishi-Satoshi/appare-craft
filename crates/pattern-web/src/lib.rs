//! ブラウザ版の入口。`call` に JSON の依頼を渡すと JSON の答えを返す（wasm32 では `extern "C"` で出す）。
//!
//! 依頼の `op`:
//! - `meta`: アイテム、採寸項目（名前、日本語名、既定値 mm）、号数の表。
//! - `draft`: アイテムと採寸値（mm）から型紙の制御点。袖と衿は長さを合わせ込む。
//! - `render`: 制御点（点の編集を足したもの）から、仕上がり線・裁ち線などの折れ線。
//! - `pdf`: 折れ線から実寸の A4 分割 PDF（base64）。
//! - `dxf`: 折れ線から DXF（LINE、層は CUT / STITCH / DART / GRAIN / NOTCH / LABEL）。
//! - `marker`: 裁ち線と地の目線から一枚裁ちの配置と用尺、マーキング PDF（base64）。
//!
//! 失敗は `{"ok": false, "field": 項目名, "reason": 理由}`。

use pattern_core::dxf::{Ent, Layer, Text, write_dxf};
use pattern_core::facing::{
    armhole_facings, facing_points, facings_overlap_on_shoulder, neck_facings,
};
use pattern_core::flare::{FlareMeasurements, flare_skirt, warnings_flare};
use pattern_core::gather::{GatherMeasurements, gather_skirt, warnings_gather};
use pattern_core::geom::{self, P};
use pattern_core::marker::{self, MarkerPiece};
use pattern_core::outline;
use pattern_core::pdf::{
    Img, Lettering, Paper, PdfText, single_pdf_lettered, tiled_pdf_lettered, ui_texts_ja,
};
/// PDF ののりしろの上限（mm）。
const PDF_OVERLAP_MAX: f64 = 20.0;
use pattern_core::pleat::{PleatMeasurements, pleat_skirt, warnings_pleat, zip_length};
use pattern_core::pocket::{ROUND_R, placement_marks, pocket_piece, round_bottom, validate_pocket};
use pattern_core::{
    ALineOptions, BodiceMeasurements, CollarOptions, Curve, Expr, Label, PantsMeasurements, Path,
    Piece, Pt, Role, SkirtMeasurements, SleeveOptions, a_line_skirt, cap_adjust_secant,
    cap_adjust_step, collar_adjust_secant, collar_adjust_step, collar_piece, collar_sizes, pants,
    sleeve_piece, tight_skirt, validate_a_line, validate_bodice, validate_collar, validate_pants,
    validate_sleeve, warnings, warnings_bodice, warnings_collar, warnings_pants,
};
use serde_json::{Value, json};

type Res = Result<Value, (String, String)>;

fn fail(field: &str, reason: impl Into<String>) -> (String, String) {
    (field.to_string(), reason.into())
}

/// アイテムの一覧（id、日本語名）。
const GARMENTS: [(&str, &str); 33] = [
    ("tight", "タイトスカート"),
    ("aline", "Aラインスカート"),
    ("flare", "フレアスカート（円形・半円）"),
    ("gather", "ギャザースカート（ティアード）"),
    ("pleat", "プリーツスカート（車ひだ）"),
    ("bodice", "身頃原型"),
    ("bodice_sleeve", "身頃原型＋袖"),
    ("bodice_sleeve_collar", "身頃原型＋袖＋衿"),
    ("bodice_sleeve_flat", "身頃原型＋袖＋フラットカラー"),
    ("bodice_sleeve_shirt", "身頃原型＋袖＋シャツカラー"),
    ("pants", "ストレートパンツ"),
    ("dress", "ワンピース（身頃＋袖＋ギャザースカート）"),
    ("tee", "Tシャツ・カットソー（ニット）"),
    ("jacket", "ジャケット"),
    ("coat", "コート"),
    ("vest", "ベスト"),
    ("hoodie", "パーカー"),
    ("jogger", "ジョガーパンツ（ニット）"),
    ("cardigan", "カーディガン（ニット）"),
    ("salopette", "サロペットスカート"),
    ("sweat", "トレーナー（ニット・ラグラン袖）"),
    ("wrap", "巻きスカート（ラップ）"),
    ("camisole", "キャミソール・スリップドレス"),
    ("french", "フレンチスリーブのトップス・チュニック"),
    ("apron", "エプロン"),
    ("smock", "スモック（ラグラン袖・衿ぐりゴム）"),
    ("leggings", "レギンス・スパッツ（ニット）"),
    ("hat", "帽子（バケットハット）"),
    ("bloomers", "かぼちゃパンツ・ブルマ（ベビー・子ども）"),
    ("stai", "スタイ・よだれかけ（ベビー）"),
    ("tulip", "帽子（6 枚はぎのチューリップハット）"),
    ("babyvest", "ベビーベスト（袖なし・前あき。ベビー・子ども）"),
    ("babyhat", "ベビーの帽子（6 枚はぎのチューリップハット）"),
];

/// 依頼を処理して JSON 文字列を返す。
pub fn handle(req: &str) -> String {
    let out = match serde_json::from_str::<Value>(req) {
        Err(e) => Err(fail("", format!("JSON を読めません: {e}"))),
        Ok(v) => match v["op"].as_str().unwrap_or("") {
            "meta" => Ok(meta()),
            "draft" => draft(&v),
            "render" => render(&v),
            "sample" => sample_op(&v),
            "pdf" => pdf(&v),
            "pdf_texts" => pdf_texts(&v),
            "dxf" => dxf(&v),
            "marker" => marker_op(&v),
            op => Err(fail("op", format!("知らない op です: {op}"))),
        },
    };
    match out {
        Ok(mut v) => {
            v["ok"] = json!(true);
            let warnings = v.get_mut("warnings").and_then(Value::as_array_mut);
            for w in warnings.into_iter().flatten() {
                if let Some(r) = w["reason"].as_str().map(cm_text) {
                    w["reason"] = json!(r);
                }
            }
            v.to_string()
        }
        Err((field, reason)) => {
            json!({"ok": false, "field": field, "reason": cm_text(&reason)}).to_string()
        }
    }
}

/// エラー・注意の文の「数 mm」を「数 cm」に書き直す（画面の欄はどれも cm。仮の決め V-13）。
/// pattern-core の古い製図（スカート・身頃・袖・衿・パンツ）は SolidCraft プラグインと文を共有していて mm で書くので、
/// ブラウザへ返す出口で直す。「A〜B mm」は両方、式の「(-20) mm」は「−2 cm」に。cm は小数 2 桁（0.1 mm）まで。
fn cm_text(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    // 数の文字の並び c[a..b] を 1/10 にした文字
    let tenth = |a: usize, b: usize| -> Option<String> {
        let v: f64 = c[a..b].iter().collect::<String>().parse().ok()?;
        let t = format!("{:.2}", v / 10.0);
        Some(t.trim_end_matches('0').trim_end_matches('.').to_string())
    };
    // b の手前で終わる数の始まり
    let number = |b: usize| -> Option<usize> {
        let mut a = b;
        while a > 0 && (c[a - 1].is_ascii_digit() || c[a - 1] == '.') {
            a -= 1;
        }
        (a < b && c[a].is_ascii_digit() && c[b - 1].is_ascii_digit()).then_some(a)
    };
    // (始まり, 終わり, 置きかえる文字)。うしろから集める
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for i in 1..c.len().saturating_sub(1) {
        let unit = c[i] == 'm'
            && c[i + 1] == 'm'
            && !c.get(i + 2).is_some_and(char::is_ascii_alphanumeric);
        if !unit {
            continue;
        }
        let end = if c[i - 1] == ' ' { i - 1 } else { i };
        // 負の数は式の書き方で括弧に入っている
        let paren = end >= 4 && c[end - 1] == ')';
        let stop = if paren { end - 1 } else { end };
        let Some(a) = number(stop) else { continue };
        let Some(t) = tenth(a, stop) else { continue };
        let mut found = vec![(i, i + 2, "cm".to_string())];
        if paren {
            if a < 2 || c[a - 1] != '-' || c[a - 2] != '(' {
                continue;
            }
            found.push((a - 2, end, format!("−{t}")));
        } else {
            found.push((a, stop, t));
            // 「A〜B mm」の A（符号は数の外）
            if a > 0
                && c[a - 1] == '〜'
                && let Some(a0) = number(a - 1)
                && let Some(t0) = tenth(a0, a - 1)
            {
                found.push((a0, a - 1, t0));
            }
        }
        edits.extend(found);
    }
    if edits.is_empty() {
        return s.to_string();
    }
    edits.sort_by_key(|e| e.0);
    let (mut out, mut at) = (String::new(), 0);
    for (a, b, t) in edits {
        out.extend(&c[at..a]);
        out.push_str(&t);
        at = b;
    }
    out.extend(&c[at..]);
    out
}

/// パッチポケットを付けられるアイテム。
/// 身頃のあるアイテム（胸ポケットを付けられる）。
const BODICE_ITEMS: [&str; 8] = [
    "jacket",
    "coat",
    "bodice",
    "bodice_sleeve",
    "bodice_sleeve_collar",
    "bodice_sleeve_flat",
    "bodice_sleeve_shirt",
    "dress",
];
/// 折り返したラペルが胸ポケットにかぶってよい幅（ポケット幅に対する割合、仮の決め J-45）。これを超えると警告。
const CHEST_LAPEL_COVER: f64 = 0.5;
/// 胸ポケットの幅と深さ（mm、仮の決め）。
const CHEST_POCKET: (f64, f64) = (100.0, 100.0);

/// 胸の箱ポケット（ジャケット、仮の決め J-51）: 口布の出来上がりの高さ（mm）。胸ポケットと同じ倍率で小さくなる。
const CHEST_WELT_H: f64 = 25.0;
/// 胸の箱ポケットの口の線（口布の下の辺）のまん中の高さ: 胸の線から上へ（mm、J-51）。
const CHEST_WELT_UP: f64 = 50.0;
/// 胸の箱ポケットの口の傾き（J-51）: 幅 1 に対して袖ぐりの側が上がる割合（幅 10 cm で 1 cm）。
const CHEST_WELT_SLOPE: f64 = 0.1;
/// 胸の箱ポケットの袋布（J-52）: 幅は口の両側へこれだけ広く（mm）。
const CHEST_WELT_BAG_SIDE: f64 = 10.0;
/// 胸の箱ポケットの袋布の深さ（口の線の前中心の側の端から底まで、mm、J-52）。胸ポケットと同じ倍率で小さくなる。
const CHEST_WELT_BAG_DEPTH: f64 = 110.0;

/// 胸ポケットの倍率（仮の決め B-26）: 胸囲 770 mm（婦人 5 号）以上は 1、小さいと比例して小さく、大きさが 5 mm 単位になるよう丸める。
fn chest_pocket_scale(bust: f64) -> f64 {
    ((CHEST_POCKET.0 * (bust / 770.0).min(1.0) / 5.0).round() * 5.0) / CHEST_POCKET.0
}
const POCKET_ITEMS: [&str; 8] = [
    "tight", "aline", "gather", "pants", "dress", "flare", "jacket", "coat",
];

/// ジャケットの作り（身頃原型＋袖に、前あき・裏地・ベンツ・2 枚袖・テーラードカラーなど）を使うアイテム。
/// コート（仮の決め C-01）はジャケットと同じ作りで、既定と一部の決まり（丈の範囲・腰のポケットの高さ・ベンツの上限）だけが違う
fn jacket_like(id: &str) -> bool {
    id == "jacket" || id == "coat"
}
/// ベスト（仮の決め W-01）: ジャケットの作りのうち、前あき・見返し・裏地・芯を使う袖なし・衿なしのアイテム。
/// 袖・衿・ベンツ・肩パッド・腰のパッチポケットの欄は出さない（送られても読まない）
fn is_vest(id: &str) -> bool {
    id == "vest"
}
/// ベストの既定（仮の決め W-02〜W-09）: 身頃原型（袖なし）の欄のうち、ゆとり・丈・袖ぐり・前あき・見返しをベストの値にし、
/// とがり・裏地・腰の箱ポケットを足したもの。meta の既定に出し、draft では送られなかった欄にだけ当てる
const VEST_DEFAULTS: [(&str, f64); 15] = [
    ("bust_ease", 100.0),
    ("waist_ease", 60.0),
    ("hip_ease", 60.0),
    ("below_waist", 100.0),
    ("vest_point", pattern_core::vest::POINT),
    ("vest_v", pattern_core::vest::V_HEIGHT),
    ("armhole_raise", -20.0),
    ("shoulder_narrow", 20.0),
    ("front_extension", 15.0),
    ("buttons", 5.0),
    ("facing_width", 40.0),
    ("lining", 1.0),
    ("vest_back_lining", 1.0),
    ("vest_belt", 0.0),
    ("vest_welt", 1.0),
];
/// 紳士のベストの号の値（mm、仮の決め W-11）: 胸囲のゆとり、ウエストから下の丈
const MEN_VEST_EASE: f64 = 100.0;
const MEN_VEST_BELOW: f64 = 110.0;
/// 紳士のベストの V あき止まりの高さ（ウエストの線から上へ、mm。仮の決め W-14。背丈が長いので婦人より高い）
const MEN_VEST_V: f64 = 140.0;
/// ベストの腰の箱ポケット（仮の決め W-09）: 口布の幅と出来上がりの高さ、口の傾き（幅 1 に対して脇の側が上がる割合）、
/// 袋布の口の両側の広さと深さ（mm）。胸ポケットと同じ倍率（B-26）で小さくなる
const VEST_WELT: (f64, f64) = (110.0, 20.0);
const VEST_WELT_SLOPE: f64 = 0.1;
const VEST_WELT_BAG: (f64, f64) = (10.0, 70.0);
/// ベストの腰の箱ポケットの口の線のまん中の高さ（ウエストから上へ、mm）と、口の端から前端のボタン・脇の縫い目までの空き（mm、W-09）
const VEST_WELT_UP: f64 = 10.0;
const VEST_WELT_GAP: f64 = 20.0;

/// 送られなかった欄にベストの既定を足した値。
fn with_vest_defaults(values: &Value) -> Value {
    let mut v = if values.is_object() {
        values.clone()
    } else {
        json!({})
    };
    for &(k, d) in VEST_DEFAULTS.iter() {
        if v.get(k).is_none() {
            v[k] = json!(d);
        }
    }
    v
}

/// ポケット深さの既定（mm）。幅の既定は 0（作らない）。
const POCKET_DEPTH: f64 = 150.0;
/// 前あきがあるとき、パッチポケットの前中心側の端は前立てのステッチから 10 mm 以上離す（仮の決め B-35）。
const FLY_POCKET_GAP: f64 = 10.0;
/// ずらしたポケットの端から脇の縫い目まで（mm）。
const POCKET_SIDE_MIN: f64 = 15.0;

/// 輪郭（閉じた折れ線）を高さ y で横切る区間（左端, 右端）。いちばん長い区間。
fn chord(poly: &[P], y: f64) -> Option<(f64, f64)> {
    let n = poly.len();
    let mut xs: Vec<f64> = (0..n)
        .filter_map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            ((a.1 > y) != (b.1 > y)).then(|| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
        })
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (c[0], c[1]))
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
}

/// 輪郭の、縦の線 x での上端。
fn top_at(poly: &[P], x: f64) -> Option<f64> {
    let n = poly.len();
    (0..n)
        .filter_map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            ((a.0 > x) != (b.0 > x)).then(|| a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1))
        })
        .max_by(f64::total_cmp)
}

fn inside(poly: &[P], q: P) -> bool {
    let n = poly.len();
    let mut c = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            c = !c;
        }
    }
    c
}

/// 前のパーツの実際の線から、ポケットの口の左端の位置を決める。収まらなければ None。
/// `centers` は弦（前中心 → 脇）に対する中心の割合。
fn pocket_spots(
    front: &Piece,
    w: f64,
    h: f64,
    centers: &[f64],
    crotch: bool,
    (chord_drop, drop): (f64, f64),
    (wrap, cf_min): (bool, f64),
) -> Option<Vec<P>> {
    let poly = geom::contour(front, Role::Stitch, geom::PER);
    let top = poly.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    let darts: Vec<P> = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Dart)
        .flat_map(geom::control_points)
        .collect();
    // 股上の線（前パンツのいちばん左の点の高さ）
    let yc = poly
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(f64::MIN, |q| q.1);
    // 弦はウエスト（ヨークがあればヨーク線）から drop 下の高さで取る
    let (l, r) = chord(&poly, top - chord_drop)?;
    // 巻きスカートの重なりは前中心（x = 0）より外なので、付け位置の幅は前中心から測る
    let l = if wrap { l.max(0.0) } else { l };
    let mut out = Vec::new();
    for &f in centers {
        let mut cx = l + f * (r - l);
        let mut x0 = cx - w / 2.0;
        let mouth_at = |cx: f64, x0: f64| -> Option<f64> {
            let mut mouth = top_at(&poly, cx)? - drop;
            for d in &darts {
                if d.0 > x0 - 15.0 && d.0 < x0 + w + 15.0 {
                    mouth = mouth.min(d.1 - 20.0);
                }
            }
            Some(mouth)
        };
        let mut mouth = mouth_at(cx, x0)?;
        // 前あき: 前中心は下へ行くほどポケットから離れるので、口の高さで前中心から cf_min 以上離す。
        // 足りなければ脇へずらす（脇の縫い目まで 15 mm は残す）
        if cf_min > 0.0 {
            let need = chord(&poly, mouth)?.0 + cf_min;
            if x0 < need {
                x0 = need;
                cx = x0 + w / 2.0;
                mouth = mouth_at(cx, x0)?;
                let side = |y: f64| chord(&poly, y).map(|c| c.1 - (x0 + w));
                if x0 < chord(&poly, mouth)?.0 + cf_min - 1e-6
                    || side(mouth)? < POCKET_SIDE_MIN
                    || side(mouth - h)? < POCKET_SIDE_MIN
                {
                    return None;
                }
            }
        }
        let m = 15.0;
        let pts = [
            (x0 + m, mouth - m),
            (x0 + w - m, mouth - m),
            (x0 + w - m, mouth - h + m),
            (x0 + m, mouth - h + m),
            (cx, mouth - m),
            (cx, mouth - h + m),
            (x0 + m, mouth - h / 2.0),
            (x0 + w - m, mouth - h / 2.0),
        ];
        if !pts.iter().all(|&q| inside(&poly, q)) {
            return None;
        }
        // ポケットの外側 15 mm にダーツの点が無いこと
        if darts.iter().any(|d| {
            d.0 > x0 - 15.0 && d.0 < x0 + w + 15.0 && d.1 < mouth + 15.0 && d.1 > mouth - h - 15.0
        }) {
            return None;
        }
        if crotch && mouth - h < yc {
            return None;
        }
        out.push((x0, mouth));
    }
    Some(out)
}

/// 輪郭（閉じた折れ線）を x で縦に横切る点のうち、いちばん低い y。
fn bottom_at(poly: &[P], x: f64) -> Option<f64> {
    let n = poly.len();
    (0..n)
        .filter_map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            ((a.0 > x) != (b.0 > x)).then(|| a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1))
        })
        .min_by(f64::total_cmp)
}

/// ジャケットの腰のポケット（仮の決め J-06）: 口はウエストから 6 cm 下、前中心から 2 cm 以上（ボタン穴の線は 1 cm まで）。
const JACKET_POCKET_DROP: f64 = 60.0;
const JACKET_POCKET_CF: f64 = 20.0;
/// 底から裾の出来上がり線まで（mm、J-06。スカートの 30 mm より少し近い）
const JACKET_POCKET_HEM: f64 = 25.0;

/// 腰のポケットの口の高さ（ウエストから下へ、mm）: ジャケット 6 cm（J-06）、コート 10 cm（C-09）。
/// 胸囲が婦人 5 号（77 cm）より小さい（子どもの号など）と、胸囲に比例して 5 mm 単位で上げる（仮の決め S-17。
/// 丈の短い子どものジャケットでも、口から裾までにポケットの深さが入るように）。胸囲がなければ（送られなければ）そのまま
fn hip_pocket_drop(id: &str, bust: f64) -> f64 {
    let drop = if id == "coat" {
        COAT_POCKET_DROP
    } else {
        JACKET_POCKET_DROP
    };
    if bust.is_finite() && bust > 0.0 && bust < 770.0 {
        round5(drop * bust / 770.0)
    } else {
        drop
    }
}

/// ダブルの前合わせの胸ポケット（J-58）: 前中心の側を空ける幅の元（mm。シングルの持ち出しの既定と同じ）。
const DB_CHEST_CLEAR: f64 = 20.0;

/// 子どもの衿とラペルの釣り合い（仮の決め S-21）: 肩幅が婦人 5 号（37 cm）より小さい（子どもの号など）と、
/// テーラードカラーの決まった長さ（衿腰・衿幅・刻み・衿先・剣衿の上げる分など）とダブルの前合わせの幅を肩幅に比例して小さくする。
/// 背丈が婦人の既定（38 cm）より短いと、ボタンの型のボタンの間隔を背丈に比例して狭くする。
/// 比例の下限は 0.65 倍（子ども 100 の少し下まで）。大人の号（肩幅 37 cm 以上・背丈 38 cm 以上）は変わらない
const KID_LAPEL_SHOULDER: f64 = 370.0;
const KID_LAPEL_BACK: f64 = 380.0;
const KID_LAPEL_MIN: f64 = 0.65;

/// 衿とラペルの倍率（S-21）: 肩幅 37 cm 以上（と、肩幅がないとき）は 1。
fn kid_lapel_scale(shoulder: f64) -> f64 {
    if shoulder.is_finite() && shoulder < KID_LAPEL_SHOULDER {
        (shoulder / KID_LAPEL_SHOULDER).max(KID_LAPEL_MIN)
    } else {
        1.0
    }
}

/// テーラードカラーの決まった長さ（S-21）: 大人は `lapel` の定数そのまま、子どもの肩幅では 1 mm 単位で小さく。
/// ピークドラペルの先の形（上げる分・衿先・刻みの位置）は大人の値のまま。
fn lapel_dims(shoulder: f64, peaked: bool) -> lapel::LapelDims {
    lapel::LapelDims::scaled(kid_lapel_scale(shoulder), peaked)
}

/// ボタンの型のボタンの間隔（S-21）: 大人は 10 cm、背丈が 38 cm より短いと背丈に比例して 5 mm 単位で狭く（100 で 6.5 cm）。
fn lapel_pitch(back_length: f64) -> f64 {
    if back_length.is_finite() && back_length < KID_LAPEL_BACK {
        round5(lapel::BUTTON_PITCH * (back_length / KID_LAPEL_BACK).max(KID_LAPEL_MIN))
    } else {
        lapel::BUTTON_PITCH
    }
}

/// ダブルの前合わせの幅（S-21）を肩幅に合わせる: `adult`（前端から外の列まで・内の列から見返しの線まで・
/// 胸ポケットの前中心の側の 2 cm）を、子どもの肩幅では比例して 5 mm 単位で小さく（100〜130 で 1.5 cm）。
fn db_len(adult: f64, shoulder: f64) -> f64 {
    let k = kid_lapel_scale(shoulder);
    if k == 1.0 { adult } else { round5(adult * k) }
}

/// ダブルの前合わせの持ち出し（S-21）: 大人は 6 cm、子どもの肩幅では比例して 5 mm 単位に切り下げる（100 で 4 cm、150 で 5.5 cm。
/// 内の列のボタンを受ける見返し幅がどの号も 5.5 cm で足り、100 の前身頃にも入る）。
fn db_extension(shoulder: f64) -> f64 {
    let k = kid_lapel_scale(shoulder);
    if k == 1.0 {
        lapel::DB_EXTENSION
    } else {
        (lapel::DB_EXTENSION * k / 5.0 + 1e-9).floor() * 5.0
    }
}

/// 値の中の肩幅（なければ NaN = 大人の値）。
fn shoulder_of(values: &Value) -> f64 {
    values
        .get("shoulder_width")
        .and_then(Value::as_f64)
        .unwrap_or(f64::NAN)
}

/// ジャケットの腰のポケットの付け位置 (口の左端 x0, 口の高さ, 口でのダーツの幅)。
/// 腰丈の魚形ダーツの下の脚にかぶせ（先はポケットの中に隠れる）、ダーツを縫ったあとの前中心〜脇の真ん中に置く。
/// 収まらなければ None
///
/// `cf_min`（ダブルの前合わせ、J-58）があれば、口の前中心の側の端を前中心からそれ以上離す
/// （真ん中の位置がそれより内なら、脇の側へ寄せる）。
#[cfg(test)]
fn jacket_pocket_spot(
    front: &Piece,
    w: f64,
    h: f64,
    cf_min: Option<f64>,
) -> Option<(f64, f64, f64)> {
    jacket_pocket_spot_at(front, w, h, cf_min, JACKET_POCKET_DROP)
}

/// 前身頃のダーツの線の、いちばん下の点（腰丈の魚形ダーツの下の先）と、いちばん脇の側の点。
fn front_dart_tip(front: &Piece) -> (Option<P>, Option<P>) {
    let dart: Vec<P> = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Dart)
        .flat_map(geom::control_points)
        .collect();
    (
        dart.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)),
        dart.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)),
    )
}

/// 高さ y での、前身頃のダーツの幅（下の先より下は 0）。
fn front_dart_width(front: &Piece) -> impl Fn(f64) -> f64 {
    let (tip, wide) = front_dart_tip(front);
    move |y: f64| match (tip, wide) {
        (Some(t), Some(m)) if y > t.1 && m.1 > t.1 => {
            2.0 * (m.0 - t.0) * ((y - t.1) / (m.1 - t.1)).min(1.0)
        }
        _ => 0.0,
    }
}

/// `jacket_pocket_spot` の、口の高さ（ウエストから下へ `drop`）を決められる形（コートは C-09）。
fn jacket_pocket_spot_at(
    front: &Piece,
    w: f64,
    h: f64,
    cf_min: Option<f64>,
    drop: f64,
) -> Option<(f64, f64, f64)> {
    let poly = geom::contour(front, Role::Stitch, geom::PER);
    let mouth = -drop;
    let tip = front_dart_tip(front).0;
    let dw = front_dart_width(front);
    let side = |y: f64| chord(&poly, y).map(|c| c.1);
    let x0 = (side(mouth)? - dw(mouth)) / 2.0 - w / 2.0;
    let x0 = cf_min.map_or(x0, |c| x0.max(c));
    if x0 < JACKET_POCKET_CF {
        return None;
    }
    for k in 0..=4 {
        let y = mouth - h * k as f64 / 4.0;
        if side(y)? - dw(y) - (x0 + w) < POCKET_SIDE_MIN {
            return None;
        }
    }
    for x in [x0, x0 + w / 2.0, x0 + w] {
        if mouth - h < bottom_at(&poly, x)? + JACKET_POCKET_HEM {
            return None;
        }
    }
    if let Some(t) = tip {
        // ダーツの下の先はポケットの中（底から 10 mm 以上）に隠れること
        if t.1 < mouth - h + 10.0 && t.1 > mouth - h - 15.0 {
            return None;
        }
    }
    Some((x0, mouth, dw(mouth - 3.0)))
}

/// 腰のポケットのフラップ（仮の決め J-63・J-64）: 両端はポケットの口の端から 3 mm 外。大きさの倍率は
/// ポケット幅 ÷ 13 cm（0.8〜1.2 倍。高さ 5.5 cm・山の深さ 1.5 cm・付け線は口から 1.5 cm 上が 1 倍）。
const HIP_FLAP_OUT: f64 = 3.0;
const HIP_FLAP_SCALE: (f64, f64, f64) = (130.0, 0.8, 1.2);
/// 腰のポケットのフラップの端から脇の縫い目まで空ける長さ（mm、J-64。付け線の高さで、ダーツを縫ったあと）。
const HIP_FLAP_SIDE_MIN: f64 = 8.0;

/// 腰のポケットのフラップの倍率（J-63）。
fn hip_flap_scale(w: f64) -> f64 {
    (w / HIP_FLAP_SCALE.0).clamp(HIP_FLAP_SCALE.1, HIP_FLAP_SCALE.2)
}

/// フラップつきの腰のポケットの付け位置（J-64）: `jacket_pocket_spot_at` と同じ位置で、フラップの付け線
/// （口から 1.5 cm × 倍率 上）の高さでも、フラップの端（口の端から 3 mm 外）が脇の縫い目から 8 mm 以上離れること。
/// ダブルの前合わせでは、フラップの端が重なりの外になるように 3 mm 脇へ寄せる。
/// 返すのは (口の左端 x0, 口の高さ, 口でのダーツの幅, 付け線の高さ, 付け線でのダーツの幅)。
fn jacket_flap_spot_at(
    front: &Piece,
    w: f64,
    h: f64,
    cf_min: Option<f64>,
    drop: f64,
) -> Option<(f64, f64, f64, f64, f64)> {
    let (x0, mouth, dw) =
        jacket_pocket_spot_at(front, w, h, cf_min.map(|c| c + HIP_FLAP_OUT), drop)?;
    let fy = mouth + FLAP_ABOVE * hip_flap_scale(w);
    // 付け線はウエストより下（腰丈の魚形ダーツのいちばん広い所より下）にあること
    if fy > -5.0 {
        return None;
    }
    let poly = geom::contour(front, Role::Stitch, geom::PER);
    let dwf = front_dart_width(front)(fy);
    let side = chord(&poly, fy)?.1;
    (side - dwf - (x0 + w + HIP_FLAP_OUT) >= HIP_FLAP_SIDE_MIN).then_some((x0, mouth, dw, fy, dwf))
}

/// ポケットのパーツと、前のパーツに付け位置の印を足す。
fn add_pockets(
    id: &str,
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
    warns: &mut Vec<(String, String)>,
) -> Result<(), (String, String)> {
    let (mut w, mut h) = (0.0, POCKET_DEPTH);
    read_into(values, [("pocket_width", &mut w), ("pocket_depth", &mut h)]);
    validate_pocket(w, h)?;
    // 腰のポケットのフラップ（J-63）はジャケットとコートだけ。ほかのアイテムでは欄を読まない
    let mut fl = 0.0;
    if jacket_like(id) {
        read_into(values, [("hip_flap", &mut fl)]);
    }
    let flap = fl >= 0.5;
    if w == 0.0 {
        if flap {
            return Err(fail(
                "hip_flap",
                "フラップは腰のポケットと一緒に使ってください（「ポケット幅」を入れてください）",
            ));
        }
        return Ok(());
    }
    let (front_name, centers): (&str, &[f64]) = match id {
        "gather" => ("FrontTier1", &[0.25, 0.75]),
        // 前あきのワンピース（B-37）: 前スカートは半分。口は幅のまん中
        "dress" if pieces.iter().any(|p| p.name == "DressFrontSkirtHalf") => {
            ("DressFrontSkirtHalf", &[0.5])
        }
        "dress" => ("DressFrontSkirt", &[0.25, 0.75]),
        "pants" => ("FrontPants", &[0.55]),
        _ => ("FrontSkirt", &[0.55]),
    };
    if jacket_like(id) {
        let front = pieces.iter_mut().find(|p| p.name == "FrontBodice");
        // ダブルの前合わせ（J-58）: 口の端は重なり（前中心から持ち出しの幅）より脇の側に置く
        let cf_min = double_breasted(values).then_some(db_extension(shoulder_of(values)));
        // コート（C-09）は口を下げる
        let mut bust = f64::NAN;
        read_into(values, [("bust", &mut bust)]);
        let drop = hip_pocket_drop(id, bust);
        // フラップ（J-64）があれば、付け線の高さでも脇から離れる所を探す（付け線の高さと、そこでのダーツの幅も返す）
        let jacket_pocket_spot = |f: &Piece, w: f64, h: f64| {
            if flap {
                jacket_flap_spot_at(f, w, h, cf_min, drop)
                    .map(|(x0, mouth, dw, fy, dwf)| (x0, mouth, dw, Some((fy, dwf))))
            } else {
                jacket_pocket_spot_at(f, w, h, cf_min, drop)
                    .map(|(x0, mouth, dw)| (x0, mouth, dw, None))
            }
        };
        if let Some(front) = front {
            match jacket_pocket_spot(front, w, h) {
                Some((x0, mouth, dw, flap_line)) => {
                    let mut a = placement_marks(x0, mouth, w, h);
                    let b = placement_marks(x0 + dw, mouth, w, h);
                    a[1] = b[1].clone();
                    front.paths.extend(a);
                    if let Some((fy, dwf)) = flap_line {
                        // フラップの付け線: 両端（口の端の 3 mm 外。脇の側はダーツの幅だけ脇へ）に短い印
                        // （まん中はダーツにかかるので付けない。ポケットの印の後に足す）
                        for fx in [x0 - HIP_FLAP_OUT, x0 + w + HIP_FLAP_OUT + dwf] {
                            front.paths.push(Path {
                                role: Role::Notch,
                                curve: Curve::Polyline {
                                    pts: vec![
                                        Pt {
                                            x: Expr::mm(fx),
                                            y: Expr::mm(fy),
                                        },
                                        Pt {
                                            x: Expr::mm(fx),
                                            y: Expr::mm(fy - 6.0),
                                        },
                                    ],
                                    closed: false,
                                },
                            });
                        }
                    }
                }
                None => {
                    let mut d = ((h - 5.0) / 5.0).floor() * 5.0;
                    while d >= 80.0 && jacket_pocket_spot(front, w, d).is_none() {
                        d -= 5.0;
                    }
                    let mut x = ((w - 5.0) / 5.0).floor() * 5.0;
                    while x >= 80.0 && jacket_pocket_spot(front, x, h).is_none() {
                        x -= 5.0;
                    }
                    let hint = match (d >= 80.0, x >= 80.0) {
                        (true, true) => format!(
                            "。深さを {} cm 以下か、幅を {} cm 以下にすると収まります",
                            d / 10.0,
                            x / 10.0
                        ),
                        (true, false) => format!("。深さを {} cm 以下にすると収まります", d / 10.0),
                        (false, true) => format!("。幅を {} cm 以下にすると収まります", x / 10.0),
                        _ => "。幅か深さを小さくするか、丈を長くしてください".into(),
                    };
                    let what = if flap {
                        "腰のポケットとフラップ"
                    } else {
                        "腰のポケット"
                    };
                    warns.push(fail(
                        "pocket_width",
                        format!(
                            "{what}が前身頃に収まらないので、付け位置の印を付けていません{hint}"
                        ),
                    ));
                }
            }
        }
    } else if id == "flare" {
        flare_pocket_marks(values, w, h, pieces, warns);
    } else if let Some(front) = pieces.iter_mut().find(|p| p.name == front_name) {
        // ヨークがあれば、口はウエストから 120 mm 下（ヨーク線から少なくとも 30 mm 下）
        let mut yd = 0.0;
        if id == "tight" || id == "aline" {
            read_into(values, [("yoke_depth", &mut yd)]);
        }
        // ヒップ 840 mm 未満（子どもの号など）は、口の高さをヒップに比例して上げる（仮の決め B-28、B-27 と同じ倍率）
        let mut hip = 0.0;
        if matches!(id, "tight" | "aline" | "pants") {
            read_into(values, [("hip", &mut hip)]);
        }
        let k = if hip > 0.0 {
            (hip / 840.0).min(1.0)
        } else {
            1.0
        };
        let drop = (120.0 * k - yd).max(30.0);
        let mut ov = 0.0;
        if id == "aline" {
            read_into(values, [("wrap_overlap", &mut ov)]);
        }
        let mut fly = 0.0;
        if id == "pants" {
            read_into(values, [("front_fly", &mut fly)]);
        }
        let cf_min = if fly >= 0.5 {
            pattern_core::fly::FLY_STITCH + FLY_POCKET_GAP
        } else {
            0.0
        };
        let spots_w = |w: f64, h: f64, cf_min: f64| {
            pocket_spots(
                front,
                w,
                h,
                centers,
                id == "pants",
                (drop, drop),
                (ov != 0.0, cf_min),
            )
        };
        let spots = |h: f64| spots_w(w, h, cf_min);
        match spots(h) {
            Some(spots) => {
                for (x, y) in spots {
                    front.paths.extend(placement_marks(x, y, w, h));
                }
            }
            // 前あきがなければ収まる: 前あきのステッチに重なる。収まる幅を 5 mm ずつ探す（幅の最小 80 mm まで）
            None if cf_min > 0.0 && spots_w(w, h, 0.0).is_some() => {
                let mut x = ((w - 5.0) / 5.0).floor() * 5.0;
                while x >= 80.0 && spots_w(x, h, cf_min).is_none() {
                    x -= 5.0;
                }
                warns.push(fail(
                    "pocket_width",
                    if x >= 80.0 {
                        format!(
                            "ポケットが前あきのステッチに重なるので、付け位置の印を付けていません。幅を {} cm 以下にすると収まります",
                            x / 10.0
                        )
                    } else {
                        "ポケットが前あきのステッチに重なるので、付け位置の印を付けていません。幅を小さくするか、前あきを外してください".into()
                    },
                ))
            }
            None => {
                // 深さを 5 mm ずつ浅くして（深さの最小まで）収まる深さを探し、あれば注意に書く（前あきの決めは後で）
                let lo = 80.0; // 深さの最小（validate_pocket）
                let mut d = ((h - 5.0) / 5.0).floor() * 5.0;
                while d >= lo && spots_w(w, d, 0.0).is_none() {
                    d -= 5.0;
                }
                warns.push(fail(
                    "pocket_width",
                    if d >= lo {
                        format!(
                            "ポケットが前のパーツに収まらないので、付け位置の印を付けていません。この幅なら深さを {} cm 以下にすると収まります{}",
                            d / 10.0,
                            if spots_w(w, d, cf_min).is_none() {
                                "（前あきのステッチにも重なるので、幅も小さくしてください）"
                            } else {
                                ""
                            }
                        )
                    } else {
                        "ポケットが前のパーツに収まらないので、付け位置の印を付けていません。幅か深さを小さくしてください".into()
                    },
                ))
            }
        }
    }
    let low = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q| q.1)
        .fold(0.0, f64::min);
    let fold = (pattern_core::pocket::TOP_FOLD - seam).max(0.0);
    let pc = pocket_piece(w, h, seam, 0.0, low - seam - 150.0 - h - fold - seam);
    // 腰のポケットのフラップ（J-63）: ポケットのパーツの右に、底をそろえて置く（印が付かないときも作る）
    let fp = flap.then(|| {
        let r = geom::contour(&pc, Role::AllowanceBase, geom::PER)
            .iter()
            .map(|q| q.0)
            .fold(f64::MIN, f64::max);
        let y0 = geom::contour(&pc, Role::Stitch, geom::PER)
            .iter()
            .map(|q| q.1)
            .fold(f64::MAX, f64::min);
        let mut fp = flap_piece_scaled(
            w + 2.0 * HIP_FLAP_OUT,
            r + 100.0 + seam,
            y0,
            hip_flap_scale(w),
        );
        fp.name = "HipFlap".into();
        for l in &mut fp.labels {
            l.text_en = "HIP FLAP".into();
            l.text_ja = "腰のフラップ（4 枚、上が付け側）".into();
        }
        fp
    });
    pieces.push(pc);
    pieces.extend(fp);
    Ok(())
}

/// フレアスカートのパッチポケットの付け位置。扇の中心から放射状に、前中心と脇の真ん中の向きに置き、
/// 口はウエストの弧から 120 mm 外（着たときの下）で、その向きの線に直角。
fn flare_pocket_marks(
    values: &Value,
    w: f64,
    h: f64,
    pieces: &mut [Piece],
    warns: &mut Vec<(String, String)>,
) {
    let mut m = FlareMeasurements::default();
    read_into(values, m.fields_mut());
    read_into(values, [("bias_drop", &mut m.bias_drop)]);
    let Some(front) = pieces.iter_mut().find(|p| p.name == "FrontFlare") else {
        return;
    };
    // 地の目線は前中心の上で、ウエストの弧から 60 mm 外から始まる
    let Some(g) = front
        .paths
        .iter()
        .find(|q| q.role == Role::Grain)
        .map(geom::control_points)
    else {
        return;
    };
    let r = m.waist_radius();
    let big = r + m.length;
    let half = m.sweep.to_radians() / 4.0;
    let (cx, cy) = (g[0].0, g[0].1 + r + 60.0);
    let rho = r + 120.0;
    // 裾から 30 mm（下の角で測る）、脇の縫い目から 15 mm（口の角から脇の線までの距離）は空ける
    let to_side = rho * (half / 2.0).sin() - w / 2.0 * (half / 2.0).cos();
    // 裾はバイアスの下がりの分だけ短い（ポケットの向き half/2 で）
    let big = big - m.bias_drop * half.sin().powi(2);
    if (rho + h).hypot(w / 2.0) > big - 30.0 || to_side < 15.0 {
        warns.push(fail(
            "pocket_width",
            "ポケットが前のパーツに収まらないので、付け位置の印を付けていません。幅か深さを小さくしてください",
        ));
        return;
    }
    for a in [-half / 2.0, half / 2.0] {
        // 口の左端を原点、下（外）へ向かう向きを −y にした形を回して置く
        let (d, t) = ((a.sin(), -a.cos()), (a.cos(), a.sin()));
        for q in placement_marks(-w / 2.0, 0.0, w, h) {
            let pts = geom::control_points(&q)
                .into_iter()
                .map(|(u, v)| Pt {
                    x: Expr::mm(cx + (rho - v) * d.0 + u * t.0),
                    y: Expr::mm(cy + (rho - v) * d.1 + u * t.1),
                })
                .collect();
            front.paths.push(Path {
                role: q.role,
                curve: Curve::Polyline { pts, closed: false },
            });
        }
    }
}

/// 巻きスカートの重なりの範囲（mm）。
const WRAP_MIN: f64 = 100.0;
const WRAP_MAX: f64 = 200.0;

/// パンツの膝裏: 前パンツの出来上がり線のうち y ≥ `y_cut` の部分（脇・股下は切り詰め、下は横 1 本）。
/// 切れない線（ウエスト・前中心・股ぐり）はそのまま写し、切る線は点列を細かくとって曲線で通す。
fn knee_lining(pieces: &[Piece], y_cut: f64, seam: f64) -> Result<Piece, (String, String)> {
    let bad = || {
        fail(
            "knee_lining",
            "膝裏を作れません（股上か丈を見直してください）",
        )
    };
    let front = pieces
        .iter()
        .find(|p| p.name == "FrontPants")
        .ok_or_else(bad)?;
    let st: Vec<&Path> = front
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .collect();
    let pts: Vec<Vec<P>> = st.iter().map(|q| geom::sample(q, geom::PER)).collect();
    let top = pts.iter().flatten().map(|q| q.1).fold(f64::MIN, f64::max);
    if y_cut < 50.0 || top - y_cut < 150.0 {
        return Err(bad());
    }
    let above = |v: &[P]| v.iter().all(|q| q.1 >= y_cut - 1e-6);
    let n = st.len();
    let start = (0..n).find(|&i| above(&pts[i])).ok_or_else(bad)?;
    let pt = |q: P| Pt {
        x: Expr::mm(q.0),
        y: Expr::mm(q.1),
    };
    // 点列 v の上側の部分（y ≥ y_cut）と切った点
    let cross = |a: P, b: P| -> P {
        let t = (y_cut - a.1) / (b.1 - a.1);
        (a.0 + (b.0 - a.0) * t, y_cut)
    };
    let trimmed = |v: &[P], leaving: bool| -> Option<(Vec<P>, P)> {
        let i = v
            .windows(2)
            .position(|w| (w[0].1 - y_cut) * (w[1].1 - y_cut) <= 0.0 && w[0].1 != w[1].1)?;
        let c = cross(v[i], v[i + 1]);
        Some(if leaving {
            let mut k: Vec<P> = v[..=i].to_vec();
            k.push(c);
            (k, c)
        } else {
            let mut k = vec![c];
            k.extend_from_slice(&v[i + 1..]);
            (k, c)
        })
    };
    let as_curve = |k: Vec<P>| -> Curve {
        if k.len() <= 2 {
            return Curve::Polyline {
                pts: k.into_iter().map(pt).collect(),
                closed: false,
            };
        }
        // 細かい点列を 8 区間ほどに間引いて曲線で通す（端の点は残す）
        let step = (k.len() / 8).max(1);
        let mut c: Vec<P> = k.iter().copied().step_by(step).collect();
        if c.last() != k.last() {
            c.push(*k.last().unwrap());
        }
        Curve::Spline {
            pts: c.into_iter().map(pt).collect(),
        }
    };
    let mut curves: Vec<Curve> = Vec::new();
    let mut exit: Option<P> = None;
    let mut inside = true;
    for j in 0..n {
        let i = (start + j) % n;
        let v = &pts[i];
        if inside {
            if above(v) {
                curves.push(st[i].curve.clone());
            } else {
                let (k, c) = trimmed(v, true).ok_or_else(bad)?;
                curves.push(as_curve(k));
                exit = Some(c);
                inside = false;
            }
        } else if v.iter().any(|q| q.1 > y_cut + 1e-6) {
            let (k, c) = trimmed(v, false).ok_or_else(bad)?;
            curves.push(Curve::Polyline {
                pts: vec![pt(exit.ok_or_else(bad)?), pt(c)],
                closed: false,
            });
            curves.push(as_curve(k));
            inside = true;
        }
    }
    if !inside || exit.is_none() {
        return Err(bad());
    }
    let mut paths: Vec<Path> = Vec::new();
    for role in [Role::Stitch, Role::AllowanceBase] {
        for c in &curves {
            paths.push(Path {
                role,
                curve: c.clone(),
            });
        }
    }
    // ダーツは膝裏の範囲にあるものだけ写す
    for q in front.paths.iter().filter(|q| q.role == Role::Dart) {
        if above(&geom::sample(q, geom::PER)) {
            paths.push(q.clone());
        }
    }
    let gx = front
        .paths
        .iter()
        .find(|q| q.role == Role::Grain)
        .and_then(|q| geom::control_points(q).first().copied())
        .map_or(0.0, |g| g.0);
    let h = top - y_cut;
    paths.push(Path {
        role: Role::Grain,
        curve: Curve::Polyline {
            pts: vec![pt((gx, y_cut + 0.2 * h)), pt((gx, top - 0.2 * h))],
            closed: false,
        },
    });
    let mut lin = Piece {
        name: "FrontKneeLining".into(),
        paths,
        labels: vec![Label {
            at: pt((gx, y_cut + 0.5 * h)),
            text_en: "FRONT KNEE LINING".into(),
            text_ja: "前膝裏（左右 2 枚、下の端はロック始末）".into(),
            height: 8.0,
        }],
        outside: (front.outside.0, y_cut - 100.0),
    };
    // 全パーツの右に並べる
    let right = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q| q.0)
        .fold(f64::MIN, f64::max);
    let left = geom::contour(&lin, Role::AllowanceBase, geom::PER)
        .iter()
        .map(|q| q.0)
        .fold(f64::MAX, f64::min);
    shift_x(&mut lin, right + 2.0 * seam + 150.0 - left);
    Ok(lin)
}

/// 胸ポケット: 前身頃の胸の線 yc（背丈 − 胸囲/4）から口を 80 mm 上、底を 20 mm 上（ダーツ先 yc − 30 より上）に置き、
/// 口の中央はダーツの中心（0.45 × Q）か、袖ぐりから 15 mm 内に収まる所まで前中心へ寄せる。収まらなければ印を付けず警告。
/// 印は前身頃の線の最後に足す（裏地が表の線の番号で編集を写すため）。ポケットは 1 枚で全パーツの下に置く。
fn add_chest_pocket(
    id: &str,
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
    warns: &mut Vec<(String, String)>,
) -> Result<(), (String, String)> {
    let (mut on, mut fl) = (0.0, 0.0);
    read_into(values, [("chest_pocket", &mut on), ("chest_flap", &mut fl)]);
    let flap = fl >= 0.5;
    if flap && on < 0.5 {
        return Err(fail(
            "chest_flap",
            "フラップは胸ポケットと一緒に使ってください",
        ));
    }
    // 箱ポケット（J-51）はジャケットだけ。ほかのアイテムでは欄を読まない
    let mut wl = 0.0;
    if jacket_like(id) {
        read_into(values, [("chest_welt", &mut wl)]);
    }
    let welt = wl >= 0.5;
    if welt && on < 0.5 {
        return Err(fail(
            "chest_welt",
            "箱ポケットは胸ポケットと一緒に使ってください",
        ));
    }
    if welt && flap {
        return Err(fail(
            "chest_flap",
            "箱ポケットにはフラップを付けません（どちらかにしてください）",
        ));
    }
    if on < 0.5 {
        return Ok(());
    }
    let mut m = BodiceMeasurements::default();
    read_into(values, m.fields_mut());
    // 胸囲が婦人 5 号（77 cm）より小さい（子どもの号など）と、大きさと位置を胸囲に比例して小さく（5 mm 単位、仮の決め B-26）
    let k = chest_pocket_scale(m.bust);
    let mut w = CHEST_POCKET.0 * k;
    let q = (m.bust + m.bust_ease) / 4.0;
    let yc = m.back_length - m.bust / 4.0;
    let (mut yt, mut yb) = (yc + 80.0 * k, yc - 20.0 * k);
    // 箱ポケット（J-51）: 口の線のまん中は胸の線の 5 cm 上、袖ぐりの側へ上がる。口布の上の端はパッチの口（8 cm 上）を越えない
    let ym = yc + CHEST_WELT_UP * k;
    if welt {
        let half_rise = CHEST_WELT_SLOPE * CHEST_POCKET.0 * k / 2.0;
        (yt, yb) = (ym + half_rise + CHEST_WELT_H * k, ym - half_rise);
    }
    // 前端の持ち出し（前あき）の分は前中心の側をさらに空ける
    let mut ext = ext_default(id);
    read_into(values, [("front_extension", &mut ext)]);
    let mut ext = if ext.is_finite() { ext.max(0.0) } else { 0.0 };
    if jacket_like(id) && double_breasted(values) {
        // ダブルの前合わせ（J-58）: 重なりは折り返り止まり（胸の線より下）までなので、胸ポケットの前中心の側は
        // シングルの持ち出しの幅で空ける（ラペルのかぶりは J-45 で確かめる）
        ext = ext.min(db_len(DB_CHEST_CLEAR, m.shoulder_width));
    }
    // フラップがあるときは付け線（口から 15 mm 上）の 5 mm 上まで見る
    let top = if flap { yt + FLAP_ABOVE * k + 5.0 } else { yt };
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontBodice")
        .ok_or_else(|| fail("", "前身頃がありません"))?;
    // 袖ぐり・脇の側（前中心から 0.3·Q より外）で、ポケットの高さの範囲の出来上がり線のいちばん内側
    let right = front
        .paths
        .iter()
        .filter(|p| p.role == Role::Stitch)
        .flat_map(|p| geom::sample(p, geom::PER))
        .filter(|q2| q2.0 > 0.3 * q && q2.1 >= yb - 5.0 && q2.1 <= top + 5.0)
        .map(|q2| q2.0)
        .fold(f64::MAX, f64::min);
    // 袖ぐり・前中心（と持ち出し）からの空きも同じ倍率（大人 15 mm）。幅が足りなければ 5 mm 単位で狭くする（5 cm まで）
    let gap = 15.0 * k;
    let room = right - ext - 2.0 * gap - if flap { 6.0 } else { 0.0 };
    w = w.min((room / 5.0).floor() * 5.0);
    // ラペルがかぶるかを見る高さの範囲の下の端までの長さ（パッチは深さ、箱ポケットは口布のいちばん下まで）
    let h = if welt { yt - yb } else { w };
    let kf = w / CHEST_POCKET.0;
    let half = if flap { w / 2.0 + 3.0 } else { w / 2.0 };
    let cx = (0.45 * q).min(right - gap - half);
    // 前中心の側はポケット（フラップはその 3 mm 外）の端で 持ち出し + 空き
    let fits = !(right == f64::MAX || w < 50.0 || cx - half < ext + gap);
    // 収まらないときもパーツは作る（位置は手で決める）。幅はいちばん狭い 5 cm より小さくしない
    // （仮の決め B-36。それより狭いと、丸い底の半径 2.5 cm の弧が重なる・幅が 0 以下になる）
    let (w, h, kf) = if w < 50.0 {
        (50.0, if welt { h } else { 50.0 }, 50.0 / CHEST_POCKET.0)
    } else {
        (w, h, kf)
    };
    if !fits {
        warns.push(fail(
            "chest_pocket",
            "胸ポケットが前身頃に収まらないので、付け位置の印を付けていません",
        ));
    } else {
        // テーラードカラー（J-45）: 折り返したラペルが胸ポケットにかぶる幅（ポケットの前中心の側の端から）
        if let Some(fl) = lapel::folded_lapel(front) {
            let (left, lo) = (cx - half, yt - h);
            let mut cover: f64 = 0.0;
            for s in fl.windows(2) {
                let n = ((s[1].0 - s[0].0).hypot(s[1].1 - s[0].1) / 2.0)
                    .ceil()
                    .max(1.0) as usize;
                for k in 0..=n {
                    let t = k as f64 / n as f64;
                    let (x, y) = (
                        s[0].0 + (s[1].0 - s[0].0) * t,
                        s[0].1 + (s[1].1 - s[0].1) * t,
                    );
                    if y >= lo && y <= top {
                        cover = cover.max(x - left);
                    }
                }
            }
            if cover > CHEST_LAPEL_COVER * w {
                warns.push(fail(
                    "chest_pocket",
                    format!(
                        "折り返したラペルが胸ポケットの半分より多く（{:.1} cm）かぶります。ラペルの幅を狭くするか、ボタンの型（折り返り止まりの高さ）を変えるとよいです",
                        cover / 10.0
                    ),
                ));
            }
        }
        if welt {
            front
                .paths
                .push(chest_welt_mark(cx - w / 2.0, ym, w, CHEST_WELT_H * k));
        } else {
            front.paths.extend(placement_marks(cx - w / 2.0, yt, w, h));
        }
        if flap {
            // フラップの付け線: 両端（ポケットの 3 mm 外）と中央に短い印（ポケットの印の後に足す）
            let fy = yt + FLAP_ABOVE * kf;
            for fx in [cx - half, cx, cx + half] {
                front.paths.push(Path {
                    role: Role::Notch,
                    curve: Curve::Polyline {
                        pts: vec![
                            Pt {
                                x: Expr::mm(fx),
                                y: Expr::mm(fy),
                            },
                            Pt {
                                x: Expr::mm(fx),
                                y: Expr::mm(fy - 6.0),
                            },
                        ],
                        closed: false,
                    },
                });
            }
        }
    }
    let low = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q2| q2.1)
        .fold(0.0, f64::min);
    if welt {
        // 口布と袋布は、印が付かないときも作る（位置は手で決める）
        pieces.extend(chest_welt_pieces(w, k, seam, low));
        return Ok(());
    }
    let fold = (pattern_core::pocket::TOP_FOLD - seam).max(0.0);
    let mut pc = pocket_piece(w, h, seam, 0.0, low - seam - 150.0 - h - fold - seam);
    pc.name = "ChestPocket".into();
    for l in &mut pc.labels {
        l.text_en = "CHEST POCKET".into();
        l.text_ja = "胸ポケット（1 枚、印は左前だけ使う）".into();
    }
    if flap {
        // フラップは印が付かないときも作る（位置は手で決める）
        let r = geom::contour(&pc, Role::AllowanceBase, geom::PER)
            .iter()
            .map(|q2| q2.0)
            .fold(f64::MIN, f64::max);
        let y0 = geom::contour(&pc, Role::Stitch, geom::PER)
            .iter()
            .map(|q2| q2.1)
            .fold(f64::MAX, f64::min);
        let mut fp = flap_piece_scaled(w + 6.0, r + 100.0 + seam, y0, kf);
        fp.name = "ChestFlap".into();
        for l in &mut fp.labels {
            l.text_en = "CHEST FLAP".into();
            l.text_ja = "胸ポケットのフラップ（表・裏 2 枚、上が付け側）".into();
        }
        pieces.push(fp);
    }
    pieces.push(pc);
    Ok(())
}

/// ベストの腰の箱ポケット（仮の決め W-09）: 前身頃（左右）のウエストの少し上に、脇の側が上がる口の印を付け、
/// 口布（左右 2 枚）と袋布（4 枚）をすべてのパーツの下に置く。
/// - 口の線のまん中はウエストの `VEST_WELT_UP` 上。まん中の位置はダーツの中心（0.45 × Q）。前端のボタン（前中心から 1 cm 内）と
///   脇の縫い目から `VEST_WELT_GAP` 以上離れるように寄せ、収まらなければ 5 mm 単位で狭くする（8 cm まで）
/// - 口がダーツをまたぐときは、印の脇の側の端をその高さのダーツの幅だけ脇へずらす（ダーツを縫うと口の幅になる）
/// - 収まらなければ印を付けずに注意を出す（口布と袋布は作る。位置は手で決める）
///
/// 印は前身頃の線の最後に足す。
fn add_vest_welts(
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
    warns: &mut Vec<(String, String)>,
) -> Result<(), (String, String)> {
    let mut on = 0.0;
    read_into(values, [("vest_welt", &mut on)]);
    if on < 0.5 {
        return Ok(());
    }
    let mut m = BodiceMeasurements::default();
    read_into(values, m.fields_mut());
    let k = chest_pocket_scale(m.bust);
    let q = (m.bust + m.bust_ease) / 4.0;
    let ym = VEST_WELT_UP * k;
    let hw = VEST_WELT.1 * k;
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontBodice")
        .ok_or_else(|| fail("", "前身頃がありません"))?;
    let ring = geom::contour(front, Role::Stitch, geom::PER);
    // 口の高さでのダーツの幅（ダーツなしは 0）
    let dw = front_dart_width(front)(ym);
    let gap = VEST_WELT_GAP * k;
    // 口の両端の高さ（口布の上の端まで）での、出来上がり線の中の幅
    let mut spot = None;
    let mut w = VEST_WELT.0 * k;
    while w >= 80.0 * k - 1e-9 {
        let half_rise = VEST_WELT_SLOPE * w / 2.0;
        let (yl, yr) = (ym - half_rise, ym + half_rise);
        // 左端は前中心の 1 cm 内（ボタン穴の線の端）から空きを取る。右端は脇の縫い目から空きを取る
        let left_min = 10.0 + gap;
        let right_max = [yr, yr + hw]
            .iter()
            .filter_map(|&y| chord(&ring, y).map(|c| c.1))
            .fold(f64::MAX, f64::min)
            - gap;
        let total = w + dw;
        if right_max < f64::MAX / 2.0 && right_max - left_min >= total {
            let x0 = (0.45 * q - w / 2.0).clamp(left_min, right_max - total);
            // 印のまわり（口布の上の端まで）が出来上がり線の中にあること
            let ok = [
                (x0, yl),
                (x0, yl + hw),
                (x0 + total, yr),
                (x0 + total, yr + hw),
            ]
            .iter()
            .all(|&c| inside(&ring, c));
            if ok {
                spot = Some((x0, total));
                break;
            }
        }
        w -= 5.0;
    }
    let w = w.max(80.0 * k);
    match spot {
        Some((x0, total)) => {
            // 口の線は印の両端を結ぶ（傾きは幅 `total` に対して同じ割合）
            front
                .paths
                .push(welt_mark(x0, ym, total, hw, VEST_WELT_SLOPE * w / total));
        }
        None => warns.push(fail(
            "vest_welt",
            "腰の箱ポケットが前身頃に収まらないので、付け位置の印を付けていません",
        )),
    }
    let low = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q2| q2.1)
        .fold(0.0, f64::min);
    pieces.extend(welt_pieces(&VEST_WELT_SPEC, w, k, seam, low));
    Ok(())
}

/// ベストの後ろのベルト（尾錠つき、仮の決め W-17）: 後ろ身頃（左右）のウエストの高さに付け位置の印を付け、
/// ベルト 2 本（剣先の側・尾錠の側）をすべてのパーツの下に置く。身頃の形は変えない。
/// - 付け位置（ベルトの端を四角く縫い止める所）の後ろ中心に近い辺は、ダーツがあればダーツの脇の側の線、
///   なければ後ろ中心と脇のまん中。ベルトの長さは、そこから後ろ中心まで（ダーツを縫った長さ）で決める
/// - 縫い止める四角が脇の縫い目から 1 cm 内に収まらなければ、印を付けずに注意を出す（ベルトは作る）
/// - 後ろ身頃を裏地の布で裁つとき（W-16）は、ベルトも裏地の布で裁つ
///
/// 印は後ろ身頃の線の最後に足す。
fn add_vest_belt(
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
    warns: &mut Vec<(String, String)>,
) -> Result<(), (String, String)> {
    use pattern_core::vest::{BELT_BOX, BELT_WIDTH, LINING_CLOTH_TAG, back_belt, belt_mark};
    let mut on = 0.0;
    read_into(values, [("vest_belt", &mut on)]);
    if on < 0.5 {
        return Ok(());
    }
    let back = pieces
        .iter_mut()
        .find(|p| p.name == "BackBodice")
        .ok_or_else(|| fail("", "後ろ身頃がありません"))?;
    let ring = geom::contour(back, Role::Stitch, geom::PER);
    let (cb, side) = chord(&ring, 0.0).ok_or_else(|| fail("", "後ろ身頃の線が足りません"))?;
    // ウエストの高さでのダーツの両端（ダーツなしは None）
    let dart: Vec<f64> = back
        .paths
        .iter()
        .filter(|p| p.role == Role::Dart)
        .flat_map(geom::control_points)
        .filter(|q| q.1.abs() < 1e-6)
        .map(|q| q.0)
        .collect();
    let (x, reach) = if dart.len() >= 2 {
        let (a, b) = (
            dart.iter().copied().fold(f64::MAX, f64::min),
            dart.iter().copied().fold(f64::MIN, f64::max),
        );
        (b, a - cb)
    } else {
        ((cb + side) / 2.0, (side - cb) / 2.0)
    };
    let fits = [BELT_WIDTH / 2.0, -BELT_WIDTH / 2.0]
        .iter()
        .all(|&y| chord(&ring, y).is_some_and(|c| x + BELT_BOX + 10.0 <= c.1 && c.0 <= x));
    let lining = back.labels.iter().any(|l| l.text_en == LINING_CLOTH_TAG);
    let low = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q2| q2.1)
        .fold(0.0, f64::min);
    let belts = back_belt(
        reach,
        0.0,
        low - 2.0 * seam - 150.0,
        2.0 * seam + 100.0,
        lining,
    )?;
    if fits {
        if let Some(back) = pieces.iter_mut().find(|p| p.name == "BackBodice") {
            back.paths.push(belt_mark(x, 0.0, 1.0));
        }
    } else {
        warns.push(fail(
            "vest_belt",
            "後ろのベルトの付け位置が後ろ身頃に収まらないので、印を付けていません",
        ));
    }
    pieces.extend(belts);
    Ok(())
}

/// 胸の箱ポケットの付け位置の印（J-51）: 口の線（口布を縫い付ける線。左端 (x, ym − 傾き/2) から右上がり）と、
/// その両端から上へ 8 mm の短い線（口布の端は前中心に平行）。1 本の折れ線。
fn chest_welt_mark(x: f64, ym: f64, w: f64, hw: f64) -> Path {
    welt_mark(x, ym, w, hw, CHEST_WELT_SLOPE)
}

/// 箱ポケットの付け位置の印（`chest_welt_mark` の、口の傾き `slope` を決められる形）。
fn welt_mark(x: f64, ym: f64, w: f64, hw: f64, slope: f64) -> Path {
    let r = slope * w;
    let t = 8.0_f64.min(hw);
    let (yl, yr) = (ym - r / 2.0, ym + r / 2.0);
    Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: [(x, yl + t), (x, yl), (x + w, yr), (x + w, yr + t)]
                .iter()
                .map(|&(x, y)| Pt {
                    x: Expr::mm(x),
                    y: Expr::mm(y),
                })
                .collect(),
            closed: false,
        },
    }
}

/// 胸の箱ポケットの口布と袋布（J-51・J-52）。口の幅 `w`、倍率 `k`、ほかのパーツのいちばん下が `low`。
/// 口布（ChestWelt、1 枚）: 身頃の上の出来上がり（両端が前中心に平行、上下の辺が右上がりの平行四辺形、高さ 25 mm × k）を、
/// 上の辺（わ）で折り返した形（くの字の 6 角形）。全体に芯を貼る。
/// 袋布（ChestWeltBag、2 枚）: 幅は口の両側へ 10 mm、上の辺は口と同じ傾き、深さは短い側で 110 mm × k。
fn chest_welt_pieces(w: f64, k: f64, seam: f64, low: f64) -> Vec<Piece> {
    welt_pieces(&CHEST_WELT_SPEC, w, k, seam, low)
}

/// 箱ポケットの口布と袋布の決まり: 口布の高さ、口の傾き、袋布の口の両側の広さと深さ、パーツの名前とラベル（英字・日本語）。
struct WeltSpec {
    h: f64,
    slope: f64,
    bag_side: f64,
    bag_depth: f64,
    welt: (&'static str, &'static str, &'static str),
    bag: (&'static str, &'static str, &'static str),
}
const CHEST_WELT_SPEC: WeltSpec = WeltSpec {
    h: CHEST_WELT_H,
    slope: CHEST_WELT_SLOPE,
    bag_side: CHEST_WELT_BAG_SIDE,
    bag_depth: CHEST_WELT_BAG_DEPTH,
    welt: (
        "ChestWelt",
        "CHEST WELT",
        "胸の箱ポケットの口布（1 枚、合印の線で二つ折り、下が付け側）",
    ),
    bag: (
        "ChestWeltBag",
        "CHEST WELT BAG",
        "胸の箱ポケットの袋布（2 枚、上が口側。裏地やスレキでもよい）",
    ),
};
/// ベストの腰の箱ポケット（W-09）: 口布は左右 2 枚、袋布は左右 × 2 枚。
const VEST_WELT_SPEC: WeltSpec = WeltSpec {
    h: VEST_WELT.1,
    slope: VEST_WELT_SLOPE,
    bag_side: VEST_WELT_BAG.0,
    bag_depth: VEST_WELT_BAG.1,
    welt: (
        "VestWelt",
        "VEST WELT",
        "腰の箱ポケットの口布（左右 2 枚、合印の線で二つ折り、下が付け側）",
    ),
    bag: (
        "VestWeltBag",
        "VEST WELT BAG",
        "腰の箱ポケットの袋布（4 枚、上が口側。裏地やスレキでもよい）",
    ),
};

/// 箱ポケットの口布の地の目線の長さの下限（mm、仮の決め W-18）。子どもの号のベストでは、口布の高さに比例した長さ
/// （高さの 1.2 倍）が 2 cm を下回り、矢印が読めなくなる
const WELT_GRAIN_MIN: f64 = 20.0;

/// 箱ポケットの口布と袋布（`chest_welt_pieces` の、決まり `spec` を選べる形）。
fn welt_pieces(spec: &WeltSpec, w: f64, k: f64, seam: f64, low: f64) -> Vec<Piece> {
    let (hw, r) = (spec.h * k, spec.slope * w);
    let m = |x: f64, y: f64| Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    };
    let poly = |role: Role, pts: Vec<Pt>, closed: bool| Path {
        role,
        curve: Curve::Polyline { pts, closed },
    };
    // 折り山（わ）は (0, hw) → (w, hw + r)。下の 2 点を折り山で写す
    let len = w.hypot(r);
    let (dx, dy) = (w / len, r / len);
    let flip = |x: f64, y: f64| {
        let (vx, vy) = (x, y - hw);
        let t = vx * dx + vy * dy;
        (2.0 * t * dx - vx, hw + 2.0 * t * dy - vy)
    };
    let (a, b) = (flip(0.0, 0.0), flip(w, r));
    let top = a.1.max(b.1);
    let y0 = low - seam - 150.0 - top - seam;
    let left = a.0.min(0.0);
    let outline = || {
        vec![
            m(-left, y0),
            m(w - left, y0 + r),
            m(w - left, y0 + r + hw),
            m(b.0 - left, y0 + b.1),
            m(a.0 - left, y0 + a.1),
            m(-left, y0 + hw),
        ]
    };
    // 地の目線（W-18）: 口布の高さの 0.6〜1.8 倍。小さい胸囲で `WELT_GRAIN_MIN` より短くなるときは、まん中をそのままに
    // この長さまで伸ばす（出来上がり線の 2 mm 内まで。矢印の頭が読める長さ）
    let gx = w * 0.2 - left;
    let grain = {
        let (lo, hi) = (y0 + hw * 0.6, y0 + hw * 1.8);
        if hi - lo >= WELT_GRAIN_MIN {
            (lo, hi)
        } else {
            // x = 0.2 w での出来上がり線の下と上（下の辺と、折り返した上の辺）
            let t = (gx - (a.0 - left)) / (b.0 - a.0);
            let (bottom, ceil) = (y0 + 0.2 * r + 2.0, y0 + a.1 + (b.1 - a.1) * t - 2.0);
            let half = (WELT_GRAIN_MIN / 2.0).min((ceil - bottom) / 2.0);
            let mid = (y0 + hw * 1.2).clamp(bottom + half, ceil - half);
            (mid - half, mid + half)
        }
    };
    let welt = Piece {
        name: spec.welt.0.into(),
        paths: vec![
            poly(Role::Stitch, outline(), true),
            poly(Role::AllowanceBase, outline(), true),
            poly(Role::Grain, vec![m(gx, grain.0), m(gx, grain.1)], false),
            // 折り山（わ）の両端に合印
            poly(
                Role::Notch,
                vec![m(-left, y0 + hw), m(5.0 - left, y0 + hw + 5.0 * dy / dx)],
                false,
            ),
            poly(
                Role::Notch,
                vec![
                    m(w - left, y0 + hw + r),
                    m(w - 5.0 - left, y0 + hw + r - 5.0 * dy / dx),
                ],
                false,
            ),
        ],
        labels: vec![Label {
            at: m(w * 0.3 - left, y0 + hw * 0.45),
            text_en: spec.welt.1.into(),
            text_ja: spec.welt.2.into(),
            height: 3.0,
        }],
        outside: (-100.0, y0 - 100.0),
    };
    let (wb, d) = (w + 2.0 * spec.bag_side * k, spec.bag_depth * k);
    let rb = spec.slope * wb;
    let x0 = w.max(b.0) - left + 2.0 * seam + 100.0;
    let yb = y0 + top - d - rb;
    let quad = || {
        vec![
            m(x0, yb + d),
            m(x0, yb),
            m(x0 + wb, yb),
            m(x0 + wb, yb + d + rb),
        ]
    };
    let bag = Piece {
        name: spec.bag.0.into(),
        paths: vec![
            poly(Role::Stitch, quad(), true),
            poly(Role::AllowanceBase, quad(), true),
            poly(
                Role::Grain,
                vec![
                    m(x0 + wb * 0.25, yb + d * 0.15),
                    m(x0 + wb * 0.25, yb + d * 0.85),
                ],
                false,
            ),
            // 口の両端（袋布の端から 10 mm × k 内）に合印
            poly(
                Role::Notch,
                vec![
                    m(
                        x0 + spec.bag_side * k,
                        yb + d + spec.slope * spec.bag_side * k,
                    ),
                    m(
                        x0 + spec.bag_side * k,
                        yb + d + spec.slope * spec.bag_side * k - 5.0,
                    ),
                ],
                false,
            ),
            poly(
                Role::Notch,
                vec![
                    m(
                        x0 + wb - spec.bag_side * k,
                        yb + d + rb - spec.slope * spec.bag_side * k,
                    ),
                    m(
                        x0 + wb - spec.bag_side * k,
                        yb + d + rb - spec.slope * spec.bag_side * k - 5.0,
                    ),
                ],
                false,
            ),
        ],
        labels: vec![Label {
            at: m(x0 + wb * 0.4, yb + d * 0.5),
            text_en: spec.bag.1.into(),
            text_ja: spec.bag.2.into(),
            height: 4.0,
        }],
        outside: (x0 - 100.0, yb - 100.0),
    };
    vec![welt, bag]
}

/// 等分のベルト（左端が左脇のあき、右端に持ち出し 30 mm）のベルト通し: 付け位置は W の 1/8・3/8（前中心の左右）、
/// 5/8・3/4・7/8（後ろ中心とその左右）。布は全パーツの右、ベルトの下端にそろえる。ゴム入りとはエラー。
fn even_belt_loops(
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
) -> Result<(), (String, String)> {
    let mut loops = 0.0;
    read_into(values, [("belt_loops", &mut loops)]);
    if loops < 0.5 {
        return Ok(());
    }
    if elastic_on(values) {
        return Err(fail(
            "belt_loops",
            "ベルト通しとゴム入りウエストは同時に使えません",
        ));
    }
    let Some(i) = pieces.iter().position(|p| p.name == "Waistband") else {
        return Ok(());
    };
    let c = geom::contour(&pieces[i], Role::Stitch, geom::PER);
    let (x0, x1) = c
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.0), b.max(q.0)));
    let (y0, y1) = c
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.1), b.max(q.1)));
    let w = x1 - x0 - 30.0;
    for k in [0.125, 0.375, 0.625, 0.75, 0.875] {
        let x = x0 + k * w;
        pieces[i].paths.push(Path {
            role: Role::Dart,
            curve: Curve::Polyline {
                pts: vec![
                    Pt {
                        x: Expr::mm(x),
                        y: Expr::mm(y1 - 0.1),
                    },
                    Pt {
                        x: Expr::mm(x),
                        y: Expr::mm(y1 - 10.0),
                    },
                ],
                closed: false,
            },
        });
    }
    let yb = geom::contour(&pieces[i], Role::AllowanceBase, geom::PER)
        .iter()
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    let xr = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q| q.0)
        .fold(f64::MIN, f64::max);
    pieces.push(belt_loop_strip((y1 - y0) / 2.0, seam, xr + 100.0, yb));
    Ok(())
}

/// パフスリーブ: 片側の切り開き量の既定と範囲（mm、仮の決め）。袖山を上げる量は切り開きの 5/6。
const PUFF: f64 = 30.0;
const PUFF_RANGE: (f64, f64) = (15.0, 60.0);

/// パフスリーブ: 製図した袖（身頃の袖ぐりの合印を付けた後）を平行に切り開く。袖の中心（袖山の 4 点目の x）より前（左）の点は
/// `amount` だけ左へ、後ろ（右）の点は右へ、中心の上の点は動かさない。袖幅の線より上の点は高さに比例して上げ、袖山の頂点で amount × 5/6。
/// 線・点の数と順番は変えない（画面の点の手直しは番号で写すため）。
fn puff_sleeve(p: &mut Piece, amount: f64) -> Result<(), (String, String)> {
    let raise = amount * 5.0 / 6.0;
    let cap = p
        .paths
        .iter()
        .find(|q| {
            q.role == Role::Stitch && matches!(&q.curve, Curve::Spline { pts } if pts.len() == 7)
        })
        .map(geom::control_points)
        .ok_or_else(|| fail("puff_sleeve", "袖山の線が見つかりません"))?;
    let x0 = cap[3].0;
    let base = cap[0].1.min(cap[6].1);
    let top = cap.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    if top - base < 1.0 {
        return Err(fail("puff_sleeve", "袖山の高さがありません"));
    }
    let map = |x: f64, y: f64| -> (f64, f64) {
        let dx = if (x - x0).abs() < 1e-6 {
            0.0
        } else if x < x0 {
            -amount
        } else {
            amount
        };
        let t = ((y - base) / (top - base)).clamp(0.0, 1.0);
        (x + dx, y + raise * t)
    };
    let mv = |q: &mut Pt| {
        let (x, y) = map(q.x.value, q.y.value);
        *q = Pt {
            x: Expr::mm(x),
            y: Expr::mm(y),
        };
    };
    for path in p.paths.iter_mut() {
        match &mut path.curve {
            Curve::Polyline { pts, .. } | Curve::Spline { pts } => pts.iter_mut().for_each(mv),
        }
    }
    for l in p.labels.iter_mut() {
        mv(&mut l.at);
    }
    p.outside = map(p.outside.0, p.outside.1);
    Ok(())
}

/// 袖口ゴム・裾ゴムのゴム通しに要る折り代（mm、1 cm のゴムを三つ折りで通す）。
const SLEEVE_ELASTIC_HEM: f64 = 25.0;

/// 後ろあき（キーホール）の長さ（mm、衿ぐりの後ろ中心から）。
const BACK_OPENING: f64 = 120.0;

/// 後ろあき: 後ろ身頃（と裏地）の後ろ中心（出来上がり線の 1 本目、ウエスト → 衿ぐり）に、衿ぐりから 120 mm 下のあき止まりの合印と、
/// 衿ぐりから 10 mm 下のループ付け位置の短い横線を最後に足す（裏地は表と同じ線の番号のまま）。前あきとはエラー。
fn add_back_opening(
    id: &str,
    values: &Value,
    pieces: &mut [Piece],
) -> Result<(), (String, String)> {
    let mut on = 0.0;
    read_into(values, [("back_opening", &mut on)]);
    if on < 0.5 {
        return Ok(());
    }
    let mut ext = ext_default(id);
    read_into(values, [("front_extension", &mut ext)]);
    if ext != 0.0 {
        return Err(fail(
            "back_opening",
            "後ろあきと前あきは同時に使えません（どちらかにしてください）",
        ));
    }
    for p in pieces
        .iter_mut()
        .filter(|p| p.name == "BackBodice" || p.name == "BackBodiceLining")
    {
        let cb = p
            .paths
            .iter()
            .find(|q| q.role == Role::Stitch)
            .map(geom::control_points)
            .ok_or_else(|| fail("back_opening", "後ろ中心の線が見つかりません"))?;
        let (x, top) = cb
            .iter()
            .fold((cb[0].0, f64::MIN), |(x, t), q| (x, t.max(q.1)));
        let mk = |a: (f64, f64), b: (f64, f64)| Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![
                    Pt {
                        x: Expr::mm(a.0),
                        y: Expr::mm(a.1),
                    },
                    Pt {
                        x: Expr::mm(b.0),
                        y: Expr::mm(b.1),
                    },
                ],
                closed: false,
            },
        };
        let y = top - BACK_OPENING;
        p.paths.push(mk((x + 0.1, y), (x + 5.1, y)));
        p.paths
            .push(mk((x + 3.0, top - 10.0), (x + 13.0, top - 10.0)));
    }
    Ok(())
}

/// 袖なし身頃の総裏: 前・後ろ身頃をそのまま写して名前とラベルだけ変え、裁ち線の上端を `top_to` に下げて並べる。
/// 画面の編集は表の名前で裏地にも当てるので、線の順番は表と同じに保つ。
fn bodice_linings(
    pieces: &[Piece],
    top_to: f64,
    seam: f64,
) -> Result<Vec<Piece>, (String, String)> {
    let mut lin = Vec::new();
    for (src, name, en, ja) in [
        (
            "FrontBodice",
            "FrontBodiceLining",
            "FRONT LINING",
            "前身頃 裏地（左右 2 枚）",
        ),
        (
            "BackBodice",
            "BackBodiceLining",
            "BACK LINING",
            "後ろ身頃 裏地（左右 2 枚）",
        ),
    ] {
        let mut p = pieces
            .iter()
            .find(|q| q.name == src)
            .cloned()
            .ok_or_else(|| fail("", "身頃がありません"))?;
        p.name = name.into();
        p.labels = p
            .labels
            .first()
            .cloned()
            .map(|l| Label {
                text_en: en.into(),
                text_ja: ja.into(),
                ..l
            })
            .into_iter()
            .collect();
        lin.push(p);
    }
    let top = lin
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q| q.1)
        .fold(f64::MIN, f64::max);
    let dy = top_to - (top + seam);
    for p in &mut lin {
        shift_y(p, dy);
    }
    Ok(lin)
}

/// ジャケットの裏地（仮の決め J-07〜J-12）。
/// 後ろ中心のきせ（半身で、mm）。左右で 2 cm のゆとり
const JACKET_LINING_PLEAT: f64 = 10.0;
/// 脇の上（袖ぐりの底）を上げる量（身頃の裏地, 袖の裏地の袖下、mm）と、袖山の頂点を上げる量（mm）。
/// 袖ぐりの縫い代（上へ立つ）を裏地がまたぐ分。袖山のいせは表より 4〜6 mm 少なくなる（裏地はいせにくい）
const JACKET_LINING_UNDERARM: (f64, f64) = (10.0, 15.0);
const JACKET_LINING_CAP: f64 = 10.0;
/// タックの印（ダーツの代わり）の、ダーツのいちばん広い所から上下への長さ（mm）。
const JACKET_LINING_TUCK: f64 = 20.0;

/// 接着芯の印（英字のラベル）: パーツの全体に貼る／裾（袖口）の帯に貼る（裁ち端からの高さ mm が続く）。
/// 芯の枚数と用尺（`fusible_of`・`fuse_hem_height`）はこの印を読む。
const FUSE_ALL_TAG: &str = "FUSE ALL";
const FUSE_HEM_TAG: &str = "FUSE HEM ";
/// 裾・袖口の芯が折り山を越える幅（mm、仮の決め J-14）
const JACKET_FUSE_OVER: f64 = 10.0;
/// ベンツの芯の印（仮の決め J-19）: 裁ち線の左下の角から、幅・高さ（mm）の四角の中に貼る。
/// 幅は持ち出し + 縫い代 + 後ろ中心の折り山を越える 1 cm、高さはベンツ止まりの 1 cm 上まで
const FUSE_VENT_TAG: &str = "FUSE VENT ";
/// 脇のスリットの芯の印（仮の決め C-24）: 裁ち線の右下の角から、幅・高さ（mm）の四角の中に貼る。
/// 幅は見返し + 縫い代 + 脇の折り山を越える 1 cm、高さは見返しの上の端（スリット止まりの 4 cm 上）の 1 cm 上まで
const FUSE_SLIT_TAG: &str = "FUSE SLIT ";

/// ジャケットの接着芯の印（仮の決め J-14）を、名前のラベルの 30 mm 下に足す。
/// - 前身頃: 全体に貼る（裾の折り代も入る）
/// - 後ろ身頃・袖: 裾（袖口）の折り代 + 1 cm の帯。折り代が 2 cm より短い（ウエスト丈・カフスつきなど）ときは貼らない
/// - ベンツ（`vent` は長さ、0 でなし。J-19）: 後ろ身頃の持ち出しに、後ろ中心の 1 cm 内・ベンツ止まりの 1 cm 上まで
/// - 袖口のあき（`sleeve_vent` は長さ、0 でなし。J-31）: 袖口の帯を、あき止まりの 1 cm 上まで高くする
/// - 裾広がり（`rise` は脇で裾が上がる量、0 でなし。C-17）: 後ろ身頃の裾の帯を、その分（mm に切り上げ）高くする
/// - コートの脇のスリット（`slit` は長さ、0 でなし。C-24）: 後ろ身頃の脇の見返しに、脇の 1 cm 内・見返しの上の端の 1 cm 上まで
fn jacket_fuse_tags(
    pieces: &mut [Piece],
    seam: f64,
    vent: f64,
    sleeve_vent: f64,
    rise: f64,
    slit: f64,
) {
    for p in pieces.iter_mut() {
        let Some(l0) = p.labels.first().cloned() else {
            continue;
        };
        let tag = |dy: f64, en: String, ja: String| Label {
            at: Pt {
                x: l0.at.x.clone(),
                y: Expr::mm(l0.at.y.value - dy),
            },
            text_en: en,
            text_ja: ja,
            height: 5.0,
        };
        let low = |role: Role| {
            p.paths
                .iter()
                .filter(|q| q.role == role)
                .flat_map(geom::control_points)
                .map(|q| q.1)
                .fold(f64::MAX, f64::min)
        };
        let hem = low(Role::Stitch) - low(Role::AllowanceBase) + seam;
        let (en, ja) = match p.name.as_str() {
            "FrontBodice" => (FUSE_ALL_TAG.to_string(), "芯: 全体".to_string()),
            "BackBodice" | "Sleeve" if hem.is_finite() && hem >= 20.0 => {
                let sleeve = p.name == "Sleeve";
                let h = hem + JACKET_FUSE_OVER + if sleeve { sleeve_vent } else { rise.ceil() };
                let what = if sleeve { "袖口" } else { "裾" };
                (
                    format!("{FUSE_HEM_TAG}{h:.0} MM"),
                    format!("芯: {what}の端から {:.1} cm", h / 10.0),
                )
            }
            "BackBodice" if vent != 0.0 || slit != 0.0 => (String::new(), String::new()),
            _ => continue,
        };
        let mut dy = 30.0;
        if !en.is_empty() {
            p.labels.push(tag(dy, en, ja));
            dy += 12.0;
        }
        if p.name == "BackBodice" && vent != 0.0 && hem.is_finite() {
            let (w, h) = (
                VENT_EXT + seam + JACKET_FUSE_OVER,
                hem + vent + JACKET_FUSE_OVER,
            );
            p.labels.push(tag(
                dy,
                format!("{FUSE_VENT_TAG}{w:.0} {h:.0} MM"),
                "芯: ベンツの持ち出し".to_string(),
            ));
            dy += 12.0;
        }
        if p.name == "BackBodice" && slit != 0.0 && hem.is_finite() {
            let (w, h) = (
                SIDE_SLIT_EXT + seam + JACKET_FUSE_OVER,
                hem + slit + SIDE_SLIT_EXT + JACKET_FUSE_OVER,
            );
            p.labels.push(tag(
                dy,
                format!("{FUSE_SLIT_TAG}{w:.0} {h:.0} MM"),
                "芯: 脇のスリットの見返し".to_string(),
            ));
        }
    }
}

/// ベンツの芯の印があれば、裁ち線の左下の角からの幅と高さ（mm）。
fn fuse_vent_size<'a>(labels_en: impl Iterator<Item = &'a str>) -> Option<(f64, f64)> {
    fuse_box_size(labels_en, FUSE_VENT_TAG)
}

/// 脇のスリットの芯の印があれば、裁ち線の右下の角からの幅と高さ（mm）。
fn fuse_slit_size<'a>(labels_en: impl Iterator<Item = &'a str>) -> Option<(f64, f64)> {
    fuse_box_size(labels_en, FUSE_SLIT_TAG)
}

/// 「印 幅 高さ MM」のラベルの幅と高さ。
fn fuse_box_size<'a>(
    mut labels_en: impl Iterator<Item = &'a str>,
    tag: &str,
) -> Option<(f64, f64)> {
    labels_en.find_map(|t| {
        let mut it = t.strip_prefix(tag)?.strip_suffix(" MM")?.split(' ');
        let w: f64 = it.next()?.parse().ok()?;
        let h: f64 = it.next()?.parse().ok()?;
        (it.next().is_none() && w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0)
            .then_some((w, h))
    })
}

/// 閉じた輪郭から、右上の四半分（x > `xl` かつ y > `yb`）を除いた部分（L 字の芯の形）。
/// 四半分へ出る辺と戻る辺が別の境界（縦と横）なら、角 (xl, yb) を足す。
fn clip_out_quadrant(poly: &[P], xl: f64, yb: f64) -> Vec<P> {
    let gone = |q: P| q.0 > xl + 1e-9 && q.1 > yb + 1e-9;
    // 残る点 a から除く点 b への辺が境界を越える点と、越えた境界（true = 縦の x = xl）
    let cross = |a: P, b: P| -> (P, bool) {
        let tx = if b.0 > a.0 {
            ((xl - a.0) / (b.0 - a.0)).max(0.0)
        } else {
            0.0
        };
        let ty = if b.1 > a.1 {
            ((yb - a.1) / (b.1 - a.1)).max(0.0)
        } else {
            0.0
        };
        // 四半分に入るのは両方の境界を越えたとき（遅い方）
        if tx >= ty {
            ((xl, a.1 + tx * (b.1 - a.1)), true)
        } else {
            ((a.0 + ty * (b.0 - a.0), yb), false)
        }
    };
    let mut out = Vec::new();
    let mut left_by: Option<bool> = None;
    // 最初の点が四半分の中のとき: 先に戻る辺が来るので、最後に出る辺と合わせて角を足す
    let mut first_back: Option<bool> = None;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        match (gone(a), gone(b)) {
            (false, false) => out.push(a),
            (false, true) => {
                out.push(a);
                let (q, vertical) = cross(a, b);
                out.push(q);
                left_by = Some(vertical);
            }
            (true, false) => {
                let (q, vertical) = cross(b, a);
                if left_by.is_some_and(|v| v != vertical) {
                    out.push((xl, yb));
                }
                if left_by.is_none() {
                    first_back = Some(vertical);
                }
                out.push(q);
                left_by = None;
            }
            (true, true) => {}
        }
    }
    if let (Some(v), Some(w)) = (left_by, first_back)
        && v != w
    {
        out.push((xl, yb));
    }
    out.dedup_by(|p, q| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9);
    out
}

/// 閉じた輪郭から、上があいた切り欠き（`a` < x < `b` かつ y > `yb`）を除いた部分（脇のスリットの芯の形、C-24）。
/// `a` が −∞ なら左上の四半分、`b` が +∞ なら右上の四半分を除く。切り欠きへ入る辺と出る辺が別の境界なら、
/// その間の角（(a, yb)・(b, yb)）を足す。両端とも残る辺が切り欠きを横切るとき（上の辺など）も切る。
fn clip_out_notch(poly: &[P], a: f64, b: f64, yb: f64) -> Vec<P> {
    // 辺 p → q のうち切り欠きの中にある区間 (t0, 入る境界, t1, 出る境界)。境界は 0 = 左の縦、1 = 底、2 = 右の縦
    let inside = |p: P, q: P| -> Option<(f64, usize, f64, usize)> {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let (mut t0, mut s0, mut t1, mut s1) = (0.0f64, 3usize, 1.0f64, 3usize);
        // 条件 c + d·t > 0
        for (c, d, side) in [(p.0 - a, dx, 0), (p.1 - yb, dy, 1), (b - p.0, -dx, 2)] {
            if c == f64::INFINITY {
                continue;
            }
            if d.abs() < 1e-12 {
                if c <= 1e-9 {
                    return None;
                }
            } else if d > 0.0 {
                // p がこの境界の外か上にある（中へ入る）
                if c <= 1e-9 && (-c / d).max(0.0) >= t0 {
                    (t0, s0) = ((-c / d).max(0.0), side);
                }
            } else if c + d <= 1e-9 && (-c / d).min(1.0) <= t1 {
                // q がこの境界の外か上にある（外へ出る）
                (t1, s1) = ((-c / d).min(1.0), side);
            }
        }
        (t1 - t0 > 1e-9).then_some((t0, s0, t1, s1))
    };
    let at = |p: P, q: P, t: f64, side: usize| -> P {
        let (x, y) = (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1));
        match side {
            0 => (a, y),
            1 => (x, yb),
            _ => (b, y),
        }
    };
    // 境界 i から j へ、切り欠きのふちを回るときに通る角
    let corners = |i: usize, j: usize| -> Vec<P> {
        let c = [(a, yb), (b, yb)];
        if i < j {
            c[i..j].to_vec()
        } else {
            c[j..i].iter().rev().copied().collect()
        }
    };
    let mut out = Vec::new();
    let mut entered: Option<usize> = None;
    let mut first_exit: Option<usize> = None;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let Some((t0, s0, t1, s1)) = inside(p, q) else {
            out.push(p);
            continue;
        };
        if s0 < 3 {
            out.push(p);
            out.push(at(p, q, t0, s0));
            entered = Some(s0);
        }
        if s1 < 3 {
            match entered.take() {
                Some(e) => out.extend(corners(e, s1)),
                None => first_exit = Some(s1),
            }
            out.push(at(p, q, t1, s1));
        }
    }
    if let (Some(e), Some(x)) = (entered, first_exit) {
        out.extend(corners(e, x));
    }
    out.dedup_by(|p, q| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9);
    // 切り欠きの縦の境界が輪郭の辺に重なると、行って戻るだけの辺（面積のないとげ）が残るので取る
    let mut i = 0;
    while out.len() > 3 && i < out.len() {
        let n = out.len();
        let (p, q, r) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
        let (u, v) = ((q.0 - p.0, q.1 - p.1), (r.0 - q.0, r.1 - q.1));
        if (u.0 * v.1 - u.1 * v.0).abs() < 1e-9 && u.0 * v.0 + u.1 * v.1 < 0.0 {
            out.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    out
}

/// 裾（袖口）の帯に芯を貼る印があれば、その高さ（裁ち端から、mm）。
fn fuse_hem_height<'a>(mut labels_en: impl Iterator<Item = &'a str>) -> Option<f64> {
    labels_en.find_map(|t| {
        let h: f64 = t
            .strip_prefix(FUSE_HEM_TAG)?
            .strip_suffix(" MM")?
            .parse()
            .ok()?;
        (h.is_finite() && h > 0.0).then_some(h)
    })
}

/// 閉じた輪郭の y ≤ `level` の部分（水平の線で切る。Sutherland–Hodgman）。
fn clip_below(poly: &[P], level: f64) -> Vec<P> {
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ia, ib) = (a.1 <= level, b.1 <= level);
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (level - a.1) / (b.1 - a.1);
            out.push((a.0 + t * (b.0 - a.0), level));
        }
    }
    out
}

/// ジャケットの裏地 3 枚（前・後ろ・袖）。表のパーツと見返し（前あきの長い見返し・後ろの衿ぐり見返し）の線から作る。
/// - 前: 見返しの内側の線 → 肩の残り → 袖ぐり → 脇 → 裾（見返しの線は同じ縫い目なので、縫い代は両方に付く）
/// - 後ろ: 後ろ中心をきせの分だけ外へ平行に出し、上は見返しの内側の線。後ろ中心の位置に合印
/// - 袖: 袖と同じ形で、袖下を 15 mm、袖山を 10 mm 高く
/// - 裾・袖口: 裁ち線が表の出来上がりの裾線（出来上がり線は縫い代の分だけ上）。折り代は付けない
/// - ダーツはタックの印（短い縦線 2 本）にする。ポケット・ボタンなどの印は写さない
///
/// 上端を `top_to` に置く。裾（袖口）の折り代は `2 × 縫い代 + 10` 以上が要る。
///
/// コートの脇のスリット（`slit` は長さ、0 でなし。仮の決め C-23）: 前後の裏地の脇を、表の見返しを脇線で折り返した形に
/// 切り欠く（スリット止まりの `SIDE_SLIT_EXT` 上まで表の脇線と同じ → 45° で内へ → 脇から `SIDE_SLIT_EXT` 内を裾まで）。
/// 切り欠いた辺は見返しの端と縫い合わせる（縫い代は両方に付く）。
fn jacket_linings(
    pieces: &[Piece],
    top_to: f64,
    seam: f64,
    slit: f64,
) -> Result<Vec<Piece>, (String, String)> {
    jacket_linings_of(pieces, top_to, seam, slit, false)
}

/// `jacket_linings` の、ベスト（`vest`、仮の決め W-07）にも使える形。ベストは袖がなく、袖ぐりと裾を裏地と中表に縫って返すので:
/// 袖の裏地は作らず、袖ぐり・脇は表と同じ（脇を上げない）、裾は表の出来上がり線と同じ高さ（折り代は要らない）にする。
/// `vest` が false のときは `jacket_linings` と同じ型紙になる。
fn jacket_linings_of(
    pieces: &[Piece],
    top_to: f64,
    seam: f64,
    slit: f64,
    vest: bool,
) -> Result<Vec<Piece>, (String, String)> {
    // 裏地の裾を表の出来上がりの裾から上げる量
    let hem_up = if vest { 0.0 } else { seam };
    let get = |n: &str, why: &str| {
        pieces
            .iter()
            .find(|p| p.name == n)
            .ok_or_else(|| fail("lining", why))
    };
    const NEED: &str = "裏地には前あき（持ち出し）と見返しが要ります（前あきの持ち出しと見返し幅を入れてください）";
    let front = get("FrontBodice", "前身頃がありません")?;
    let back = get("BackBodice", "後ろ身頃がありません")?;
    let sleeve = if vest {
        None
    } else {
        Some(get("Sleeve", "袖がありません")?)
    };
    let ffac = get("FrontFacingLong", NEED)?;
    let bfac = get("BackFacing", NEED)?;
    let st = |p: &Piece| -> Vec<Vec<P>> {
        p.paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .map(geom::control_points)
            .collect()
    };
    let bad = || {
        fail(
            "lining",
            "裏地を作れません（身頃・袖・見返しの線が思った形ではありません）",
        )
    };
    let ss = sleeve.map(st).unwrap_or_default();
    if sleeve.is_some()
        && (ss.len() != 4 || ss[0].len() != 2 || ss[1].len() != 7 || ss[2].len() != 2)
    {
        return Err(fail(
            "lining",
            "裏地はふつうの袖のときだけ付けられます（フレア袖・カフス・パフスリーブ・袖口ゴムをやめてください）",
        ));
    }
    // 折り代（縫い代の元線が出来上がり線より下がっている分 + 縫い代）
    let hem_allowance = |p: &Piece| -> f64 {
        let low = |role: Role| {
            p.paths
                .iter()
                .filter(|q| q.role == role)
                .flat_map(geom::control_points)
                .map(|q| q.1)
                .fold(f64::MAX, f64::min)
        };
        low(Role::Stitch) - low(Role::AllowanceBase) + seam
    };
    let need = 2.0 * seam + 10.0;
    let sleeve_or_front = sleeve.unwrap_or(front);
    for (p, field, what, more) in [
        (
            front,
            "top_hem",
            "裾",
            "。ウエスト丈のときは「ウエストから下の丈」も入れてください",
        ),
        (
            back,
            "top_hem",
            "裾",
            "。ウエスト丈のときは「ウエストから下の丈」も入れてください",
        ),
        (sleeve_or_front, "sleeve_hem_allowance", "袖口", ""),
    ] {
        if !vest && hem_allowance(p) < need - 1e-6 {
            return Err(fail(
                field,
                format!(
                    "裏地を付けるときの{what}の折り代は {:.1} cm 以上にしてください（裏地を折り代に縫い付けます）{more}",
                    need / 10.0
                ),
            ));
        }
    }
    let pt = |q: P| Pt {
        x: Expr::mm(q.0),
        y: Expr::mm(q.1),
    };
    let poly = |role: Role, v: &[P]| Path {
        role,
        curve: Curve::Polyline {
            pts: v.iter().map(|&q| pt(q)).collect(),
            closed: false,
        },
    };
    let spline = |role: Role, v: &[P]| Path {
        role,
        curve: Curve::Spline {
            pts: v.iter().map(|&q| pt(q)).collect(),
        },
    };
    // 出来上がり線の並び（true = 曲線）から、出来上がり線と縫い代の元線（同じ形）を作る
    let outline = |segs: &[(bool, Vec<P>)]| -> Vec<Path> {
        let mut out = Vec::new();
        for role in [Role::Stitch, Role::AllowanceBase] {
            for (curved, v) in segs {
                out.push(if *curved {
                    spline(role, v)
                } else {
                    poly(role, v)
                });
            }
        }
        out
    };
    let notch = |a: P, b: P| poly(Role::Notch, &[a, b]);
    // 脇線（上 → 裾）: 上を `up` 上げ、下を縫い代の分だけ手前で止める
    let side_of = |side: &[P], up: f64| -> Option<Vec<P>> {
        let mut v = side.to_vec();
        let level = v.last()?.1 + hem_up;
        while v.len() >= 2 && v[v.len() - 2].1 <= level {
            v.pop();
        }
        if v.len() < 2 {
            return None;
        }
        let (a, b) = (v[v.len() - 2], v[v.len() - 1]);
        let k = (a.1 - level) / (a.1 - b.1);
        let n = v.len();
        v[n - 1] = (a.0 + k * (b.0 - a.0), level);
        v[0].1 += up;
        Some(v)
    };
    // 脇のスリット（C-23）: 裏地の脇線（上 → 裾。`side_of` で裾を縫い代の分だけ上げたもの）の裾の側を切り欠く。
    // `side0`・`hem0` は表の脇線（上 → 裾）と裾の線（脇 → 中心）
    let slit_cut = |side: &mut Vec<P>, side0: &[P], hem0: &[P]| -> Option<()> {
        if slit == 0.0 {
            return Some(());
        }
        let e = SIDE_SLIT_EXT;
        let (s, h1) = (*side0.last()?, *hem0.get(1)?);
        let n = side.len();
        let stop = s.1 + slit;
        if n < 2
            || (side[n - 1].0 - s.0).abs() > 1e-6
            || (side[n - 2].0 - s.0).abs() > 1e-6
            || side[n - 2].1 < stop + e - 1e-6
            || h1.0 > s.0 - e
        {
            return None;
        }
        let ym = s.1 + (h1.1 - s.1) * e / (s.0 - h1.0) + seam;
        side.truncate(n - 1);
        side.extend([(s.0, stop + e), (s.0 - e, stop), (s.0 - e, ym)]);
        Some(())
    };
    // ダーツ → タックの印: いちばん広い 2 点の x に、その高さから上下 20 mm の縦線
    let tucks = |p: &Piece, floor: f64| -> Vec<Path> {
        let mut out = Vec::new();
        for d in p.paths.iter().filter(|q| q.role == Role::Dart) {
            let c = geom::control_points(d);
            let by_x = |a: &&P, b: &&P| a.0.total_cmp(&b.0);
            let (Some(&l), Some(&r)) = (c.iter().min_by(by_x), c.iter().max_by(by_x)) else {
                continue;
            };
            if r.0 - l.0 < 1.0 {
                continue;
            }
            for q in [l, r] {
                let lo = (q.1 - JACKET_LINING_TUCK).max(floor);
                out.push(notch((q.0, lo), (q.0, q.1 + JACKET_LINING_TUCK)));
            }
        }
        out
    };
    let label = |p: &Piece, dx: f64, en: &str, ja: &str| -> Vec<Label> {
        p.labels
            .first()
            .cloned()
            .map(|l| Label {
                at: pt((l.at.x.value + dx, l.at.y.value)),
                text_en: en.into(),
                text_ja: ja.into(),
                ..l
            })
            .into_iter()
            .collect()
    };
    let grain_y = |p: &Piece, floor: f64| -> Option<(f64, f64)> {
        let g = p.paths.iter().find(|q| q.role == Role::Grain)?;
        let c = geom::control_points(g);
        let (a, b) = (c.first()?.1, c.last()?.1);
        Some((a.min(b).max(floor + 10.0), a.max(b)))
    };
    let (ub, us) = if vest {
        (0.0, 0.0)
    } else {
        JACKET_LINING_UNDERARM
    };

    // ---- 前
    // 前身頃と前見返しの線は輪郭の名前で引く（前端・衿ぐりの点の数は見ない）
    let cp = geom::control_points;
    let (Some(fo), Some(go)) = (
        outline::body_outline(front, Role::Stitch),
        outline::long_facing_outline(ffac, Role::Stitch),
    ) else {
        return Err(bad());
    };
    let (f_edge, f_sh, f_arm, f_side, f_hem) = (
        cp(fo.center),
        cp(fo.shoulder),
        cp(fo.armhole),
        cp(fo.side),
        cp(fo.hem),
    );
    let (g_sh, g_inner, g_drop) = (cp(go.shoulder), cp(go.inner), cp(go.drop));
    let hs_len = st(bfac).get(3).map_or(0, Vec::len);
    if g_inner.len() < 2 || g_drop.len() != 2 || f_side.len() < 2 {
        return Err(bad());
    }
    let dyf = f_sh[0].1 - g_sh[0].1;
    let up = |q: &P, dy: f64| (q.0, q.1 + dy);
    let mut inner: Vec<P> = g_inner.iter().map(|q| up(q, dyf)).collect();
    inner.reverse(); // 見返しの縦線の上 → 肩
    // 袖ぐり（通過点 4 個）・袖山（7 個）と取り違えない点の数であること（合印を付ける決まりが点の数で線を探す）
    if matches!(inner.len(), 4 | 7) || matches!(hs_len, 4 | 7) {
        return Err(bad());
    }
    let j = inner[0];
    let s1 = *inner.last().ok_or_else(bad)?;
    let sp = *f_sh.last().ok_or_else(bad)?;
    let wy = g_drop[1].1 + dyf; // 見返しの内側の線が裾に当たる高さ
    let mut arm = f_arm;
    arm.last_mut().ok_or_else(bad)?.1 += ub;
    let mut side = side_of(&f_side, ub).ok_or_else(bad)?;
    slit_cut(&mut side, &f_side, &f_hem).ok_or_else(bad)?;
    let side_end = *side.last().ok_or_else(bad)?;
    let mut hem = vec![side_end];
    hem.extend(
        f_hem
            .iter()
            .skip(1)
            .filter(|q| q.0 > j.0 + 1e-6)
            .map(|q| up(q, hem_up)),
    );
    hem.push((j.0, wy + hem_up));
    let mut paths = outline(&[
        (false, vec![(j.0, wy + hem_up), j]),
        (true, inner.clone()),
        (false, vec![s1, sp]),
        (true, arm),
        (false, side.clone()),
        (false, hem),
    ]);
    let side_min = side.iter().map(|q| q.0).fold(f64::MAX, f64::min);
    let dart_max = front
        .paths
        .iter()
        .filter(|q| q.role == Role::Dart)
        .flat_map(geom::control_points)
        .map(|q| q.0)
        .fold(j.0, f64::max);
    paths.extend(tucks(front, wy + hem_up));
    if let Some((a, b)) = grain_y(front, wy + hem_up) {
        let gx = (dart_max + side_min) / 2.0;
        paths.push(poly(Role::Grain, &[(gx, a), (gx, b)]));
    }
    if side.len() >= 3 {
        paths.push(notch(side[1], (side[1].0 - 5.0, side[1].1)));
    }
    let front_l = Piece {
        name: "FrontBodice".into(),
        paths,
        labels: label(
            front,
            (j.0 - f_edge[0].0) / 2.0,
            "FRONT LINING",
            "前身頃 裏地（ダーツはタック）",
        ),
        outside: (j.0 - 100.0, front.outside.1),
    };

    // ---- 後ろ
    let (bs, hs) = (st(back), st(bfac));
    // 後ろ中心は縦の 2 点か、ベンツつきの 5 点（裾 → 持ち出しの下 → 持ち出しの上 → ベンツ止まり → 衿ぐり）
    if bs.len() < 6
        || hs.len() < 4
        || hs[3].len() < 2
        || !matches!(bs[0].len(), 2 | 5)
        || bs[4].len() < 2
    {
        return Err(bad());
    }
    let cbx = bs[0][0].0;
    let vent = (bs[0].len() == 5).then(|| (bs[0][2], bs[0][3]));
    if (bs[0][bs[0].len() - 1].0 - cbx).abs() > 1e-6
        || vent.is_some_and(|(_, stop)| (stop.0 - cbx).abs() > 1e-6)
    {
        return Err(fail(
            "lining",
            "後ろ中心が縦の直線ではないので、裏地を作れません（後ろ中心の点の編集を取り消してください）",
        ));
    }
    let dyb = bs[2][0].1 - hs[2][0].1;
    let mut inner: Vec<P> = hs[3].iter().map(|q| up(q, dyb)).collect();
    inner.reverse(); // 後ろ中心 → 肩
    let top = inner[0];
    let s1 = *inner.last().ok_or_else(bad)?;
    let sp = *bs[2].last().ok_or_else(bad)?;
    let mut arm = bs[3].clone();
    arm.last_mut().ok_or_else(bad)?.1 += ub;
    let mut side = side_of(&bs[4], ub).ok_or_else(bad)?;
    slit_cut(&mut side, &bs[4], &bs[5]).ok_or_else(bad)?;
    let side_end = *side.last().ok_or_else(bad)?;
    let px = cbx - JACKET_LINING_PLEAT;
    let hem_cb = bs[5].last().ok_or_else(bad)?.1 + hem_up;
    let mut hem = vec![side_end];
    let n5 = bs[5].len();
    hem.extend(bs[5][1..n5 - 1].iter().map(|q| up(q, hem_up)));
    // ベンツ（J-18）: 左右同じ形で裁つ。後ろ中心の線は、ベンツ止まりの高さまできせ、そこから持ち出しの端へ下りる
    // （持ち出しの側 = 右後ろの形）。見返しの側（左後ろ）は、折り返した持ち出しの端に合う線（点線）で切り落とす
    let hx = vent.map_or(px, |(out, _)| out.0);
    hem.push((hx, hem_cb));
    let cb_line = match vent {
        Some((out, stop)) => vec![(out.0, hem_cb), out, (px, stop.1), (px, top.1), top],
        None => vec![(px, hem_cb), (px, top.1), top],
    };
    let mut paths = outline(&[
        (false, cb_line),
        (true, inner),
        (false, vec![s1, sp]),
        (true, arm),
        (false, side.clone()),
        (false, hem),
    ]);
    paths.extend(tucks(back, hem_cb));
    if let Some((a, b)) = grain_y(back, hem_cb) {
        let g = back
            .paths
            .iter()
            .find(|q| q.role == Role::Grain)
            .map(|q| geom::control_points(q)[0].0)
            .unwrap_or(cbx + 50.0);
        paths.push(poly(Role::Grain, &[(g, a), (g, b)]));
    }
    // きせの合印: 後ろ中心の位置（上端と裾）、ウエスト（外へ出した端）、脇のウエスト
    paths.push(notch((cbx, top.1 - 0.1), (cbx, top.1 - 5.1)));
    paths.push(notch((cbx, hem_cb + 0.1), (cbx, hem_cb + 5.1)));
    if hem_cb < -5.0 {
        paths.push(notch((px, 0.0), (px + 5.0, 0.0)));
    }
    if side.len() >= 3 {
        paths.push(notch(side[1], (side[1].0 - 5.0, side[1].1)));
    }
    if let Some((out, stop)) = vent {
        let fx = 2.0 * cbx - out.0;
        paths.push(poly(Role::Dart, &[(px, stop.1), (fx, out.1), (fx, hem_cb)]));
    }
    let back_ja = if vent.is_some() {
        "後ろ身頃 裏地（後ろ中心にきせ 1 cm・ダーツはタック・左は点線が縫い線）"
    } else {
        "後ろ身頃 裏地（後ろ中心にきせ 1 cm・ダーツはタック）"
    };
    let back_l = Piece {
        name: "BackBodice".into(),
        paths,
        labels: label(back, 0.0, "BACK LINING", back_ja),
        outside: (back.outside.0, back.outside.1),
    };

    // ---- 袖（ベストは作らない）
    let mut lin = vec![front_l, back_l];
    if let Some(sleeve) = sleeve {
        let mut cap = ss[1].clone();
        for (i, q) in cap.iter_mut().enumerate() {
            let t = (3.0 - i as f64).abs() / 3.0; // 頂点 0 → 袖下 1
            q.1 += JACKET_LINING_CAP + (us - JACKET_LINING_CAP) * t;
        }
        // 袖下の線（袖口の端 → 袖下の上）: 袖口は元の線の上で縫い代の分だけ上、上は上げた袖山の端
        let lift = |hem: P, top: P| -> P {
            let k = seam / (top.1 - hem.1);
            (hem.0 + k * (top.0 - hem.0), hem.1 + seam)
        };
        let (h0, h1) = (lift(ss[0][0], ss[0][1]), lift(ss[2][1], ss[2][0]));
        let mut paths = outline(&[
            (false, vec![h0, cap[0]]),
            (true, cap.clone()),
            (false, vec![cap[6], h1]),
            (false, vec![h1, h0]),
        ]);
        if let Some(g) = sleeve.paths.iter().find(|q| q.role == Role::Grain) {
            paths.push(poly(Role::Grain, &geom::control_points(g)));
        }
        paths.push(notch(
            (cap[3].0, cap[3].1 - 0.1),
            (cap[3].0, cap[3].1 - 5.1),
        ));
        // 袖山の合印（表の袖と同じ通過点 1・5・4、内向き）
        let sm = geom::spline_points(&cap, geom::PER);
        for i in [1usize, 5, 4] {
            let k = i * geom::PER;
            let (a, b) = (sm[k - 1], sm[k + 1]);
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
            let (nx, ny) = ((b.1 - a.1) / l, -(b.0 - a.0) / l);
            let q = sm[k];
            paths.push(notch(
                (q.0 + 0.1 * nx, q.1 + 0.1 * ny),
                (q.0 + 5.1 * nx, q.1 + 5.1 * ny),
            ));
        }
        let sleeve_l = Piece {
            name: "Sleeve".into(),
            paths,
            labels: label(sleeve, 0.0, "SLEEVE LINING", "袖 裏地"),
            outside: sleeve.outside,
        };

        // 袖ぐりの合印は表と同じ決まりで、裏地の袖山と袖ぐりから付ける（名前は付けてから変える）
        lin.push(sleeve_l);
        armhole_notches(&mut lin);
    }
    for (p, n) in lin
        .iter_mut()
        .zip(["FrontJacketLining", "BackJacketLining", "SleeveLining"])
    {
        p.name = n.into();
    }
    let top = lin
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .map(|q| q.1)
        .fold(f64::MIN, f64::max);
    let dy = top_to - (top + seam);
    for p in &mut lin {
        shift_y(p, dy);
    }
    Ok(lin)
}

/// ジャケットの 2 枚袖（仮の決め J-24〜J-27）: 袖（`Sleeve`）と袖の裏地（`SleeveLining`、あれば）を、
/// 同じ高さのひじで外袖と内袖に分けて入れ替える。裏地の袖口の出来上がり線は表より縫い代の分だけ上にある。
/// 袖口のあき（`vent` は長さ、0 でなし。J-28〜）は表の外袖・内袖だけに付ける（あきみせなので、裏地はあきのない形のまま）。
fn split_jacket_sleeves(
    pieces: &mut Vec<Piece>,
    seam: f64,
    vent: f64,
) -> Result<(), (String, String)> {
    let i = pieces
        .iter()
        .position(|p| p.name == "Sleeve")
        .ok_or_else(|| fail("two_piece_sleeve", "袖がありません"))?;
    let elbow = pattern_core::twopiece::elbow_height(&pieces[i]).ok_or_else(|| {
        fail(
            "two_piece_sleeve",
            "2 枚袖はふつうの袖のときだけ作れます（フレア袖・カフス・パフスリーブ・袖口ゴムをやめてください）",
        )
    })?;
    let (up, un) = two_piece_sleeve_vent(
        &pieces[i],
        elbow,
        &TwoPieceNames {
            upper: ("UpperSleeve", "UPPER SLEEVE", "外袖"),
            under: ("UnderSleeve", "UNDER SLEEVE", "内袖"),
        },
        vent,
    )?;
    pieces.splice(i..=i, [up, un]);
    if let Some(i) = pieces.iter().position(|p| p.name == "SleeveLining") {
        let (up, un) = two_piece_sleeve(
            &pieces[i],
            elbow - seam,
            &TwoPieceNames {
                upper: ("UpperSleeveLining", "UPPER SLEEVE LINING", "外袖 裏地"),
                under: ("UnderSleeveLining", "UNDER SLEEVE LINING", "内袖 裏地"),
            },
        )?;
        pieces.splice(i..=i, [up, un]);
    }
    Ok(())
}

/// 巻きスカートの前（表・裏地）: 前中心の線を重なり `ov` の分だけ外へ出し、前中心のウエストと裾に合印を付ける。
fn wrap_front(front: &mut Piece, ov: f64) {
    let pt = |x: f64, y: f64| Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    };
    let notch = |a: (f64, f64), b: (f64, f64)| Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: vec![pt(a.0, a.1), pt(b.0, b.1)],
            closed: false,
        },
    };
    // 前中心の線（出来上がり線・縫い代の元線とも最後の線、x = 0 の縦線）を、重なりの分だけ外へ出した 3 辺に置き換える
    for role in [Role::Stitch, Role::AllowanceBase] {
        let Some(q) = front.paths.iter_mut().filter(|q| q.role == role).last() else {
            continue;
        };
        let c = geom::control_points(q);
        let (top, hem) = (c[0].1.max(c[c.len() - 1].1), c[0].1.min(c[c.len() - 1].1));
        q.curve = Curve::Polyline {
            pts: vec![pt(0.0, top), pt(-ov, top), pt(-ov, hem), pt(0.0, hem)],
            closed: false,
        };
        if role == Role::Stitch {
            // 前中心の合印（ウエストと裾）
            front.paths.push(notch((0.0, top - 0.1), (0.0, top - 5.1)));
            front.paths.push(notch((0.0, hem + 0.1), (0.0, hem + 5.1)));
        }
    }
}

/// A ラインを巻きスカートにする: 前の前中心を外へ `ov` だけまっすぐ出し（左右 2 枚）、ベルトを前の端から端まで
/// （2 ×（前 + 後ろ）+ 2·ov）に作り直し、ひも 2 本を足す。`f`・`b` は半身のウエストの縫い目。
fn wrap_skirt(
    ps: &mut Vec<Piece>,
    ov: f64,
    f: f64,
    b: f64,
    belt_h: f64,
) -> Result<(), (String, String)> {
    let max = WRAP_MAX.min((f / 10.0).floor() * 10.0);
    if !ov.is_finite() || ov < WRAP_MIN || ov > max {
        return Err(fail(
            "wrap_overlap",
            format!(
                "前の重なりは 0（なし）か {:.0}〜{:.0} cm（前のウエストの幅まで）にしてください",
                WRAP_MIN / 10.0,
                max / 10.0
            ),
        ));
    }
    let pt = |x: f64, y: f64| Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    };
    let notch = |a: (f64, f64), b: (f64, f64)| Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: vec![pt(a.0, a.1), pt(b.0, b.1)],
            closed: false,
        },
    };
    let front = ps
        .iter_mut()
        .find(|p| p.name == "FrontSkirt")
        .ok_or_else(|| fail("", "前スカートがありません"))?;
    wrap_front(front, ov);
    for l in &mut front.labels {
        l.text_ja = format!(
            "前スカート（左右 2 枚、前中心から {:.0} cm 重ねる）",
            ov / 10.0
        );
    }
    // ヨーク付き: 前ヨークも同じだけ前中心を伸ばす（ヨークの縫い目で前中心の合印が合う）
    if let Some(y) = ps.iter_mut().find(|p| p.name == "FrontYoke") {
        wrap_front(y, ov);
        for l in &mut y.labels {
            l.text_ja = format!(
                "前ヨーク（左右 2 枚、前中心から {:.0} cm 重ねる）",
                ov / 10.0
            );
        }
    }
    // ベルト: 左端から ov で前中心、前、脇、後ろ中心、脇、前中心、右端まで ov
    let Some(i) = ps.iter().position(|p| p.name == "Waistband") else {
        return Ok(());
    };
    let y0 = geom::contour(&ps[i], Role::Stitch, geom::PER)
        .iter()
        .map(|q| q.1)
        .fold(f64::MAX, f64::min);
    let l = 2.0 * (f + b) + 2.0 * ov;
    let mut belt = waistband_piece(Expr::mm(l), Expr::mm(belt_h), Expr::mm(y0));
    for x in [
        ov,
        ov + f,
        ov + f + b,
        ov + f + 2.0 * b,
        ov + 2.0 * f + 2.0 * b,
    ] {
        belt.paths.push(notch((x, y0 + 0.1), (x, y0 + 5.1)));
    }
    ps[i] = belt;
    // ひも: 下になる前の端から後ろを回って結べる長さ（60 cm 以上）。出来上がり幅 2 cm（布は 4 cm で二つ折り）
    let tl = (f - ov + 2.0 * b + 450.0).max(600.0);
    let mut tie = waistband_piece(
        Expr::mm(tl),
        Expr::mm(40.0),
        Expr::mm(y0 - 2.0 * belt_h - 60.0),
    );
    tie.name = "Tie".into();
    for lb in &mut tie.labels {
        lb.text_en = "TIE".into();
        lb.text_ja = "ひも（2 本）".into();
    }
    ps.push(tie);
    Ok(())
}

/// パンツの前あき（ポケットの付け位置を決めた後に足す。印の点線がダーツと見なされないように）。
fn add_fly(values: &Value, pieces: &mut Vec<Piece>) -> Result<(), (String, String)> {
    let mut on = 0.0;
    read_into(values, [("front_fly", &mut on)]);
    if on < 0.5 {
        return Ok(());
    }
    if elastic_on(values) {
        return Err(fail(
            "front_fly",
            "前あきとゴム入りウエストは同時に使えません",
        ));
    }
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontPants")
        .ok_or_else(|| fail("", "前パンツがありません"))?;
    let (mut facing, mut shield) = front_fly(front)?;
    let edge = |p: &Piece, right: bool| {
        let c = geom::contour(p, Role::AllowanceBase, geom::PER);
        if right {
            c.iter().map(|q| q.0).fold(f64::MIN, f64::max)
        } else {
            c.iter().map(|q| q.0).fold(f64::MAX, f64::min)
        }
    };
    let r = pieces
        .iter()
        .filter(|p| p.name != "Pocket" && p.name != "BackPocket" && p.name != "PocketFlap")
        .map(|p| edge(p, true))
        .fold(f64::MIN, f64::max);
    let dx = r + 100.0 - edge(&facing, false);
    shift_x(&mut facing, dx);
    let dx = edge(&facing, true) + 80.0 - edge(&shield, false);
    shift_x(&mut shield, dx);
    pieces.extend([facing, shield]);
    Ok(())
}

/// 後ろポケットの大きさ（mm、仮）。ヒップ 840 mm 未満は小さく（back_pocket_size）。
const BACK_POCKET: (f64, f64) = (130.0, 140.0);

/// 後ろポケットの幅・高さ・倍率（仮の決め B-27）: ヒップ 840 mm（婦人 5 号）以上は 13 × 14 cm、小さいと幅をヒップに
/// 比例させて 5 mm 単位に丸め（6 cm まで）、倍率 = 幅 / 13 cm、高さ = 14 cm × 倍率を 5 mm 単位に丸める。
fn back_pocket_size(hip: f64) -> (f64, f64, f64) {
    let r5 = |x: f64| (x / 5.0).round() * 5.0;
    let w = r5(BACK_POCKET.0 * (hip / 840.0).min(1.0)).max(60.0);
    let k = w / BACK_POCKET.0;
    (w, r5(BACK_POCKET.1 * k), k)
}
/// フラップ: 付け線はポケットの口から 15 mm 上、高さ 55 mm、下の山の深さ 15 mm。
const FLAP_ABOVE: f64 = 15.0;
const FLAP_H: f64 = 55.0;
const FLAP_POINT: f64 = 15.0;

/// ポケットのフラップの布（出来上がり線）。左下の角の高さ y0、左端 x0、幅 `w`。上の辺が付け線。
/// 高さ・山の深さ・地の目は k 倍（小さい胸ポケット・後ろポケット用、仮の決め B-26・B-27）。
fn flap_piece_scaled(w: f64, x0: f64, y0: f64, k: f64) -> Piece {
    let (flap_h, flap_point) = (FLAP_H * k, FLAP_POINT * k);
    let m = |x: f64, y: f64| Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    };
    let outline = || {
        vec![
            m(x0, y0 + flap_h),
            m(x0, y0 + flap_point),
            m(x0 + w / 2.0, y0),
            m(x0 + w, y0 + flap_point),
            m(x0 + w, y0 + flap_h),
        ]
    };
    let poly = |role: Role, pts: Vec<Pt>, closed: bool| Path {
        role,
        curve: Curve::Polyline { pts, closed },
    };
    Piece {
        name: "PocketFlap".into(),
        paths: vec![
            poly(Role::Stitch, outline(), true),
            poly(Role::AllowanceBase, outline(), true),
            poly(
                Role::Grain,
                vec![
                    m(x0 + w * 0.25, y0 + 20.0 * k),
                    m(x0 + w * 0.25, y0 + flap_h - 8.0 * k),
                ],
                false,
            ),
            poly(
                Role::Notch,
                vec![
                    m(x0 + w / 2.0, y0 + flap_h),
                    m(x0 + w / 2.0, y0 + flap_h - 5.0),
                ],
                false,
            ),
        ],
        labels: vec![Label {
            at: m(x0 + w * 0.6, y0 + flap_h * 0.55),
            text_en: "FLAP".into(),
            text_ja: "フラップ（上が付け側）".into(),
            height: 4.0,
        }],
        outside: (x0 - 100.0, y0 - 100.0),
    }
}

/// 斜めの口の脇ポケットの袋布と向こう布を、すべてのパーツの右に並べて足す（袋布は 10 cm、向こう布はその 8 cm 右）。
fn place_side_pocket(ps: &mut Vec<Piece>, mut bag: Piece, mut facing: Piece) {
    let right = |pcs: &[&Piece]| {
        pcs.iter()
            .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
            .map(|q| q.0)
            .fold(f64::MIN, f64::max)
    };
    let left = |p: &Piece| {
        geom::contour(p, Role::AllowanceBase, geom::PER)
            .iter()
            .map(|q| q.0)
            .fold(f64::MAX, f64::min)
    };
    let r = right(&ps.iter().collect::<Vec<_>>());
    let dx = r + 100.0 - left(&bag);
    shift_x(&mut bag, dx);
    let r = right(&[&bag]);
    let dx = r + 80.0 - left(&facing);
    shift_x(&mut facing, dx);
    ps.extend([bag, facing]);
}

/// パンツの後ろポケット: 後ろパンツのウエストから 80 mm 下（ダーツの先にかかってもよい）に付け位置の印と、
/// ポケットのパーツ（前のポケットの右、同じ高さ）。
fn add_back_pocket(
    values: &Value,
    seam: f64,
    pieces: &mut Vec<Piece>,
    warns: &mut Vec<(String, String)>,
) -> Result<(), (String, String)> {
    let (mut on, mut flap) = (0.0, 0.0);
    read_into(
        values,
        [("back_pocket", &mut on), ("pocket_flap", &mut flap)],
    );
    let flap = flap >= 0.5;
    if flap && on < 0.5 {
        return Err(fail(
            "pocket_flap",
            "フラップは後ろポケットと一緒に使ってください",
        ));
    }
    if on < 0.5 {
        return Ok(());
    }
    let mut hip = 0.0;
    read_into(values, [("hip", &mut hip)]);
    let (w, h, k) = if hip > 0.0 {
        back_pocket_size(hip)
    } else {
        (BACK_POCKET.0, BACK_POCKET.1, 1.0)
    };
    // 前のポケットがあれば、その上端と同じ高さで右に
    let fold = (pattern_core::pocket::TOP_FOLD - seam).max(0.0);
    let (x0, y0) = match pieces.iter().find(|p| p.name == "Pocket") {
        Some(fp) => {
            let c = geom::contour(fp, Role::Stitch, geom::PER);
            let r = c.iter().map(|q| q.0).fold(f64::MIN, f64::max);
            let b = c.iter().map(|q| q.1).fold(f64::MAX, f64::min);
            (r + 100.0 + 2.0 * seam, b)
        }
        None => {
            let low = pieces
                .iter()
                .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                .map(|q| q.1)
                .fold(0.0, f64::min);
            (0.0, low - seam - 150.0 - h - fold - seam)
        }
    };
    let pieces_has_yoke = pieces.iter().any(|p| p.name == "BackYoke");
    if let Some(back) = pieces.iter_mut().find(|p| p.name == "BackPants") {
        let mut probe = back.clone();
        probe.paths.retain(|p| p.role != Role::Dart);
        // 後ろヨークがあれば、口はヨーク線から 35 mm 下（弦はヨークなしと同じ高さで取り、ポケットの中心をそろえる）
        let yoke = pieces_has_yoke;
        // フラップとヨークを一緒に使うときは、フラップの付け線がヨークの縫い代にかからないよう口を下げる
        let drop = match (yoke, flap) {
            (true, true) => (80.0 * k, 55.0 * k),
            (true, false) => (80.0 * k, 35.0 * k),
            _ => (80.0 * k, 80.0 * k),
        };
        match pocket_spots(&probe, w, h, &[0.5], true, drop, (false, 0.0)) {
            Some(spots) => {
                for (x, y) in spots {
                    back.paths.extend(placement_marks(x, y, w, h));
                    if flap {
                        // フラップの付け線の位置: 口から 15 mm 上、両端（ポケットの 3 mm 外）と中央に短い印
                        let fy = y + FLAP_ABOVE * k;
                        for fx in [x - 3.0, x + w / 2.0, x + w + 3.0] {
                            back.paths.push(Path {
                                role: Role::Notch,
                                curve: Curve::Polyline {
                                    pts: vec![
                                        Pt {
                                            x: Expr::mm(fx),
                                            y: Expr::mm(fy),
                                        },
                                        Pt {
                                            x: Expr::mm(fx),
                                            y: Expr::mm(fy - 6.0),
                                        },
                                    ],
                                    closed: false,
                                },
                            });
                        }
                    }
                }
            }
            None => warns.push(fail(
                "back_pocket",
                "後ろポケットが後ろパンツに収まらないので、付け位置の印を付けていません",
            )),
        }
    }
    let mut bp = pocket_piece(w, h, seam, x0, y0);
    bp.name = "BackPocket".into();
    for l in &mut bp.labels {
        l.text_ja = "後ろポケット".into();
        l.text_en = "BACK POCKET".into();
    }
    if flap {
        let r = geom::contour(&bp, Role::AllowanceBase, geom::PER)
            .iter()
            .map(|q| q.0)
            .fold(f64::MIN, f64::max);
        pieces.push(flap_piece_scaled(w + 6.0, r + 100.0 + seam, y0, k));
    }
    pieces.push(bp);
    Ok(())
}

/// 前後身頃の半身のウエストの縫い目の長さ（出来上がり線のウエストの長さ − ダーツの口の幅）。
/// 袖の柄の基準点（袖の座標）: x = 袖山の頂点、y = 袖の前の合印の高さ − 前身頃の袖ぐりの合印の高さ
/// （袖ぐりの合印がなければ 袖下の高さ − 前身頃の脇の上の高さ）。
/// 前身頃の仕上がり線 3 本目（0 始まり、袖ぐり）の終わりが 4 本目（脇）の始まりと同じで、袖に 7 点の
/// 仕上がり線のスプライン（袖山）があるときだけ（仮の決め: 袖下で合わせる）。
fn sleeve_match(pieces: &[Piece]) -> Option<(f64, f64)> {
    let stitch = |name: &str| -> Option<Vec<Vec<geom::P>>> {
        let p = pieces.iter().find(|p| p.name == name)?;
        Some(
            p.paths
                .iter()
                .filter(|q| q.role == Role::Stitch)
                .map(geom::control_points)
                .collect(),
        )
    };
    let body = stitch("FrontBodice")?;
    let (arm, side) = (body.get(3)?, body.get(4)?);
    let (a, b) = (*arm.last()?, *side.first()?);
    if (a.0 - b.0).hypot(a.1 - b.1) > 1e-6 {
        return None;
    }
    let cap = pieces
        .iter()
        .find(|p| p.name == "Sleeve")?
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch && matches!(q.curve, Curve::Spline { .. }))
        .map(geom::control_points)
        .find(|c| c.len() == 7)?;
    // 前の合印で合わせる: 袖山の前の合印（通過点 1）と、前身頃の袖ぐりの合印（armhole_notches が脇の上から
    // 同じ弧長に付けたもの、線の始まりは曲線の 0.1 mm 内）。袖ぐりの合印がなければ袖下で
    let arm = body.get(3)?;
    let arm_s = geom::spline_points(arm, geom::PER);
    let front_notch = pieces
        .iter()
        .find(|p| p.name == "FrontBodice")?
        .paths
        .iter()
        .filter(|q| q.role == Role::Notch)
        .map(geom::control_points)
        .filter(|n| n.len() == 2 && geom::nearest_on(&arm_s, n[0]).0 < 0.2)
        .map(|n| n[0].1 + (n[0].1 - n[1].1) * 0.02)
        .next();
    let m = match front_notch {
        Some(yb) => (cap[3].0, cap[1].1 - yb),
        None => (cap[3].0, cap[0].1.min(cap[6].1) - a.1),
    };
    (m.0.is_finite() && m.1.is_finite()).then_some(m)
}

/// T シャツの柄の基準点: 前・後ろは全身のパーツなので地の目線（中心）の x と y = 0、袖は地の目線の x と
/// 袖下の高さ − 身頃の脇の上の高さ（身頃の地の目線の上端 = 脇の上）。袖下は仕上がり線 0 本目の終わりで、
/// 最後から 2 本目の始まりと同じ高さのときだけ。
fn tee_match(pieces: &[Piece]) -> Vec<(&'static str, (f64, f64))> {
    let grain = |name: &str| -> Option<Vec<geom::P>> {
        let p = pieces.iter().find(|p| p.name == name)?;
        let g = geom::control_points(p.paths.iter().find(|q| q.role == Role::Grain)?);
        (g.len() == 2 && (g[0].0 - g[1].0).abs() < 1e-6).then_some(g)
    };
    let (Some(f), Some(b)) = (grain("FrontTee"), grain("BackTee")) else {
        return Vec::new();
    };
    let armpit = f[0].1.max(f[1].1);
    let mut out = vec![("FrontTee", (f[0].0, 0.0)), ("BackTee", (b[0].0, 0.0))];
    let sleeve = (|| {
        let g = grain("TeeSleeve")?;
        let st: Vec<Vec<geom::P>> = pieces
            .iter()
            .find(|p| p.name == "TeeSleeve")?
            .paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .map(geom::control_points)
            .collect();
        let a = *st.first()?.last()?;
        let c = *st.get(st.len().checked_sub(2)?)?.first()?;
        ((a.1 - c.1).abs() < 1e-6).then_some((g[0].0, a.1 - armpit))
    })();
    if let Some(s) = sleeve {
        out.push(("TeeSleeve", s));
    }
    out
}

/// T シャツの前のポケット（カンガルーポケット、仮の決め B-24）: 前身頃の中央、裾の縫い目線から 3 cm 上（裾の折り代 + 1 cm 以上）に下辺。
/// 幅 = 前身頃の裾幅の 0.6 倍、深さ = 前身頃の丈（裾からいちばん高い点）の 0.3 倍（22 cm まで）。両脇の下 1/4 は縦、
/// その上は幅の 0.18 倍だけ内へ斜めに上がる口（手を入れる所）。1 枚裁ち。前身頃に角の付け位置の印。
fn add_kangaroo(pieces: &mut Vec<Piece>, seam: f64, hem: f64) -> Result<(), (String, String)> {
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontTee")
        .ok_or_else(|| fail("kangaroo", "前身頃が見つかりません"))?;
    let st = geom::contour(front, Role::Stitch, geom::PER);
    let (x0, x1, y0, y1) = st
        .iter()
        .fold((f64::MAX, f64::MIN, f64::MAX, f64::MIN), |a, q| {
            (a.0.min(q.0), a.1.max(q.0), a.2.min(q.1), a.3.max(q.1))
        });
    let cx = (x0 + x1) / 2.0;
    // 裾の幅: 裾の線（いちばん下）の高さの点の左右の端
    let xs: Vec<f64> = st.iter().filter(|q| q.1 < y0 + 1.0).map(|q| q.0).collect();
    let hem_w =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    let w = (0.6 * hem_w).round();
    let h = (0.3 * (y1 - y0)).min(220.0).round();
    let (side, inset) = (0.25 * h, (0.18 * w).round());
    // 裾の折り代のステッチより 1 cm 上（既定の折り代 2.5 cm では 3 cm 上）
    let yb = y0 + (hem + 10.0).max(30.0);
    let mk = |pts: &[(f64, f64)]| Path {
        role: Role::Notch,
        curve: Curve::Polyline {
            pts: pts.iter().map(|&(x, y)| pt_mm(x, y)).collect(),
            closed: false,
        },
    };
    let l = 8.0;
    let (xl, xr, yt) = (cx - w / 2.0, cx + w / 2.0, yb + h);
    front.paths.extend([
        mk(&[
            (xl + 3.0 + l, yb + 3.0),
            (xl + 3.0, yb + 3.0),
            (xl + 3.0, yb + 3.0 + l),
        ]),
        mk(&[
            (xr - 3.0 - l, yb + 3.0),
            (xr - 3.0, yb + 3.0),
            (xr - 3.0, yb + 3.0 + l),
        ]),
        mk(&[
            (xl + inset + 3.0 + l, yt - 3.0),
            (xl + inset + 3.0, yt - 3.0),
        ]),
        mk(&[
            (xr - inset - 3.0 - l, yt - 3.0),
            (xr - inset - 3.0, yt - 3.0),
        ]),
    ]);
    // ポケットのパーツ（ほかのパーツの下に置く）
    let low = pieces
        .iter()
        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
        .fold(f64::MAX, |a, q| a.min(q.1));
    let (px, py) = (x0, low - 2.0 * seam - 40.0 - h);
    let out = [
        (px, py),
        (px + w, py),
        (px + w, py + side),
        (px + w - inset, py + h),
        (px + inset, py + h),
        (px, py + side),
        (px, py),
    ];
    let poly = |role: Role| Path {
        role,
        curve: Curve::Polyline {
            pts: out.iter().map(|&(x, y)| pt_mm(x, y)).collect(),
            closed: false,
        },
    };
    let grain = Path {
        role: Role::Grain,
        curve: Curve::Polyline {
            pts: vec![
                pt_mm(px + w / 2.0, py + 0.2 * h),
                pt_mm(px + w / 2.0, py + 0.8 * h),
            ],
            closed: false,
        },
    };
    pieces.push(Piece {
        name: "KangarooPocket".into(),
        paths: vec![poly(Role::Stitch), poly(Role::AllowanceBase), grain],
        labels: vec![Label {
            at: pt_mm(px + w / 2.0, py + 0.5 * h),
            text_en: "KANGAROO POCKET".into(),
            text_ja: "前のポケット（口は折ってステッチ）".into(),
            height: 6.0,
        }],
        outside: (px + w / 2.0, py - 100.0),
    });
    Ok(())
}

fn pt_mm(x: f64, y: f64) -> Pt {
    Pt {
        x: Expr::mm(x),
        y: Expr::mm(y),
    }
}

fn waist_seams(pieces: &[Piece]) -> Result<(f64, f64), (String, String)> {
    let one = |name: &str| -> Result<f64, (String, String)> {
        let p = pieces
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| fail("", "身頃がありません"))?;
        let st: Vec<&Path> = p.paths.iter().filter(|q| q.role == Role::Stitch).collect();
        let w = st
            .last()
            .ok_or_else(|| fail("", "ウエストの線がありません"))?;
        let pts = geom::control_points(w);
        let total = geom::length(&pts);
        // ダーツ: ウエスト（y が 20 mm 以下）に口のあるもの
        let mouth: f64 = p
            .paths
            .iter()
            .filter(|q| q.role == Role::Dart)
            .map(geom::control_points)
            .filter(|d| d.len() == 3 && d[0].1 < 20.0 && d[2].1 < 20.0)
            .map(|d| (d[0].0 - d[2].0).hypot(d[0].1 - d[2].1))
            .sum();
        // 前は出来上がり線がダーツの口（線分）を通り、後ろは口をまたぐ 1 本の線。どちらも口の幅を引く
        Ok(total - mouth)
    };
    Ok((one("FrontBodice")?, one("BackBodice")?))
}

/// 切り替えなしのシャツワンピース（仮の決め B-48）: 前身頃のボタンの印を、台衿のボタン（高さのまん中）から同じ間隔で
/// `buttons` 個、いちばん下が裾の 15 cm 上に来る印に置き換える。返すのは間隔と身頃のボタンの数。
fn shirt_dress_buttons(
    pieces: &mut [Piece],
    values: &Value,
    buttons: usize,
    open_collar: bool,
) -> Result<(f64, usize), (String, String)> {
    let (lo, hi) = dress::STRAIGHT_BUTTONS_RANGE;
    if !(lo..=hi).contains(&buttons) {
        return Err(fail(
            "buttons",
            if open_collar {
                format!("シャツワンピースのボタンの数は {lo}〜{hi} 個にしてください")
            } else {
                format!(
                    "シャツワンピースのボタンの数は {lo}〜{hi} 個にしてください（台衿のボタンは数えません）"
                )
            },
        ));
    }
    let mut stand = ShirtCollarOptions::default().stand_height;
    read_into(values, [("stand_height", &mut stand)]);
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontBodice")
        .ok_or_else(|| fail("", "前身頃がありません"))?;
    // 身頃は仮に 2 個（1 個目は衿ぐりの前中心から `SHIRT_FIRST_BUTTON` 下）で作ってある。前端の下の端が裾の高さ
    let first = lapel::button_heights(front)
        .into_iter()
        .fold(f64::MIN, f64::max);
    let hem = outline::body_outline(front, Role::Stitch)
        .map(|o| geom::control_points(o.center)[0].1)
        .ok_or_else(|| fail("", "前身頃の線が足りません"))?;
    if first == f64::MIN || !stand.is_finite() {
        return Err(fail("buttons", "前身頃のボタンの印が見つかりません"));
    }
    // 開衿（仮の決め B-54）: 台衿のボタンがないので、1 個目（折り返り止まり）から同じ間隔で、いちばん下は同じく裾の 15 cm 上
    let (pitch, ys) = if open_collar {
        let (pitch, mut ys) = dress::straight_button_heights(first, hem, buttons - 1);
        ys.insert(0, first);
        (pitch, ys)
    } else {
        let top = first + SHIRT_FIRST_BUTTON + 0.5 * stand;
        dress::straight_button_heights(top, hem, buttons)
    };
    if pitch < dress::BUTTON_PITCH_MIN {
        return Err(fail(
            "buttons",
            "ボタンの間が 4 cm より狭くなります。ボタンの数を減らすか、丈を長くしてください",
        ));
    }
    lapel::set_buttons(front, &ys);
    Ok((pitch, buttons))
}

/// 開衿（仮の決め B-51・B-56）にするか。一緒に使えない欄（ボタンダウン・表前立て）が入っていれば止める。
fn open_collar_on(values: &Value) -> Result<bool, (String, String)> {
    let (mut on, mut bd, mut plk) = (0.0, 0.0, 0.0);
    read_into(
        values,
        [
            ("open_collar", &mut on),
            ("button_down", &mut bd),
            ("front_placket", &mut plk),
        ],
    );
    if on < 0.5 {
        return Ok(false);
    }
    if bd >= 0.5 {
        return Err(fail(
            "button_down",
            "ボタンダウンは開衿と一緒に使えません（開衿は衿を開いて着るので、衿先を留めません）",
        ));
    }
    if plk >= 0.5 {
        return Err(fail(
            "front_placket",
            "表前立ては開衿と一緒に使えません（開衿は前端を見返しごと折り返します）",
        ));
    }
    Ok(true)
}

/// シャツワンピースの脇スリット（仮の決め B-49）: コートの脇のスリット（C-21・C-22）と同じ作り（脇線で折り返す
/// 幅 4 cm の見返しと、スリット止まりの合印）を前後の身頃の脇に付ける。長さは 10〜40 cm で、見返しの上の端が
/// 腰の高さ（ウエストから 20 cm 下）の 5 cm 下より下（脇がまっすぐな所）。`back_side` は後ろ身頃の脇の線の番号。
fn shirt_side_slit(
    pieces: &mut [Piece],
    below: f64,
    slit: f64,
    back_side: usize,
) -> Result<(), (String, String)> {
    const F: &str = "shirt_side_slit";
    let (min, hi) = SIDE_SLIT_RANGE;
    let need = HIP_DEPTH + SIDE_SLIT_HIP + SIDE_SLIT_EXT;
    let max = (below - need).min(hi);
    if max < min {
        return Err(fail(
            F,
            format!(
                "丈が短いので脇スリットを作れません（0 にするか、ウエストから下の丈を {:.0} cm 以上にしてください）",
                (min + need) / 10.0
            ),
        ));
    }
    if !slit.is_finite() || !(min..=max).contains(&slit) {
        return Err(fail(
            F,
            format!(
                "脇スリットの長さは 0（なし）か {:.0}〜{:.1} cm にしてください（今の丈では、スリット止まりは腰の高さの {:.0} cm 下まで。丈を長くすると長くできます）",
                min / 10.0,
                max / 10.0,
                (SIDE_SLIT_HIP + SIDE_SLIT_EXT) / 10.0
            ),
        ));
    }
    for (name, si) in [("FrontBodice", 4), ("BackBodice", back_side)] {
        let p = pieces
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or_else(|| fail(F, "身頃がありません"))?;
        pattern_core::slit::side_slit_at(p, slit, si, F)?;
    }
    Ok(())
}

/// 前あきのワンピース（仮の決め B-38・B-39）: 前身頃のボタンの印を、ウエストの縫い目が 2 個のまん中に来る間隔の印に
/// 置き換える。返すのは スカートに渡す値・身頃のボタンの数・スカートのボタンの数。見返しの幅は、身頃の前見返し
/// （前あきの長い見返し）のウエストの辺の長さ（見返しがなければ 0 = スカートの見返しも作らない）。
fn dress_front_opening(
    pieces: &mut [Piece],
    ext: f64,
    buttons: f64,
    front_half: f64,
    skirt_length: f64,
    stand: Option<f64>,
) -> Result<(FrontOpening, usize, usize), (String, String)> {
    use pattern_core::bodice::BUTTONS_RANGE;
    let n = if buttons.is_finite() {
        buttons.round().clamp(0.0, 99.0) as usize
    } else {
        0
    };
    if !(BUTTONS_RANGE.0..=BUTTONS_RANGE.1).contains(&n) {
        return Err(fail(
            "buttons",
            format!(
                "身頃のボタンの数は {}〜{} 個にしてください",
                BUTTONS_RANGE.0, BUTTONS_RANGE.1
            ),
        ));
    }
    let facing = pieces
        .iter()
        .find(|p| p.name == "FrontFacingLong")
        .and_then(|p| p.paths.iter().rfind(|q| q.role == Role::Stitch))
        .map_or(0.0, |q| geom::length(&geom::control_points(q)));
    let front = pieces
        .iter_mut()
        .find(|p| p.name == "FrontBodice")
        .ok_or_else(|| fail("", "前身頃がありません"))?;
    let ys = lapel::button_heights(front);
    // 前端の下の端（出来上がり線の最初の点）がウエストの縫い目の前中心の高さ
    let waist = front
        .paths
        .iter()
        .find(|q| q.role == Role::Stitch)
        .map(|q| geom::control_points(q)[0].1)
        .ok_or_else(|| fail("", "前身頃の線が足りません"))?;
    let mut first = ys.iter().copied().fold(f64::MIN, f64::max);
    if ys.is_empty() || ext >= front_half {
        return Err(fail("buttons", "前身頃のボタンの印が見つかりません"));
    }
    let mut pitch = dress::button_pitch(first, waist, n);
    if let Some(h) = stand {
        // シャツカラー（仮の決め B-43）: いちばん上のボタンは台衿（高さのまん中）にある。そこから身頃・スカートまで
        // 同じ間隔にする（身頃は仮に衿ぐりから `SHIRT_FIRST_BUTTON` 下で作ってあるので、衿ぐりの高さへ戻して測る）
        let top = first + SHIRT_FIRST_BUTTON + 0.5 * h;
        pitch = dress::button_pitch(top, waist, n + 1);
        first = top - pitch;
    }
    if pitch < dress::BUTTON_PITCH_MIN {
        return Err(fail(
            "buttons",
            "ボタンの間が 4 cm より狭くなります。身頃のボタンの数を減らしてください",
        ));
    }
    let new: Vec<f64> = (0..n).map(|k| first - pitch * k as f64).collect();
    lapel::set_buttons(front, &new);
    let below = dress::skirt_button_drops(pitch, skirt_length).len();
    Ok((FrontOpening { ext, facing, pitch }, n, below))
}

/// ウエストのダーツ（口が y 20 mm 以下の 3 点のダーツ）の 2 本の足の点。
fn waist_darts(p: &Piece) -> Vec<(geom::P, geom::P)> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Dart)
        .map(geom::control_points)
        .filter(|d| d.len() == 3 && d[0].1 < 20.0 && d[2].1 < 20.0)
        .map(|d| (d[0], d[2]))
        .collect()
}

/// 身頃のウエスト（最後の出来上がり線）の縫い目の長さの割合 `fr` の位置に、内側（y が大きい側）へ 5 mm の合印。
/// 縫い目はダーツの口を飛ばして測る。ダーツの足から 3 mm 以内に来る合印は、足から 3 mm 外へずらす（号ごとに合印の数を変えない）。
fn waist_notches(p: &mut Piece, fr: &[f64]) {
    let Some(w) = p.paths.iter().rfind(|q| q.role == Role::Stitch) else {
        return;
    };
    let pts = geom::sample(w, geom::PER);
    let mut cum = vec![0.0];
    for s in pts.windows(2) {
        cum.push(cum.last().unwrap() + (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1));
    }
    // 点 q の線の上の位置（いちばん近い点への射影の弧長）
    let arc_of = |q: geom::P| -> f64 {
        let mut best = (f64::MAX, 0.0);
        for (i, s) in pts.windows(2).enumerate() {
            let (dx, dy) = (s[1].0 - s[0].0, s[1].1 - s[0].1);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 {
                (((q.0 - s[0].0) * dx + (q.1 - s[0].1) * dy) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (x, y) = (s[0].0 + t * dx, s[0].1 + t * dy);
            let d = (x - q.0).hypot(y - q.1);
            if d < best.0 {
                best = (d, cum[i] + t * l2.sqrt());
            }
        }
        best.1
    };
    let mut gaps: Vec<(f64, f64)> = waist_darts(p)
        .into_iter()
        .map(|(a, b)| {
            let (u, v) = (arc_of(a), arc_of(b));
            (u.min(v), u.max(v))
        })
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = cum.last().copied().unwrap_or(0.0);
    let seam = total - gaps.iter().map(|g| g.1 - g.0).sum::<f64>();
    let mut new = Vec::new();
    for &f in fr {
        let mut t = f * seam;
        for g in &gaps {
            if t > g.0 {
                t += g.1 - g.0;
            }
        }
        // ダーツの足に 3 mm より近いときは、足から 3 mm 外へずらす（飛ばすと号ごとに合印の数が変わり、
        // グレーディングで点の編集を当てられなくなる）
        for g in &gaps {
            if (t - g.0).abs() < 3.0 {
                t = g.0 - 3.0;
            } else if (t - g.1).abs() < 3.0 {
                t = g.1 + 3.0;
            }
        }
        let t = t.clamp(0.0, total);
        let i = cum.partition_point(|&c| c < t).clamp(1, pts.len() - 1);
        let (a, b) = (pts[i - 1], pts[i]);
        let l = cum[i] - cum[i - 1];
        let k = if l > 0.0 { (t - cum[i - 1]) / l } else { 0.0 };
        let q = (a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1));
        let (mut nx, mut ny) = (-(b.1 - a.1) / l.max(1e-9), (b.0 - a.0) / l.max(1e-9));
        if ny < 0.0 {
            (nx, ny) = (-nx, -ny);
        }
        let s = |d: f64| Pt {
            x: Expr::mm(q.0 + d * nx),
            y: Expr::mm(q.1 + d * ny),
        };
        new.push(Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![s(0.1), s(5.1)],
                closed: false,
            },
        });
    }
    p.paths.extend(new);
}

/// 折れ線の弧長の累計。
/// スカートの脇の縫い目ポケットの口: ウエストの脇の点から縫い目に沿って 30〜180 mm。
const SEAM_POCKET: (f64, f64) = (30.0, 180.0);

/// スカート（タイト・A ライン、ヨークなし）の脇の縫い目に、ポケットの口の両端の合印を付ける。
/// 出来上がり線の順は [裾…, 脇の直線（最後の点が腰）, 脇の曲線（腰 → ウエスト）, ウエスト, 中心]。
/// `off` は脇の上端から口までのずらし量（ヨークなしの裏地を、ヨーク付きの表地に合わせるとき）。
fn seam_pocket_marks(p: &mut Piece, off: f64) -> bool {
    let Some(line) = side_line(p) else {
        return false;
    };
    marks_along(p, &line, off)
}

/// 脇の線（上 → 下の点の列）に沿って、上から 30 + off と 180 + off mm に内向き（−x 側）の合印を付ける。
fn marks_along(p: &mut Piece, line: &[P], off: f64) -> bool {
    marks_at(p, line, &[SEAM_POCKET.0 + off, SEAM_POCKET.1 + off])
}

/// 線（上 → 下の点の列）に沿って、上から `at` の各距離に内向き（−x 側）の合印を付ける。
fn marks_at(p: &mut Piece, line: &[P], at: &[f64]) -> bool {
    let c = cum_len(line);
    let mut marks = Vec::new();
    for &s in at {
        let Some(i) = c.windows(2).position(|w| w[0] <= s && s <= w[1]) else {
            return false;
        };
        let t = (s - c[i]) / (c[i + 1] - c[i]).max(1e-9);
        let (a, b) = (line[i], line[i + 1]);
        let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
        let mut nn = ((b.1 - a.1) / len, -(b.0 - a.0) / len);
        if nn.0 > 0.0 {
            nn = (-nn.0, -nn.1);
        }
        let m = |d: f64| Pt {
            x: Expr::mm(q.0 + d * nn.0),
            y: Expr::mm(q.1 + d * nn.1),
        };
        marks.push(Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![m(0.1), m(5.1)],
                closed: false,
            },
        });
    }
    p.paths.extend(marks);
    true
}

/// スカートの脇の線（ウエスト（ヨーク付きはヨークの線）の脇の点 → 裾の脇の点）。
fn side_line(p: &Piece) -> Option<Vec<P>> {
    let st: Vec<&Path> = p.paths.iter().filter(|q| q.role == Role::Stitch).collect();
    let n = st.len();
    if n < 4 {
        return None;
    }
    let mut line: Vec<P> = geom::sample(st[n - 3], geom::PER);
    line.reverse();
    let straight = geom::control_points(st[n - 4]);
    if straight.len() < 2 {
        return None;
    }
    line.push(straight[straight.len() - 2]);
    Some(line)
}

fn side_len(p: &Piece) -> f64 {
    side_line(p)
        .map(|l| *cum_len(&l).last().unwrap_or(&0.0))
        .unwrap_or(0.0)
}

/// 直線の脇（a = ウエスト → b = 裾）に、上から口の両端の合印を付ける。内向きは `toward` の側。
fn radial_marks(p: &mut Piece, a: P, b: P, toward: P) -> bool {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    if len < SEAM_POCKET.1 + 40.0 {
        return false;
    }
    let u = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let mut nn = (-u.1, u.0);
    if (toward.0 - a.0) * nn.0 + (toward.1 - a.1) * nn.1 < 0.0 {
        nn = (-nn.0, -nn.1);
    }
    for s in [SEAM_POCKET.0, SEAM_POCKET.1] {
        let q = (a.0 + s * u.0, a.1 + s * u.1);
        let m = |d: f64| Pt {
            x: Expr::mm(q.0 + d * nn.0),
            y: Expr::mm(q.1 + d * nn.1),
        };
        p.paths.push(Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![m(0.1), m(5.1)],
                closed: false,
            },
        });
    }
    true
}

/// 長方形の段（ギャザースカートの 1 段目）の両端（脇の縫い目）に、上端から口の両端の合印を付ける。
/// `left` / `right` は図の左の端・右の端に付けるか。
fn rect_pocket_marks(p: &mut Piece, left: bool, right: bool) {
    let c = geom::contour(p, Role::Stitch, geom::PER);
    let (x0, x1) = c
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
    let top = c.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    for (x, d, on) in [(x0, 1.0, left), (x1, -1.0, right)] {
        if !on {
            continue;
        }
        for s in [SEAM_POCKET.0, SEAM_POCKET.1] {
            let y = top - s;
            p.paths.push(Path {
                role: Role::Notch,
                curve: Curve::Polyline {
                    pts: vec![
                        Pt {
                            x: Expr::mm(x + 0.1 * d),
                            y: Expr::mm(y),
                        },
                        Pt {
                            x: Expr::mm(x + 5.1 * d),
                            y: Expr::mm(y),
                        },
                    ],
                    closed: false,
                },
            });
        }
    }
}

/// ワンピースのスカート（長方形か裾広がりの台形）の脇の直線に、上端から口の両端の合印を付ける。
/// 脇の線は、上の角から「x が最大（左は最小）の点のうち一番下の点」へ向かう直線（出来上がり線の制御点で見る）。
fn side_pocket_marks(p: &mut Piece, both: bool) -> bool {
    let pts: Vec<P> = p
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .flat_map(geom::control_points)
        .collect();
    if pts.is_empty() {
        return false;
    }
    let top = pts.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    let tops: Vec<f64> = pts
        .iter()
        .filter(|q| (q.1 - top).abs() < 0.01)
        .map(|q| q.0)
        .collect();
    let (tl, tr) = tops
        .iter()
        .fold((f64::MAX, f64::MIN), |a, &x| (a.0.min(x), a.1.max(x)));
    let cx = 0.5 * (tl + tr);
    let extreme = |right: bool| -> P {
        let ex = if right {
            pts.iter().map(|q| q.0).fold(f64::MIN, f64::max)
        } else {
            pts.iter().map(|q| q.0).fold(f64::MAX, f64::min)
        };
        pts.iter()
            .filter(|q| (q.0 - ex).abs() < 0.01)
            .copied()
            .fold((ex, f64::MAX), |a, q| if q.1 < a.1 { q } else { a })
    };
    let mut sides = vec![((tr, top), extreme(true))];
    if both {
        sides.push(((tl, top), extreme(false)));
    }
    let mut marks = Vec::new();
    for (a, b) in sides {
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len < SEAM_POCKET.1 + 40.0 {
            return false;
        }
        let u = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let mut nn = (-u.1, u.0);
        if (cx - a.0) * nn.0 < 0.0 {
            nn = (-nn.0, -nn.1);
        }
        for s in [SEAM_POCKET.0, SEAM_POCKET.1] {
            let q = (a.0 + s * u.0, a.1 + s * u.1);
            let m = |d: f64| Pt {
                x: Expr::mm(q.0 + d * nn.0),
                y: Expr::mm(q.1 + d * nn.1),
            };
            marks.push(Path {
                role: Role::Notch,
                curve: Curve::Polyline {
                    pts: vec![m(0.1), m(5.1)],
                    closed: false,
                },
            });
        }
    }
    p.paths.extend(marks);
    true
}

/// 脇の縫い目ポケットの袋布（左上が口の 20 mm 上、縫い目側の辺は x = x0 のまっすぐな線）。
fn seam_pocket_bag(x0: f64, y0: f64) -> Piece {
    let m = |x: f64, y: f64| Pt {
        x: Expr::mm(x0 + x),
        y: Expr::mm(y0 + y),
    };
    let open = SEAM_POCKET.1 - SEAM_POCKET.0;
    let bottom = -(20.0 + open + 40.0);
    let outline = |role: Role| {
        vec![
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![m(150.0, 10.0), m(0.0, 0.0), m(0.0, bottom)],
                    closed: false,
                },
            },
            Path {
                role,
                curve: Curve::Spline {
                    pts: vec![
                        m(0.0, bottom),
                        m(60.0, bottom - 50.0),
                        m(160.0, bottom - 20.0),
                        m(180.0, bottom + 70.0),
                    ],
                },
            },
            Path {
                role,
                curve: Curve::Polyline {
                    pts: vec![m(180.0, bottom + 70.0), m(150.0, 10.0)],
                    closed: false,
                },
            },
        ]
    };
    let mut paths = outline(Role::Stitch);
    paths.extend(outline(Role::AllowanceBase));
    for y in [-20.0, -20.0 - open] {
        paths.push(Path {
            role: Role::Notch,
            curve: Curve::Polyline {
                pts: vec![m(0.1, y), m(5.1, y)],
                closed: false,
            },
        });
    }
    paths.push(Path {
        role: Role::Grain,
        curve: Curve::Polyline {
            pts: vec![m(110.0, -30.0), m(110.0, bottom + 20.0)],
            closed: false,
        },
    });
    Piece {
        name: "SeamPocketBag".into(),
        paths,
        labels: vec![Label {
            at: m(70.0, bottom / 2.0),
            text_en: "POCKET BAG".into(),
            text_ja: "袋布（左が脇の縫い目）".into(),
            height: 4.0,
        }],
        outside: (x0 - 100.0, y0 + 100.0),
    }
}

fn cum_len(pts: &[P]) -> Vec<f64> {
    let mut c = vec![0.0];
    for s in pts.windows(2) {
        c.push(c.last().unwrap() + (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1));
    }
    c
}

/// 身頃の袖ぐり（通過点 4 個の出来上がり線、肩 → 脇）に、袖山の合印に合う合印を足す。
/// 袖山（通過点 7 個、前の袖下 → 後ろの袖下）の合印は通過点 1（前）、5・4（後ろ）。
/// 下の合印（1 と 5）は袖下の端からの弧長をそのまま、後ろの上の合印（4）は、5 から袖山の頂点までと
/// 合印 5 の点から肩までの比で写す（いせは合印より上に入る）。
fn armhole_notches(pieces: &mut [Piece]) {
    let spline_n = |p: &Piece, n: usize| -> Option<Vec<P>> {
        let q = p.paths.iter().find(|q| {
            q.role == Role::Stitch && matches!(&q.curve, Curve::Spline { pts } if pts.len() == n)
        })?;
        Some(geom::sample(q, geom::PER))
    };
    let Some(cap) = pieces
        .iter()
        .find(|p| p.name == "Sleeve")
        .and_then(|p| spline_n(p, 7))
    else {
        return;
    };
    let c = cum_len(&cap);
    let at = |j: usize| c[j * geom::PER];
    let total = *c.last().unwrap();
    let front = at(1);
    let back_lo = total - at(5);
    let back_hi = total - at(4);
    let back_apex = total - at(3);
    for (name, list) in [
        ("FrontBodice", vec![Some(front)]),
        ("BackBodice", vec![Some(back_lo), None]),
    ] {
        let Some(pc) = pieces.iter_mut().find(|p| p.name == name) else {
            continue;
        };
        // 袖ぐりは輪郭の名前で引く（衿ぐりが通過点 4 個の曲線になっても取り違えない）
        let Some(mut arm) = outline::armhole_path(pc).map(|q| geom::sample(q, geom::PER)) else {
            continue;
        };
        arm.reverse(); // 脇 → 肩
        let ac = cum_len(&arm);
        let alen = *ac.last().unwrap();
        let mut ss: Vec<f64> = Vec::new();
        for s in list {
            ss.push(match s {
                Some(s) => s,
                // 後ろの上の合印: 比で写す
                None => back_lo + (back_hi - back_lo) * (alen - back_lo) / (back_apex - back_lo),
            });
        }
        for s in ss {
            if !(s > 5.0 && s < alen - 10.0) {
                continue;
            }
            let i = ac.partition_point(|&v| v < s).clamp(1, arm.len() - 1);
            let (a, b) = (arm[i - 1], arm[i]);
            let l = ac[i] - ac[i - 1];
            let k = if l > 0.0 { (s - ac[i - 1]) / l } else { 0.0 };
            let q = (a.0 + k * (b.0 - a.0), a.1 + k * (b.1 - a.1));
            // 脇 → 肩の向きの左手（肩 → 脇の右手）が身頃の内側
            let (dx, dy) = ((b.0 - a.0) / l.max(1e-9), (b.1 - a.1) / l.max(1e-9));
            let (nx, ny) = (-dy, dx);
            let pt = |d: f64| Pt {
                x: Expr::mm(q.0 + d * nx),
                y: Expr::mm(q.1 + d * ny),
            };
            pc.paths.push(Path {
                role: Role::Notch,
                curve: Curve::Polyline {
                    pts: vec![pt(0.1), pt(5.1)],
                    closed: false,
                },
            });
        }
    }
}

/// ダブル裾の幅の範囲と、中へ折り込む分（mm）。
const TURN_UP_RANGE: (f64, f64) = (30.0, 50.0);
const TURN_IN: f64 = 30.0;

fn set_pt(q: &mut Pt, p: P) {
    q.x = Expr::mm(p.0);
    q.y = Expr::mm(p.1);
}

/// 前・後ろパンツの裾の折り代の延長（縫い代の元線の ext 点）を、裾の点から同じ向きのまま `add` mm 下まで伸ばす。
/// 伸ばした縦の長さを返す。外の点も同じだけ下げる。
fn lengthen_hem(pants: &mut [Piece], add: f64) -> f64 {
    let mut moved = 0.0;
    for pc in pants {
        let idx: Vec<usize> = (0..pc.paths.len())
            .filter(|&i| pc.paths[i].role == Role::AllowanceBase)
            .collect();
        if idx.len() != 8 {
            continue;
        }
        let pts = |pc: &Piece, i: usize| geom::control_points(&pc.paths[i]);
        let (e, last) = (pts(pc, idx[0]), pts(pc, idx[7]));
        let (ext_in, ext_out) = (e[0], e[1]);
        let hem_out = pts(pc, idx[1])[1];
        let hem_in = last[0];
        let drop = -ext_in.1;
        if drop <= 0.0 {
            continue;
        }
        let k = (drop + add) / drop;
        let far = |h: P, x: P| (h.0 + (x.0 - h.0) * k, h.1 + (x.1 - h.1) * k);
        let (ni, no) = (far(hem_in, ext_in), far(hem_out, ext_out));
        let mut set = |i: usize, j: usize, p: P| {
            if let Curve::Polyline { pts, .. } = &mut pc.paths[i].curve {
                set_pt(&mut pts[j], p);
            }
        };
        set(idx[0], 0, ni);
        set(idx[0], 1, no);
        set(idx[1], 0, no);
        set(idx[7], 1, ni);
        pc.outside.1 -= add;
        moved = add;
    }
    moved
}

/// パーツを縦に動かす（数値の点にする）。
fn shift_y(p: &mut Piece, dy: f64) {
    for path in &mut p.paths {
        let pts = match &mut path.curve {
            Curve::Polyline { pts, .. } => pts,
            Curve::Spline { pts } => pts,
        };
        for q in pts.iter_mut() {
            let v = (q.x.value, q.y.value + dy);
            set_pt(q, v);
        }
    }
    for l in &mut p.labels {
        let v = (l.at.x.value, l.at.y.value + dy);
        set_pt(&mut l.at, v);
    }
    p.outside.1 += dy;
}

/// ダブル裾の折り線（裾線から T と 2T 下、縫い代の元線の左右の延長の間）を前・後ろパンツに足す。
fn turn_up_folds(pants: &mut [Piece], t: f64) {
    for pc in pants {
        let ab: Vec<Vec<P>> = pc
            .paths
            .iter()
            .filter(|q| q.role == Role::AllowanceBase)
            .map(geom::control_points)
            .collect();
        if ab.len() != 8 {
            continue;
        }
        let (ext_in, ext_out) = (ab[0][0], ab[0][1]);
        let (hem_out, hem_in) = (ab[1][1], ab[7][0]);
        let at = |h: P, x: P, y: f64| (h.0 + (x.0 - h.0) * (y - h.1) / (x.1 - h.1), y);
        for k in [1.0, 2.0] {
            let y = hem_in.1 - k * t;
            pc.paths.push(Path {
                role: Role::Dart,
                curve: Curve::Polyline {
                    pts: [at(hem_in, ext_in, y), at(hem_out, ext_out, y)]
                        .iter()
                        .map(|&p| Pt {
                            x: Expr::mm(p.0),
                            y: Expr::mm(p.1),
                        })
                        .collect(),
                    closed: false,
                },
            });
        }
    }
}

/// ゴム入りウエストか（チェックボックス）。
fn elastic_on(values: &Value) -> bool {
    let mut e = 0.0;
    read_into(values, [("elastic_waist", &mut e)]);
    e >= 0.5
}

/// ゴム通しのベルトの名前と、ゴムの長さの目安（ウエスト × 0.9、重ね 2 cm は別）の 2 行目。
fn elastic_belt(b: &mut Piece, waist: f64) {
    let Some(l0) = b.labels.first().cloned() else {
        return;
    };
    let el = 0.9 * waist;
    b.labels[0].text_ja = "ウエストベルト（ゴム通し）".into();
    b.labels[0].text_en = "WAISTBAND (ELASTIC CASING)".into();
    // 名前（中央）と重ならないよう、右寄り（長さの 8 割）の上半分に置く
    let c = geom::contour(b, Role::Stitch, geom::PER);
    let xr = c.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let yt = c.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    b.labels.push(Label {
        at: Pt {
            x: Expr::mm(0.8 * xr),
            y: Expr::mm(0.5 * (l0.at.y.value + yt)),
        },
        text_en: format!("ELASTIC {:.0} MM", el),
        text_ja: format!("ゴム {:.1} cm（重ね 2 cm 別）", el / 10.0),
        height: 5.0,
    });
}

/// シャツカラーのとき、身頃の 1 個目のボタンを衿ぐりの前中心から下げる長さ（mm）。いちばん上のボタンは台衿にある。
const SHIRT_FIRST_BUTTON: f64 = 60.0;

/// 前あきの持ち出しの既定（mm）。シャツカラーは台衿の前端が持ち出しを越えるので要る。
/// 前あきのワンピース（仮の決め B-38）: 身頃のボタンの数の既定。
const DRESS_BUTTONS: f64 = 4.0;

/// 身頃に付ける衿の種類（スタンドカラー・フラットカラー・シャツカラー）。アイテムで決まるものと、
/// ワンピースの欄で選ぶもの（仮の決め B-42）。
#[derive(Clone, Copy, PartialEq, Debug)]
enum NeckCollar {
    Stand,
    Flat,
    Shirt,
}

/// ワンピースの衿（仮の決め B-42・B-46）: 欄「シャツカラー」「フラットカラーの衿幅」「スタンドカラーの高さ」のうち
/// 入っている 1 つ。どれも入っていなければ `None`（衿なし = 今までどおり）。衿は丸首の衿ぐりと前あきにだけ付ける。
fn dress_collar_kind(
    values: &Value,
    m: &BodiceMeasurements,
    ext: f64,
) -> Result<Option<NeckCollar>, (String, String)> {
    let (mut shirt, mut flat, mut stand) = (0.0, 0.0, 0.0);
    read_into(
        values,
        [
            ("shirt_collar", &mut shirt),
            ("flat_collar_width", &mut flat),
            ("collar_height", &mut stand),
        ],
    );
    let on: Vec<(NeckCollar, &str)> = [
        (shirt >= 0.5, NeckCollar::Shirt, "shirt_collar"),
        (flat != 0.0, NeckCollar::Flat, "flat_collar_width"),
        (stand != 0.0, NeckCollar::Stand, "collar_height"),
    ]
    .into_iter()
    .filter(|c| c.0)
    .map(|c| (c.1, c.2))
    .collect();
    let Some(&(kind, field)) = on.first() else {
        return Ok(None);
    };
    if on.len() > 1 {
        return Err(fail(
            on[1].1,
            "衿は 1 つだけ選んでください（シャツカラー・フラットカラーの衿幅・スタンドカラーの高さのうち、使わないものを 0 にしてください）",
        ));
    }
    if ext.is_nan() || ext <= 0.0 {
        return Err(fail(
            field,
            "ワンピースの衿は前あきのときに付けられます（「前あきの持ち出し」を入れてください。後ろファスナーのときは衿なしです）",
        ));
    }
    for (name, v, ja) in [
        ("neck_v", m.neck_v, "V ネック"),
        ("neck_wide", m.neck_wide, "衿ぐりを広げる量"),
        ("neck_v_back", m.neck_v_back, "後ろの V"),
        ("neck_square", m.neck_square, "スクエアネック"),
    ] {
        if v != 0.0 {
            return Err(fail(
                name,
                format!(
                    "衿は丸首の衿ぐりに付けます（{ja}と衿は同時に使えません。どちらかを 0 にしてください）"
                ),
            ));
        }
    }
    Ok(Some(kind))
}

fn ext_default(id: &str) -> f64 {
    if id == "bodice_sleeve_shirt" {
        15.0
    } else if id == "coat" {
        25.0
    } else if is_vest(id) {
        15.0
    } else if id == "jacket" {
        20.0
    } else {
        0.0
    }
}

/// フラットカラーの衿幅の既定（mm）。
const FLAT_WIDTH: f64 = pattern_core::flatcollar::DEFAULT_WIDTH;
/// 共布ベルトの結んだ先の長さ（片側、mm）の既定と範囲（仮の決め B-22）。
/// 子どもの号は 30 cm（子ども服の腰ひもの端は 36 cm 以下という JIS L 4129 の考え方に合わせる）
const SASH_TAIL: f64 = 550.0;
const SASH_TAIL_RANGE: (f64, f64) = (150.0, 800.0);

/// 見返し幅の既定（mm）。
const FACING_WIDTH: f64 = 50.0;

fn fields_json(list: &[(&str, f64, &str)], group: &str) -> Vec<Value> {
    list.iter()
        .map(|(n, v, ja)| {
            let unit = match *n {
                "sweep" | "peplum_sweep" | "hat_slope" | "tulip_slope" | "bhat_slope" => "deg",
                "gather" | "tier_gather" | "skirt_gather" | "rib_ratio" | "hem_ratio"
                | "cuff_ratio" | "leg_ratio" | "band_ratio" | "leggings_fit" => "ratio",
                "tiers" => "count",
                "pleats" => "folds",
                "buttons" | "lapel_buttons" | "band_buttons" => "pieces",
                "facing_combined" | "elastic_waist" | "side_pocket" | "back_pocket"
                | "front_fly" | "belt_loops" | "pocket_flap" | "lining" | "seam_pocket"
                | "knee_lining" | "bodice_lining" | "chest_pocket" | "chest_flap"
                | "pocket_round" | "sash" | "back_opening" | "sleeve_elastic" | "hem_elastic"
                | "puff_sleeve" | "dress_sleeveless" | "raglan" | "hood" | "dartless"
                | "sleeve_placket" | "back_fold" | "front_placket" | "button_down" | "tank"
                | "kangaroo" | "two_piece_sleeve" | "tailored_collar" | "lapel_peaked"
                | "chest_welt" | "double_breasted" | "hip_flap" | "vest_welt"
                | "vest_back_lining" | "vest_belt" | "front_zip" | "hood_cord" | "waist_rib"
                | "waist_cord" | "no_rib" | "v_neck" | "cardigan_pocket" | "strap_cross"
                | "sweat_raglan" | "bib_pocket" | "back_bib" | "hoodie_raglan" | "wrap_tie"
                | "cardigan_raglan" | "bias_cut" | "cami_binding" | "cami_adjuster"
                | "shirt_collar" | "shirt_dress" | "open_collar" | "apron_tie" | "apron_waist"
                | "smock_cuff_elastic" => "flag",
                _ => "mm",
            };
            json!({"name": n, "ja": ja, "default": v, "group": group, "unit": unit})
        })
        .collect()
}

/// ジャケットの既定（仮の決め J-01〜J-05）: 身頃原型＋袖の作りに、ゆとり・丈・前あき・見返し・袖を
/// ジャケットの値にしたもの。meta の既定に出し、draft では送られなかった欄にだけ当てる
const JACKET_DEFAULTS: [(&str, f64); 11] = [
    ("bust_ease", 140.0),
    ("hip_ease", 100.0),
    ("below_waist", 220.0),
    ("top_hem", 40.0),
    ("front_extension", 20.0),
    ("buttons", 4.0),
    ("facing_width", 60.0),
    ("sleeve_length", 580.0),
    ("cuff_width", 260.0),
    ("cap_ease", 25.0),
    ("sleeve_hem_allowance", 40.0),
];
/// コートの既定（仮の決め C-03〜C-08）: ジャケットの既定のうち、丈・ゆとり・前あき・見返し・袖・衿・ベンツ・ポケットを
/// コートの値にしたもの（ここにない欄はジャケットと同じ）。上着の上に重ねて着る、ひざ丈のまっすぐな形
const COAT_DEFAULTS: [(&str, f64); 16] = [
    ("buttons", 5.0),
    ("bust_ease", 200.0),
    ("waist_ease", 160.0),
    ("hip_ease", 180.0),
    ("below_waist", 600.0),
    ("top_hem", 50.0),
    ("front_extension", 25.0),
    ("facing_width", 70.0),
    ("sleeve_length", 610.0),
    ("cuff_width", 300.0),
    ("tailored_collar", 1.0),
    ("lapel_buttons", 3.0),
    ("lapel_width", 85.0),
    ("back_vent", 350.0),
    ("pocket_depth", 180.0),
    ("sleeve_hem_allowance", 50.0),
];
/// コートの腰のポケット（仮の決め C-09）: 口はウエストから 10 cm 下（ジャケットは 6 cm）
const COAT_POCKET_DROP: f64 = 100.0;
/// コートのベンツ止まりからウエストまでに残す長さ（mm、仮の決め C-10。腰の高さまで）
const COAT_VENT_WAIST: f64 = 200.0;
/// 紳士のコートの号の値（mm、仮の決め C-11）: 胸囲のゆとり、ウエストから下の丈、腰囲のゆとりの下限、袖丈と袖口を紳士のジャケットより大きくする量
const MEN_COAT_EASE: f64 = 220.0;
const MEN_COAT_BELOW: f64 = 680.0;
const MEN_COAT_HIP_EASE: f64 = 180.0;
const MEN_COAT_SLEEVE: (f64, f64) = (30.0, 40.0);

/// コートの裾広がり（仮の決め C-18）: 製図の並びで、広がった裾が隣のパーツに重ならないようにずらす。
/// 後ろ身頃の列（後ろ身頃・後ろ見返し・後ろの裏地）を裾広がりの分、その右の列（袖・衿とその裏地）を 2 倍の分だけ右へ。
/// 右の列は袖・衿（名前で）と、左端が後ろ身頃の脇の上（袖ぐりの底）より右にあるパーツ。後ろ身頃の列は、
/// 左端が後ろ身頃の左端より右にある残りのパーツ（形は変えない）。
fn spread_for_flare(pieces: &mut [Piece], flare: f64) {
    spread_columns(pieces, flare, 4);
}

/// `spread_for_flare` の、後ろ身頃の脇の線の番号（出来上がり線の `back_side` 本目）を渡す形。
/// ヨークで切った後ろ身頃（シャツワンピースの脇スリット、仮の決め B-49）は 3。
fn spread_columns(pieces: &mut [Piece], flare: f64, back_side: usize) {
    let left = |p: &Piece| {
        p.paths
            .iter()
            .filter(|q| q.role == Role::Stitch)
            .flat_map(geom::control_points)
            .map(|q| q.0)
            .fold(f64::MAX, f64::min)
    };
    let Some(back) = pieces.iter().find(|p| p.name == "BackBodice") else {
        return;
    };
    // 後ろ身頃の脇の上（袖ぐりの底）。袖はこれより右に置かれる
    let Some(under) = back
        .paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .nth(back_side)
        .filter(|_| back_side != 4 || outline::body_outline(back, Role::Stitch).is_some())
        .and_then(|q| geom::control_points(q).first().map(|q| q.0))
    else {
        return;
    };
    let b0 = left(back);
    for p in pieces.iter_mut() {
        let x = left(p);
        // 袖と衿は名前で（袖の左端は、後ろ身頃の脇のくびれに入り込んで脇の上より左に来ることがある）
        let right = p.name.contains("Sleeve") || p.name.contains("Collar");
        let dx = if right || x >= under - 1.0 {
            2.0 * flare
        } else if x >= b0 - 30.0 {
            flare
        } else {
            0.0
        };
        if dx != 0.0 {
            shift_x(p, dx);
        }
    }
}

/// 製図の並びで、裁ち線どうしの間に空ける幅（mm、仮の決め J-66）。
const COLUMN_CLEAR: f64 = 20.0;

/// 右の列（`spread_for_flare` と同じ分け方）のパーツか。
/// スタンドカラーの衿（`Collar`。ジャケット・コートにはない）は身頃の下に置くので、名前では右の列にしない。
fn in_right_column(p: &Piece, left: f64, under: f64) -> bool {
    p.name.contains("Sleeve")
        || (p.name.contains("Collar") && p.name != "Collar")
        || left >= under - 1.0
}

/// 多角形 `c` の、高さ `y0`〜`y1` の帯にかかる部分の x の範囲。
fn band_x(c: &[P], y0: f64, y1: f64) -> Option<(f64, f64)> {
    let mut r: Option<(f64, f64)> = None;
    let mut put = |x: f64| r = Some(r.map_or((x, x), |(a, b): (f64, f64)| (a.min(x), b.max(x))));
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        let (lo, hi) = (a.1.min(b.1), a.1.max(b.1));
        if hi < y0 || lo > y1 {
            continue;
        }
        // 辺を帯で切った両端
        for y in [y0.max(lo), y1.min(hi)] {
            let t = if hi - lo < 1e-9 {
                0.0
            } else {
                (y - a.1) / (b.1 - a.1)
            };
            put(a.0 + (b.0 - a.0) * t);
        }
        if hi - lo < 1e-9 {
            put(b.0);
        }
    }
    r
}

/// 点列の外枠 `(x0, y0, x1, y1)`。
fn bbox_of(c: &[P]) -> (f64, f64, f64, f64) {
    c.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
}

/// 身頃（袖つきのトップス・ワンピース・ジャケット・コート）の製図の並び（仮の決め J-66・M-06）: 右の列
/// （袖・衿と、その下の裏地など）の裁ち線が、左の列（後ろ身頃とその下）の裁ち線に重なる・触れる（間が 1 mm 未満）
/// ときだけ、間が `COLUMN_CLEAR` になるまで右の列を右へずらす。ずらした幅を返す（ずらさなければ 0）。
/// 形は変えない。完成形・既定の値では離れているので何もしない。
fn clear_right_column(pieces: &mut [Piece], seam: f64) -> f64 {
    let Some(back) = pieces.iter().find(|p| p.name == "BackBodice") else {
        return 0.0;
    };
    let Some(under) = outline::body_outline(back, Role::Stitch)
        .and_then(|o| geom::control_points(o.side).first().map(|q| q.0))
    else {
        return 0.0;
    };
    clear_columns(pieces, seam, |p, left| in_right_column(p, left, under))
}

/// 製図の並び: `is_right(パーツ, 縫い代の元線の左端)` が真のパーツ（右の列）の裁ち線が、残り（左の列）の裁ち線に
/// 重なる・触れる（横の間が 1 mm 未満）ときだけ、間が `COLUMN_CLEAR` になるまで右の列を右へずらす。ずらした幅を返す。
fn clear_columns(pieces: &mut [Piece], seam: f64, is_right: impl Fn(&Piece, f64) -> bool) -> f64 {
    let bbox = bbox_of;
    let shapes: Vec<(bool, Vec<P>)> = pieces
        .iter()
        .map(|p| {
            let c = geom::contour(p, Role::AllowanceBase, geom::PER);
            (is_right(p, bbox(&c).0), c)
        })
        .collect();
    // 裁ち線（辺ごとの縫い代の指定は見ない。`render` の指定なしと同じ）は、近い組のパーツだけ作る
    let mut cuts: Vec<Option<Vec<P>>> = vec![None; shapes.len()];
    // 裁ち線どうしの横の間のいちばん狭い所（高さ 2 mm の帯ごとに測る）
    let mut gap = f64::MAX;
    for (i, (_, l)) in shapes.iter().enumerate() {
        for (j, (_, r)) in shapes.iter().enumerate() {
            if shapes[i].0 || !shapes[j].0 || l.len() < 3 || r.len() < 3 {
                continue;
            }
            // 左のパーツが右のパーツより左にあり、元線の外枠が縫い代の角の長さ（4 倍まで）より近い組だけ
            let (lb, rb, far) = (bbox(l), bbox(r), 8.0 * seam + 1.0);
            if lb.0 >= rb.0 || rb.0 - lb.2 > far || rb.1 - lb.3 > far || lb.1 - rb.3 > far {
                continue;
            }
            for k in [i, j] {
                if cuts[k].is_none() {
                    cuts[k] = Some(geom::offset(&shapes[k].1, seam));
                }
            }
            let (Some(lc), Some(rc)) = (&cuts[i], &cuts[j]) else {
                continue;
            };
            let (lb, rb) = (bbox(lc), bbox(rc));
            if rb.0 - lb.2 >= 1.0 {
                continue;
            }
            let mut y = lb.1.max(rb.1) - 1.0;
            while y <= lb.3.min(rb.3) + 1.0 {
                if let (Some(a), Some(b)) =
                    (band_x(lc, y - 1.0, y + 1.0), band_x(rc, y - 1.0, y + 1.0))
                {
                    gap = gap.min(b.0 - a.1);
                }
                y += 2.0;
            }
        }
    }
    if gap >= 1.0 {
        return 0.0;
    }
    let dx = COLUMN_CLEAR - gap;
    for (p, (right, _)) in pieces.iter_mut().zip(&shapes) {
        if *right {
            shift_x(p, dx);
        }
    }
    dx
}

/// 裁ち線（辺ごとの縫い代の指定は見ない）の外枠。縫い代の元線がないパーツは `None`。
fn cut_bbox(p: &Piece, seam: f64) -> Option<(f64, f64, f64, f64)> {
    let c = geom::contour(p, Role::AllowanceBase, geom::PER);
    (c.len() >= 3).then(|| bbox_of(&geom::offset(&c, seam)))
}

/// 外枠 `a` と `b` が、どちらの向きにも間 1 mm 未満で重なる・触れるか。
fn boxes_touch(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 - b.2 < 1.0 && b.0 - a.2 < 1.0 && a.1 - b.3 < 1.0 && b.1 - a.3 < 1.0
}

/// 製図の並び（仮の決め M-06）: ジャケット・コート以外のアイテムで、パーツの裁ち線が重なる・触れるときだけ直す
/// （形は変えない。重なっていなければ何もしないので、既定の値の出力は変わらない）。
/// - スタンドカラーの衿: 身頃の裾（腰丈で伸ばした裾）の裁ち線にかかるときは、裾の `COLUMN_CLEAR` 下へ下げる。
///   そこでほかのパーツにかかるなら、すべてのパーツの下へ
/// - 袖つきの身頃: 袖・衿の列が後ろ身頃の列にかかるときは右へ（J-66 と同じ決まり）
/// - フレアスカート: 後ろスカート・前後の裏地の列（そのパーツと、その右のパーツ）が左の列にかかるときは右へ
///   （裾の折り代が大きいと、カーブした裾の折り代が横へ出る）
/// - ベルト通しの布: ほかのパーツにかかるときは、すべてのパーツの右（100 mm 空ける）へ
/// - パーカー: 上の列のパーツが左のパーツにかかるときは右へ（H-16）
fn tidy_layout(id: &str, pieces: &mut [Piece], seam: f64) {
    // パーカー（仮の決め H-16）: 上の列（前身頃・後ろ身頃・袖・フード・まち）は左から順に、裁ち線の外枠が左のパーツに
    // かかるときだけ右へ（ヒップが胸囲よりずっと大きく丈が短いと、脇のカーブが裾より外へ出る）
    // カーディガン（仮の決め D-17）も同じ（前身頃・後ろ身頃・袖）。トレーナー（仮の決め Q-12）も同じ
    if id == "hoodie" || id == "cardigan" || id == "sweat" {
        let (mut right, mut dx) = (f64::MIN, 0.0);
        for p in pieces.iter_mut().filter(|p| {
            matches!(
                p.name.as_str(),
                "FrontTee"
                    | "FrontHoodie"
                    | "FrontCardigan"
                    | "BackTee"
                    | "TeeSleeve"
                    | "Hood"
                    | "HoodGusset"
            )
        }) {
            if dx != 0.0 {
                shift_x(p, dx);
            }
            let Some(b) = cut_bbox(p, seam) else { continue };
            if right > f64::MIN && b.0 - right < 1.0 {
                let d = right + COLUMN_CLEAR - b.0;
                shift_x(p, d);
                dx += d;
                right = b.2 + d;
            } else {
                right = right.max(b.2);
            }
        }
    }
    if (id == "bodice_sleeve_collar" || id == "dress")
        && let Some(i) = pieces.iter().position(|p| p.name == "Collar")
        && let Some(c) = cut_bbox(&pieces[i], seam)
    {
        let others: Vec<(bool, (f64, f64, f64, f64))> = pieces
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, p)| {
                cut_bbox(p, seam).map(|b| (p.name == "FrontBodice" || p.name == "BackBodice", b))
            })
            .collect();
        if others.iter().any(|(body, b)| *body && boxes_touch(c, *b)) {
            let hem = others
                .iter()
                .filter(|(body, _)| *body)
                .map(|(_, b)| b.1)
                .fold(f64::MAX, f64::min);
            let mut dy = hem - COLUMN_CLEAR - c.3;
            let moved = (c.0, c.1 + dy, c.2, c.3 + dy);
            if others.iter().any(|(_, b)| boxes_touch(moved, *b)) {
                let low = others.iter().map(|(_, b)| b.1).fold(f64::MAX, f64::min);
                dy = low - COLUMN_CLEAR - c.3;
            }
            shift_y(&mut pieces[i], dy);
        }
    }
    let left_of = |pieces: &[Piece], name: &str| {
        pieces
            .iter()
            .find(|p| p.name == name)
            .map(|p| bbox_of(&geom::contour(p, Role::AllowanceBase, geom::PER)).0)
    };
    if BODICE_ITEMS.contains(&id) && pieces.iter().any(|p| p.name == "Sleeve") {
        // 後ろヨークで分けた後ろ身頃は脇の上（袖ぐりの底）が取れないので、袖の左端から右を右の列にする
        let under = pieces
            .iter()
            .find(|p| p.name == "BackBodice")
            .and_then(|back| outline::body_outline(back, Role::Stitch))
            .and_then(|o| geom::control_points(o.side).first().map(|q| q.0))
            .or_else(|| left_of(pieces, "Sleeve"));
        if let Some(under) = under {
            clear_columns(pieces, seam, |p, left| in_right_column(p, left, under));
        }
    }
    if id == "flare" {
        // 左から 前・後ろ・前の裏地・後ろの裏地 の順に並ぶ。左の列から順に見る
        for name in ["BackFlare", "FrontFlareLining", "BackFlareLining"] {
            if let Some(x) = left_of(pieces, name) {
                clear_columns(pieces, seam, |_, left| left >= x - 1.0);
            }
        }
    }
    if let Some(i) = pieces.iter().position(|p| p.name == "BeltLoop")
        && let Some(c) = cut_bbox(&pieces[i], seam)
    {
        let others: Vec<(f64, f64, f64, f64)> = pieces
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, p)| cut_bbox(p, seam))
            .collect();
        if others.iter().any(|b| boxes_touch(c, *b)) {
            let right = others.iter().map(|b| b.2).fold(f64::MIN, f64::max);
            shift_x(&mut pieces[i], right + 100.0 - c.0);
        }
    }
}

/// コートの脇のスリット（仮の決め C-21）: 見返しの上の端（スリット止まりの `SIDE_SLIT_EXT` 上）から腰の高さまでに残す長さと、
/// 腰のポケットの底までに残す長さ（mm）。
const SIDE_SLIT_HIP: f64 = 50.0;
const SIDE_SLIT_POCKET: f64 = 20.0;

/// コートの脇のスリット（仮の決め C-21・C-22）: 値を確かめて、前後の身頃の脇に見返しとスリット止まりの合印を付ける。
/// - 長さは 10〜40 cm で、見返しの上の端が腰の高さ（ウエストから 20 cm 下）の 5 cm 下より下（脇がまっすぐな所）
/// - 裾広がり（C-14）とは一緒に使えない（傾いた脇とカーブの裾では、見返しを折り返した形が裾に重ならない）
/// - 腰のポケットがあれば、見返しの上の端はポケットの底（口はウエストから 10 cm 下、C-09）の 2 cm 下より下
///   （フラップは口より上なので、ポケットに当たらなければ当たらない）
///
/// 後ろのベンツは後ろ中心、スリットは脇なので重ならない（どちらも腰の高さより下）。
fn coat_side_slit(
    pieces: &mut [Piece],
    values: &Value,
    m: &BodiceMeasurements,
    slit: f64,
) -> Result<(), (String, String)> {
    const F: &str = "coat_side_slit";
    if m.hem_flare != 0.0 {
        return Err(fail(
            F,
            "脇のスリットと裾広がりは一緒に使えません（どちらかを 0 にしてください）",
        ));
    }
    let (min, hi) = SIDE_SLIT_RANGE;
    let max = (m.below_waist - HIP_DEPTH - SIDE_SLIT_HIP - SIDE_SLIT_EXT).min(hi);
    if max < min {
        return Err(fail(
            F,
            format!(
                "丈が短いので脇のスリットを作れません（0 にするか、ウエストから下の丈を {:.0} cm 以上にしてください）",
                (min + HIP_DEPTH + SIDE_SLIT_HIP + SIDE_SLIT_EXT) / 10.0
            ),
        ));
    }
    if slit.is_finite() && slit > max && slit <= hi {
        // 丈を短くしたせいで長すぎるとき（スリットそのものは範囲の中）: 今の丈と、どちらを直してもよいことを書く
        return Err(fail(
            F,
            format!(
                "脇のスリットが今の丈には長すぎます（ウエストから下の丈 {:.1} cm では {:.1} cm まで。スリット止まりは腰の高さの {:.0} cm 下まで）。スリットを {:.1} cm 以下か 0（なし）にするか、ウエストから下の丈を {:.1} cm 以上にしてください",
                m.below_waist / 10.0,
                max / 10.0,
                (SIDE_SLIT_HIP + SIDE_SLIT_EXT) / 10.0,
                max / 10.0,
                (m.below_waist + slit - max).ceil() / 10.0
            ),
        ));
    }
    if !slit.is_finite() || !(min..=max).contains(&slit) {
        return Err(fail(
            F,
            format!(
                "脇のスリットの長さは 0（なし）か {:.0}〜{:.1} cm（腰の高さの {:.0} cm 下まで）にしてください",
                min / 10.0,
                max / 10.0,
                (SIDE_SLIT_HIP + SIDE_SLIT_EXT) / 10.0
            ),
        ));
    }
    let (mut pw, mut ph) = (0.0, POCKET_DEPTH);
    read_into(
        values,
        [("pocket_width", &mut pw), ("pocket_depth", &mut ph)],
    );
    if pw != 0.0 {
        let fit =
            m.below_waist - SIDE_SLIT_EXT - hip_pocket_drop("coat", m.bust) - ph - SIDE_SLIT_POCKET;
        if slit > fit + 1e-9 {
            return Err(fail(
                F,
                if fit >= min {
                    format!(
                        "脇のスリットの見返しが腰のポケットの底に近すぎます。スリットを {:.1} cm 以下にするか、ポケットを浅くしてください",
                        (fit / 5.0).floor() * 5.0 / 10.0
                    )
                } else {
                    "脇のスリットの見返しが腰のポケットにかかります。ポケットを浅くするか、丈を長くしてください".to_string()
                },
            ));
        }
    }
    for name in ["FrontBodice", "BackBodice"] {
        let p = pieces
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or_else(|| fail(F, "身頃がありません"))?;
        side_slit(p, slit)?;
    }
    Ok(())
}

/// ベンツ止まりからウエストまでに残す長さ（mm、仮の決め J-16）
const JACKET_VENT_WAIST: f64 = 20.0;
/// ジャケットのボタンの間隔の目安（mm、仮の決め J-03）。シャツ・ブラウスは 12 cm
const JACKET_BUTTON_GAP: f64 = 150.0;

/// 紳士のジャケットの号の値（mm・個、仮の決め J-21・J-22）: 胸囲のゆとり、ウエストから下の丈、ボタンの数
const MEN_JACKET_EASE: f64 = 160.0;
const MEN_JACKET_BELOW: f64 = 280.0;
const MEN_JACKET_BUTTONS: f64 = 5.0;

/// 子どものジャケット・コートの号の値（mm・個、仮の決め S-17・S-18）: 胸囲のゆとり、腰囲のゆとりの下限、
/// ジャケットの丈（決まった長さ + 腰丈に掛ける割合）、コートの丈のパンツ丈に対する割合、袖丈と袖口に足す量（子どものシャツの長袖の式に）、
/// ボタンの数、腰のパッチポケットの幅の胸囲（ゆとり込み）に対する割合
const KID_JACKET_EASE: f64 = 150.0;
const KID_COAT_EASE: f64 = 190.0;
const KID_JACKET_HIP_EASE: f64 = 80.0;
const KID_COAT_HIP_EASE: f64 = 140.0;
const KID_JACKET_BELOW: (f64, f64) = (115.0, 0.5);
const KID_COAT_LENGTH: f64 = 0.5;
const KID_JACKET_SLEEVE: (f64, f64) = (10.0, 90.0);
const KID_COAT_SLEEVE: (f64, f64) = (30.0, 120.0);
const KID_JACKET_BUTTONS: f64 = 4.0;
const KID_POCKET: f64 = 0.135;
/// 子どものベストの号の値（仮の決め S-19）: 胸囲のゆとり、丈・V あき止まりの高さ・とがりの背丈に対する割合、ボタンの数
const KID_VEST_EASE: f64 = 130.0;
const KID_VEST_BELOW: f64 = 0.26;
const KID_VEST_V: f64 = 0.26;
const KID_VEST_POINT: f64 = 0.1;
const KID_VEST_BUTTONS: f64 = 4.0;

/// 送られなかった欄にジャケットの既定を足した値。
fn with_jacket_defaults(id: &str, values: &Value) -> Value {
    let mut v = if values.is_object() {
        values.clone()
    } else {
        json!({})
    };
    // コート（C-03〜）はコートの既定を先に当て、残りはジャケットと同じ
    let coat: &[(&str, f64)] = if id == "coat" { &COAT_DEFAULTS } else { &[] };
    for &(k, d) in coat.iter().chain(JACKET_DEFAULTS.iter()) {
        if v.get(k).is_none() {
            v[k] = json!(d);
        }
    }
    // ダブルの前合わせ（J-55）: 持ち出しは決まった幅にする（前あきがあるテーラードカラーのときだけ。
    // そうでなければ値はそのままにして、あとで理由を返す）
    let on = |k: &str| v.get(k).and_then(Value::as_f64).is_some_and(|x| x >= 0.5);
    if double_breasted(&v)
        && on("tailored_collar")
        && v["front_extension"].as_f64().is_some_and(|x| x > 0.0)
    {
        v["front_extension"] = json!(db_extension(shoulder_of(&v)));
    }
    v
}

/// ダブルの前合わせ（J-55）の欄が入っているか。
fn double_breasted(values: &Value) -> bool {
    values
        .get("double_breasted")
        .and_then(Value::as_f64)
        .is_some_and(|x| x >= 0.5)
}

fn garment_fields(id: &str) -> Vec<Value> {
    let mut f = garment_fields_jacket(id);
    if id == "gather" || id == "pants" {
        f.extend(fields_json(
            &[("elastic_waist", 0.0, "ゴム入りウエスト（あきなし）")],
            "waist",
        ));
    }
    if id == "tight" || id == "aline" {
        f.extend(fields_json(
            &[("yoke_depth", 0.0, "ヨークの深さ（中心で、0 でなし）")],
            "yoke",
        ));
    }
    if id == "tight" || id == "aline" {
        f.extend(fields_json(
            &[
                ("lining", 0.0, "裏地を付ける"),
                ("belt_loops", 0.0, "ベルト通し（5 本）"),
            ],
            "yoke",
        ));
    }
    if id == "flare" || id == "pleat" || id == "gather" {
        f.extend(fields_json(
            &[
                ("lining", 0.0, "裏地を付ける"),
                ("belt_loops", 0.0, "ベルト通し（5 本）"),
            ],
            "style",
        ));
    }
    if id == "tight" || id == "aline" {
        f.extend(fields_json(
            &[(
                "slit_length",
                0.0,
                "後ろスリットの長さ（裾から、左右とも持ち出し 4 cm、0 でなし）",
            )],
            "back",
        ));
        f.extend(fields_json(
            &[(
                "side_slit",
                0.0,
                "脇スリットの長さ（両脇の裾から、0 でなし）",
            )],
            "back",
        ));
    }
    if id == "pants" {
        f.extend(fields_json(
            &[
                ("front_tuck", 0.0, "前タックの開き（0 でなし）"),
                ("front_fly", 0.0, "前あき（ファスナー）"),
                ("belt_loops", 0.0, "ベルト通し（5 本）"),
                ("back_yoke", 0.0, "後ろヨークの深さ（後ろ中心、0 でなし）"),
                ("pocket_flap", 0.0, "後ろポケットのフラップ"),
                ("turn_up", 0.0, "ダブル裾の幅（0 でなし）"),
                ("knee_lining", 0.0, "膝裏を付ける"),
                ("hem_slit", 0.0, "裾スリットの長さ（脇、0 でなし）"),
                ("hem_elastic", 0.0, "裾にゴムを入れる"),
            ],
            "style",
        ));
        f.extend(fields_json(
            &[
                ("side_pocket", 0.0, "脇ポケット（斜めの口）"),
                ("seam_pocket", 0.0, "脇ポケット（縫い目、口 15 cm）"),
                (
                    "back_pocket",
                    0.0,
                    "後ろポケット（パッチ、13 × 14 cm。ヒップ 84 cm 未満は小さく）",
                ),
            ],
            "pocket",
        ));
    }
    if [
        "tight",
        "aline",
        "gather",
        "dress",
        "flare",
        "pleat",
        "salopette",
        "wrap",
    ]
    .contains(&id)
    {
        f.extend(fields_json(
            &[("seam_pocket", 0.0, "脇ポケット（縫い目、口 15 cm）")],
            "pocket",
        ));
    }
    // ジョガーパンツのポケット（仮の決め G-12・G-15）: パンツと同じ 3 つ（フラップ・丸い底はなし）
    if id == "jogger" {
        f.extend(fields_json(
            &[
                ("side_pocket", 0.0, "脇ポケット（斜めの口）"),
                ("seam_pocket", 0.0, "脇ポケット（縫い目、口 15 cm）"),
                (
                    "back_pocket",
                    0.0,
                    "後ろポケット（パッチ、13 × 14 cm。ヒップ 84 cm 未満は小さく）",
                ),
            ],
            "pocket",
        ));
    }
    if POCKET_ITEMS.contains(&id) {
        f.extend(fields_json(
            &[
                ("pocket_width", 0.0, "ポケット幅（0 で作らない）"),
                ("pocket_depth", POCKET_DEPTH, "ポケット深さ"),
            ],
            "pocket",
        ));
    }
    if POCKET_ITEMS.contains(&id) || BODICE_ITEMS.contains(&id) {
        f.extend(fields_json(
            &[("pocket_round", 0.0, "ポケットの底を丸くする")],
            "pocket",
        ));
    }
    if BODICE_ITEMS.contains(&id) {
        f.extend(fields_json(
            &[
                (
                    "chest_pocket",
                    0.0,
                    "胸ポケット（左胸、10 × 10 cm。胸囲 77 cm 未満は小さく）",
                ),
                ("chest_flap", 0.0, "胸ポケットのフラップ"),
            ],
            "pocket",
        ));
    }
    // 腰のポケットのフラップ（J-63）はジャケットとコートだけ、ポケット深さの欄のすぐ下に
    if jacket_like(id) {
        let at = f
            .iter()
            .position(|x| x["name"] == "pocket_depth")
            .map_or(f.len(), |i| i + 1);
        f.splice(
            at..at,
            fields_json(
                &[(
                    "hip_flap",
                    0.0,
                    "腰のポケットにフラップ（ふた）を付ける（口の 1.5 cm 上に付けて下へ倒す）",
                )],
                "pocket",
            ),
        );
    }
    // 胸の箱ポケット（J-51）はジャケットだけ、胸ポケットのフラップの欄のすぐ下に
    if jacket_like(id) {
        f.extend(fields_json(
            &[(
                "chest_welt",
                0.0,
                "胸ポケットを箱ポケットにする（口布 10 × 2.5 cm、袖ぐりの側が 1 cm 上がる。切るとパッチポケット）",
            )],
            "pocket",
        ));
    }
    // コート（C-03〜）: ジャケットの欄のまま、既定だけコートの値に
    if id == "coat" {
        for x in f.iter_mut() {
            if let Some(&(_, d)) = COAT_DEFAULTS
                .iter()
                .find(|(k, _)| Some(*k) == x["name"].as_str())
            {
                x["default"] = json!(d);
            }
        }
    }
    f
}

/// ベストの欄（仮の決め W-01）: 身頃原型（袖なし）の欄のうち、採寸・ダーツなし・丈・腰囲・袖ぐり・前あき・見返し幅だけを使い、
/// 前の裾のとがり・裏地・腰の箱ポケットを足す。既定はベストの値。
/// 出さない欄: 裾の折り代（裾は縫い代で始末する、W-07）、衿ぐりの形・ペプラム・ボウタイ・一枚見返し・後ろあき・胸ポケット
/// （次の段）、袖・衿・ベンツ・肩パッド・腰のパッチポケット（ベストにはない）
fn vest_fields() -> Vec<Value> {
    const KEEP: [&str; 17] = [
        "bust",
        "waist",
        "back_length",
        "shoulder_width",
        "neck",
        "bust_ease",
        "waist_ease",
        "seam_allowance",
        "dartless",
        "below_waist",
        "hip",
        "hip_ease",
        "armhole_raise",
        "shoulder_narrow",
        "front_extension",
        "buttons",
        "facing_width",
    ];
    let mut f = garment_fields_base("bodice");
    f.retain(|x| KEEP.contains(&x["name"].as_str().unwrap_or("")));
    let after = |f: &[Value], name: &str| {
        f.iter()
            .position(|x| x["name"] == name)
            .map_or(f.len(), |i| i + 1)
    };
    let at = after(&f, "hip_ease");
    f.splice(
        at..at,
        fields_json(
            &[
                (
                    "vest_point",
                    0.0,
                    "前の裾のとがり（前中心を下げる量。1〜8 cm、0 でまっすぐ）",
                ),
                (
                    "vest_v",
                    0.0,
                    "V あき止まりの高さ（ウエストの線から上へ。4 cm 〜 胸の線まで。1 個目のボタンの高さ）",
                ),
            ],
            "length",
        ),
    );
    let at = after(&f, "facing_width");
    f.splice(
        at..at,
        fields_json(
            &[
                (
                    "lining",
                    0.0,
                    "裏地を付ける（前後の身頃。袖ぐりと裾は裏地と縫って返す。切ると袖ぐりは見返し、裾は細い三つ折り）",
                ),
                (
                    "vest_back_lining",
                    0.0,
                    "後ろ身頃を裏地の布で裁つ（スーツのベストの作り。裏地を付けるときだけ。切ると後ろも表地）",
                ),
                (
                    "vest_belt",
                    0.0,
                    "後ろのベルト（尾錠つき、左右 2 本、幅 2 cm。後ろ身頃のウエストに付け位置の印）",
                ),
            ],
            "facing",
        ),
    );
    f.extend(fields_json(
        &[(
            "vest_welt",
            0.0,
            "腰の箱ポケット（左右、口布 11 × 2 cm、脇の側が 1 cm 上がる。胸囲 77 cm 未満は小さく）",
        )],
        "pocket",
    ));
    for x in f.iter_mut() {
        let name = x["name"].as_str().unwrap_or("").to_string();
        if let Some(&(_, d)) = VEST_DEFAULTS.iter().find(|(k, _)| *k == name) {
            x["default"] = json!(d);
        }
        match name.as_str() {
            "below_waist" => x["ja"] = json!("ウエストから下の丈（脇と後ろ。5 cm 以上）"),
            "front_extension" => x["ja"] = json!("持ち出し（前あき。1〜3 cm）"),
            "armhole_raise" => {
                x["ja"] = json!("脇を上げる量（マイナスで下げる。ベストは 2 cm 下げるのが既定）")
            }
            _ => {}
        }
    }
    f
}

/// ジャケットは身頃原型＋袖の欄から、ペプラム・後ろあき・ボウタイを外し、既定をジャケットの値に。
fn garment_fields_jacket(id: &str) -> Vec<Value> {
    if is_vest(id) {
        return vest_fields();
    }
    let mut f = garment_fields_base(id);
    if jacket_like(id) {
        f.retain(|x| !matches!(x["name"].as_str().unwrap_or(""), "peplum" | "peplum_sweep"));
        for x in f.iter_mut() {
            if let Some(&(_, d)) = JACKET_DEFAULTS
                .iter()
                .find(|(k, _)| Some(*k) == x["name"].as_str())
            {
                x["default"] = json!(d);
            }
        }
        // 裏地（J-07）は見返しの欄のすぐ下に
        let at = f
            .iter()
            .position(|x| x["name"] == "facing_width")
            .map_or(f.len(), |i| i + 1);
        f.splice(
            at..at,
            fields_json(
                &[("lining", 0.0, "裏地を付ける（身頃と袖。見返しはそのまま）")],
                "facing",
            ),
        );
        // 2 枚袖（J-24）は袖口の折り代の欄のすぐ下に
        let at = f
            .iter()
            .position(|x| x["name"] == "sleeve_hem_allowance")
            .map_or(f.len(), |i| i + 1);
        f.splice(
            at..at,
            fields_json(
                &[
                    (
                        "two_piece_sleeve",
                        0.0,
                        "2 枚袖（外袖と内袖に分け、ひじで前へ曲げる）",
                    ),
                    // 袖口のあき（J-28）は 2 枚袖の欄のすぐ下に
                    (
                        "sleeve_vent",
                        0.0,
                        "袖口のあきの長さ（2 枚袖の後ろの縫い目、袖口から。0 でなし）",
                    ),
                ],
                "sleeve",
            ),
        );
        // 後ろのベンツ（J-16）は裾の折り代の欄のすぐ下に
        let at = f
            .iter()
            .position(|x| x["name"] == "top_hem")
            .map_or(f.len(), |i| i + 1);
        f.splice(
            at..at,
            fields_json(
                &[(
                    "back_vent",
                    0.0,
                    "後ろのベンツの長さ（後ろ中心の裾から、0 でなし）",
                )],
                "length",
            ),
        );
        // コートの裾広がり（C-14）は後ろのベンツの欄のすぐ下に
        if id == "coat" {
            let at = f
                .iter()
                .position(|x| x["name"] == "back_vent")
                .map_or(f.len(), |i| i + 1);
            f.splice(
                at..at,
                fields_json(
                    &[(
                        "hem_flare",
                        0.0,
                        "裾広がり（腰から下の脇を、裾で外へ出す量。前後の脇それぞれ。1〜10 cm、0 でまっすぐ）",
                    )],
                    "length",
                ),
            );
            // コートの脇のスリット（C-21）は裾広がりの欄のすぐ下に
            f.splice(
                at + 1..at + 1,
                fields_json(
                    &[(
                        "coat_side_slit",
                        0.0,
                        "脇のスリットの長さ（両脇の裾から。10〜40 cm、0 でなし。裾広がりとは一緒に使えません）",
                    )],
                    "length",
                ),
            );
        }
        // テーラードカラー（J-32）は前あきの欄のすぐ上に（衿のグループ）
        let at = f
            .iter()
            .position(|x| x["name"] == "front_extension")
            .unwrap_or(f.len());
        f.splice(
            at..at,
            fields_json(
                &[
                    (
                        "tailored_collar",
                        0.0,
                        "テーラードカラー（ラペルと上衿）",
                    ),
                    (
                        "lapel_buttons",
                        0.0,
                        "テーラードカラーのボタンの型（1〜3 個をウエストのまわりに並べ、その上から折り返す。0 で胸の高さから折り返し、ボタンは「ボタンの数」）",
                    ),
                    ("lapel_width", lapel::LAPEL_WIDTH, "ラペルの幅（5.5〜9.5 cm）"),
                    (
                        "lapel_peaked",
                        0.0,
                        "ピークドラペル（剣衿。ラペルの先が衿先より上へ出る。切ると刻みつきのラペル）",
                    ),
                    (
                        "gorge_depth",
                        lapel::GORGE_DEPTH,
                        "ゴージの高さ（首の横から衿とラペルの縫い目の角まで、3〜5 cm。小さいほど高い）",
                    ),
                    (
                        "double_breasted",
                        0.0,
                        "ダブルの前合わせ（持ち出し 6 cm・ボタン 2 列。ボタンの型は段の数で、0 は 2 段。切るとシングル）",
                    ),
                ],
                "collar",
            ),
        );
        // 肩パッドの厚さ（J-13）はダーツなしの欄のすぐ下に
        let at = f
            .iter()
            .position(|x| x["name"] == "dartless")
            .map_or(f.len(), |i| i + 1);
        f.splice(
            at..at,
            fields_json(
                &[(
                    "shoulder_pad",
                    0.0,
                    "肩パッドの厚さ（0 でなし。肩先を上げる）",
                )],
                "style",
            ),
        );
    }
    f
}

fn garment_fields_base(id: &str) -> Vec<Value> {
    let skirt = SkirtMeasurements::default();
    let bodice = BodiceMeasurements::default();
    let mut f = Vec::new();
    match id {
        "tight" | "aline" => {
            f.extend(fields_json(&skirt.fields(), "body"));
            if id == "aline" {
                f.extend(fields_json(
                    &[
                        ("flare", ALineOptions::default().flare, "裾の広がり"),
                        ("wrap_overlap", 0.0, "巻きスカートの前の重なり（0 でなし）"),
                    ],
                    "style",
                ));
            }
        }
        // 巻きスカート（仮の決め A-01・A-17・A-19）: A ラインの採寸の欄に、裾の広がり・前の重なり・前端の裾の丸み・留め方の欄
        "wrap" => {
            f.extend(fields_json(&skirt.fields(), "body"));
            f.extend(fields_json(
                &pattern_core::wrap::WrapOptions::default().fields(),
                "style",
            ));
        }
        // キャミソール・スリップドレス（仮の決め U-01）: 採寸の欄と、上端・胸ダーツ・裾・肩ひも・バイアス裁ちの欄。
        // 上端のバイアステープの始末と、肩ひもの長さを変える金具（仮の決め U-21・U-23）は選ぶ形で、既定は オフ
        "camisole" => {
            let m = pattern_core::camisole::CamisoleMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // フレンチスリーブのトップス・チュニック（仮の決め F-01）: 採寸の欄と、衿ぐり・後ろあき・袖・裾の欄
        "french" => {
            let m = pattern_core::french::FrenchMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // エプロン（仮の決め E-01）: 採寸の欄と、本体・胸当て・ひも・ポケットの欄
        "apron" => {
            let m = pattern_core::apron::ApronMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // スモック（仮の決め X-01）: 採寸の欄と、袖・裾・ポケットの欄
        "smock" => {
            let m = pattern_core::smock::SmockMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // レギンス・スパッツ（仮の決め Y-01）: 採寸の欄と、丈・仕上がりの割合・裾・ゴムの欄
        "leggings" => {
            let m = pattern_core::leggings::LeggingsMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // 帽子（仮の決め Z-01）: 採寸の欄は頭まわりと縫い代だけ。形の欄は ゆとり・サイドの高さ・トップ・つば
        "hat" => {
            let m = pattern_core::hat::HatMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // かぼちゃパンツ（仮の決め BL-01）: 採寸の欄は ウエスト・ヒップ・股上・縫い代。形の欄は ゆとり・股上に足す量・股下・ゴムの幅
        "bloomers" => {
            let m = pattern_core::bloomers::BloomersMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // スタイ（仮の決め ST-01）: 採寸の欄は 首回り・縫い代。形の欄は ゆとり・丈・幅・帯の幅
        "stai" => {
            let m = pattern_core::stai::StaiMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // チューリップハット（仮の決め TH-01）: 採寸の欄は 頭まわり・縫い代。形の欄は ゆとり・クラウンの深さ・つばの幅・つばの傾き
        "tulip" => {
            let m = pattern_core::tulip::TulipMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // ベビーベスト（仮の決め BV-01）: 採寸の欄は 胸囲・背丈・縫い代。形の欄は ゆとり・丈・肩幅・袖ぐりの深さ・裾の広がり・角の丸み
        "babyvest" => {
            let m = pattern_core::babyvest::BabyVestMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        // ベビーの帽子（仮の決め BH-01）: 採寸の欄は 頭まわり・縫い代。形の欄は ゆとり・クラウンの深さ・つばの幅・つばの傾き
        "babyhat" => {
            let m = pattern_core::babyhat::BabyHatMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
        }
        "pants" => f.extend(fields_json(&PantsMeasurements::default().fields(), "body")),
        // ジョガーパンツ（仮の決め G-01）: パンツの採寸の欄（ウエストのゆとりと裾の折り代はなし）と、リブ・ウエストの欄
        "jogger" => {
            use pattern_core::jogger;
            f.extend(fields_json(
                &jogger::body_fields(&jogger::default_measurements()),
                "body",
            ));
            f.extend(fields_json(
                &jogger::JoggerOptions::default().fields(),
                "style",
            ));
        }
        "flare" => {
            f.extend(fields_json(&FlareMeasurements::default().fields(), "body"));
            f.extend(fields_json(
                &[(
                    "bias_drop",
                    0.0,
                    "裾の下がり（バイアス、0 でなし。半円・円形で 1〜2 cm くらい）",
                )],
                "style",
            ));
        }
        "gather" => f.extend(fields_json(&GatherMeasurements::default().fields(), "body")),
        // サロペットスカート（仮の決め R-01）: ギャザースカートの採寸の欄（段の 2 つはなし）に背丈を足し、胸当て・肩ひもの欄
        "salopette" => {
            use pattern_core::salopette;
            let o = salopette::SalopetteOptions::default();
            f.extend(fields_json(
                &salopette::body_fields(&salopette::default_measurements(), &o),
                "body",
            ));
            f.extend(fields_json(&o.fields(), "style"));
        }
        "pleat" => f.extend(fields_json(&PleatMeasurements::default().fields(), "body")),
        "tee" => {
            let m = TeeMeasurements::default();
            f.extend(fields_json(&m.body_fields(), "body"));
            f.extend(fields_json(&m.style_fields(), "style"));
            f.extend(fields_json(
                &[
                    ("tank", 0.0, "袖なし（タンクトップ、袖ぐりはリブで始末）"),
                    ("kangaroo", 0.0, "前のポケット（カンガルーポケット）"),
                ],
                "style",
            ));
        }
        // パーカー（仮の決め H-01）: T シャツの採寸の欄（既定はパーカーの値）と、パーカーの形の欄
        "hoodie" => {
            let m = pattern_core::hoodie::default_measurements();
            let mut body = fields_json(&m.body_fields(), "body");
            for x in body.iter_mut() {
                if x["name"] == "bust_ease" {
                    x["ja"] = json!("バストのゆとり");
                }
            }
            f.extend(body);
            let o = pattern_core::hoodie::HoodieOptions::default().fields();
            f.extend(fields_json(
                &[
                    (
                        "below_waist",
                        m.below_waist,
                        "ウエストから裾までの丈（裾のリブを含む）",
                    ),
                    // ラグラン袖（仮の決め H-21）
                    o[8],
                    ("neck_drop", m.neck_drop, "前の衿ぐりを下げる量"),
                    ("neck_widen", m.neck_widen, "衿ぐりを広げる量"),
                    ("armhole_drop", m.armhole_drop, "袖ぐりを下げる量"),
                    // 落とした肩（仮の決め H-17）
                    (
                        "shoulder_drop",
                        m.shoulder_drop,
                        pattern_core::tee::SHOULDER_DROP_JA,
                    ),
                    (
                        "sleeve_length",
                        m.sleeve_length,
                        "袖丈（袖山の頂点から、袖口のリブを含む）",
                    ),
                    ("cuff_width", m.cuff_width, "袖口の一周（リブを付ける線）"),
                    o[0],
                    o[1],
                    o[2],
                    o[3],
                    (
                        "hood_height",
                        m.hood_height,
                        "フードの高さ（付け線から頭のてっぺん）",
                    ),
                    (
                        "hood_width",
                        m.hood_width,
                        "フードの奥行き（前の端から後ろ）",
                    ),
                    o[4],
                    ("hem", m.hem, "フードの前端の折り代"),
                    o[5],
                    o[6],
                    o[7],
                ],
                "style",
            ));
        }
        // トレーナー（仮の決め Q-01）: T シャツの採寸の欄（既定はトレーナーの値）と、トレーナーの形の欄
        "sweat" => {
            let m = pattern_core::sweat::default_measurements();
            let mut body = fields_json(&m.body_fields(), "body");
            for x in body.iter_mut() {
                if x["name"] == "bust_ease" {
                    x["ja"] = json!("バストのゆとり");
                }
            }
            f.extend(body);
            let o = pattern_core::sweat::SweatOptions::default().fields();
            f.extend(fields_json(
                &[
                    (
                        "below_waist",
                        m.below_waist,
                        "ウエストから裾までの丈（裾のリブを含む）",
                    ),
                    o[4],
                    ("neck_drop", m.neck_drop, "前の衿ぐりを下げる量"),
                    ("neck_widen", m.neck_widen, "衿ぐりを広げる量"),
                    ("armhole_drop", m.armhole_drop, "袖ぐりを下げる量"),
                    (
                        "shoulder_drop",
                        m.shoulder_drop,
                        pattern_core::tee::SHOULDER_DROP_JA,
                    ),
                    (
                        "sleeve_length",
                        m.sleeve_length,
                        "袖丈（肩先から、袖口のリブを含む）",
                    ),
                    ("cuff_width", m.cuff_width, "袖口の一周（リブを付ける線）"),
                    ("rib_width", m.rib_width, "衿ぐりのリブの幅（仕上がり）"),
                    (
                        "rib_ratio",
                        m.rib_ratio,
                        "衿ぐりのリブの長さ ÷ 衿ぐりの一周",
                    ),
                    o[0],
                    o[1],
                    o[2],
                    o[3],
                ],
                "style",
            ));
        }
        // カーディガン（仮の決め D-01）: T シャツの採寸の欄（既定はカーディガンの値）と、カーディガンの形の欄
        "cardigan" => {
            let m = pattern_core::cardigan::default_measurements();
            let mut body = fields_json(&m.body_fields(), "body");
            for x in body.iter_mut() {
                if x["name"] == "bust_ease" {
                    x["ja"] = json!("バストのゆとり");
                }
            }
            f.extend(body);
            let o = pattern_core::cardigan::CardiganOptions::default().fields();
            f.extend(fields_json(
                &[
                    (
                        "below_waist",
                        m.below_waist,
                        "ウエストから裾までの丈（裾のリブを含む）",
                    ),
                    // ラグラン袖（仮の決め D-21）
                    o[10],
                    o[6],
                    o[7],
                    (
                        "neck_drop",
                        m.neck_drop,
                        "前の衿ぐりを下げる量（丸首のとき）",
                    ),
                    ("neck_widen", m.neck_widen, "衿ぐりを広げる量"),
                    ("armhole_drop", m.armhole_drop, "袖ぐりを下げる量"),
                    (
                        "shoulder_drop",
                        m.shoulder_drop,
                        pattern_core::tee::SHOULDER_DROP_JA,
                    ),
                    (
                        "sleeve_length",
                        m.sleeve_length,
                        "袖丈（袖山の頂点から、袖口のリブを含む）",
                    ),
                    ("cuff_width", m.cuff_width, "袖口の一周（リブを付ける線）"),
                    o[4],
                    o[5],
                    o[8],
                    o[0],
                    o[1],
                    o[2],
                    o[3],
                    o[9],
                ],
                "style",
            ));
        }
        _ => {
            f.extend(fields_json(&bodice.fields(), "body"));
            if id != "dress" {
                f.extend(fields_json(
                    &[(
                        "dartless",
                        0.0,
                        "ダーツなし（ウエストのダーツを取らない箱型）",
                    )],
                    "style",
                ));
                f.extend(fields_json(
                    &[
                        ("below_waist", 0.0, "ウエストから下の丈（0 でウエスト丈）"),
                        ("hip", bodice.hip, "腰囲"),
                        ("hip_ease", bodice.hip_ease, "腰囲のゆとり"),
                        ("top_hem", bodice.top_hem, "裾の折り代"),
                        (
                            "peplum",
                            0.0,
                            "ペプラムの丈（ウエストに付けるフリル、0 でなし）",
                        ),
                        (
                            "peplum_sweep",
                            PEPLUM_SWEEP,
                            "ペプラムの広がり（全体の角度、360 で円形）",
                        ),
                    ],
                    "length",
                ));
            }
            if id != "bodice" {
                if id == "dress" {
                    f.extend(fields_json(
                        &[("dress_sleeveless", 0.0, "袖なし（ノースリーブ）")],
                        "sleeve",
                    ));
                }
                f.extend(fields_json(&SleeveOptions::default().fields(), "sleeve"));
                f.extend(fields_json(
                    &[
                        ("sleeve_flare", 0.0, "袖口の広がり（片側、0 で細くする）"),
                        ("cuff_height", 0.0, "カフスの高さ（0 でカフスなし）"),
                        ("sleeve_elastic", 0.0, "袖口にゴムを入れる"),
                        ("puff_sleeve", 0.0, "パフスリーブ（袖山と袖口にギャザー）"),
                        ("puff_amount", PUFF, "パフの切り開き（片側）"),
                    ],
                    "sleeve",
                ));
            }
            if id == "bodice" || id == "dress" {
                f.extend(fields_json(
                    &[
                        ("armhole_raise", 0.0, "脇を上げる量（マイナスで下げる）"),
                        ("shoulder_narrow", 0.0, "肩を狭める量"),
                    ],
                    "armhole",
                ));
            }
            if id == "bodice_sleeve_collar" {
                f.extend(fields_json(&CollarOptions::default().fields(), "collar"));
            }
            if id == "bodice_sleeve_flat" {
                f.extend(fields_json(
                    &[("flat_collar_width", FLAT_WIDTH, "衿幅")],
                    "collar",
                ));
            }
            if id == "bodice_sleeve_shirt" {
                let s = ShirtCollarOptions::default();
                f.extend(fields_json(
                    &[
                        ("stand_height", s.stand_height, "台衿の高さ"),
                        ("shirt_collar_width", s.collar_width, "上衿の幅"),
                        ("point_length", s.point_length, "衿先の長さ"),
                        ("collar_drop", s.collar_drop, "上衿の反り"),
                        (
                            "button_down",
                            0.0,
                            "ボタンダウン（衿先をボタンで身頃に留める）",
                        ),
                    ],
                    "collar",
                ));
                // 開衿（仮の決め B-51〜B-56）: 既定は 0 = 今までどおり台衿つきのシャツカラー
                f.extend(fields_json(
                    &[
                        (
                            "open_collar",
                            0.0,
                            "開衿（オープンカラー）にする（台衿なしの一枚衿。前を折り返して着る）",
                        ),
                        (
                            "open_collar_first",
                            pattern_core::opencollar::FIRST_BUTTON,
                            "開衿の 1 個目のボタン（衿ぐりの前中心から下へ）",
                        ),
                    ],
                    "collar",
                ));
                f.extend(fields_json(
                    &[
                        (
                            "shirt_yoke",
                            0.0,
                            "後ろヨークの深さ（後ろ中心の衿ぐりから、0 でなし）",
                        ),
                        (
                            "back_pleat",
                            0.0,
                            "後ろのひだ分（片側、ヨークの下の後ろ中心、0 でなし）",
                        ),
                        (
                            "front_yoke",
                            0.0,
                            "前ヨーク分（ヨークを肩から前へ回す幅、0 でなし）",
                        ),
                        (
                            "shirttail",
                            0.0,
                            "裾のカーブ（脇で裾を上げる高さ、0 で直線の裾）",
                        ),
                        (
                            "front_placket",
                            0.0,
                            "表前立て（左前の前端を別の帯にする、前見返しは右前だけ）",
                        ),
                    ],
                    "style",
                ));
                f.extend(fields_json(
                    &[(
                        "back_fold",
                        0.0,
                        "後ろ身頃とヨークを輪で裁つ（後ろ中心を縫わない）",
                    )],
                    "style",
                ));
                f.extend(fields_json(
                    &[("sleeve_placket", 0.0, "袖口の剣ボロ（カフスのあきの始末）")],
                    "sleeve",
                ));
                // 切り替えなしのシャツワンピース（仮の決め B-47〜B-49）: 既定は 0 = 今までどおり（丈は 40 cm まで）
                f.extend(fields_json(
                    &[
                        (
                            "shirt_dress",
                            0.0,
                            "シャツワンピースにする（丈を 90 cm まで。ボタンは台衿から同じ間隔で裾の 15 cm 上まで）",
                        ),
                        (
                            "shirt_side_slit",
                            0.0,
                            "脇スリットの長さ（シャツワンピースの両脇の裾、0 でなし）",
                        ),
                    ],
                    "length",
                ));
            }
            if id != "dress" {
                f.extend(fields_json(
                    &[
                        (
                            "front_extension",
                            ext_default(id),
                            if id == "bodice_sleeve_shirt" {
                                "持ち出し"
                            } else {
                                "持ち出し（0 で前あきなし）"
                            },
                        ),
                        ("buttons", 5.0, "ボタンの数"),
                    ],
                    "opening",
                ));
            } else {
                // 前あきのワンピース（仮の決め B-37・B-38）: 0 で今までどおり後ろ中心のファスナー
                f.extend(fields_json(
                    &[
                        (
                            "front_extension",
                            0.0,
                            "前あきの持ち出し（0 で前あきなし = 後ろファスナー）",
                        ),
                        (
                            "buttons",
                            DRESS_BUTTONS,
                            "身頃のボタンの数（スカートは同じ間隔で続ける）",
                        ),
                    ],
                    "opening",
                ));
                // ワンピースの衿（仮の決め B-42〜B-46）: 前あきのときだけ。どれも入れなければ衿なし（今までどおり）
                let c = ShirtCollarOptions::default();
                f.extend(fields_json(
                    &[
                        (
                            "shirt_collar",
                            0.0,
                            "シャツカラー（台衿つき）にする（前あきのとき）",
                        ),
                        ("stand_height", c.stand_height, "台衿の高さ"),
                        ("shirt_collar_width", c.collar_width, "上衿の幅"),
                        ("point_length", c.point_length, "衿先の長さ"),
                        ("collar_drop", c.collar_drop, "上衿の反り"),
                        (
                            "flat_collar_width",
                            0.0,
                            "フラットカラー（丸衿）の衿幅（0 でなし、前あきのとき）",
                        ),
                        (
                            "collar_height",
                            0.0,
                            "スタンドカラーの高さ（0 でなし、前あきのとき）",
                        ),
                        (
                            "collar_rise",
                            CollarOptions::default().collar_rise,
                            "スタンドカラーの前の反り上がり",
                        ),
                    ],
                    "collar",
                ));
            }
            if id == "dress" {
                let s = DressSkirt::default();
                f.extend(fields_json(
                    &[
                        ("skirt_length", s.length, "スカート丈"),
                        ("skirt_gather", s.gather, "スカートのギャザー分量"),
                        ("skirt_hem", s.hem, "スカートの裾の折り代"),
                        (
                            "skirt_flare",
                            s.flare,
                            "スカートの裾の広がり（脇で片側、0 で長方形）",
                        ),
                        ("lining", 0.0, "スカートに裏地を付ける"),
                        ("sash", 0.0, "共布ベルト（前で結ぶ）"),
                        (
                            "sash_tail",
                            SASH_TAIL,
                            "共布ベルトの結んだ先の長さ（片側、蝶結びの輪も含む）",
                        ),
                    ],
                    "skirt",
                ));
            }
            if id == "bodice" || id == "bodice_sleeve" || id == "dress" {
                f.extend(fields_json(
                    &[
                        ("neck_v", 0.0, "V ネックの深さ（前中心で下げる、0 で丸首）"),
                        (
                            "neck_wide",
                            0.0,
                            "衿ぐりを広げる（肩線に沿って、0 でそのまま）",
                        ),
                        (
                            "neck_v_back",
                            0.0,
                            "後ろ V ネックの深さ（後ろ中心で下げる、0 でそのまま）",
                        ),
                        (
                            "neck_square",
                            0.0,
                            "スクエアネックの深さ（前中心で下げて角にする、0 でなし）",
                        ),
                    ],
                    "facing",
                ));
                f.extend(fields_json(
                    &[
                        (
                            "bow_tie",
                            0.0,
                            "ボウタイ（片側のタイの長さ、前中心から先、0 でなし）",
                        ),
                        (
                            "bow_width",
                            pattern_core::shirtyoke::BOW_WIDTH,
                            "ボウタイの出来上がりの幅",
                        ),
                    ],
                    "style",
                ));
            }
            f.extend(fields_json(
                &[("facing_width", FACING_WIDTH, "見返し幅（0 で作らない）")],
                "facing",
            ));
            if id == "bodice" || id == "dress" {
                f.extend(fields_json(
                    &[("facing_combined", 0.0, "衿ぐりと袖ぐりの見返しを一枚にする")],
                    "facing",
                ));
            }
            if id == "bodice" {
                f.extend(fields_json(
                    &[("bodice_lining", 0.0, "身頃に裏地を付ける（見返しの代わり）")],
                    "facing",
                ));
            }
            if id == "bodice" || id == "bodice_sleeve" {
                f.extend(fields_json(
                    &[(
                        "back_opening",
                        0.0,
                        "後ろあき（衿ぐりから 12 cm、ボタンとループ）",
                    )],
                    "facing",
                ));
            }
        }
    }
    f
}

/// ブラウザ版の号数の表（号, ウエスト, ヒップ, 胸囲, 肩幅, mm）。7・9・11 号は pattern-core の SIZES・BUST_SIZES と同じ、
/// 5・13・15 号はそれを延ばした仮の値。5 号は胸囲に対して肩幅 38 cm が広すぎるので 37 cm にする。
const WEB_SIZES: [(&str, f64, f64, f64, f64); 6] = [
    ("5", 580.0, 840.0, 770.0, 370.0),
    ("7", 610.0, 870.0, 800.0, 380.0),
    ("9", 640.0, 910.0, 830.0, 380.0),
    ("11", 670.0, 950.0, 860.0, 380.0),
    ("13", 700.0, 980.0, 890.0, 380.0),
    ("15", 730.0, 1010.0, 920.0, 380.0),
];

/// 紳士の表（名前, 胸囲, ウエスト, ヒップ, 肩幅, 背丈, 首回り, 腰丈, 股上, パンツ丈, 裾幅; mm）。独自の仮の値。
const MEN_SIZES: [(&str, [f64; 10]); 5] = [
    (
        "S",
        [
            860.0, 720.0, 880.0, 410.0, 440.0, 370.0, 200.0, 290.0, 980.0, 420.0,
        ],
    ),
    (
        "M",
        [
            900.0, 760.0, 920.0, 425.0, 450.0, 380.0, 205.0, 295.0, 1000.0, 440.0,
        ],
    ),
    (
        "L",
        [
            940.0, 800.0, 960.0, 440.0, 460.0, 390.0, 210.0, 300.0, 1020.0, 460.0,
        ],
    ),
    (
        "XL",
        [
            980.0, 860.0, 1000.0, 455.0, 470.0, 400.0, 215.0, 305.0, 1030.0, 480.0,
        ],
    ),
    (
        "XXL",
        [
            1020.0, 920.0, 1040.0, 470.0, 480.0, 410.0, 220.0, 310.0, 1040.0, 500.0,
        ],
    ),
];
/// 子どもの表（身長 cm の名前、同じ並び + T シャツの袖丈・丈・袖口）。独自の仮の値。
const KIDS_SIZES: [(&str, [f64; 13]); 6] = [
    (
        "100",
        [
            520.0, 480.0, 560.0, 260.0, 250.0, 270.0, 120.0, 180.0, 560.0, 280.0, 120.0, 150.0,
            220.0,
        ],
    ),
    (
        "110",
        [
            560.0, 500.0, 600.0, 280.0, 265.0, 280.0, 130.0, 194.0, 630.0, 300.0, 130.0, 160.0,
            230.0,
        ],
    ),
    (
        "120",
        [
            600.0, 520.0, 650.0, 300.0, 280.0, 290.0, 140.0, 208.0, 700.0, 320.0, 140.0, 170.0,
            240.0,
        ],
    ),
    (
        "130",
        [
            640.0, 540.0, 700.0, 320.0, 300.0, 300.0, 150.0, 222.0, 770.0, 340.0, 150.0, 180.0,
            250.0,
        ],
    ),
    (
        "140",
        [
            680.0, 560.0, 760.0, 340.0, 320.0, 310.0, 160.0, 236.0, 840.0, 360.0, 160.0, 190.0,
            260.0,
        ],
    ),
    (
        "150",
        [
            740.0, 590.0, 820.0, 360.0, 350.0, 320.0, 170.0, 250.0, 910.0, 380.0, 170.0, 200.0,
            270.0,
        ],
    ),
];

/// 5 mm 単位に丸める。
fn round5(x: f64) -> f64 {
    (x / 5.0).round() * 5.0
}

/// 子どものジャケット・コートの号の値（仮の決め S-17・S-18）: 子どものシャツと同じダーツなしの箱型で、
/// ゆとり・丈・袖・前あき・見返し・ラペル・ベンツを子どもの大きさに。`v` は子どもの表の行、号の名前 = 身長（cm）は丈から戻さず、
/// 背丈・パンツ丈（ウエストから足首）・肩幅・胸囲から決める
fn kid_jacket_row(id: &str, v: &[f64], put: &mut dyn FnMut(&str, f64)) {
    let coat = id == "coat";
    let ease = if coat { KID_COAT_EASE } else { KID_JACKET_EASE };
    put("bust", v[0]);
    put("waist", v[1]);
    put("hip", v[2]);
    put("shoulder_width", v[3]);
    put("back_length", v[4]);
    put("neck", v[5]);
    put("bust_ease", ease);
    // ウエスト・腰のゆとりは子どものシャツと同じ式（脇のしぼりを片身 14 mm に、裾は胸と同じ幅以上に）
    put("waist_ease", (v[0] + ease - 56.0 - v[1]).round());
    let hip_min = if coat {
        KID_COAT_HIP_EASE
    } else {
        KID_JACKET_HIP_EASE
    };
    put("hip_ease", (v[0] + ease - v[2]).max(hip_min).round());
    // 丈: ジャケットは 11.5 cm + 腰丈の半分（17.5〜20 cm。腰が隠れ、身頃原型の腰の高さ 20 cm を越えないので、
    // どの号も同じ形の組み立てになってグレーディングで重ねられる）、コートはパンツ丈（ウエストから足首）の半分（ひざ上。動きやすく、裾を踏まない）
    let below = if coat {
        round5(KID_COAT_LENGTH * v[8])
    } else {
        round5(KID_JACKET_BELOW.0 + KID_JACKET_BELOW.1 * v[6])
    };
    put("below_waist", below);
    // 袖丈は背丈から（子どものシャツの長袖 + 1 cm、コートはさらに 2 cm）、袖口は胸囲から
    let (sl, cw) = if coat {
        KID_COAT_SLEEVE
    } else {
        KID_JACKET_SLEEVE
    };
    put("sleeve_length", (1.6 * v[4] - 70.0 + sl).round());
    put("cuff_width", (0.2 * v[0] + cw).round());
    put("dartless", 1.0);
    // 小さいボタン（直径 1.5〜1.8 cm）に合わせて持ち出しを狭く、見返しも肩幅に合わせて狭く
    put("front_extension", if coat { 20.0 } else { 15.0 });
    put("facing_width", if coat { 50.0 } else { 45.0 });
    // ボタンの数は表の中で同じ（グレーディングで形の組み立てが変わらないように）
    put("buttons", KID_JACKET_BUTTONS);
    // ラペルの幅とゴージの高さは肩幅に比例（婦人 9 号の肩幅 38 cm で 7.5 cm・4 cm、欄の下限まで）
    let lw = round5(lapel::LAPEL_WIDTH * v[3] / 380.0) + if coat { 5.0 } else { 0.0 };
    put("lapel_width", lw.max(lapel::LAPEL_WIDTH_RANGE.0));
    put(
        "gorge_depth",
        (lapel::GORGE_DEPTH * v[3] / 380.0)
            .round()
            .max(lapel::GORGE_DEPTH_RANGE.0),
    );
    if coat {
        // コートの既定のベンツ（35 cm）は子どもの丈に入らない（100・110 は下限の 10 cm も入らない）。ひざ上の丈で
        // 歩幅は足りるので、どの号もなし（号で付けたり外したりすると、グレーディングで形の組み立てが変わる）
        put("back_vent", 0.0);
        // 腰のパッチポケットの深さ（幅は見本が決める）
        put("pocket_depth", round5(KID_POCKET * (v[0] + ease)) + 20.0);
    }
}

/// 子どものベストの号の値（仮の決め S-19）
fn kid_vest_row(v: &[f64], put: &mut dyn FnMut(&str, f64)) {
    put("bust", v[0]);
    put("waist", v[1]);
    put("hip", v[2]);
    put("shoulder_width", v[3]);
    put("back_length", v[4]);
    put("neck", v[5]);
    put("bust_ease", KID_VEST_EASE);
    put("waist_ease", (v[0] + KID_VEST_EASE - 56.0 - v[1]).round());
    put("hip_ease", (v[0] + KID_VEST_EASE - v[2]).max(60.0).round());
    put("below_waist", round5(KID_VEST_BELOW * v[4]));
    put("vest_v", round5(KID_VEST_V * v[4]));
    put("vest_point", round5(KID_VEST_POINT * v[4]));
    put("buttons", KID_VEST_BUTTONS);
    // 肩を狭める量は 5 mm（1 cm では 100 の裏地なしで肩の見返しが重なる）、袖ぐりを下げる量は大人（2 cm）の半分
    put("shoulder_narrow", 5.0);
    put("armhole_raise", -10.0);
    // 見返し幅は 3 cm（裏地なしにしたとき、肩で衿ぐりと袖ぐりの見返しが重ならない幅。子どもの袖なし身頃 S-15 と同じ）
    put("facing_width", 30.0);
    put("dartless", 1.0);
}

/// 紳士のパーカーの号の値（mm、仮の決め H-14）: 胸囲のゆとり、ウエストから下の丈（裾のリブを含む）、フードの高さと奥行き。
/// 丈は 25 cm（217 で 26 cm から直した）: リブ 6 cm を引いた身頃の裾が、腰の線（ウエストの 20 cm 下）の 1 cm 上になる（婦人と同じ余裕。
/// 26 cm では裾が腰の線ちょうどで、丈やリブを 1 mm 変えると脇線の組み立てが変わった）
const MEN_HOODIE_EASE: f64 = 180.0;
const MEN_HOODIE_BELOW: f64 = 250.0;
const MEN_HOODIE_HOOD: (f64, f64) = (360.0, 260.0);
/// 子どものパーカーの号の値（仮の決め H-15）: 胸囲のゆとり（mm）、袖丈 ÷ 身長（袖口のリブを含む）、裾と袖口のリブの幅（mm）
const KID_HOODIE_EASE: f64 = 120.0;
const KID_HOODIE_SLEEVE: f64 = 3.4;
const KID_HOODIE_RIB: f64 = 40.0;

/// 紳士のトレーナーの号の値（mm、仮の決め Q-09）: 胸囲のゆとり、ウエストから下の丈（裾のリブを含む）
const MEN_SWEAT_EASE: f64 = 160.0;
const MEN_SWEAT_BELOW: f64 = 250.0;
/// 子どものトレーナーの号の値（仮の決め Q-10）: 胸囲のゆとり（mm）、袖丈 ÷ 身長（袖口のリブを含む）、裾と袖口のリブの幅（mm）、衿ぐりのリブの幅（mm）
const KID_SWEAT_EASE: f64 = 100.0;
const KID_SWEAT_SLEEVE: f64 = 3.3;
const KID_SWEAT_RIB: f64 = 40.0;
const KID_SWEAT_NECK_RIB: f64 = 20.0;

/// 紳士のカーディガンの号の値（mm、仮の決め D-15）: 胸囲のゆとり、ウエストから下の丈（裾のリブを含む）
const MEN_CARDIGAN_EASE: f64 = 140.0;
const MEN_CARDIGAN_BELOW: f64 = 240.0;
/// 子どものカーディガンの号の値（仮の決め D-16）: 胸囲のゆとり（mm）、袖丈 ÷ 身長（袖口のリブを含む）、裾と袖口のリブの幅（mm）、前立ての幅（mm）
const KID_CARDIGAN_EASE: f64 = 100.0;
const KID_CARDIGAN_SLEEVE: f64 = 3.3;
const KID_CARDIGAN_RIB: f64 = 40.0;
const KID_CARDIGAN_BAND: f64 = 25.0;
/// 紳士・子どものカーディガンの V あき止まりの深さ ÷ 背丈（5 mm 単位。婦人の既定 22 cm ÷ 38 cm。仮の決め D-15・D-16）
const CARDIGAN_V_RATIO: f64 = 0.58;

/// 紳士のジョガーパンツの号の値（mm、仮の決め G-10）: ヒップのゆとり、パンツの表の丈から引く分（足首の丈に）、表の裾幅から引く分
const MEN_JOGGER_EASE: f64 = 60.0;
const MEN_JOGGER_SHORTER: f64 = 30.0;
const MEN_JOGGER_NARROWER: f64 = 100.0;
/// 子どものジョガーパンツの号の値（仮の決め G-11）: ヒップのゆとり（mm）、パンツの表の丈から引く分（mm）、裾の一周 ÷ ヒップ、
/// 裾のリブの幅とウエストベルトの幅（mm）
const KID_JOGGER_EASE: f64 = 60.0;
const KID_JOGGER_SHORTER: f64 = 20.0;
const KID_JOGGER_HEM: f64 = 0.36;
const KID_JOGGER_RIB: f64 = 40.0;
const KID_JOGGER_BELT: f64 = 30.0;

/// 紳士・子どもの行の値を、アイテムの欄にある項目だけにする。
fn table_row(id: &str, name: &str, table: &str, label: String, v: &[f64]) -> Value {
    let mut vals = serde_json::Map::new();
    let mut put = |k: &str, x: f64| {
        vals.insert(k.into(), json!(x));
    };
    match id {
        "pants" => {
            put("waist", v[1]);
            put("hip", v[2]);
            put("hip_depth", v[6]);
            put("crotch_depth", v[7]);
            put("length", v[8]);
            // 子どもの号は股上が浅く、深さ 15 cm の前のパッチポケットが収まらない（ヒップ 80 cm 未満）ので、
            // 深さ = 15 cm × ヒップ / 84 cm を 5 mm 単位に切り下げて 5 mm 浅く（仮の決め B-29）
            if table == "k" && v[2] < 800.0 {
                put(
                    "pocket_depth",
                    (POCKET_DEPTH * v[2] / 840.0 / 5.0).floor() * 5.0 - 5.0,
                );
            }
            put("hem_width", v[9]);
        }
        "bodice_sleeve_shirt" => {
            put("bust", v[0]);
            put("waist", v[1]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            let kid = v.len() > 10;
            // 長袖の袖丈（袖山の頂点から）と袖口（仮の値）: 紳士は胸囲、子どもは背丈から
            let (sl, cuff) = if kid {
                (1.6 * v[4] - 70.0, 0.2 * v[0] + 60.0)
            } else {
                (590.0 + (v[0] - 860.0) / 4.0, 240.0 + (v[0] - 860.0) / 8.0)
            };
            put("sleeve_length", sl.round());
            put("cuff_width", cuff.round());
            if kid {
                // 子どもの衿は小さめ（大人の既定 3・4.5・7 cm では大きすぎる）
                put("stand_height", 25.0);
                put("shirt_collar_width", 35.0);
                put("point_length", 50.0);
            } else {
                // 紳士の長袖はカフスつき（袖口の一周が手首に近いので、閉じた袖口では手が通りにくい）
                put("cuff_height", 60.0);
            }
            // ゆったりめのゆとり（子どもは肩幅との釣り合いで多め）。ウエストのゆとりは、ウエスト（ゆとり込み）が
            // 胸囲（ゆとり込み）の 1/4 − 14 mm になるだけ足して、ダーツと脇のしぼりを小さくする（検査の下限 −11 mm に 3 mm の余裕。仮の決め）
            let ease = if kid { 130.0 } else { 100.0 };
            put("bust_ease", ease);
            put("waist_ease", (v[0] + ease - 56.0 - v[1]).round());
            // シャツの丈: ウエストから下へ（紳士 30 cm、子どもは背丈の 0.6 倍で 17 cm まで。裾の折り代を足して腰の高さを越えると形の組み立てが変わるので）
            put(
                "below_waist",
                if kid {
                    (0.6 * v[4]).min(170.0).round()
                } else {
                    300.0
                },
            );
            // 腰囲のゆとり: 脇が裾へ向かって内側へ入らないよう、胸囲（ゆとり込み）以上に
            put("hip_ease", (v[0] + ease - v[2]).max(60.0).round());
            // ボタンの数は表の中で同じにする（グレーディングで形の組み立てが変わらないように）
            put("buttons", if kid { 5.0 } else { 7.0 });
            // 紳士・子どものシャツはダーツなしの箱型で、後ろヨークつき（仮の決め）
            put("dartless", 1.0);
            put("shirt_yoke", if kid { 50.0 } else { 70.0 });
            put("sleeve_placket", if kid { 0.0 } else { 1.0 });
            // 紳士はヨークを肩から前へ 2.5 cm 回す（前ヨーク線）
            put("front_yoke", if kid { 0.0 } else { 25.0 });
            // 裾は脇で上がるカーブ（シャツテール）
            put("shirttail", if kid { 40.0 } else { 60.0 });
            // 紳士は左前に表前立て
            put("front_placket", if kid { 0.0 } else { 1.0 });
            // 紳士は後ろを輪で裁ち、ひだは表に縫い目の出ないボックスプリーツ
            put("back_fold", if kid { 0.0 } else { 1.0 });
            // 紳士は後ろ中心にひだ（左右で 4 cm）
            if !kid {
                put("back_pleat", 20.0);
            }
        }
        // 紳士のジャケット（仮の決め J-20〜J-23）: ダーツなしの箱型（紳士のシャツと同じ考え方）で、
        // ゆとり・丈・袖をジャケットの値に。前の合わせ（着る人の左が上）は型紙の形を変えない
        // （前身頃は左右同じ形を 2 枚裁ち、ボタンホールを作る側が変わるだけ。作り方メモに書く）
        // ジョガーパンツ（仮の決め G-10・G-11）: パンツの表の値から、丈は足首まで、裾はリブを付ける細さに
        "jogger" => {
            put("waist", v[1]);
            put("hip", v[2]);
            put("hip_depth", v[6]);
            put("crotch_depth", v[7]);
            if table == "k" {
                put("hip_ease", KID_JOGGER_EASE);
                put("length", v[8] - KID_JOGGER_SHORTER);
                put(
                    "hem_width",
                    round5(KID_JOGGER_HEM * v[2]).max(pattern_core::jogger::HEM_RANGE.0),
                );
                put("hem_rib", KID_JOGGER_RIB);
                put("belt_width", KID_JOGGER_BELT);
            } else {
                put("hip_ease", MEN_JOGGER_EASE);
                put("length", v[8] - MEN_JOGGER_SHORTER);
                put("hem_width", v[9] - MEN_JOGGER_NARROWER);
            }
        }
        // パーカー（仮の決め H-14・H-15）: 紳士はゆとり・丈・袖・フードを大きく、子どもは身長（号の名前）から
        // カーディガン（仮の決め D-15・D-16）: 紳士はゆとり・丈・袖を大きく、子どもは身長（号の名前）から
        "cardigan" => {
            put("bust", v[0]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            put("v_depth", round5(CARDIGAN_V_RATIO * v[4]));
            if table == "k" {
                let n: f64 = name.parse().unwrap_or(100.0);
                put("bust_ease", KID_CARDIGAN_EASE);
                put(
                    "hip_ease",
                    (v[0] + KID_CARDIGAN_EASE - v[2]).max(40.0).round(),
                );
                // 丈は T シャツの丈 + 4 cm（リブ 4 cm を含む）。パーカー（H-15）と同じ考え方
                put("below_waist", v[11] + 40.0);
                // 衿ぐりは広げない（広げると 100 で肩線が 6 cm より短くなる）
                put("neck_widen", 0.0);
                put("sleeve_length", round5(KID_CARDIGAN_SLEEVE * n));
                put("cuff_width", round5(0.3 * v[0]).max(160.0));
                put("hem_rib", KID_CARDIGAN_RIB);
                put("cuff_rib", KID_CARDIGAN_RIB);
                put("band_width", KID_CARDIGAN_BAND);
            } else {
                put("bust_ease", MEN_CARDIGAN_EASE);
                put(
                    "hip_ease",
                    (v[0] + MEN_CARDIGAN_EASE - v[2]).max(60.0).round(),
                );
                put("below_waist", MEN_CARDIGAN_BELOW);
                put("sleeve_length", (610.0 + (v[0] - 860.0) / 4.0).round());
                put("cuff_width", (240.0 + (v[0] - 860.0) / 8.0).round());
            }
        }
        // トレーナー（仮の決め Q-09・Q-10）: 紳士はゆとり・丈・袖を大きく、子どもは身長（号の名前）から
        "sweat" => {
            put("bust", v[0]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            if table == "k" {
                let n: f64 = name.parse().unwrap_or(100.0);
                put("bust_ease", KID_SWEAT_EASE);
                put("hip_ease", (v[0] + KID_SWEAT_EASE - v[2]).max(40.0).round());
                // 丈は T シャツの丈 + 4 cm（リブ 4 cm を含む）。パーカー（H-15）と同じ考え方
                put("below_waist", v[11] + 40.0);
                // 衿ぐりは広げずに 3 cm 下げる（子どもの T シャツ・パーカーと同じ。かぶって頭が通る）
                put("neck_drop", 30.0);
                put("neck_widen", 0.0);
                put("armhole_drop", 10.0);
                put("sleeve_length", round5(KID_SWEAT_SLEEVE * n));
                put("cuff_width", round5(0.3 * v[0]).max(160.0));
                put("hem_rib", KID_SWEAT_RIB);
                put("cuff_rib", KID_SWEAT_RIB);
                put("rib_width", KID_SWEAT_NECK_RIB);
            } else {
                put("bust_ease", MEN_SWEAT_EASE);
                put("hip_ease", (v[0] + MEN_SWEAT_EASE - v[2]).max(80.0).round());
                put("below_waist", MEN_SWEAT_BELOW);
                put("sleeve_length", (610.0 + (v[0] - 860.0) / 4.0).round());
                put("cuff_width", (260.0 + (v[0] - 860.0) / 8.0).round());
            }
        }
        "hoodie" => {
            put("bust", v[0]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            if table == "k" {
                let n: f64 = name.parse().unwrap_or(100.0);
                put("bust_ease", KID_HOODIE_EASE);
                put(
                    "hip_ease",
                    (v[0] + KID_HOODIE_EASE - v[2]).max(40.0).round(),
                );
                // 丈は T シャツの丈 + 4 cm（リブ 4 cm を含む）。身頃の裾が腰の線（ウエストの 20 cm 下）を越えないので、
                // どの号も脇線の組み立てが同じになり、グレーディングで重ねられる
                put("below_waist", v[11] + 40.0);
                // 衿ぐりは広げずに 3 cm 下げる（子どもの T シャツと同じ。広げると 100 で肩線が 6 cm より短くなる）
                put("neck_drop", 30.0);
                put("neck_widen", 0.0);
                put("armhole_drop", 10.0);
                put("sleeve_length", round5(KID_HOODIE_SLEEVE * n));
                put("cuff_width", round5(0.3 * v[0]).max(160.0));
                put("hem_rib", KID_HOODIE_RIB);
                put("cuff_rib", KID_HOODIE_RIB);
                put("hood_height", round5(280.0 + 0.8 * (n - 100.0)));
                put("hood_width", round5(200.0 + 0.4 * (n - 100.0)));
            } else {
                put("bust_ease", MEN_HOODIE_EASE);
                put(
                    "hip_ease",
                    (v[0] + MEN_HOODIE_EASE - v[2]).max(100.0).round(),
                );
                put("below_waist", MEN_HOODIE_BELOW);
                put("sleeve_length", (630.0 + (v[0] - 860.0) / 4.0).round());
                put("cuff_width", (270.0 + (v[0] - 860.0) / 8.0).round());
                put("hood_height", MEN_HOODIE_HOOD.0);
                put("hood_width", MEN_HOODIE_HOOD.1);
            }
        }
        "jacket" | "coat" if table == "k" => kid_jacket_row(id, v, &mut put),
        "vest" if table == "k" => kid_vest_row(v, &mut put),
        "jacket" | "coat" => {
            // 紳士のコート（C-11）: 紳士のジャケットと同じ式で、ゆとり・丈・袖だけコートの値に（ボタンの数は既定のまま）
            let coat = id == "coat";
            let (ease, below, hip_min, (sl, cw)) = if coat {
                (
                    MEN_COAT_EASE,
                    MEN_COAT_BELOW,
                    MEN_COAT_HIP_EASE,
                    MEN_COAT_SLEEVE,
                )
            } else {
                (MEN_JACKET_EASE, MEN_JACKET_BELOW, 100.0, (0.0, 0.0))
            };
            put("bust", v[0]);
            put("waist", v[1]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            put("bust_ease", ease);
            // ウエスト・腰のゆとりは紳士のシャツと同じ式（脇のしぼりを片身 14 mm に、裾は胸と同じ幅以上に）
            put("waist_ease", (v[0] + ease - 56.0 - v[1]).round());
            put("hip_ease", (v[0] + ease - v[2]).max(hip_min).round());
            put("below_waist", below);
            if !coat {
                put("buttons", MEN_JACKET_BUTTONS);
            }
            put("sleeve_length", (600.0 + sl + (v[0] - 860.0) / 4.0).round());
            put("cuff_width", (280.0 + cw + (v[0] - 860.0) / 8.0).round());
            put("dartless", 1.0);
        }
        // 紳士のベスト（仮の決め W-11）: 紳士のジャケットと同じ考え方（ダーツなしの箱型、脇のしぼりは片身 14 mm）で、
        // ゆとりと丈をベストの値に（ボタンの数・袖ぐり・とがりは既定のまま）
        "vest" => {
            put("bust", v[0]);
            put("waist", v[1]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            put("bust_ease", MEN_VEST_EASE);
            put("waist_ease", (v[0] + MEN_VEST_EASE - 56.0 - v[1]).round());
            put("hip_ease", (v[0] + MEN_VEST_EASE - v[2]).max(60.0).round());
            put("below_waist", MEN_VEST_BELOW);
            put("vest_v", MEN_VEST_V);
            put("dartless", 1.0);
        }
        // 子どものブラウス（仮の決め S-12）: 子どものワンピースと同じゆとり・五分袖、ダーツなしの箱型、
        // 丈は子どものシャツと同じ（背丈の 0.6 倍で 17 cm まで）、丸衿は小さめ
        "bodice" | "bodice_sleeve" | "bodice_sleeve_flat" | "bodice_sleeve_collar" => {
            put("bust", v[0]);
            put("waist", v[1]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            let ease = 130.0;
            put("bust_ease", ease);
            put("waist_ease", (v[0] + ease - 56.0 - v[1]).round());
            put("hip_ease", (v[0] + ease - v[2]).max(60.0).round());
            if id == "bodice" {
                // 袖なし（仮の決め S-15）: 肩で衿ぐりと袖ぐりの見返しが重ならない幅（子どものワンピースと同じ）
                put("facing_width", 30.0);
                // 袖なしは脇の下が下がりすぎないよう袖ぐりを 1 cm 上げる（ゆとりは袖つきと同じ 13 cm のため）
                put("armhole_raise", 10.0);
            } else {
                put("sleeve_length", (0.75 * v[4]).round());
                put("cuff_width", (0.36 * v[0]).round());
            }
            put("below_waist", (0.6 * v[4]).min(170.0).round());
            put("dartless", 1.0);
            // 頭が通るあき: 丸衿・スタンドカラーは前あき（持ち出し 1.5 cm・ボタン 5 個）、衿なしは後ろあき
            if id == "bodice_sleeve_flat" || id == "bodice_sleeve_collar" {
                put("front_extension", 15.0);
                put("buttons", 5.0);
            } else {
                put("back_opening", 1.0);
            }
            if id == "bodice_sleeve_flat" {
                put("flat_collar_width", 50.0);
            }
            // スタンドカラーは子どもの首に合わせて低く（大人 35 mm → 25 mm、反り上がり 10 mm、仮の決め S-15）
            if id == "bodice_sleeve_collar" {
                put("collar_height", 25.0);
                // 前の反り上がりは衿の高さの半分まで
                put("collar_rise", 10.0);
            }
        }
        // 子どものスカート（仮の決め）: 丈はパンツ丈（ウエストから足首）の半分（ひざ上、30 cm 以上、プリーツは 35 cm 以上）、
        // ひだは半身 6 本・奥行き 2 cm（ヒップが小さく、大人の 8 本・3 cm では重なりすぎる）
        "gather" | "flare" | "pleat" => {
            put("waist", v[1]);
            // プリーツは裏地（350 mm 以上）を付けられる丈から
            let min = if id == "pleat" { 350.0 } else { 300.0 };
            put("length", (0.5 * v[8]).round().max(min));
            // 子どものギャザースカートはゴムのウエストを最初から
            if id == "gather" {
                put("elastic_waist", 1.0);
            }
            if id == "pleat" {
                put("hip", v[2]);
                put("hip_depth", v[6]);
                put("pleats", 6.0);
                put("pleat_depth", 20.0);
            }
        }
        // 子どものサロペットスカート（仮の決め R-11）: スカート丈はギャザースカートと同じ（パンツ丈の半分、30 cm 以上）、
        // 胸当ては胸囲と背丈から、肩ひもは細く
        "salopette" => {
            use pattern_core::salopette;
            put("waist", v[1]);
            put("length", (0.5 * v[8]).round().max(300.0));
            put("back_length", v[4]);
            put("bib_width", salopette::bib_width_for(v[0]));
            put("bib_height", salopette::bib_height_for(v[4]));
            put("strap_width", salopette::KID_STRAP_WIDTH);
        }
        // 子どもの A ラインスカート（仮の決め S-14）: 丈はパンツ丈の半分（最小 35 cm、小さい号はひざ下になる）、
        // 裾の広がりは大人の 40 mm より控えめの 30 mm
        "aline" => {
            put("waist", v[1]);
            put("hip", v[2]);
            put("hip_depth", v[6]);
            put("length", (0.5 * v[8]).round().max(350.0));
            put("flare", 30.0);
        }
        // 子どもの巻きスカート（仮の決め A-08）: 子どもの A ライン（S-14）と同じ値。ひもの欄は画面で使えなくする
        "wrap" => {
            put("waist", v[1]);
            put("hip", v[2]);
            put("hip_depth", v[6]);
            put("length", (0.5 * v[8]).round().max(350.0));
            put("flare", 30.0);
        }
        // 子どものフレンチスリーブのトップス（仮の決め F-12・F-13）: 丈は子どもの T シャツと同じ（ウエストから下）。
        // 首が細く、広い衿ぐりにできないので、衿ぐりは首の付け根から 2.5 cm 広げるだけにして、頭が通る長さの後ろあきを付ける
        // （頭まわりは身長から）。ひも・リボンは付けない（後ろあきはボタンと糸ループ）
        "french" => {
            use pattern_core::french;
            let height: f64 = name.parse().unwrap_or(100.0);
            let mut m = french::FrenchMeasurements {
                bust: v[0],
                hip: v[2],
                shoulder_width: v[3],
                back_length: v[4],
                head: french::kid_head(height),
                below_waist: v[11],
                bust_ease: french::KID_BUST_EASE,
                neck_width: french::kid_neck_width(v[0]),
                neck_front: french::kid_neck_front(v[4]),
                neck_back: french::KID_NECK_BACK,
                sleeve: french::KID_SLEEVE,
                drop: french::KID_DROP,
                front_drop: french::KID_FRONT_DROP,
                ..Default::default()
            };
            m.slit = french::slit_for(&m);
            put("bust", m.bust);
            put("hip", m.hip);
            put("shoulder_width", m.shoulder_width);
            put("back_length", m.back_length);
            put("head", m.head);
            put("below_waist", m.below_waist);
            put("bust_ease", m.bust_ease);
            put("french_neck_width", m.neck_width);
            put("french_neck_front", m.neck_front);
            put("french_neck_back", m.neck_back);
            put("french_slit", m.slit);
            put("french_sleeve", m.sleeve);
            put("french_drop", m.drop);
            put("french_front_drop", m.front_drop);
        }
        // 子どものエプロン（仮の決め E-11・E-12）: 本体の幅はヒップから、胸当ては胸囲と背丈から、丈は身長から、ひもは細め。
        // 結ぶひもの欄（首ひもと腰ひも・腰エプロン）は既定の 0 のまま（画面で選べない）
        "apron" => {
            use pattern_core::apron;
            let height: f64 = name.parse().unwrap_or(100.0);
            let width = apron::kid_width(v[2]);
            put("waist", v[1]);
            put("bust", v[0]);
            put("back_length", v[4]);
            put("head", pattern_core::french::kid_head(height));
            put("apron_length", apron::kid_length(height));
            put("apron_width", width);
            put("apron_bib_width", apron::kid_bib_width(v[0]));
            put("apron_bib", apron::kid_bib(v[4]));
            put("apron_strap", apron::KID_STRAP);
            put("apron_pocket", apron::kid_pocket(width));
        }
        // 子どものスモック（仮の決め X-12・X-13）: ゆとり 22 cm、丈・袖丈は身長から、袖口・ポケットは胸囲から、頭まわりは身長から。
        // ひも・ボタン・金具のない形なので、号で切る欄はない（袖口のゴムは既定の 1 のまま）
        "smock" => {
            use pattern_core::smock;
            let height: f64 = name.parse().unwrap_or(100.0);
            put("bust", v[0]);
            put("hip", v[2]);
            put("back_length", v[4]);
            put("neck", v[5]);
            put("head", pattern_core::french::kid_head(height));
            put("below_waist", smock::kid_length(height));
            put("bust_ease", smock::KID_BUST_EASE);
            put("smock_sleeve", smock::kid_sleeve(height));
            put("smock_cuff", smock::kid_cuff(v[0]));
            put("smock_pocket", smock::kid_pocket(v[0]));
        }
        // 子どものレギンス（仮の決め Y-12・Y-13）: 股下（体）は パンツ丈 − 股上 − 4 cm、丈は足首まで。
        // ひも・ボタン・金具のない形なので、号で切る欄はない
        "leggings" => {
            use pattern_core::leggings;
            put("waist", v[1]);
            put("hip", v[2]);
            put("crotch_depth", v[7]);
            put("inseam", leggings::kid_inseam(v[8], v[7]));
            put("leggings_length", leggings::kid_length(v[8], v[7]));
        }
        // 子どものキャミソール（仮の決め U-12・U-13）: 丈は子どもの T シャツと同じ（ウエストから下）、上端は背丈から、
        // 胸ダーツなし、肩ひもは太め。ひも・リボンは付けない
        "camisole" => {
            use pattern_core::camisole;
            put("bust", v[0]);
            put("hip", v[2]);
            put("back_length", v[4]);
            put("below_waist", v[11]);
            put("cami_rise", camisole::rise_for(v[4]));
            put("cami_dip", camisole::KID_DIP);
            put("cami_dart", 0.0);
            put("cami_strap", camisole::KID_STRAP_WIDTH);
        }
        "dress" => {
            // 子どものワンピース: 胸・ウエスト・肩・背丈・首は表から。ウエストのゆとりは、シャツと同じ式で
            // ダーツと脇のしぼりを小さく（子どもは胸とウエストの差が小さい）。胸のゆとりは肩幅との釣り合いで 13 cm（シャツと同じ）。スカート丈はひざ丈の目安でパンツ丈（ウエストから足首）の 0.55 倍、
            // 袖丈は背丈の 0.75 倍（五分袖、袖山の高さ + 8 cm 以上）、袖口は胸囲の 0.36 倍（袖幅より狭く）（いずれも仮の決め）
            put("bust", v[0]);
            put("waist", v[1]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            let ease = 130.0;
            put("bust_ease", ease);
            put("waist_ease", (v[0] + ease - 56.0 - v[1]).round());
            put("skirt_length", (0.55 * v[8]).round());
            // 袖なしにしたとき、肩で衿ぐりと袖ぐりの見返しが重ならない幅
            put("facing_width", 30.0);
            // 共布ベルトの結んだ先は 30 cm（子ども服の腰ひもは端まで 36 cm 以下）
            put("sash_tail", 300.0);
            put("sleeve_length", (0.75 * v[4]).round());
            put("cuff_width", (0.36 * v[0]).round());
            // 衿を付けるときの大きさ（仮の決め B-45）: 子どものシャツ・ブラウスと同じ小さめの値。
            // 衿を選ぶ欄（シャツカラー・衿幅・高さ）は 0 のままなので、既定は衿なし
            put("stand_height", 25.0);
            put("shirt_collar_width", 35.0);
            put("point_length", 50.0);
            put("collar_rise", 10.0);
        }
        _ => {
            put("bust", v[0]);
            put("hip", v[2]);
            put("shoulder_width", v[3]);
            put("back_length", v[4]);
            put("neck", v[5]);
            if v.len() > 10 {
                put("sleeve_length", v[10]);
                put("below_waist", v[11]);
                put("cuff_width", v[12]);
                put("bust_ease", 80.0);
                put("neck_drop", 30.0);
            }
        }
    }
    json!({"name": name, "table": table, "label": label, "values": Value::Object(vals)})
}

/// 号数の表: アイテムごとに、号と、その号で決まる項目の値。`table` は w（婦人）・m（紳士）・k（子ども）。
fn size_rows(id: &str) -> Vec<Value> {
    // 帽子（仮の決め Z-12）: 婦人の号では頭まわりが変わらないので、号の表を使わず、頭まわりの表（h）と子どもの表だけ
    if id == "hat" {
        return hat_rows();
    }
    // かぼちゃパンツ（仮の決め BL-12）: ベビーの表（b）と子どもの表だけ（婦人・紳士の号の行はない）
    if id == "bloomers" {
        return bloomers_rows();
    }
    // スタイ（仮の決め ST-12）: ベビーの表（b）だけ（婦人・紳士・子どもの号の行はない）
    if id == "stai" {
        return stai_rows();
    }
    // チューリップハット（仮の決め TH-12）: バケットハットと同じ、頭まわりの表（h）と子どもの表だけ
    if id == "tulip" {
        return tulip_rows();
    }
    // ベビーベスト（仮の決め BV-12）: ベビーの表（b）と子どもの表だけ
    if id == "babyvest" {
        return babyvest_rows();
    }
    // ベビーの帽子（仮の決め BH-12）: ベビーの表（b）だけ（頭まわりの表・子ども・婦人・紳士の号の行はない）
    if id == "babyhat" {
        return babyhat_rows();
    }
    let mut rows: Vec<Value> = WEB_SIZES
        .iter()
        .map(|&(n, w, h, b, sw)| {
            let values = match id {
                "flare" | "gather" => json!({"waist": w}),
                // サロペットスカート（仮の決め R-05）: 胸当ての幅は胸囲から
                "salopette" => json!({
                    "waist": w,
                    "bib_width": pattern_core::salopette::bib_width_for(b),
                }),
                // レギンス（仮の決め Y-12）: 婦人の号は ウエスト・ヒップだけ（股上・股下・丈の欄は号で変えない）
                "tight" | "aline" | "pants" | "pleat" | "jogger" | "wrap" | "leggings" => {
                    json!({"waist": w, "hip": h})
                }
                // キャミソール（仮の決め U-07・U-12）: 胸ダーツの幅は号で変えない（グレーディングで 0 にした値が動かないように）
                "camisole" => json!({"bust": b, "hip": h}),
                // エプロン（仮の決め E-11）: 婦人の号は ウエスト・バストだけ（本体・胸当て・ひもの欄は号で変えない）
                "apron" => json!({"waist": w, "bust": b}),
                // スモック（仮の決め X-12）: 婦人の号は バスト・ヒップだけ（丈・袖・ポケットの欄は号で変えない）
                "smock" => json!({"bust": b, "hip": h}),
                // フレンチスリーブのトップス（仮の決め F-12）: 衿ぐり・袖の欄は号で変えない
                "french" => json!({"bust": b, "hip": h, "shoulder_width": sw}),
                "dress" => json!({"waist": w, "bust": b, "shoulder_width": sw}),
                "tee" | "hoodie" | "cardigan" | "sweat" => {
                    json!({"hip": h, "bust": b, "shoulder_width": sw})
                }
                _ if BODICE_ITEMS.contains(&id) || is_vest(id) => {
                    json!({"waist": w, "bust": b, "shoulder_width": sw, "hip": h})
                }
                _ => json!({"waist": w, "bust": b, "shoulder_width": sw}),
            };
            json!({"name": n, "table": "w", "label": format!("{n} 号"), "values": values})
        })
        .collect();
    if matches!(id, "tee" | "pants" | "bodice_sleeve_shirt") {
        for (n, v) in MEN_SIZES.iter() {
            rows.push(table_row(id, n, "m", format!("紳士 {n}"), v));
        }
        for (n, v) in KIDS_SIZES.iter() {
            rows.push(table_row(id, n, "k", format!("子ども {n}"), v));
        }
    }
    // 紳士のジャケット（仮の決め J-20）。ベスト（W-11）も婦人・紳士の表。子どもの表は S-17〜S-19。パーカーは H-14・H-15
    if jacket_like(id)
        || is_vest(id)
        || id == "hoodie"
        || id == "jogger"
        || id == "cardigan"
        || id == "sweat"
    {
        for (n, v) in MEN_SIZES.iter() {
            rows.push(table_row(id, n, "m", format!("紳士 {n}"), v));
        }
        for (n, v) in KIDS_SIZES.iter() {
            rows.push(table_row(id, n, "k", format!("子ども {n}"), v));
        }
    }
    // 子どものワンピースとスカート（紳士の表はなし）
    if matches!(
        id,
        "dress"
            | "gather"
            | "flare"
            | "pleat"
            | "aline"
            | "bodice"
            | "bodice_sleeve"
            | "bodice_sleeve_flat"
            | "bodice_sleeve_collar"
            | "salopette"
            | "wrap"
            | "camisole"
            | "french"
            | "apron"
            | "smock"
            | "leggings"
    ) {
        for (n, v) in KIDS_SIZES.iter() {
            rows.push(table_row(id, n, "k", format!("子ども {n}"), v));
        }
    }
    rows
}

/// 帽子の頭まわりの表（mm、仮の決め Z-12）: 52〜62 cm の 2 cm きざみ。既定は 56 cm。
const HAT_HEADS: [f64; 6] = [520.0, 540.0, 560.0, 580.0, 600.0, 620.0];
const HAT_DEFAULT_SIZE: &str = "56";

/// 帽子の号の行（仮の決め Z-12・Z-13）: 頭まわりの表（`table` は h。名前は頭まわりの cm）と、子ども 100〜150
/// （頭まわりは身長から = フレンチスリーブ F-12 と同じ式）。どの行も、サイドの高さとつばの幅は頭まわりから。
fn hat_rows() -> Vec<Value> {
    use pattern_core::hat;
    let row = |name: String, table: &str, label: String, head: f64| {
        json!({"name": name, "table": table, "label": label, "values": {
            "head": head,
            "hat_height": hat::height_for(head),
            "hat_brim": hat::brim_for(head),
        }})
    };
    let mut rows: Vec<Value> = HAT_HEADS
        .iter()
        .map(|&h| {
            let cm = format!("{}", h / 10.0);
            row(cm.clone(), "h", format!("頭まわり {cm} cm"), h)
        })
        .collect();
    for (n, _) in KIDS_SIZES.iter() {
        let height: f64 = n.parse().unwrap_or(100.0);
        rows.push(row(
            n.to_string(),
            "k",
            format!("子ども {n}"),
            pattern_core::french::kid_head(height),
        ));
    }
    rows
}

/// チューリップハットの号の行（仮の決め TH-12・TH-13）: バケットハットと同じ頭まわりの表（`table` は h）と、子ども 100〜150
/// （頭まわりは同じ式）。どの行も、クラウンの深さとつばの幅は頭まわりから。
fn tulip_rows() -> Vec<Value> {
    use pattern_core::tulip;
    let row = |name: String, table: &str, label: String, head: f64| {
        json!({"name": name, "table": table, "label": label, "values": {
            "head": head,
            "tulip_crown": tulip::crown_for(head),
            "tulip_brim": tulip::brim_for(head),
        }})
    };
    let mut rows: Vec<Value> = HAT_HEADS
        .iter()
        .map(|&h| {
            let cm = format!("{}", h / 10.0);
            row(cm.clone(), "h", format!("頭まわり {cm} cm"), h)
        })
        .collect();
    for (n, _) in KIDS_SIZES.iter() {
        let height: f64 = n.parse().unwrap_or(100.0);
        rows.push(row(
            n.to_string(),
            "k",
            format!("子ども {n}"),
            pattern_core::french::kid_head(height),
        ));
    }
    rows
}

/// ベビーの表（身長 cm の名前。胸囲, ウエスト, ヒップ, 背丈, 首回り, 頭まわり, 股上; mm）。独自の仮の値（仮の決め BL-12）。
/// おむつの分は入れない体の寸法（おむつの分は、アイテムの側でゆとりとして足す）。子どもの表（100〜）の手前につながる。
/// 今使っているのは ウエスト・ヒップ・股上（かぼちゃパンツ）、首回り（スタイ。仮の決め ST-12）、胸囲・背丈（ベビーベスト。仮の決め BV-12）、
/// 頭まわり（ベビーの帽子。仮の決め BH-12）。7 列とも、形にして使っている。
const BABY_SIZES: [(&str, [f64; 7]); 6] = [
    ("50", [340.0, 330.0, 340.0, 150.0, 220.0, 340.0, 115.0]),
    ("60", [420.0, 400.0, 410.0, 170.0, 230.0, 410.0, 130.0]),
    ("70", [450.0, 420.0, 440.0, 190.0, 240.0, 445.0, 140.0]),
    ("80", [480.0, 450.0, 470.0, 210.0, 250.0, 470.0, 155.0]),
    ("90", [500.0, 470.0, 510.0, 230.0, 260.0, 490.0, 170.0]),
    ("95", [510.0, 475.0, 535.0, 240.0, 265.0, 500.0, 175.0]),
];
/// かぼちゃパンツで最初に選ぶ行（仮の決め BL-12）。欄の既定はこの行の値。
const BLOOMERS_DEFAULT_SIZE: &str = "80";

/// かぼちゃパンツの号の行（仮の決め BL-12・BL-13）: ベビー 50〜95（`table` は b）と、子ども 100〜150。
/// どの行も、ヒップのゆとり・股上に足す量・股下を持つ（ベビーはおむつの分だけ大きい）。
fn bloomers_rows() -> Vec<Value> {
    use pattern_core::bloomers;
    let row = |name: &str, baby: bool, waist: f64, hip: f64, crotch: f64| {
        let height: f64 = name.parse().unwrap_or(80.0) * 10.0;
        json!({"name": name, "table": if baby { "b" } else { "k" },
            "label": format!("{} {name}", if baby { "ベビー" } else { "子ども" }), "values": {
            "waist": waist,
            "hip": hip,
            "crotch_depth": crotch,
            "bloomers_ease": bloomers::ease_for(hip, baby),
            "bloomers_rise": bloomers::rise_add_for(baby),
            "bloomers_inseam": bloomers::inseam_for(height),
        }})
    };
    let mut rows: Vec<Value> = BABY_SIZES
        .iter()
        .map(|(n, v)| row(n, true, v[1], v[2], v[6]))
        .collect();
    for (n, v) in KIDS_SIZES.iter() {
        rows.push(row(n, false, v[1], v[2], v[7]));
    }
    rows
}

/// スタイで最初に選ぶ行（仮の決め ST-12）。欄の既定はこの行の値。
const STAI_DEFAULT_SIZE: &str = "80";

/// スタイの号の行（仮の決め ST-12）: ベビー 50〜95（`table` は b）だけ。首回りはベビーの表の列、
/// 幅は首回りから、丈は身長から。
fn stai_rows() -> Vec<Value> {
    use pattern_core::stai;
    BABY_SIZES
        .iter()
        .map(|(n, v)| {
            let height: f64 = n.parse().unwrap_or(80.0) * 10.0;
            json!({"name": n, "table": "b", "label": format!("ベビー {n}"), "values": {
                "neck": v[4],
                "stai_length": stai::length_for(height),
                "stai_width": stai::width_for(v[4]),
            }})
        })
        .collect()
}

/// ベビーベストで最初に選ぶ行（仮の決め BV-12）。欄の既定はこの行の値。
const BABYVEST_DEFAULT_SIZE: &str = "80";

/// ベビーベストの号の行（仮の決め BV-12・BV-13）: ベビー 50〜95（`table` は b）と、子ども 100〜150。
/// 胸囲・背丈は表の列、ゆとり・肩幅・袖ぐりの深さは胸囲から、ウエストから裾までは背丈から。
fn babyvest_rows() -> Vec<Value> {
    use pattern_core::babyvest;
    let row = |name: &str, baby: bool, bust: f64, back_length: f64| {
        json!({"name": name, "table": if baby { "b" } else { "k" },
            "label": format!("{} {name}", if baby { "ベビー" } else { "子ども" }), "values": {
            "bust": bust,
            "back_length": back_length,
            "bvest_ease": babyvest::ease_for(bust),
            "bvest_below": babyvest::below_for(back_length),
            "bvest_shoulder": babyvest::shoulder_for(bust),
            "bvest_armhole": babyvest::armhole_for(bust),
        }})
    };
    let mut rows: Vec<Value> = BABY_SIZES
        .iter()
        .map(|(n, v)| row(n, true, v[0], v[3]))
        .collect();
    for (n, v) in KIDS_SIZES.iter() {
        rows.push(row(n, false, v[0], v[4]));
    }
    rows
}

/// ベビーの帽子で最初に選ぶ行（仮の決め BH-12）。欄の既定はこの行の値。
const BABYHAT_DEFAULT_SIZE: &str = "80";

/// ベビーの帽子の号の行（仮の決め BH-12）: ベビー 50〜95（`table` は b）だけ。頭まわりはベビーの表の列、
/// クラウンの深さとつばの幅は頭まわりから。
fn babyhat_rows() -> Vec<Value> {
    use pattern_core::babyhat;
    BABY_SIZES
        .iter()
        .map(|(n, v)| {
            json!({"name": n, "table": "b", "label": format!("ベビー {n}"), "values": {
                "head": v[5],
                "bhat_crown": babyhat::crown_for(v[5]),
                "bhat_brim": babyhat::brim_for(v[5]),
            }})
        })
        .collect()
}

/// 最初に選ぶ行の名前（号の表に「9」のないアイテムだけ。仮の決め Z-12・BL-12・ST-12・TH-12・BV-12・BH-12）。
fn default_size(id: &str) -> Option<&'static str> {
    match id {
        "hat" => Some(HAT_DEFAULT_SIZE),
        "bloomers" => Some(BLOOMERS_DEFAULT_SIZE),
        "stai" => Some(STAI_DEFAULT_SIZE),
        "tulip" => Some(HAT_DEFAULT_SIZE),
        "babyvest" => Some(BABYVEST_DEFAULT_SIZE),
        "babyhat" => Some(BABYHAT_DEFAULT_SIZE),
        _ => None,
    }
}

fn meta() -> Value {
    let garments: Vec<Value> = GARMENTS
        .iter()
        .map(|(id, ja)| {
            let mut g =
                json!({"id": id, "ja": ja, "fields": garment_fields(id), "sizes": size_rows(id)});
            // 号の表に「9」のないアイテム（帽子 Z-12・かぼちゃパンツ BL-12・スタイ ST-12）だけ、最初に選ぶ行の名前を付ける
            if let Some(name) = default_size(id) {
                g["default_size"] = json!(name);
            }
            g
        })
        .collect();
    json!({"garments": garments})
}

fn read_into<'a>(values: &Value, slots: impl IntoIterator<Item = (&'static str, &'a mut f64)>) {
    for (name, slot) in slots {
        if let Some(v) = values.get(name).and_then(Value::as_f64) {
            *slot = v;
        } else if values.get(name).is_some() {
            *slot = f64::NAN;
        }
    }
}

fn warn_json(w: Vec<(String, String)>) -> Value {
    json!(
        w.into_iter()
            .map(|(f, r)| json!({"field": f, "reason": r}))
            .collect::<Vec<_>>()
    )
}

/// 補正の値 k を、残差 `residual(k)` が 0 になるよう合わせる（step の後に割線法、残差 ≤ 0.1 mm まで最大 8 回）。
fn fit(
    residual: &dyn Fn(f64) -> Result<f64, (String, String)>,
    step: fn(f64, f64) -> f64,
    secant: fn(f64, f64, f64, f64) -> f64,
) -> Result<(f64, f64), (String, String)> {
    let (mut k0, mut r0) = (0.0, residual(0.0)?);
    if r0.abs() <= 0.1 {
        return Ok((k0, r0));
    }
    let mut k1 = step(k0, r0);
    let mut r1 = residual(k1)?;
    for _ in 0..8 {
        if r1.abs() <= 0.1 {
            break;
        }
        let k2 = secant(k0, r0, k1, r1);
        (k0, r0) = (k1, r1);
        k1 = k2;
        r1 = residual(k1)?;
    }
    Ok((k1, r1))
}

fn spline_len(p: &Piece, n: usize) -> Result<f64, (String, String)> {
    let v = geom::stitch_spline_lengths(p, n);
    if v.len() != 1 {
        return Err(fail(
            "",
            format!("{}: 通過点 {n} 個の曲線が {} 本あります", p.name, v.len()),
        ));
    }
    Ok(v[0])
}

/// 身頃の袖ぐりの長さ。輪郭の名前で引き（衿ぐりの点の数に左右されない）、輪郭の形が違うパーツでは
/// これまでどおり通過点 4 個の曲線を探す。
fn armhole_len(p: &Piece) -> Result<f64, (String, String)> {
    match outline::armhole_length(p) {
        Some(l) => Ok(l),
        None => spline_len(p, 4),
    }
}

fn draft(v: &Value) -> Res {
    let id = v["garment"].as_str().unwrap_or("");
    let jv;
    let values = if jacket_like(id) {
        jv = with_jacket_defaults(id, &v["values"]);
        &jv
    } else if is_vest(id) {
        jv = with_vest_defaults(&v["values"]);
        &jv
    } else {
        &v["values"]
    };
    let mut fitv = json!({});
    let (pieces, warns) = match id {
        "tight" | "aline" => {
            let mut m = SkirtMeasurements::default();
            read_into(values, m.fields_mut());
            let mut ps = if id == "tight" {
                tight_skirt(&m)?
            } else {
                let mut o = ALineOptions::default();
                read_into(values, [("flare", &mut o.flare)]);
                validate_a_line(&m, &o)?;
                a_line_skirt(&m, &o)?
            };
            let mut depth = 0.0;
            read_into(values, [("yoke_depth", &mut depth)]);
            // ヨークの前の脇の線の長さ（裏地の脇ポケットの合印を表地に合わせるため）
            let side0 = [side_len(&ps[0]), side_len(&ps[1])];
            if depth != 0.0 {
                let max = m.hip_depth - 30.0;
                if !depth.is_finite() || depth < YOKE_MIN || depth > max {
                    return Err(fail(
                        "yoke_depth",
                        format!(
                            "ヨークの深さは 0（なし）か {:.0}〜{:.1} cm（腰丈 − 3 cm）にしてください",
                            YOKE_MIN / 10.0,
                            max / 10.0
                        ),
                    ));
                }
                let lift = 2.0 * m.seam_allowance + 50.0;
                let (f, fy) =
                    split_yoke(&ps[0], depth, lift, ("FrontYoke", "FRONT YOKE", "前ヨーク"))?;
                let (b, by) =
                    split_yoke(&ps[1], depth, lift, ("BackYoke", "BACK YOKE", "後ろヨーク"))?;
                ps[0] = f;
                ps[1] = b;
                ps.extend([fy, by]);
            }
            // ウエストベルトを前・後ろの縫い目に合わせる（左端が後ろ中心、右端に持ち出し 30 mm）。
            // ヨークありはヨークの上の辺（ダーツは閉じてある）、なしはウエスト − ダーツ 2 本の口。スリットの前に測る
            let seam = |name: &str, yoke: bool| -> Option<f64> {
                let p = ps.iter().find(|p| p.name == name)?;
                let n = p.paths.iter().filter(|q| q.role == Role::Stitch).count();
                if yoke {
                    waist_seam_at(p, 2)
                } else {
                    waist_seam_at(p, n.checked_sub(2)?)
                }
            };
            let yk = depth != 0.0;
            let (f, b) = if yk {
                (seam("FrontYoke", true), seam("BackYoke", true))
            } else {
                (seam("FrontSkirt", false), seam("BackSkirt", false))
            };
            let (f, b) = (
                f.ok_or_else(|| fail("", "前スカートのウエストがありません"))?,
                b.ok_or_else(|| fail("", "後ろスカートのウエストがありません"))?,
            );
            fitv["waist_seam_front"] = json!(f);
            fitv["waist_seam_back"] = json!(b);
            if let Some(i) = ps.iter().position(|p| p.name == "Waistband") {
                ps[i] = rebuild_waistband(&ps[i], b, f, 30.0, 2.0 * m.belt_width, false);
            }
            // 巻きスカート（A ラインだけ）
            let mut ov = 0.0;
            if id == "aline" {
                read_into(values, [("wrap_overlap", &mut ov)]);
            }
            let hip_y = m.length - m.hip_depth;
            if ov != 0.0 {
                wrap_skirt(&mut ps, ov, f, b, 2.0 * m.belt_width)?;
            } else {
                // ファスナーのあき止まり: 後ろ中心で腰の線から 20 mm 上
                zip_stop(&mut ps[1], hip_y + 20.0);
            }
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            let seam_pocket = sp >= 0.5;
            // ヨーク付きは下のスカートの脇の上端（ヨークの縫い目）から測る。d はヨークの脇の深さ
            let yoke_off = [side0[0] - side_len(&ps[0]), side0[1] - side_len(&ps[1])];
            if seam_pocket {
                for p in ps.iter_mut().take(2) {
                    if !seam_pocket_marks(p, 0.0) {
                        return Err(fail(
                            "seam_pocket",
                            "脇の縫い目が短いので脇ポケットを付けられません",
                        ));
                    }
                }
            }
            let mut slit = 0.0;
            if id == "tight" || id == "aline" {
                read_into(values, [("slit_length", &mut slit)]);
            }
            if slit != 0.0 {
                let max = hip_y - 100.0;
                if max < SLIT_MIN {
                    return Err(fail(
                        "slit_length",
                        "スカート丈が短いのでスリットを作れません（0 にしてください）",
                    ));
                }
                if !slit.is_finite() || !(SLIT_MIN..=max).contains(&slit) {
                    return Err(fail(
                        "slit_length",
                        format!(
                            "後ろスリットの長さは 0（なし）か {:.0}〜{:.1} cm（腰の線から 10 cm 下まで）にしてください",
                            SLIT_MIN / 10.0,
                            max / 10.0
                        ),
                    ));
                }
                back_slit(&mut ps[1], slit)?;
                shift_x(&mut ps[1], SLIT_EXT);
            }
            // ベルト通し: ベルトに付け位置の印（後ろ中心のあきを除く 5 本）と、全パーツの右に布（裏地はこの右に並ぶ）
            let mut loops = 0.0;
            read_into(values, [("belt_loops", &mut loops)]);
            if loops >= 0.5 {
                if ov != 0.0 {
                    return Err(fail(
                        "belt_loops",
                        "ベルト通しと巻きスカートは同時に使えません",
                    ));
                }
                if let Some(i) = ps.iter().position(|p| p.name == "Waistband") {
                    ps[i] = rebuild_waistband(&ps[i], b, f, 30.0, 2.0 * m.belt_width, true);
                    let yb = geom::contour(&ps[i], Role::AllowanceBase, geom::PER)
                        .iter()
                        .map(|q| q.1)
                        .fold(f64::MAX, f64::min);
                    let xr = ps
                        .iter()
                        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                        .map(|q| q.0)
                        .fold(f64::MIN, f64::max);
                    ps.push(belt_loop_strip(
                        m.belt_width,
                        m.seam_allowance,
                        xr + 100.0,
                        yb,
                    ));
                }
            }
            let mut lining = 0.0;
            read_into(values, [("lining", &mut lining)]);
            if lining >= 0.5 {
                let flare = (id == "aline").then(|| {
                    let mut o = ALineOptions::default();
                    read_into(values, [("flare", &mut o.flare)]);
                    o.flare
                });
                let mut ls = skirt_linings(&m, flare);
                if ov != 0.0 {
                    // 巻きスカート: 前の裏地も同じだけ前中心を伸ばす（前端は表と中表に縫って返す）。後ろはあきなし
                    wrap_front(&mut ls[0], ov);
                    for (l, ja) in ls.iter_mut().zip([
                        format!(
                            "前スカート裏地（左右 2 枚、前中心から {:.0} cm 重ねる）",
                            ov / 10.0
                        ),
                        if slit != 0.0 {
                            "後ろスカート裏地（後ろ中心はスリットの上 1 cm から上を縫う）"
                                .to_string()
                        } else {
                            "後ろスカート裏地（後ろ中心は上まで縫う）".to_string()
                        },
                    ]) {
                        for lb in &mut l.labels {
                            lb.text_ja = ja.clone();
                        }
                    }
                } else {
                    zip_stop(&mut ls[1], hip_y + 20.0);
                }
                if seam_pocket {
                    for (l, off) in ls.iter_mut().zip(yoke_off) {
                        if !seam_pocket_marks(l, off) {
                            return Err(fail(
                                "seam_pocket",
                                "裏地の脇が短いので、脇ポケットの合印を付けられません",
                            ));
                        }
                    }
                }
                if slit != 0.0 {
                    // 裏地は後ろ中心を裾からスリットの上端 + 10 mm まで縫わずに開けておく（あき止まりの合印）
                    zip_stop(&mut ls[1], slit + 10.0);
                }
                // 裏地はすべてのパーツの右に並べる（ポケットはこの後で一番下に置かれる）
                let right = |ps: &[Piece]| {
                    ps.iter()
                        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                        .map(|q| q.0)
                        .fold(f64::MIN, f64::max)
                };
                let left = ls
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MAX, f64::min);
                let dx = right(&ps) + 2.0 * m.seam_allowance + 150.0 - left;
                for l in &mut ls {
                    shift_x(l, dx);
                }
                ps.extend(ls);
            }
            // 脇スリット: 前・後ろスカート（ヨークがあれば下のスカート）の脇に裾から長さの所で合印、裏地は 2.5 cm 短いので L − 15
            let mut ss = 0.0;
            read_into(values, [("side_slit", &mut ss)]);
            if ss != 0.0 {
                let min = 50.0f64.max(m.hem_allowance + 20.0);
                let max = hip_y - 100.0;
                if max < min {
                    return Err(fail(
                        "side_slit",
                        "スカート丈が短いので脇スリットを作れません（0 にしてください）",
                    ));
                }
                if !ss.is_finite() || !(min..=max).contains(&ss) {
                    return Err(fail(
                        "side_slit",
                        format!(
                            "脇スリットの長さは 0（なし）か {:.1}〜{:.1} cm（裾の折り代 + 2 cm 以上、腰の線の 10 cm 下まで）にしてください",
                            min / 10.0,
                            max / 10.0
                        ),
                    ));
                }
                for (name, l) in [
                    ("FrontSkirt", ss),
                    ("BackSkirt", ss),
                    ("FrontLining", ss - LINING_RAISE + 10.0),
                    ("BackLining", ss - LINING_RAISE + 10.0),
                ] {
                    let Some(p) = ps.iter_mut().find(|p| p.name == name) else {
                        continue;
                    };
                    let line =
                        side_line(p).ok_or_else(|| fail("side_slit", "脇の線が見つかりません"))?;
                    let total = *cum_len(&line).last().unwrap_or(&0.0);
                    // 脇ポケットの口（上から 180 mm まで）と 3 cm 以上離す
                    // （表で確かめれば、裏地は口が同じ高さでスリット止まりが 1 cm 上なので 2 cm 以上離れる）
                    if seam_pocket && !name.ends_with("Lining") && total - l < SEAM_POCKET.1 + 30.0
                    {
                        return Err(fail(
                            "side_slit",
                            "脇スリットが脇ポケットの口に近すぎます。スリットを短くしてください",
                        ));
                    }
                    if !marks_at(p, &line, &[total - l]) {
                        return Err(fail("side_slit", "脇が短いので脇スリットを付けられません"));
                    }
                }
            }
            (ps, warnings(&m))
        }
        "flare" => {
            let mut m = FlareMeasurements::default();
            read_into(values, m.fields_mut());
            read_into(values, [("bias_drop", &mut m.bias_drop)]);
            let mut ps = flare_skirt(&m)?;
            let mut lining = 0.0;
            read_into(values, [("lining", &mut lining)]);
            if lining >= 0.5 {
                // 裏地は同じ扇で丈を 25 mm 短く（裾の折り代は表と同じ。曲がった裾は深く折れないため）
                if m.length - LINING_RAISE < 200.0 {
                    return Err(fail(
                        "lining",
                        "スカート丈が短いので裏地を付けられません（22.5 cm 以上にしてください）",
                    ));
                }
                let mut lm = m.clone();
                lm.length -= LINING_RAISE;
                // 裾の下がりは表と同じ（丈の 1/10 の確かめは表で済んでいる）
                lm.bias_drop = lm.bias_drop.min(lm.length / 10.0);
                let mut ls: Vec<Piece> = flare_skirt(&lm)?.into_iter().take(2).collect();
                for (l, (name, ja)) in ls.iter_mut().zip([
                    ("FrontFlareLining", "前裏地"),
                    ("BackFlareLining", "後ろ裏地"),
                ]) {
                    l.name = name.into();
                    for lb in &mut l.labels {
                        lb.text_en = if name.starts_with("Front") {
                            "FRONT LINING"
                        } else {
                            "BACK LINING"
                        }
                        .into();
                        lb.text_ja = ja.into();
                    }
                }
                let right = ps
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let left = ls
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MAX, f64::min);
                let dx = right + 2.0 * m.seam_allowance + 150.0 - left;
                for l in &mut ls {
                    shift_x(l, dx);
                }
                ps.extend(ls);
            }
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                // 左脇があきなので右脇だけ。表から見た図で、前は左の辺（輪郭の 4 本目、ウエスト → 裾）、
                // 後ろは右の辺（輪郭の 2 本目、裾 → ウエスト）
                if m.length < 280.0 {
                    return Err(fail(
                        "seam_pocket",
                        "スカート丈が短いので脇ポケットを付けられません（28 cm 以上にしてください）",
                    ));
                }
                for (name, idx, rev) in [
                    ("FrontFlare", 3, false),
                    ("BackFlare", 1, true),
                    ("FrontFlareLining", 3, false),
                    ("BackFlareLining", 1, true),
                ] {
                    let Some(p) = ps.iter_mut().find(|p| p.name == name) else {
                        continue;
                    };
                    let st: Vec<Vec<P>> = p
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Stitch)
                        .map(geom::control_points)
                        .collect();
                    if st.len() < 4 {
                        return Err(fail(
                            "seam_pocket",
                            "フレアスカートの脇の線が見つかりません",
                        ));
                    }
                    let mut edge = st[idx].clone();
                    if rev {
                        edge.reverse();
                    }
                    let other = &st[4 - idx];
                    let toward = (
                        (other[0].0 + other[1].0) / 2.0,
                        (other[0].1 + other[1].1) / 2.0,
                    );
                    if !radial_marks(p, edge[0], edge[edge.len() - 1], toward) {
                        return Err(fail("seam_pocket", "フレアスカートの脇の線が短すぎます"));
                    }
                }
            }
            (ps, warnings_flare(&m))
        }
        "pleat" => {
            let mut m = PleatMeasurements::default();
            read_into(values, m.fields_mut());
            let mut ps = pleat_skirt(&m)?;
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                // 左脇があきなので右脇だけ（表から見た図で、前は左の端、後ろは右の端）。縫い目はひだの奥
                for (name, left, right) in [("FrontPleat", true, false), ("BackPleat", false, true)]
                {
                    if let Some(p) = ps.iter_mut().find(|p| p.name == name) {
                        rect_pocket_marks(p, left, right);
                    }
                }
            }
            let mut lining = 0.0;
            read_into(values, [("lining", &mut lining)]);
            if lining >= 0.5 {
                // 裏地はひだを取らない A ライン（ダーツはタックにしてもよい）。丈は Body.lining が 25 mm 短くする
                let sm = SkirtMeasurements {
                    waist: m.waist,
                    hip: m.hip,
                    hip_depth: m.hip_depth,
                    length: m.length,
                    hip_ease: m.hip_ease,
                    waist_ease: m.waist_ease,
                    seam_allowance: m.seam_allowance,
                    hem_allowance: m.hem_allowance,
                    belt_width: m.belt_width,
                    ..SkirtMeasurements::default()
                };
                if let Err((_, why)) = pattern_core::skirt::validate(&sm) {
                    return Err(fail("lining", format!("裏地を作れません（{why}）")));
                }
                let mut ls = skirt_linings(&sm, Some(ALineOptions::default().flare));
                let zl = zip_length(&m) + 10.0;
                for l in &mut ls {
                    // 半身の型紙なので、1 本の脇の線が左右の両方を表す。あき止まりは左脇だけ、ポケット口は右脇だけ
                    let Some(line) = side_line(l) else {
                        return Err(fail("lining", "裏地の脇の線が見つかりません"));
                    };
                    if !marks_at(l, &line, &[zl]) || (sp >= 0.5 && !seam_pocket_marks(l, 0.0)) {
                        return Err(fail("lining", "裏地の脇が短いので、合印を付けられません"));
                    }
                    let back = l.name.starts_with("Back");
                    for lb in &mut l.labels {
                        let mut t = format!(
                            "{}裏地（左脇のあき止まり {:.1} cm",
                            if back {
                                "後ろスカート"
                            } else {
                                "前スカート"
                            },
                            zl / 10.0
                        );
                        if sp >= 0.5 {
                            t.push_str("、右脇のポケット口 3〜18 cm");
                        }
                        if back {
                            t.push_str("、後ろ中心は上まで縫う");
                        }
                        t.push('）');
                        lb.text_ja = t;
                    }
                }
                let right = ps
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let left = ls
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MAX, f64::min);
                let dx = right + 2.0 * m.seam_allowance + 150.0 - left;
                for l in &mut ls {
                    shift_x(l, dx);
                }
                ps.extend(ls);
            }
            (ps, warnings_pleat(&m))
        }
        "gather" => {
            let mut m = GatherMeasurements::default();
            read_into(values, m.fields_mut());
            let mut ps = gather_skirt(&m)?;
            let mut w = warnings_gather(&m);
            if elastic_on(values) {
                // ゴム通し: ベルトの長さ = 1 段目の上辺の合計（ギャザーはゴムで寄せる）
                let top = 2.0 * m.tier_width(0);
                let belt_h = 2.0 * m.belt_width;
                let y0 = -(belt_h + (m.hem_allowance - m.seam_allowance) + 100.0);
                if let Some(b) = ps.iter_mut().find(|p| p.name == "Waistband") {
                    *b = waistband_piece(Expr::mm(top), Expr::mm(belt_h), Expr::mm(y0));
                    elastic_belt(b, m.waist);
                }
                if top < 1.45 * m.waist + 20.0 {
                    w.push(fail(
                        "gather",
                        format!(
                            "ゴム入りウエストの上辺の合計（{:.1} cm）が腰まわりの目安より短く、はきにくいかもしれません。ギャザー分量を大きくしてください",
                            top / 10.0
                        ),
                    ));
                }
                if top > 1080.0 {
                    w.push(fail(
                        "gather",
                        "ゴム通しのベルトが 108 cm（110 cm 幅の布の使える幅）より長くなります。ベルトを 2 枚に分けて裁ってください",
                    ));
                }
            }
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                if m.tier_height() < SEAM_POCKET.1 + 40.0 {
                    return Err(fail(
                        "seam_pocket",
                        "1 段目が短いので脇ポケットを付けられません（22 cm 以上必要です。段を減らすか丈を長くしてください）",
                    ));
                }
                // ゴム入りは両脇。ゴムなしは左脇があきなので右脇だけ（表から見た図で、前は左の端、後ろは右の端）
                let both = elastic_on(values);
                for (name, left, right) in [("FrontTier1", true, both), ("BackTier1", both, true)] {
                    if let Some(p) = ps.iter_mut().find(|p| p.name == name) {
                        rect_pocket_marks(p, left, right);
                    }
                }
            }
            let mut lining = 0.0;
            read_into(values, [("lining", &mut lining)]);
            if lining >= 0.5 {
                // 裏地は段なしの 1 枚のギャザー。ゴム入りはベルト（ゴム通し）と同じ長さが要るので表と同じ倍率、
                // ゴムなしは 1.5 倍までにしてもたつかないようにする
                let el = elastic_on(values);
                let mut lm = m.clone();
                lm.tiers = 1.0;
                if !el {
                    lm.gather = m.gather.min(1.5);
                }
                lm.length = m.length - LINING_RAISE;
                lm.hem_allowance = 30.0f64.max(m.seam_allowance);
                if lm.length < 200.0 {
                    return Err(fail(
                        "lining",
                        "スカート丈が短いので裏地を付けられません（22.5 cm 以上にしてください）",
                    ));
                }
                let mut ls: Vec<Piece> = gather_skirt(&lm)
                    .map_err(|e| fail("lining", format!("裏地を作れません（{}）", e.1)))?
                    .into_iter()
                    .take(2)
                    .collect();
                for l in &mut ls {
                    let back = l.name.starts_with("Back");
                    l.name = if back {
                        "BackGatherLining"
                    } else {
                        "FrontGatherLining"
                    }
                    .into();
                    for lb in &mut l.labels {
                        lb.text_en = if back { "BACK LINING" } else { "FRONT LINING" }.into();
                        lb.text_ja = format!(
                            "{}裏地（ギャザー {:.1} 倍{}）",
                            if back { "後ろ" } else { "前" },
                            lm.gather,
                            if el {
                                ""
                            } else {
                                "、左脇は表のあきに合わせて縫い残す"
                            }
                        );
                    }
                    if sp >= 0.5 {
                        rect_pocket_marks(l, !back || el, back || el);
                    }
                }
                let right = ps
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let left = ls
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MAX, f64::min);
                let dx = right + 2.0 * m.seam_allowance + 150.0 - left;
                for l in &mut ls {
                    shift_x(l, dx);
                }
                ps.extend(ls);
            }
            (ps, w)
        }
        "pants" => {
            let mut m = PantsMeasurements::default();
            read_into(values, m.fields_mut());
            let (mut ps, mut w) = if elastic_on(values) {
                let mut ps = pants_elastic(&m)?;
                if let Some(b) = ps.iter_mut().find(|p| p.name == "Waistband") {
                    elastic_belt(b, m.waist);
                }
                (ps, warnings_pants_e(&m, true))
            } else {
                validate_pants(&m)?;
                (pants(&m)?, warnings_pants(&m))
            };
            // 裾ゴム: 型紙の形は同じ（裾の折り代をゴム通しにする）。同時に使えない欄 → 折り代 → 裾幅の順に確かめる
            let (mut he, mut tu0, mut hs0) = (0.0, 0.0, 0.0);
            read_into(
                values,
                [
                    ("hem_elastic", &mut he),
                    ("turn_up", &mut tu0),
                    ("hem_slit", &mut hs0),
                ],
            );
            if he >= 0.5 {
                if tu0 != 0.0 || hs0 != 0.0 {
                    return Err(fail(
                        "hem_elastic",
                        "裾ゴムはダブル裾・裾スリットと同時に使えません",
                    ));
                }
                if m.hem_allowance < SLEEVE_ELASTIC_HEM {
                    return Err(fail(
                        "hem_allowance",
                        "裾にゴムを入れるときの裾の折り代は 2.5 cm 以上にしてください（三つ折りのゴム通し）",
                    ));
                }
                if m.hem_width < 320.0 {
                    w.push(fail(
                        "hem_width",
                        "裾幅が 32 cm より狭いと、かかとが通りにくくなります",
                    ));
                }
            }
            // ダブル裾: 裾の折り代を 2T + 30 mm に伸ばし、下に置いたベルトを同じだけ下げる（折り線は最後に足す）
            let mut tu = 0.0;
            read_into(values, [("turn_up", &mut tu)]);
            if tu != 0.0 {
                if !tu.is_finite() || !(TURN_UP_RANGE.0..=TURN_UP_RANGE.1).contains(&tu) {
                    return Err(fail(
                        "turn_up",
                        format!(
                            "ダブル裾の幅は 0（なし）か {:.0}〜{:.0} cm にしてください",
                            TURN_UP_RANGE.0 / 10.0,
                            TURN_UP_RANGE.1 / 10.0
                        ),
                    ));
                }
                let inseam = m.length - m.crotch_depth - m.crotch_ease;
                if inseam < 2.0 * tu + 50.0 {
                    return Err(fail(
                        "turn_up",
                        format!(
                            "股下が短いのでダブル裾を折れません（ダブル裾の幅は {:.1} cm 以下に）",
                            ((inseam - 50.0) / 2.0).max(0.0) / 10.0
                        ),
                    ));
                }
                let extra = lengthen_hem(&mut ps[..2], 2.0 * tu + TURN_IN - m.hem_allowance);
                for p in ps.iter_mut().skip(2) {
                    shift_y(p, -extra);
                }
            }
            // 後ろヨーク（ジーンズのような切り替え）
            let mut yk = 0.0;
            read_into(values, [("back_yoke", &mut yk)]);
            if yk != 0.0 {
                if !yk.is_finite() || !(BACK_YOKE_RANGE.0..=BACK_YOKE_RANGE.1).contains(&yk) {
                    return Err(fail(
                        "back_yoke",
                        format!(
                            "後ろヨークの深さは 0（なし）か {:.0}〜{:.0} cm にしてください",
                            BACK_YOKE_RANGE.0 / 10.0,
                            BACK_YOKE_RANGE.1 / 10.0
                        ),
                    ));
                }
                if elastic_on(values) {
                    return Err(fail(
                        "back_yoke",
                        "後ろヨークとゴム入りウエストは同時に使えません",
                    ));
                }
                let (lower, yoke) = back_yoke(&ps[1], yk, 2.0 * m.seam_allowance + 50.0)?;
                ps[1] = lower;
                ps.push(yoke);
            }
            let mut sp = 0.0;
            read_into(values, [("side_pocket", &mut sp)]);
            let mut tuck = 0.0;
            read_into(values, [("front_tuck", &mut tuck)]);
            if tuck != 0.0 {
                if !tuck.is_finite() || !(TUCK_RANGE.0..=TUCK_RANGE.1).contains(&tuck) {
                    return Err(fail(
                        "front_tuck",
                        format!(
                            "前タックの開きは 0（なし）か {:.1}〜{:.0} cm にしてください",
                            TUCK_RANGE.0 / 10.0,
                            TUCK_RANGE.1 / 10.0
                        ),
                    ));
                }
                if elastic_on(values) {
                    return Err(fail(
                        "front_tuck",
                        "前タックとゴム入りウエストは同時に使えません",
                    ));
                }
                let mut pw = 0.0;
                read_into(values, [("pocket_width", &mut pw)]);
                if pw != 0.0 {
                    return Err(fail(
                        "front_tuck",
                        "前タックとパッチポケットは、今は同時に使えません（ポケット幅を 0 に）",
                    ));
                }
                front_tuck(&mut ps[0], tuck)?;
            }
            let mut spk = 0.0;
            read_into(values, [("seam_pocket", &mut spk)]);
            if spk >= 0.5 {
                if sp >= 0.5 {
                    return Err(fail(
                        "seam_pocket",
                        "脇ポケット（縫い目）と脇ポケット（斜めの口）は同時に使えません",
                    ));
                }
                // 脇の出来上がり線は Stitch の 2 本目（裾 → ウエストの脇）。上から測るので逆向きにする
                let side_top = |p: &Piece| -> Option<Vec<P>> {
                    p.paths
                        .iter()
                        .filter(|q| q.role == Role::Stitch)
                        .nth(1)
                        .map(|q| {
                            let mut v = geom::sample(q, geom::PER);
                            v.reverse();
                            v
                        })
                };
                let bad = || fail("seam_pocket", "パンツの脇の線が見つかりません");
                let s = [SEAM_POCKET.0, SEAM_POCKET.1];
                let front = side_top(&ps[0]).ok_or_else(bad)?;
                if !marks_at(&mut ps[0], &front, &s) {
                    return Err(bad());
                }
                let back = side_top(&ps[1]).ok_or_else(bad)?;
                // 後ろヨーク付き: ヨークの脇の長さ d より上の合印はヨークに、下は下の後ろパンツに（上端から s − d）
                let yi = ps.iter().position(|p| p.name == "BackYoke");
                let on_back: Vec<f64> = match yi {
                    Some(i) => {
                        let ys = side_top(&ps[i]).ok_or_else(bad)?;
                        let d = *cum_len(&ys).last().unwrap_or(&0.0);
                        let (a, b): (Vec<f64>, Vec<f64>) = s.iter().partition(|&&v| v < d);
                        if !a.is_empty() && !marks_at(&mut ps[i], &ys, &a) {
                            return Err(bad());
                        }
                        b.iter().map(|v| v - d).collect()
                    }
                    None => s.to_vec(),
                };
                if !marks_at(&mut ps[1], &back, &on_back) {
                    return Err(bad());
                }
            }
            // ウエストベルトの合印とベルト通し（ゴム入りでないとき）。脇ポケットで切る前に縫い目を測る
            let (mut fly, mut loops) = (0.0, 0.0);
            read_into(
                values,
                [("front_fly", &mut fly), ("belt_loops", &mut loops)],
            );
            if loops >= 0.5 && elastic_on(values) {
                return Err(fail(
                    "belt_loops",
                    "ベルト通しとゴム入りウエストは同時に使えません",
                ));
            }
            if !elastic_on(values) {
                let (f, b) = (
                    waist_seam(&ps[0]).ok_or_else(|| fail("", "前パンツのウエストがありません"))?,
                    match ps.iter().find(|p| p.name == "BackYoke") {
                        Some(y) => waist_seam_at(y, 2),
                        None => waist_seam(&ps[1]),
                    }
                    .ok_or_else(|| fail("", "後ろパンツのウエストがありません"))?,
                );
                fitv["waist_seam_front"] = json!(f);
                fitv["waist_seam_back"] = json!(b);
                let ov = if fly >= 0.5 { 40.0 } else { 30.0 };
                if let Some(i) = ps.iter().position(|p| p.name == "Waistband") {
                    ps[i] = rebuild_waistband(&ps[i], f, b, ov, 2.0 * m.belt_width, loops >= 0.5);
                    if loops >= 0.5 {
                        let c = geom::contour(&ps[i], Role::AllowanceBase, geom::PER);
                        let xr = c.iter().map(|q| q.0).fold(f64::MIN, f64::max);
                        let yb = c.iter().map(|q| q.1).fold(f64::MAX, f64::min);
                        let strip = belt_loop_strip(m.belt_width, m.seam_allowance, xr + 100.0, yb);
                        ps.push(strip);
                    }
                }
            }
            if sp >= 0.5 {
                // 子どもの小さい号では口と袋布をヒップに合わせて縮める（B-32）
                let (bag, facing) =
                    side_pocket(&mut ps[0], (m.hip / 840.0).min(1.0), m.hip_depth - 10.0)?;
                place_side_pocket(&mut ps, bag, facing);
            }
            // 裾スリット: 前・後ろの脇（Stitch の 2 本目、裾 → ウエスト）に裾から長さの所でスリット止まりの合印
            let mut hs = 0.0;
            read_into(values, [("hem_slit", &mut hs)]);
            if hs != 0.0 {
                let mut tu2 = 0.0;
                read_into(values, [("turn_up", &mut tu2)]);
                if tu2 != 0.0 {
                    return Err(fail("hem_slit", "裾スリットとダブル裾は同時に使えません"));
                }
                let max = ((m.length - m.crotch_depth) / 3.0).min(150.0);
                let min = 50.0f64.max(m.hem_allowance + 20.0);
                if max < min {
                    return Err(fail(
                        "hem_slit",
                        "股下が短いので裾スリットは作れません（股下 15 cm くらいから）",
                    ));
                }
                if !hs.is_finite() || hs < min || hs > max {
                    return Err(fail(
                        "hem_slit",
                        format!(
                            "裾スリットの長さは 0（なし）か {:.1}〜{:.1} cm にしてください（裾の折り代 + 2 cm 以上、股下の 1/3 まで）",
                            min / 10.0,
                            max / 10.0
                        ),
                    ));
                }
                for p in ps.iter_mut().take(2) {
                    let line = p
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Stitch)
                        .nth(1)
                        .map(|q| geom::sample(q, geom::PER))
                        .ok_or_else(|| fail("hem_slit", "パンツの脇の線が見つかりません"))?;
                    if !marks_at(p, &line, &[hs]) {
                        return Err(fail(
                            "hem_slit",
                            "パンツの脇が短いので裾スリットを付けられません",
                        ));
                    }
                }
            }
            (ps, w)
        }
        "bodice"
        | "bodice_sleeve"
        | "bodice_sleeve_collar"
        | "bodice_sleeve_flat"
        | "bodice_sleeve_shirt"
        | "jacket"
        | "coat"
        | "vest"
        | "dress" => {
            let vest = is_vest(id);
            let mut m = BodiceMeasurements::default();
            read_into(values, m.fields_mut());
            // V ネックは衿なしのアイテムだけ（衿は衿ぐりの形から作るので、衿つきでは丸首のまま）
            if id == "bodice" || id == "bodice_sleeve" || id == "dress" {
                read_into(
                    values,
                    [
                        ("neck_v", &mut m.neck_v),
                        ("neck_wide", &mut m.neck_wide),
                        ("neck_v_back", &mut m.neck_v_back),
                        ("neck_square", &mut m.neck_square),
                    ],
                );
            }
            // 丈を伸ばすのとダーツなしはワンピース以外（ワンピースはウエストでスカートとはぐ）
            if id != "dress" {
                read_into(
                    values,
                    [
                        ("dartless", &mut m.dartless),
                        ("below_waist", &mut m.below_waist),
                        ("hip", &mut m.hip),
                        ("hip_ease", &mut m.hip_ease),
                        ("top_hem", &mut m.top_hem),
                    ],
                );
            }
            // シャツの裾のカーブ: 裾は細い三つ折りなので、折り代は縫い代と同じにする（裁ち線もカーブに沿う）
            if id == "bodice_sleeve_shirt" {
                let mut tail = 0.0;
                read_into(values, [("shirttail", &mut tail)]);
                if tail != 0.0 {
                    m.top_hem = m.seam_allowance;
                }
            }
            // 切り替えなしのシャツワンピース（仮の決め B-47）: シャツカラーのアイテムを、ウエストの縫い目なしで丈を伸ばす
            let mut shirt_dress = 0.0;
            if id == "bodice_sleeve_shirt" {
                read_into(values, [("shirt_dress", &mut shirt_dress)]);
            }
            let shirt_dress = shirt_dress >= 0.5;
            if shirt_dress {
                m.shirt_dress = 1.0;
                if m.below_waist == 0.0 {
                    return Err(fail(
                        "below_waist",
                        "シャツワンピースには「ウエストから下の丈」を入れてください（ひざ丈で 60 cm 前後）",
                    ));
                }
            } else if id == "bodice_sleeve_shirt"
                && m.below_waist > pattern_core::bodice::BELOW_WAIST_RANGE.1
                && m.below_waist <= pattern_core::bodice::SHIRT_DRESS_BELOW_MAX
            {
                return Err(fail(
                    "below_waist",
                    format!(
                        "ウエストから下の丈は {:.0} cm までです。それより長くするときは「シャツワンピースにする」を入れてください（{:.0} cm まで）",
                        pattern_core::bodice::BELOW_WAIST_RANGE.1 / 10.0,
                        pattern_core::bodice::SHIRT_DRESS_BELOW_MAX / 10.0
                    ),
                ));
            }
            // 肩パッドの分（J-13）はジャケットだけ: 前後の肩先を厚さの分だけ上げる。袖・見返し・裏地は
            // 同じ採寸値（肩先）から作るので、そのまま付いてくる
            if jacket_like(id) {
                read_into(values, [("shoulder_pad", &mut m.shoulder_pad)]);
            }
            // コート（C-02）: 丈と腰囲のゆとりの上限だけ広げる
            if id == "coat" {
                m.coat = 1.0;
                // 裾広がり（C-14）はコートだけ
                read_into(values, [("hem_flare", &mut m.hem_flare)]);
            }
            // ベスト（W-03・W-05・W-07）: 腰丈だけ。裾は縫い代で始末する（裏地と縫って返すか、細い三つ折り）ので、
            // 折り代は縫い代と同じにする。裏地を付けると袖ぐりも裏地と縫って返すので、袖ぐりの見返しは作らない
            let (mut vest_pt, mut vest_lin) = (0.0, 0.0);
            let (mut vest_v, mut vest_back) = (0.0, 0.0);
            if vest {
                read_into(
                    values,
                    [
                        ("vest_point", &mut vest_pt),
                        ("lining", &mut vest_lin),
                        ("vest_v", &mut vest_v),
                        ("vest_back_lining", &mut vest_back),
                    ],
                );
                pattern_core::vest::validate_point(vest_pt)?;
                if m.below_waist == 0.0 {
                    return Err(fail(
                        "below_waist",
                        "ベストは腰丈で作ります（ウエストから下の丈を 5 cm 以上にしてください）",
                    ));
                }
                m.top_hem = m.seam_allowance;
            }
            let vest_lined = vest && vest_lin >= 0.5;
            validate_bodice(&m)?;
            validate_long(&m)?;
            // V あき（W-14）: 身頃は丸首のまま作り、衿ぐりと前端は `vest::vest_front` が首の横から V あき止まりへの直線に作り替える
            // 袖なし（身頃原型）だけ脇の高さを変えられる（袖つきは袖山と長さを合わせるので原型のまま）
            let (mut raise, mut narrow) = (0.0, 0.0);
            let mut sl_off = 0.0;
            if id == "dress" {
                read_into(values, [("dress_sleeveless", &mut sl_off)]);
            }
            // 袖なし: 身頃原型と、袖なしにしたワンピース
            let sleeveless = id == "bodice" || sl_off >= 0.5 || vest;
            if sleeveless {
                read_into(
                    values,
                    [
                        ("armhole_raise", &mut raise),
                        ("shoulder_narrow", &mut narrow),
                    ],
                );
            }
            // ワンピースは持ち出しが 0（既定）なら後ろ中心のファスナーであく。0 でなければ前あき（仮の決め B-37）
            let (mut ext, mut nb) = (
                ext_default(id),
                if id == "dress" { DRESS_BUTTONS } else { 5.0 },
            );
            read_into(
                values,
                [("front_extension", &mut ext), ("buttons", &mut nb)],
            );
            let buttons = if nb.is_finite() {
                nb.round().clamp(0.0, 99.0) as usize
            } else {
                0
            };
            if vest && (ext.is_nan() || ext <= 0.0) {
                return Err(fail(
                    "front_extension",
                    "ベストには前あきの持ち出しが要ります（1〜3 cm を入れてください）",
                ));
            }
            // 衿: アイテムで決まる。ワンピースは欄で選ぶ（仮の決め B-42。選ばなければ衿なし）
            let neck_collar = match id {
                "bodice_sleeve_collar" => Some(NeckCollar::Stand),
                "bodice_sleeve_flat" => Some(NeckCollar::Flat),
                "bodice_sleeve_shirt" => Some(NeckCollar::Shirt),
                "dress" => dress_collar_kind(values, &m, ext)?,
                _ => None,
            };
            if id == "dress"
                && let Some(c) = neck_collar
            {
                fitv["dress_collar"] = json!(match c {
                    NeckCollar::Stand => "stand",
                    NeckCollar::Flat => "flat",
                    NeckCollar::Shirt => "shirt",
                });
            }
            let shirt = neck_collar == Some(NeckCollar::Shirt);
            if shirt && ext < 10.0 {
                return Err(fail(
                    "front_extension",
                    "シャツカラーには前あきの持ち出し（1 cm 以上）が要ります",
                ));
            }
            // シャツは一番上のボタンが台衿にあるので、身頃の 1 個目は衿ぐりから 6 cm 下げる
            let mut first = if shirt { SHIRT_FIRST_BUTTON } else { 0.0 };
            // 開衿（仮の決め B-51〜B-56）: シャツカラーのアイテムだけ。台衿がないので、身頃の 1 個目のボタンが
            // 折り返り止まりになる（衿ぐりの前中心から `open_collar_first` 下）
            let open_collar = id == "bodice_sleeve_shirt" && open_collar_on(values)?;
            if open_collar {
                first = pattern_core::opencollar::FIRST_BUTTON;
                read_into(values, [("open_collar_first", &mut first)]);
                pattern_core::opencollar::validate_first_button(first)?;
            }
            // テーラードカラー（J-32〜）: 折り返り止まりは胸の線の高さ、1 個目のボタンはその 1.5 cm 下。
            // ボタンの型（J-43、1〜3 個）では、ボタンをウエストのまわりに並べ、折り返り止まりは 1 個目の 1.5 cm 上
            let (mut tailored, mut style, mut lapel_w) = (0.0, 0.0, lapel::LAPEL_WIDTH);
            // ラペルの型（J-47）とゴージの高さ（J-48）
            let (mut peaked, mut gorge) = (0.0, lapel::GORGE_DEPTH);
            if jacket_like(id) {
                read_into(values, [("tailored_collar", &mut tailored)]);
            }
            let tailored = tailored >= 0.5;
            // ダブルの前合わせ（J-55〜）: テーラードカラーのときだけ。持ち出しは `with_jacket_defaults` で決まった幅になっている
            let double = jacket_like(id) && double_breasted(values);
            if double && !tailored {
                return Err(fail(
                    "double_breasted",
                    "ダブルの前合わせはテーラードカラーのときに使えます（テーラードカラーを入れてください）",
                ));
            }
            if tailored {
                read_into(
                    values,
                    [
                        ("lapel_buttons", &mut style),
                        ("lapel_width", &mut lapel_w),
                        ("lapel_peaked", &mut peaked),
                        ("gorge_depth", &mut gorge),
                    ],
                );
            }
            let mut break_y = m.back_length - m.bust / 4.0;
            let mut style_n = 0;
            if tailored {
                if ext <= 0.0 {
                    return Err(fail(
                        "tailored_collar",
                        "テーラードカラーには前あきの持ち出しが要ります（持ち出しを入れてください）",
                    ));
                }
                if !(style.is_finite()
                    && style.fract() == 0.0
                    && (0.0..=lapel::STYLE_BUTTONS_MAX as f64).contains(&style))
                {
                    return Err(fail(
                        "lapel_buttons",
                        "テーラードカラーのボタンの型は 0（胸の高さから折り返す）か 1〜3 個にしてください",
                    ));
                }
                // ダブルの前合わせでボタンの型が 0 のときは 2 段（J-56）
                style_n = if double && style == 0.0 {
                    lapel::DB_ROWS
                } else {
                    style as usize
                };
                first = pattern_core::bodice::neck_points(&m, true)[0].1.value - break_y
                    + lapel::BREAK_ABOVE_BUTTON;
            }
            // ダブルの前合わせの列: 前中心から列まで（子どもの肩幅では前端から列までも狭く、S-21）
            let db_off =
                lapel::double_button_offset_in(ext, db_len(lapel::DB_BUTTON_IN, m.shoulder_width));
            let mut pieces = if double {
                // 広い持ち出しで作る。ボタンの印はあとで 2 列の印に置き換える（仮に 2 個、1 個目はシングルと同じ 2 cm 下）
                pattern_core::bodice::bodice_block_opening_upto(
                    &m,
                    raise,
                    narrow,
                    ext,
                    2,
                    lapel::DB_BUTTON_IN,
                    lapel::DB_EXTENSION,
                )?
            } else if style_n > 0 || vest || (id == "dress" && ext > 0.0) || shirt_dress {
                // ボタンの印はあとで置き換えるので、「ボタンの数」は使わない（仮に 2 個で作る）。
                // シャツワンピース（B-48）は、すぐ下で台衿のボタンから同じ間隔の印に置き換える。
                // 前あきのワンピース（B-38）は、スカートを足す所で数と間隔を確かめて置き換える。
                // シャツカラー（B-43）では 1 個目を台衿のボタンの下（衿ぐりから 6 cm）に下げる。ほかは `first` = 0
                bodice_block_opening(&m, raise, narrow, ext, 2, first)?
            } else {
                bodice_block_opening(&m, raise, narrow, ext, buttons, first).map_err(|e| {
                    // 開衿（B-53）: 1 個目のボタンを下げた分、ボタンを並べる長さが短くなる
                    if open_collar && e.0 == "buttons" && e.1.contains("狭く") {
                        (
                            e.0,
                            format!(
                                "{}（開衿では、「開衿の 1 個目のボタン」を小さくするか、丈を長くしても直せます）",
                                e.1
                            ),
                        )
                    } else {
                        e
                    }
                })?
            };
            let lap = if tailored {
                let front = pieces
                    .iter_mut()
                    .find(|p| p.name == "FrontBodice")
                    .ok_or_else(|| fail("", "前身頃がありません"))?;
                if style_n > 0 {
                    // 前端の裾（出来上がり線の最初の点）からウエストの前中心の高さを出す
                    let hem = outline::body_outline(front, Role::Stitch)
                        .map(|o| geom::control_points(o.center)[0].1)
                        .ok_or_else(|| fail("", "前身頃の線が足りません"))?;
                    let ys = lapel::style_button_heights_pitch(
                        style_n,
                        hem + m.below_waist.max(0.0),
                        lapel_pitch(m.back_length),
                    );
                    let low = ys[ys.len() - 1];
                    if low < hem + lapel::BUTTON_ABOVE_HEM {
                        return Err(fail(
                            "lapel_buttons",
                            format!(
                                "丈が短くて、いちばん下のボタンが裾に近すぎます。ウエストから下の丈を {:.0} cm 以上にするか、ボタンの型を変えてください",
                                ((hem + lapel::BUTTON_ABOVE_HEM - low + m.below_waist.max(0.0))
                                    / 10.0)
                                    .ceil()
                            ),
                        ));
                    }
                    let set = if double {
                        lapel::set_buttons_double(front, &ys, db_off)
                    } else {
                        lapel::set_buttons(front, &ys)
                    };
                    if !set {
                        return Err(fail("", "ボタンの印が見つかりません"));
                    }
                    break_y = ys[0] + lapel::BREAK_ABOVE_BUTTON;
                }
                Some(lapel::tailored_front_spec(
                    front,
                    break_y,
                    lapel::LapelSpec {
                        width: lapel_w,
                        gorge_depth: gorge,
                        peaked: peaked >= 0.5,
                        dims: lapel_dims(m.shoulder_width, peaked >= 0.5),
                    },
                )?)
            } else {
                None
            };
            if vest {
                // ベストの前身頃（W-04〜W-06）: V あきを前端まで延ばし、前の裾を前中心でとがらせ、ボタンを並べ直す
                let front = pieces
                    .iter_mut()
                    .find(|p| p.name == "FrontBodice")
                    .ok_or_else(|| fail("", "前身頃がありません"))?;
                let vf = pattern_core::vest::vest_front(
                    front,
                    &pattern_core::vest::VestSpec {
                        point: vest_pt,
                        v_height: vest_v,
                        chest_y: m.back_length - m.bust / 4.0,
                    },
                )?;
                let (lo, hi) = pattern_core::bodice::BUTTONS_RANGE;
                if !(lo..=hi).contains(&buttons) {
                    return Err(fail(
                        "buttons",
                        format!("ボタンの数は {lo}〜{hi} 個にしてください"),
                    ));
                }
                let ys = pattern_core::vest::button_heights(&vf, buttons).ok_or_else(|| {
                    fail(
                        "buttons",
                        format!(
                            "ボタンの間が {:.1} cm より狭くなります。ボタンの数を減らすか、丈を長くするか、V あき止まりを高くしてください",
                            pattern_core::vest::BUTTON_PITCH_MIN / 10.0
                        ),
                    )
                })?;
                if !lapel::set_buttons(front, &ys) {
                    return Err(fail("", "ボタンの印が見つかりません"));
                }
            }
            if shirt_dress {
                let (pitch, n) = shirt_dress_buttons(&mut pieces, values, buttons, open_collar)?;
                fitv["shirt_dress_pitch"] = json!(pitch);
                fitv["shirt_dress_buttons"] = json!(n);
            }
            let mut w = warnings_bodice(&m);
            if m.below_waist > 0.0 {
                if hip_out(&m) < 0.0 {
                    w.push(fail(
                        "hip",
                        "腰囲（＋ゆとり）が身頃のウエスト幅より小さいので、脇が裾へ向かって内側へ入ります",
                    ));
                }
                // ボタンの間隔（ボタン穴の線は前中心の外 2 mm から内へ 12 mm）
                if let Some(f) = pieces.iter().find(|p| p.name == "FrontBodice") {
                    let mut ys: Vec<f64> = f
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Notch)
                        .map(geom::control_points)
                        .filter(|c| {
                            c.len() == 2
                                && (c[0].0 + 2.0).abs() < 1e-6
                                && (c[1].0 - 10.0).abs() < 1e-6
                        })
                        .map(|c| c[0].1)
                        .collect();
                    if double {
                        // ダブルの前合わせ: 列ごとに見る（外の列のボタン穴。内の列も同じ高さ）
                        ys = lapel::double_buttons(f, db_off)
                            .0
                            .iter()
                            .map(|q| q.1)
                            .collect();
                    }
                    ys.sort_by(f64::total_cmp);
                    let gap = if jacket_like(id) {
                        JACKET_BUTTON_GAP
                    } else {
                        120.0
                    };
                    if ys.windows(2).any(|v| v[1] - v[0] > gap) {
                        w.push(fail(
                            "buttons",
                            format!(
                                "丈を伸ばしたのでボタンの間隔が {} cm を超えました。ボタンの数を増やすとよいです",
                                gap / 10.0
                            ),
                        ));
                    }
                }
            }
            if narrow > 20.0 {
                w.push(fail(
                    "shoulder_narrow",
                    "肩を 2 cm より多く狭めています。袖なしでは 1〜3 cm が目安です",
                ));
            }
            if raise.abs() > 20.0 {
                w.push(fail(
                    "armhole_raise",
                    "脇の高さを 2 cm より大きく変えています。袖なしでは 1〜2 cm 上げるのが目安です",
                ));
            }
            let piece = |n: &str| pieces.iter().find(|p| p.name == n).cloned();
            let (front, back) = (
                piece("FrontBodice").ok_or_else(|| fail("", "前身頃がありません"))?,
                piece("BackBodice").ok_or_else(|| fail("", "後ろ身頃がありません"))?,
            );
            if !sleeveless {
                let mut o = SleeveOptions::default();
                read_into(values, o.fields_mut());
                let mut flare = 0.0;
                read_into(values, [("sleeve_flare", &mut flare)]);
                let (mut elastic, mut cuff0, mut puff) = (0.0, 0.0, 0.0);
                read_into(
                    values,
                    [
                        ("sleeve_elastic", &mut elastic),
                        ("cuff_height", &mut cuff0),
                        ("puff_sleeve", &mut puff),
                    ],
                );
                let puff = puff >= 0.5;
                let mut puff_amount = PUFF;
                read_into(values, [("puff_amount", &mut puff_amount)]);
                if puff
                    && (!puff_amount.is_finite()
                        || !(PUFF_RANGE.0..=PUFF_RANGE.1).contains(&puff_amount))
                {
                    return Err(fail(
                        "puff_amount",
                        format!(
                            "パフの切り開きは {:.1}〜{:.0} cm にしてください",
                            PUFF_RANGE.0 / 10.0,
                            PUFF_RANGE.1 / 10.0
                        ),
                    ));
                }
                if puff && (flare != 0.0 || cuff0 != 0.0) {
                    return Err(fail(
                        "puff_sleeve",
                        "パフスリーブはフレア袖・カフスと同時に使えません",
                    ));
                }
                if elastic >= 0.5 {
                    if flare != 0.0 || cuff0 != 0.0 {
                        return Err(fail(
                            "sleeve_elastic",
                            "袖口ゴムはフレア袖・カフスと同時に使えません",
                        ));
                    }
                    if o.sleeve_hem_allowance < SLEEVE_ELASTIC_HEM {
                        return Err(fail(
                            "sleeve_hem_allowance",
                            "袖口にゴムを入れるときの袖口の折り代は 2.5 cm 以上にしてください（三つ折りのゴム通し）",
                        ));
                    }
                    if o.cuff_width + if puff { 2.0 * puff_amount } else { 0.0 } < 240.0 {
                        w.push(fail(
                            "cuff_width",
                            "袖口幅が 24 cm より狭いと、ゴムで絞るゆとりがほとんどありません",
                        ));
                    }
                }
                if flare != 0.0 {
                    // フレア袖では袖口幅と袖口の折り代を使わない（袖口を作り直す）ので、検査を通る値にしておく
                    o.cuff_width = 120.0;
                    o.sleeve_hem_allowance = (m.seam_allowance + 10.0).min(60.0);
                }
                let armhole = armhole_len(&front)? + armhole_len(&back)?;
                let (k, r) = fit(
                    &|k| {
                        validate_sleeve(&m, &o, k)?;
                        Ok(spline_len(&sleeve_piece(&m, &o, k)?, 7)? - armhole - o.cap_ease)
                    },
                    cap_adjust_step,
                    cap_adjust_secant,
                )?;
                fitv["sleeve_cap_adjust"] = json!(k);
                fitv["cap_ease_actual"] = json!(o.cap_ease + r);
                // 画面の袖丈の型（長袖・七分袖・半袖）の計算用: 袖山の高さと、袖口幅の上限（小さいほうの半幅の 2 倍）
                let ss = sleeve_sizes(&m, &o, k);
                fitv["sleeve_cap_height"] = json!(ss.cap_height);
                fitv["sleeve_cuff_max"] = json!(2.0 * ss.back_half.min(ss.front_half));
                if r.abs() > 1.0 {
                    w.push(fail(
                        "cap_ease",
                        format!(
                            "袖山と袖ぐりの差が {:.2} cm になりました",
                            (o.cap_ease + r) / 10.0
                        ),
                    ));
                }
                let mut cuff = 0.0;
                read_into(values, [("cuff_height", &mut cuff)]);
                if cuff != 0.0 {
                    if !cuff.is_finite() || !(CUFF_RANGE.0..=CUFF_RANGE.1).contains(&cuff) {
                        return Err(fail(
                            "cuff_height",
                            format!(
                                "カフスの高さは 0（なし）か {:.0}〜{:.0} cm にしてください",
                                CUFF_RANGE.0 / 10.0,
                                CUFF_RANGE.1 / 10.0
                            ),
                        ));
                    }
                    if flare != 0.0 {
                        return Err(fail(
                            "sleeve_flare",
                            "フレア袖とカフスは同時に使えません（どちらかを 0 にしてください）",
                        ));
                    }
                    // 袖は袖丈 − カフスの高さ、袖口はカフスの長さ（袖口幅）+ タック分で製図する
                    let min_len = ss.cap_height + MIN_UNDERARM + cuff;
                    if o.sleeve_length < min_len {
                        return Err(fail(
                            "sleeve_length",
                            format!(
                                "カフスをつけるときの袖丈は 袖山の高さ + 8 cm + カフスの高さ = {:.1} cm 以上にしてください",
                                min_len / 10.0
                            ),
                        ));
                    }
                    let cmax = 2.0 * ss.back_half.min(ss.front_half) - CUFF_TUCKS;
                    if !(120.0..=cmax).contains(&o.cuff_width) {
                        return Err(fail(
                            "cuff_width",
                            format!(
                                "カフスをつけるときの袖口幅（カフスの長さ）は 12〜{:.1} cm にしてください",
                                cmax / 10.0
                            ),
                        ));
                    }
                    let cuff_len = o.cuff_width;
                    o.sleeve_length -= cuff;
                    o.cuff_width += CUFF_TUCKS;
                    o.sleeve_hem_allowance = (m.seam_allowance + 10.0).min(60.0);
                    let mut placket = 0.0;
                    if id == "bodice_sleeve_shirt" {
                        read_into(values, [("sleeve_placket", &mut placket)]);
                    }
                    let placket = placket >= 0.5;
                    let sl = cuff_sleeve_slit(&sleeve_piece(&m, &o, k)?, placket)?;
                    let slit = sl
                        .paths
                        .iter()
                        .rev()
                        .find(|p| p.role == Role::Dart)
                        .map(|p| geom::length(&geom::control_points(p)))
                        .unwrap_or(0.0);
                    let right = pieces
                        .iter()
                        .chain(std::iter::once(&sl))
                        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                        .map(|q| q.0)
                        .fold(f64::MIN, f64::max);
                    pieces.push(sl);
                    pieces.push(cuff_piece(cuff_len, cuff, right + 100.0, 0.0));
                    if placket {
                        pieces.extend(placket_pieces(slit, right + 100.0, 2.0 * cuff + 80.0));
                    }
                } else {
                    let mut placket = 0.0;
                    read_into(values, [("sleeve_placket", &mut placket)]);
                    if id == "bodice_sleeve_shirt" && placket >= 0.5 {
                        return Err(fail(
                            "sleeve_placket",
                            "剣ボロはカフスと一緒に使ってください（カフスの高さを入れてください）",
                        ));
                    }
                    let sl = sleeve_piece(&m, &o, k)?;
                    pieces.push(if flare != 0.0 {
                        flare_sleeve(&sl, flare)?
                    } else {
                        sl
                    });
                }
                armhole_notches(&mut pieces);
                if puff {
                    let sl = pieces
                        .iter_mut()
                        .find(|p| p.name == "Sleeve")
                        .ok_or_else(|| fail("puff_sleeve", "袖がありません"))?;
                    puff_sleeve(sl, puff_amount)?;
                    fitv["cap_ease_actual"] = json!(spline_len(sl, 7)? - armhole);
                    fitv["puff"] = json!(true);
                }
            }
            if neck_collar == Some(NeckCollar::Stand) {
                let mut o = CollarOptions::default();
                read_into(values, o.fields_mut());
                let neck = 2.0 * (spline_len(&front, 3)? + spline_len(&back, 3)?);
                let (k, r) = fit(
                    &|k| {
                        validate_collar(&m, &o, k)?;
                        let c = collar_piece(&m, &o, k)?;
                        let curves = geom::stitch_spline_lengths(&c, 3);
                        if curves.len() != 2 {
                            return Err(fail(
                                "",
                                format!("衿の付け線の曲線が {} 本あります", curves.len()),
                            ));
                        }
                        Ok(
                            2.0 * collar_sizes(&m, &o, k).straight + curves.iter().sum::<f64>()
                                - neck,
                        )
                    },
                    collar_adjust_step,
                    collar_adjust_secant,
                )?;
                fitv["collar_length_adjust"] = json!(k);
                fitv["collar_residual"] = json!(r);
                w.extend(warnings_collar(&m, &o, k));
                if r.abs() > 1.0 {
                    w.push(fail(
                        "collar_height",
                        format!("衿の付け線と衿ぐりの差が {:.2} cm になりました", r / 10.0),
                    ));
                }
                pieces.push(collar_piece(&m, &o, k)?);
            }
            if neck_collar == Some(NeckCollar::Flat) {
                let mut cw = FLAT_WIDTH;
                read_into(values, [("flat_collar_width", &mut cw)]);
                // 全パーツの右に、付け線の後ろ中心の高さを身頃の後ろ中心にそろえて置く
                let right = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let probe = flat_collar(&m, cw, 0.0, 0.0)?;
                let half_w = geom::contour(&probe, Role::Stitch, geom::PER)
                    .iter()
                    .map(|q| q.0.abs())
                    .fold(0.0, f64::max);
                pieces.push(flat_collar(&m, cw, right + 100.0 + half_w, m.back_length)?);
            }
            if shirt {
                let mut o = ShirtCollarOptions::default();
                read_into(
                    values,
                    [
                        ("stand_height", &mut o.stand_height),
                        ("shirt_collar_width", &mut o.collar_width),
                        ("point_length", &mut o.point_length),
                        ("collar_drop", &mut o.collar_drop),
                        ("button_down", &mut o.button_down),
                    ],
                );
                if id == "dress" {
                    // ワンピースにボタンダウンの欄はない（仮の決め B-46）
                    o.button_down = 0.0;
                }
                let bn = geom::stitch_spline_lengths(&back, 3);
                let fnk = geom::stitch_spline_lengths(&front, 3);
                if bn.len() != 1 || fnk.len() != 1 {
                    return Err(fail("", "衿ぐりの曲線が見つかりません"));
                }
                let right = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let half_w = bn[0] + fnk[0] + ext + 40.0;
                if open_collar {
                    // 開衿（仮の決め B-51）: 台衿と上衿の代わりに 1 枚の衿。置く所は台衿と同じ
                    let oc = OpenCollarOptions {
                        stand: o.stand_height,
                        fall: o.collar_width,
                        point_length: o.point_length,
                    };
                    let c = open_collar_piece(
                        &oc,
                        bn[0],
                        fnk[0],
                        right + 100.0 + half_w,
                        m.back_length,
                    )?;
                    fitv["open_collar"] = json!({
                        "attach": pattern_core::opencollar::attach_half(&c).unwrap_or(0.0),
                        "neck": bn[0] + fnk[0],
                        "width": oc.stand + oc.fall,
                        "first": first,
                    });
                    pieces.push(c);
                } else {
                    pieces.extend(shirt_collar(
                        &o,
                        bn[0],
                        fnk[0],
                        ext,
                        right + 100.0 + half_w,
                        m.back_length,
                    )?);
                }
            }
            // テーラードカラーの衿（J-34）: 全パーツの右に置く。付け線は 衿の終わり → ゴージの角 → 首の横 → 後ろ中心
            if let Some(l) = &lap {
                let bn = outline::body_outline(&back, Role::Stitch)
                    .map(|o| geom::length(&geom::sample(o.neck, 200)))
                    .ok_or_else(|| fail("", "後ろの衿ぐりが見つかりません"))?;
                let right = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                // 表衿（輪の半身、J-38）の右に裏衿（後ろ中心はぎの半身、J-39）
                let half_w = bn + l.front_neck_length() + l.dims.collar_end + lapel::TURN_COLLAR;
                let cy = m.back_length - l.dims.stand - l.dims.fall - lapel::TURN_COLLAR;
                pieces.push(lapel::tailored_collar(l, bn, right + 100.0, cy)?);
                pieces.push(lapel::tailored_under_collar(
                    l,
                    bn,
                    right + 100.0 + half_w + 60.0,
                    cy,
                )?);
            }
            // 見返しは最後に、全パーツの裁ち線より下に置く
            let mut fw = FACING_WIDTH;
            read_into(values, [("facing_width", &mut fw)]);
            if open_collar && fw <= 0.0 {
                return Err(fail(
                    "facing_width",
                    "開衿には前見返しが要ります（折り返した前端の表に見返しが出ます。見返し幅を入れてください）",
                ));
            }
            if lap.is_some() && fw <= 0.0 {
                return Err(fail(
                    "facing_width",
                    "テーラードカラーには前見返しが要ります（見返し幅を入れてください）",
                ));
            }
            // ダブルの前合わせ（J-57）: 見返しは内の列のボタンの 2 cm 内まで（見返しの内側の線は前中心から見返し幅）
            let double_fw = db_off + db_len(lapel::DB_BUTTON_CLEAR, m.shoulder_width);
            if double && fw < double_fw {
                return Err(fail(
                    "facing_width",
                    format!(
                        "ダブルの前合わせでは見返し幅を {:.0} cm 以上にしてください（内側の列のボタンを見返しで受けます）",
                        double_fw / 10.0
                    ),
                ));
            }
            let seam = values
                .get("seam_allowance")
                .and_then(Value::as_f64)
                .unwrap_or(10.0);
            let low = pieces
                .iter()
                .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                .map(|q| q.1)
                .fold(0.0, f64::min);
            let back_dx = back.outside.0 + 100.0;
            // 袖なしの総裏: 表と同じ形の裏地を作り、見返しは作らない（衿ぐり・袖ぐりは表と裏を中表に縫って返す）
            let mut bl = 0.0;
            if id == "bodice" {
                read_into(values, [("bodice_lining", &mut bl)]);
            }
            let lined = bl >= 0.5;
            if lined && ext > 0.0 {
                return Err(fail(
                    "bodice_lining",
                    "身頃の裏地と前あきは同時に使えません（前あきには見返しが要ります）",
                ));
            }
            if lined {
                let lin = bodice_linings(&pieces, low - seam - 150.0, seam)?;
                pieces.extend(lin);
            }
            // 袖なしで一枚見返しにするときは、衿ぐり・袖ぐりの見返しの代わりに作る（0.5 以上を「する」とみなす）
            let mut comb = 0.0;
            if sleeveless && !vest {
                read_into(values, [("facing_combined", &mut comb)]);
            }
            let combined = comb >= 0.5;
            if lined {
                // 見返しの欄は使わない（下の見返しの分岐を通らないように幅を 0 にする）
                fw = 0.0;
            }
            // ボウタイ: 帯が衿ぐりを包むので衿ぐりの見返しは作らない
            let mut bow = 0.0;
            if id == "bodice" || id == "bodice_sleeve" || id == "dress" {
                read_into(values, [("bow_tie", &mut bow)]);
            }
            if bow != 0.0 {
                let why = if ext > 0.0 {
                    Some("前あき")
                } else if lined {
                    Some("身頃の裏地")
                } else if combined {
                    Some("一枚見返し")
                } else if m.neck_square != 0.0 {
                    Some("スクエアネック")
                } else {
                    None
                };
                if let Some(why) = why {
                    return Err(fail(
                        "bow_tie",
                        format!("ボウタイは{why}と同時に使えません"),
                    ));
                }
            }
            if m.neck_square != 0.0 && ext > 0.0 {
                return Err(fail(
                    "neck_square",
                    "スクエアネックと前あきは同時に使えません（どちらかをやめてください）",
                ));
            }
            if m.neck_square != 0.0 && combined && fw > 0.0 {
                return Err(fail(
                    "facing_combined",
                    "スクエアネックでは一枚見返しを使えません（衿ぐりと袖ぐりの見返しを別々に作ります）",
                ));
            }
            if combined && ext > 0.0 && fw > 0.0 {
                return Err(fail(
                    "facing_combined",
                    "一枚見返しと前あきは同時に使えません（どちらかをやめてください）",
                ));
            }
            if lined || bow != 0.0 {
            } else if combined {
                pieces.extend(all_in_one_facings(
                    &m,
                    fw,
                    narrow,
                    &front,
                    &back,
                    low - seam - 150.0,
                )?);
            } else {
                let nf = neck_facings(&m, fw, narrow, back_dx, low - seam - 150.0)?;
                if ext > 0.0 && fw > 0.0 {
                    // 前あきでは前の見返しを前端に沿った長い形に
                    let front_now = pieces
                        .iter()
                        .find(|p| p.name == "FrontBodice")
                        .cloned()
                        .ok_or_else(|| fail("", "前身頃がありません"))?;
                    // シャツは台衿が衿ぐりの縫い代を包むので後ろの見返しは作らない
                    pieces.extend(
                        nf.into_iter().filter(|p| {
                            p.name != "FrontFacing" && !(shirt && p.name == "BackFacing")
                        }),
                    );
                    pieces.push(front_long_facing_lapel(
                        &m,
                        fw,
                        narrow,
                        &front_now,
                        low - seam - 150.0,
                        lap.as_ref(),
                    )?);
                } else {
                    pieces.extend(nf);
                }
            }
            // 袖なし（身頃原型）は袖ぐりの見返しも、衿ぐりの見返しの下に置く
            if sleeveless && fw > 0.0 && !combined && !vest_lined {
                let low = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.1)
                    .fold(0.0, f64::min);
                pieces.extend(armhole_facings(
                    &m,
                    fw,
                    narrow,
                    &front,
                    &back,
                    low - seam - 150.0,
                )?);
                // スクエアネックは角の高さでも、衿ぐりの見返しと袖ぐりの見返し（胸幅の点から幅だけ内）が離れているか
                let square_tight = m.neck_square != 0.0 && {
                    let (inner, _) = facing_points(&m, true, fw);
                    let cross = armhole_points(&m, true)[1].0.value;
                    inner[1].0 + 10.0 > cross - fw
                };
                if square_tight {
                    w.push(fail(
                        "facing_width",
                        "スクエアネックの角の高さで衿ぐりと袖ぐりの見返しが重なります。見返し幅かスクエアネックの深さを小さくしてください",
                    ));
                }
                if bow == 0.0 && facings_overlap_on_shoulder(&m, fw, narrow) {
                    w.push(fail(
                        "facing_width",
                        "肩で衿ぐりと袖ぐりの見返しが重なります。見返し幅を狭くするか、肩を狭める量を減らしてください",
                    ));
                }
            }
            // ジャケットの接着芯（J-14）: 前身頃は全体、後ろ身頃の裾と袖口は折り代 + 1 cm の帯
            // ジャケットの後ろのベンツ（J-16・J-17）: 後ろ中心の裾から決まった長さに持ち出しを付ける
            let mut vent = 0.0;
            if jacket_like(id) {
                read_into(values, [("back_vent", &mut vent)]);
            }
            if vent != 0.0 {
                let back = pieces
                    .iter_mut()
                    .find(|p| p.name == "BackBodice")
                    .ok_or_else(|| fail("back_vent", "後ろ身頃がありません"))?;
                // 後ろ中心の裾の高さ（ウエストが 0）。ベンツ止まりはウエストの 2 cm 下まで
                let hem_y = back
                    .paths
                    .iter()
                    .find(|q| q.role == Role::Stitch)
                    .and_then(|q| geom::control_points(q).first().map(|c| c.1))
                    .ok_or_else(|| fail("back_vent", "後ろ中心の線が見つかりません"))?;
                // コート（C-10）のベンツ止まりは腰の高さ（ウエストの 20 cm 下）まで
                let keep = if id == "coat" {
                    COAT_VENT_WAIST
                } else {
                    JACKET_VENT_WAIST
                };
                let max = -hem_y - keep;
                if max < VENT_MIN {
                    return Err(fail(
                        "back_vent",
                        "丈が短いのでベンツを作れません（0 にするか、ウエストから下の丈を長くしてください）",
                    ));
                }
                if vent.is_finite() && vent > max {
                    // 長すぎるのは、丈を短くしたせいのことが多い（完成形・コートの既定のベンツのまま丈を短くしたとき）。
                    // 今の丈と、どちらを直してもよいことを書く
                    return Err(fail(
                        "back_vent",
                        format!(
                            "ベンツが今の丈には長すぎます（ウエストから下の丈 {:.1} cm では {:.1} cm まで。ベンツ止まりはウエストの {:.0} cm 下まで）。ベンツの長さを {:.1} cm 以下か 0（なし）にするか、ウエストから下の丈を {:.1} cm 以上にしてください",
                            m.below_waist / 10.0,
                            max / 10.0,
                            keep / 10.0,
                            max / 10.0,
                            (m.below_waist + vent - max).ceil() / 10.0
                        ),
                    ));
                }
                if !vent.is_finite() || !(VENT_MIN..=max).contains(&vent) {
                    return Err(fail(
                        "back_vent",
                        format!(
                            "ベンツの長さは 0（なし）か {:.0}〜{:.1} cm（ウエストの {:.0} cm 下まで）にしてください",
                            VENT_MIN / 10.0,
                            max / 10.0,
                            keep / 10.0
                        ),
                    ));
                }
                back_vent(back, vent)?;
            }
            // コートの脇のスリット（C-21〜C-25）: 前後の脇の裾から決まった長さを縫い残し、折り返す見返しを付ける
            let mut slit = 0.0;
            if id == "coat" {
                read_into(values, [("coat_side_slit", &mut slit)]);
            }
            if slit != 0.0 {
                coat_side_slit(&mut pieces, values, &m, slit)?;
            }
            // 2 枚袖（J-24〜）と袖口のあき（J-28〜。2 枚袖の後ろの縫い目に付けるので、2 枚袖のときだけ）
            let (mut two, mut sleeve_vent) = (0.0, 0.0);
            if jacket_like(id) {
                read_into(
                    values,
                    [
                        ("two_piece_sleeve", &mut two),
                        ("sleeve_vent", &mut sleeve_vent),
                    ],
                );
                if sleeve_vent != 0.0 && two < 0.5 {
                    return Err(fail(
                        "sleeve_vent",
                        "袖口のあきは 2 枚袖のときだけ作れます（2 枚袖にするか、袖口のあきの長さを 0 にしてください）",
                    ));
                }
                jacket_fuse_tags(&mut pieces, seam, vent, sleeve_vent, flare_rise(&m), slit);
            }
            // ジャケットの裏地（J-07〜）: 見返しを作ったあとで、すべてのパーツの下に置く
            if jacket_like(id) {
                let mut lining = 0.0;
                read_into(values, [("lining", &mut lining)]);
                if lining >= 0.5 {
                    // 袖の裏地はふつうの袖の形から作る
                    let mut sv = [0.0; 4];
                    let [a, b, c, d] = &mut sv;
                    read_into(
                        values,
                        [
                            ("sleeve_flare", a),
                            ("cuff_height", b),
                            ("puff_sleeve", c),
                            ("sleeve_elastic", d),
                        ],
                    );
                    if sv.iter().any(|&x| x != 0.0) {
                        return Err(fail(
                            "lining",
                            "裏地はふつうの袖のときだけ付けられます（フレア袖・カフス・パフスリーブ・袖口ゴムをやめてください）",
                        ));
                    }
                    let low = pieces
                        .iter()
                        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                        .map(|q| q.1)
                        .fold(0.0, f64::min);
                    let lin = jacket_linings(&pieces, low - seam - 150.0, seam, slit)?;
                    pieces.extend(lin);
                }
            }
            // ベストの芯（W-08）と裏地（W-07）: 前身頃は全体に芯。裏地は前後の身頃（見返しの内側から）を、すべてのパーツの下に置く
            if vest {
                jacket_fuse_tags(&mut pieces, seam, 0.0, 0.0, 0.0, 0.0);
                if vest_lined {
                    let low = pieces
                        .iter()
                        .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                        .map(|q| q.1)
                        .fold(0.0, f64::min);
                    let lin = jacket_linings_of(&pieces, low - seam - 150.0, seam, 0.0, true)?;
                    pieces.extend(lin);
                    // 後ろ身頃を裏地の布で裁つ（W-16）: 形は変えず、名前のラベルの 30 mm 下に印を足す（用尺は裏地に数える）
                    if vest_back >= 0.5
                        && let Some(b) = pieces.iter_mut().find(|p| p.name == "BackBodice")
                        && let Some(l0) = b.labels.first().cloned()
                    {
                        b.labels.push(Label {
                            at: Pt {
                                x: l0.at.x.clone(),
                                y: Expr::mm(l0.at.y.value - 30.0),
                            },
                            text_en: pattern_core::vest::LINING_CLOTH_TAG.into(),
                            text_ja: "裏地の布で裁つ".into(),
                            height: 5.0,
                        });
                    }
                }
            }
            // コートの裾広がり（C-18）: 広がった裾が隣のパーツに重ならないように、後ろ身頃の列と、その右の列を右へずらす
            if m.hem_flare > 0.0 {
                spread_for_flare(&mut pieces, m.hem_flare);
            }
            // コートの脇のスリット（C-25）: 脇の見返し（幅 + 縫い代）が隣の列にかからないように、同じ決まりでずらす
            if slit != 0.0 {
                spread_for_flare(&mut pieces, SIDE_SLIT_EXT + seam);
            }
            // 袖の列が身頃の列に重なるときは右へずらす（J-66）。2 枚袖に分ける前の 1 枚袖で測るので、
            // 2 枚袖にしてもほかのパーツの位置は 1 枚袖のときと同じ（分けたあとに重なる場合だけ、最後にもう一度ずらす）
            if jacket_like(id) {
                clear_right_column(&mut pieces, seam);
            }
            // ジャケットの 2 枚袖（J-24〜）: 芯の印・裏地・合印まで作った 1 枚袖（と袖の裏地）を、最後に外袖と内袖に分ける
            if jacket_like(id) && two >= 0.5 {
                // ふつうの袖だけ（袖口の形が変わる作りとは一緒に使えない）
                let mut sv = [0.0; 4];
                let [a, b, c, d] = &mut sv;
                read_into(
                    values,
                    [
                        ("sleeve_flare", a),
                        ("cuff_height", b),
                        ("puff_sleeve", c),
                        ("sleeve_elastic", d),
                    ],
                );
                if sv.iter().any(|&x| x != 0.0) {
                    return Err(fail(
                        "two_piece_sleeve",
                        "2 枚袖はふつうの袖のときだけ作れます（フレア袖・カフス・パフスリーブ・袖口ゴムをやめてください）",
                    ));
                }
                // 柄合わせの基準点は 1 枚袖で求めて外袖に付ける（外袖は 1 枚袖と同じ位置に残る）
                if let Some(m) = sleeve_match(&pieces) {
                    fitv["match"] = json!({"UpperSleeve": [m.0, m.1]});
                }
                split_jacket_sleeves(&mut pieces, seam, sleeve_vent)?;
                // 内袖は外袖の右に置かれるので、テーラードカラーの衿をその右へずらす
                let xs = |p: &Piece| -> (f64, f64) {
                    geom::contour(p, Role::AllowanceBase, geom::PER)
                        .iter()
                        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)))
                };
                let right = pieces
                    .iter()
                    .filter(|p| p.name == "UpperSleeve" || p.name == "UnderSleeve")
                    .map(|p| xs(p).1)
                    .fold(f64::MIN, f64::max);
                let dx = pieces
                    .iter()
                    .find(|p| p.name == "TailoredCollar")
                    .map_or(0.0, |c| right + 100.0 - xs(c).0);
                if dx > 0.0 {
                    for c in pieces
                        .iter_mut()
                        .filter(|p| p.name == "TailoredCollar" || p.name == "TailoredUnderCollar")
                    {
                        shift_x(c, dx);
                    }
                }
            }
            (pieces, w)
        }
        "tee" => {
            let mut m = TeeMeasurements::default();
            read_into(values, m.fields_mut());
            // 袖なし（タンクトップ）: 袖を作らず、袖ぐりを二つ折りのリブで包む（仮の決め B-23）。
            // リブの幅だけ肩を細くし（仕上がりの肩幅が元の肩幅になる）、脇を 1 cm 下げる。
            // 袖は作らないので、袖の欄（灰色）は長袖・細い袖口（下限 16 cm）にして袖の検査で止まらないようにする
            let mut tank = 0.0;
            read_into(values, [("tank", &mut tank)]);
            if tank >= 0.5 {
                if m.raglan >= 0.5 {
                    return Err(fail(
                        "tank",
                        "袖なしとラグラン袖は同時に使えません（どちらかをやめてください）",
                    ));
                }
                // 落とした肩（仮の決め T-17）: 袖なしでは使えない（リブで包む袖ぐりは肩先が腕に落ちると浮く）
                if m.shoulder_drop > 0.0 {
                    return Err(fail(
                        "shoulder_drop",
                        "肩を落とす量は袖なしでは使えません（袖ぐりをリブで包むので、肩先は肩の上に置きます。どちらかをやめてください）",
                    ));
                }
                m.armhole_drop += 10.0;
                m.sleeve_length = 600.0;
                m.cuff_width = 160.0;
            }
            // 肩を細くすると肩線が短くなりすぎる（子どもの小さい号など）ときは元の肩幅のまま
            let narrow = TeeMeasurements {
                shoulder_width: m.shoulder_width - 2.0 * m.rib_width,
                ..m.clone()
            };
            let (mut ps, info) = if tank >= 0.5 {
                tee_pieces(&narrow).or_else(|_| tee_pieces(&m))?
            } else {
                tee_pieces(&m)?
            };
            if tank >= 0.5 {
                ps.retain(|p| p.name != "TeeSleeve");
                let rl = ((info.armhole_front + info.armhole_back) * m.rib_ratio).round();
                let rw = 2.0 * m.rib_width;
                let (x0, low) = ps
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .fold((f64::MAX, f64::MAX), |a, q| (a.0.min(q.0), a.1.min(q.1)));
                // 印: 中央は肩、両端（輪にした縫い目）は脇
                ps.push(pattern_core::tee::rib_piece(
                    "ArmholeRib",
                    "ARMHOLE RIB (CUT 2)",
                    "袖ぐりのリブ（2 枚、二つ折りの輪）",
                    rl,
                    rw,
                    (x0, low - 2.0 * m.seam_allowance - 40.0 - rw),
                    &[0.5],
                ));
                fitv["armhole_rib"] = json!(rl);
            }
            let mut kangaroo = 0.0;
            read_into(values, [("kangaroo", &mut kangaroo)]);
            if kangaroo >= 0.5 {
                add_kangaroo(&mut ps, m.seam_allowance, m.hem)?;
            }
            fitv["armhole_front"] = json!(info.armhole_front);
            fitv["armhole_back"] = json!(info.armhole_back);
            fitv["cap_height"] = json!(info.cap_height);
            fitv["neckline"] = json!(info.neckline);
            fitv["rib_length"] = json!(info.rib_length);
            // ラグラン線の長さ（脇・袖下から衿ぐりまで。身頃と袖で合わせてある。仮の決め T-19）
            if let Some(r) = pattern_core::tee::raglan_seams(&m, &ps) {
                fitv["raglan_front"] = json!(r.front);
                fitv["raglan_sleeve_front"] = json!(r.sleeve_front);
                fitv["raglan_back"] = json!(r.back);
                fitv["raglan_sleeve_back"] = json!(r.sleeve_back);
            }
            (ps, warnings_tee(&m))
        }
        // パーカー（仮の決め H-01〜H-20）: T シャツの身頃・袖・フードに、裾と袖口のリブ・前のポケット・前あきのファスナーを足す
        "hoodie" => {
            use pattern_core::hoodie;
            let mut m = hoodie::default_measurements();
            // T シャツのラグラン袖・フードの有無・衿ぐりのリブの欄はない（送られても読まない。ラグラン袖は hoodie_raglan）
            read_into(
                values,
                m.fields_mut()
                    .into_iter()
                    .filter(|(k, _)| !matches!(*k, "raglan" | "hood" | "rib_width" | "rib_ratio")),
            );
            let mut o = hoodie::HoodieOptions::default();
            read_into(values, o.fields_mut());
            let (ps, info) = hoodie::hoodie_pieces(&m, &o)?;
            fitv["armhole_front"] = json!(info.tee.armhole_front);
            fitv["armhole_back"] = json!(info.tee.armhole_back);
            fitv["cap_height"] = json!(info.tee.cap_height);
            fitv["neckline"] = json!(info.neckline);
            fitv["hood_base"] = json!(info.hood_base);
            fitv["hem_around"] = json!(info.hem_around);
            fitv["hem_rib_length"] = json!(info.hem_rib_length);
            fitv["cuff_rib_length"] = json!(info.cuff_rib_length);
            if info.gusset_length > 0.0 {
                fitv["gusset_length"] = json!(info.gusset_length);
            }
            if info.zip_length > 0.0 {
                fitv["zip_length"] = json!(info.zip_length);
            }
            if info.cord_length > 0.0 {
                fitv["cord_length"] = json!(info.cord_length);
            }
            // ラグラン袖（仮の決め H-21）: ラグラン線の長さと裄丈（ふつうの袖では出さない）
            if info.raglan_front > 0.0 {
                fitv["raglan_front"] = json!(info.raglan_front);
                fitv["raglan_sleeve_front"] = json!(info.raglan_sleeve_front);
                fitv["raglan_back"] = json!(info.raglan_back);
                fitv["raglan_sleeve_back"] = json!(info.raglan_sleeve_back);
                fitv["yuki"] = json!(info.yuki);
            }
            (ps, hoodie::warnings_hoodie(&m, &o))
        }
        // トレーナー（仮の決め Q-01〜Q-14）: T シャツの身頃・ラグラン袖・衿ぐりのリブに、裾と袖口のリブを足す
        "sweat" => {
            use pattern_core::sweat;
            let mut m = sweat::default_measurements();
            // T シャツのラグラン袖・フード・折り代の欄はない（送られても読まない。ラグラン袖は sweat_raglan）
            read_into(
                values,
                m.fields_mut().into_iter().filter(|(k, _)| {
                    !matches!(*k, "raglan" | "hood" | "hem" | "hood_height" | "hood_width")
                }),
            );
            let mut o = sweat::SweatOptions::default();
            read_into(values, o.fields_mut());
            let (ps, info) = sweat::sweat_pieces(&m, &o)?;
            fitv["armhole_front"] = json!(info.tee.armhole_front);
            fitv["armhole_back"] = json!(info.tee.armhole_back);
            fitv["cap_height"] = json!(info.tee.cap_height);
            fitv["neckline"] = json!(info.neckline);
            fitv["neck_rib_length"] = json!(info.neck_rib_length);
            fitv["hem_around"] = json!(info.hem_around);
            fitv["hem_rib_length"] = json!(info.hem_rib_length);
            fitv["cuff_rib_length"] = json!(info.cuff_rib_length);
            fitv["yuki"] = json!(info.yuki);
            if info.raglan_front > 0.0 {
                fitv["raglan_front"] = json!(info.raglan_front);
                fitv["raglan_sleeve_front"] = json!(info.raglan_sleeve_front);
                fitv["raglan_back"] = json!(info.raglan_back);
                fitv["raglan_sleeve_back"] = json!(info.raglan_sleeve_back);
            }
            (ps, sweat::warnings_sweat(&m, &o))
        }
        // カーディガン（仮の決め D-01〜D-20）: T シャツの身頃・袖に、前あき（前立てのリブ・ボタン）・裾と袖口のリブ・ポケットを足す
        "cardigan" => {
            use pattern_core::cardigan;
            let mut m = cardigan::default_measurements();
            // T シャツのラグラン袖・フード・衿ぐりのリブ・折り代の欄はない（送られても読まない。ラグラン袖は cardigan_raglan）
            read_into(
                values,
                m.fields_mut().into_iter().filter(|(k, _)| {
                    !matches!(
                        *k,
                        "raglan"
                            | "hood"
                            | "rib_width"
                            | "rib_ratio"
                            | "hem"
                            | "hood_height"
                            | "hood_width"
                    )
                }),
            );
            let mut o = cardigan::CardiganOptions::default();
            read_into(values, o.fields_mut());
            let (ps, info) = cardigan::cardigan_pieces(&m, &o)?;
            fitv["armhole_front"] = json!(info.tee.armhole_front);
            fitv["armhole_back"] = json!(info.tee.armhole_back);
            fitv["cap_height"] = json!(info.tee.cap_height);
            fitv["neckline"] = json!(info.neckline);
            fitv["front_edge"] = json!(info.front_edge);
            fitv["band_length"] = json!(info.band_length);
            if info.neck_band_length > 0.0 {
                fitv["neck_band_length"] = json!(info.neck_band_length);
            }
            if info.neck_rib_length > 0.0 {
                fitv["neck_rib_length"] = json!(info.neck_rib_length);
            }
            fitv["hem_around"] = json!(info.hem_around);
            fitv["hem_rib_length"] = json!(info.hem_rib_length);
            fitv["cuff_rib_length"] = json!(info.cuff_rib_length);
            fitv["band_buttons"] = json!(info.buttons);
            fitv["button_pitch"] = json!(info.button_pitch);
            fitv["button_diameter"] = json!(info.button_diameter);
            if info.pocket_width > 0.0 {
                fitv["pocket_width"] = json!(info.pocket_width);
                fitv["pocket_depth"] = json!(info.pocket_depth);
            }
            // ラグラン袖（仮の決め D-21）: ラグラン線の長さと裄丈（ふつうの袖では出さない）
            if info.raglan_front > 0.0 {
                fitv["raglan_front"] = json!(info.raglan_front);
                fitv["raglan_sleeve_front"] = json!(info.raglan_sleeve_front);
                fitv["raglan_back"] = json!(info.raglan_back);
                fitv["raglan_sleeve_back"] = json!(info.raglan_sleeve_back);
                fitv["yuki"] = json!(info.yuki);
            }
            (ps, cardigan::warnings_cardigan(&m, &o))
        }
        // ジョガーパンツ（仮の決め G-01〜G-24）: パンツのゴム入りウエストの形に、裾のリブ（裾のリブなしでは折り代）・二つ折りのウエストベルト（前・後ろ）を足す
        "jogger" => {
            use pattern_core::jogger;
            let mut m = jogger::default_measurements();
            // ウエストのゆとり・裾の折り代の欄はない（送られても読まない）
            read_into(
                values,
                m.fields_mut()
                    .into_iter()
                    .filter(|(k, _)| !jogger::unused_field(k)),
            );
            let mut o = jogger::JoggerOptions::default();
            read_into(values, o.fields_mut());
            let (mut ps, info) = jogger::jogger_pieces(&m, &o)?;
            fitv["waist_opening"] = json!(info.opening);
            fitv["waistband_length"] = json!(info.waistband_length);
            fitv["waistband_front"] = json!(info.waistband_front);
            fitv["waistband_back"] = json!(info.waistband_back);
            fitv["elastic_length"] = json!(info.elastic_length);
            // 裾のリブなし（仮の決め G-18）では裾のリブの長さを出さない
            if info.cuff_length > 0.0 {
                fitv["ankle_rib_length"] = json!(info.cuff_length);
            }
            fitv["knee_around"] = json!(info.knee);
            if info.cord_length > 0.0 {
                fitv["cord_length"] = json!(info.cord_length);
            }
            // 脇ポケット（縫い目）: パンツと同じ、前後の脇の上から口の両端の合印（袋布はあとで足す）
            let (mut spk, mut sp, mut bp) = (0.0, 0.0, 0.0);
            read_into(
                values,
                [
                    ("seam_pocket", &mut spk),
                    ("side_pocket", &mut sp),
                    ("back_pocket", &mut bp),
                ],
            );
            if spk >= 0.5 {
                if sp >= 0.5 {
                    return Err(fail(
                        "seam_pocket",
                        "脇ポケット（縫い目）と脇ポケット（斜めの口）は同時に使えません",
                    ));
                }
                let bad = || {
                    fail(
                        "seam_pocket",
                        "パンツの脇が短いので脇ポケットを付けられません",
                    )
                };
                for p in ps.iter_mut().take(2) {
                    let mut line = p
                        .paths
                        .iter()
                        .filter(|q| q.role == Role::Stitch)
                        .nth(1)
                        .map(|q| geom::sample(q, geom::PER))
                        .ok_or_else(bad)?;
                    line.reverse();
                    if !marks_at(p, &line, &[SEAM_POCKET.0, SEAM_POCKET.1]) {
                        return Err(bad());
                    }
                }
            }
            let mut w = jogger::warnings_jogger(&m, &o);
            // 斜めの口の脇ポケット・後ろポケット（仮の決め G-15）: パンツの作りをそのまま使う（子どもの号はヒップに合わせて小さく、B-27・B-32）。
            // 前パンツの裾は折り代の延長がない形。フラップ・丸い底の欄はない（送られても読まない）
            if sp >= 0.5 {
                let (bag, facing) = pattern_core::sidepocket::side_pocket_h(
                    &mut ps[0],
                    (m.hip / 840.0).min(1.0),
                    m.hip_depth - 10.0,
                    !jogger::plain_hem(&o),
                )?;
                place_side_pocket(&mut ps, bag, facing);
            }
            if bp >= 0.5 {
                add_back_pocket(
                    &json!({"back_pocket": 1.0, "hip": m.hip}),
                    m.seam_allowance,
                    &mut ps,
                    &mut w,
                )?;
            }
            (ps, w)
        }
        // サロペットスカート（仮の決め R-01〜R-19）: ギャザースカートの前・後ろに、ベルト・胸当て・肩ひもを足す
        "salopette" => {
            use pattern_core::salopette;
            let mut m = salopette::default_measurements();
            // 段の欄はない（送られても読まない）
            read_into(
                values,
                m.fields_mut()
                    .into_iter()
                    .filter(|(k, _)| !salopette::unused_field(k)),
            );
            let mut o = salopette::SalopetteOptions::default();
            read_into(values, o.fields_mut());
            let (mut ps, info) = salopette::salopette_pieces(&m, &o)?;
            fitv["strap_length"] = json!(info.strap_length);
            fitv["button_diameter"] = json!(info.button_diameter);
            fitv["front_belt"] = json!(info.front_belt);
            if info.side_opening > 0.0 {
                // 左脇あきの長さ（仮の決め R-19）
                fitv["side_opening"] = json!(info.side_opening);
            }
            if info.opening > 0.0 {
                fitv["waist_opening"] = json!(info.opening);
                fitv["back_belt"] = json!(info.back_belt);
                fitv["elastic_length"] = json!(info.elastic_length);
            }
            // 脇ポケット（縫い目）: ギャザースカートと同じ。後ろゴムは両脇、左脇あきは右脇だけ
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                if m.length < SEAM_POCKET.1 + 40.0 {
                    return Err(fail(
                        "seam_pocket",
                        "スカートが短いので脇ポケットを付けられません（22 cm 以上必要です）",
                    ));
                }
                let both = !salopette::has_back_bib(&o);
                for (name, left, right) in [("FrontTier1", true, both), ("BackTier1", both, true)] {
                    if let Some(p) = ps.iter_mut().find(|p| p.name == name) {
                        rect_pocket_marks(p, left, right);
                    }
                }
            }
            (ps, salopette::warnings_salopette(&m, &o))
        }
        // 巻きスカート（仮の決め A-01〜A-21）: A ラインの前・後ろを作り替え、ベルトとひも（かボタンの印）を足す
        "wrap" => {
            use pattern_core::wrap;
            let mut m = SkirtMeasurements::default();
            read_into(values, m.fields_mut());
            let mut o = wrap::WrapOptions::default();
            read_into(values, o.fields_mut());
            let (ps, info) = wrap::wrap_pieces(&m, &o)?;
            fitv["wrap_reach"] = json!(info.reach);
            fitv["waist_seam_front"] = json!(info.front_seam);
            fitv["waist_seam_ext"] = json!(info.ext_seam);
            fitv["waist_seam_back"] = json!(info.back_seam);
            fitv["band_length"] = json!(info.band_length);
            fitv["closed_waist"] = json!(info.closed_waist);
            if info.ties {
                fitv["tie_long"] = json!(info.tie_long);
                fitv["tie_short"] = json!(info.tie_short);
                fitv["tie_width"] = json!(info.tie_width);
            } else {
                fitv["button_diameter"] = json!(info.button_diameter);
            }
            // 新しい欄（A-17〜A-20）の値は、欄を使ったときだけ足す（既定の出力は今までと同じ）
            if o.lap > 0.0 {
                fitv["wrap_ext_darts"] = json!(info.ext_darts);
            }
            if o.round > 0.0 {
                fitv["wrap_round_arc"] = json!(info.round_arc);
                fitv["wrap_round_hem"] = json!(info.round_hem);
                fitv["wrap_round_tape"] =
                    json!(((info.round_arc + wrap::ROUND_TAPE_EXTRA) / 10.0).ceil() * 10.0);
            }
            (ps, wrap::warnings_wrap(&m, &o))
        }
        // キャミソール・スリップドレス（仮の決め U-01〜U-26）
        "camisole" => {
            use pattern_core::camisole;
            let mut m = camisole::CamisoleMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = camisole::camisole_pieces(&m)?;
            fitv["side_front"] = json!(info.side_front);
            fitv["side_back"] = json!(info.side_back);
            fitv["top_front"] = json!(info.top_front);
            fitv["top_back"] = json!(info.top_back);
            fitv["bust_round"] = json!(info.bust_round);
            fitv["hip_round"] = json!(info.hip_round);
            fitv["hem_round"] = json!(info.hem_round);
            fitv["strap_length"] = json!(info.strap_length);
            fitv["strap_width"] = json!(info.strap_width);
            fitv["front_length"] = json!(info.front_length);
            fitv["bust_dart"] = json!(info.dart);
            // 選んだときだけ足す（オフのときの出力は、欄がなかったときと同じ）
            if camisole::is_binding(&m) {
                fitv["tape_neck"] = json!(info.tape_neck);
                fitv["tape_round"] = json!(info.tape_round);
            }
            if camisole::is_adjuster(&m) {
                fitv["adjuster_size"] = json!(info.adjuster_size);
                fitv["strap_run"] = json!(info.strap_run);
                fitv["strap_loop"] = json!(info.strap_loop);
                fitv["strap_adjust"] = json!(camisole::ADJUST_RANGE);
            }
            (ps, camisole::warnings_camisole(&m))
        }
        // フレンチスリーブのトップス・チュニック（仮の決め F-01〜F-20）
        "french" => {
            use pattern_core::french;
            let mut m = french::FrenchMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = french::french_pieces(&m)?;
            fitv["side_seam"] = json!(info.side);
            fitv["shoulder_seam"] = json!(info.shoulder);
            fitv["neck_front"] = json!(info.neck_front);
            fitv["neck_back"] = json!(info.neck_back);
            fitv["head_opening"] = json!(info.opening);
            fitv["head_need"] = json!(m.head + french::HEAD_EASE);
            fitv["armhole_round"] = json!(info.armhole_round);
            fitv["bust_round"] = json!(info.bust_round);
            fitv["hip_round"] = json!(info.hip_round);
            fitv["hem_round"] = json!(info.hem_round);
            fitv["back_neck_length"] = json!(info.back_length);
            fitv["nape_length"] = json!(info.nape_length);
            fitv["sleeve_reach"] = json!(info.reach);
            if info.slit > 0.0 {
                fitv["back_slit"] = json!(info.slit);
            }
            (ps, french::warnings_french(&m))
        }
        // エプロン（仮の決め E-01〜E-20）
        "apron" => {
            use pattern_core::apron;
            let mut m = apron::ApronMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = apron::apron_pieces(&m)?;
            fitv["apron_kind"] = json!(if apron::is_waist(&m) {
                "waist"
            } else if apron::is_cross(&m) {
                "cross"
            } else {
                "tie"
            });
            fitv["apron_width"] = json!(info.width);
            fitv["apron_length"] = json!(info.length);
            fitv["apron_total"] = json!(info.bib + info.length);
            fitv["back_open"] = json!(info.back_open);
            fitv["strap_width"] = json!(info.strap_width);
            for (k, x) in [
                ("strap_length", info.strap_length),
                ("neck_length", info.neck_length),
                ("tie_length", info.tie_length),
                ("belt_length", info.belt_length),
                ("apron_armhole", info.armhole),
                ("head_opening", info.head_opening),
                ("head_need", info.head_need),
            ] {
                if x > 0.0 {
                    fitv[k] = json!(x);
                }
            }
            if info.pocket.0 > 0.0 {
                fitv["apron_pocket"] = json!([info.pocket.0, info.pocket.1, info.pocket.2]);
            }
            (ps, apron::warnings_apron(&m))
        }
        // スモック（仮の決め X-01〜X-20）
        "smock" => {
            use pattern_core::smock;
            let mut m = smock::SmockMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = smock::smock_pieces(&m)?;
            for (k, x) in [
                ("smock_raglan", info.raglan),
                ("side_seam", info.side),
                ("smock_underarm", info.underarm),
                ("neck_round", info.neck_round),
                ("head_need", info.head_need),
                ("neck_elastic", info.neck_elastic),
                ("neck_tape", info.tape),
                ("bust_round", info.bust_round),
                ("hem_round", info.hem_round),
                ("smock_back", info.back_length),
                ("smock_sleeve", info.sleeve),
                ("sleeve_width", info.sleeve_width),
                ("smock_cuff", info.cuff),
            ] {
                fitv[k] = json!(x);
            }
            if info.hip_round > 0.0 {
                fitv["hip_round"] = json!(info.hip_round);
            }
            if info.cuff_elastic > 0.0 {
                fitv["cuff_elastic"] = json!(info.cuff_elastic);
            }
            if info.pocket.0 > 0.0 {
                fitv["smock_pocket"] = json!([info.pocket.0, info.pocket.1, info.pocket.2]);
            }
            (ps, smock::warnings_smock(&m))
        }
        // レギンス・スパッツ（仮の決め Y-01〜Y-20）
        "leggings" => {
            use pattern_core::leggings;
            let mut m = leggings::LeggingsMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = leggings::leggings_pieces(&m)?;
            for (k, x) in [
                ("hip_round", info.hip_round),
                ("leggings_thigh", info.thigh),
                ("leggings_hem", info.hem),
                ("waist_edge", info.waist_edge),
                ("waist_elastic", info.elastic),
                ("leggings_casing", info.casing),
                ("inseam", info.inseam),
                ("crotch_front", info.crotch_front),
                ("crotch_back", info.crotch_back),
                ("leggings_length", info.length),
                ("leggings_leg", info.leg),
                ("pull_waist", info.pull_waist),
                ("pull_hem", info.pull_hem),
            ] {
                fitv[k] = json!(x);
            }
            if info.knee > 0.0 {
                fitv["leggings_knee"] = json!(info.knee);
            }
            (ps, leggings::warnings_leggings(&m))
        }
        // 帽子（仮の決め Z-01〜Z-20）
        "hat" => {
            use pattern_core::hat;
            let mut m = hat::HatMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = hat::hat_pieces(&m)?;
            for (k, x) in [
                ("head_line", info.head_line),
                ("hat_top_round", info.top_round),
                ("hat_top_len", info.top_len),
                ("hat_top_wid", info.top_wid),
                ("hat_top_edge", info.top_edge),
                ("hat_side_top", info.side_top),
                ("hat_side_bottom", info.side_bottom),
                ("hat_brim_inner", info.brim_inner),
                ("hat_brim_outer", info.brim_outer),
                ("hat_depth", info.depth),
                ("hat_span", info.span),
                ("hat_height", m.height),
                ("hat_brim", m.brim),
            ] {
                fitv[k] = json!(x);
            }
            (ps, hat::warnings_hat(&m))
        }
        // かぼちゃパンツ・ブルマ（仮の決め BL-01〜BL-20）
        "bloomers" => {
            use pattern_core::bloomers;
            let mut m = bloomers::BloomersMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = bloomers::bloomers_pieces(&m)?;
            for (k, x) in [
                ("hip_round", info.hip_round),
                ("bloomers_thigh", info.thigh),
                ("bloomers_hem", info.hem),
                ("waist_edge", info.waist_edge),
                ("waist_elastic", info.elastic),
                ("bloomers_casing", info.casing),
                ("bloomers_leg_elastic", info.leg_elastic),
                ("bloomers_hem_fold", info.hem_fold),
                ("inseam", info.inseam),
                ("crotch_front", info.crotch_front),
                ("crotch_back", info.crotch_back),
                ("bloomers_depth", info.rise),
                ("bloomers_side", info.side),
            ] {
                fitv[k] = json!(x);
            }
            (ps, bloomers::warnings_bloomers(&m))
        }
        // スタイ・よだれかけ（仮の決め ST-01〜ST-20）
        "stai" => {
            use pattern_core::stai;
            let mut m = stai::StaiMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = stai::stai_pieces(&m)?;
            let (lo, hi) = stai::width_range(&m);
            for (k, x) in [
                ("stai_neck_round", info.neck_round),
                ("stai_neck_edge", info.neck_edge),
                ("stai_tab_extra", info.tab_extra),
                ("stai_neck_dia", info.neck_dia),
                ("stai_outer", info.outer_edge),
                ("stai_wid", info.width),
                ("stai_hgt", info.height),
                ("stai_length", info.length),
                ("stai_strap", info.strap),
                ("stai_gap", info.gap),
                ("stai_tape", info.tape),
                ("stai_width_min", lo),
                ("stai_width_max", hi),
            ] {
                fitv[k] = json!(x);
            }
            (ps, stai::warnings_stai(&m))
        }
        // 6 枚はぎの帽子・チューリップハット（仮の決め TH-01〜TH-20）
        "tulip" => {
            use pattern_core::tulip;
            let mut m = tulip::TulipMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = tulip::tulip_pieces(&m)?;
            for (k, x) in [
                ("head_line", info.head_line),
                ("tulip_panel", info.panel_width),
                ("tulip_hem", info.hem_round),
                ("tulip_hem_width", info.hem_width),
                ("tulip_sag", info.sag),
                ("tulip_seam", info.seam),
                ("tulip_length", info.length),
                ("tulip_tip", info.tip),
                ("tulip_tip_total", info.tip_total),
                ("tulip_dome", info.dome),
                ("tulip_straight", info.straight),
                ("tulip_span", info.span),
                ("tulip_drop", info.drop),
                ("tulip_crown", m.crown),
                ("tulip_brim", m.brim),
                ("tulip_panels", tulip::PANELS as f64),
            ] {
                fitv[k] = json!(x);
            }
            (ps, tulip::warnings_tulip(&m))
        }
        // ベビーベスト（仮の決め BV-01〜BV-20）
        "babyvest" => {
            use pattern_core::babyvest;
            let mut m = babyvest::BabyVestMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = babyvest::babyvest_pieces(&m)?;
            for (k, x) in [
                ("bvest_chest", info.chest),
                ("bvest_width", info.width),
                ("bvest_length", info.length),
                ("bvest_shoulder_seam", info.shoulder_seam),
                ("bvest_shoulder", info.shoulder),
                ("bvest_side", info.side),
                ("bvest_back_armhole", info.back_armhole),
                ("bvest_front_armhole", info.front_armhole),
                ("bvest_armhole_round", info.armhole_round),
                ("bvest_neck_width", info.neck_width),
                ("bvest_neck_round", info.neck_round),
                ("bvest_front_drop", info.front_drop),
                ("bvest_front_edge", info.front_edge),
                ("bvest_hem", info.hem_round),
            ] {
                fitv[k] = json!(x);
            }
            (ps, babyvest::warnings_babyvest(&m))
        }
        // ベビーの帽子（仮の決め BH-01〜BH-20）: 形はチューリップハットのパネルの式
        "babyhat" => {
            use pattern_core::babyhat;
            let mut m = babyhat::BabyHatMeasurements::default();
            read_into(values, m.fields_mut());
            let (ps, info) = babyhat::babyhat_pieces(&m)?;
            for (k, x) in [
                ("head_line", info.head_line),
                ("bhat_panel", info.panel_width),
                ("bhat_hem", info.hem_round),
                ("bhat_hem_width", info.hem_width),
                ("bhat_sag", info.sag),
                ("bhat_seam", info.seam),
                ("bhat_length", info.length),
                ("bhat_tip", info.tip),
                ("bhat_tip_total", info.tip_total),
                ("bhat_dome", info.dome),
                ("bhat_straight", info.straight),
                ("bhat_span", info.span),
                ("bhat_drop", info.drop),
                ("bhat_crown", m.crown),
                ("bhat_brim", m.brim),
                ("bhat_panels", babyhat::PANELS as f64),
            ] {
                fitv[k] = json!(x);
            }
            (ps, babyhat::warnings_babyhat(&m))
        }
        _ => return Err(fail("garment", format!("知らないアイテムです: {id}"))),
    };
    let seam = values
        .get("seam_allowance")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    let (pieces, warns) = {
        let (mut pieces, mut warns) = (pieces, warns);
        if ["flare", "gather", "pleat"].contains(&id) {
            even_belt_loops(values, seam, &mut pieces)?;
        }
        if id == "dress" {
            let mut s = DressSkirt::default();
            read_into(
                values,
                [
                    ("skirt_length", &mut s.length),
                    ("skirt_gather", &mut s.gather),
                    ("skirt_hem", &mut s.hem),
                    ("skirt_flare", &mut s.flare),
                ],
            );
            let (fh, bh) = waist_seams(&pieces)?;
            // 身頃のウエストに、スカートの上端の合印に合う合印（前は 1/2、後ろは 1/4・1/2・3/4）
            // 前あき（B-40）: 前身頃の縫い目は脇から前端まで。持ち出しを除いた幅のまん中（前中心には身頃の合印がある）
            let mut front_ext = 0.0;
            read_into(values, [("front_extension", &mut front_ext)]);
            let front_mid = if front_ext > 0.0 && fh > front_ext {
                [0.5 * (fh - front_ext) / fh]
            } else {
                [0.5]
            };
            for (name, fr) in [
                ("FrontBodice", &front_mid[..]),
                ("BackBodice", &[0.25, 0.5, 0.75][..]),
            ] {
                if let Some(p) = pieces.iter_mut().find(|p| p.name == name) {
                    waist_notches(p, fr);
                }
            }
            fitv["waist_seam_front"] = json!(fh);
            fitv["waist_seam_back"] = json!(bh);
            let low = pieces
                .iter()
                .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                .map(|q| q.1)
                .fold(0.0, f64::min);
            // 前あき（仮の決め B-37〜B-41）: 持ち出しが 0 でなければ、前スカートを前端までの半分にして、ボタンを裾の手前まで続ける
            let mut ext = 0.0;
            read_into(values, [("front_extension", &mut ext)]);
            let open = ext > 0.0;
            let mut lining = 0.0;
            read_into(values, [("lining", &mut lining)]);
            let mut sk = if open {
                if lining >= 0.5 {
                    return Err(fail(
                        "lining",
                        "前あきのワンピースには、まだスカートの裏地を付けられません（裏地か前あきのどちらかをやめてください）",
                    ));
                }
                let mut nb = DRESS_BUTTONS;
                read_into(values, [("buttons", &mut nb)]);
                // シャツカラー（B-43）: 台衿のボタンから同じ間隔にするので、台衿の高さを渡す
                let stand = (fitv["dress_collar"] == "shirt").then(|| {
                    let mut h = ShirtCollarOptions::default().stand_height;
                    read_into(values, [("stand_height", &mut h)]);
                    h
                });
                let op = dress_front_opening(&mut pieces, ext, nb, fh, s.length, stand)?;
                fitv["dress_button_pitch"] = json!(op.0.pitch);
                fitv["dress_buttons"] = json!([op.1, op.2]);
                fitv["dress_ext"] = json!(ext);
                dress_skirts_open(&s, seam, fh, bh, low - 2.0 * seam - 150.0, &op.0)?
            } else {
                dress_skirts(&s, seam, fh, bh, low - 2.0 * seam - 150.0)?
            };
            if lining >= 0.5 {
                // 裏地は表のスカートの右に並べる（身頃のウエストの縫い目に、表スカートと重ねて縫う）
                let mut ls = dress_linings(&s, seam, fh, bh, low - 2.0 * seam - 150.0);
                let right = sk
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MIN, f64::max);
                let left = ls
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.0)
                    .fold(f64::MAX, f64::min);
                let dx = right + 2.0 * seam + 150.0 - left;
                for l in &mut ls {
                    shift_x(l, dx);
                }
                sk.extend(ls);
            }
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                // 後ろ中心にファスナーがあるので左右の脇とも使える。前は両端、後ろは右端（左は後ろ中心）
                // 前あき（B-37）の前スカートの半分は右端（脇）だけ。スカートの見返しには付けない
                for p in sk.iter_mut().filter(|p| p.name != "DressSkirtFacing") {
                    let both = p.name == "DressFrontSkirt" || p.name == "DressFrontLining";
                    if !side_pocket_marks(p, both) {
                        return Err(fail(
                            if p.name.ends_with("Lining") {
                                "lining"
                            } else {
                                "seam_pocket"
                            },
                            "スカートが短いので脇ポケットを付けられません（22 cm 以上必要です）",
                        ));
                    }
                }
            }
            if open {
                if ext + (fh - ext) * s.gather + s.flare > 1080.0 {
                    warns.push(fail(
                        "skirt_gather",
                        "前スカートの幅（裾の広がりを含む）が 108 cm（110 cm 幅の布の使える幅）を超えます。ギャザー分量か広がりを小さくしてください",
                    ));
                }
            } else if 2.0 * fh * s.gather + 2.0 * s.flare > 1080.0 {
                warns.push(fail(
                    "skirt_gather",
                    "前スカートの幅（裾の広がりを含む）が 108 cm（110 cm 幅の布の使える幅）を超えます。ギャザー分量か広がりを小さくするか、前中心で切ってください",
                ));
            }
            pieces.extend(sk);
            // 共布ベルト: 出来上がり幅 4 cm（布 8 cm を二つ折り）、全長 ウエスト + 結んだ先 × 2 + 結び目 10 cm を
            // 後ろ中心ではぐ半分ずつの 2 枚（結んだ先 55 cm で以前のウエスト + 120 cm と同じ）
            let (mut sash, mut tail) = (0.0, SASH_TAIL);
            read_into(values, [("sash", &mut sash), ("sash_tail", &mut tail)]);
            if sash >= 0.5 {
                if !(SASH_TAIL_RANGE.0..=SASH_TAIL_RANGE.1).contains(&tail) {
                    return Err(fail(
                        "sash_tail",
                        format!(
                            "共布ベルトの結んだ先の長さは {:.0}〜{:.0} cm にしてください",
                            SASH_TAIL_RANGE.0 / 10.0,
                            SASH_TAIL_RANGE.1 / 10.0
                        ),
                    ));
                }
                let mut bm = BodiceMeasurements::default();
                read_into(values, bm.fields_mut());
                let low = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.1)
                    .fold(0.0, f64::min);
                let h = 80.0;
                let mut sp = waistband_piece(
                    Expr::mm((bm.waist + 2.0 * tail + 100.0) / 2.0),
                    Expr::mm(h),
                    Expr::mm(low - 2.0 * seam - 150.0 - h),
                );
                sp.name = "Sash".into();
                for lb in &mut sp.labels {
                    lb.text_en = "SASH (CUT 2)".into();
                    lb.text_ja = "共布ベルト（2 枚、後ろ中心ではぐ・中表に二つ折り）".into();
                }
                pieces.push(sp);
            }
        }
        if POCKET_ITEMS.contains(&id) {
            add_pockets(id, values, seam, &mut pieces, &mut warns)?;
        }
        if BODICE_ITEMS.contains(&id) {
            add_chest_pocket(id, values, seam, &mut pieces, &mut warns)?;
        }
        if is_vest(id) {
            add_vest_welts(values, seam, &mut pieces, &mut warns)?;
            add_vest_belt(values, seam, &mut pieces, &mut warns)?;
        }
        if id == "bodice" || id == "bodice_sleeve" {
            add_back_opening(id, values, &mut pieces)?;
        }
        if id == "pants" {
            add_back_pocket(values, seam, &mut pieces, &mut warns)?;
            add_fly(values, &mut pieces)?;
            let mut kl = 0.0;
            read_into(values, [("knee_lining", &mut kl)]);
            if kl >= 0.5 {
                let mut m = PantsMeasurements::default();
                read_into(values, m.fields_mut());
                // 膝の線は pants.rs と同じ 0.55 × 股下の高さ（裾が y = 0）。膝裏はその 10 cm 下まで
                let inseam = m.length - m.crotch_depth - m.crotch_ease;
                if inseam < 300.0 {
                    return Err(fail(
                        "knee_lining",
                        "膝裏は股下 30 cm 以上の長い丈のときだけ作れます",
                    ));
                }
                let yk = 0.55 * inseam;
                let lin = knee_lining(&pieces, yk - 100.0, seam)?;
                pieces.push(lin);
            }
            let mut tu = 0.0;
            read_into(values, [("turn_up", &mut tu)]);
            if tu > 0.0 {
                for name in ["FrontPants", "BackPants"] {
                    if let Some(i) = pieces.iter().position(|p| p.name == name) {
                        turn_up_folds(&mut pieces[i..=i], tu);
                    }
                }
                warns.push(fail(
                    "hem_allowance",
                    "ダブル裾のときは「裾の折り代」を使いません（ダブル裾の幅 × 2 ＋ 3 cm）",
                ));
            }
        }
        if [
            "tight",
            "aline",
            "gather",
            "dress",
            "pants",
            "flare",
            "pleat",
            "jogger",
            "salopette",
            "wrap",
        ]
        .contains(&id)
        {
            let mut sp = 0.0;
            read_into(values, [("seam_pocket", &mut sp)]);
            if sp >= 0.5 {
                // 袋布はすべてのパーツ（貼りポケットを含む）の下に置く
                let low = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.1)
                    .fold(0.0, f64::min);
                let mut bag = seam_pocket_bag(seam, low - 2.0 * seam - 150.0 - 20.0);
                let back_bib = values
                    .get("back_bib")
                    .and_then(Value::as_f64)
                    .is_some_and(|x| x >= 0.5);
                if id == "flare"
                    || id == "pleat"
                    || (id == "gather" && !elastic_on(values))
                    || (id == "salopette" && back_bib)
                {
                    // フレア・プリーツ・ゴムなしのギャザーは右脇だけなので 1 組（2 枚）
                    bag.name = "SeamPocketBagOne".into();
                    for l in &mut bag.labels {
                        l.text_ja = "袋布（右脇のみ、左が脇の縫い目）".into();
                    }
                }
                pieces.push(bag);
            }
        }
        // 貼りポケットの底を丸く（前・後ろ・胸のポケット、フラップはそのまま）
        let mut rd = 0.0;
        read_into(values, [("pocket_round", &mut rd)]);
        if rd >= 0.5 && id != "jogger" {
            for p in pieces
                .iter_mut()
                .filter(|p| ["Pocket", "BackPocket", "ChestPocket"].contains(&p.name.as_str()))
            {
                round_bottom(p, ROUND_R);
            }
        }
        // シャツの後ろヨーク: 袖・袖ぐりの合印・衿を合わせたあとで、後ろ身頃を上下に分ける（ヨークは上へずらす）
        if id == "bodice_sleeve_shirt" {
            let mut depth = 0.0;
            read_into(values, [("shirt_yoke", &mut depth)]);
            if depth != 0.0 {
                let i = pieces
                    .iter()
                    .position(|p| p.name == "BackBodice")
                    .ok_or_else(|| fail("shirt_yoke", "後ろ身頃がありません"))?;
                let (yoke, low) = pattern_core::shirtyoke::split_shirt_yoke(
                    &pieces[i],
                    depth,
                    2.0 * seam + 40.0,
                )?;
                pieces[i] = low;
                pieces.insert(i + 1, yoke);
            }
            let mut fy = 0.0;
            read_into(values, [("front_yoke", &mut fy)]);
            if fy != 0.0 {
                if depth == 0.0 {
                    return Err(fail(
                        "front_yoke",
                        "前ヨークは後ろヨークと一緒に使ってください（「後ろヨークの深さ」を入れてください）",
                    ));
                }
                if pieces
                    .iter()
                    .any(|p| p.name == "FrontBodiceLining" || p.name == "BackFacing")
                {
                    return Err(fail(
                        "front_yoke",
                        "前ヨークは裏地・後ろ見返しと同時に使えません",
                    ));
                }
                let mut front = pieces
                    .iter()
                    .find(|p| p.name == "FrontBodice")
                    .cloned()
                    .ok_or_else(|| fail("front_yoke", "前身頃がありません"))?;
                let mut yoke = pieces
                    .iter()
                    .find(|p| p.name == "ShirtYoke")
                    .cloned()
                    .ok_or_else(|| fail("front_yoke", "ヨークがありません"))?;
                let mut facings: Vec<Piece> = pieces
                    .iter()
                    .filter(|p| p.name.starts_with("FrontFacing"))
                    .cloned()
                    .collect();
                {
                    let mut refs: Vec<&mut Piece> = facings.iter_mut().collect();
                    pattern_core::shirtyoke::add_front_yoke(&mut front, &mut yoke, &mut refs, fy)?;
                }
                for p in pieces.iter_mut() {
                    if p.name == "FrontBodice" {
                        *p = front.clone();
                    } else if p.name == "ShirtYoke" {
                        *p = yoke.clone();
                    } else if let Some(f) = facings.iter().find(|f| f.name == p.name) {
                        *p = f.clone();
                    }
                }
            }
            let mut pleat = 0.0;
            read_into(values, [("back_pleat", &mut pleat)]);
            if pleat != 0.0 {
                if depth == 0.0 {
                    return Err(fail(
                        "back_pleat",
                        "後ろのひだは後ろヨークと一緒に使ってください（ヨーク線でたたみます）",
                    ));
                }
                let mut pep = 0.0;
                read_into(values, [("peplum", &mut pep)]);
                if pep != 0.0 {
                    return Err(fail("back_pleat", "後ろのひだはペプラムと同時に使えません"));
                }
                let mut fold = 0.0;
                read_into(values, [("back_fold", &mut fold)]);
                if let Some(p) = pieces.iter_mut().find(|p| p.name == "BackBodice") {
                    pattern_core::shirtyoke::add_back_pleat_fold(p, pleat, fold >= 0.5)?;
                }
            }
            // 後ろを輪で裁つ（ヨークがあるときだけ）: 下の後ろ身頃とヨークのラベルに印
            let mut fold = 0.0;
            read_into(values, [("back_fold", &mut fold)]);
            if fold >= 0.5 {
                if depth == 0.0 {
                    return Err(fail(
                        "back_fold",
                        "後ろを輪で裁つのは後ろヨークがあるときだけです",
                    ));
                }
                for p in pieces
                    .iter_mut()
                    .filter(|p| p.name == "BackBodice" || p.name == "ShirtYoke")
                {
                    pattern_core::shirtyoke::mark_fold(p);
                }
            }
            // 裾のカーブ（ひだ・輪・前ヨークのあと）: 腰丈の身頃だけ
            let (mut tail, mut below) = (0.0, 0.0);
            read_into(
                values,
                [("shirttail", &mut tail), ("below_waist", &mut below)],
            );
            if tail != 0.0 {
                if below == 0.0 {
                    return Err(fail(
                        "shirttail",
                        "裾のカーブは「ウエストから下の丈」を入れた身頃だけに付けられます",
                    ));
                }
                if pieces.iter().any(|p| {
                    p.name.ends_with("Lining")
                        || p.name == "BackFacing"
                        || p.name.starts_with("Peplum")
                }) {
                    return Err(fail(
                        "shirttail",
                        "裾のカーブは裏地・後ろ見返し・ペプラムと同時に使えません",
                    ));
                }
                let flat = pieces
                    .iter()
                    .filter(|p| p.name.starts_with("FrontFacing"))
                    .flat_map(|p| p.paths.iter().filter(|q| q.role == Role::Stitch))
                    .flat_map(pattern_core::geom::control_points)
                    .map(|q| q.0)
                    .fold(0.0, f64::max);
                for p in pieces.iter_mut() {
                    let si = match p.name.as_str() {
                        "FrontBodice" => 4,
                        "BackBodice" => {
                            if depth != 0.0 {
                                3
                            } else {
                                4
                            }
                        }
                        _ => continue,
                    };
                    let fl = if p.name == "FrontBodice" { flat } else { 0.0 };
                    pattern_core::shirtyoke::add_shirttail(p, si, tail, fl)?;
                }
            }
            // 脇スリット（仮の決め B-49）: シャツワンピースにしたときだけ。裾のカーブとは一緒に使えない
            let (mut slit, mut sd) = (0.0, 0.0);
            read_into(
                values,
                [("shirt_side_slit", &mut slit), ("shirt_dress", &mut sd)],
            );
            if slit != 0.0 {
                if sd < 0.5 {
                    return Err(fail(
                        "shirt_side_slit",
                        "脇スリットは「シャツワンピースにする」を入れたときに使えます",
                    ));
                }
                if tail != 0.0 {
                    return Err(fail(
                        "shirt_side_slit",
                        "脇スリットと裾のカーブは一緒に使えません（どちらかを 0 にしてください）",
                    ));
                }
                let back_side = if depth != 0.0 { 3 } else { 4 };
                shirt_side_slit(&mut pieces, below, slit, back_side)?;
                // 脇の見返し（幅 + 縫い代）が隣の列にかからないように、コートの脇のスリット（C-25）と同じ決まりでずらす
                spread_columns(&mut pieces, SIDE_SLIT_EXT + seam, back_side);
            }
            // 表前立て（いちばん最後: 前身頃の線は後ろに足す）
            let mut plk = 0.0;
            read_into(values, [("front_placket", &mut plk)]);
            if plk >= 0.5 {
                let fi = pieces.iter().position(|p| p.name == "FrontBodice");
                let gi = pieces.iter().position(|p| p.name == "FrontFacingLong");
                let (Some(fi), Some(gi)) = (fi, gi) else {
                    return Err(fail(
                        "front_placket",
                        "表前立ては前見返し（前あき）があるときだけ付けられます（見返しの幅を入れ、裏地をはずしてください）",
                    ));
                };
                let mut front = pieces[fi].clone();
                let mut facing = pieces[gi].clone();
                let placket =
                    pattern_core::shirtyoke::add_front_placket(&mut front, &mut facing, seam)?;
                pieces[fi] = front;
                pieces[gi] = facing;
                pieces.insert(gi + 1, placket);
            }
        }
        // ペプラム（ワンピース以外の身頃）: 身頃の半身のウエストの長さから作り、すべてのパーツの下に置く
        if BODICE_ITEMS.contains(&id) && id != "dress" && !jacket_like(id) {
            let (mut len, mut sweep, mut below) = (0.0, PEPLUM_SWEEP, 0.0);
            read_into(
                values,
                [
                    ("peplum", &mut len),
                    ("peplum_sweep", &mut sweep),
                    ("below_waist", &mut below),
                ],
            );
            validate_peplum(len, sweep)?;
            if len != 0.0 {
                if below != 0.0 {
                    return Err(fail(
                        "peplum",
                        "ペプラムは「ウエストから下の丈」と同時に使えません（ペプラムはウエスト丈の身頃に付けます）",
                    ));
                }
                let (fh, bh) = waist_seams(&pieces)?;
                let mut ext = ext_default(id);
                read_into(values, [("front_extension", &mut ext)]);
                let low = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.1)
                    .fold(0.0, f64::min);
                pieces.extend(peplum_pieces(
                    len,
                    sweep,
                    fh,
                    bh,
                    ext,
                    low - 2.0 * seam - 150.0,
                )?);
                fitv["peplum_front_waist"] = json!(fh);
                fitv["peplum_back_waist"] = json!(bh);
            }
        }
        // ボウタイ（いちばん最後に、すべてのパーツの下へ）: 衿ぐりの長さは身頃の衿ぐりの線（線 1）の実測
        if id == "bodice" || id == "bodice_sleeve" || id == "dress" {
            let (mut bow, mut bw) = (0.0, pattern_core::shirtyoke::BOW_WIDTH);
            read_into(values, [("bow_tie", &mut bow), ("bow_width", &mut bw)]);
            if bow != 0.0 {
                let neck_len = |n: &str| -> Option<f64> {
                    let p = pieces.iter().find(|p| p.name == n)?;
                    let q = p.paths.iter().filter(|q| q.role == Role::Stitch).nth(1)?;
                    Some(geom::length(&geom::sample(q, geom::PER)))
                };
                let (Some(f), Some(b)) = (neck_len("FrontBodice"), neck_len("BackBodice")) else {
                    return Err(fail("bow_tie", "身頃の衿ぐりが見つかりません"));
                };
                let low = pieces
                    .iter()
                    .flat_map(|p| geom::contour(p, Role::AllowanceBase, geom::PER))
                    .map(|q| q.1)
                    .fold(0.0, f64::min);
                pieces.push(pattern_core::shirtyoke::bow_tie_piece(
                    b,
                    f,
                    bow,
                    bw,
                    0.0,
                    low - 2.0 * seam - 150.0 - 2.0 * bw,
                )?);
                // 頭が通るか（帯は伸びないので、後ろあきがなければ衿ぐり一周と頭まわりの目安を比べる）
                let mut bm = BodiceMeasurements::default();
                read_into(values, bm.fields_mut());
                let mut opening = 0.0;
                read_into(values, [("back_opening", &mut opening)]);
                let head = 400.0 + 0.43 * bm.neck;
                if id != "dress" && opening == 0.0 && 2.0 * (b + f) < head {
                    warns.push(fail(
                        "bow_tie",
                        format!(
                            "衿ぐり一周（{:.0} cm）が頭まわりの目安（{:.0} cm）より小さいので、頭が通りません。後ろあきを付けてください",
                            2.0 * (b + f) / 10.0,
                            head / 10.0
                        ),
                    ));
                }
            }
        }
        // ジャケット・コート（J-66）: 2 枚袖に分けたあとで袖の列が身頃の列に重なるときは、もう一度右へずらす
        // （1 枚袖のときは、分ける前の所でずらしてある）
        if jacket_like(id) && pieces.iter().any(|p| p.name == "UpperSleeve") {
            let dx = clear_right_column(&mut pieces, seam);
            // 柄合わせの基準点（外袖の袖山の頂点の x）も一緒に動かす
            if dx != 0.0
                && let Some(x) = fitv["match"]["UpperSleeve"][0].as_f64()
            {
                fitv["match"]["UpperSleeve"][0] = json!(x + dx);
            }
        }
        // ジャケット・コート以外: パーツが重なるときだけ並びを直す（M-06）
        if !jacket_like(id) {
            tidy_layout(id, &mut pieces, seam);
        }
        (pieces, warns)
    };
    // 柄合わせの袖の基準点（袖下を身頃の脇の上と同じ横の柄に、袖山の頂点を縦の柄に）
    let mut matches = fitv["match"].as_object().cloned().unwrap_or_default();
    if let Some(m) = sleeve_match(&pieces) {
        matches.insert("Sleeve".into(), json!([m.0, m.1]));
    }
    for (k, m) in tee_match(&pieces) {
        matches.insert(k.into(), json!([m.0, m.1]));
    }
    if !matches.is_empty() {
        fitv["match"] = Value::Object(matches);
    }
    Ok(json!({
        "pieces": pieces.iter().map(piece_json).collect::<Vec<_>>(),
        "warnings": warn_json(warns),
        "fit": fitv,
        "seam": seam,
    }))
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Stitch => "Stitch",
        Role::AllowanceBase => "AllowanceBase",
        Role::Dart => "Dart",
        Role::Grain => "Grain",
        Role::Notch => "Notch",
    }
}

fn role_of(s: &str) -> Option<Role> {
    Some(match s {
        "Stitch" => Role::Stitch,
        "AllowanceBase" => Role::AllowanceBase,
        "Dart" => Role::Dart,
        "Grain" => Role::Grain,
        "Notch" => Role::Notch,
        _ => return None,
    })
}

fn pts_json(p: &[P]) -> Value {
    json!(
        p.iter()
            .map(|q| [round4(q.0), round4(q.1)])
            .collect::<Vec<_>>()
    )
}

fn round4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

fn piece_json(p: &Piece) -> Value {
    let paths: Vec<Value> = p
        .paths
        .iter()
        .map(|path| {
            let (kind, closed) = match &path.curve {
                Curve::Polyline { closed, .. } => ("poly", *closed),
                Curve::Spline { .. } => ("spline", false),
            };
            let pts: Vec<Value> = geom::control_points(path)
                .iter()
                .map(|q| json!([q.0, q.1]))
                .collect();
            json!({"role": role_name(path.role), "kind": kind, "closed": closed, "pts": pts})
        })
        .collect();
    let labels: Vec<Value> = p
        .labels
        .iter()
        .map(|l| json!({"at": [l.at.x.value, l.at.y.value], "en": l.text_en, "ja": l.text_ja}))
        .collect();
    json!({"name": p.name, "paths": paths, "labels": labels})
}

fn pt_of(v: &Value) -> Option<P> {
    Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
}

fn pts_of(v: &Value) -> Vec<P> {
    v.as_array()
        .map(|a| a.iter().filter_map(pt_of).collect())
        .unwrap_or_default()
}

fn piece_of(v: &Value) -> Result<Piece, (String, String)> {
    let mut paths = Vec::new();
    for p in v["paths"].as_array().into_iter().flatten() {
        let role = role_of(p["role"].as_str().unwrap_or(""))
            .ok_or_else(|| fail("paths", "線の役割が不明です"))?;
        let pts: Vec<Pt> = pts_of(&p["pts"])
            .into_iter()
            .map(|(x, y)| Pt {
                x: Expr::mm(x),
                y: Expr::mm(y),
            })
            .collect();
        if pts
            .iter()
            .any(|q| !q.x.value.is_finite() || !q.y.value.is_finite())
        {
            return Err(fail("paths", "点の座標が数値ではありません"));
        }
        let curve = if p["kind"] == "spline" {
            Curve::Spline { pts }
        } else {
            Curve::Polyline {
                pts,
                closed: p["closed"].as_bool().unwrap_or(false),
            }
        };
        paths.push(Path { role, curve });
    }
    let labels = v["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let (x, y) = pt_of(&l["at"])?;
            Some(Label {
                at: Pt {
                    x: Expr::mm(x),
                    y: Expr::mm(y),
                },
                text_en: l["en"].as_str().unwrap_or("").into(),
                text_ja: l["ja"].as_str().unwrap_or("").into(),
                height: 8.0,
            })
        })
        .collect();
    Ok(Piece {
        name: v["name"].as_str().unwrap_or("").into(),
        paths,
        labels,
        outside: (0.0, 0.0),
    })
}

/// 仕上がり線のスプラインの長さ（通過点の数ごと）。袖山と袖ぐりなどの確認に使う。
fn stitch_curves(p: &Piece) -> Vec<Value> {
    p.paths
        .iter()
        .filter(|q| q.role == Role::Stitch)
        .map(|q| {
            let n = geom::control_points(q).len();
            let kind = if matches!(q.curve, Curve::Spline { .. }) {
                "spline"
            } else {
                "poly"
            };
            // 選んで測るための区間: スプラインは 1 本、折れ線は辺ごと
            let segs: Vec<Value> = match &q.curve {
                Curve::Spline { .. } => vec![json!({
                    "len": geom::length(&geom::sample(q, 200)),
                    "pts": pts_json(&geom::sample(q, geom::PER)),
                })],
                Curve::Polyline { closed, .. } => {
                    let mut c = geom::control_points(q);
                    if *closed && !c.is_empty() {
                        c.push(c[0]);
                    }
                    c.windows(2)
                        .map(|w| json!({"len": (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1), "pts": pts_json(w)}))
                        .collect()
                }
            };
            json!({"kind": kind, "n": n, "len": geom::length(&geom::sample(q, 200)), "segs": segs})
        })
        .collect()
}

/// 線の要素 `(パスの番号, 区間の番号, 点列)`。
type Elements = Vec<(usize, usize, Vec<P>)>;
/// 区間 `(ci, si)` ごとの値。
type PerSeg = Vec<((usize, usize), f64)>;
/// 辺の縫い代の指定 `(ci, si, mm)`。
type Spec = (usize, usize, f64);

/// 辺ごとの縫い代の指定 `seam_edges[部品名] = [[ci, si, mm], ...]`。
fn seam_specs(v: &Value, name: &str) -> Result<Vec<Spec>, (String, String)> {
    let mut out = Vec::new();
    for e in v["seam_edges"][name].as_array().into_iter().flatten() {
        let (ci, si, mm) = (e[0].as_u64(), e[1].as_u64(), e[2].as_f64());
        match (ci, si, mm) {
            (Some(ci), Some(si), Some(mm)) if mm.is_finite() && (0.0..=60.0).contains(&mm) => {
                out.push((ci as usize, si as usize, mm))
            }
            _ => return Err(fail("seam_edge", "辺の縫い代は 0〜6 cm にしてください")),
        }
    }
    Ok(out)
}

/// 縫い代の元線の各要素を、向きがほぼ平行でいちばん近い仕上がり線の区間に割り当てる。`(区間の番号, 距離 e)`。
fn assign_edges(p: &Piece) -> (Elements, Vec<(usize, f64)>) {
    let segs = geom::elements(p, Role::Stitch, geom::PER);
    let base = geom::elements(p, Role::AllowanceBase, geom::PER);
    let pick = base
        .iter()
        .map(|(_, _, pts)| {
            let k = pts.len() / 2;
            let (m, dir) = if pts.len() == 2 {
                (
                    ((pts[0].0 + pts[1].0) / 2.0, (pts[0].1 + pts[1].1) / 2.0),
                    (pts[1].0 - pts[0].0, pts[1].1 - pts[0].1),
                )
            } else {
                (
                    pts[k],
                    (pts[k + 1].0 - pts[k - 1].0, pts[k + 1].1 - pts[k - 1].1),
                )
            };
            let dl = dir.0.hypot(dir.1).max(1e-12);
            let dir = (dir.0 / dl, dir.1 / dl);
            let mut best: Option<(bool, f64, usize)> = None;
            for (j, (_, _, sp)) in segs.iter().enumerate() {
                let (dist, sd) = geom::nearest_on(sp, m);
                let par = (dir.0 * sd.0 + dir.1 * sd.1).abs() > 0.866;
                let better = match best {
                    None => true,
                    Some((bp, bd, _)) => (par && !bp) || (par == bp && dist < bd - 1e-6),
                };
                if better {
                    best = Some((par, dist, j));
                }
            }
            // 仕上がり線と端を共有する元線（裾の下で脇の線を折り返した辺など、B-31）は、その辺そのものから
            // 縫い代の幅だけずらす（中点と仕上がり線の距離を引かない）
            let touches = |j: usize| {
                let sp = &segs[j].2;
                let ends = [sp[0], sp[sp.len() - 1]];
                [pts[0], pts[pts.len() - 1]]
                    .iter()
                    .any(|a| ends.iter().any(|b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6))
            };
            best.map_or((0, 0.0), |(_, d, j)| (j, if touches(j) { 0.0 } else { d }))
        })
        .collect();
    let pick = keep_fold_backs(&segs, &base, pick);
    (segs, pick)
}

/// 縫い代の元線だけにある折り返し（コートの脇のスリットの見返し、仮の決め C-26）: 元線の折れ線が、まっすぐな
/// 仕上がり線の辺に重なって進んだあと、その辺の直線を離れて同じ直線へ戻るまでの辺は、その仕上がり線の辺のもの
/// （距離 0）として扱う。辺ごとの縫い代は、見返しの形を保ったまま、まわりの縫い代の幅だけを変える
/// （そうしないと、脇の縫い代を変えたときに見返しが消える）。
/// 離れている間の辺がどれも仕上がり線に重ならないときだけ（仕上がり線と同じ形の元線では何もしない）。
fn keep_fold_backs(
    segs: &Elements,
    base: &Elements,
    mut pick: Vec<(usize, f64)>,
) -> Vec<(usize, f64)> {
    const EPS: f64 = 1e-6;
    let mut a = 0;
    while a < base.len() {
        let (path, _, pts) = &base[a];
        let (j, e) = pick[a];
        let line = &segs[j].2;
        let straight = pts.len() == 2 && line.len() == 2 && e <= EPS;
        let (p0, p1) = (line[0], line[line.len() - 1]);
        let len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
        // 仕上がり線の辺 j の直線からの距離
        let off = |q: P| ((p1.0 - p0.0) * (q.1 - p0.1) - (p1.1 - p0.1) * (q.0 - p0.0)).abs() / len;
        if !straight || len < EPS || off(pts[0]) > EPS || off(pts[1]) > EPS {
            a += 1;
            continue;
        }
        // 同じ折れ線の中で、直線を離れてから戻る所
        let run = |k: usize| base[k].0 == *path && base[k].2.len() == 2 && pick[k].1 > EPS;
        let mut b = a + 1;
        while b < base.len() && run(b) && off(base[b].2[1]) > EPS {
            b += 1;
        }
        if b > a + 1 && b < base.len() && run(b) {
            for p in &mut pick[a + 1..=b] {
                *p = (j, 0.0);
            }
            a = b;
        }
        a += 1;
    }
    pick
}

/// 裁ち線と、仕上がり線の区間ごとの実際の縫い代（`allow[(ci, si)]`）。
fn cut_line(p: &Piece, seam: f64, specs: &[(usize, usize, f64)]) -> (Vec<P>, PerSeg) {
    let (base, tags) = geom::contour_tagged(p, Role::AllowanceBase, geom::PER);
    if base.len() < 3 {
        return (Vec::new(), Vec::new());
    }
    let (segs, pick) = assign_edges(p);
    let spec_of = |j: usize| {
        let (ci, si, _) = segs[j];
        specs.iter().find(|s| s.0 == ci && s.1 == si).map(|s| s.2)
    };
    // 要素ごとのずらし量
    let d_el: Vec<f64> = pick
        .iter()
        .map(|&(j, e)| spec_of(j).map_or(seam, |mm| mm - e))
        .collect();
    let cut = if specs.is_empty() {
        geom::offset(&base, seam)
    } else {
        let d: Vec<f64> = tags.iter().map(|&t| d_el[t]).collect();
        geom::offset_var(&base, &d)
    };
    // 区間ごとに、割り当てた要素のうちいちばん長いものの縫い代（裾の延長などの短い辺に引っ張られないように）
    let base_el = geom::elements(p, Role::AllowanceBase, geom::PER);
    let mut allow: Vec<((usize, usize), f64, f64)> = Vec::new();
    for (k, &(j, e)) in pick.iter().enumerate() {
        let key = (segs[j].0, segs[j].1);
        let a = e + d_el[k];
        let len = geom::length(&base_el[k].2);
        match allow.iter_mut().find(|x| x.0 == key) {
            Some(x) if len > x.2 => (x.1, x.2) = (a, len),
            Some(_) => {}
            None => allow.push((key, a, len)),
        }
    }
    (cut, allow.into_iter().map(|(k, a, _)| (k, a)).collect())
}

/// `stitch_curves` の各区間に実際の縫い代 `allow` を足す。
fn with_allow(mut curves: Vec<Value>, allow: &PerSeg) -> Vec<Value> {
    for (ci, c) in curves.iter_mut().enumerate() {
        if let Some(segs) = c["segs"].as_array_mut() {
            for (si, s) in segs.iter_mut().enumerate() {
                s["allow"] = allow
                    .iter()
                    .find(|x| x.0 == (ci, si))
                    .map_or(Value::Null, |x| json!(round4(x.1)));
            }
        }
    }
    curves
}

use pattern_core::belt::{belt_loop_strip, rebuild_waistband, waist_seam, waist_seam_at};
/// 通過点から曲線の点列（区間ごとに `per` 分割）。画面で曲線に点を足すときに使う。
use pattern_core::bodice::{
    HIP_DEPTH, armhole_points, bodice_block_opening, flare_rise, hip_out, validate_long,
};
use pattern_core::dress::{
    self, DressSkirt, FrontOpening, dress_linings, dress_skirts, dress_skirts_open,
};
use pattern_core::facing::{all_in_one_facings, front_long_facing_lapel};
use pattern_core::flatcollar::flat_collar;
use pattern_core::fly::front_fly;
use pattern_core::lapel;
use pattern_core::opencollar::{OpenCollarOptions, open_collar as open_collar_piece};
use pattern_core::pants::{pants_elastic, warnings_pants_e};
use pattern_core::pantsyoke::{BACK_YOKE_RANGE, back_yoke};
use pattern_core::peplum::{PEPLUM_SWEEP, peplum_pieces, validate_peplum};
use pattern_core::shirtcollar::{ShirtCollarOptions, shirt_collar};
use pattern_core::sidepocket::side_pocket;
use pattern_core::skirt::waistband_piece;
use pattern_core::skirt::{LINING_RAISE, skirt_linings};
use pattern_core::sleeve::{
    CUFF_RANGE, CUFF_TUCKS, MIN_UNDERARM, cuff_piece, cuff_sleeve_slit, flare_sleeve,
    placket_pieces, sleeve_sizes,
};
use pattern_core::slit::{
    SIDE_SLIT_EXT, SIDE_SLIT_RANGE, SLIT_EXT, SLIT_MIN, VENT_EXT, VENT_MIN, back_slit, back_vent,
    shift_x, side_slit, zip_stop,
};
use pattern_core::tee::{TeeMeasurements, tee_pieces, warnings_tee};
use pattern_core::tuck::{TUCK_RANGE, front_tuck};
use pattern_core::twopiece::{Names as TwoPieceNames, two_piece_sleeve, two_piece_sleeve_vent};
use pattern_core::yoke::{YOKE_MIN, split_yoke};

fn sample_op(v: &Value) -> Res {
    let pts = pts_of(&v["pts"]);
    let per = v["per"].as_u64().unwrap_or(geom::PER as u64).clamp(1, 200) as usize;
    if pts.len() < 2 {
        return Err(fail("pts", "点が足りません"));
    }
    Ok(json!({"pts": pts_json(&geom::spline_points(&pts, per))}))
}

fn render(v: &Value) -> Res {
    let seam = v["seam"].as_f64().unwrap_or(10.0);
    if !(seam > 0.0 && seam <= 100.0) {
        return Err(fail("seam_allowance", "縫い代は 0〜10 cm にしてください"));
    }
    let mut out = Vec::new();
    for pv in v["pieces"].as_array().into_iter().flatten() {
        let p = piece_of(pv)?;
        let stitch = geom::contour(&p, Role::Stitch, geom::PER);
        let mut specs = seam_specs(v, &p.name)?;
        // 輪のパーツ: 仕上がり線 0（後ろ中心）の辺は縫い代 0（辺ごとの指定より優先）
        let fold = is_fold(p.labels.iter().map(|l| l.text_en.as_str()));
        if fold {
            let n0 = p
                .paths
                .iter()
                .find(|q| q.role == Role::Stitch)
                .map_or(0, |q| geom::control_points(q).len().saturating_sub(1));
            specs.retain(|s| s.0 != 0);
            specs.extend((0..n0.max(1)).map(|si| (0, si, 0.0)));
        }
        let (cut, allow) = cut_line(&p, seam, &specs);
        let fold_x = stitch.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
        if fold {
            marker::unfold(&cut, fold_x).map_err(|e| fail("", format!("{}: {e}", p.name)))?;
        }
        let open = |r: Role| -> Vec<Value> {
            p.paths
                .iter()
                .filter(|q| q.role == r)
                .map(|q| pts_json(&geom::sample(q, geom::PER)))
                .collect()
        };
        let area = geom::signed_area(&stitch).abs();
        let cutn = if fold {
            marker::fold_counts(&p.name)
        } else {
            marker::cut_counts(&p.name)
        };
        let fusn = fusible_of(&p.name, p.labels.iter().map(|l| l.text_en.as_str()));
        out.push(json!({
            "name": p.name,
            "stitch": pts_json(&stitch),
            "cut": pts_json(&cut),
            "darts": open(Role::Dart),
            "grain": open(Role::Grain),
            "notch": open(Role::Notch),
            "labels": pv["labels"],
            "perimeter": geom::length(&stitch) + stitch.first().zip(stitch.last()).map_or(0.0, |(a, z)| (a.0 - z.0).hypot(a.1 - z.1)),
            "area": area,
            "cutn": [cutn.0, cutn.1, fold],
            "foldmark": if fold { fold_mark(&stitch, fold_x) } else { Vec::new() }.iter().map(|q| pts_json(q)).collect::<Vec<_>>(),
            "fusn": fusn.map(|f| json!([f.0, f.1])),
            "curves": with_allow(stitch_curves(&p), &allow),
        }));
    }
    Ok(json!({"parts": out}))
}

/// ラベルの英字に輪の印（" (FOLD)"）があるか。
fn is_fold<'a>(mut labels_en: impl Iterator<Item = &'a str>) -> bool {
    labels_en.any(|t| t.contains(pattern_core::shirtyoke::FOLD_TAG.trim()))
}

/// 輪の印: 輪の辺（x = fx）から 8 mm 内に平行な線と、その両端から輪の辺へ向かう線（矢印の先）。
fn fold_mark(stitch: &[P], fx: f64) -> Vec<Vec<P>> {
    let on: Vec<f64> = stitch
        .iter()
        .filter(|q| (q.0 - fx).abs() < 1e-3)
        .map(|q| q.1)
        .collect();
    let (lo, hi) = on.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, &y| {
        (a.0.min(y), a.1.max(y))
    });
    if hi - lo <= 60.0 || (hi - lo).is_nan() {
        return Vec::new();
    }
    let (a, b) = (lo + 20.0, hi - 20.0);
    let x = fx + 8.0;
    vec![
        vec![(x, a), (x, b)],
        vec![(x, a), (fx + 0.5, a)],
        vec![(x, b), (fx + 0.5, b)],
        vec![(fx + 0.5, a), (fx + 3.0, a + 2.0)],
        vec![(fx + 0.5, a), (fx + 3.0, a - 2.0)],
        vec![(fx + 0.5, b), (fx + 3.0, b + 2.0)],
        vec![(fx + 0.5, b), (fx + 3.0, b - 2.0)],
    ]
}

/// 接着芯の枚数。ゴム通しのベルト（名前は Waistband のまま、英字のラベルで見分ける）には貼らない。
/// ジャケットの身頃・袖（J-14）は「FUSE ALL」「FUSE HEM」のラベルで見分け、表と同じ枚数。
fn fusible_of<'a>(name: &str, labels_en: impl Iterator<Item = &'a str>) -> Option<(u32, bool)> {
    let labels: Vec<&str> = labels_en.collect();
    if name == "Waistband" && labels.iter().any(|t| t.contains("ELASTIC")) {
        return None;
    }
    if labels.iter().any(|t| {
        *t == FUSE_ALL_TAG
            || t.starts_with(FUSE_HEM_TAG)
            || t.starts_with(FUSE_VENT_TAG)
            || t.starts_with(FUSE_SLIT_TAG)
    }) {
        return Some(marker::cut_counts(name));
    }
    marker::fusible_counts(name)
}

/// 裏地の布で裁つパーツ: 裏地（名前が Lining で終わる）と、裏地の布で裁つ表のパーツ（ベストの後ろ身頃・後ろのベルト、W-16。
/// ラベルの英字で見分ける）。
fn lining_cloth(p: &Part) -> bool {
    p.name.ends_with("Lining")
        || p.labels
            .iter()
            .any(|l| l.1.contains(pattern_core::vest::LINING_CLOTH_TAG))
}

/// 輪のパーツなら輪の辺の x（仕上がり線のいちばん左）。
fn part_fold_x(p: &Part) -> Option<f64> {
    is_fold(p.labels.iter().map(|l| l.1.as_str()))
        .then(|| p.stitch.iter().map(|q| q.0).fold(f64::INFINITY, f64::min))
        .filter(|x| x.is_finite())
}

/// 描画済みのパーツ（`render` の答えの形）。
struct Part {
    name: String,
    stitch: Vec<P>,
    cut: Vec<P>,
    darts: Vec<Vec<P>>,
    grain: Vec<Vec<P>>,
    notch: Vec<Vec<P>>,
    /// (位置, 英字, 日本語)。日本語が無ければ英字と同じ。
    labels: Vec<(P, String, String)>,
}

fn parts_of(v: &Value) -> Vec<Part> {
    let many =
        |x: &Value| -> Vec<Vec<P>> { x.as_array().into_iter().flatten().map(pts_of).collect() };
    v["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Part {
            name: p["name"].as_str().unwrap_or("").into(),
            stitch: pts_of(&p["stitch"]),
            cut: pts_of(&p["cut"]),
            darts: many(&p["darts"]),
            grain: many(&p["grain"]),
            notch: many(&p["notch"]),
            labels: p["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| {
                    let en = l["en"].as_str()?.to_string();
                    let ja = l["ja"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| en.clone(), str::to_string);
                    Some((pt_of(&l["at"])?, en, ja))
                })
                .collect(),
        })
        .collect()
}

fn closed(p: &[P]) -> Vec<P> {
    let mut v = p.to_vec();
    if let Some(&f) = p.first() {
        v.push(f);
    }
    v
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// 裁つ枚数の英語の行（PDF・DXF 用、ASCII のみ）。
#[cfg(test)]
fn cut_line_en(name: &str) -> String {
    cut_line_en_fold(name, false)
}

fn cut_line_en_fold(name: &str, fold: bool) -> String {
    if fold {
        return format!("CUT {} ON FOLD", marker::fold_counts(name).0);
    }
    match marker::cut_counts(name) {
        (n, true) if n >= 2 && n % 2 == 0 => {
            let pairs = n / 2;
            format!("CUT {n} ({pairs} PAIR{})", if pairs > 1 { "S" } else { "" })
        }
        (n, _) => format!("CUT {n}"),
    }
}

fn cut_line_ja(name: &str, fold: bool) -> String {
    if fold {
        return format!("裁断 {} 枚（わ）", marker::fold_counts(name).0);
    }
    match marker::cut_counts(name) {
        (n, true) if n >= 2 && n % 2 == 0 => format!("裁断 {n} 枚（左右 {} 組）", n / 2),
        (n, _) => format!("裁断 {n} 枚"),
    }
}

/// `counts` のとき、各パーツの最初のラベルの 12 mm 下に裁つ枚数の行を足す（ラベルのないパーツは足さない）。
fn with_counts(parts: &mut [Part], v: &Value) {
    if !v["counts"].as_bool().unwrap_or(false) {
        return;
    }
    for p in parts {
        // 芯を貼るパーツは同じ行に「/ FUSE n」（行を増やすと小さいパーツで線にかかるため）
        let fus = fusible_of(&p.name, p.labels.iter().map(|l| l.1.as_str()));
        if let Some(&((x, y), _, _)) = p.labels.first() {
            let fold = is_fold(p.labels.iter().map(|l| l.1.as_str()));
            let mut t = cut_line_en_fold(&p.name, fold);
            let mut j = cut_line_ja(&p.name, fold);
            if let Some((n, _)) = fus {
                t.push_str(&format!(" / FUSE {n}"));
                j.push_str(&format!("・芯 {n} 枚"));
            }
            p.labels.insert(1, ((x, y - 12.0), t, j));
        }
    }
}

/// 地の目線の両端の矢印（各端 2 本の線）。長さは min(10 mm, 線の長さ / 3)、開きは片側 0.45 倍。
/// DXF には足さない（GRAIN 層を地の目線 1 本として読む読み手があるため）。
fn grain_heads(g: &[P]) -> Vec<Vec<P>> {
    let (Some(&a), Some(&z)) = (g.first(), g.last()) else {
        return Vec::new();
    };
    let (vx, vy) = (z.0 - a.0, z.1 - a.1);
    let l = vx.hypot(vy);
    if g.len() < 2 || l < 1.0 {
        return Vec::new();
    }
    let (ux, uy) = (vx / l, vy / l);
    let k = (l / 3.0).min(10.0);
    let mut out = Vec::new();
    for (q, s) in [(z, 1.0), (a, -1.0)] {
        for w in [0.45, -0.45] {
            out.push(vec![
                q,
                (q.0 - s * ux * k + uy * k * w, q.1 - s * uy * k - ux * k * w),
            ]);
        }
    }
    out
}

fn pdf(v: &Value) -> Res {
    let mut parts = parts_of(v);
    with_counts(&mut parts, v);
    let mut paths = Vec::new();
    let mut texts = Vec::new();
    for p in &parts {
        paths.push(closed(&p.stitch));
        if !p.cut.is_empty() {
            paths.push(closed(&p.cut));
        }
        paths.extend(p.darts.iter().chain(&p.grain).chain(&p.notch).cloned());
        paths.extend(p.grain.iter().flat_map(|g| grain_heads(g)));
        if let Some(fx) = part_fold_x(p) {
            paths.extend(fold_mark(&p.stitch, fx));
        }
        texts.extend(p.labels.iter().cloned());
    }
    let note = v["note"].as_str().unwrap_or("");
    // images: { 日本語の文字列: {cols, rows, hex, w, h, descent} } があれば、その文字は絵で置く
    let mut imgs = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let img_of = |x: &Value| Img {
        cols: x["cols"].as_u64().unwrap_or(0) as usize,
        rows: x["rows"].as_u64().unwrap_or(0) as usize,
        hex: x["hex"].as_str().unwrap_or("").into(),
        w: x["w"].as_f64().unwrap_or(0.0),
        h: x["h"].as_f64().unwrap_or(0.0),
        descent: x["descent"].as_f64().unwrap_or(0.0),
    };
    // ui_images: { 決まり文句のキー: 絵 }
    let mut ui = std::collections::HashMap::new();
    if let Some(m) = v["ui_images"].as_object() {
        for (k, x) in m.iter().take(16) {
            let img = img_of(x);
            if img.valid() {
                ui.insert(k.clone(), imgs.len());
                imgs.push(img);
            }
        }
    }
    if let Some(m) = v["images"].as_object() {
        for (k, x) in m.iter().take(PDF_IMAGES_MAX) {
            let img = img_of(x);
            if img.valid() {
                index.insert(k.clone(), imgs.len());
                imgs.push(img);
            }
        }
    }
    let lt = Lettering {
        texts: texts
            .iter()
            .map(|(at, en, ja)| PdfText {
                at: *at,
                text: en.clone(),
                img: index.get(ja).copied(),
            })
            .collect(),
        note: note.into(),
        note_img: v["note_ja"].as_str().and_then(|s| index.get(s).copied()),
        imgs,
        ui,
    };
    let overlap = v["overlap"].as_f64().unwrap_or(0.0);
    if !(0.0..=PDF_OVERLAP_MAX).contains(&overlap) {
        return Err(fail(
            "overlap",
            format!("のりしろは 0〜{} cm にしてください", PDF_OVERLAP_MAX / 10.0),
        ));
    }
    let paper = match v["paper"].as_str().unwrap_or("a4") {
        "a4" => Paper::A4,
        "a3" => Paper::A3,
        "single" => {
            let (bytes, (w, h)) = single_pdf_lettered(&paths, &lt).map_err(|e| fail("paper", e))?;
            return Ok(
                json!({"pdf": b64(&bytes), "pages": 1, "width": w, "height": h, "images": lt.imgs.len()}),
            );
        }
        p => return Err(fail("paper", format!("知らない紙です: {p}"))),
    };
    let (bytes, t) = tiled_pdf_lettered(&paths, &lt, Paper { overlap, ..paper });
    Ok(json!({"pdf": b64(&bytes), "pages": t.pages, "images": lt.imgs.len()}))
}

/// PDF に入れる文字の絵の数の上限。
const PDF_IMAGES_MAX: usize = 400;

/// `pdf` で絵にしてほしい文字列（英数字だけのものは除く。重なりなし、出てくる順）。`note_ja` も入れる。
fn pdf_texts(v: &Value) -> Res {
    let mut parts = parts_of(v);
    with_counts(&mut parts, v);
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        if !s.is_ascii() && !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    };
    for p in &parts {
        for (_, _, ja) in &p.labels {
            add(ja);
        }
    }
    if let Some(n) = v["note_ja"].as_str() {
        add(n);
    }
    // 決まり文句（ページ配置図の説明など）。web はこれを小さめの字で絵にして ui_images で返す
    let ui: serde_json::Map<String, Value> = ui_texts_ja(v["overlap"].as_f64().unwrap_or(0.0))
        .into_iter()
        .map(|(k, s)| (k.to_string(), json!(s)))
        .collect();
    Ok(json!({"texts": out, "ui": ui}))
}

fn dxf(v: &Value) -> Res {
    let mut parts = parts_of(v);
    with_counts(&mut parts, v);
    let mut ents = Vec::new();
    let mut texts = Vec::new();
    let mut lines = |pts: &[P], layer: Layer| {
        for w in pts.windows(2) {
            if (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) > 1e-9 {
                ents.push((Ent::Line(w[0], w[1]), layer));
            }
        }
    };
    for p in &parts {
        lines(&closed(&p.stitch), Layer::Stitch);
        if !p.cut.is_empty() {
            lines(&closed(&p.cut), Layer::Cut);
        }
        for d in &p.darts {
            lines(d, Layer::Dart);
        }
        for g in &p.grain {
            lines(g, Layer::Grain);
        }
        for n in &p.notch {
            lines(n, Layer::Notch);
        }
        if let Some(fx) = part_fold_x(p) {
            for m in fold_mark(&p.stitch, fx) {
                lines(&m, Layer::Notch);
            }
        }
        for (at, t, _) in &p.labels {
            texts.push(Text {
                at: *at,
                height: 10.0,
                text: t.clone(),
            });
        }
    }
    let text = write_dxf(&ents, &texts).map_err(|e| fail("", e))?;
    Ok(json!({"dxf": text}))
}

/// 用尺のエラーの文に出るパーツの名前（英字）を、型紙のラベルの日本語の名前にする（括弧の注記は外す）。
/// 長い名前から置きかえる（`FrontBodiceLining` の中の `FrontBodice` を先に変えないように）。
fn ja_part_names(text: &str, parts: &[Part]) -> String {
    let mut names: Vec<(&str, &str)> = parts
        .iter()
        .filter_map(|p| {
            let ja = p.labels.first()?.2.as_str();
            let bare = match ja.rfind('（') {
                Some(i) if i > 0 && ja.ends_with('）') => &ja[..i],
                _ => ja,
            };
            (!p.name.is_empty() && bare != p.name).then_some((p.name.as_str(), bare))
        })
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
    names.iter().fold(text.to_string(), |t, (en, ja)| {
        // 「Sleeve が…」の英字のあとの空白は、日本語の名前では要らない
        t.replace(&format!("{en} が"), &format!("{ja}が"))
            .replace(en, ja)
    })
}

fn marker_op(v: &Value) -> Res {
    let width = v["fabric_width"].as_f64().unwrap_or(f64::NAN);
    if !(600.0..=2000.0).contains(&width) {
        return Err(fail("fabric_width", "生地幅は 60〜200 cm にしてください"));
    }
    let one_way = v["one_way"].as_bool().unwrap_or(false);
    // lining: true は裏地の用尺（名前が Lining で終わるパーツだけ）。false は表地（裏地は別の生地なので外す）
    let lining = v["lining"].as_bool().unwrap_or(false);
    // fusible: true は接着芯の用尺（芯を貼るパーツだけを芯の枚数で）
    let fusible = v["fusible"].as_bool().unwrap_or(false);
    if lining && fusible {
        return Err(fail("", "裏地と接着芯は別々に計算してください"));
    }
    // 柄の繰り返し [長さ方向, 幅方向]（mm、0 でなし）。裏地と接着芯には使わない
    let rep = |i: usize| v["repeat"][i].as_f64().unwrap_or(0.0);
    let repeat = if lining || fusible {
        (0.0, 0.0)
    } else {
        (rep(0), rep(1))
    };
    for r in [repeat.0, repeat.1] {
        if !r.is_finite() || !(r == 0.0 || (10.0..=1000.0).contains(&r)) {
            return Err(fail(
                "repeat",
                "柄の繰り返しは 0（なし）か 1〜100 cm にしてください",
            ));
        }
    }
    // 二つ折り（仮の決め M-05）: 表地だけ。生地を縦に二つ折りにして半分の幅に置き、1 回で左右 2 枚を裁つ
    let folded = v["folded"].as_bool().unwrap_or(false) && !lining && !fusible;
    // 二つ折りで 1 枚余分に裁てるパーツ（枚数が奇数）
    let mut spare = Vec::new();
    let mut pieces = Vec::new();
    let mut anchors = Vec::new();
    let all = parts_of(v);
    let usable = marker::usable_width(width) / if folded { 2.0 } else { 1.0 };
    // 二つ折りで、幅が広くて入らないので輪で裁つことにしたパーツ（仮の決め R-17）
    let mut auto_fold = Vec::new();
    // 二つ折りで、2 層でも入るが輪でも裁てる 1 枚だけのパーツ（左右対称。仮の決め M-08）: (pieces の番号, 半分の形, 中心の x, 元の枚数)。
    // 2 層と輪の両方で並べて、用尺の短いほうにする
    let mut may_fold: Vec<(usize, Vec<P>, f64, u32)> = Vec::new();
    for p in parts_of(v) {
        let fus = fusible_of(&p.name, p.labels.iter().map(|l| l.1.as_str()));
        if p.cut.len() < 3 || (fusible && fus.is_none()) || (!fusible && lining_cloth(&p) != lining)
        {
            continue;
        }
        let grain = p
            .grain
            .iter()
            .filter(|g| g.len() >= 2)
            .map(|g| (g[0], g[g.len() - 1]))
            .max_by(|a, b| {
                let l = |s: &(P, P)| (s.1.0 - s.0.0).hypot(s.1.1 - s.0.1);
                l(a).total_cmp(&l(b))
            })
            .unwrap_or(((0.0, 0.0), (0.0, 1.0)));
        let fold_x = part_fold_x(&p);
        let (count, mirror_second) = if fusible {
            fus.unwrap_or((1, false))
        } else if fold_x.is_some() {
            marker::fold_counts(&p.name)
        } else {
            marker::cut_counts(&p.name)
        };
        // 輪のパーツは裁ち線を輪で裏返して全身の形で並べる（芯は半身のまま）。二つ折りでは半身のまま折り山に
        let outline = match fold_x {
            Some(fx) if !fusible && !folded => marker::unfold(&p.cut, fx)
                .map_err(|e| fail("", ja_part_names(&format!("{}: {e}", p.name), &all)))?,
            _ => p.cut.clone(),
        };
        // 裾（袖口）だけに貼る芯（J-14）: 裁ち線の下から印の高さまでの帯を並べる
        // ベンツの芯（J-19）があれば、帯と持ち出しの四角を合わせた L 字
        let hem_h = fuse_hem_height(p.labels.iter().map(|l| l.1.as_str()));
        let vent_wh = fuse_vent_size(p.labels.iter().map(|l| l.1.as_str()));
        let slit_wh = fuse_slit_size(p.labels.iter().map(|l| l.1.as_str()));
        let outline = match (hem_h, vent_wh) {
            // 脇のスリットの芯（C-24）: 帯と、右下の見返しの四角（ベンツがあれば左下の四角も）を合わせた形
            (h, vent) if fusible && slit_wh.is_some() => {
                let (sw, sh) = slit_wh.unwrap_or((0.0, 0.0));
                let lo = outline.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
                let left = outline.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
                let h = h.unwrap_or(0.0);
                // 右の端は、見返しの高さまでの裁ち線のいちばん右（胸まわりのほうが広い号でも見返しの端から測る）
                let right = outline
                    .iter()
                    .filter(|q| q.1 <= lo + sh)
                    .map(|q| q.0)
                    .fold(f64::NEG_INFINITY, f64::max);
                let (xl, hl) =
                    vent.map_or((f64::NEG_INFINITY, h), |(vw, vh)| (left + vw, vh.max(h)));
                let (xr, hr) = (right - sw, sh.max(h));
                let mut shape =
                    clip_out_notch(&clip_below(&outline, lo + hl.max(hr)), xl, xr, lo + h);
                if hl < hr {
                    shape = clip_out_notch(&shape, f64::NEG_INFINITY, xl, lo + hl);
                } else if hr < hl {
                    shape = clip_out_notch(&shape, xr, f64::INFINITY, lo + hr);
                }
                if shape.len() >= 3 { shape } else { outline }
            }
            (h, Some((vw, vh))) if fusible => {
                let lo = outline.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
                let left = outline.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
                let h = h.unwrap_or(0.0);
                let shape =
                    clip_out_quadrant(&clip_below(&outline, lo + vh.max(h)), left + vw, lo + h);
                if shape.len() >= 3 { shape } else { outline }
            }
            (Some(h), None) if fusible => {
                let lo = outline.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
                let strip = clip_below(&outline, lo + h);
                if strip.len() >= 3 { strip } else { outline }
            }
            _ => outline,
        };
        // 二つ折り: 輪のパーツは 1 回で 1 枚（枚数のまま）、ほかは 2 層で 2 枚ずつ（左右の対は自然にできる）
        let mut fold = if folded { fold_x } else { None };
        let mut outline = outline;
        // 1 枚だけ裁つ左右対称のパーツ（長方形のスカートなど。仮の決め R-17・M-08）: 1 枚が使える幅（生地幅の半分）に入らず、半分なら入るときは、
        // 型紙を中心で半分に折って折り山に付ける（輪で裁つ）。入るときは 2 層と輪を比べる（仮の決め M-08）。
        // 左右対称でないときは今までどおり
        if folded && fold.is_none() && marker::folds_when_wide(&p.name) {
            let (lo, hi) = outline
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |a, q| {
                    (a.0.min(q.0), a.1.max(q.0))
                });
            let rows = |w: f64| (w / marker::CELL - 1e-9).ceil();
            let fits = |w: f64| rows(w) <= (usable / marker::CELL + 1e-9).floor();
            if fits((hi - lo) / 2.0)
                && let Some((half, cx)) = marker::fold_half(&outline, grain)
            {
                if fits(hi - lo) {
                    // 入るパーツは、使える幅の半分より広いものだけ比べる（狭いパーツは輪にしても横が空かない。M-08）
                    if hi - lo > usable / 2.0 {
                        may_fold.push((pieces.len(), half, cx, count));
                    }
                } else {
                    outline = half;
                    fold = Some(cx);
                    auto_fold.push(p.name.clone());
                }
            }
        }
        let (count, mirror_second) = if folded && fold.is_none() {
            if count % 2 == 1 {
                spare.push(p.name.clone());
            }
            (count.div_ceil(2), false)
        } else if fold.is_some() {
            // 折り山に付ける半身は裏返さない（輪の線が折り山から離れる）
            (count, false)
        } else {
            (count, mirror_second)
        };
        // 柄の基準点: 仕上がり線の左端（前中心・後ろ中心）の x と y = 0（同じアイテムの縫い合わせるパーツは
        // 同じ高さの座標を持つので、脇の同じ高さに同じ横の柄が来る。仮の決め）
        // 袖などは draft の fit.match で渡された基準点（袖下を身頃の脇の上に）
        let left = p.stitch.iter().map(|q| q.0).fold(f64::INFINITY, f64::min);
        let given = v["match"][p.name.as_str()]
            .as_array()
            .and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)))
            .filter(|a| a.0.is_finite() && a.1.is_finite());
        anchors.push(given.unwrap_or((if left.is_finite() { left } else { 0.0 }, 0.0)));
        pieces.push(MarkerPiece {
            name: p.name,
            outline,
            grain,
            count,
            mirror_second,
            fold,
        });
    }
    if pieces.is_empty() {
        return Err(fail(
            "",
            if fusible {
                "芯を貼るパーツがありません"
            } else if lining {
                "裏地のパーツがありません"
            } else {
                "並べるパーツがありません"
            },
        ));
    }
    let two = marker::layout_matched(&pieces, &anchors, usable, one_way, repeat);
    // 入る 1 枚だけのパーツを輪にした並べ方（仮の決め M-08）: 0.1 m 単位の用尺が 2 層と同じか短ければ輪にする
    // （同じなら輪。余分の 1 枚を裁たずにすむ）。2 層で並べられず輪なら並べられるときも輪。まとめて輪か、まとめて 2 層
    let mut fold_shorter = Vec::new();
    let mut two_layer_meters = None;
    let mut chosen = None;
    if !may_fold.is_empty() {
        let mut alt = pieces.clone();
        for (i, half, cx, count) in &may_fold {
            alt[*i].outline = half.clone();
            alt[*i].fold = Some(*cx);
            alt[*i].count = *count;
            alt[*i].mirror_second = false;
        }
        if let Ok(f) = marker::layout_matched(&alt, &anchors, usable, one_way, repeat)
            && two.as_ref().map_or(true, |t| {
                marker::meters(f.length) <= marker::meters(t.length)
            })
        {
            two_layer_meters = two.as_ref().ok().map(|t| marker::meters(t.length));
            fold_shorter = may_fold
                .iter()
                .map(|m| alt[m.0].name.clone())
                .collect::<Vec<_>>();
            spare.retain(|n| !fold_shorter.contains(n));
            // 輪で裁つパーツの名前は、パーツの順に
            auto_fold = alt
                .iter()
                .filter(|q| auto_fold.contains(&q.name) || fold_shorter.contains(&q.name))
                .map(|q| q.name.clone())
                .collect();
            pieces = alt;
            chosen = Some(f);
        }
    }
    let l = match chosen {
        Some(f) => f,
        None => two.map_err(|e| {
            fail(
                if repeat != (0.0, 0.0) {
                    "repeat"
                } else {
                    "fabric_width"
                },
                ja_part_names(&e, &all),
            )
        })?,
    };
    // 柄合わせのときは、柄合わせなしの用尺も返す（差を見せる）
    let plain = if repeat != (0.0, 0.0) {
        marker::layout(&pieces, usable, one_way)
            .ok()
            .map(|p| marker::meters(p.length))
    } else {
        None
    };
    let placed: Vec<Value> = l
        .placed
        .iter()
        .map(|p| json!({"name": p.name, "outline": pts_json(&p.outline), "mirrored": p.mirrored, "rotated": p.rotated, "anchor": p.anchor.map(|a| [a.0, a.1]), "fold": p.fold}))
        .collect();
    let mut out = json!({
        "length": l.length,
        "meters": marker::meters(l.length),
        "efficiency": l.efficiency,
        "plain_meters": plain,
        "usable": usable,
        "folded": folded,
        "spare": spare,
        "placed": placed,
        "pdf": b64(&marker::marker_pdf_folded(&l, width, if fusible {
                "Fusible marker"
            } else if lining {
                "Lining marker"
            } else {
                "Marker"
            }, repeat, folded)),
    });
    // 輪で裁つことにしたパーツがあるときだけ足す（ないときの答えは今までと同じ）
    if !auto_fold.is_empty() {
        out["auto_fold"] = json!(auto_fold);
    }
    // そのうち、入るけれど用尺が短いので輪にしたパーツ（仮の決め M-08）と、2 層で並べたときの用尺（並べられなければ null）
    if !fold_shorter.is_empty() {
        out["fold_shorter"] = json!(fold_shorter);
        out["two_layer_meters"] = json!(two_layer_meters);
    }
    Ok(out)
}

// ---- wasm の入口 ----

/// `len` バイトの領域を確保して先頭を返す（JS が依頼を書き込む）。
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// `alloc` や `call` の答えの領域を返す。
///
/// # Safety
/// `ptr` と `len` は `alloc` または `call` が返した組であること。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    unsafe { drop(Vec::from_raw_parts(ptr, 0, len.max(1))) };
}

/// 依頼（UTF-8 の JSON、`ptr` から `len` バイト）を処理し、答えの (ptr << 32 | len) を返す。
///
/// # Safety
/// `ptr` から `len` バイトが読めること。依頼の領域はここで返す。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(ptr: *mut u8, len: usize) -> u64 {
    let req = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    let out = handle(&String::from_utf8_lossy(&req))
        .into_bytes()
        .into_boxed_slice();
    let n = out.len();
    let p = Box::into_raw(out) as *mut u8;
    ((p as usize as u64) << 32) | n as u64
}

#[cfg(test)]
mod tests;
