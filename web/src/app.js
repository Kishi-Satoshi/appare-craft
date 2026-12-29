{
// ---- 製図の計算（pattern-core を wasm にしたもの） ----
let wasm = null;
async function loadWasm() {
  const bin = Uint8Array.from(atob(WASM_BASE64), (c) => c.charCodeAt(0));
  const { instance } = await WebAssembly.instantiate(bin, {});
  wasm = instance.exports;
}
function call(req) {
  try {
    const bytes = new TextEncoder().encode(JSON.stringify(req));
    const p = wasm.alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, p, bytes.length).set(bytes);
    const r = wasm.call(p, bytes.length);
    const ptr = Number(r >> 32n), len = Number(r & 0xffffffffn);
    const s = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice());
    wasm.dealloc(ptr, len);
    return JSON.parse(s);
  } catch (e) {
    // wasm の中で止まったら作り直す
    loadWasm();
    return { ok: false, field: "", reason: "計算が止まりました（" + (e && e.message) + "）。値を見直してください。" };
  }
}
const fromB64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const cm1 = (mm) => (mm / 10).toFixed(1);
const NS = "http://www.w3.org/2000/svg";
const GROUP_JA = { body: "採寸・ゆとり・縫い代", style: "スタイル", sleeve: "袖", collar: "衿", armhole: "袖ぐり（袖なしのとき）", opening: "前あき", facing: "見返し", pocket: "ポケット", yoke: "ヨーク", length: "丈（ウエストより下）", waist: "ウエスト", back: "後ろ中心", skirt: "スカート" };
const LAYERS = [
  ["stitch", "仕上がり線", "var(--stitch)", true], ["cut", "裁断線（縫い代）", "var(--cut)", true],
  ["dart", "ダーツ", "var(--blue)", true], ["grain", "地の目線", "var(--blue)", true],
  ["notch", "合印", "var(--stitch)", true], ["dim", "寸法線", "var(--mute)", true],
  ["label", "パーツ名", "var(--stitch)", true], ["handle", "編集点", "var(--sel)", true], ["grid", "方眼", "var(--g2)", true],
];
const state = {
  grade: false, grades: null, gradeCache: {}, open: {}, openAll: false,
  meta: null, garment: "tight", values: {}, size: {}, edits: {}, seams: {}, notches: {}, pops: {}, undo: [], redo: [],
  layers: Object.fromEntries(LAYERS.map((l) => [l[0], l[3]])),
  view: { cx: 300, cy: 300, s: 1 }, tool: "select", sel: null, measure: [], hover: null,
  draft: null, geo: null, marker: null,
};
const G = () => state.meta.garments.find((g) => g.id === state.garment);
// 指の画面では編集点を大きく描く
const COARSE = typeof matchMedia === "function" && matchMedia("(any-pointer: coarse)").matches;
const per = (f) => (f.unit === "mm" || !f.unit ? 10 : 1); // 画面の値 × per = mm（角度・倍率・段数はそのまま）
const unitJa = (f) => ({ deg: "°", ratio: "倍", count: "段", pieces: "個", folds: "本" })[f.unit] || "cm";
const unitStep = (f) => ({ deg: 1, count: 1, pieces: 1, folds: 1 })[f.unit] || 0.1;

// ---- 編集点: 製図直後の点から決める ----
const key = (x, y) => x.toFixed(3) + "," + y.toFixed(3);
// 表と同じ形の裏地: 編集（点の移動・足した点・消した点・辺の縫い代）は表の名前で当て、裏地には編集点を出さない
const MIRROR = { FrontBodiceLining: "FrontBodice", BackBodiceLining: "BackBodice" };
const srcName = (n) => MIRROR[n] || n;
function handlesOf(piece) {
  if (MIRROR[piece.name]) return [];
  const groups = new Map(), owner = new Map();
  piece.paths.forEach((p, i) => {
    if (p.role !== "Stitch" && p.role !== "Dart") return;
    p.pts.forEach((q, j) => {
      const k = key(q[0], q[1]);
      if (!groups.has(k)) groups.set(k, { orig: q.slice(), refs: [] });
    });
  });
  // 同じ位置の点（全部の線）。合印は 1 点でも重なれば全体。
  piece.paths.forEach((p, i) => {
    if (p.role === "Grain") return;
    p.pts.forEach((q, j) => {
      const g = groups.get(key(q[0], q[1]));
      if (!g) return;
      if (p.role === "Notch") { p.pts.forEach((_, jj) => { if (!owner.has(i + ":" + jj)) { g.refs.push([i, jj]); owner.set(i + ":" + jj, g); } }); return; }
      if (!owner.has(i + ":" + j)) { g.refs.push([i, j]); owner.set(i + ":" + j, g); }
    });
  });
  // 縫い代の元線の、重ならない点は最も近い仕上がり線の点へ（80 mm 以内）
  const stitchGroups = [...groups.values()].filter((g) => g.refs.some(([i]) => piece.paths[i].role === "Stitch"));
  piece.paths.forEach((p, i) => {
    if (p.role !== "AllowanceBase") return;
    p.pts.forEach((q, j) => {
      if (owner.has(i + ":" + j)) return;
      let best = null, bd = 80;
      for (const g of stitchGroups) { const d = Math.hypot(g.orig[0] - q[0], g.orig[1] - q[1]); if (d < bd) { bd = d; best = g; } }
      if (best) { best.refs.push([i, j]); owner.set(i + ":" + j, best); }
    });
  });
  // 通過点の多い曲線（フレアの弧など）の途中の点は小さく描く
  for (const g of groups.values()) g.small = g.refs.every(([i, j]) => piece.paths[i].kind === "spline" && (piece.paths[i].n0 || piece.paths[i].pts.length) >= 8 && j > 0 && j < piece.paths[i].pts.length - 1);
  return [...groups.values()];
}
const ekey = (piece, i, j) => `${state.garment}|${piece}|${i}|${j}`;
// ---- 曲線に足した点・消した点: state.pops[garment] = [{op: "ins"|"del", piece, paths: [{i, j, s?, n}]}] ----
const PER = 24; // 曲線の区間の分割数（Rust の geom::PER と同じ）
// 製図の答え（の写し）に操作を順に当てる。合わない操作があれば ok = false。
function applyOps(pieces, garment) {
  const out = pieces.map((pc) => ({ ...pc, paths: pc.paths.map((p) => ({ ...p, n0: p.n0 || p.pts.length, pts: p.pts.map((q) => q.slice()) })) }));
  let ok = true;
  for (const op of state.pops[garment] || []) {
    const pcs = out.filter((x) => srcName(x.name) === op.piece);
    const good = pcs.length && pcs.every((pc) => op.paths.every((e) => pc.paths[e.i] && pc.paths[e.i].kind === "spline" && pc.paths[e.i].pts.length === e.n));
    if (!good) { ok = false; continue; }
    for (const pc of pcs) for (const e of op.paths) {
      const path = pc.paths[e.i];
      if (op.op === "ins") {
        const s = call({ op: "sample", pts: path.pts, per: PER });
        if (!s.ok) { ok = false; continue; }
        path.pts.splice(e.j + 1, 0, s.pts[e.j * PER + e.s].slice());
      } else path.pts.splice(e.j, 1);
    }
  }
  return { pieces: out, ok };
}
// 編集のキーをずらす（足す: j 以降を +1、消す: j を捨てて後ろを −1）
function shiftEdits(piece, i, j, ins) {
  const pre = `${state.garment}|${piece}|${i}|`;
  const moved = {};
  for (const [k, v] of Object.entries(state.edits)) {
    if (!k.startsWith(pre)) continue;
    const jj = +k.slice(pre.length);
    delete state.edits[k];
    if (ins) moved[pre + (jj >= j ? jj + 1 : jj)] = v;
    else if (jj !== j) moved[pre + (jj > j ? jj - 1 : jj)] = v;
  }
  Object.assign(state.edits, moved);
}
function edited(piece) {
  const paths = piece.paths.map((p) => ({ ...p, pts: p.pts.map((q) => q.slice()) }));
  let any = false;
  paths.forEach((p, i) => p.pts.forEach((q, j) => {
    const d = state.edits[ekey(srcName(piece.name), i, j)];
    if (d) { q[0] += d[0]; q[1] += d[1]; any = true; }
  }));
  return { ...piece, paths, edited: any };
}

// ---- ほかの欄の値で使われなくなる欄: [元の欄, 条件, 使わない欄, 理由] ----
// ワンピースの衿の欄（仮の決め B-42）
const DRESS_COLLAR_FIELDS = ["shirt_collar", "stand_height", "shirt_collar_width", "point_length", "collar_drop", "flat_collar_width", "collar_height", "collar_rise"];
const UNUSED = [
  ["sash", (v) => v === 0, ["sash_tail"], "共布ベルトを付けないので結んだ先の長さは使いません"],
  ["neck_square", (v) => v !== 0, ["neck_v", "facing_combined"], "スクエアネックなので V ネックと一枚見返しは使いません"],
  ["neck_v", (v) => v !== 0, ["neck_square"], "V ネックなのでスクエアネックは使いません"],
  ["below_waist", (v) => v !== 0, ["peplum", "peplum_sweep"], "丈を伸ばしたのでペプラムは付けません"],
  ["peplum", (v) => v === 0, ["peplum_sweep"], "ペプラムの丈が 0 なのでペプラムは作りません"],
  ["below_waist", (v) => v === 0, ["hip", "hip_ease", "top_hem"], "ウエスト丈なので腰囲と裾の折り代は使いません"],
  ["tank", (v) => v >= 0.5, ["sleeve_length", "cuff_width", "raglan"], "袖なしなので袖は作りません（ラグラン袖も使えません）"],
  // 落とした肩（仮の決め T-17）: 袖なし・ラグラン袖では使わない（欄は読むだけにして、製図には 0 を送る）
  ["tank", (v) => v >= 0.5, ["shoulder_drop"], "袖なしでは肩を落としません（袖ぐりをリブで包むので、肩先は肩の上に置きます）"],
  ["raglan", (v, all) => v >= 0.5 && !(all.tank >= 0.5), ["shoulder_drop"], "ラグラン袖には肩先がないので、肩を落とす量は使いません"],
  // トレーナー（仮の決め Q-06）: ラグラン袖では肩を落とす量は使わない（欄は読むだけにして、製図には 0 を送る）
  ["sweat_raglan", (v) => v >= 0.5, ["shoulder_drop"], "ラグラン袖には肩先がないので、肩を落とす量は使いません（ラグラン袖を切ると使えます）"],
  // パーカー・カーディガンのラグラン袖（仮の決め H-24・D-24）: トレーナーと同じ
  ["hoodie_raglan", (v) => v >= 0.5, ["shoulder_drop"], "ラグラン袖には肩先がないので、肩を落とす量は使いません（ラグラン袖を切ると使えます）"],
  ["cardigan_raglan", (v) => v >= 0.5, ["shoulder_drop"], "ラグラン袖には肩先がないので、肩を落とす量は使いません（ラグラン袖を切ると使えます）"],
  ["dress_sleeveless", (v) => v >= 0.5, ["sleeve_length", "cuff_width", "cap_ease", "sleeve_hem_allowance", "sleeve_flare", "cuff_height", "sleeve_elastic", "puff_sleeve", "puff_amount"], "袖なしなので袖は作りません"],
  ["dress_sleeveless", (v) => v < 0.5, ["facing_combined"], "袖つきなので袖ぐりの見返しはありません（一枚見返しは袖なしのときだけ）"],
  ["dress_sleeveless", (v) => v < 0.5, ["armhole_raise", "shoulder_narrow"], "袖つきなので脇の高さと肩幅は原型のままです（袖山と合わせるため）"],
  ["bodice_lining", (v) => v >= 0.5, ["facing_width", "facing_combined"], "身頃に裏地を付けたので見返しは作りません"],
  ["facing_width", (v) => v === 0, ["facing_combined"], "見返し幅が 0 なので見返しを作りません"],
  // ベストの後ろ身頃を裏地の布で裁つ（仮の決め W-16）: 裏地を付けるときだけ
  ["lining", (v) => v < 0.5, ["vest_back_lining"], "裏地を付けないので、後ろ身頃も表地で裁ちます"],
  ["turn_up", (v) => v !== 0, ["hem_allowance"], "ダブル裾の幅から折り代を決めます"],
  ["turn_up", (v) => v !== 0, ["hem_elastic"], "ダブル裾には裾ゴムを使いません"],
  ["hem_slit", (v) => v !== 0, ["hem_elastic"], "裾スリットがあるので裾ゴムは使いません"],
  ["pocket_width", (v) => v === 0, ["pocket_depth"], "ポケット幅が 0 なのでポケットを作りません"],
  // 腰のポケットのフラップ（仮の決め J-63）: ジャケット・コートの腰のポケットを付けるときだけ
  ["pocket_width", (v) => v === 0, ["hip_flap"], "腰のポケット（ポケット幅）を付けるときに使えます"],
  // コートの脇のスリット（仮の決め C-21）: 裾広がりとは一緒に使えない
  ["hem_flare", (v) => v !== 0, ["coat_side_slit"], "裾広がりとは一緒に使えません（裾広がりを 0 にすると使えます）"],
  ["sleeve_flare", (v) => v !== 0, ["cuff_width", "sleeve_hem_allowance"], "袖口を広げると袖口幅と袖口の折り代は使いません"],
  ["cuff_height", (v) => v !== 0, ["sleeve_hem_allowance"], "カフスを付けると袖口の折り代はカフスから決めます"],
  ["cuff_height", (v) => v !== 0, ["sleeve_elastic"], "カフスを付けると袖口ゴムは使いません"],
  ["shirt_yoke", (v) => v === 0, ["back_pleat", "back_fold", "front_yoke"], "後ろヨークがないときは使いません（ヨークに付く形です）"],
  ["bow_tie", (v) => v === 0, ["bow_width"], "ボウタイを付けないときは使いません"],
  ["below_waist", (v) => v === 0, ["shirttail"], "裾のカーブは腰丈の身頃（ウエストから下の丈を入れたとき）に付けます"],
  ["shirttail", (v) => v !== 0, ["top_hem"], "裾のカーブのときは、細い三つ折りなので折り代は縫い代と同じにします"],
  // 切り替えなしのシャツワンピースの脇スリット（仮の決め B-49）: 「シャツワンピースにする」を入れたときだけ。裾のカーブとは一緒に使えない
  ["shirt_dress", (v) => v < 0.5, ["shirt_side_slit"], "「シャツワンピースにする」を入れると使えます（丈を伸ばした身頃の両脇の裾に作ります）"],
  ["shirttail", (v, all) => v !== 0 && all.shirt_dress >= 0.5, ["shirt_side_slit"], "裾のカーブとは一緒に使えません（裾のカーブを 0 にすると使えます）"],
  // 開衿（仮の決め B-51・B-56）: 台衿のない一枚衿。上衿の反り・ボタンダウン・表前立ては使わない（読むだけにして、既定の値を送る）
  ["open_collar", (v) => v < 0.5, ["open_collar_first"], "「開衿（オープンカラー）にする」を入れると使えます（折り返り止まりの高さです）"],
  ["open_collar", (v) => v >= 0.5, ["collar_drop", "button_down", "front_placket"], "開衿では使いません（台衿のない一枚衿で、前端を見返しごと折り返して着ます）"],
  ["cuff_height", (v) => v === 0, ["sleeve_placket"], "剣ボロはカフスのあきの始末なので、カフスがないときは使いません"],
  ["cuff_height", (v) => v !== 0, ["puff_sleeve", "puff_amount"], "カフスを付けるとパフスリーブは使いません"],
  ["sleeve_flare", (v) => v !== 0, ["puff_sleeve", "puff_amount"], "フレア袖にはパフスリーブを使いません"],
  ["puff_sleeve", (v) => v < 0.5, ["puff_amount"], "パフスリーブにしないので使いません"],
  ["sleeve_flare", (v) => v !== 0, ["sleeve_elastic"], "フレア袖には袖口ゴムを使いません"],
  ["hood", (v) => v < 0.5, ["hood_height", "hood_width"], "フードを付けないので使いません"],
  // パーカーのフードのひも（仮の決め H-13）: 子どもの号では付けない（欄は読むだけにして、製図には 0 を送る）
  ["hood_cord", () => !!figHeight("hoodie"), ["hood_cord"], "子どもの号では、フードのひもは付けません（首まわりのひもは引っかかるおそれがあります。JIS L 4129 の考え方）"],
  // ジョガーパンツのウエストのひも（仮の決め G-09）: 子どもの号では付けない（欄は読むだけにして、製図には 0 を送る）
  ["waist_cord", () => !!figHeight("jogger"), ["waist_cord"], "子どもの号では、ウエストのひもは付けません（外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）"],
  // 巻きスカートのひも（仮の決め A-08）: 子どもの号では付けない（欄は読むだけにして、製図には 0 を送る = ボタンどめ）
  ["wrap_tie", () => !!figHeight("wrap"), ["wrap_tie"], "子どもの号では、ひもは付けずにボタンで留めます（外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）"],
  // キャミソールの長さを変える金具（仮の決め U-25）: 子どもの号では付けない（欄は読むだけにして、製図には 0 を送る）
  ["cami_adjuster", () => !!figHeight("camisole"), ["cami_adjuster"], "子どもの号では、長さを変える金具は付けません（小さな金具は取れて口に入れるおそれがあり、肩ひもは両端を縫い付けます。JIS L 4129 の考え方）"],
  // エプロンの結ぶひも（仮の決め E-12）: 子どもの号では、首ひもと腰ひも・腰エプロンは選べない（欄は読むだけにして、製図には 0 を送る = 後ろで交差する肩ひも）
  ["apron_tie", () => !!figHeight("apron"), ["apron_tie", "apron_tie_length"], "子どもの号では、結ぶひもは付けず、後ろで交差する肩ひも（両端を縫い付ける）にします（首にかけるひも・外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）"],
  ["apron_waist", () => !!figHeight("apron"), ["apron_waist"], "子どもの号では、腰エプロンは作りません（ひもで結んで留めるだけの形なので。JIS L 4129 の考え方）"],
  // エプロンの形（仮の決め E-07・E-08）: 腰エプロンは胸当てと首ひもを使わない。腰ひもの長さは結ぶ形のときだけ
  ["apron_waist", (v) => v >= 0.5 && !figHeight("apron"), ["apron_bib_width", "apron_bib", "apron_tie"], "腰エプロンには胸当てがないので使いません（ベルトと腰ひもで結びます）"],
  ["apron_tie", (v, all) => v < 0.5 && !(all.apron_waist >= 0.5), ["apron_tie_length"], "後ろで交差する肩ひもには腰ひもがないので使いません（「首ひもと腰ひもで結ぶ」か「腰エプロンにする」を入れると使えます）"],
  // カーディガンの衿ぐり（仮の決め D-09・D-12）: V ネックは V あき止まりの深さ、丸首は前の衿ぐりを下げる量だけを使う
  ["v_neck", (v) => v < 0.5, ["v_depth"], "丸首なので使いません（V ネックにすると使えます）"],
  ["v_neck", (v) => v >= 0.5, ["neck_drop"], "V ネックでは使いません（衿ぐりは V あき止まりの深さで決まります。丸首にすると使えます）"],
  // 裾のリブなし（スウェットパンツ、仮の決め G-18）: リブの幅と長さの比は使わない（欄は読むだけにして、製図には既定を送る）
  ["no_rib", (v) => v >= 0.5, ["hem_rib", "leg_ratio"], "裾のリブを付けないので使いません（裾は 3 cm 折り返して縫います）"],
  ["hood", (v, all) => v >= 0.5 && !(all.tank >= 0.5), ["rib_width", "rib_ratio"], "フードを付けるので衿ぐりのリブは作りません"],
  ["front_extension", (v) => v === 0, ["buttons"], "持ち出しが 0 なので前あきとボタンはありません"],
  ["front_extension", (v) => v > 0, ["back_opening"], "前あきがあるので後ろあきは使いません"],
  // ワンピースの衿（仮の決め B-42・B-46）: 前あきのときだけ。衿は 1 つ（シャツカラー → フラットカラー → スタンドカラーの順に先のものを使う）。
  // 「シャツカラー」の欄はワンピースにだけあるので、ほかのアイテムの衿の欄には当たらない
  ["front_extension", (v, all) => v === 0 && "shirt_collar" in all, DRESS_COLLAR_FIELDS, "衿は前あきのときに付けられます（前あきの持ち出しを入れると使えます。後ろファスナーのときは衿なしです）"],
  ["shirt_collar", (v) => v < 0.5, ["stand_height", "shirt_collar_width", "point_length", "collar_drop"], "シャツカラーにするときに使えます"],
  ["shirt_collar", (v) => v >= 0.5, ["flat_collar_width", "collar_height", "collar_rise"], "シャツカラーを付けるので、ほかの衿は使いません"],
  ["flat_collar_width", (v, all) => v > 0 && "shirt_collar" in all, ["collar_height", "collar_rise"], "フラットカラーを付けるので、スタンドカラーは使いません"],
  ["collar_height", (v, all) => v === 0 && "shirt_collar" in all, ["collar_rise"], "スタンドカラーを付けるときに使えます"],
  ...["shirt_collar", "flat_collar_width", "collar_height"].map((f) => [f, (v, all) => !!dressCollarOf(all) && (f === "shirt_collar" ? v >= 0.5 : v > 0), ["neck_v", "neck_wide", "neck_v_back", "neck_square"], "衿を付けるので、衿ぐりは丸首のままです（衿は丸首の衿ぐりから作ります）"]),
  // テーラードカラーのボタンの型・ラペルの幅（仮の決め J-43・J-44）、ラペルの型・ゴージの高さ（J-47・J-48）
  ["tailored_collar", (v) => v < 0.5, ["lapel_buttons", "lapel_width", "lapel_peaked", "gorge_depth", "double_breasted"], "テーラードカラーにするときに使えます"],
  // ダブルの前合わせ（仮の決め J-55・J-56）: 持ち出しは 6 cm に決まり、ボタンは「ボタンの型」（段の数）で決まる
  ["double_breasted", (v, all) => v >= 0.5 && all.tailored_collar >= 0.5, ["front_extension"], (all) => `ダブルの前合わせでは持ち出しは ${dbExt(all.shoulder_width) / 10} cm に決まります`],
  ["double_breasted", (v, all) => v >= 0.5 && all.tailored_collar >= 0.5, ["buttons"], "ダブルの前合わせでは、ボタンの型（段の数。0 は 2 段）でボタンの数と位置が決まります"],
  ["lapel_buttons", (v, all) => v > 0 && all.tailored_collar >= 0.5 && all.front_extension > 0, ["buttons"], "テーラードカラーのボタンの型で、ボタンの数と位置が決まります"],
  ["chest_pocket", (v) => v < 0.5, ["chest_flap", "chest_welt"], "胸ポケットを付けるときに使えます"],
  // 胸の箱ポケット（仮の決め J-51）: フラップはパッチポケットのときだけ
  ["chest_welt", (v, all) => v >= 0.5 && all.chest_pocket >= 0.5, ["chest_flap"], "箱ポケットにはフラップを付けません"],
  ["two_piece_sleeve", (v) => v < 0.5, ["sleeve_vent"], "袖口のあきは 2 枚袖の後ろの縫い目に作ります（2 枚袖のときに使えます）"],
  ["wrap_overlap", (v) => v !== 0, ["belt_loops"], "巻きスカートにはベルト通しを付けません"],
  ["elastic_waist", (v) => v >= 0.5, ["belt_loops"], "ゴム入りウエストにはベルト通しを付けません"],
  // 貼りポケットがひとつもないとき（欄はアイテムによって違うので、値の表全体を見る）
  ["pocket_round", (v, all) => !["pocket_width", "back_pocket", "chest_pocket"].some((k) => Number.isFinite(all[k]) && all[k] > 0 && !(k === "chest_pocket" && all.chest_welt >= 0.5)), ["pocket_round"], "貼りポケットを付けるときに使えます"],
];
// ワンピースの衿（仮の決め B-42）: 欄の値から、付ける衿（"shirt"・"flat"・"stand"）。前あきでなければ、どれも入っていなければ ""。ワンピース以外は null
function dressCollarOf(all) {
  if (!("shirt_collar" in all)) return null;
  if (!(all.front_extension > 0)) return "";
  return all.shirt_collar >= 0.5 ? "shirt" : all.flat_collar_width > 0 ? "flat" : all.collar_height > 0 ? "stand" : "";
}
// テーラードカラーのボタンの型（仮の決め J-43。lapel.rs の style_button_heights と同じ）: 1〜3 個をウエストをまん中に 10 cm おき。0 は今までどおり（胸の高さから折り返す）
const lapelStyle = (v) => (Number.isInteger(v) && v >= 1 && v <= 3 ? v : 0);
const lapelButtonYs = (k, pitch = 100) => Array.from({ length: k }, (_, i) => pitch * (k - 1) / 2 - pitch * i);
// 子どもの衿とラペルの釣り合い（仮の決め S-21。lib.rs の kid_lapel_scale・lapel_pitch・db_len と同じ）: 肩幅が 37 cm より小さいと
// ダブルの前合わせの幅（持ち出し 6 cm は 5 mm 単位に切り下げ、前端から外の列まで 2 cm は 5 mm 単位に丸める）を肩幅に比例して小さく、背丈が 38 cm より短いと
// ボタンの型のボタンの間隔（10 cm）を背丈に比例して 5 mm 単位で狭く（どちらも 0.65 倍まで）。大人の号は変わらない
const kidLapelK = (sh) => (Number.isFinite(sh) && sh < 370 ? Math.max(0.65, sh / 370) : 1);
const lapelPitch = (bl) => (Number.isFinite(bl) && bl < 380 ? Math.round(100 * Math.max(0.65, bl / 380) / 5) * 5 : 100);
const dbLen = (adult, sh) => (kidLapelK(sh) === 1 ? adult : Math.round(adult * kidLapelK(sh) / 5) * 5);
const dbExt = (sh) => (kidLapelK(sh) === 1 ? 60 : Math.floor(60 * kidLapelK(sh) / 5 + 1e-9) * 5);
// 袖口のあきの飾りボタンの数（片袖、仮の決め J-30。twopiece.rs の vent_buttons と同じ）: 袖口から 3.5 cm、1.8 cm おき、あき止まりの 1.5 cm 下まで、4 個まで
const ventButtons = (len) => (len > 0 ? Math.max(0, Math.min(4, Math.floor((len - 15 - 35) / 18 + 1e-9) + 1)) : 0);
// ---- ほかの欄の値で名前が変わる欄: [アイテム, 元の欄, 条件, { 欄: 名前 }] ----
// 裾のリブなし（スウェットパンツ、仮の決め G-23）: 丈と裾の一周の欄の名前に「リブ」を出さない（丈はそのまま仕上がり、裾は折り返す前の仕上がりの裾）
const RELABEL = [
  ["jogger", "no_rib", (v) => v >= 0.5, { length: "パンツ丈（仕上がり。裾は折り返し）", hem_width: "裾の一周（仕上がり）" }],
  // 開衿（仮の決め B-52）: 台衿と上衿の欄を、一枚衿の衿腰と衿幅として使う（後ろ中心の幅 = 衿腰 + 衿幅）
  ["bodice_sleeve_shirt", "open_collar", (v) => v >= 0.5, { stand_height: "衿腰（開衿の、折り返り線から付け線まで）", shirt_collar_width: "衿幅（開衿の、折り返って見える幅）" }],
];
// 今の値での欄の名前（変わらない欄は meta の名前）
function fieldJa(g, f, vals) {
  for (const [id, src, cond, names] of RELABEL) if (g.id === id && names[f.name] && Number.isFinite(vals[src]) && cond(vals[src], vals)) return names[f.name];
  return f.ja;
}
// 今の値で使われない欄と理由（元の欄が今のアイテムにあるものだけ）
function unusedOf(vals) {
  const out = {};
  for (const [src, cond, targets, why] of UNUSED) {
    if (!(src in vals) || !Number.isFinite(vals[src]) || !cond(vals[src], vals)) continue;
    for (const t of targets) if (t in vals && !out[t]) out[t] = typeof why === "function" ? why(vals) : why;
  }
  return out;
}
// 使わない欄を読むだけにして、理由を欄の下に書く（値は消さない）
function updateUnused() {
  const g = G(), raw = {};
  for (const f of g.fields) {
    const el = $("f-" + f.name);
    if (el) raw[f.name] = el.type === "checkbox" ? (el.checked ? 1 : 0) : parseFloat(el.value) * per(f);
  }
  const un = unusedOf(raw);
  for (const f of g.fields) {
    const el = $("f-" + f.name);
    if (!el) continue;
    const lab = el.closest("label"), why = un[f.name], nid = "un-" + f.name;
    // 名前が変わる欄（数値の欄だけ。単位の注記はない）
    const nameEl = el.type === "checkbox" ? null : lab.querySelector("span"), nm = fieldJa(g, f, raw);
    if (nameEl && RELABEL.some((r) => r[0] === g.id && r[3][f.name]) && nameEl.textContent !== nm) nameEl.textContent = nm;
    let note = $(nid);
    if (why) {
      if (el.type === "checkbox") el.disabled = true; else el.readOnly = true;
      el.setAttribute("aria-disabled", "true"); el.setAttribute("aria-describedby", nid); el.removeAttribute("aria-invalid");
      lab.classList.add("off");
      if (!note) { note = document.createElement("p"); note.className = "hint unused"; note.id = nid; lab.after(note); }
      note.textContent = why;
    } else {
      el.disabled = false; el.readOnly = false; el.removeAttribute("aria-disabled"); el.removeAttribute("aria-describedby");
      lab.classList.remove("off");
      if (note) note.remove();
    }
  }
}

// ---- 製図と描画用の線 ----
// vals は欄のままの値（保存用）、send は製図に送る値（使わない欄は既定値にして、検査で止まらないようにする）
function readValues() {
  const vals = {};
  for (const f of G().fields) {
    const el = $("f-" + f.name);
    el.removeAttribute("aria-invalid");
    const v = el.type === "checkbox" ? (el.checked ? 1 : 0) : parseFloat(el.value);
    vals[f.name] = v * per(f);
  }
  const un = unusedOf(vals);
  let bad = null;
  for (const f of G().fields) if (!un[f.name] && !Number.isFinite(vals[f.name])) bad = bad || f.name;
  return { vals, send: toSend(vals), bad };
}
function toSend(vals, g = G()) {
  const un = unusedOf(vals), send = { ...vals };
  for (const f of g.fields) if (un[f.name]) send[f.name] = f.default;
  return send;
}
function redraft() {
  updateUnused();
  const { vals, send, bad } = readValues();
  state.values[state.garment] = vals;
  sizeHint();
  state.draftOk = false;
  if (bad) { $("f-" + bad).setAttribute("aria-invalid", "true"); revealField($("f-" + bad)); $("perr").textContent = "数値を入れてください"; return false; }
  const d = call({ op: "draft", garment: state.garment, values: send });
  if (!d.ok) {
    const fe = d.field && $("f-" + d.field);
    if (fe && fe.getAttribute("aria-disabled") !== "true") { fe.setAttribute("aria-invalid", "true"); revealField(fe); }
    $("perr").textContent = d.reason;
    return false;
  }
  state.draftOk = true;
  updateCounts();
  // 子どもの号の共布ベルト: 結んだ先が 31 cm を超えると、ほどいた端が 36 cm を超える（子ども服の安全の考え方 JIS L 4129）
  {
    const v = state.values[state.garment] || {};
    if (state.garment === "dress" && figHeight("dress") && v.sash >= 0.5 && (v.sash_tail ?? 550) > 310 && !d.warnings.some((w) => w.field === "sash_tail"))
      d.warnings.push({ field: "sash_tail", reason: "子ども服の腰ひもは、ほどいた端が結ぶ所から 36 cm 以下が目安です（結んだ先を 31 cm 以下に）" });
  }
  // 子どもの号のベスト: 後ろのベルト（尾錠）は背中で引っかかるおそれがあるので注意を出す（子ども服の安全の考え方 JIS L 4129、仮の決め S-19）
  {
    const v = state.values[state.garment] || {};
    if (state.garment === "vest" && figHeight("vest") && v.vest_belt >= 0.5)
      d.warnings.push({ field: "vest_belt", reason: "子どもの号では、後ろのベルト（尾錠）は付けないのが目安です（背中のベルトやひもは遊具などに引っかかるおそれがあります）" });
  }
  $("perr").textContent = d.warnings.map((w) => w.reason).join("／");
  const fi = [];
  state.puff = !!d.fit.puff;
  if (d.fit.cap_ease_actual != null) fi.push(d.fit.puff ? `パフスリーブの袖山は袖ぐりより ${cm1(d.fit.cap_ease_actual)} cm 長くなりました（ギャザー分）。` : `袖山は袖ぐりより ${cm1(d.fit.cap_ease_actual)} cm 長く合わせました（いせ分）。`);
  if (d.fit.collar_residual != null) fi.push(`衿の付け線は衿ぐりに合わせました（差 ${cm1(d.fit.collar_residual)} cm）。`);
  // パーカー（仮の決め H-06・H-05・H-08・H-12・H-20）: フードの付け線・リブ・ファスナー・ひもの長さ
  if (state.garment === "hoodie" && d.fit.hood_base != null) fi.push(`フードの付け線は衿ぐり（${cm1(d.fit.neckline)} cm）に合わせました。裾のリブは合わせて ${cm1(d.fit.hem_rib_length)} cm（${d.fit.zip_length ? "脇ではぐ後ろ 1 枚・前 2 枚" : "脇ではぐ前・後ろの 2 枚"}。身頃の裾 ${cm1(d.fit.hem_around)} cm に伸ばして付ける）、袖口のリブは ${cm1(d.fit.cuff_rib_length)} cm です。` + (d.fit.zip_length ? `オープンファスナーは ${cm1(d.fit.zip_length)} cm（長いものは上で切って止める）。` : "") + (d.fit.cord_length ? `フードのひもは ${cm1(d.fit.cord_length)} cm くらい。` : ""));
  // カーディガン（仮の決め D-05・D-07・D-08・D-10・D-11・D-19）: 前立て・リブ・ボタン
  if (state.garment === "cardigan" && d.fit.band_length != null) fi.push((d.fit.neck_rib_length ? `前立ては 1 枚 ${cm1(d.fit.band_length)} cm（裾のリブの下から衿ぐりのリブの上まで。伸ばさずに付ける）、衿ぐりのリブは ${cm1(d.fit.neck_rib_length)} cm（衿ぐり ${cm1(d.fit.neckline)} cm に伸ばして付ける）。` : `前立ては 1 枚 ${cm1(d.fit.band_length)} cm（裾のリブの下から V あき止まりまで。伸ばさずに付ける）、衿ぐりの帯は 1 枚 ${cm1(d.fit.neck_band_length)} cm（V あき止まりと後ろ中心ではぐ 2 枚。V の線は少し、後ろの衿ぐりは伸ばして付ける）。`) + `裾のリブは合わせて ${cm1(d.fit.hem_rib_length)} cm（脇ではぐ後ろ 1 枚・前 2 枚。身頃の裾 ${cm1(d.fit.hem_around)} cm に伸ばして付ける）、袖口のリブは ${cm1(d.fit.cuff_rib_length)} cm です。ボタンは ${d.fit.band_buttons} 個（${cm1(d.fit.button_pitch)} cm おき。直径 ${cm1(d.fit.button_diameter)} cm くらい）。`);
  // トレーナー（仮の決め Q-04・Q-05・Q-07・Q-08）: ラグラン線・裄丈・リブの長さ
  if (state.garment === "sweat" && d.fit.neck_rib_length != null) fi.push((d.fit.raglan_front != null ? `ラグラン線（脇・袖下から衿ぐりまで）は前 ${cm1(d.fit.raglan_front)} cm・後ろ ${cm1(d.fit.raglan_back)} cm で、身頃と袖で同じ長さに合わせました。` : "") + `裄丈（後ろ中心から肩先を通って袖口まで）は ${cm1(d.fit.yuki)} cm。衿ぐりのリブは ${cm1(d.fit.neck_rib_length)} cm（衿ぐり ${cm1(d.fit.neckline)} cm に伸ばして付ける）、裾のリブは合わせて ${cm1(d.fit.hem_rib_length)} cm（脇ではぐ前・後ろの 2 枚。身頃の裾 ${cm1(d.fit.hem_around)} cm に伸ばして付ける）、袖口のリブは ${cm1(d.fit.cuff_rib_length)} cm です。`);
  // パーカー・カーディガンのラグラン袖（仮の決め H-21・D-21）: ラグラン線の長さと裄丈
  if ((state.garment === "hoodie" || state.garment === "cardigan") && d.fit.raglan_front != null) fi.push(`ラグラン線（脇・袖下から衿ぐりまで）は前 ${cm1(d.fit.raglan_front)} cm・後ろ ${cm1(d.fit.raglan_back)} cm で、身頃と袖で同じ長さに合わせました。裄丈（後ろ中心から肩先を通って袖口まで）は ${cm1(d.fit.yuki)} cm。` + (state.garment === "hoodie" ? "フードの付け線" : "衿ぐりの帯・リブ") + "は、袖の上の衿ぐりも通ります。");
  // T シャツのラグラン袖（仮の決め T-19）: ラグラン線の長さ
  if (state.garment === "tee" && d.fit.raglan_front != null) fi.push(`ラグラン線（脇・袖下から衿ぐりまで）は前 ${cm1(d.fit.raglan_front)} cm・後ろ ${cm1(d.fit.raglan_back)} cm で、身頃と袖で同じ長さに合わせました。`);
  // ジョガーパンツ（仮の決め G-05・G-07・G-08）: ウエストベルト・ゴム・裾のリブ・ひもの長さ
  if (state.garment === "jogger" && d.fit.waist_opening != null) fi.push(`ウエストの開きは ${cm1(d.fit.waist_opening)} cm、ウエストベルトは前 ${cm1(d.fit.waistband_front)} cm・後ろ ${cm1(d.fit.waistband_back)} cm（脇ではぐ 2 枚）` + (d.fit.waistband_length < 0.9 * d.fit.waist_opening ? "（リブ。伸ばして付ける）" : "") + `、ゴムは ${cm1(d.fit.elastic_length)} cm（重ね 2 cm 別）です。` + (d.fit.ankle_rib_length != null ? `裾のリブは片脚 ${cm1(d.fit.ankle_rib_length)} cm（伸ばして裾に付ける）。` : "裾は 3 cm 折り返して縫う（リブなし）。") + (d.fit.cord_length ? `ウエストのひもは ${cm1(d.fit.cord_length)} cm くらい。` : ""));
  // サロペットスカート（仮の決め R-03・R-07・R-08）: ウエストの開き・ゴム・肩ひもの長さ・ボタン
  if (state.garment === "salopette" && d.fit.strap_length != null) fi.push((d.fit.waist_opening != null ? `ウエストの開きは ${cm1(d.fit.waist_opening)} cm（前のベルト ${cm1(d.fit.front_belt)} cm + 後ろのベルト ${cm1(d.fit.back_belt)} cm。あきなしで、はいて着る）、後ろのゴムは ${cm1(d.fit.elastic_length)} cm（両端の縫い止め 1 cm ずつ別）です。` : `ウエストベルトは ${cm1(d.fit.front_belt)} cm（持ち出し 3 cm 別、左脇あき）、左脇のあきはウエストの縫い目から ${cm1(d.fit.side_opening)} cm（あき止まりの印まで。前の端に見返し、後ろの端に持ち出しを付ける）です。`) + `肩ひもは ${cm1(d.fit.strap_length)} cm（内側のボタンで合い、外側のボタンで 3 cm 長くなる）、ボタンは直径 ${cm1(d.fit.button_diameter)} cm くらいを 4 個です。`);
  // 巻きスカート（仮の決め A-03・A-05〜A-07）: 前の重なり・ベルト・ひも（かボタン）
  if (state.garment === "wrap" && d.fit.band_length != null) fi.push(`前スカートは前中心から ${cm1(d.fit.wrap_reach)} cm 先まであり、上前と下前は前中心を合わせて ${cm1(2 * d.fit.wrap_reach)} cm 重なります。${d.fit.wrap_ext_darts != null ? `前中心から先のダーツは ${d.fit.wrap_ext_darts} 本です（前端がダーツの位置やその手前に来るときは入れません）。` : ""}${d.fit.wrap_round_arc != null ? `前端の裾の丸みは長さ ${cm1(d.fit.wrap_round_arc)} cm で、丸みの所は縫い代の幅で裁ちます（バイアステープを 1 枚につき ${cm1(d.fit.wrap_round_tape)} cm、2 枚分）。` : ""}ウエストベルトは ${cm1(d.fit.band_length)} cm（スカートのウエストの縫い目と同じ長さ。着たときのウエストは ${cm1(d.fit.closed_waist)} cm）です。` + (d.fit.tie_long != null ? `ひもは長い方 ${cm1(d.fit.tie_long)} cm・短い方 ${cm1(d.fit.tie_short)} cm（幅 ${cm1(d.fit.tie_width)} cm）。長いひもは左脇の通し口から出して後ろを回し、右脇で結びます。` : `ボタンは直径 ${cm1(d.fit.button_diameter)} cm くらいを 2 個（外と内）。ボタンの位置を動かすと、ウエストを 2 cm ほど調節できます。`));
  // キャミソール・スリップドレス（仮の決め U-03・U-04・U-09・U-10）: 肩ひも・脇・かぶって着ること・バイアス裁ち
  if (state.garment === "camisole" && d.fit.strap_length != null) fi.push((d.fit.adjuster_size != null ? `肩ひもは ${cm1(d.fit.strap_length)} cm（仕上がり幅 ${cm1(d.fit.strap_width)} cm、縫い代は別）を 2 本。縫って返してから ${cm1(d.fit.strap_loop)} cm ずつ切り取ってリングのループにします。金具は内側の幅 ${Math.round(d.fit.adjuster_size)} mm の 8 の字カンとリングを 2 個ずつ。着たときの基準の長さは ${cm1(d.fit.strap_run)} cm で、${cm1(d.fit.strap_adjust)} cm まで長くできます（短くもできます）。前後の脇は` : `肩ひもは ${cm1(d.fit.strap_length)} cm（仕上がり幅 ${cm1(d.fit.strap_width)} cm、縫い代は別。着て合わせるための余分 3 cm を含む）を 2 本。前後の脇は`) + ` ${cm1(d.fit.side_back)} cm` + (d.fit.bust_dart > 0 ? `（前は胸ダーツ ${cm1(d.fit.bust_dart)} cm を縫ったあと）` : "") + `で同じ長さです。あきはなく、かぶって着ます（仕上がりのバスト ${cm1(d.fit.bust_round)} cm）。` + ((state.values.camisole || {}).bias_cut >= 0.5 ? "バイアス裁ち: 生地を広げて 1 枚ずつ裁ち、裾を縫う前に一晩つるして伸びを落ち着かせます。" : "") + (d.fit.tape_neck != null ? `上端はバイアステープで始末します（見返しなし）: 両折り 12.7 mm 幅のテープを、前の衿ぐりに ${cm1(d.fit.tape_neck)} cm、袖ぐりから後ろの上端のひと回りに ${cm1(d.fit.tape_round)} cm（どちらも両端の折り込みと余分 3 cm を含む。合わせて ${cm1(d.fit.tape_neck + d.fit.tape_round)} cm）。` : ""));
  // 切り替えなしのシャツワンピース（仮の決め B-48）: ボタンの数と間隔
  if (state.garment === "bodice_sleeve_shirt" && d.fit.shirt_dress_buttons) fi.push((d.fit.open_collar ? `シャツワンピースのボタンは ${d.fit.shirt_dress_buttons} 個（1 個目の折り返り止まりから同じ間隔で ${cm1(d.fit.shirt_dress_pitch)} cm）。` : `シャツワンピースのボタンは ${1 + d.fit.shirt_dress_buttons} 個（台衿 1 個 + 身頃 ${d.fit.shirt_dress_buttons} 個、台衿のボタンから同じ間隔で ${cm1(d.fit.shirt_dress_pitch)} cm）。`) + `いちばん下のボタンは裾の 15 cm 上で、そこから裾までは開きます。ウエストに縫い目はありません。`);
  // 開衿（仮の決め B-51〜B-54）: 衿の幅・付け線・1 個目のボタン
  if (state.garment === "bodice_sleeve_shirt" && d.fit.open_collar) fi.push(`開衿（オープンカラー）: 衿は台衿のない 1 枚で、後ろ中心の幅は ${cm1(d.fit.open_collar.width)} cm（衿腰 + 衿幅）。付け線は ${cm1(d.fit.open_collar.attach)} cm（片側）で、衿ぐりの後ろ中心から前中心まで（${cm1(d.fit.open_collar.neck)} cm）に付きます（持ち出しには付きません）。1 個目のボタンは衿ぐりの前中心から ${cm1(d.fit.open_collar.first)} cm 下で、そこから上は見返しごと外へ折り返します。`);
  // 前あきのワンピース（仮の決め B-38・B-39）: ボタンの数と間隔
  if (state.garment === "dress" && d.fit.dress_buttons) fi.push((d.fit.dress_collar === "shirt" ? `前あきのボタンは ${1 + d.fit.dress_buttons[0] + d.fit.dress_buttons[1]} 個（台衿 1 個 + 身頃 ${d.fit.dress_buttons[0]} 個 + スカート ${d.fit.dress_buttons[1]} 個、台衿のボタンから同じ間隔で ${cm1(d.fit.dress_button_pitch)} cm。ウエストの縫い目は 2 個のまん中）。` : `前あきのボタンは ${d.fit.dress_buttons[0] + d.fit.dress_buttons[1]} 個（身頃 ${d.fit.dress_buttons[0]} 個 + スカート ${d.fit.dress_buttons[1]} 個、間隔 ${cm1(d.fit.dress_button_pitch)} cm。ウエストの縫い目は 2 個のまん中）。`) + `いちばん下のボタンから裾までは開きます。後ろ中心は縫い合わせます（ファスナーなし）。` + ({ shirt: "衿はシャツカラー（台衿と上衿。台衿は前端まで）です。", flat: "衿はフラットカラー（丸衿。前中心まで）です。", stand: "衿はスタンドカラー（前中心で突き合わせ。持ち出しには衿が付きません）です。" }[d.fit.dress_collar] || ""));
  // フレンチスリーブのトップス（仮の決め F-08・F-09・F-17）: 頭を通す開き・袖口・後ろあき
  if (state.garment === "french" && d.fit.head_opening != null) fi.push(`頭を通す開きは ${cm1(d.fit.head_opening)} cm（衿ぐりの一周 ${cm1(d.fit.neck_front + d.fit.neck_back)} cm` + (d.fit.back_slit != null ? ` + 後ろあき ${cm1(d.fit.back_slit)} cm × 2` : "") + `。頭まわり + 2 cm = ${cm1(d.fit.head_need)} cm 以上）。` + (d.fit.back_slit != null ? "後ろあきは、ボタン 1 個（直径 1 cm くらい）と糸ループで留めます。" : "あきはなく、かぶって着ます。") + `袖口の一周は ${cm1(d.fit.armhole_round)} cm、前後の肩は ${cm1(d.fit.shoulder_seam)} cm・脇は ${cm1(d.fit.side_seam)} cm で同じ長さです。`);
  // エプロン（仮の決め E-15）: ひもの長さ・頭を通す輪・後ろの開き・ポケット
  if (state.garment === "apron" && d.fit.apron_kind) {
    const f = d.fit, sw = cm1(f.strap_width), open = f.back_open >= 0 ? `後ろは ${cm1(f.back_open)} cm 開きます` : `後ろは ${cm1(-f.back_open)} cm 重なります`;
    const head = f.head_opening != null ? `頭を通す輪は ${cm1(f.head_opening)} cm（頭まわり + 2 cm = ${cm1(f.head_need)} cm 以上）。` : "";
    fi.push(f.apron_kind === "cross" ? `肩ひもは ${cm1(f.strap_length)} cm（仕上がり幅 ${sw} cm、縫い代は別。着て合わせる余分 3 cm を含む）を 2 本。前は胸当ての上の辺の両端に、後ろは交差させて反対の脇の上の角に縫い付け、頭からかぶって着ます（結ぶひもはありません）。${head}${open}（ウエスト + 服の分 10 cm − 本体の幅）。`
      : f.apron_kind === "tie" ? `首ひもは ${cm1(f.neck_length)} cm（仕上がり幅 ${sw} cm。両端を胸当ての上の辺に縫い付ける輪）、腰ひもは ${cm1(f.tie_length)} cm を 2 本（脇の上の角に縫い付けて、後ろで結ぶ）。${head}${open}。`
      : `ベルトは ${cm1(f.belt_length)} cm（本体の上の辺と同じ長さ。仕上がり幅 ${sw} cm）、腰ひもは ${cm1(f.tie_length)} cm を 2 本（ベルトの両端に挟んで縫い、後ろで結ぶ）。${open}。`);
    if (f.apron_pocket) fi.push(`ポケットは幅 ${cm1(f.apron_pocket[0])} × 深さ ${cm1(f.apron_pocket[1])} cm を中心に 1 枚（口はウエストから ${cm1(f.apron_pocket[2])} cm 下）。`);
  }
  // スモック（仮の決め X-15）: 衿ぐりの一周とゴム・バイアステープ・ラグラン線・袖口のゴム・ポケット
  if (state.garment === "smock" && d.fit.neck_round != null) {
    const f = d.fit;
    fi.push(`平らに伸ばした衿ぐりの一周は ${cm1(f.neck_round)} cm（頭まわり + 2 cm = ${cm1(f.head_need)} cm 以上）。衿ぐりはバイアステープ ${cm1(f.neck_tape)} cm（両折り 18 mm 幅）をゴム通しにして、ゴムで絞ります（ゴムの長さの目安は ${cm1(f.neck_elastic)} cm = 首回り × 1.3。首に当てて、きつくない長さに合わせます）。ひも・ボタンはなく、かぶって着ます。ラグラン線は身頃と袖で ${cm1(f.smock_raglan)} cm、前後の脇は ${cm1(f.side_seam)} cm、袖下は ${cm1(f.smock_underarm)} cm です。`
      + (f.cuff_elastic != null ? `袖口は折り代をゴム通しにして絞ります（ゴムの長さの目安は、長袖の手首で ${cm1(f.cuff_elastic)} cm。半袖は腕に巻いて決めます）。` : "袖口は三つ折りで、ゴムは通しません。"));
    if (f.smock_pocket) fi.push(`ポケットは幅 ${cm1(f.smock_pocket[0])} × 深さ ${cm1(f.smock_pocket[1])} cm を前身頃の左右に 1 枚ずつ（口はウエストから ${cm1(f.smock_pocket[2])} cm 下）。`);
  }
  // レギンス・スパッツ（仮の決め Y-15）: 仕上がりの大きさ・ウエストのゴム・股下と股ぐり・はくときに伸ばす倍率
  if (state.garment === "leggings" && d.fit.waist_edge != null) {
    const f = d.fit;
    fi.push(`よく伸びるニット用です。仕上がりのヒップは ${cm1(f.hip_round)} cm（体より小さく作り、生地が伸びて体に沿います）、裾の一周は ${cm1(f.leggings_hem)} cm。パーツは 1 つで、左右対称に 2 枚裁ちます（脇に縫い目はありません。股ぐりの合印が 1 つの側が前、2 つの側が後ろ）。ウエストは上の辺 ${cm1(f.waist_edge)} cm を ${cm1(f.leggings_casing)} cm 折り返してゴムをくるみます（ゴムの長さの目安は ${cm1(f.waist_elastic)} cm = ウエスト × 0.9、重ねる分は別。ひもは使いません）。股下の縫い目は ${cm1(f.inseam)} cm（前側と後ろ側で同じ）、股ぐりは前 ${cm1(f.crotch_front)} cm・後ろ ${cm1(f.crotch_back)} cm です。はくときに、ウエストは ${f.pull_waist.toFixed(2)} 倍に伸び、${f.pull_hem > 1 ? `裾はかかとを通すのに ${f.pull_hem.toFixed(2)} 倍に伸びます` : "裾は伸ばさなくても足が通ります"}（目安。1.7 倍より伸びる生地を使います）。`);
  }
  // 帽子（仮の決め Z-15）: かぶり口・トップ・サイド・ブリムの大きさと、裁つ枚数
  if (state.garment === "hat" && d.fit.head_line != null) {
    const f = d.fit;
    fi.push(`かぶり口（頭まわりの線）は ${cm1(f.head_line)} cm（頭まわり + ゆとり）。トップは縦 ${cm1(f.hat_top_len)} × 横 ${cm1(f.hat_top_wid)} cm のだ円（一周 ${cm1(f.hat_top_round)} cm）、サイドは高さ ${cm1(f.hat_height)} cm の帯（前後 2 枚）、ブリム（つば）は幅 ${cm1(f.hat_brim)} cm（前後 2 枚。外側の一周 ${cm1(f.hat_brim_outer)} cm、かぶったときの先から先まで およそ ${cm1(f.hat_span)} cm）。かぶりの深さの目安は ${cm1(f.hat_depth)} cm です。表と裏を同じ型紙で裁ちます（トップ 2 枚・サイド 4 枚・ブリム 4 枚。裏を別の生地にするときは半分ずつ）。接着芯は表のブリム 2 枚に貼ります。あごひも・ゴム・ボタン・金具は使いません。`);
  }
  // チューリップハット（仮の決め TH-15）: かぶり口・パネルの大きさ・裾の一周・てっぺんの角と、裁つ枚数
  if (state.garment === "tulip" && d.fit.tulip_panel != null) {
    const f = d.fit;
    fi.push(`かぶり口（頭まわりの線）は ${cm1(f.head_line)} cm（頭まわり + ゆとり）。型紙はパネル 1 つで、頭まわりの線での幅は ${cm1(f.tulip_panel)} cm（かぶり口 ÷ ${f.tulip_panels}）、てっぺんから裾のまん中まで ${cm1(f.tulip_length)} cm（クラウンの深さ ${cm1(f.tulip_crown)} cm + つばの幅 ${cm1(f.tulip_brim)} cm）、はぎ目の長さは ${cm1(f.tulip_seam)} cm です。裾の一周は ${cm1(f.tulip_hem)} cm（かぶったときの先から先まで およそ ${cm1(f.tulip_span)} cm、つばはかぶり口から およそ ${cm1(f.tulip_drop)} cm 下がります）。クラウンは、てっぺんから ${cm1(f.tulip_dome)} cm が丸み（${f.tulip_straight > 0 ? `半球を ${f.tulip_panels} つに割った形。その下 ${cm1(f.tulip_straight)} cm は、はぎ目がまっすぐ` : "かぶり口の 4 分の 1 より浅いので、半球を縮めた形"}）で、てっぺんに集まる角は ${f.tulip_panels} 枚で ${f.tulip_tip_total.toFixed(0)}° です（360° より小さい分だけ、てっぺんが少しとがります）。表と裏を同じ型紙で裁ちます（表 ${f.tulip_panels} 枚・裏 ${f.tulip_panels} 枚。裏を別の生地にするときは ${f.tulip_panels} 枚ずつ）。接着芯は使いません。あごひも・ゴム・ボタン・金具は使いません。`);
  }
  // ベビーの帽子（仮の決め BH-15）: かぶり口・パネルの大きさ・裾の一周・つばの下がりと、裁つ枚数。留め具がないこと
  if (state.garment === "babyhat" && d.fit.bhat_panel != null) {
    const f = d.fit;
    fi.push(`織物用です。かぶり口（頭まわりの線）は ${cm1(f.head_line)} cm（頭まわり + ゆとり）。型紙はパネル 1 つで、頭まわりの線での幅は ${cm1(f.bhat_panel)} cm（かぶり口 ÷ ${f.bhat_panels}）、てっぺんから裾のまん中まで ${cm1(f.bhat_length)} cm（クラウンの深さ ${cm1(f.bhat_crown)} cm + つばの幅 ${cm1(f.bhat_brim)} cm）、はぎ目の長さは ${cm1(f.bhat_seam)} cm です。裾の一周は ${cm1(f.bhat_hem)} cm（かぶったときの先から先まで およそ ${cm1(f.bhat_span)} cm、つばはかぶり口から およそ ${cm1(f.bhat_drop)} cm 下がります。目にかからないか、かぶせて確かめてください）。クラウンは、てっぺんから ${cm1(f.bhat_dome)} cm が丸み（${f.bhat_straight > 0 ? `半球を ${f.bhat_panels} つに割った形。その下 ${cm1(f.bhat_straight)} cm は、はぎ目がまっすぐ` : "かぶり口の 4 分の 1 より浅いので、半球を縮めた形"}）です。形の式は、アイテム「帽子（6 枚はぎのチューリップハット）」と同じで、クラウンを浅く、つばを短くしてあります。表と裏を同じ型紙で裁ちます（表 ${f.bhat_panels} 枚・裏 ${f.bhat_panels} 枚。裏を別の生地にするときは ${f.bhat_panels} 枚ずつ）。接着芯は使いません。あごひも・あごゴム・結ぶひも・スナップ・面ファスナー・てっぺんのボタンやポンポンは使いません（留め具は 1 つもありません）。`);
  }
  // ベビーベスト（仮の決め BV-15）: 仕上がりの胸囲・着丈・肩・袖ぐり・衿ぐりと、裁つ枚数。留め具がないこと
  if (state.garment === "babyvest" && d.fit.bvest_chest != null) {
    const f = d.fit;
    fi.push(`織物用です。仕上がりの胸囲は ${cm1(f.bvest_chest)} cm（胸囲 + ゆとり。服の上から着る分）、身幅は ${cm1(f.bvest_width)} cm、着丈は ${cm1(f.bvest_length)} cm（背丈 + ウエストから裾まで。後ろの衿ぐりの中心から）、肩幅は ${cm1(f.bvest_shoulder)} cm（肩の縫い目 ${cm1(f.bvest_shoulder_seam)} cm）、脇の長さは ${cm1(f.bvest_side)} cm です。袖ぐりの一周は ${cm1(f.bvest_armhole_round)} cm、衿ぐりの一周は ${cm1(f.bvest_neck_round)} cm（前中心で突き合わせたとき。衿ぐりの幅 ${cm1(f.bvest_neck_width)} cm は胸囲から決まります）で、前の衿ぐりは後ろより ${cm1(f.bvest_front_drop)} cm 下がります。パーツは 後ろ身頃（左右つないだ形）と 前身頃の 2 つで、表と裏を同じ型紙で裁ちます（後ろ 2 枚・前 4 枚。裏を別の生地にするときは半分ずつ）。前は中心で突き合わせて、留めずに羽織ります。ボタン・スナップ・ひも・リボン・面ファスナー・フードは使いません。接着芯は使いません。`);
  }
  // かぼちゃパンツ（仮の決め BL-15）: 仕上がりのヒップ・脇の丈・ゴムの長さの目安
  if (state.garment === "bloomers" && d.fit.bloomers_side != null) {
    const f = d.fit;
    fi.push(`織物用です。仕上がりのヒップは ${cm1(f.hip_round)} cm（ヒップ + ゆとり。おむつの分とふくらみ）、脇の丈は ${cm1(f.bloomers_side)} cm（型紙の股上 ${cm1(f.bloomers_depth)} cm + 股下）。パーツは 1 つで、左右対称に 2 枚裁ちます（脇に縫い目はありません。股ぐりの合印が 1 つの側が前、2 つの側が後ろ）。ウエストは上の辺 ${cm1(f.waist_edge)} cm を ${cm1(f.bloomers_casing)} cm 折り返してゴムを通します（ゴムの長さの目安は ${cm1(f.waist_elastic)} cm = ウエスト × 0.9、重ねる分は別）。裾は一周 ${cm1(f.bloomers_hem)} cm を ${cm1(f.bloomers_hem_fold)} cm の三つ折りにしてゴムを通します（ゴムの長さの目安は片脚 ${cm1(f.bloomers_leg_elastic)} cm、重ねる分は別。太ももに巻いて、きつくない長さに合わせます）。股下の縫い目は ${cm1(f.inseam)} cm（前側と後ろ側で同じ）、股ぐりは前 ${cm1(f.crotch_front)} cm・後ろ ${cm1(f.crotch_back)} cm です。ひも・ボタン・スナップ・金具は使いません。`);
  }
  // スタイ（仮の決め ST-15）: 留めたときの衿ぐり・全体の大きさ・留め具
  if (state.garment === "stai" && d.fit.stai_neck_round != null) {
    const f = d.fit;
    fi.push(`織物用です。面ファスナーの中心どうしを重ねて留めたときの衿ぐりの一周は ${cm1(f.stai_neck_round)} cm（首回り + ゆとり。首との間に大人の指が 2 本入るのが目安）、衿ぐりの円の直径は ${cm1(f.stai_neck_dia)} cm。全体は 幅 ${cm1(f.stai_wid)} × 高さ ${cm1(f.stai_hgt)} cm、丈（衿ぐりの前中心から下の端まで）は ${cm1(f.stai_length)} cm、首に回る帯の幅は ${cm1(f.stai_strap)} cm です（幅は ${cm1(Math.ceil(f.stai_width_min / 5) * 5)}〜${cm1(Math.floor(f.stai_width_max / 5) * 5)} cm の間で作れます）。パーツは 1 つで、表と裏を同じ型紙で 1 枚ずつ裁ちます（左右が同じ形）。留め具は、縫い付ける面ファスナー（${cm1(f.stai_tape)} cm 角）だけです: 型紙の四角の印は 1 つで、表布も裏布も、布の表を見て左の帯の先に付けます（表布にかたい面、裏布にやわらかい面）。ひも・リボン・ボタン・スナップは使いません。寝かせるとき・目を離すときは、必ず外します。`);
  }
  $("fitinfo").textContent = fi.join(" ");
  const ap = applyOps(d.pieces, state.garment);
  d.pieces = ap.pieces;
  if (!ap.ok) msg("足した・消した点のうち、今の形に合わないものは使っていません。", true);
  d.pieces.forEach((p) => { p.handles = handlesOf(p); });
  const grew = state.draft && state.draft.garment === state.garment && state.draft.pieces.length !== d.pieces.length;
  d.garment = state.garment;
  state.draft = d;
  state.gradeCache = {};
  state.marker && (state.marker.stale = true);
  rebuild();
  outBadge();
  if (grew) fit(); // 段数などでパーツの数が変わったら全体を見せる
  return true;
}
function rebuild(live) {
  if (!state.draft) return;
  const pieces = state.draft.pieces.map(edited);
  const r = call({ op: "render", seam: state.draft.seam, seam_edges: seamEdges(state.garment), pieces: pieces.map(({ name, paths, labels }) => ({ name, paths, labels })) });
  if (!r.ok) { msg(r.reason, true); return; }
  const parts = r.parts.map((p, i) => {
    const pc = pieces[i], src = state.draft.pieces[i];
    const handles = src.handles.map((h) => { const [a, b] = h.refs[0]; return { ...h, piece: pc.name, pos: pc.paths[a].pts[b].slice() }; });
    const n0s = pc.paths.filter((q) => q.role === "Stitch").map((q) => q.n0 || q.pts.length);
    return { ...p, paths: pc.paths, n0s, edited: pc.edited, handles, ja: (p.labels[0] && p.labels[0].ja) || p.name };
  });
  for (const p of parts) p.userNotch = userNotchesOf(p, notchList());
  state.geo = { parts };
  if (state.sel && state.sel.kind === "line") {
    state.sel.a = state.sel.a.filter(segOf); state.sel.b = state.sel.b.filter(segOf);
    if (!state.sel.a.length && !state.sel.b.length) state.sel = null;
  }
  if (state.marker) state.marker.stale = true;
  if (!live) computeGrades();
  $("undo").disabled = !state.undo.length; $("redo").disabled = !state.redo.length;
  draw(); propPane(); markPane();
  autosave();
}

// ---- グレーディング ----
// 号ごとの値 = 今の値 + (サイズ表のその号 − 基準の号)。基準は選んでいる号、「自分の寸法」なら表で最も近い号。
// 最初に選ぶ行（仮の決め Z-12）: 号の表に「9」のないアイテム（帽子）は、メタの default_size
const defSize = (g) => (g && g.default_size) || "9";
// 子どもの号の扱い（安全のひとこと・完成形の差し替え・イメージ図の体つき）をする表: 子ども（k）とベビー（b。仮の決め BL-12・BL-13）
const kidTable = (t) => t === "k" || t === "b";
function baseSize(g = G()) {
  const cur = state.values[g.id] || {};
  const s = state.size[g.id] || defSize(g);
  const row = g.sizes.find((r) => r.name === s) || (s === "custom" && sizeRow(g.id));
  if (row) return row;
  // 自分の寸法: 表の行とどれも持つ項目（今の値があるもの）だけで比べて、最も近い行
  const common = Object.keys(g.sizes[0].values).filter((k) => g.sizes.every((r) => k in r.values) && Number.isFinite(cur[k]));
  let best = g.sizes[0], bd = Infinity;
  for (const r of g.sizes) {
    const d = common.reduce((a, k) => a + Math.abs(cur[k] - r.values[k]), 0);
    if (d < bd) { bd = d; best = r; }
  }
  return best;
}
// 号の表示名（「9 号」「紳士 M」「子ども 120」）と、グレーディングの色（表の中の順で 6 色）
function sizeLabel(name, g = G()) {
  if (name === "custom") return "自分の寸法";
  const r = g.sizes.find((x) => x.name === name);
  return r ? r.label : `${name} 号`;
}
const GCOLS = ["var(--g5)", "var(--g7)", "var(--g9)", "var(--g11)", "var(--g13)", "var(--g15)"];
function gcolOf(name) {
  const g = G(), r = g.sizes.find((x) => x.name === name);
  if (!r) return "var(--mute)";
  return GCOLS[g.sizes.filter((x) => x.table === r.table).indexOf(r)] || "var(--mute)";
}
const sameShape = (a, b) => a.paths.length === b.paths.length && a.paths.every((p, i) => p.pts.length === b.paths[i].pts.length);
function computeGrades() {
  state.grades = null;
  if (!state.grade || !state.draft) return;
  const g = G(), cur = state.values[g.id] || {}, base = baseSize();
  const out = [];
  for (const row of g.sizes.filter((r) => r.table === base.table)) {
    const vals = { ...cur };
    // ポケット深さは号で変えない（子どもの号の既定の差で 8 cm を下回らないように、B-29）
    for (const [k, v] of Object.entries(row.values)) if (Number.isFinite(cur[k]) && k !== "pocket_depth") vals[k] = cur[k] + (v - base.values[k]);
    const ck = JSON.stringify(vals);
    let d = state.gradeCache[ck];
    if (!d) { d = call({ op: "draft", garment: g.id, values: toSend(vals) }); state.gradeCache[ck] = d; }
    if (!d.ok) { out.push({ size: row.name, error: d.reason }); continue; }
    const ap = applyOps(d.pieces, g.id);
    let mismatch = !ap.ok;
    const pieces = ap.pieces.map((pc, i) => {
      const ref = state.draft.pieces[i];
      if (ref && ref.name === pc.name && sameShape(pc, ref)) return edited(pc);
      mismatch = true; return { ...pc, edited: false };
    });
    const r = call({ op: "render", seam: d.seam, seam_edges: mismatch ? {} : seamEdges(g.id), pieces: pieces.map(({ name, paths, labels }) => ({ name, paths, labels })) });
    if (!r.ok) { out.push({ size: row.name, error: r.reason }); continue; }
    if (!mismatch) for (const p of r.parts) p.userNotch = userNotchesOf(p, notchList(g.id));
    // 仕上がり寸法（V-08）が製図の点（paths）も読むので、名前で付けておく
    for (const p of r.parts) { const pc = pieces.find((q) => q.name === p.name); if (pc) p.paths = pc.paths; }
    out.push({ size: row.name, parts: r.parts, mismatch, vals });
  }
  state.grades = out;
}
// 号のパーツを、今のパーツの外接矩形の左下に合わせるずらし量（仮の基準）
function gradeShift(part) {
  const cur = state.geo.parts.find((p) => p.name === part.name);
  if (!cur) return [0, 0];
  const a = bboxOf(cur.stitch), b = bboxOf(part.stitch);
  return [a.x0 - b.x0, a.y0 - b.y0];
}
function legend() {
  const el = $("glegend");
  if (!state.grade || !state.grades) { el.hidden = true; return; }
  el.hidden = false;
  // 製図できない号（肩を落とす量がその号の身幅に入らない、など）は、理由を凡例に出す（仮の決め V-16。最初の 1 つは文で、ほかは号の名前に重ねると出る）
  const bad = state.grades.filter((x) => x.error);
  el.innerHTML = state.grades.map((x) => `<span${x.error ? ` title="${esc(x.error)}"` : ""}><i style="border-color:${gcolOf(x.size)}"></i>${esc(sizeLabel(x.size))}${x.error ? "（製図できません）" : x.mismatch ? "（点の編集なし）" : ""}</span>`).join("") +
    (bad.length ? `<span id="gwhy" style="flex-basis:100%;color:var(--cut)">${esc(sizeLabel(bad[0].size))}が製図できない理由: ${esc(bad[0].error)}${bad.length > 1 ? `（ほか ${bad.length - 1} つの号も製図できません。号で変わるのはサイズ表の項目だけなので、ほかの欄は今の値のままです）` : ""}</span>` : "") +
    `<span style="color:var(--mute)">基準: 各パーツの左下（仮）。号で変わるのはサイズ表の項目だけ</span>`;
}

// ---- 表示 ----
const cv = $("cv");
let W = 1, H = 1;
const toScreen = ([x, y]) => [(x - state.view.cx) * state.view.s + W / 2, (state.view.cy - y) * state.view.s + H / 2];
const toWorld = (sx, sy) => [(sx - W / 2) / state.view.s + state.view.cx, state.view.cy - (sy - H / 2) / state.view.s];
const dpath = (pts, closed) => pts.map((p, i) => { const [x, y] = toScreen(p); return (i ? "L" : "M") + x.toFixed(1) + " " + y.toFixed(1); }).join("") + (closed ? "Z" : "");
function bboxOf(pts) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const [x, y] of pts) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
  return { x0, y0, x1, y1 };
}
function fit() {
  if (!state.geo) return;
  const b = bboxOf(state.geo.parts.flatMap((r) => r.cut.length ? r.cut : r.stitch));
  const pad = 40;
  state.view.s = Math.min((W - pad * 2) / (b.x1 - b.x0), (H - pad * 2) / (b.y1 - b.y0));
  state.view.cx = (b.x0 + b.x1) / 2; state.view.cy = (b.y0 + b.y1) / 2;
  draw();
}
function dimLine(a, b, off, horiz) {
  let [ax, ay] = toScreen(a), [bx, by] = toScreen(b);
  if (horiz) { ay = by = Math.max(ay, by) + off; } else { ax = bx = Math.min(ax, bx) - off; }
  const val = horiz ? Math.abs(b[0] - a[0]) : Math.abs(b[1] - a[1]);
  const mx = (ax + bx) / 2, my = (ay + by) / 2, t = horiz ? 4 : 0, u = horiz ? 0 : 4;
  return `<path d="M${ax} ${ay}L${bx} ${by}M${ax - u} ${ay - t}l${2 * u} ${2 * t}M${bx - u} ${by - t}l${2 * u} ${2 * t}" stroke="var(--mute)" fill="none"/>` +
    `<text x="${horiz ? mx : mx - 6}" y="${horiz ? my - 5 : my}" font-size="12" fill="var(--mute)" text-anchor="middle" ${horiz ? "" : `transform="rotate(-90 ${mx - 6} ${my})"`}>${cm1(val)} cm</text>`;
}
function grid() {
  if (!state.layers.grid) return "";
  const [wx0, wy1] = toWorld(0, 0), [wx1, wy0] = toWorld(W, H);
  let s = "";
  for (const [step, col] of [[10, "var(--g1)"], [100, "var(--g2)"]]) {
    if (step * state.view.s < 6) continue;
    let d = "";
    for (let x = Math.ceil(wx0 / step) * step; x <= wx1; x += step) { const [sx] = toScreen([x, 0]); d += `M${sx.toFixed(1)} 0V${H}`; }
    for (let y = Math.ceil(wy0 / step) * step; y <= wy1; y += step) { const [, sy] = toScreen([0, y]); d += `M0 ${sy.toFixed(1)}H${W}`; }
    s += `<path d="${d}" stroke="${col}" stroke-width="1"/>`;
  }
  return s;
}
function draw() {
  if (!state.geo) return;
  const L = state.layers;
  let s = grid();
  if (state.grade && state.grades) for (const gs of state.grades) {
    if (!gs.parts) continue;
    for (const p of gs.parts) {
      const [dx, dy] = gradeShift(p);
      s += `<path d="${dpath(p.stitch.map(([x, y]) => [x + dx, y + dy]), true)}" fill="none" stroke="${gcolOf(gs.size)}" stroke-width="1.2" pointer-events="none"/>`;
      for (const un of p.userNotch || []) s += `<path d="${dpath(un.line.map(([x, y]) => [x + dx, y + dy]))}" stroke="${gcolOf(gs.size)}" stroke-width="1.2" pointer-events="none"/>`;
    }
  }
  for (const r of state.geo.parts) {
    const sel = state.sel && state.sel.piece === r.name && state.sel.kind === "piece";
    const off = skipped(r.name);
    if (off) s += `<g opacity="0.35">`;
    s += `<path data-piece="${esc(r.name)}" d="${dpath(r.stitch, true)}" fill="${sel ? "var(--sel)" : "transparent"}" fill-opacity="${sel ? 0.12 : 0}" stroke="none"/>`;
    if (L.cut && r.cut.length) s += `<path d="${dpath(r.cut, true)}" fill="none" stroke="var(--cut)" stroke-width="1" pointer-events="none"/>`;
    if (L.stitch) s += `<path d="${dpath(r.stitch, true)}" fill="none" stroke="${sel ? "var(--sel)" : "var(--stitch)"}" stroke-width="${sel ? 2.2 : 1.6}" pointer-events="none"/>`;
    if (L.dart) for (const p of r.darts) s += `<path d="${dpath(p)}" fill="none" stroke="var(--blue)" stroke-dasharray="5 3" pointer-events="none"/>`;
    if (L.notch) for (const p of r.notch) s += `<path d="${dpath(p)}" stroke="var(--stitch)" stroke-width="1.6" fill="none" pointer-events="none"/>`;
    // 輪の印（後ろ中心）と「わ」
    for (const p of r.foldmark || []) s += `<path d="${dpath(p)}" stroke="var(--blue)" stroke-width="1.2" fill="none" pointer-events="none"/>`;
    if ((r.foldmark || []).length) { const [a, b] = r.foldmark[0], q = toScreen([a[0] + 6, (a[1] + b[1]) / 2]); s += `<text x="${q[0].toFixed(1)}" y="${q[1].toFixed(1)}" fill="var(--blue)" font-size="13" pointer-events="none">わ</text>`; }
    if (L.notch) for (const un of r.userNotch || []) s += `<path d="${dpath(un.line)}" stroke="var(--sel)" stroke-width="2" fill="none" pointer-events="none"/>`;
    if (L.grain) for (const p of r.grain) {
      const [a, z] = [toScreen(p[0]), toScreen(p[p.length - 1])];
      const vx = z[0] - a[0], vy = z[1] - a[1], l = Math.hypot(vx, vy) || 1, ux = vx / l, uy = vy / l, k = 9;
      const hd = (q, g) => `M${q[0] - g * ux * k + uy * k * 0.45} ${q[1] - g * uy * k - ux * k * 0.45}L${q[0]} ${q[1]}L${q[0] - g * ux * k - uy * k * 0.45} ${q[1] - g * uy * k + ux * k * 0.45}`;
      s += `<path d="M${a[0]} ${a[1]}L${z[0]} ${z[1]}${hd(z, 1)}${hd(a, -1)}" fill="none" stroke="var(--blue)" pointer-events="none"/>`;
    }
    if (L.dim) {
      const b = bboxOf(r.stitch);
      s += dimLine([b.x0, b.y0], [b.x1, b.y0], 22, true) + dimLine([b.x0, b.y0], [b.x0, b.y1], 22, false);
    }
    if (L.label) for (const lb of r.labels) {
      const [lx, ly] = toScreen(lb.at);
      const fs = Math.max(10, Math.min(22, 18 * state.view.s));
      s += `<text x="${lx}" y="${ly}" font-size="${fs.toFixed(1)}" font-weight="600" text-anchor="middle" fill="var(--stitch)" stroke="var(--canvas)" stroke-width="4" paint-order="stroke" pointer-events="none">${esc(lb.ja)}${r.edited ? " *" : ""}</text>`;
    }
    if (off) s += `</g>`;
  }
  if (state.sel && state.sel.kind === "line") for (const [grp, col] of [["a", "var(--sel)"], ["b", "var(--lineb)"]]) {
    for (const ref of state.sel[grp]) { const sg = segOf(ref); if (sg) s += `<path d="${dpath(sg.pts)}" fill="none" stroke="${col}" stroke-width="5" stroke-opacity="0.75" stroke-linecap="round" pointer-events="none"/>`; }
  }
  const ms = state.measure;
  if (ms.length) {
    const w = ms[1] || state.hover || ms[0];
    const [a, b] = [toScreen(ms[0]), toScreen(w)];
    const dist = Math.hypot(w[0] - ms[0][0], w[1] - ms[0][1]);
    s += `<path d="M${a[0]} ${a[1]}L${b[0]} ${b[1]}" stroke="var(--sel)" stroke-width="1.5" stroke-dasharray="6 4"/>`;
    s += `<circle cx="${a[0]}" cy="${a[1]}" r="4" fill="var(--sel)"/><circle cx="${b[0]}" cy="${b[1]}" r="4" fill="var(--sel)"/>`;
    s += `<g transform="translate(${(a[0] + b[0]) / 2 + 8} ${(a[1] + b[1]) / 2 - 8})"><rect x="-4" y="-16" width="84" height="22" rx="4" fill="var(--chrome2)" stroke="var(--sel)"/><text x="38" y="0" font-size="13" font-weight="600" text-anchor="middle" fill="var(--ink)">${cm1(dist)} cm</text></g>`;
  }
  if (L.handle) {
    state.geo.parts.forEach((r, pi) => r.handles.forEach((h, hi) => {
      const z = (h.small ? 3 : 4.5) * (COARSE ? 1.5 : 1);
      const [x, y] = toScreen(h.pos);
      const on = state.sel && state.sel.kind === "handle" && state.sel.piece === r.name && state.sel.hi === hi;
      const moved = Math.hypot(h.pos[0] - h.orig[0], h.pos[1] - h.orig[1]) > 1e-6;
      s += `<rect data-h="${pi}:${hi}" x="${x - z}" y="${y - z}" width="${2 * z}" height="${2 * z}" fill="${on ? "var(--sel)" : moved ? "var(--cut)" : "var(--canvas)"}" stroke="var(--sel)" stroke-width="1.4" style="cursor:${state.tool === "select" ? "move" : "inherit"}"/>`;
    }));
  }
  cv.innerHTML = s;
  legend();
  $("sz").textContent = Math.round(state.view.s * 100) + "%";
}

// フレア袖・前あきの切り替え（0 ⇔ 0 以外）で線の点の数が変わるので、そのパーツの点の編集・足し消し・合印を捨てる
// cut（mm）を渡すと、その値をまたいだときも（脇線の点の数が変わる）同じように捨てる
const FRONT_YOKE_PIECES = ["FrontBodice", "ShirtYoke", "FrontFacingLong", "FrontFacingRight", "FrontFacing"];
const PLACKET_PIECES = ["FrontBodice", "FrontFacingLong", "FrontFacingRight", "FrontPlacket"];
const DARTLESS_PIECES = ["FrontBodice", "BackBodice", "FrontBodiceLining", "BackBodiceLining", "FrontFacingLong", "FrontFacingRight", "FrontJacketLining", "BackJacketLining"];
// 欄を入れ切りしたときに形が変わるパーツ: [欄, パーツ, メッセージに書く所, cut]。パーツが足りないと、形が変わったあとに前の点の編集が残る
// （ジャケットの欄は web/test/smoke.mjs で、入れ切りして実際に変わるパーツと比べている）
const SHAPE_TOGGLES = [
  ["sleeve_flare", ["Sleeve"], "袖口"],
  ["front_tuck", ["FrontPants"], "前パンツ"],
  ["back_yoke", ["BackPants"], "後ろパンツ"],
  ["turn_up", ["FrontPants", "BackPants"], "裾"],
  ["skirt_flare", ["DressFrontSkirt", "DressBackSkirt", "DressFrontLining", "DressBackLining", "DressFrontSkirtHalf"], "スカート"],
  ["side_pocket", ["FrontPants"], "脇"],
  ["elastic_waist", ["FrontPants", "BackPants"], "ウエスト"],
  ["pocket_round", ["Pocket", "BackPocket", "ChestPocket"], "ポケット"],
  ["slit_length", ["BackSkirt"], "後ろ中心"],
  ["back_vent", ["BackBodice", "BackJacketLining"], "後ろ中心"],
  ["hem_flare", ["FrontBodice", "BackBodice", "FrontJacketLining", "BackJacketLining"], "脇と裾"],
  ["coat_side_slit", ["FrontBodice", "BackBodice", "FrontJacketLining", "BackJacketLining"], "脇の裾"],
  ["shirt_side_slit", ["FrontBodice", "BackBodice"], "脇の裾"],
  ["yoke_depth", ["FrontSkirt", "BackSkirt"], "腰まわり"],
  ["cuff_height", ["Sleeve"], "袖口"],
  ["sleeve_vent", ["UpperSleeve", "UnderSleeve"], "袖口"],
  ["two_piece_sleeve", ["Sleeve", "SleeveLining", "UpperSleeve", "UnderSleeve", "UpperSleeveLining", "UnderSleeveLining"], "袖"],
  ["tank", ["TeeSleeve", "FrontTee", "BackTee"], "袖と身頃"],
  ["shoulder_drop", ["TeeSleeve", "FrontTee", "FrontHoodie", "FrontCardigan", "BackTee"], "袖と身頃"],
  // トレーナー（仮の決め Q-06）: ラグラン袖とふつうの袖で、袖と身頃の線が変わる
  ["sweat_raglan", ["TeeSleeve", "FrontTee", "BackTee"], "袖と身頃"],
  // パーカー・カーディガンのラグラン袖（仮の決め H-21・D-21）: 袖と身頃のほか、フードの付け線の合印、衿ぐりの帯・リブの長さと合印が変わる
  ["hoodie_raglan", ["TeeSleeve", "FrontTee", "FrontHoodie", "BackTee", "Hood", "HoodGusset"], "袖と身頃とフード"],
  ["cardigan_raglan", ["TeeSleeve", "FrontCardigan", "BackTee", "CardiganNeckBand", "CardiganNeckRib"], "袖と身頃と衿ぐりの帯"],
  // カーディガン（仮の決め D-09・D-12）: V ネックと丸首で、前身頃の衿ぐりと前立ての長さが変わる
  ["v_neck", ["FrontCardigan", "CardiganBand", "CardiganNeckBand", "CardiganNeckRib"], "前身頃の衿ぐりと前立て"],
  // パーカー（仮の決め H-07・H-08）: 前あきは前身頃・ポケットが左右に分かれ、まちを入れるとフードの脇が小さくなる
  ["front_zip", ["FrontTee", "FrontHoodie", "KangarooPocket", "KangarooHalf"], "前身頃とポケット"],
  ["hood_gusset", ["Hood", "HoodGusset"], "フード"],
  // ジョガーパンツ（仮の決め G-07・G-14）: ウエストベルト（前・後ろ）をリブにすると長さが変わる
  ["waist_rib", ["JoggerWaistFront", "JoggerWaistBack"], "ウエストベルト"],
  // 裾のリブなし（仮の決め G-18・G-19）: 脚が裾の折り代つきの形（膝は 裾 + 4 cm）に変わり、裾のリブがなくなる
  ["no_rib", ["FrontPants", "BackPants", "AnkleRib"], "脚と裾"],
  // サロペットスカート（仮の決め R-07・R-10）: 後ろ当てを付けるとベルトが一周の 1 種になり、肩ひもが短くなる。交差をやめても肩ひもが短くなる
  ["back_bib", ["SalopetteFrontBelt", "SalopetteBackBelt", "SalopetteBelt", "BackBib", "Strap"], "ベルトと肩ひも"],
  ["strap_cross", ["Strap"], "肩ひも"],
  // 巻きスカート（仮の決め A-06・A-07）: ひもをやめると、ベルトの印がひも通し口からボタンとボタン穴に変わり、ひもがなくなる
  ["wrap_tie", ["Waistband", "WrapTieLong", "WrapTieShort"], "ベルトとひも"],
  // フレンチスリーブのトップス（仮の決め F-09）: 後ろあきを付ける・なくすと、後ろ見返しの形と、後ろ身頃・後ろ見返しの印が変わる
  ["french_slit", ["FrenchBack", "FrenchBackFacing"], "後ろ身頃と後ろ見返し"],
  // エプロン（仮の決め E-07〜E-09）: 腰エプロンは本体が長方形になり、ひもが入れ替わる。結ぶ形はひもが入れ替わる。ポケットは本体の印
  ["apron_waist", ["ApronBody", "ApronStrap", "ApronNeckStrap", "ApronTie", "ApronBelt"], "本体とひも"],
  ["apron_tie", ["ApronStrap", "ApronNeckStrap", "ApronTie"], "ひも"],
  ["apron_pocket", ["ApronBody", "ApronPocket"], "本体とポケット"],
  // スモック（仮の決め X-10）: ポケットを付ける・なくすと、前身頃の印とポケットのパーツが変わる
  ["smock_pocket", ["SmockFront", "SmockPocket"], "前身頃とポケット"],
  // キャミソール（仮の決め U-07）: 胸ダーツを付ける・なくすと、前身頃の脇の長さとダーツの線が変わる
  ["cami_dart", ["CamiFront", "CamiFrontFacing"], "前身頃と前見返し"],
  // キャミソール（仮の決め U-21・U-23）: バイアステープの始末は見返しがなくなり、肩ひもの置き場所が変わる。金具は肩ひもが長くなる
  ["cami_binding", ["CamiFrontFacing", "CamiBackFacing", "CamiStrap"], "見返しと肩ひも"],
  ["cami_adjuster", ["CamiStrap"], "肩ひも"],
  ["dress_sleeveless", ["Sleeve", "Cuff", "FrontBodice", "BackBodice"], "袖と身頃"],
  ["puff_sleeve", ["Sleeve"], "袖"],
  ["puff_amount", ["Sleeve"], "袖"],
  ["neck_square", ["FrontBodice", "FrontFacing", "FrontFacingLong", "FrontFacingRight", "FrontAllFacing", "FrontBodiceLining"], "前の衿ぐり"],
  ["below_waist", ["FrontBodice", "BackBodice", "FrontFacingLong", "FrontFacingRight", "FrontBodiceLining", "BackBodiceLining", "FrontJacketLining", "BackJacketLining"], "身頃の裾", 200],
  ["front_placket", PLACKET_PIECES, "前あき"],
  // 開衿（仮の決め B-51）: 台衿・上衿と、開衿の衿が入れ替わる（前身頃はボタンの印だけが変わるので入れない）
  ["open_collar", ["CollarStand", "ShirtCollar", "OpenCollar"], "衿"],
  ["shirttail", ["FrontBodice", "BackBodice"], "裾"],
  ["front_yoke", FRONT_YOKE_PIECES, "前の肩"],
  ["back_fold", ["BackBodice", "ShirtYoke"], "後ろ中心"],
  ["back_pleat", ["BackBodice"], "後ろ中心"],
  ["shirt_yoke", ["BackBodice", "ShirtYoke"], "後ろ身頃"],
  ["dartless", DARTLESS_PIECES, "身頃のウエスト"],
  ["tailored_collar", ["FrontBodice", "FrontFacingLong", "FrontJacketLining", "TailoredCollar", "TailoredUnderCollar"], "前端と衿ぐり"],
  ["lapel_peaked", ["FrontBodice", "FrontFacingLong", "TailoredCollar", "TailoredUnderCollar"], "ラペルの先と衿先"],
  ["double_breasted", ["FrontBodice", "FrontFacingLong", "FrontJacketLining", "TailoredCollar", "TailoredUnderCollar"], "前端とラペル"],
  ["lapel_buttons", ["FrontBodice", "FrontFacingLong", "FrontJacketLining", "TailoredCollar", "TailoredUnderCollar"], "ラペルと前端"],
  ["front_extension", ["FrontBodice", "FrontFacing", "FrontFacingLong", "FrontFacingRight", "FrontPlacket", "DressFrontSkirt", "DressFrontSkirtHalf", "DressBackSkirt", "DressSkirtFacing"], "前中心"],
];
function shapeToggled(field, pieces, what, cut) {
  const prev = +((state.values[state.garment] || {})[field] || 0);
  const el = $("f-" + field);
  const now = el.type === "checkbox" ? (el.checked ? 1 : 0) : (parseFloat(el.value) || 0) * 10;
  if ((prev === 0) === (now === 0) && (cut == null || (prev > cut) === (now > cut))) return;
  const g = state.garment, hit = (name) => pieces.includes(name);
  const ek = Object.keys(state.edits).filter((k) => k.startsWith(g + "|") && hit(k.split("|")[1]));
  const ops = (state.pops[g] || []).filter((o) => hit(o.piece));
  const nts = (state.notches[g] || []).filter((n) => hit(n.piece));
  const sk = Object.keys(state.seams[g] || {}).filter((k) => hit(k.split("|")[0]));
  if (!ek.length && !ops.length && !nts.length && !sk.length) return;
  snapshot();
  for (const k of ek) delete state.edits[k];
  if (sk.length) { const m = { ...state.seams[g] }; for (const k of sk) delete m[k]; state.seams = { ...state.seams, [g]: m }; }
  state.pops = { ...state.pops, [g]: (state.pops[g] || []).filter((o) => !hit(o.piece)) };
  state.notches = { ...state.notches, [g]: (state.notches[g] || []).filter((n) => !hit(n.piece)) };
  msg(`${what}の形が変わったので、そのパーツの点の編集・足した合印・辺ごとの縫い代を取り消しました（元に戻すで戻せます）。`);
}

// ---- 袖丈の型（長袖・七分袖・半袖） ----
const SLEEVE_PRESETS = [["long", "長袖"], ["three", "七分袖"], ["short", "半袖"]];
function sleevePreset(kind) {
  const g = G(), fl = (n) => g.fields.find((f) => f.name === n);
  const fL = fl("sleeve_length"), fC = fl("cuff_width");
  if (!fL || !fC) return;
  if ($("f-dress_sleeveless") && $("f-dress_sleeveless").checked) return; // 袖なしのワンピースには袖丈の型はない
  // 袖山の高さと袖口幅の上限は、今の身頃の寸法と既定の袖丈・袖口幅で製図して取る（入力中の袖丈が不正でも求まる）
  const { send: vals } = readValues();
  const probe = call({ op: "draft", garment: g.id, values: { ...vals, sleeve_length: fL.default, cuff_width: fC.default } });
  if (!probe.ok || probe.fit.sleeve_cap_height == null) { msg(probe.ok ? "袖山の高さが求まりませんでした。" : probe.reason, true); return; }
  const ch = probe.fit.sleeve_cap_height, cmax = probe.fit.sleeve_cuff_max;
  // カフスがあるときは袖丈にカフスの高さを足す（半袖でも袖下を 11 cm 残す。15 号へグレーディングしても袖山 + 8 cm を下回らない）
  const fK = fl("cuff_height"), cuffH = fK ? (parseFloat($("f-cuff_height").value) || 0) * per(fK) : 0;
  const len = kind === "long" ? fL.default : kind === "three" ? ch + 0.62 * (fL.default - ch) : ch + 110 + cuffH;
  // 袖口幅: 袖幅（袖下の上端）から長袖の袖口までをまっすぐ結んだ線の、その袖丈での幅。12 cm 以上、上限 − 3 cm 以下
  // （上限は小さいほうの半幅の 2 倍。− 3 cm は小さい号でも製図できるように）
  let cuff = kind === "long" ? fC.default : cmax - (cmax - fC.default) * (len - ch) / (fL.default - ch);
  const r5 = (v) => Math.round(v / 5) * 5;
  cuff = Math.max(120, Math.min(r5(cuff), Math.floor((cmax - 30) / 5) * 5));
  snapshot();
  $("f-sleeve_length").value = r5(len) / per(fL); $("f-cuff_width").value = cuff / per(fC);
  // フレア袖のときは袖口幅は使わず、広がりを袖下の 6 割までに抑える
  const fF = fl("sleeve_flare"), flare = fF ? (parseFloat($("f-sleeve_flare").value) || 0) * per(fF) : 0;
  let note = `袖口幅 ${cm1(cuff)} cm`;
  if (flare > 0) {
    const fmax = Math.floor(0.6 * (r5(len) - ch) / 5) * 5;
    const nf = Math.max(Math.min(flare, fmax), 20);
    $("f-sleeve_flare").value = nf / per(fF);
    note = `袖口の広がり 片側 ${cm1(nf)} cm`;
  }
  if (redraft()) msg(`${SLEEVE_PRESETS.find((p) => p[0] === kind)[1]}にしました（袖丈 ${cm1(r5(len))} cm、${note}）。元に戻すで戻せます。`);
}

// ---- スカート丈の型（ウエストからの丈。9 号を目安にした固定値、号では変えない） ----
const SKIRT_PRESETS = [["mini", "ミニ", 450], ["knee", "ひざ丈", 600], ["midi", "ミディ", 750], ["long", "ロング", 900]];
const skirtLenField = (g) => (g.id === "dress" ? "skirt_length" : ["tight", "aline", "flare", "gather", "pleat", "salopette", "wrap"].includes(g.id) ? "length" : null);
function skirtPreset(kind) {
  const g = G(), name = skirtLenField(g), f = name && g.fields.find((x) => x.name === name);
  const p = SKIRT_PRESETS.find((q) => q[0] === kind);
  if (!f || !p) return;
  snapshot();
  $(`f-${name}`).value = p[2] / per(f);
  const slit = $("f-slit_length");
  const hint = g.id === "tight" && p[2] >= 750 && slit && !(parseFloat(slit.value) > 0) ? "歩きやすいように後ろスリットを付けるとよいです。" : "";
  if (redraft()) msg(`${p[1]}にしました（スカート丈 ${cm1(p[2])} cm）。元に戻すで戻せます。${hint}`);
}

// ---- パンツ丈・裾幅の型（フル・クロップド・ワイド） ----
const PANTS_PRESETS = [["full", "フル"], ["crop", "クロップド"], ["wide", "ワイド"]];
function pantsPreset(kind) {
  const g = G(), fl = (n) => g.fields.find((f) => f.name === n);
  const fL = fl("length"), fH = fl("hem_width"), fC = fl("crotch_depth");
  if (!fL || !fH || !fC) return;
  const r5 = (v) => Math.round(v / 5) * 5;
  const crotch = (parseFloat($("f-crotch_depth").value) || 0) * per(fC);
  snapshot();
  let note;
  if (kind === "full") {
    $("f-length").value = fL.default / per(fL); $("f-hem_width").value = fH.default / per(fH);
    note = `パンツ丈 ${cm1(fL.default)} cm、裾幅 ${cm1(fH.default)} cm`;
  } else if (kind === "crop") {
    // 股上から既定の丈までの 8 割（くるぶしの上）。裾幅はそのまま
    const len = r5(crotch + 0.8 * (fL.default - crotch));
    $("f-length").value = len / per(fL);
    note = `パンツ丈 ${cm1(len)} cm`;
  } else {
    // 丈はそのまま、裾幅だけ広げる
    $("f-hem_width").value = 640 / per(fH);
    note = "裾幅 64 cm";
  }
  if (redraft()) msg(`${PANTS_PRESETS.find((p) => p[0] === kind)[1]}にしました（${note}）。元に戻すで戻せます。`);
}

// ---- 完成形のプリセット（仮の決め）: [名前, アイテム, 値（mm・フラグは 1）, ひとこと] ----
const STYLE_PRESETS = [
  ["シャツ", "bodice_sleeve_shirt", { below_waist: 200, buttons: 7, cuff_height: 50, chest_pocket: 1 }, "長袖・カフス・胸ポケット・腰丈 20 cm"],
  ["パフ袖ブラウス", "bodice_sleeve_flat", { front_extension: 15, buttons: 5, sleeve_length: 250, puff_sleeve: 1, sleeve_elastic: 1 }, "フラットカラー・前あき・袖口ゴムのパフスリーブ"],
  ["ペプラムトップス", "bodice", { neck_square: 60, facing_width: 35, peplum: 150, back_opening: 1 }, "袖なし・スクエアネック・ペプラム 15 cm・後ろあき"],
  ["ノースリーブワンピース", "dress", { dress_sleeveless: 1, skirt_flare: 100, seam_pocket: 1, sash: 1 }, "裾が広がるスカート・脇ポケット・共布ベルト"],
  ["ジーンズ風パンツ", "pants", { front_fly: 1, back_yoke: 80, back_pocket: 1, seam_pocket: 1, belt_loops: 1 }, "前あき・後ろヨーク・後ろポケット・ベルト通し"],
  ["裾ゴムのパンツ", "pants", { elastic_waist: 1, hem_elastic: 1, hem_width: 340, side_pocket: 1 }, "ゴムのウエスト・裾ゴム・脇ポケット（織物のパンツの作り。裾は折り代にゴム通し）"],
  ["フレアスカート", "flare", { sweep: 150, seam_pocket: 1, belt_loops: 1 }, "ゆるやかなフレア（150 度、110 cm 幅の生地に入る）・脇ポケット・ベルト通し"],
  ["裏地つきタイトスカート", "tight", { slit_length: 150, lining: 1 }, "後ろスリット 15 cm・裏地"],
  ["V ネックワンピース", "dress", { sleeve_length: 250, cuff_width: 280, neck_v: 80, skirt_gather: 1.5, skirt_flare: 60, seam_pocket: 1 }, "半袖・V ネック・裾が少し広がるギャザースカート・脇ポケット"],
  ["ショートパンツ", "pants", { length: 450, hem_width: 600, elastic_waist: 1, side_pocket: 1 }, "股下 15 cm 前後・ゴムのウエスト・脇ポケット"],
  ["キュロット", "pants", { length: 650, hem_width: 860, crotch_ease: 30, front_tuck: 25, seam_pocket: 1, belt_loops: 1 }, "ひざ丈・裾の広いパンツ・前タック・脇ポケット"],
  ["ワイドパンツ", "pants", { hem_width: 640, front_tuck: 25, seam_pocket: 1, belt_loops: 1 }, "裾まわり 64 cm・前タック・脇ポケット・ベルト通し"],
  ["ティアードスカート", "gather", { tiers: 3, gather: 1.5, tier_gather: 1.3, seam_pocket: 1, length: 750 }, "3 段のギャザー・ウエストベルト・右脇ポケット・丈 75 cm"],
  ["巻きスカート", "aline", { wrap_overlap: 150, length: 700 }, "前を 15 cm 重ねてひもで結ぶ A ライン・丈 70 cm"],
  ["スタンドカラーシャツ", "bodice_sleeve_collar", { front_extension: 15, buttons: 6, sleeve_length: 250, cuff_width: 280, below_waist: 150 }, "半袖・スタンドカラー・前あき・腰丈 15 cm"],
  ["プリーツスカート", "pleat", { pleats: 8, pleat_depth: 25, lining: 1, seam_pocket: 1, length: 650 }, "車ひだ（半身 8 本）・裏地・脇ポケット・丈 65 cm"],
  ["Tシャツ", "tee", {}, "ニット・半袖・丸首（リブ）・腰が隠れる丈"],
  ["ロングスリーブT", "tee", { sleeve_length: 600, cuff_width: 200, below_waist: 250 }, "ニット・長袖・丸首（リブ）"],
  ["ラグランパーカー", "tee", { raglan: 1, hood: 1, kangaroo: 1, sleeve_length: 600, cuff_width: 220, below_waist: 260, bust_ease: 120 }, "ニット・ラグラン袖・フードつき・前のポケット・ゆったり（T シャツの作り。裾と袖口は折り代）"],
  ["ボウタイブラウス", "bodice_sleeve", { bow_tie: 500, bow_width: 30, back_opening: 1, sleeve_elastic: 1, below_waist: 150 }, "ボウタイ・後ろあき・袖口ゴムの長袖・腰丈"],
  ["ボタンダウンシャツ", "bodice_sleeve_shirt", { below_waist: 250, dartless: 1, buttons: 7, cuff_height: 60, sleeve_placket: 1, chest_pocket: 1, shirt_yoke: 70, back_pleat: 20, back_fold: 1, front_yoke: 25, shirttail: 60, front_placket: 1, button_down: 1 }, "ボタンダウン・表前立て・ヨーク・ボックスプリーツ・裾のカーブ・剣ボロとカフス・胸ポケット"],
  ["ノーカラージャケット", "jacket", { pocket_width: 130, pocket_depth: 140, lining: 1, shoulder_pad: 10, back_vent: 180, two_piece_sleeve: 1, sleeve_vent: 90 }, "衿なし・前あき（ボタンは婦人 4 個・紳士 5 個）・見返し・長袖（2 枚袖・袖口のあき 9 cm）・腰が隠れる丈・腰のパッチポケット・裏地（身頃と袖）・肩パッド 1 cm・後ろのベンツ 18 cm"],
  ["テーラードジャケット", "jacket", { tailored_collar: 1, lapel_buttons: 2, pocket_width: 130, pocket_depth: 140, lining: 1, shoulder_pad: 10, back_vent: 180, two_piece_sleeve: 1, sleeve_vent: 90 }, "テーラードカラー（ラペルと上衿、刻みつきのラペル）・前あきは 2 つボタン（ウエストをまん中に 10 cm おき、1 個目の 1.5 cm 上から折り返す）・長袖（2 枚袖・袖口のあき 9 cm）・腰が隠れる丈・腰のパッチポケット・裏地（身頃と袖）・肩パッド 1 cm・後ろのベンツ 18 cm"],
  ["ダブルのジャケット", "jacket", { tailored_collar: 1, lapel_peaked: 1, double_breasted: 1, pocket_width: 100, pocket_depth: 140, lining: 1, shoulder_pad: 10, back_vent: 180, two_piece_sleeve: 1, sleeve_vent: 90 }, "テーラードカラー（ピークドラペル）・ダブルの前合わせ（持ち出し 6 cm、ボタンは 2 列 × 2 段）・長袖（2 枚袖・袖口のあき 9 cm）・腰が隠れる丈・腰のパッチポケット（幅 10 cm）・裏地（身頃と袖）・肩パッド 1 cm・後ろのベンツ 18 cm"],
  ["チェスターコート", "coat", { pocket_width: 160, chest_pocket: 1, chest_welt: 1, lining: 1, shoulder_pad: 10, two_piece_sleeve: 1, sleeve_vent: 90 }, "テーラードカラー（刻みつきのラペル、幅 8.5 cm）・前あきは 3 つボタン（ウエストをまん中に 10 cm おき）・ひざ丈（ウエストから下 婦人 60 cm・紳士 68 cm）・上着の上に着るゆとり・長袖（2 枚袖・袖口のあき 9 cm）・腰のパッチポケット（16 × 18 cm）・胸の箱ポケット・裏地（身頃と袖）・肩パッド 1 cm・後ろのベンツ 35 cm"],
  ["スーツのベスト", "vest", { buttons: 5, vest_point: 40, lining: 1, vest_back_lining: 1, vest_belt: 0, vest_welt: 1 }, "袖なし・衿なし・深い V あき（ウエストの 10 cm 上まで、紳士は 14 cm 上まで）・前あきはボタン 5 個（1 個目は V あき止まり）・前の裾は前中心でとがる・腰の箱ポケット（左右）・裏地（前後の身頃。袖ぐりと裾は裏地と縫って返す）・後ろ身頃は裏地の布で裁つ"],
  ["タンクトップ", "tee", { tank: 1, armhole_drop: 20, neck_drop: 40, neck_widen: 20 }, "ニット・袖なし（袖ぐりと衿ぐりはリブ）・広く深い衿ぐり・細めの肩"],
  // パーカー（仮の決め H-01〜H-20）: 完成形の「パーカー」は、アイテム「パーカー」のかぶって着る形。ひもは付けない
  ["パーカー", "hoodie", { kangaroo: 1 }, "ニット・フードつき（2 枚はぎ）・前のポケット・裾と袖口はリブ・かぶって着る・ゆったり（フードのひもなし）"],
  ["ジップパーカー", "hoodie", { front_zip: 1, hood_gusset: 80, kangaroo: 1 }, "ニット・前あきのファスナー・フードは 3 枚はぎ（まち 8 cm）・左右の前のポケット・裾と袖口はリブ（フードのひもなし）"],
  // ラグラン袖のパーカー（仮の決め H-21）: T シャツの完成形「ラグランパーカー」（裾と袖口は折り代）と違い、裾と袖口はリブ
  ["リブのラグランパーカー", "hoodie", { hoodie_raglan: 1, kangaroo: 1 }, "ニット・ラグラン袖（1 枚袖に肩のダーツ）・フードつき（2 枚はぎ）・前のポケット・裾と袖口はリブ・かぶって着る・ゆったり（フードのひもなし）"],
  // 落とした肩（仮の決め H-17〜H-19）: バストのゆとり 28 cm、肩を 6 cm 落とす
  ["ビッグシルエットのパーカー", "hoodie", { kangaroo: 1, bust_ease: 280, shoulder_drop: 60 }, "ニット・フードつき（2 枚はぎ）・前のポケット・裾と袖口はリブ・かぶって着る・身幅が広く（バストのゆとり 28 cm）肩を 6 cm 落とした形（フードのひもなし）"],
  // カーディガン（仮の決め D-18）: V ネックにポケット、丸首はボタン 7 個
  ["カーディガン", "cardigan", { v_neck: 1, band_buttons: 5, cardigan_pocket: 1 }, "ニット・前あき（前立てのリブにボタン 5 個）・V ネック・パッチポケット（左右）・裾と袖口はリブ"],
  ["丸首のカーディガン", "cardigan", { v_neck: 0, band_buttons: 7 }, "ニット・前あき（前立てのリブにボタン 7 個）・丸首（衿ぐりのリブ）・裾と袖口はリブ（ポケットなし）"],
  // ラグラン袖のカーディガン（仮の決め D-21）: V ネック。V の線はラグラン線の上の点へ
  ["ラグランカーディガン", "cardigan", { cardigan_raglan: 1, v_neck: 1, band_buttons: 5 }, "ニット・ラグラン袖（1 枚袖に肩のダーツ）・前あき（前立てのリブにボタン 5 個）・V ネック・裾と袖口はリブ（ポケットなし）"],
  // トレーナー（仮の決め Q-13）: ラグラン袖と、肩に縫い目のあるふつうの袖
  // 巻きスカート（仮の決め A-13）: ひもで結ぶ形（丈 70 cm）と、ボタンで留める形（脇ポケットつき）
  ["ラップスカート", "wrap", { wrap_tie: 1, length: 700 }, "前を半分重ねてひもで結ぶ A ラインの巻きスカート（前スカート 2 枚・後ろ 1 枚、ファスナーなし）・丈 70 cm"],
  ["ボタンどめの巻きスカート", "wrap", { wrap_tie: 0, seam_pocket: 1 }, "前を半分重ねてボタン 2 個で留める A ラインの巻きスカート（ひもなし、ファスナーなし）・脇ポケット"],
  // 前端の裾の丸み（仮の決め A-21）: どの号でも入る半径 5 cm
  ["裾の丸い巻きスカート", "wrap", { wrap_tie: 1, wrap_round: 50 }, "前を半分重ねてひもで結ぶ A ラインの巻きスカート・前端の裾の角を丸くする（半径 5 cm、丸みはバイアステープで始末）"],
  // キャミソール・スリップドレス（仮の決め U-18）: 腰丈のキャミソールと、バイアス裁ちのひざ丈のスリップドレス
  ["キャミソール", "camisole", { below_waist: 200 }, "肩ひも・あきなし（かぶって着る）・腰丈・脇の胸ダーツ・上端は見返しで始末"],
  ["スリップドレス", "camisole", { below_waist: 600, bias_cut: 1, cami_dart: 0, bust_ease: 60, cami_flare: 30 }, "肩ひも・バイアス裁ち（ダーツなしで体に沿う）・ひざ丈（ウエストから 60 cm）・あきなし（かぶって着る）"],
  // 上端のバイアステープの始末と、長さを変える金具（仮の決め U-26）: 売っているキャミソールに多い作り
  ["アジャスターつきキャミソール", "camisole", { below_waist: 200, cami_binding: 1, cami_adjuster: 1 }, "肩ひもに長さを変える金具（8 の字カンとリング）・上端はバイアステープで始末（見返しなし）・あきなし（かぶって着る）・腰丈・脇の胸ダーツ"],
  ["ラグラントレーナー", "sweat", { sweat_raglan: 1 }, "ニット・ラグラン袖（1 枚袖に肩のダーツ）・丸首（衿ぐりのリブ）・裾と袖口はリブ・かぶって着る"],
  ["トレーナー", "sweat", { sweat_raglan: 0 }, "ニット・ふつうの袖（肩に縫い目）・丸首（衿ぐりのリブ）・裾と袖口はリブ・かぶって着る"],
  // ジョガーパンツ（仮の決め G-01〜G-13）: 完成形の「ジョガーパンツ」は、アイテム「ジョガーパンツ（ニット）」に脇ポケットを付けた形。ひもは付けない
  ["ジョガーパンツ", "jogger", { seam_pocket: 1 }, "ニット・ゴムのウエスト（共布の二つ折りのベルト）・膝から裾へ細くなる脚・裾はリブ・脇ポケット（ウエストのひもなし）"],
  // スウェットパンツ・スウェットのショートパンツ（仮の決め G-18〜G-22）: 裾のリブなし（裾は折り返し）。裾の一周 40 cm のまっすぐな脚か、丈 45 cm・裾の一周 60 cm
  ["スウェットパンツ", "jogger", { no_rib: 1, hem_width: 400, seam_pocket: 1 }, "ニット・ゴムのウエスト（共布の二つ折りのベルト）・まっすぐな脚（裾の一周 40 cm）・裾は折り返し（リブなし）・脇ポケット（ウエストのひもなし）"],
  ["スウェットのショートパンツ", "jogger", { no_rib: 1, length: 450, hem_width: 600, seam_pocket: 1 }, "ニット・ゴムのウエスト（共布の二つ折りのベルト）・股下 12〜18 cm・裾は折り返し（リブなし）・脇ポケット（ウエストのひもなし）"],
  // サロペットスカート（仮の決め R-12）: 胸当てのポケットと脇ポケットを付けた形。後ろはゴム、肩ひもは後ろで交差
  ["サロペットスカート", "salopette", { bib_pocket: 1, seam_pocket: 1 }, "胸当てと肩ひものギャザースカート・後ろはゴムのウエスト（あきなし）・肩ひもは後ろで交差してボタン 2 個で長さを変える・胸当てのポケット・脇ポケット"],
  // 前あきのワンピース（仮の決め B-37〜B-41）: 衿なし・前中心をボタンで裾の手前まで留める。後ろファスナーなし
  ["前あきワンピース", "dress", { front_extension: 15, buttons: 4, sleeve_length: 250, cuff_width: 280, skirt_gather: 1.5, skirt_flare: 60, seam_pocket: 1 }, "衿なし・前あき（ボタンは身頃 4 個 + スカートへ同じ間隔で続く）・半袖・裾が少し広がるギャザースカート・脇ポケット・後ろファスナーなし"],
  // シャツワンピース（仮の決め B-42〜B-46）: 前あきのワンピースにシャツカラー（台衿と上衿）。いちばん上のボタンは台衿、共布ベルトを結ぶ
  ["シャツワンピース", "dress", { front_extension: 15, buttons: 4, shirt_collar: 1, sleeve_length: 250, cuff_width: 280, skirt_gather: 1.5, skirt_flare: 60, seam_pocket: 1, sash: 1 }, "シャツカラー（台衿と上衿）・前あき（ボタンは台衿 1 個 + 身頃 4 個 + スカートへ同じ間隔で続く）・半袖・裾が少し広がるギャザースカート・脇ポケット・共布ベルト・後ろファスナーなし"],
  // 切り替えなしのシャツワンピース（仮の決め B-47〜B-50）: シャツの身頃をひざ丈まで伸ばした箱型（ウエストの縫い目・ダーツなし）。5 つめはボタンを並べる所
  ["ストレートシャツワンピース", "bodice_sleeve_shirt", { shirt_dress: 1, below_waist: 600, dartless: 1, buttons: 9, cuff_height: 50, chest_pocket: 1, shirt_yoke: 70, back_pleat: 20, shirttail: 0, shirt_side_slit: 150 }, "ウエストの切り替えなし（ストンとした箱型）・シャツカラー・前あき（ボタンは台衿 1 個 + 身頃 9 個、裾の 15 cm 上まで）・後ろヨークとひだ・長袖のカフス・胸ポケット・ひざ丈（ウエストから 60 cm）・両脇にスリット 15 cm", "ワンピース"],
  // フレンチスリーブのトップス・チュニック（仮の決め F-16）: 腰丈のブラウスと、裾を少し広げたチュニック
  ["フレンチスリーブのブラウス", "french", { below_waist: 200 }, "身頃から続いた短い袖・広めの丸い衿ぐり・あきなし（かぶって着る）・腰丈・衿ぐりは見返しで始末"],
  ["フレンチスリーブのチュニック", "french", { below_waist: 450, french_flare: 40 }, "身頃から続いた短い袖・あきなし（かぶって着る）・腰が隠れる丈（ウエストから 45 cm）・裾を少し広げる"],
  // 開衿（仮の決め B-51〜B-57）: 台衿のない一枚衿のシャツ。半袖の開衿シャツと、長袖のパジャマの上着（ひも・リボンは付けない）
  ["開衿シャツ", "bodice_sleeve_shirt", { open_collar: 1, open_collar_first: 80, below_waist: 200, dartless: 1, buttons: 5, sleeve_length: 250, cuff_width: 280, cuff_height: 0, sleeve_placket: 0, chest_pocket: 1, shirt_yoke: 70, back_pleat: 0, back_fold: 0, front_yoke: 0, shirttail: 0, front_placket: 0 }, "開衿（オープンカラー。台衿のない一枚衿で、前を折り返して着る）・半袖・ダーツなしの箱型・後ろヨーク・胸ポケット・腰丈 20 cm・まっすぐな裾・ボタン 5 個（1 個目は衿ぐりから 8 cm 下）"],
  ["パジャマの上着", "bodice_sleeve_shirt", { open_collar: 1, open_collar_first: 80, below_waist: 250, dartless: 1, buttons: 5, cuff_width: 260, cuff_height: 0, sleeve_placket: 0, chest_pocket: 1, shirt_yoke: 0, back_pleat: 0, back_fold: 0, front_yoke: 0, shirttail: 0, front_placket: 0 }, "開衿（オープンカラー）・長袖（カフスなし、袖口は折り代）・ダーツなしの箱型・ヨークなし・胸ポケット・腰が隠れる丈（ウエストから 25 cm）・まっすぐな裾・ボタン 5 個。下は「裾ゴムのパンツ」などゴムのウエストのパンツで"],
  // エプロン（仮の決め E-17）: 結ぶひものないクロスバック、首ひもと腰ひもの胸当てエプロン、腰だけのカフェエプロン
  ["クロスバックエプロン", "apron", { apron_tie: 0, apron_waist: 0 }, "胸当てつき・肩ひもを後ろで交差させて両端を縫い付ける（結ぶひもなし、頭からかぶる）・ひざ丈（ウエストから 55 cm）・中心にポケット"],
  ["胸当てエプロン", "apron", { apron_tie: 1 }, "胸当てつき・首ひも（両端を縫い付ける輪）と腰ひも 2 本（後ろで結ぶ）・ひざ丈（ウエストから 55 cm）・中心にポケット"],
  ["カフェエプロン", "apron", { apron_waist: 1, apron_length: 450, apron_width: 700 }, "腰だけのエプロン（胸当てなし）・ベルトと腰ひも 2 本（後ろで結ぶ）・丈 45 cm・幅 70 cm・中心にポケット"],
  // スモック（仮の決め X-17）: 長袖で袖口ゴムのスモックと、袖口を絞らない半袖のスモック。どちらもひも・ボタンなし
  ["スモック", "smock", { smock_cuff_elastic: 1 }, "ラグラン袖・衿ぐりと袖口はゴム（ひも・ボタンなし、かぶって着る）・長袖・腰が隠れる丈（ウエストから 25 cm）・前の左右にポケット"],
  ["半袖のスモック", "smock", { smock_sleeve: 330, smock_cuff: 340, smock_cuff_elastic: 0 }, "ラグラン袖・衿ぐりはゴム（ひも・ボタンなし、かぶって着る）・半袖（袖口は三つ折り、ゴムなし）・腰が隠れる丈（ウエストから 25 cm）・前の左右にポケット"],
  // レギンス・スパッツ（仮の決め Y-17）: 足首までのレギンスと、スカートの下にはく 3 分丈のスパッツ。どちらもひもなし
  ["レギンス", "leggings", {}, "よく伸びるニット・体に沿う脚・足首までの丈（10 分丈）・ゴムのウエスト（ひもなし）・脇の縫い目なし（パーツ 1 つを 2 枚）"],
  ["3 分丈のスパッツ", "leggings", { leggings_length: 460 }, "よく伸びるニット・体に沿う脚・ひざ上の丈（股下 20 cm。スカートの下にはける）・ゴムのウエスト（ひもなし）・脇の縫い目なし"],
  // 帽子（仮の決め Z-17）: ふつうのバケットハットと、つばを広く水平に近くした日よけ帽子。どちらもあごひもなし
  ["バケットハット", "hat", {}, "下向きのつば（幅 6 cm）・トップ + サイド + ブリム・裏つき（表と裏を同じ型紙で）・あごひもなし"],
  ["つばの広い日よけ帽子", "hat", { hat_brim: 90, hat_slope: 35 }, "つばを広く（幅 9 cm）、水平に近く（傾き 35°）・トップ + サイド + ブリム・裏つき・あごひもなし"],
  // かぼちゃパンツ・ブルマ（仮の決め BL-17）: ふくらませたかぼちゃパンツと、ふくらみを抑えた短いブルマ。どちらもひも・スナップなし
  // （号の表はベビーと子どもだけなので、値はいつも KID_STYLE の差し替えで決まる。ここの値は、ベビー 80 の行の値）
  ["かぼちゃパンツ", "bloomers", {}, "織物・ウエストと裾にゴム・たっぷりのふくらみ（おむつの上からはける）・脇の縫い目なし（パーツ 1 つを 2 枚）・ひもやスナップなし"],
  ["すっきりしたブルマ", "bloomers", { bloomers_ease: 175, bloomers_inseam: 25 }, "織物・ウエストと裾にゴム・ふくらみを抑えた短い形（スカートやワンピースの下にはける）・脇の縫い目なし・ひもやスナップなし"],
  // スタイ（仮の決め ST-17）: ふつうの丸いスタイと、丈と幅を大きくしたスタイ。どちらも、留め具は縫い付ける面ファスナーだけ（ひも・スナップなし）
  // （号の表はベビーだけなので、値はいつも KID_STYLE の差し替えで決まる。ここの値は、ベビー 80 の行の値）
  ["スタイ", "stai", {}, "織物・丸い形・表と裏の 2 枚合わせ（パーツ 1 つを 2 枚）・首の後ろを面ファスナーで留める・ひもやスナップなし"],
  ["大きめのスタイ", "stai", { stai_length: 180, stai_width: 270 }, "織物・丈と幅を大きくした形（よだれの多い時期・離乳食に）・表と裏の 2 枚合わせ・首の後ろを面ファスナーで留める・ひもやスナップなし"],
  // チューリップハット（仮の決め TH-17）: ふつうの 6 枚はぎと、つばを広く少し開いた形。どちらもあごひもなし
  ["チューリップハット", "tulip", {}, "6 枚はぎ・クラウンとつばが続いたパネル・下向きのつば（幅 6 cm・傾き 60°）・裏つき（表と裏を同じ型紙で）・あごひもなし"],
  ["つば広のチューリップハット", "tulip", { tulip_brim: 75, tulip_slope: 50 }, "6 枚はぎ・つばを広く（幅 7.5 cm）、少し開いて（傾き 50°）・裏つき・あごひもなし"],
  // ベビーベスト（仮の決め BV-17）: ふつうの丈と、おしりにかかる長い丈。どちらも留め具なし
  // （号の表はベビーと子どもだけなので、値はいつも KID_STYLE の差し替えで決まる。ここの値は、ベビー 80 の行の値）
  ["ベビーベスト", "babyvest", {}, "織物・袖なし・前あき（留めずに羽織る）・裏つき（表と裏を同じ型紙で）・前の裾の角は丸い・ボタンやスナップ、ひもなし"],
  ["丈の長いベビーベスト", "babyvest", { bvest_below: 125, bvest_flare: 20 }, "織物・袖なし・前あき（留めずに羽織る）・おしりにかかる丈（ウエストから 背丈 × 0.6）・裾を広げた形（片側 2 cm）・裏つき・ボタンやスナップ、ひもなし"],
  // ベビーの帽子（仮の決め BH-17）: ふつうの 6 枚はぎ（つばは短め）と、つばを広く少し開いた日よけの形。どちらも、あごひも・留め具なし
  // （号の表はベビーだけなので、値はいつも KID_STYLE の差し替えで決まる。ここの値は、ベビー 80 の行の値）
  ["ベビーの帽子", "babyhat", {}, "織物・6 枚はぎのチューリップハット・短めのつば（幅 4 cm・傾き 60°）・裏つき（表と裏を同じ型紙で）・あごひもやスナップ、飾りなし"],
  ["つば広のベビーの帽子", "babyhat", { bhat_brim: 50, bhat_slope: 50 }, "織物・6 枚はぎ・つばを広く（幅 5 cm）、少し開いて（傾き 50°。日よけに）・裏つき・あごひもやスナップ、飾りなし"],
];
// 子どもの号で当てるときの差し替え（仮の決め S-11）: [差し替え, 子ども用のひとこと]。
// 差し替えの null はその号の値、関数は号の値（と号の名前 = 身長 cm）から計算。3 つめ（あれば）は、その号で当てられない理由を返す関数。
// 大人の大きさの値（V の深さ・袖口・裾幅・丈・胸ポケットなど）をそのまま当てないため
// 子どものジャケット・コートの見本の値（仮の決め S-17・S-18。5 mm 単位）
const kidR5 = (x) => Math.round(x / 5) * 5;
const kidPocket = (r) => Math.max(90, kidR5(0.135 * (r.bust + r.bust_ease)));
// 深さは幅と同じで 11 cm まで（ジャケットの丈 17.5〜20 cm に、口の高さと裾までの 2.5 cm を残して入る）
const kidPocketDepth = (r) => Math.min(110, kidPocket(r));
const kidVent = (r) => Math.max(100, kidR5(0.55 * r.below_waist));
const KID_STYLE = {
  "シャツ": [{ below_waist: null, buttons: null }, "長袖・カフス・腰丈・小さめの胸ポケット"],
  "ノースリーブワンピース": [{ skirt_flare: 60 }, "裾が広がるスカート・脇ポケット・共布ベルト"],
  "ジーンズ風パンツ": [{ front_fly: 0, belt_loops: 0, elastic_waist: 1, back_yoke: 0 }, "ゴムのウエスト・脇ポケット・小さめの後ろポケット（股上が浅いので前あき・ヨークなし）"],
  "V ネックワンピース": [{ neck_v: (r) => Math.round(0.14 * r.back_length), cuff_width: null, sleeve_length: null }, "五分袖・浅い V ネック・裾が少し広がるギャザースカート・脇ポケット"],
  // シャツワンピース（仮の決め B-45）: 衿は子どもの号の小さめの値（号の値のまま）。背丈 30 cm 未満は身頃のボタン 3 個
  "シャツワンピース": [{ cuff_width: null, sleeve_length: null, buttons: (r) => (r.back_length < 300 ? 3 : 4) }, "小さめのシャツカラー（台衿 2.5 cm・上衿 3.5 cm・衿先 5 cm）・前あき（ボタンは台衿 1 個 + 身頃 3〜4 個 + スカートへ同じ間隔で続く）・五分袖・裾が少し広がるギャザースカート・脇ポケット・共布ベルト（結んだ先 30 cm）"],
  // 切り替えなしのシャツワンピース（仮の決め B-50）: 丈は身長 × 0.28（ひざ丈。スリップドレスと同じ）、ボタンはどの号も身頃 6 個（間隔 5.7〜9.7 cm）。
  // 丈が短くて脇スリットは入らない（止まりは腰の高さの 9 cm 下まで）ので付けない。ヨーク・カフスは号の値
  "ストレートシャツワンピース": [{ below_waist: (r, h) => Math.round(0.28 * h * 10 / 5) * 5, buttons: 6, shirt_side_slit: 0, shirt_yoke: null, cuff_height: null }, "ウエストの切り替えなし・小さめのシャツカラー・前あき（ボタンは台衿 1 個 + 身頃 6 個、裾の 15 cm 上まで）・後ろヨークとひだ・小さめの胸ポケット・ひざ丈（身長 × 0.28。脇スリットは丈が短いので付けません。ボタンはしっかり付ける）"],
  // 開衿（仮の決め B-57）: 1 個目のボタンは衿ぐりから 6 cm 下。衿は子どもの号の小さめの値（衿腰 2.5 cm + 衿幅 3.5 cm・衿先 5 cm）、丈・ボタンの数・ヨークは号の値。
  // 半袖は号の長袖の袖丈 × 0.55・袖口は号の袖口 × 1.2（5 mm 単位。袖山の高さ + 8 cm 以上、袖幅以下に収まる）。ひも・リボンはない
  "開衿シャツ": [{ open_collar_first: 60, below_waist: null, buttons: null, shirt_yoke: null, sleeve_length: (r) => kidR5(0.55 * r.sleeve_length), cuff_width: (r) => kidR5(1.2 * r.cuff_width) }, "開衿（小さめの衿。1 個目のボタンは衿ぐりから 6 cm 下）・半袖・箱型・後ろヨーク・小さめの胸ポケット・腰丈（ひも・リボンなし。ボタンはしっかり付ける）"],
  "パジャマの上着": [{ open_collar_first: 60, below_waist: null, buttons: null, cuff_width: null }, "開衿（小さめの衿。1 個目のボタンは衿ぐりから 6 cm 下）・長袖・箱型・小さめの胸ポケット・腰丈（ひも・リボンなし。ボタンはしっかり付ける。体に合った大きさで作る）"],
  "前あきワンピース": [{ cuff_width: null, sleeve_length: null, buttons: (r) => (r.back_length < 300 ? 3 : 4) }, "衿なし・前あき（ボタンは身頃 3〜4 個 + スカートへ同じ間隔で続く）・五分袖・裾が少し広がるギャザースカート・脇ポケット"],
  "ショートパンツ": [{ length: (r) => Math.round(0.45 * r.length), hem_width: (r) => Math.round(1.4 * r.hem_width) }, "股下 5〜8 cm・ゴムのウエスト・脇ポケット"],
  "キュロット": [{ length: (r) => Math.round(0.55 * r.length), hem_width: (r) => Math.round(1.5 * r.hem_width), crotch_ease: null, front_tuck: 15 }, "ひざ丈・裾の広いパンツ・前タック・脇ポケット"],
  // 子どものスウェットパンツ・ショートパンツ（仮の決め G-22）: 裾の一周はヒップ × 0.48・0.7（5 mm 単位）、ショートの丈は号のパンツ丈（ジョガーの丈 + 2 cm）× 0.45
  "スウェットパンツ": [{ hem_width: (r) => kidR5(0.48 * r.hip) }, "ゴムのウエスト・まっすぐな脚・裾は折り返し（リブなし）・脇ポケット（丈は号の値。ウエストのひもは付けません）"],
  "スウェットのショートパンツ": [{ length: (r) => Math.round(0.45 * (r.length + 20)), hem_width: (r) => kidR5(0.7 * r.hip) }, "ゴムのウエスト・股下 6〜14 cm・裾は折り返し（リブなし）・脇ポケット（ウエストのひもは付けません）"],
  "ワイドパンツ": [{ hem_width: (r) => Math.round(1.8 * r.hem_width), front_tuck: 15 }, "裾の広いパンツ・前タック・脇ポケット・ベルト通し"],
  "ティアードスカート": [{ seam_pocket: 0 }, "3 段のギャザー・ゴムのウエスト・ひざ上の丈（脇ポケットなし）"],
  "フレアスカート": [{}, "ゆるやかなフレア（150 度）・脇ポケット・ベルト通し・ひざ上の丈"],
  "プリーツスカート": [{}, "車ひだ（半身 6 本）・裏地・脇ポケット・ひざ上の丈"],
  // 子どもの袖なし身頃・スタンドカラー（仮の決め S-15）: ペプラムは背丈の 0.4 倍（号の腰丈は外す。ペプラムと一緒に使えない）、見返し幅・袖丈・丈は号の値
  "ペプラムトップス": [{ neck_square: 0, facing_width: null, below_waist: 0, peplum: (r) => Math.round(0.4 * r.back_length) }, "袖なし・丸首・ペプラム・後ろあき（小さい体ではスクエアネックの角が袖ぐりの見返しと重なるので丸首）"],
  "スタンドカラーシャツ": [{ sleeve_length: null, cuff_width: null, below_waist: null, buttons: null }, "スタンドカラー・前あき（袖丈・丈・ボタンの数は号の値）"],
  // 重なりは 10 cm（巻きの最小。大人の 15 cm は子どもの前ウエストの幅を超える、仮の決め S-14）
  "巻きスカート": [{ wrap_overlap: 100, length: null }, "前を 10 cm 重ねてひもで結ぶ A ライン（丈は号の値）"],
  "ロングスリーブT": [{ sleeve_length: (r, n) => Math.round(3.3 * n), cuff_width: (r) => Math.max(160, Math.round(0.3 * r.bust)), below_waist: null }, "ニット・長袖・丸首（リブ）"],
  "ラグランパーカー": [{ sleeve_length: (r, n) => Math.round(3.3 * n), cuff_width: (r) => Math.max(160, Math.round(0.32 * r.bust)), below_waist: null, bust_ease: null }, "ニット・ラグラン袖・フードつき・前のポケット"],
  // 子どものパーカー（仮の決め H-13・H-15）: 丈・袖・リブ・フードは号の値。フードのひもは付けない。まちは 6 cm（欄の下限）
  "パーカー": [{}, "フードつき・前のポケット・裾と袖口はリブ（丈・袖・フードは号の値。フードのひもは付けません）"],
  "ジップパーカー": [{ hood_gusset: 60 }, "前あきのファスナー・フードは 3 枚はぎ（まち 6 cm）・裾と袖口はリブ（フードのひもは付けません）"],
  "リブのラグランパーカー": [{}, "ラグラン袖・フードつき・前のポケット・裾と袖口はリブ（丈・袖・フードは号の値。フードのひもは付けません）"],
  // 子どものビッグシルエット（仮の決め H-19）: ゆとり 20 cm、肩は 2 cm 落とす。袖ぐりを下げる量は 0 にする（落とした分だけ袖ぐりの底が下がる。100 の号は底がウエストに近い）
  "ビッグシルエットのパーカー": [{ bust_ease: 200, shoulder_drop: 20, armhole_drop: 0 }, "フードつき・前のポケット・裾と袖口はリブ・身幅が広く（バストのゆとり 20 cm）肩を 2 cm 落とした形（フードのひもは付けません）"],
  // 子どものトレーナー（仮の決め Q-10）: 丈・袖・リブは号の値
  "ラグラントレーナー": [{}, "ラグラン袖・丸首・裾と袖口はリブ（丈・袖・リブの幅は号の値。首まわりにひもは付けません）"],
  "トレーナー": [{}, "ふつうの袖・丸首・裾と袖口はリブ（丈・袖・リブの幅は号の値。首まわりにひもは付けません）"],
  // 子どものカーディガン（仮の決め D-16）: 丈・袖・リブ・前立ての幅・V あき止まりは号の値
  "カーディガン": [{}, "前あき（ボタン 5 個）・V ネック・パッチポケット（左右）・裾と袖口はリブ（丈・袖・V の深さは号の値。ボタンはしっかり付ける）"],
  "丸首のカーディガン": [{}, "前あき（ボタン 7 個）・丸首・裾と袖口はリブ（丈・袖は号の値。ボタンはしっかり付ける）"],
  "ラグランカーディガン": [{}, "ラグラン袖・前あき（ボタン 5 個）・V ネック・裾と袖口はリブ（丈・袖・V の深さは号の値。ボタンはしっかり付ける）"],
  // 子どもの巻きスカート（仮の決め A-08・A-13）: ひもは付けずボタンで留める。丈は号の値
  "ラップスカート": [{ wrap_tie: 0, length: null }, "前を半分重ねてボタン 2 個で留める A ラインの巻きスカート（子どもの号ではひもを付けません。丈は号の値。ボタンはしっかり付ける）"],
  "ボタンどめの巻きスカート": [{ length: null }, "前を半分重ねてボタン 2 個で留める A ラインの巻きスカート・脇ポケット（丈は号の値。ボタンはしっかり付ける）"],
  "裾の丸い巻きスカート": [{ wrap_tie: 0, length: null }, "前を半分重ねてボタン 2 個で留める A ラインの巻きスカート・前端の裾の角を丸くする（半径 5 cm。子どもの号ではひもを付けません。丈は号の値。ボタンはしっかり付ける）"],
  // 子どものキャミソール（仮の決め U-13・U-18）: 丈・上端・肩ひもの幅は号の値、胸ダーツなし。スリップドレスはたて地のまま、ひざ丈（身長 × 0.28）
  "キャミソール": [{ below_waist: null }, "肩ひも（両端を縫い付ける。結ぶひも・リボンは付けない）・あきなし（かぶって着る）・腰丈（丈・上端は号の値）・上端は見返しで始末"],
  "スリップドレス": [{ below_waist: (r, h) => Math.round(0.28 * h * 10 / 5) * 5, bias_cut: 0, cami_dart: 0, bust_ease: null, cami_flare: 30 }, "肩ひものキャミソールワンピース（たて地。両端を縫い付ける肩ひも、結ぶひも・リボンは付けない）・ひざ丈（身長 × 0.28）・あきなし（かぶって着る）"],
  // 子どもの号（仮の決め U-25・U-26）: 金具は付けず、肩ひもは両端を縫い付ける。上端のバイアステープの始末はそのまま
  "アジャスターつきキャミソール": [{ below_waist: null, cami_adjuster: 0 }, "上端はバイアステープで始末（見返しなし）・肩ひもは両端を縫い付ける（子どもの号では長さを変える金具を付けません。結ぶひも・リボンも付けない）・あきなし（かぶって着る）・腰丈（丈・上端は号の値）"],
  // 子どものフレンチスリーブのトップス（仮の決め F-13・F-16）: 衿ぐり・後ろあき・袖・丈は号の値。チュニックは 身長 × 0.2 の丈
  "フレンチスリーブのブラウス": [{ below_waist: null }, "身頃から続いた短い袖・後ろあき（ボタン 1 個と糸ループ。ひも・リボンは付けない）・腰丈（衿ぐり・後ろあき・丈は号の値）"],
  "フレンチスリーブのチュニック": [{ below_waist: (r, h) => Math.round(0.2 * h * 10 / 5) * 5, french_flare: 30 }, "身頃から続いた短い袖・後ろあき（ボタン 1 個と糸ループ。ひも・リボンは付けない）・腰が隠れる丈（身長 × 0.2）・裾を少し広げる"],
  // 子どものエプロン（仮の決め E-12・E-17）: どの完成形も、結ぶひものない「後ろで交差する肩ひも」にする。幅・丈・胸当て・ひもの幅・ポケットは号の値
  "クロスバックエプロン": [{}, "胸当てつき・肩ひもを後ろで交差させて両端を縫い付ける（結ぶひもなし、頭からかぶる）・ひざ上の丈・中心にポケット（幅・丈・胸当ては号の値）"],
  "胸当てエプロン": [{ apron_tie: 0 }, "胸当てつき・肩ひもを後ろで交差させて両端を縫い付ける（子どもの号では首ひも・腰ひもを付けません。頭からかぶる）・ひざ上の丈・中心にポケット（幅・丈・胸当ては号の値）"],
  "カフェエプロン": [{ apron_waist: 0, apron_length: null, apron_width: null }, "胸当てつき・肩ひもを後ろで交差させて両端を縫い付ける（子どもの号では、ひもで結ぶだけの腰エプロンは作りません。頭からかぶる）・ひざ上の丈・中心にポケット（幅・丈・胸当ては号の値）"],
  // 子どものスモック（仮の決め X-12・X-17）: 丈・袖丈・袖口・ポケットは号の値。半袖は 袖丈 = 身長 × 0.22、袖口 = 胸囲 × 0.3 + 10 cm
  "スモック": [{}, "ラグラン袖・衿ぐりと袖口はゴム（ひも・ボタンなし、かぶって着る）・長袖・おしりが隠れる丈・前の左右にポケット（丈・袖丈・袖口は号の値）"],
  "半袖のスモック": [{ smock_sleeve: (r, h) => Math.round(2.2 * h / 5) * 5, smock_cuff: (r) => Math.round((0.3 * r.bust + 100) / 5) * 5 }, "ラグラン袖・衿ぐりはゴム（ひも・ボタンなし、かぶって着る）・半袖（袖丈は身長 × 0.22。袖口は三つ折り、ゴムなし）・おしりが隠れる丈・前の左右にポケット"],
  // 子どものレギンス（仮の決め Y-12・Y-17）: 股上・股下・丈は号の値。3 分丈は 丈 = 股上 + 股下 × 0.3（5 mm 単位）
  "レギンス": [{}, "よく伸びるニット・体に沿う脚・足首までの丈・ゴムのウエスト（股上・股下・丈は号の値。ウエストや裾にひもは付けません）"],
  "3 分丈のスパッツ": [{ leggings_length: (r) => Math.round((r.crotch_depth + 0.3 * r.inseam) / 5) * 5 }, "よく伸びるニット・体に沿う脚・ひざ上の丈（股下は号の股下 × 0.3。スカートの下にはける）・ゴムのウエスト（ウエストや裾にひもは付けません）"],
  // ベビー・子どものかぼちゃパンツ（仮の決め BL-13・BL-17）: ゆとり・股上に足す量・股下は号の値。
  // すっきりしたブルマは ゆとり = 号の値 − 6 cm、股下 = 号の値 − 1.5 cm（号の値との差を同じにして、グレーディングでどの号も作れるように）
  "かぼちゃパンツ": [{}, "織物・ウエストと裾にゴム・たっぷりのふくらみ（ゆとり・股上・股下は号の値。ひも・リボン・スナップは付けません）"],
  "すっきりしたブルマ": [{ bloomers_ease: (r) => r.bloomers_ease - 60, bloomers_inseam: (r) => r.bloomers_inseam - 15 }, "織物・ウエストと裾にゴム・ふくらみを抑えた短い形（ゆとりは号の値 − 6 cm、股下は号の値 − 1.5 cm。ひも・リボン・スナップは付けません）"],
  // ベビーのスタイ（仮の決め ST-13・ST-17）: 丈・幅は号の値。大きめのスタイは 丈 = 号の値 + 4 cm、幅 = 号の値 + 3 cm
  // （号の値との差を同じにして、グレーディングでどの号も作れるように）
  "スタイ": [{}, "織物・丸い形・表と裏の 2 枚合わせ（丈・幅は号の値。首の後ろを面ファスナーで留めます。ひも・リボン・スナップは付けません）"],
  "大きめのスタイ": [{ stai_length: (r) => r.stai_length + 40, stai_width: (r) => r.stai_width + 30 }, "織物・丈と幅を大きくした形（丈は号の値 + 4 cm、幅は号の値 + 3 cm。首の後ろを面ファスナーで留めます。ひも・リボン・スナップは付けません）"],
  // 子どもの帽子（仮の決め Z-13・Z-17）: サイドの高さ・つばの幅は号の値。日よけ帽子は つばの幅 = 号の値 + 2 cm、傾き 40°
  "バケットハット": [{}, "下向きのつば・裏つき（サイドの高さ・つばの幅は号の値。あごひも・あごゴムは付けません）"],
  "つばの広い日よけ帽子": [{ hat_brim: (r) => r.hat_brim + 20, hat_slope: 40 }, "つばを広く（号の値 + 2 cm）、水平に近く（傾き 40°）・裏つき（あごひも・あごゴムは付けません。前が見えるか、かぶって確かめます）"],
  // 子どものチューリップハット（仮の決め TH-13・TH-17）: クラウンの深さ・つばの幅は号の値。つば広は つばの幅 = 号の値 + 1.5 cm、傾き 50°
  "チューリップハット": [{}, "6 枚はぎ・下向きのつば・裏つき（クラウンの深さ・つばの幅は号の値。あごひも・あごゴムは付けません）"],
  "つば広のチューリップハット": [{ tulip_brim: (r) => r.tulip_brim + 15, tulip_slope: 50 }, "6 枚はぎ・つばを広く（号の値 + 1.5 cm）、少し開いて（傾き 50°）・裏つき（あごひも・あごゴムは付けません。前が見えるか、かぶって確かめます）"],
  // ベビー・子どものベビーベスト（仮の決め BV-13・BV-17）: ゆとり・丈・肩幅・袖ぐりの深さは号の値。
  // 丈の長いベビーベストは ウエストから裾まで = 背丈 × 0.6（5 mm 単位）、裾の広がり 2 cm
  "ベビーベスト": [{}, "織物・袖なし・前あき（留めずに羽織る）・裏つき（ゆとり・丈・肩幅・袖ぐりは号の値。ボタン・スナップ・ひも・リボンは付けません）"],
  "丈の長いベビーベスト": [{ bvest_below: (r) => Math.round(0.6 * r.back_length / 5) * 5, bvest_flare: 20 }, "織物・袖なし・前あき（留めずに羽織る）・おしりにかかる丈（ウエストから 背丈 × 0.6）・裾を広げた形（片側 2 cm）・裏つき（ボタン・スナップ・ひも・リボンは付けません）"],
  // ベビーの帽子（仮の決め BH-13・BH-17）: クラウンの深さ・つばの幅は号の値。つば広は つばの幅 = 号の値 + 1 cm、傾き 50°
  "ベビーの帽子": [{}, "織物・6 枚はぎ・短めのつば・裏つき（クラウンの深さ・つばの幅は号の値。あごひも・あごゴム・スナップ・てっぺんの飾りは付けません）"],
  "つば広のベビーの帽子": [{ bhat_brim: (r) => r.bhat_brim + 10, bhat_slope: 50 }, "織物・6 枚はぎ・つばを広く（号の値 + 1 cm）、少し開いて（傾き 50°。日よけに）・裏つき（あごひも・あごゴム・スナップ・てっぺんの飾りは付けません。目にかからないか、かぶせて確かめます）"],
  // 子どものサロペットスカート（仮の決め R-11）: 丈・胸当て・肩ひもの幅は号の値
  "サロペットスカート": [{}, "胸当てと肩ひものギャザースカート・後ろはゴムのウエスト・肩ひもは後ろで交差（ずり落ちにくい）・胸当てのポケット・脇ポケット（丈・胸当ては号の値。ボタンはしっかり付ける）"],
  // 子ども服では首まわりのひもは安全のため付けない（JIS L 4129 の考え方）。ボウタイを外した長袖の後ろあきブラウスにする
  "ボウタイブラウス": [{ sleeve_length: (r, n) => Math.round(3.3 * n), sleeve_elastic: 0, bow_tie: 0, below_waist: null }, "後ろあき・長袖（子どもの号では首のひもになるボウタイと、袖が細いので袖口ゴムは付けません）"],
  "パフ袖ブラウス": [{ sleeve_length: null }, "フラットカラー・前あき・袖口ゴムのパフスリーブ（袖丈は号の値）"],
  "タンクトップ": [{ armhole_drop: null, neck_drop: null, neck_widen: 0 }, "ニット・袖なし（袖ぐりと衿ぐりはリブ）"],
  // 子どものジャケット・コート・ベスト（仮の決め S-17〜S-20）: 肩パッドなし、腰のパッチポケットは胸囲（ゆとり込み）の 0.135 倍（9 cm 以上）の
  // 正方形に近い形（深さは 11 cm まで）、後ろのベンツは丈の 0.55 倍（10 cm 以上）、袖口のあきは 6 cm（欄の下限。号で変えるとボタンの数が変わり、グレーディングで重ねられない）。ラペルの幅・ゴージ・見返し・丈・袖は号の値
  "ノーカラージャケット": [{ shoulder_pad: 0, pocket_width: kidPocket, pocket_depth: kidPocketDepth, back_vent: kidVent, sleeve_vent: 60 }, "衿なし・前あき（ボタン 4 個）・2 枚袖・腰のパッチポケット・裏地・後ろのベンツ（肩パッドなし。ポケット・ベンツ・袖口のあきは小さく）"],
  "テーラードジャケット": [{ shoulder_pad: 0, pocket_width: kidPocket, pocket_depth: kidPocketDepth, back_vent: kidVent, sleeve_vent: 60 }, "テーラードカラー（ラペルの幅は号の値）・2 つボタン・2 枚袖・腰のパッチポケット・裏地・後ろのベンツ（肩パッドなし。ポケット・ベンツ・袖口のあきは小さく）"],
  // ダブルは、内側の列のボタンを受ける見返し幅（= 持ち出し。子どもの肩幅では 4〜5.5 cm、仮の決め S-21）が要る。どの号も 5.5 cm にする
  // （号で変えると、グレーディングでほかの号の見返しが足りなくなる。100 の前身頃にも入る）。ラペルの幅は号の値。
  // 重なりが肩幅に比例して小さくなったので、100 でも当てられる（S-20 の「100 は当てない」は S-21 でやめた）
  "ダブルのジャケット": [{ shoulder_pad: 0, facing_width: 55, pocket_width: (r) => Math.max(80, kidPocket(r) - 20), pocket_depth: kidPocketDepth, back_vent: kidVent, sleeve_vent: 60 }, "ピークドラペル・ダブルの前合わせ（重なりは肩幅に合わせて小さく）・2 枚袖・腰のパッチポケット・裏地・後ろのベンツ（肩パッドなし。見返し幅 5.5 cm、ポケット・ベンツ・袖口のあきは小さく）"],
  "チェスターコート": [{ shoulder_pad: 0, pocket_width: kidPocket, sleeve_vent: 60 }, "テーラードカラー・3 つボタン・ひざ上の丈・2 枚袖・腰のパッチポケット・小さめの胸の箱ポケット・裏地（肩パッドと後ろのベンツはなし。首や裾のひもは付けません）"],
  "スーツのベスト": [{ buttons: null, vest_point: null }, "袖なし・衿なし・V あき・ボタン 4 個・前の裾のとがり・腰の箱ポケット・裏地（丈・V あき・とがりは号の値。後ろのベルトは付けません）"],
  "ボタンダウンシャツ": [{ shirt_yoke: null, below_waist: null, shirttail: null, buttons: null, front_yoke: null, back_fold: null, cuff_height: null, sleeve_placket: 0 }, "ボタンダウン・表前立て・ヨーク・ボックスプリーツ・小さめの胸ポケット（袖口はカフスなしの号の値なので剣ボロなし）"],
};
// ボタンを並べるときの分け方（STYLE_PRESETS のアイテムで決める）
// ジャケットの作りを使うアイテム（コートは既定と一部の決まりだけが違う、仮の決め C-01）
const jacketLike = (id) => id === "jacket" || id === "coat";
const STYLE_GROUPS = [["トップス", /^(bodice|tee|hoodie|cardigan|sweat|french|smock)/], ["ジャケット", /^jacket$/], ["コート", /^coat$/], ["ベスト", /^vest$/], ["ワンピース", /^dress$/], ["キャミソール", /^camisole$/], ["エプロン", /^apron$/], ["スカート", /^(tight|aline|flare|gather|pleat|salopette|wrap)$/], ["パンツ", /^(pants|jogger|leggings)$/], ["帽子", /^(hat|tulip)$/], ["ベビー", /^(bloomers|stai|babyvest|babyhat)$/]];
// プリセットを当てるときに残す値（採寸・ゆとり・縫い代）。丈や裾幅などは既定に戻す
// 胸当ての幅（サロペットスカート、仮の決め R-05）は婦人の号の表でも胸囲から決まるので、採寸と同じに残す
// 紳士の号で当てるときの差し替え（仮の決め G-24）: [差し替え, 紳士用のひとこと]。関数は号の値から計算（KID_STYLE と同じ形）。
// スウェットパンツの裾の一周は 号のジョガーの裾（表の裾幅 − 10 cm）+ 8 cm = 表の裾幅 − 2 cm（S 40・M 42・L 44・XL 46・XXL 48 cm）
const MEN_STYLE = {
  // 開衿（仮の決め B-57）: 紳士は 1 個目のボタンを衿ぐりから 9 cm 下、丈とボタンの数は号の値（ウエストから 30 cm・7 個）。半袖は袖丈 27 cm・袖口 30 cm
  "開衿シャツ": [{ open_collar_first: 90, below_waist: null, buttons: null, sleeve_length: 270, cuff_width: 300 }, "開衿（オープンカラー）・半袖（袖丈 27 cm）・箱型・後ろヨーク・胸ポケット・腰が隠れる丈・まっすぐな裾・ボタン 7 個（1 個目は衿ぐりから 9 cm 下）"],
  "パジャマの上着": [{ open_collar_first: 90, below_waist: null, buttons: null, cuff_width: null }, "開衿（オープンカラー）・長袖（カフスなし）・箱型・ヨークなし・胸ポケット・腰が隠れる丈・まっすぐな裾・ボタン 7 個（1 個目は衿ぐりから 9 cm 下）"],
  "スウェットパンツ": [{ hem_width: (r) => r.hem_width + 80 }, "ニット・ゴムのウエスト（共布の二つ折りのベルト）・まっすぐな脚（裾の一周は号に合わせて 40〜48 cm）・裾は折り返し（リブなし）・脇ポケット（ウエストのひもなし）"],
};
const KEEP_ON_STYLE = new Set(["bust", "waist", "hip", "back_length", "shoulder_width", "neck", "bust_ease", "waist_ease", "hip_ease", "seam_allowance", "crotch_depth", "hip_depth", "bib_width", "head", "inseam", "leggings_fit", "hat_ease", "stai_ease", "tulip_ease", "bvest_ease", "bhat_ease"]);
function stylePreset(i) {
  const [name, id, given, note] = STYLE_PRESETS[i];
  const g = state.meta.garments.find((x) => x.id === id);
  if (!g) return;
  const row = sizeRow(id), custom = (state.size || {})[id] === "custom";
  const old = state.values[id] || {}, keep = {};
  // 号の値: 自分の寸法では、今の欄の値をいちばん近い号の値より優先する
  const rv = row ? { ...row.values } : {};
  // （体の寸法の欄だけ。丈・裾幅などは号の値から計算し直すので、見本を何度当てても同じになる）
  if (custom) for (const k of Object.keys(rv)) if (KEEP_ON_STYLE.has(k) && Number.isFinite(old[k])) rv[k] = old[k];
  const values = { ...given };
  // 残す値のうち、このアイテムのほかの完成形が決めた値（ビッグシルエットのゆとり 28 cm など。子どもの号では差し替えの値）のままのものは、
  // 残さずに号の値・既定へ戻す（仮の決め V-15。前の完成形の値が次の完成形に残らない）。自分で直した値（どの完成形の値とも違う）は残す
  const madeBy = (k) => STYLE_PRESETS.some(([nm, pid, gv]) => {
    if (pid !== id) return false;
    const kx = row && kidTable(row.table) ? (KID_STYLE[nm] || [{}])[0][k] : row && row.table === "m" ? (MEN_STYLE[nm] || [{}])[0][k] : undefined;
    return (kx == null ? gv[k] : typeof kx === "function" ? kx(rv, Number(row.name)) : kx) === old[k];
  });
  const stale = new Set(Object.keys(old).filter((k) => KEEP_ON_STYLE.has(k) && !PROFILE_KEYS.includes(k) && Number.isFinite(old[k]) && madeBy(k)));
  if (custom && row) for (const k of stale) if (k in row.values) rv[k] = row.values[k];
  const kid = row && kidTable(row.table) && KID_STYLE[name], men = row && row.table === "m" && MEN_STYLE[name];
  if (kid || men) for (const [k, x] of Object.entries((kid || men)[0])) {
    if (x === null) delete values[k];
    else values[k] = typeof x === "function" ? x(rv, Number(row.name)) : x;
  }
  // 子どもの号で作れない見本（ダブルのジャケットの 100 など）は、理由を出して何も変えない
  const refuse = kid && kid[2] && kid[2](rv, Number(row.name));
  if (refuse) { msg(`${name}を当てられませんでした（${refuse}）。`, true); return; }
  snapshot();
  for (const f of g.fields) if (KEEP_ON_STYLE.has(f.name) && Number.isFinite(old[f.name]) && !stale.has(f.name)) keep[f.name] = old[f.name];
  // 紳士・子どもの号のときは、その号の値（スカート丈・袖丈など）を見本が決めない所に残す（大人の既定に戻さない）
  if (row && row.table && row.table !== "w") for (const [k, x] of Object.entries(rv)) if (!(k in values)) keep[k] = x;
  // 子どものスカートでは、見本の丈・ひだも子どもの号の値にする（大人の丈では足首より長くなる）
  const kidWins = row && row.table === "k" && ["gather", "flare", "pleat", "aline", "wrap"].includes(id) ? ["length", "pleats", "pleat_depth"].filter((k) => k in rv) : [];
  const hadEdits = Object.keys(state.edits).some((k) => k.startsWith(id + "|")) || (state.pops[id] || []).length || (state.notches[id] || []).length || Object.keys(state.seams[id] || {}).length;
  const vals = { ...keep, ...values };
  for (const k of kidWins) vals[k] = rv[k];
  state.values = { ...state.values, [id]: vals };
  for (const k of Object.keys(state.edits)) if (k.startsWith(id + "|")) delete state.edits[k];
  state.pops = { ...state.pops, [id]: [] }; state.notches = { ...state.notches, [id]: [] }; state.seams = { ...state.seams, [id]: {} };
  if ((state.skip[id] || []).length) { state.skip = { ...state.skip, [id]: [] }; try { localStorage.setItem(SKIP_STORE, JSON.stringify(state.skip)); } catch (e) { /* 残せなくても使える */ } }
  state.garment = id; state.style = name; state.sel = null; state.measure = []; state.marker = null;
  $("garment").value = id;
  patternPane();
  if (!redraft()) {
    const reason = $("perr").textContent;
    applyDoc(JSON.parse(state.undo.pop()));
    msg(`${name}を当てられませんでした（${reason}）。`, true);
    return;
  }
  fit(); markPane();
  msg(`${name}にしました（${kid ? kid[1] + "。子どもの号に合わせて変えています" : men ? men[1] : note}）。寸法はこのアイテムの号数か採寸の欄で直してください。${hadEdits ? "このアイテムの点の編集は取り消しました。" : ""}元に戻すで戻せます。`);
}

// ---- 採寸プロフィール（人ごとの体の寸法。このブラウザに残し、作業ファイルには入れない） ----
const PROFILE_KEYS = ["bust", "waist", "hip", "back_length", "shoulder_width", "neck", "hip_depth", "crotch_depth"];
const PROFILE_STORE = "appare-craft-web/profiles/v1", PROFILE_MAX = 20;
// プリーツの hip_depth は「縫い止まりの深さ」で体の寸法ではないので、プロフィールでは書かない
const profileKeysOf = (g) => PROFILE_KEYS.filter((k) => g.fields.some((f) => f.name === k) && !(g.id === "pleat" && k === "hip_depth"));
const profName = (s) => String(s || "").normalize("NFKC").trim().slice(0, 20);
function loadProfiles() {
  let d = null;
  try { d = JSON.parse(localStorage.getItem(PROFILE_STORE) || "null"); } catch (e) { d = null; }
  const list = d && d.v === 1 && Array.isArray(d.list) ? d.list : [];
  const out = [];
  for (const p of list) {
    const name = p && profName(p.name);
    if (!name || out.some((q) => q.name === name) || !p.values || typeof p.values !== "object") continue;
    const values = {};
    for (const k of PROFILE_KEYS) if (Number.isFinite(p.values[k]) && p.values[k] >= 1 && p.values[k] <= 3000) values[k] = p.values[k];
    if (Object.keys(values).length) out.push({ name, values });
    if (out.length >= PROFILE_MAX) break;
  }
  return out;
}
function storeProfiles(list) {
  try { localStorage.setItem(PROFILE_STORE, JSON.stringify({ v: 1, list })); return true; } catch (e) { msg("採寸を保存できませんでした（このブラウザでは残せません）。", true); return false; }
}
function profilePane(sel) {
  const list = loadProfiles();
  $("prof").innerHTML = `<option value="">— 採寸を選ぶ —</option>` + list.map((p, i) => `<option value="${i}">${esc(p.name)}</option>`).join("");
  const i = list.findIndex((p) => p.name === sel);
  $("prof").value = i >= 0 ? String(i) : "";
}
function profileSave() {
  if (!state.draftOk) { msg("製図できる値になってから保存してください。", true); return; }
  const list = loadProfiles(), cur = list[+$("prof").value];
  const name = profName($("profname").value) || (cur && cur.name);
  if (!name) { msg("採寸を保存する名前を入れてください（例: 自分）。", true); $("profname").focus(); return; }
  const vals = state.values[state.garment] || {}, add = {};
  for (const k of profileKeysOf(G())) if (Number.isFinite(vals[k])) add[k] = vals[k];
  const old = list.find((p) => p.name === name);
  if (!old && list.length >= PROFILE_MAX) { msg(`採寸は ${PROFILE_MAX} 人分までです。使わないものを消してください。`, true); return; }
  if (old) old.values = { ...old.values, ...add }; else list.push({ name, values: add });
  if (!storeProfiles(list)) return;
  $("profname").value = "";
  profilePane(name);
  msg(`採寸「${name}」を${old ? "更新" : "保存"}しました（${Object.keys(add).length} 項目。このブラウザに残ります）。`);
}
function profileApply() {
  const p = loadProfiles()[+$("prof").value];
  if ($("prof").value === "" || !p) { msg("当てる採寸を選んでください。", true); return; }
  snapshot();
  const skipped = [];
  for (const g of state.meta.garments) {
    const keys = profileKeysOf(g).filter((k) => k in p.values);
    if (!keys.length) continue;
    const base = {};
    for (const f of g.fields) base[f.name] = f.default;
    const next = { ...base, ...(state.values[g.id] || {}) };
    for (const k of keys) next[k] = p.values[k];
    if (g.id !== state.garment) {
      const d = call({ op: "draft", garment: g.id, values: toSend(next, g) });
      if (!d.ok) { skipped.push(g.ja || g.id); continue; }
    }
    state.values = { ...state.values, [g.id]: next };
    state.size = { ...state.size, [g.id]: "custom" };
    if (state.sizeFrom) delete state.sizeFrom[g.id];
  }
  patternPane();
  if (!redraft()) {
    const reason = $("perr").textContent;
    applyDoc(JSON.parse(state.undo.pop()));
    profilePane(p.name);
    msg(`採寸「${p.name}」は今のアイテムに当てられませんでした（${reason}）。`, true);
    return;
  }
  markPane();
  const lack = profileKeysOf(G()).filter((k) => !(k in p.values)).map((k) => (G().fields.find((f) => f.name === k) || {}).ja || k);
  msg(`採寸「${p.name}」を当てました。${lack.length ? `この採寸にない項目（${lack.join("、")}）は今の値のままです。` : ""}${skipped.length ? `${skipped.join("、")}は製図できない値になるので当てませんでした。` : ""}元に戻すで戻せます。`);
}
function profileDelete() {
  const list = loadProfiles(), i = +$("prof").value;
  if ($("prof").value === "" || !list[i]) { msg("消す採寸を選んでください。", true); return; }
  const [p] = list.splice(i, 1);
  if (!storeProfiles(list)) return;
  profilePane();
  msg(`採寸「${p.name}」を消しました（元に戻すでは戻りません）。`);
}

// ---- 採寸のしかた（欄の名前 → 測り方。length はアイテムで分ける） ----
const MEASURE_HOW = {
  waist: "いちばん細いところを水平に一周。締めずにぴったり（ゆとりは別の欄で足します）。",
  hip: "おしりのいちばん出ているところを水平に一周。",
  hip_depth: "ウエストからヒップの高さまで、脇で縦に。",
  length: "ウエストから裾にしたい位置まで、脇で縦に（ベルトの分は含めない）。",
  skirt_length: "ウエストからスカートの裾にしたい位置まで、脇で縦に。",
  bust: "胸のいちばん出ているところを水平に一周。",
  back_length: "首の後ろのいちばん出ている骨から、ウエストまで背中に沿って。",
  shoulder_width: "背中側で、左右の肩先（肩の骨の端）の間をまっすぐ。",
  neck: "首の付け根を一周。",
  sleeve_length: "肩先から、ひじを通って手首の骨まで。腕を少し曲げて。",
  crotch_depth: "いすに座って、ウエストから座面まで脇で縦に。",
};
const HOW_NOTE = "下着の上から、メジャーを締めすぎずに。2 回測って同じか確かめます。";
function showHow(name) {
  const el = $("howhint"), t = MEASURE_HOW[name];
  if (el) el.textContent = t ? `${(G().fields.find((f) => f.name === name) || {}).ja || ""}の測り方: ${t}` : "";
}

// ---- パネル ----
function patternPane() {
  const g = G();
  const TABLES = [["w", "婦人"], ["m", "紳士"], ["h", "頭まわり（cm）"], ["b", "ベビー（身長 cm）"], ["k", "子ども（身長 cm）"]];
  const opt = (s) => `<option value="${esc(s.name)}">${esc(s.label)}</option>`;
  const used = TABLES.filter(([t]) => g.sizes.some((s) => s.table === t));
  $("size").innerHTML = (used.length > 1 ? used.map(([t, ja]) => `<optgroup label="${ja}">${g.sizes.filter((s) => s.table === t).map(opt).join("")}</optgroup>`).join("") : g.sizes.map(opt).join("")) + `<option value="custom">自分の寸法</option>`;
  $("size").value = state.size[g.id] || defSize(g);
  sizeHint();
  const vals = state.values[g.id] || {};
  $("stylenow").textContent = state.style ? `完成形: ${state.style}（ここから寸法や形を直せます）` : "";
  let h = "", grp = null;
  for (const f of g.fields) {
    if (f.group !== grp) {
      if (grp !== null) h += `</details>`;
      grp = f.group;
      h += `<details class="grp" data-grp="${esc(grp)}"><summary><h2>${esc(GROUP_JA[grp] || grp)}${g.fields.some((x) => x.group === grp && x.unit === "mm") ? "（cm）" : ""}<span class="chg"></span></h2></summary>`;
      if (grp === "body") h += `<p class="hint" id="howhint" aria-live="polite">点線の付いた欄を選ぶと、ここに測り方が出ます（使い方 →「採寸のしかた」に一覧）。</p>`;
      if (grp === "body" && g.id === "pants") h += `<div class="presets" role="group" aria-label="パンツの型">${PANTS_PRESETS.map(([k, ja]) => `<button type="button" class="btn" data-ppreset="${k}">${ja}</button>`).join("")}</div>`;
      if (grp === "sleeve") h += `<div class="presets" role="group" aria-label="袖丈の型">${SLEEVE_PRESETS.map(([k, ja]) => `<button type="button" class="btn" data-preset="${k}">${ja}</button>`).join("")}</div>`;
    }
    if (f.name === skirtLenField(g)) h += `<div class="presets" role="group" aria-label="スカート丈の型">${SKIRT_PRESETS.map(([k, ja]) => `<button type="button" class="btn" data-lpreset="${k}">${ja}</button>`).join("")}</div>`;
    const v = vals[f.name] != null && Number.isFinite(vals[f.name]) ? vals[f.name] : f.default;
    const q = esc(normQ(`${f.ja} ${GROUP_JA[grp] || grp}`));
    if (f.unit === "flag") { h += `<div class="fld" data-q="${q}"><label class="chk"><input id="f-${esc(f.name)}" data-f="${esc(f.name)}" type="checkbox" ${v >= 0.5 ? "checked" : ""}>${esc(f.ja)}</label></div>`; continue; }
    const u = f.unit && f.unit !== "mm" ? `（${unitJa(f)}）` : "";
    const how = MEASURE_HOW[f.name];
    h += `<div class="fld" data-q="${q}"><label class="row"><span${how ? ` class="how" title="${esc(how)}"` : ""}>${esc(f.ja)}${u}</span><input id="f-${esc(f.name)}" data-f="${esc(f.name)}" type="number" step="${unitStep(f)}" value="${+(v / per(f)).toFixed(2)}"></label></div>`;
  }
  if (grp !== null) h += `</details>`;
  $("fields").innerHTML = h;
  updateUnused();
  panelState();
}
// ---- 設定パネルの折りたたみと検索 ----
const normQ = (s) => String(s).normalize("NFKC").toLowerCase().replace(/\s+/g, " ");
// グループの中で既定から変えた欄の数（採寸のグループは号数で必ず変わるので数えない）
function changedIn(grp) {
  let n = 0;
  if (grp === "body") return 0;
  for (const f of G().fields.filter((x) => x.group === grp)) {
    const el = $("f-" + f.name);
    if (!el) continue;
    const v = el.type === "checkbox" ? (el.checked ? 1 : 0) : parseFloat(el.value) * per(f);
    if (Number.isFinite(v) && Math.abs(v - f.default) > 1e-6) n++;
  }
  return n;
}
function updateCounts() {
  document.querySelectorAll("#fields details.grp").forEach((d) => {
    const n = changedIn(d.dataset.grp);
    d.querySelector(".chg").textContent = n ? `・${n} つ変更` : "";
  });
}
// 開き方: 検索中は一致のあるグループ > すべて開く > ユーザーが開け閉めしたもの > 採寸と、変えた欄のあるグループ
function panelState() {
  const q = normQ($("fsearch").value.trim());
  let hits = 0;
  document.querySelectorAll("#fields details.grp").forEach((d) => {
    const flds = [...d.querySelectorAll(".fld")];
    let any = false;
    for (const f of flds) { const m = !q || f.dataset.q.includes(q); f.hidden = !m; if (m && q) { any = true; hits++; } }
    d.querySelectorAll(".presets, #howhint").forEach((x) => { x.hidden = !!q; });
    const grp = d.dataset.grp, user = state.open[grp];
    d.hidden = !!q && !any;
    d.open = q ? any : state.openAll ? true : user != null ? user : grp === "body" || changedIn(grp) > 0;
  });
  updateCounts();
  $("fsres").textContent = q ? (hits ? `${hits} 件` : "見つかりません") : "";
  $("fopen").setAttribute("aria-pressed", String(!!state.openAll));
  $("fopen").textContent = state.openAll ? "すべて閉じる" : "すべて開く";
}
// エラーの欄が見えるように、グループを開いて（検索で隠れていれば出して）近くまでスクロールする
function revealField(el) {
  if (!el) return;
  const fld = el.closest(".fld"), d = el.closest("details.grp");
  if (fld) fld.hidden = false;
  if (d) { d.hidden = false; d.open = true; }
  if (document.activeElement !== el) el.scrollIntoView({ block: "nearest" });
}
// prev: 前に選んでいた号。表（婦人・紳士・子ども）が変わったら、ほかの表の行にだけある項目を欄の既定値に戻す
function applySize(name, prev) {
  const g = G(), row = g.sizes.find((s) => s.name === name);
  if (!row) return;
  const before = prev === "custom" ? baseSize() : g.sizes.find((s) => s.name === prev);
  if (before && before.table !== row.table) {
    const others = new Set(g.sizes.filter((s) => s.table !== row.table).flatMap((s) => Object.keys(s.values)));
    for (const k of others) {
      const f = g.fields.find((x) => x.name === k);
      if (!f || k in row.values || !$("f-" + k)) continue;
      if (f.unit === "flag") $("f-" + k).checked = f.default >= 0.5;
      else $("f-" + k).value = f.default / per(f);
    }
  }
  for (const [k, v] of Object.entries(row.values)) {
    const f = G().fields.find((x) => x.name === k);
    if (!f || !$("f-" + k)) continue;
    if (f.unit === "flag") $("f-" + k).checked = v >= 0.5;
    else $("f-" + k).value = v / per(f);
  }
}
function layersPane() {
  $("tab-lay").innerHTML = "<h2>表示する線</h2>" + LAYERS.map(([k, ja, col]) =>
    `<label class="chk"><input type="checkbox" data-layer="${k}" ${state.layers[k] ? "checked" : ""}><i style="border-color:${col}${k === "dart" ? ";border-top-style:dashed" : ""}"></i>${ja}</label>`).join("") +
    `<p class="hint">裁断線は仕上がり線から縫い代の分だけ外側の線です。</p>`;
}
const segLen = (a, b) => Math.hypot(b[0] - a[0], b[1] - a[1]);
// 辺ごとの縫い代の指定: state.seams[garment]["piece|ci|si"] = mm
function seamEdges(garment) {
  const out = {};
  for (const [k, mm] of Object.entries(state.seams[garment] || {})) {
    const [piece, ci, si] = k.split("|");
    (out[piece] = out[piece] || []).push([+ci, +si, mm]);
  }
  for (const [lin, src] of Object.entries(MIRROR)) if (out[src]) out[lin] = out[src];
  return out;
}
const seamKey = (r) => `${r.piece}|${r.ci}|${r.si}`;
// ---- 自分の合印: state.notches[garment] = [{piece, ci, si, t}]（t は区間の長さに対する割合） ----
function arcInfo(pts) {
  const acc = [0];
  for (let i = 1; i < pts.length; i++) acc.push(acc[i - 1] + segLen(pts[i - 1], pts[i]));
  return { acc, len: acc[acc.length - 1] };
}
function arcAt(pts, s) {
  const { acc, len } = arcInfo(pts);
  s = Math.max(0, Math.min(len, s));
  let i = 1;
  while (i < pts.length - 1 && acc[i] < s) i++;
  const a = pts[i - 1], b = pts[i], l = acc[i] - acc[i - 1] || 1, u = (s - acc[i - 1]) / l;
  return { p: [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u], dir: [(b[0] - a[0]) / l, (b[1] - a[1]) / l] };
}
function arcOf(pts, q) { // 点 q に最も近い位置の、始点からの長さ
  const { acc } = arcInfo(pts);
  let best = 0, bd = Infinity;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1], b = pts[i], vx = b[0] - a[0], vy = b[1] - a[1], l2 = vx * vx + vy * vy || 1;
    const u = Math.max(0, Math.min(1, ((q[0] - a[0]) * vx + (q[1] - a[1]) * vy) / l2));
    const d = Math.hypot(a[0] + u * vx - q[0], a[1] + u * vy - q[1]);
    if (d < bd) { bd = d; best = acc[i - 1] + u * Math.sqrt(l2); }
  }
  return best;
}
function insidePoly(poly, q) {
  let c = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const a = poly[i], b = poly[j];
    if ((a[1] > q[1]) !== (b[1] > q[1]) && q[0] < a[0] + ((q[1] - a[1]) / (b[1] - a[1])) * (b[0] - a[0])) c = !c;
  }
  return c;
}
// 1 枚のパーツ（render の答え）に、そのパーツの自分の合印の線を付ける
function userNotchesOf(part, list) {
  const out = [];
  (list || []).forEach((n, idx) => {
    if (n.piece !== srcName(part.name)) return;
    const c = part.curves && part.curves[n.ci], sg = c && c.segs && c.segs[n.si];
    if (!sg) return;
    const { len } = arcInfo(sg.pts);
    const { p, dir } = arcAt(sg.pts, n.t * len);
    let nx = -dir[1], ny = dir[0];
    if (!insidePoly(part.stitch, [p[0] + nx * 1.5, p[1] + ny * 1.5])) { nx = -nx; ny = -ny; }
    out.push({ idx, pos: p, line: [[p[0] + nx * 0.1, p[1] + ny * 0.1], [p[0] + nx * 5, p[1] + ny * 5]], at: n.t * len, len });
  });
  return out;
}
const notchList = (g) => state.notches[g || state.garment] || [];
function setNotches(list) { snapshot(); state.notches = { ...state.notches, [state.garment]: list }; rebuild(); }
// ---- 線の選択（仕上がり線の区間: スプラインは 1 本、折れ線は辺ごと） ----
const sameRef = (x, y) => x.piece === y.piece && x.ci === y.ci && x.si === y.si;
function segOf(ref) {
  const p = state.geo && state.geo.parts.find((q) => q.name === ref.piece);
  const c = p && p.curves[ref.ci];
  return (c && c.segs && c.segs[ref.si]) || null;
}
function distToPolyline(sx, sy, pts) {
  let best = Infinity;
  for (let i = 1; i < pts.length; i++) {
    const [ax, ay] = toScreen(pts[i - 1]), [bx, by] = toScreen(pts[i]);
    const vx = bx - ax, vy = by - ay, l2 = vx * vx + vy * vy;
    const t = l2 ? Math.max(0, Math.min(1, ((sx - ax) * vx + (sy - ay) * vy) / l2)) : 0;
    best = Math.min(best, Math.hypot(ax + t * vx - sx, ay + t * vy - sy));
  }
  return best;
}
function hitLine(sx, sy, r = 6 * HIT) {
  let best = null, bd = r;
  for (const p of state.geo.parts) (p.curves || []).forEach((c, ci) => (c.segs || []).forEach((s, si) => {
    const d = distToPolyline(sx, sy, s.pts);
    if (d < bd) { bd = d; best = { piece: p.name, ci, si }; }
  }));
  return best;
}
function lineName(ref) {
  const p = state.geo.parts.find((q) => q.name === ref.piece), c = p.curves[ref.ci];
  const kind = c.kind === "spline" ? "曲線" : "直線";
  const same = p.curves.flatMap((q, i) => q.segs.map((s, j) => [i, j, q.kind]));
  const n = same.filter(([i, , k]) => (k === "spline") === (c.kind === "spline")).findIndex(([i, j]) => i === ref.ci && j === ref.si) + 1;
  return `${p.ja}の${kind} ${n}`;
}
// 身頃の袖ぐりの線の番号（出来上がり線の中で）。身頃の輪郭は 中心（前端）・衿ぐり・肩・袖ぐり・脇・裾 の順なので、
// 4 本目が製図直後 4 点の曲線ならそれ（衿ぐりの点の数に左右されない）。輪郭の形が違うパーツでは 4 点の最初の曲線。なければ -1
function armholeIx(p) {
  const is4 = (k) => !!p.curves[k] && p.curves[k].kind === "spline" && (p.n0s ? p.n0s[k] : p.curves[k].n) === 4;
  return p.curves.length >= 6 && is4(3) ? 3 : p.curves.findIndex((c, k) => is4(k));
}
function checks() {
  const g = state.geo, by = (n) => g.parts.find((p) => p.name === n);
  const out = [];
  const st = (p) => p.paths.filter((q) => q.role === "Stitch");
  const side = (p) => {
    const s = st(p), c = p.curves;
    return s.length === 4 ? segLen(s[0].pts[1], s[0].pts[2]) + c[1].len : c[1].len + c[2].len;
  };
  const fs = by("FrontSkirt"), bs = by("BackSkirt");
  if (fs && bs) out.push(["前後の脇線の差", side(fs) - side(bs), 3, "前の脇線 − 後ろの脇線"]);
  // 巻きスカート（仮の決め A-05）: ベルトの長さ − ウエストの縫い目の合計（前スカート 2 枚 + 後ろスカート。ダーツを縫ったあと）
  const wfr = by("WrapFront"), wbelt = by("Waistband"), wfit = (state.draft && state.draft.fit) || {};
  if (wfr && wbelt && wfit.waist_seam_ext != null) { const xs = wbelt.stitch.map((a) => a[0]); out.push(["ベルトとウエストの縫い目の差", Math.max(...xs) - Math.min(...xs) - (2 * (wfit.waist_seam_front + wfit.waist_seam_ext) + wfit.waist_seam_back), 3, "ベルトの長さ −（前スカート 2 枚 + 後ろスカートのウエストの縫い目）"]); }
  // キャミソール（仮の決め U-19）: 前後の脇（前は胸ダーツを縫ったあと）、身頃と見返しの上端（線 1 から、前は 5 本・後ろは 3 本）
  const cmf = by("CamiFront"), cmb = by("CamiBack");
  if (cmf && cmb) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, topLen = (q, k) => { let t = 0; for (let i = 1; i <= k; i++) t += L(q, i); return t; };
    out.push(["前後の脇線の差", L(cmf, 0) - (wfit.bust_dart || 0) - L(cmb, 0), 3, "前の脇（胸ダーツを縫ったあと）− 後ろの脇"]);
    const cff = by("CamiFrontFacing"), cbf = by("CamiBackFacing");
    if (cff) out.push(["前の上端と見返しの差", topLen(cmf, 5) - topLen(cff, 5), 3, "前身頃の上端 − 前見返しの上端"]);
    if (cbf) out.push(["後ろの上端と見返しの差", topLen(cmb, 3) - topLen(cbf, 3), 3, "後ろ身頃の上端 − 後ろ見返しの上端"]);
    if (cff && cbf) out.push(["見返しの脇の差", L(cff, 0) - L(cbf, 0), 3, "前見返しの脇 − 後ろ見返しの脇"]);
  }
  // フレンチスリーブのトップス（仮の決め F-17）: 線は 脇 0・袖口 1・肩 2・衿ぐり 3（見返しは 肩 0・衿ぐり 1）
  const frf = by("FrenchFront"), frb = by("FrenchBack");
  if (frf && frb) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
    out.push(["前後の脇線の差", L(frf, 0) - L(frb, 0), 3, "前の脇 − 後ろの脇"]);
    out.push(["前後の肩線の差", L(frf, 2) - L(frb, 2), 3, "前の肩（袖の上の線まで）− 後ろの肩"]);
    out.push(["前後の袖口の差", L(frf, 1) - L(frb, 1), 3, "前の袖口 − 後ろの袖口（脇で合う）"]);
    const fff = by("FrenchFrontFacing"), fbf = by("FrenchBackFacing");
    if (fff) out.push(["前の衿ぐりと見返しの差", L(frf, 3) - L(fff, 1), 3, "前身頃の衿ぐり − 前見返しの衿ぐり"]);
    if (fbf) out.push(["後ろの衿ぐりと見返しの差", L(frb, 3) - L(fbf, 1), 3, "後ろ身頃の衿ぐり − 後ろ見返しの衿ぐり"]);
    if (fff && fbf) out.push(["見返しの肩の差", L(fff, 0) - L(fbf, 0), 3, "前見返しの肩 − 後ろ見返しの肩"]);
  }
  // スモック（仮の決め X-15）: 身頃の線は 脇 0・ラグラン線 1・衿ぐり 2・ラグラン線 3・脇 4・裾 5、袖は 袖下 0・ラグラン線 1・上の辺 2・ラグラン線 3・袖下 4・袖口 5
  const smf = by("SmockFront"), smb = by("SmockBack"), sms = by("SmockSleeve");
  if (smf && smb && sms) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
    out.push(["前後の脇線の差", L(smf, 0) - L(smb, 0), 3, "前の脇 − 後ろの脇"]);
    out.push(["前のラグラン線の差", L(smf, 1) - L(sms, 1), 3, "前身頃のラグラン線 − 袖のラグラン線"]);
    out.push(["後ろのラグラン線の差", L(smb, 1) - L(sms, 3), 3, "後ろ身頃のラグラン線 − 袖のラグラン線"]);
    out.push(["袖下の左右の差", L(sms, 0) - L(sms, 4), 3, "袖下の前側 − 後ろ側"]);
  }
  // レギンス（仮の決め Y-15）: 線は 後ろ側の股下 0・後ろの股ぐり 1・上の辺 2・前の股ぐり 3・前側の股下 4・裾 5
  const lgl = by("LeggingsLeg");
  if (lgl) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, lf = (state.draft && state.draft.fit) || {};
    out.push(["股下の前後の差", L(lgl, 4) - L(lgl, 0), 3, "前側の股下 − 後ろ側の股下（1 枚の中で縫い合わせる）"]);
    if (lf.waist_elastic > 0) out.push(["ウエストの縮める分量", 2 * L(lgl, 2) / lf.waist_elastic, null, "上の辺の一周 ÷ ゴムの長さの目安", "ratio"]);
  }
  // かぼちゃパンツ（仮の決め BL-15）: 線は 後ろ側の股下 0・後ろの股ぐり 1・上の辺 2・前の股ぐり 3・前側の股下 4・裾 5
  const blm = by("BloomersLeg");
  if (blm) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, bf = (state.draft && state.draft.fit) || {};
    out.push(["股下の前後の差", L(blm, 4) - L(blm, 0), 3, "前側の股下 − 後ろ側の股下（1 枚の中で縫い合わせる）"]);
    if (bf.waist_elastic > 0) out.push(["ウエストの縮める分量", 2 * L(blm, 2) / bf.waist_elastic, null, "上の辺の一周 ÷ ゴムの長さの目安", "ratio"]);
    if (bf.bloomers_leg_elastic > 0) out.push(["裾の縮める分量", L(blm, 5) / bf.bloomers_leg_elastic, null, "裾の一周 ÷ 裾のゴムの長さの目安（片脚）", "ratio"]);
  }
  // ベビーベスト（仮の決め BV-15）: 後ろの線は 裾 0・脇 1・袖ぐり 2・肩 3・衿ぐり 4（左は 肩 5・袖ぐり 6・脇 7）、
  // 前の線は 裾 0・脇 1・袖ぐり 2・肩 3・衿ぐり 4・前端 5（・角の丸み 6）
  const bvb = by("BabyVestBack"), bvf = by("BabyVestFront");
  if (bvb && bvf) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
    out.push(["肩の差", L(bvf, 3) - L(bvb, 3), 3, "前の肩 − 後ろの肩（縫い合わせる）"]);
    out.push(["脇の差", L(bvf, 1) - L(bvb, 1), 3, "前の脇 − 後ろの脇（縫い合わせる）"]);
  }
  // スタイ（仮の決め ST-15）: 線は 外まわり 0・右の帯の先 1・衿ぐり 2・左の帯の先 3
  const sti = by("Stai");
  if (sti) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, sf = (state.draft && state.draft.fit) || {};
    if (sf.stai_neck_round > 0) {
      out.push(["衿ぐりと首回りの差", L(sti, 2) - 2 * (sf.stai_tab_extra || 0) - sf.stai_neck_round, 3, "留めたときの衿ぐりの一周 −（首回り + ゆとり）。面ファスナーの中心どうしを重ねて留めたとき"]);
      out.push(["左右の帯の先の差", L(sti, 1) - L(sti, 3), 3, "右の帯の先 − 左の帯の先（左右が同じ形）"]);
    }
  }
  // 帽子（仮の決め Z-15）: トップの線は 前の半分 0・後ろの半分 1、サイド・ブリムは 外側（下）の辺 0・右の端 1・内側（上）の辺 2・左の端 3
  const htt = by("HatTop"), hts = by("HatSide"), htb = by("HatBrim");
  if (htt && hts && htb) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
    out.push(["トップとサイドの差", L(htt, 0) + L(htt, 1) - 2 * L(hts, 2), 3, "トップの一周 − サイドの上の辺（2 枚分）"]);
    out.push(["サイドとブリムの差", 2 * L(hts, 0) - 2 * L(htb, 2), 3, "サイドの下の辺（2 枚分）− ブリムの内側の辺（2 枚分）"]);
  }
  // チューリップハット（仮の決め TH-15）: パネルの線は 裾 0・右のはぎ目 1・左のはぎ目 2
  const tlp = by("TulipPanel");
  if (tlp) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, tf = (state.draft && state.draft.fit) || {};
    out.push(["左右のはぎ目の差", L(tlp, 1) - L(tlp, 2), 3, "右のはぎ目 − 左のはぎ目（となりのパネルと縫い合わせる）"]);
    if (tf.tulip_hem > 0) out.push(["裾の一周の差", (tf.tulip_panels || 6) * L(tlp, 0) - tf.tulip_hem, 3, "パネルの裾（6 枚分）− 式の裾の一周"]);
  }
  // ベビーの帽子（仮の決め BH-15）: パネルの線は、チューリップハットと同じ 裾 0・右のはぎ目 1・左のはぎ目 2
  const bhp = by("BabyHatPanel");
  if (bhp) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, bf = (state.draft && state.draft.fit) || {};
    out.push(["左右のはぎ目の差", L(bhp, 1) - L(bhp, 2), 3, "右のはぎ目 − 左のはぎ目（となりのパネルと縫い合わせる）"]);
    if (bf.bhat_hem > 0) out.push(["裾の一周の差", (bf.bhat_panels || 6) * L(bhp, 0) - bf.bhat_hem, 3, "パネルの裾（6 枚分）− 式の裾の一周"]);
  }
  // エプロン（仮の決め E-15）: 本体の線は 脇 0・袖ぐり 1・上の辺 2・袖ぐり 3・脇 4・裾 5（腰エプロンは 脇 0・上の辺 1・脇 2・裾 3）
  const apb = by("ApronBody");
  if (apb) {
    const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, belt = by("ApronBelt");
    if (belt) {
      const xs = (belt.stitch || []).map((a) => a[0]);
      out.push(["ベルトと本体の上の辺の差", Math.max(...xs) - Math.min(...xs) - L(apb, 1), 3, "ベルトの長さ − 本体の上の辺"]);
      out.push(["左右の脇の差", L(apb, 0) - L(apb, 2), 3, "左の脇 − 右の脇"]);
    } else {
      out.push(["左右の袖ぐりのカーブの差", L(apb, 1) - L(apb, 3), 3, "左の袖ぐり − 右の袖ぐり"]);
      out.push(["左右の脇の差", L(apb, 0) - L(apb, 4), 3, "左の脇 − 右の脇"]);
    }
  }
  const fb = by("FrontBodice"), bb = by("BackBodice"), sl = by("Sleeve");
  // 製図直後の点の数で曲線を見分ける（点を足しても同じ線を指すように）
  const curve = (p, n) => { const ci = p.curves.findIndex((c, k) => c.kind === "spline" && (p.n0s ? p.n0s[k] : c.n) === n); return ci < 0 ? undefined : p.curves[ci].len; };
  // ギャザー: 寄せる辺 ÷ 受ける辺。長方形の辺は 下・右・上・左 の順
  const edge = (p, si) => p && p.curves[0] && p.curves[0].segs.length === 4 ? p.curves[0].segs[si].len : null;
  for (let k = 1; by(`FrontTier${k}`); k++) {
    const top = edge(by(`FrontTier${k}`), 2) + edge(by(`BackTier${k}`), 2);
    const gv = state.values[state.garment === "salopette" ? "salopette" : "gather"] || {};
    const recv = k === 1 ? (gv.waist + gv.waist_ease) : edge(by(`FrontTier${k - 1}`), 0) + edge(by(`BackTier${k - 1}`), 0);
    if (top && recv) out.push([k === 1 ? "ウエストのギャザー分量" : `${k} 段目のギャザー分量`, top / recv, null, k === 1 ? "1 段目の上辺 ÷（ウエスト＋ゆとり）" : `${k} 段目の上辺 ÷ ${k - 1} 段目の下辺`, "ratio"]);
  }
  // ワンピース: スカートの上辺 ÷ 身頃のウエストの縫い目
  const dfs = by("DressFrontSkirt"), dbs = by("DressBackSkirt"), fit = (state.draft && state.draft.fit) || {};
  if (dfs && dbs && fit.waist_seam_front && fit.waist_seam_back) {
    // 長方形は閉じた 1 本（下・右・上・左）、裾広がりは 裾・脇・上辺・中心 の 4 本
    const topOf = (p) => (p.curves.length === 1 ? edge(p, 2) : p.curves[2].len);
    out.push(["前スカートのギャザー分量", topOf(dfs) / (2 * fit.waist_seam_front), null, "前スカートの上辺 ÷ 前身頃のウエスト（左右）", "ratio"]);
    out.push(["後ろスカートのギャザー分量", topOf(dbs) / fit.waist_seam_back, null, "後ろスカートの上辺 ÷ 後ろ身頃のウエスト（半身）", "ratio"]);
  }
  // 前あきのワンピース（仮の決め B-40）: 前スカートは半分。持ち出しにはギャザーを寄せないので、上辺と縫い目の両方から引く
  const dfh = by("DressFrontSkirtHalf");
  if (dfh && dbs && fit.waist_seam_front && fit.waist_seam_back && fit.dress_ext) {
    const topOf = (p) => (p.curves.length === 1 ? edge(p, 2) : p.curves[2].len);
    out.push(["前スカートのギャザー分量", (topOf(dfh) - fit.dress_ext) / (fit.waist_seam_front - fit.dress_ext), null, "（前スカートの上辺 − 持ち出し）÷（前身頃のウエスト − 持ち出し）", "ratio"]);
    out.push(["後ろスカートのギャザー分量", topOf(dbs) / fit.waist_seam_back, null, "後ろスカートの上辺 ÷ 後ろ身頃のウエスト（半身）", "ratio"]);
  }
  // 身頃: 袖ぐり（製図直後 4 点の曲線）の次が脇線、前が肩線
  const around = (p, d) => { const ci = armholeIx(p); return ci < 0 || !p.curves[ci + d] ? undefined : p.curves[ci + d].len; };
  const armLen = (p) => { const ci = armholeIx(p); return ci < 0 ? undefined : p.curves[ci].len; };
  // シャツの後ろヨーク: 後ろの衿ぐり・肩はヨーク（線 1・2）、袖ぐりはヨーク（線 3）と下の後ろ身頃（線 2）の和、脇は下の線 3
  // 前ヨーク（ヨークの線が 7 本）: 0 後ろ中心, 1 後ろ衿ぐり, 2 前の衿ぐり, 3 前ヨーク線, 4 前の袖ぐり, 5 後ろの袖ぐり, 6 ヨーク線。前身頃の線 2 が前ヨーク線
  const yk = by("ShirtYoke"), ykLen = (p, i) => (p && p.curves[i] ? p.curves[i].len : undefined);
  const fy = !!(yk && yk.curves.length === 7);
  if (fb && bb) {
    const fsd = around(fb, 1), bsd = yk ? ykLen(bb, 3) : around(bb, 1), fsh = around(fb, -1), bsh = yk ? ykLen(yk, fy ? 3 : 2) : around(bb, -1);
    if (fsd != null && bsd != null) out.push(["前後の脇線の差（身頃）", fsd - bsd, 3, "前の脇線 − 後ろの脇線"]);
    if (fsh != null && bsh != null) out.push(fy ? ["前ヨーク線のいせ分", bsh - fsh, null, "ヨーク − 前身頃（後ろの肩のいせ分が移ったもの、目安 0〜0.4 cm）"] : ["肩線のいせ分", bsh - fsh, null, "後ろの肩線 − 前の肩線（目安 0〜0.5 cm）"]);
  }
  // パンツ: 脇線は製図直後 5 点の曲線（後ろヨークがあればヨークの脇を足す）、股下は最後の線
  const fp = by("FrontPants"), bp = by("BackPants");
  if (fp && bp) {
    const by5 = (p) => curve(p, 5), yk = by("BackYoke");
    const fsd = by5(fp), bsd = by5(bp) != null && yk && yk.curves[1] ? by5(bp) + yk.curves[1].len : by5(bp);
    // 斜めの脇ポケットがあると前の脇線は口で切れているので比べない
    if (fsd != null && bsd != null && !by("SidePocketFacing")) out.push(["前後の脇線の差（パンツ）", fsd - bsd, 6, "前の脇線 − 後ろの脇線"]);
    const last = (p) => p.curves[p.curves.length - 1].len;
    out.push(["前後の股下線の差", last(fp) - last(bp), null, "前 − 後ろ（後ろの股の点を下げてあるため 1.2 cm ほどまで違い、いせ込みます）"]);
  }
  // 製図直後の点の数が n の曲線のうち k 本目（0 から）
  const nth = (p, n, k) => { const ix = p.curves.map((c, i) => (c.kind === "spline" && (p.n0s ? p.n0s[i] : c.n) === n ? i : -1)).filter((i) => i >= 0); return ix[k] == null ? undefined : p.curves[ix[k]].len; };
  if (sl) {
    // 袖下は袖山（7 点の曲線）の前と後の直線。製図の式で袖幅の左右が少し違うので赤にはしない
    const ci = sl.curves.findIndex((c, k) => c.kind === "spline" && (sl.n0s ? sl.n0s[k] : c.n) === 7);
    if (ci > 0 && sl.curves[ci + 1]) out.push(["袖下の左右の差", sl.curves[ci - 1].len - sl.curves[ci + 1].len, null, "前の袖下 − 後ろの袖下（製図で 0.1〜0.7 cm ほど違うことがあり、いせ込みます）"]);
  }
  // 衿付け: 襟ぐり = 首の曲線（袖ぐりの 2 つ前の線）の前後の和の 2 倍
  const neckOf = (p) => around(p, -2);
  const nf = fb && neckOf(fb), nb = yk ? ykLen(yk, 1) + (fy ? ykLen(yk, 2) : 0) : bb && neckOf(bb);
  if (nf != null && nb != null) {
    const neck = 2 * (nf + nb), fc = by("FlatCollar"), cs = by("CollarStand"), sc = by("ShirtCollar");
    const fl = fc && nth(fc, 9, 0);
    if (fl != null) out.push(["衿付けの差（フラットカラー）", fl - neck, 3, `衿の付け線 − 襟ぐり（${cm1(neck)} cm）`]);
    const sn = cs && nth(cs, 5, 0), st = cs && nth(cs, 5, 2), sb = sc && nth(sc, 5, 0);
    if (sn != null) out.push(["衿付けの差（台衿）", sn - neck, 3, `台衿の付け線 − 襟ぐり（${cm1(neck)} cm）`]);
    if (sb != null && st != null) out.push(["上衿と台衿の差", sb - st, 3, "上衿の付け線 − 台衿の上辺"]);
    // 開衿（仮の決め B-51）: 衿の付け線（左右つないだ 1 本）は衿ぐりの前中心から前中心まで
    const oc = by("OpenCollar"), ol = oc && nth(oc, 5, 0);
    if (ol != null) out.push(["衿付けの差（開衿）", ol - neck, 3, `衿の付け線 − 襟ぐり（${cm1(neck)} cm。前中心から前中心まで。持ち出しには付けない）`]);
    // テーラードカラー（J-34・J-39）: 身頃に付けるのは裏衿（後ろ中心ではぐ半身）。衿の線は 後ろ中心・付け線の後ろ（曲線）・首の横 → ゴージの角 → 衿の終わり → 衿先・外回り
    const tcp = by("TailoredUnderCollar"), tcs = tcp && tcp.curves[2] && tcp.curves[2].segs;
    if (tcp && tcp.curves[1] && tcs && tcs.length === 3) out.push(["衿付けの差（テーラードカラー）", 2 * (tcp.curves[1].len + tcs[0].len + tcs[1].len) - neck, 3, `裏衿の付け線（衿の終わりから後ろ中心を回って反対の衿の終わりまで、左右 2 枚の分）− 襟ぐり（${cm1(neck)} cm）`]);
    // 表衿の返りの分（J-38）: 後ろ中心の幅が、表衿（輪の半身）は裏衿より 3 mm 広い
    const tup = by("TailoredCollar");
    if (tcp && tup && tup.curves[0] && tcp.curves[0]) out.push(["表衿の返りの分の差（テーラードカラー）", tup.curves[0].len - tcp.curves[0].len - 3, 1, `後ろ中心の幅: 表衿（${cm1(tup.curves[0].len)} cm）− 裏衿（${cm1(tcp.curves[0].len)} cm）− 返りの分 0.3 cm`]);
  }
  // 2 枚袖（J-24〜）: 出来上がり線は 外袖 = 前の縫い目・袖山・後ろの縫い目・袖口、内袖 = 前の縫い目・上の線 2 本・後ろの縫い目・袖口
  const us = by("UpperSleeve"), ns = by("UnderSleeve");
  if (us && ns && us.curves.length >= 4 && ns.curves.length >= 5) {
    out.push(["外袖と内袖の縫い目の差（前）", us.curves[0].len - ns.curves[0].len, 3, "外袖の前の縫い目 − 内袖の前の縫い目"]);
    out.push(["外袖と内袖の縫い目の差（後ろ）", us.curves[2].len - ns.curves[3].len, 3, "外袖の後ろの縫い目 − 内袖の後ろの縫い目"]);
    if (fb && bb && armLen(fb) != null && armLen(bb) != null) {
      const arm = armLen(fb) + armLen(bb), cap = us.curves[1].len + ns.curves[1].len + ns.curves[2].len;
      out.push(["袖山 − 袖ぐり（いせ分）", cap - arm, null, `袖ぐり ${cm1(arm)} cm、袖山 ${cm1(cap)} cm（外袖 + 内袖）`]);
    }
  }
  if (fb && bb && sl) {
    const arm = armLen(fb) + (yk ? (fy ? ykLen(yk, 4) + ykLen(yk, 5) : ykLen(yk, 3)) + ykLen(bb, 2) : armLen(bb)), cap = curve(sl, 7);
    out.push([state.puff ? "袖山 − 袖ぐり（ギャザー分）" : "袖山 − 袖ぐり（いせ分）", cap - arm, null, `袖ぐり ${cm1(arm)} cm、袖山 ${cm1(cap)} cm`]);
  }
  return out;
}
// 裁つ枚数: 2 枚以上なら、左右対称（2 枚目を裏返す）か同じ向きか
function cutText(c) {
  const [n, mirror, fold] = c || [1, false, false];
  if (fold) return `${n} 枚（わ）`;
  return n >= 2 ? `${n} 枚（${mirror ? "左右対称" : "同じ向き"}）` : `${n} 枚`;
}
// 名前の末尾の（…）は枚数の書き添えなので、一覧では外す
const bareJa = (s) => s.replace(/（[^（）]*）$/, "");
// 芯の枚数の書き方: 裾・袖口だけに貼るパーツ（ジャケットの後ろ身頃・袖、J-14）は「帯」と添える
const fusText = (r) => r.fusn ? `${r.fusn[0]} 枚${(r.labels || []).some((l) => /^FUSE (HEM|VENT) /.test(l.en || "")) ? "（帯）" : ""}` : "";
// 裏地の布で裁つ表のパーツ（ベストの後ろ身頃・後ろのベルト、仮の決め W-16）: ラベルの英字で見分ける
const liningCloth = (r) => (r.labels || []).some((l) => /LINING CLOTH/.test(l.en || ""));
function cutList(parts) {
  let h = `<h2>裁断の一覧</h2><table id="cutlist" class="kv" style="display:table;width:100%;font-size:13px"><tr><th style="text-align:left">パーツ</th><th style="text-align:right">枚数</th><th style="text-align:right">芯</th><th style="text-align:center">出力</th></tr>`;
  let total = 0, ftotal = 0;
  for (const r of parts) {
    total += (r.cutn || [1])[0];
    ftotal += r.fusn ? r.fusn[0] : 0;
    h += `<tr><td>${esc(bareJa(r.ja))}${liningCloth(r) ? "（裏地の布）" : ""}</td><td style="text-align:right">${cutText(r.cutn)}</td><td style="text-align:right">${fusText(r)}</td><td style="text-align:center"><input type="checkbox" data-out="${esc(r.name)}" aria-label="${esc(bareJa(r.ja))}を出力する" ${skipped(r.name) ? "" : "checked"}></td></tr>`;
  }
  h += `<tr><td><b>合計</b></td><td style="text-align:right"><b>${total} 枚</b></td><td style="text-align:right"><b>${ftotal ? `${ftotal} 枚` : ""}</b></td><td></td></tr></table><div class="outbtns"><button type="button" class="tb" data-outall="1">すべて出力</button><button type="button" class="tb" data-outall="0">出力しない</button><span class="hint">チェックを外したパーツは PDF・DXF・SVG に出しません（用尺とメモは全部）。</span></div>`;
  return h + `<p class="hint">「芯」は接着芯を貼る枚数です（見返し・ベルト・表衿・カフス全体・フラップの表側など、仮の決め）。用尺の計算と同じ枚数です。${parts.some((r) => (r.labels || []).some((l) => /^FUSE /.test(l.en || ""))) ? "ジャケットは前身頃の全体と、後ろ身頃の裾・袖口の帯（裁ち端から折り代 + 1 cm、「帯」と書いた行）にも貼ります（仮の決め J-14）。" : ""}左右対称の 2 枚は半身のパーツで、中心にあきがなければ中心を「わ」にして 1 枚で裁つこともできます。</p>`;
}
// 保存用の地の目線の矢印（mm の座標、PDF と同じ形）
function grainHeads(g) {
  if (g.length < 2) return [];
  const a = g[0], z = g[g.length - 1], vx = z[0] - a[0], vy = z[1] - a[1], l = Math.hypot(vx, vy);
  if (l < 1) return [];
  const ux = vx / l, uy = vy / l, k = Math.min(10, l / 3), out = [];
  for (const [q, sg] of [[z, 1], [a, -1]]) for (const w of [0.45, -0.45]) out.push([q, [q[0] - sg * ux * k + uy * k * w, q[1] - sg * uy * k - ux * k * w]]);
  return out;
}
// ---- 仕上がりのイメージ（正面の模式図、欄の値から作る目安。仮の決め） ----
// 座標は mm、ウエストが y = 0、上が +y。右半分の点を作って左右に写す。
// h（mm）は子どもの号の身長: 子どもの体つき（頭が大きく脚が短い）で描く。なしは大人の比率
// noPocket: 型紙で前のパッチポケットの付け位置が決まらなかった（前あきのステッチに重なる、B-35）
function silhouette(id, v, h, back, noPocket) {
  const B = !!back; // 後ろ姿（仮の決め V-05）
  const n = (k, d) => (Number.isFinite(v[k]) ? v[k] : d);
  const kid = Number.isFinite(h) && h > 0, kk = kid ? Math.min(1, Math.max(0, (h - 1000) / 600)) : 1;
  // ベビーの号（身長 100 cm より小さい。仮の決め BL-16）: 頭が大きく、脚が短い（50 cm で 4 頭身、ウエストの高さ 0.5）。100 cm から上は 0 で、今までと同じ
  const kb = kid && h < 1000 ? (1000 - h) / 500 : 0;
  const bl = n("back_length", kid ? 0.24 * h : 380), sc = bl / 380;
  // ウエストから床まで: 大人 1000（身長 160 cm で 0.625）、子ども 100 cm で 0.56
  const WH = kid ? h * (0.56 + 0.065 * kk - 0.06 * kb) : 1000 * sc;
  // 頭の高さ: 大人 210（7.5 頭身ほど）、子ども 100 cm で 5.5 頭身
  const headH = kid ? h / (5.5 + 2 * kk - 1.5 * kb) : 210 * sc, armL = kid ? 0.35 * h : 560 * sc;
  const fw = (c) => (c * 1.15) / Math.PI / 2; // 周りの寸法 → 正面の半分の幅
  // スタイ（仮の決め ST-16）は体の寸法の欄が首回りだけなので、人台はベビーの体つき（胸・おなか・おしりがほぼ同じ太さ）で描く
  // ベビーベスト（仮の決め BV-16）も、体の寸法の欄が 胸囲・背丈だけなので、同じ体つきで描く（ウエスト・ヒップは身長から）
  // ベビーの帽子（仮の決め BH-16）も、体の寸法の欄が頭まわりだけなので、同じ体つきで描く
  const babyBody = (id === "stai" || id === "babyvest" || id === "babyhat") && kid;
  const bust = n("bust", babyBody ? 0.6 * h : 830 * sc), waist = n("waist", babyBody ? 0.56 * h : 640 * sc), hip = n("hip", babyBody ? 0.59 * h : 910 * sc);
  const neck = n("neck", 370 * sc), sw = n("shoulder_width", 380 * sc), hd = n("hip_depth", 200 * sc);
  const NY = bl + 10 * sc, SY = bl - 45 * sc, AY = bl - bust / 6 - 70 * sc;
  const nw = neck / 5 + 12;
  const mir = (pts) => pts.concat(pts.slice().reverse().map(([x, y]) => [-x, y]));
  const D = (pts, close = true) => pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + " " + (-p[1]).toFixed(1)).join("") + (close ? "Z" : "");
  const body = [], garm = [], line = [], notes = [];
  const on = (k) => n(k, 0) >= 0.5, pos = (k) => n(k, 0) > 0;
  // 折れ線 pts（y が下へ減る）の高さ y での x
  const xAt = (pts, y) => {
    for (let i = 1; i < pts.length; i++) {
      const [a, b] = [pts[i - 1], pts[i]];
      if ((y - a[1]) * (y - b[1]) <= 0 && a[1] !== b[1]) return a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]);
    }
    return pts[pts.length - 1][0];
  };
  // 波線（ゴムの寄せ）: (x0, y0) から (x1, y1) へ
  const wave = (x0, y0, x1, y1) => {
    const k = Math.max(4, Math.round(Math.hypot(x1 - x0, y1 - y0) / 12)), out = [];
    for (let i = 0; i <= k; i++) { const t = i / k, nx = -(y1 - y0), ny = x1 - x0, l = Math.hypot(nx, ny) || 1, a = (i % 2 ? 3 : -3); out.push([x0 + (x1 - x0) * t + nx / l * a, y0 + (y1 - y0) * t + ny / l * a]); }
    return D(out, false);
  };
  // 輪郭の上の切れ目（くさび）: 辺の点 (x, y) から長さ h 上へ、内へ 4 mm 開く。s は外側の向き（±1）
  const slitAt = (x, y, h, s) => D([[x, y], [x - s * 4, y + h * 0.15], [x - s * 1, y + h]], false);
  // パッチポケット（目安）: 口の左端 x0・高さ y、幅 w × 深さ h。丸底は角を面取り
  const pocketD = (x0, y, w, h) => {
    const r = on("pocket_round") ? Math.min(w, h) * 0.25 : 0, x1 = x0 + w, yb = y - h;
    return r ? D([[x0, y], [x0, yb + r], [x0 + r * 0.3, yb + r * 0.3], [x0 + r, yb], [x1 - r, yb], [x1 - r * 0.3, yb + r * 0.3], [x1, yb + r], [x1, y]]) : D([[x0, y], [x0, yb], [x1, yb], [x1, y]]);
  };
  // 縮み: 正面の幅は fw（周り × 1.15/2π）でパターンの W/4 のおよそ 0.73 倍なので、ポケットも同じ割合で描く
  const PK = 0.73;
  // 下の部分（スカート・パンツ）のパッチポケット: 口はウエストから top 下、中心は輪郭の x × k。
  // 前中心・脇から 10 mm、下は bottom より上に収まらなければ描かない
  // cfMin: 前中心側の端の最小（パンツの前あき: ステッチの線 32 + 型紙の 1 cm を縮めた分、仮の決め V-12）
  const lowerPockets = (edge, top, k, bottom, pw = n("pocket_width", 0), ph = n("pocket_depth", 140), label = "パッチポケット", cfMin = 10) => {
    if (!(pw > 0)) return null;
    const y = -top, xe = xAt(edge, y), w = Math.min(pw * PK, xe - 20), h = Math.min(ph * PK, y - bottom);
    if (w < 40 || h < 40) return null;
    const x0 = Math.max(cfMin, Math.min(Math.max(10, xe * k - w / 2), xe - 10 - w));
    for (const s of [1, -1]) line.push(s > 0 ? pocketD(x0, y, w, h) : pocketD(-x0 - w, y, w, h));
    notes.push(label);
    return [x0, y, w];
  };
  // ベルト通し: ベルトの上端から幅 + 10 mm 下までの縦線（ゴム入り・巻きでは付けない）
  const loops = (xs, bw) => { if (!on("belt_loops") || on("elastic_waist") || pos("wrap_overlap")) return; for (const x of xs) line.push(D([[x, 3], [x, -bw - 10]], false)); notes.push("ベルト通し"); };
  // 人台
  const crotch = -n("crotch_depth", 260 * sc);
  body.push(D(mir([[nw - 8, NY], [sw / 2, SY], [fw(bust) * 0.95, AY], [fw(bust), AY - 40 * sc], [fw(waist), 0], [fw(hip), -hd], [fw(hip) * 0.92, crotch], [fw(hip) * 0.55, -0.55 * WH], [fw(hip) * 0.42, -WH], [12 * sc, -WH], [16 * sc, -0.55 * WH], [10 * sc, crotch - 20 * sc]])));
  const hry = headH / 2, hrx = headH * 0.36, hc = [0, NY + hry * 1.33];
  body.push(`M${-hrx} ${(-hc[1]).toFixed(1)}a${hrx} ${hry} 0 1 0 ${2 * hrx} 0a${hrx} ${hry} 0 1 0 ${-2 * hrx} 0Z`);
  const armDir = [Math.sin(0.21), -Math.cos(0.21)];
  for (const s of [1, -1]) body.push(D([[s * sw / 2, SY], [s * (sw / 2 + armDir[0] * armL), SY + armDir[1] * armL], [s * (sw / 2 + armDir[0] * armL - 60 * sc), SY + armDir[1] * armL], [s * fw(bust) * 0.95, AY]], false));
  const top = ["jacket", "coat", "vest", "bodice", "bodice_sleeve", "bodice_sleeve_collar", "bodice_sleeve_flat", "bodice_sleeve_shirt", "dress", "tee", "hoodie", "cardigan", "sweat"].includes(id);
  const skirtLike = ["tight", "aline", "flare", "gather", "pleat", "wrap"].includes(id);
  let hemY = 0;
  const wx0 = fw(waist + n("waist_ease", 10));
  // スカート（ワンピースのスカートも）: 裾の正面の幅は、ウエストの幅 + 丈 × tan 35° を上限にする
  const skirt = (len, H, hipC, tiers) => {
    const cap = wx0 + len * Math.tan((35 * Math.PI) / 180);
    const hx = Math.min(fw(H), cap), hy = -len;
    const pts = [[0, 0], [wx0, 0]];
    if (hipC && hd < len) pts.push([Math.max(fw(hipC), wx0 + (hx - wx0) * (hd / len)), -hd]);
    pts.push([hx, hy], [0, hy]);
    garm.push(D(mir(pts.slice(1, -1))));
    skirt.edge = pts.slice(1, -1);
    for (let k = 1; k < (tiers || 1); k++) { const y = -len * k / tiers, x = wx0 + (hx - wx0) * (k / tiers); line.push(D([[-x, y], [x, y]], false)); }
    notes.push(`丈 ${(len / 10).toFixed(1)} cm`, `裾まわり ${(H / 10).toFixed(0)} cm`);
    hemY = Math.min(hemY, hy);
  };
  if (top) {
    // パーカー（仮の決め H-01）は T シャツの作りに、フード・裾と袖口のリブ・前あきのファスナーを描く
    // カーディガン（仮の決め D-17）は T シャツの作りに、前立て・ボタン・裾と袖口のリブ・ポケットを描く
    // トレーナー（仮の決め Q-12）は T シャツの作りに、ラグラン線・裾と袖口のリブを描く
    const hoodie = id === "hoodie", cardigan = id === "cardigan", sweat = id === "sweat", tee = id === "tee" || hoodie || cardigan || sweat;
    const ease = n("bust_ease", 100), chest = fw(bust + ease);
    const nwG = nw + n("neck_wide", 0) + n("neck_widen", 0);
    let cd = neck / 5 + 20 + n("neck_drop", 0);
    if (n("neck_v", 0) > 0) cd = Math.max(cd, n("neck_v", 0));
    if (n("neck_square", 0) > 0) cd += n("neck_square", 0);
    // 後ろの衿ぐりは浅い（後ろ V はその深さ）
    const cardV = cardigan && on("v_neck");
    if (cardV) cd = n("v_depth", 220);
    if (B) cd = Math.max(20, n("neck_v_back", 0));
    const vee = B ? n("neck_v_back", 0) > 0 : n("neck_v", 0) > 0 || cardV;
    const sx = sw / 2 - n("shoulder_narrow", 0);
    const below = tee ? n("below_waist", 220) : id === "dress" ? 0 : n("below_waist", 0);
    // ダーツなしはダーツの分（胸囲とウエストの差の 2/3）がウエストに残る
    const wE = waist + n("waist_ease", 30), wFin = id !== "dress" && n("dartless", 0) >= 0.5 ? wE + (2 / 3) * (bust + ease - wE) : wE;
    const wx = tee ? Math.max(chest - 10, fw(hip + n("hip_ease", 20)) * 0.97) : fw(wFin);
    // テーラードカラー（J-32）: 前は折り返り止まり（胸の高さ）まで V に開く。ボタンの型（J-43、1〜3 個）ではボタンをウエストをまん中に 10 cm おき、折り返り止まりは 1 個目の 1.5 cm 上
    const tc = jacketLike(id) && on("tailored_collar") && n("front_extension", 0) > 0, db = tc && on("double_breasted"), tcN = tc ? lapelStyle(n("lapel_buttons", 0)) || (db ? 2 : 0) : 0, tcBtn = lapelButtonYs(tcN, lapelPitch(bl)), tcY = tcN ? tcBtn[0] + 15 : bl - bust / 4, tcW = tc ? n("lapel_width", 75) : 75, tcP = tc && on("lapel_peaked"), tcG = tc ? n("gorge_depth", 40) : 40;
    // ダブルの前合わせ（J-59）: 上前の前端は前中心から 6 cm 向こう、ボタンは前中心の左右 4 cm の 2 列。左右の折り返り線が前中心で交わる高さまで V に開く
    const dbX = db ? dbExt(sw) * PK : 0, dbO = (dbExt(sw) - dbLen(20, sw)) * PK, tcR = [nwG - 12, NY + 6], tcA = db ? tcY + (tcR[1] - tcY) * dbX / (tcR[0] + dbX) : tcY;
    // ベスト（仮の決め W-04〜W-06・W-09・W-14）: 前は首の横から V あき止まり（前端の上、ウエストの線から「V あき止まりの高さ」）へまっすぐ開く。裾は前中心でとがる
    const vest = id === "vest", vExt = n("front_extension", 15), vS = Math.min(n("vest_v", 100), bl - bust / 4), vY = vS + vExt * (NY - vS) / (nwG + vExt), vPt = vest && !B ? n("vest_point", 0) : 0;
    const pts = [[0, tc && !B ? tcA : vest && !B ? vY : NY - cd]];
    if (!B && n("neck_square", 0) > 0) pts.push([nwG, NY - cd]);
    else if (!vee && !(tc && !B) && !(vest && !B)) pts.push([nwG * 0.55, NY - cd * 0.88], [nwG * 0.88, NY - cd * 0.5]); // 丸首は曲線に近づける
    pts.push([nwG, NY], [sx, SY + (jacketLike(id) ? n("shoulder_pad", 0) : 0)], [chest + 5, AY], [wx, 0]);
    if (below > 0) {
      const hx = fw(hip + n("hip_ease", 60));
      // コートの裾広がり（C-14）: 腰から下の脇を外へ傾ける（脇線の長さはそのまま。裾は脇で少し上がって丸くつなぐ）
      const fl = id === "coat" && below >= hd + 250 ? Math.min(n("hem_flare", 0), 100) : 0, flY = fl > 0 ? -hd - Math.sqrt((below - hd) ** 2 - fl * fl) : -below;
      if (fl > 0) { pts.push([hx, -hd], [hx + fl, flY], [hx + fl * 0.4, -below + (flY + below) * 0.3], [hx - fl, -below]); notes.push(`裾広がり ${(fl / 10).toFixed(1)} cm（脇ごと）`); }
      else if (below > hd) pts.push([hx, -hd], [hx, -below]); else pts.push([wx + (hx - wx) * (below / hd), -below]);
      hemY = -below;
      // コートの脇のスリット（C-21）: 両脇の裾から止まりまで（前姿・後ろ姿とも。裾広がりがあるときは作らない）
      // シャツワンピースの脇スリット（仮の決め B-49）: コートと同じ描き方（裾のカーブがあるときは作らない）
      const shirtDress = id === "bodice_sleeve_shirt" && on("shirt_dress");
      const ss = id === "coat" && fl === 0 ? Math.min(n("coat_side_slit", 0), below - hd - 90) : shirtDress && n("shirttail", 0) === 0 ? Math.min(n("shirt_side_slit", 0), below - hd - 90) : 0;
      if (ss >= 100) { for (const s of [1, -1]) line.push(slitAt(s * hx, -below, ss, s)); notes.push(`脇のスリット ${(ss / 10).toFixed(1)} cm（両脇）`); }
      // シャツの裾のカーブ: 脇で r 上げ、中心へなだらかに下げる
      const tail = id === "bodice_sleeve_shirt" ? n("shirttail", 0) : 0;
      if (tail > 0) { const e = pts[pts.length - 1]; e[1] += tail; pts.push([e[0] * 0.85, -below + tail * 0.8], [e[0] * 0.6, -below + tail * 0.25], [e[0] * 0.35, -below]); }
    } else if (n("peplum", 0) > 0 && id !== "dress") {
      const p = n("peplum", 0); pts.push([wx + p * Math.min(1, n("peplum_sweep", 180) / 180) * 0.8, -p]); hemY = -p;
    }
    pts.push([0, pts[pts.length - 1][1] - vPt]);
    if (vPt > 0) hemY -= vPt;
    garm.push(D(mir(vPt > 0 ? pts : pts.slice(0, -1))));
    if (vest && !B) {
      // 前中心の線と、V あき止まりの高さから前端の裾の上までのボタン（型紙と同じ決まり、W-15）
      const eb = hemY + 0.75 * vPt, nb = Math.max(2, Math.round(n("buttons", 5))), y0 = vS, y1 = eb + 20;
      line.push(D([[0, vY], [0, hemY]], false));
      for (let k = 0; k < nb; k++) line.push(`M-4 ${(-(y0 - k * (y0 - y1) / (nb - 1))).toFixed(1)}h8`);
      notes.push("V あき" + (vPt > 0 ? `・前の裾は前中心でとがる（${(vPt / 10).toFixed(1)} cm）` : ""), `ボタン ${nb} 個`);
      // 腰の箱ポケット（W-09）: ウエストの 1 cm 上、脇の側が上がる口布（左右）
      if (on("vest_welt")) {
        const kc = Math.round(100 * Math.min(1, bust / 770) / 5) * 5 / 100, w = Math.min(110 * kc * PK, wx - 50), hw = 20 * kc, x0 = Math.max(30, Math.min(0.45 * chest - w / 2, wx - 20 - w)), r = 0.1 * w;
        if (w >= 60) for (const s of [1, -1]) line.push(D([[x0, 10 - r / 2], [x0 + w, 10 + r / 2], [x0 + w, 10 + r / 2 + hw], [x0, 10 - r / 2 + hw]].map(([a, c]) => [s * a, c])));
        notes.push("腰の箱ポケット（左右）");
      }
      if (on("lining")) notes.push("裏地つき");
    }
    if (vest && B) {
      // 後ろ姿（W-16・W-17）: 後ろ身頃を裏地の布で裁つ注記と、ウエストの高さの後ろのベルト（左右の付け位置から後ろ中心の尾錠へ）
      if (on("lining") && on("vest_back_lining")) notes.push("後ろ身頃は裏地の布");
      if (on("vest_belt")) {
        const bx = wx * 0.55;
        line.push(D([[-bx, 10], [bx, 10], [bx, -10], [-bx, -10]]), D([[-9, 14], [9, 14], [9, -14], [-9, -14]]));
        notes.push("後ろのベルト（尾錠）");
      }
    }
    if (!vest && !B && n("front_extension", 0) > 0 && id !== "dress") {
      if (db) { for (const y of tcBtn) for (const x of [-dbO, dbO]) line.push(`M${(x - 4).toFixed(1)} ${(-y).toFixed(1)}h8`); line.push(D([[-dbX, tcY], [-dbX, hemY]], false)); }
      else if (tcN) for (const y of tcBtn) line.push(`M-4 ${(-y).toFixed(1)}h8`);
      else if (id === "bodice_sleeve_shirt" && on("open_collar")) {
        // 開衿（仮の決め B-53・B-54）: 1 個目は折り返り止まり（衿ぐりから「1 個目のボタン」下）。シャツワンピースでは裾の 15 cm 上まで同じ間隔
        const nb = Math.max(2, Math.round(n("buttons", 5))), by0 = NY - cd - n("open_collar_first", 80), y1 = on("shirt_dress") ? hemY + 150 : hemY + 40;
        line.push(D([[0, by0], [0, hemY]], false));
        for (let k = 0; k < nb; k++) line.push(`M-4 ${(-(by0 - k * (by0 - y1) / (nb - 1))).toFixed(1)}h8`);
        if (on("shirt_dress")) notes.push(`シャツワンピース（ボタン ${nb} 個）`);
      }
      else if (id === "bodice_sleeve_shirt" && on("shirt_dress")) {
        // 切り替えなしのシャツワンピース（仮の決め B-48）: 前中心の線を衿ぐりから裾まで。いちばん上のボタンは台衿のまん中、そこから同じ間隔で裾の 15 cm 上まで
        const nb = Math.max(2, Math.round(n("buttons", 5))), by0 = NY - cd + n("stand_height", 30) / 2, pt = (by0 - (hemY + 150)) / nb;
        line.push(D([[0, NY - cd], [0, hemY]], false));
        for (let k = 0; k <= nb; k++) line.push(`M-4 ${(-(by0 - k * pt)).toFixed(1)}h8`);
        notes.push(`シャツワンピース（ボタン ${nb + 1} 個）`);
      }
      else { const by0 = tc ? tcY - 15 : NY - cd - 25; for (let k = 0; k < n("buttons", 5); k++) { const y = by0 - k * ((by0 - (id === "coat" ? Math.max(hemY + 40, -200) : hemY + 40)) / Math.max(1, n("buttons", 5) - 1)); line.push(`M-4 ${(-y).toFixed(1)}h8`); } }
    }
    if (tc) {
      if (B) garm.push(D(mir([[0, NY - 24], [nwG * 0.6, NY - 22], [nwG + 14, NY - 6], [nwG - 2, NY + 20], [0, NY + 14]])));
      else {
        // 折り返り線（折り返り止まり → 首の横の少し内）に沿って、ラペル（幅は「ラペルの幅」、既定 7.5 cm）と上衿を描く
        const R = tcR, L0 = Math.hypot(R[0] + dbX, R[1] - tcY), d = [-(R[0] + dbX) / L0, (tcY - R[1]) / L0], o = [-d[1], d[0]];
        const at = (t, w) => [R[0] + d[0] * t + o[0] * w, R[1] + d[1] * t + o[1] * w];
        // ゴージの高さ（J-48、既定 4 cm）でゴージ線を上下させる。ピークドラペル（J-47）はラペルの先を衿先より上へ出す
        const pk0 = at(tcG + 32, tcW * PK), x = at(tcG + 6, 0), g = Math.hypot(pk0[0] - x[0], pk0[1] - x[1]), nt = [pk0[0] + (x[0] - pk0[0]) * (35 * PK / g), pk0[1] + (x[1] - pk0[1]) * (35 * PK / g)];
        const pk = tcP ? at(tcG + 32 - 45 * PK, tcW * PK) : pk0;
        const tip = tcP ? [nt[0] + 0.5 * (pk[0] - nt[0]) - d[0] * 9 * PK, nt[1] + 0.5 * (pk[1] - nt[1]) - d[1] * 9 * PK] : at(tcG - 20, 62 * PK);
        for (const s of db ? [-1, 1] : [1, -1]) {
          const m = (q) => q.map(([a, b]) => [s * a, b]);
          // ダブルは下前（s = −1）を先に前中心まで、上前（s = 1）は折り返り止まり（前中心の向こう）まで描く
          garm.push(D(m([s > 0 ? [-dbX, tcY] : [0, tcA], pk, nt, x])), D(m([x, nt, tip, [nwG + 16, NY - 2], [nwG - 2, NY + 20], R])));
        }
      }
      notes.push("テーラードカラー（ラペルと上衿）" + (tcN || tcW !== 75 ? `: ${db ? `ダブルの前合わせ（ボタン 2 列 × ${tcN} 段）` : tcN ? `${tcN} つボタン` : "胸の高さから折り返す"}・ラペルの幅 ${(tcW / 10).toFixed(1)} cm` : "") + (tcP ? "・ピークドラペル" : "") + (tcG !== 40 ? `・ゴージの高さ ${(tcG / 10).toFixed(1)} cm` : ""));
    }
    // 後ろのベンツ（J-16）: 後ろ姿に、後ろ中心の縫い目・ベンツ止まりの斜めの押さえ・重なりの端（裾まで）
    if (jacketLike(id) && n("back_vent", 0) > 0 && below > 0) {
      const bv = Math.min(n("back_vent", 0), below - (id === "coat" ? 200 : 20));
      if (B && bv > 0) { line.push(D([[0, NY - cd], [0, hemY + bv]], false), D([[0, hemY + bv], [12, hemY + bv - 12], [12, hemY]], false), D([[0, hemY + bv], [0, hemY]], false)); }
      notes.push(`後ろのベンツ ${(n("back_vent", 0) / 10).toFixed(1)} cm`);
    }
    if (!B && jacketLike(id) && below > 0) {
      const hp = lowerPockets(pts.slice(pts.findIndex((q) => q[1] === 0 && q[0] === wx), -1), bust < 770 ? Math.round((id === "coat" ? 100 : 60) * bust / 770 / 5) * 5 : id === "coat" ? 100 : 60, 0.5, hemY + 25, undefined, undefined, "腰のパッチポケット", (db ? 68 : 20) * PK);
      // 腰のポケットのフラップ（J-63）: 口の 1.5 cm 上から、口をまたいで下へ（倍率はポケット幅 ÷ 13 cm、0.8〜1.2）。目安
      if (hp && on("hip_flap")) {
        const [x0, y, w] = hp, k = Math.min(1.2, Math.max(0.8, n("pocket_width", 0) / 130)) * PK, yt = y + 15 * k, yb = yt - 55 * k;
        for (const s of [1, -1]) line.push(D([[x0 - 2, yt], [x0 + w + 2, yt], [x0 + w + 2, yb + 15 * k], [x0 + w / 2, yb], [x0 - 2, yb + 15 * k]].map(([a, b]) => [s * a, b])));
        notes[notes.lastIndexOf("腰のパッチポケット")] = "腰のパッチポケット（フラップつき）";
      }
    }
    // 胸ポケット: 着る人の左胸（図の右）。口は背丈 − 胸囲/4 + 80、前中心（口が衿ぐりより上なら衿ぐり）と脇の間に収まらなければ描かない
    if (!B && on("chest_pocket") && !tee) {
      // 胸囲 77 cm 未満は比例して小さく（仮の決め B-26、型紙と同じ 5 mm 単位）
      const kc = Math.round(100 * Math.min(1, bust / 770) / 5) * 5 / 100, w = 100 * kc * PK, y = bl - bust / 4 + 80 * kc, side = [[sx, SY], [chest + 5, AY], [wx, 0]], xs = Math.min(xAt(side, y), xAt(side, y - w)) - 10;
      const x0 = Math.min(0.45 * chest - w / 2, xs - w);
      // 箱ポケット（仮の決め J-51、ジャケット）: 口の線のまん中は胸の線の 5 cm 上、袖ぐりの側が幅の 1/10 上がる。口布の高さ 2.5 cm
      const welt = jacketLike(id) && on("chest_welt") && !on("chest_flap");
      if (x0 >= (y < NY - cd - 10 ? 8 : nwG + 5) && y - w > hemY + 20) {
        if (welt) { const ym = bl - bust / 4 + 50 * kc, r = 0.1 * w, hw = 25 * kc; line.push(D([[x0, ym - r / 2], [x0 + w, ym + r / 2], [x0 + w, ym + r / 2 + hw], [x0, ym - r / 2 + hw]])); }
        else line.push(pocketD(x0, y, w, w));
        if (!welt && on("chest_flap")) line.push(D([[x0 - 2, y + 15], [x0 + w + 2, y + 15], [x0 + w - 4, y - 10], [x0 + 4, y - 10]]));
      }
      notes.push(welt ? "胸の箱ポケット" : "胸ポケット");
    }
    notes.push(`着丈（首の横から）${((NY - hemY) / 10).toFixed(1)} cm`, `胸まわりのゆとり ${(ease / 10).toFixed(1)} cm`);
    // 袖
    const sl = n("sleeve_length", 0);
    if (sl > 0 && !(n("dress_sleeveless", 0) >= 0.5) && !(tee && on("tank"))) {
      const L = sl + n("cuff_height", 0);
      let cw = n("cuff_width", 240) / 2 + 2 * n("sleeve_flare", 0);
      // 袖を下ろす角度: 12° から、袖口の内側が体の脇より外に来るまで開く（短い袖は横へ張り出す）
      let a = 0.21, d, o, out, inn;
      for (; ; a += 0.05) {
        d = [Math.sin(a), -Math.cos(a)]; o = [Math.cos(a), Math.sin(a)];
        out = [sx + d[0] * L + o[0] * 10, SY + d[1] * L];
        inn = [out[0] - o[0] * cw, out[1] - o[1] * cw];
        if (inn[0] >= chest + 5 || a > 1.2) break;
      }
      const raglan = sweat ? on("sweat_raglan") : hoodie ? on("hoodie_raglan") : cardigan ? on("cardigan_raglan") : tee && n("raglan", 0) >= 0.5;
      // トレーナー・パーカー・カーディガン（仮の決め H-21・D-21）のラグラン線（首の横の少し内から袖ぐりの底へ。前姿・後ろ姿とも）
      if ((sweat || hoodie || cardigan) && raglan) for (const s of [1, -1]) line.push(D([[s * (nwG - 8), NY - 12], [s * (chest + 5), AY]], false));
      const start = raglan ? [nwG + 10, NY - 5] : [sx, SY];
      const pts2 = [start, ...(n("puff_sleeve", 0) >= 0.5 ? [[sx + n("puff_amount", 30) * 0.6, SY - 20]] : []), out, inn, [chest + 5, AY]];
      for (const s of [1, -1]) garm.push(D(pts2.map(([x, y]) => [s * x, y])));
      // 落とした肩（仮の決め T-14）: 外の形は同じ（袖丈は元の肩先から）。袖付けの線が腕の上へ下りる
      const sd = tee && !raglan ? n("shoulder_drop", 0) : 0;
      if (sd > 0) {
        const el = Math.hypot(out[0] - sx, out[1] - SY) || 1, k = Math.min(sd, 0.8 * el) / el, q = [sx + (out[0] - sx) * k, SY + (out[1] - SY) * k];
        for (const s of [1, -1]) line.push(D([[s * q[0], q[1]], [s * (chest + 5), AY]], false));
        notes.push(`落とした肩 ${+(sd / 10).toFixed(1)} cm`);
      }
      if (hoodie || cardigan || sweat) for (const s of [1, -1]) { const t = Math.min(0.5, n("cuff_rib", 60) / L); line.push(D([[s * (out[0] - d[0] * L * t), out[1] - d[1] * L * t], [s * (inn[0] - d[0] * L * t), inn[1] - d[1] * L * t]], false)); }
      if (n("cuff_height", 0) > 0) for (const s of [1, -1]) { const t = n("cuff_height", 0) / L; line.push(D([[s * (out[0] - d[0] * L * t), out[1] - d[1] * L * t], [s * (inn[0] - d[0] * L * t), inn[1] - d[1] * L * t]], false)); }
      // 袖口のゴム（カフス・袖口のフレアがあるときは使えない欄なので既定値に戻っている）
      if (on("sleeve_elastic") && !(n("cuff_height", 0) > 0)) for (const s of [1, -1]) line.push(wave(s * (out[0] - d[0] * 20), out[1] - d[1] * 20, s * (inn[0] - d[0] * 20), inn[1] - d[1] * 20));
      // 2 枚袖（J-24）: 前から見える前の縫い目（内側の線の少し内）
      if (jacketLike(id) && on("two_piece_sleeve")) {
        for (const s of [1, -1]) line.push(D([[s * (chest + 5 + (start[0] - chest - 5) * 0.2), AY + (start[1] - AY) * 0.2], [s * (inn[0] + (out[0] - inn[0]) * 0.2), inn[1] + (out[1] - inn[1]) * 0.2]], false));
        notes.push("2 枚袖");
        // 袖口のあき（J-28）: 後ろ姿に、後ろの縫い目の袖口の側（あきの長さ）と飾りボタン
        const sv = n("sleeve_vent", 0);
        if (sv > 0) {
          const nb = ventButtons(sv), c0 = [out[0] - o[0] * cw * 0.25, out[1] - o[1] * cw * 0.25], up = (k) => [c0[0] - d[0] * k, c0[1] - d[1] * k];
          if (B) for (const s of [1, -1]) {
            line.push(D([up(sv), c0].map(([x, y]) => [s * x, y]), false));
            for (let k = 0; k < nb; k++) { const q = up(35 + 18 * k); line.push(D([[s * (q[0] - o[0] * 9), q[1] - o[1] * 9], [s * (q[0] - o[0] * 3), q[1] - o[1] * 3]], false)); }
          }
          notes.push(`袖口のあき ${(sv / 10).toFixed(1)} cm（飾りボタン ${nb} 個ずつ）`);
        }
      }
      notes.push(`袖丈 ${(sl / 10).toFixed(1)} cm`);
    }
    // 衿・フード
    // ワンピースの衿（仮の決め B-42）: 欄はいつもあるので、選んだ衿のものだけを描く
    const dressC = id === "dress" ? dressCollarOf(v) : null;
    const stand = dressC === null ? n("collar_height", 0) || n("stand_height", 0) : dressC === "shirt" ? n("stand_height", 30) : dressC === "stand" ? n("collar_height", 0) : 0;
    // 開衿（仮の決め B-51）: 台衿は描かない。前姿は、折り返り線（1 個目のボタン → 首の横）に沿ってラペル（折り返した前端と見返し）と衿、後ろ姿は折り返った衿
    const openC = id === "bodice_sleeve_shirt" && on("open_collar");
    if (openC) {
      const ow = n("stand_height", 30) + n("shirt_collar_width", 45), pl = n("point_length", 70) * PK;
      if (B) garm.push(D(mir([[0, NY - cd - ow * 0.5], [nwG + 8, NY - ow * 0.45], [nwG - 2, NY + ow * 0.3], [0, NY + ow * 0.3 - cd * 0.3]])));
      else {
        const k0 = [0, NY - cd - n("open_collar_first", 80)], R = [nwG - 4, NY + 2], L0 = Math.hypot(R[0], R[1] - k0[1]), d = [R[0] / L0, (R[1] - k0[1]) / L0], o = [d[1], -d[0]];
        const at = (t, w) => [k0[0] + d[0] * t + o[0] * w, k0[1] + d[1] * t + o[1] * w];
        const wl = Math.min(0.36 * L0, 70 * PK), tip = at(0.5 * L0, wl), nt = at(0.62 * L0, 0.62 * wl), x = at(0.72 * L0, 0), ct = at(0.62 * L0 - 0.15 * pl, 0.62 * wl + 0.6 * pl);
        for (const s of [1, -1]) {
          const m = (q) => q.map(([a, b]) => [s * a, b]);
          garm.push(D(m([k0, tip, nt, x])), D(m([x, nt, ct, [nwG + 14, NY - 4], [nwG - 2, NY + ow * 0.3], R])));
        }
      }
      notes.push("開衿（オープンカラー）");
    }
    if (stand > 0 && !openC) garm.push(D([[-nwG, NY], [-nwG + 6, NY + stand], [nwG - 6, NY + stand], [nwG, NY], [0, NY - cd]]));
    // 前ヨーク線（肩線に平行に前へずらした縫い目）
    if (!B && id === "bodice_sleeve_shirt" && n("shirt_yoke", 0) > 0 && n("front_yoke", 0) > 0) { const f = n("front_yoke", 0); for (const s of [1, -1]) line.push(D([[s * nwG, NY - f * 1.1], [s * sx, SY - f]], false)); }
    if (!B && !openC && n("shirt_collar_width", 0) > 0 && (id === "bodice_sleeve_shirt" || dressC === "shirt")) for (const s of [1, -1]) garm.push(D([[s * 2, NY - cd + 10], [s * (nwG + 5), NY + stand], [s * (nwG + 25), NY - n("point_length", 70) * 0.6]]));
    // ボウタイ: 前中心の衿ぐりにリボン（輪 2 つと垂れ 2 本）
    if (!B && n("bow_tie", 0) > 0 && (id === "bodice" || id === "bodice_sleeve" || id === "dress")) {
      const y = NY - cd, w = n("bow_width", 30);
      const q = Math.min(1, sc);
      garm.push(D([[0, y], [-60 * q, y + w], [-60 * q, y - w]]), D([[0, y], [60 * q, y + w], [60 * q, y - w]]));
      line.push(D([[-4, y - 8], [-28, y - n("bow_tie", 500) * 0.45]], false), D([[4, y - 8], [22, y - n("bow_tie", 500) * 0.42]], false));
      notes.push("ボウタイ");
    }
    if (n("flat_collar_width", 0) > 0 && (id === "bodice_sleeve_flat" || dressC === "flat")) { const w = n("flat_collar_width", 60); garm.push(D(mir([[0, NY - cd], [nwG + w * 0.9, NY - w * 0.3], [nwG + w * 0.6, NY + 5]]))); }
    if (hoodie) {
      // 裾のリブの線、前あきのファスナー（前姿の前中心）
      const hr = Math.min(n("hem_rib", 60), -hemY * 0.5), xr = fw(hip + n("hip_ease", 100));
      line.push(D([[-xr, hemY + hr], [xr, hemY + hr]], false));
      notes.push("フード" + (n("hood_gusset", 0) > 0 ? "（3 枚はぎ）" : ""), "裾と袖口はリブ");
      if (on("hoodie_raglan")) notes.push("ラグラン袖");
      if (on("front_zip")) { if (!B) line.push(D([[0, NY - cd], [0, hemY]], false)); notes.push("前あきのファスナー"); }
      if (on("kangaroo")) notes.push("前のポケット");
      if (on("hood_cord") && !h) notes.push("フードのひも");
    }
    if (sweat) {
      // 裾のリブの線
      const hr = Math.min(n("hem_rib", 60), -hemY * 0.5), xr = fw(hip + n("hip_ease", 80));
      line.push(D([[-xr, hemY + hr], [xr, hemY + hr]], false));
      notes.push(on("sweat_raglan") ? "ラグラン袖" : "ふつうの袖", "丸首（衿ぐりのリブ）", "裾と袖口はリブ");
    }
    if (cardigan) {
      // 裾のリブの線、前立て（前中心をまん中に幅の帯）、ボタン（裾のリブのまん中から前端の上の 1 cm 下までを等分。丸首の衿ぐりのリブは描かない）、ポケット
      const hr = Math.min(n("hem_rib", 50), -hemY * 0.5), xr = fw(hip + n("hip_ease", 60)), bw = n("band_width", 30), nb = Math.max(2, Math.round(n("band_buttons", 5)));
      line.push(D([[-xr, hemY + hr], [xr, hemY + hr]], false));
      if (!B) {
        const yt = NY - cd, y1 = hemY + hr / 2, y0 = yt - 10;
        for (const s of [1, -1]) line.push(D([[s * bw / 2, yt], [s * bw / 2, hemY]], false));
        for (let k = 0; k < nb; k++) { const y = y0 - k * (y0 - y1) / (nb - 1); line.push(`M-3 ${(-y).toFixed(1)}a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z`); }
        if (on("cardigan_pocket")) {
          const panel = chest - 10 - bw / 2, pw = Math.min(140, Math.round(0.5 * panel / 5) * 5), yb = hemY + hr + 20, pd = Math.min(pw + 15, AY - 30 - yb, yt - 10 - yb), xc = (bw / 2 + chest - 10) / 2;
          if (pw >= 50 && pd >= 60) for (const s of [1, -1]) line.push(D([[xc - pw / 2, yb], [xc + pw / 2, yb], [xc + pw / 2, yb + pd], [xc - pw / 2, yb + pd]].map(([a, c]) => [s * a, c])));
        }
      }
      notes.push(cardV ? `V ネック（首の横から ${+(n("v_depth", 220) / 10).toFixed(1)} cm）` : "丸首（衿ぐりのリブ）", `前立て ${+(bw / 10).toFixed(1)} cm・ボタン ${nb} 個`, "裾と袖口はリブ");
      if (on("cardigan_pocket")) notes.push("ポケット（左右）");
      if (on("cardigan_raglan")) notes.push("ラグラン袖");
    }
    if (!B && tee && on("kangaroo")) { const pw = fw(hip || bust) * 0.6, ph = Math.min(220, 0.3 * (NY - hemY)), yb = hemY + (hoodie ? Math.min(n("hem_rib", 60), -hemY * 0.5) : 30), ins = pw * 0.36; line.push(D([[-pw, yb + ph * 0.25], [-pw, yb], [pw, yb], [pw, yb + ph * 0.25], [pw - ins, yb + ph], [-pw + ins, yb + ph]])); }
    if (hoodie || (tee && n("hood", 0) >= 0.5)) { const r = hrx * 1.26, ry = n("hood_height", 350) * 0.5; (B ? garm : line).push(`M${-nwG} ${(-NY).toFixed(1)}C${-r * 1.4} ${(-NY - ry * 0.9).toFixed(1)} ${-r * 0.9} ${(-NY - ry * 1.5).toFixed(1)} 0 ${(-NY - ry * 1.45).toFixed(1)}C${r * 0.9} ${(-NY - ry * 1.5).toFixed(1)} ${r * 1.4} ${(-NY - ry * 0.9).toFixed(1)} ${nwG} ${(-NY).toFixed(1)}` + (B ? "Z" : "")); }
    if (B) {
      // 後ろあき: 後ろ中心に衿ぐりから 12 cm、上にボタン
      if (on("back_opening") && (id === "bodice" || id === "bodice_sleeve")) { const y = NY - cd; line.push(D([[0, y], [0, y - 120]], false), `M-4 ${(-(y - 8)).toFixed(1)}a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z`); notes.push("後ろあき"); }
      // シャツの後ろヨーク（袖ぐりの間の横線）と、その下の後ろのひだ
      if (id === "bodice_sleeve_shirt" && n("shirt_yoke", 0) > 0) {
        const y = Math.min(SY - 5, Math.max(AY + 10, NY - n("shirt_yoke", 0))), x = xAt([[sx, SY], [chest + 5, AY]], y);
        line.push(D([[-x, y], [x, y]], false)); notes.push("後ろヨーク");
        if (n("back_pleat", 0) > 0) { const q = n("back_pleat", 0) / 2; for (const s of [1, -1]) line.push(D([[s * q, y], [s * q, y - 60]], false)); notes.push("後ろのひだ"); }
      }
    }
    if (id === "dress") {
      skirt(n("skirt_length", 600), (waist + n("waist_ease", 30)) * n("skirt_gather", 1.8) + 4 * n("skirt_flare", 0), null, 1);
      if (!B) lowerPockets(skirt.edge, 120, 0.5, hemY + 30);
      // 後ろ中心のファスナー: 衿ぐりの 1 cm 下からスカートの 18 cm（丈の半分まで）下
      else if (!(n("front_extension", 0) > 0)) { const z = -Math.min(180, 0.5 * n("skirt_length", 600)); line.push(D([[0, NY - cd - 10], [0, z]], false), `M-6 ${(-z).toFixed(1)}h12`); notes.push("後ろファスナー"); }
      // 前あき（仮の決め B-37・B-38）: 前中心の線を衿ぐりから裾まで、ボタンは身頃の数からウエストをはさんで同じ間隔で裾の 15 cm 上まで
      if (n("front_extension", 0) > 0) {
        if (!B) {
          // シャツカラー（B-43）: いちばん上のボタンは台衿のまん中。そこから同じ間隔（身頃の数 + 1 個でウエストをはさむ）
          const sh = dressC === "shirt", len = n("skirt_length", 600), nb = Math.max(2, Math.round(n("buttons", 4))) + (sh ? 1 : 0), by0 = sh ? NY - cd + stand / 2 : NY - cd - 25, pt = by0 / (nb - 0.5);
          line.push(D([[0, NY - cd], [0, -len]], false));
          let k = 0;
          for (let y = by0; y >= -(len - 150) - 1e-6 || k <= nb; y -= pt, k++) line.push(`M-4 ${(-y).toFixed(1)}h8`);
        }
        notes.push("前あき（ボタン）");
      }
    }
    // 共布ベルト（ワンピース）: ウエストに幅 4 cm の帯、前の結び目と垂れ 2 本
    if (id === "dress" && on("sash")) {
      const x = fw(wE) + 4;
      const q = Math.min(1, sc);
      garm.push(D([[-x, 20 * q], [x, 20 * q], [x, -20 * q], [-x, -20 * q]]));
      if (!B) garm.push(D([[0, 0], [-40 * q, 25 * q], [-40 * q, -25 * q]]), D([[0, 0], [40 * q, 25 * q], [40 * q, -25 * q]]));
      const t = n("sash_tail", 550) / 550;
      if (!B) line.push(D([[-6, -10 * q], [-30 * q, -260 * q * t]], false), D([[6, -10 * q], [24 * q, -240 * q * t]], false));
      notes.push("共布ベルト");
    }
  } else if (skirtLike) {
    const len = n("length", 600), he = hip + n("hip_ease", 40);
    const H = id === "tight" ? he : id === "aline" || id === "wrap" ? he + 4 * n("flare", 40) : id === "flare" ? waist + n("waist_ease", 10) + 2 * Math.PI * len * n("sweep", 180) / 360 : id === "gather" ? (waist + n("waist_ease", 10)) * n("gather", 1.8) * Math.pow(n("tier_gather", 1.5), n("tiers", 1) - 1) : he;
    skirt(len, H, ["tight", "aline", "pleat", "wrap"].includes(id) ? he : null, id === "gather" ? n("tiers", 1) : 1);
    const edge = skirt.edge, bw = n("belt_width", 30);
    // ベルト（ゴム入りウエストはベルトの幅に波線）
    if (id === "gather" && on("elastic_waist")) { line.push(wave(-wx0, -bw, wx0, -bw)); notes.push("ゴム入りウエスト"); }
    else line.push(D([[-xAt(edge, -bw), -bw], [xAt(edge, -bw), -bw]], false));
    loops(B && !["tight", "aline"].includes(id) ? [0, 0.5 * wx0, -0.5 * wx0] : [0.5 * wx0, -0.5 * wx0], bw);
    // 口はウエストから 12 cm（ヒップ 84 cm 未満は比例して上げる、仮の決め B-28）
    const kf = id === "tight" || id === "aline" ? Math.min(1, hip / 840) : 1;
    if (!B) lowerPockets(edge, (id === "tight" || id === "aline") && pos("yoke_depth") ? Math.max(120 * kf, n("yoke_depth", 0) + 30) : 120 * kf, ["gather"].includes(id) ? 0.5 : 0.55, -len + 30);
    // プリーツ: 前（半身）の幅を N 等分した折り山の線（N − 1 本）。ベルトの下から裾まで
    if (id === "pleat") {
      const N = Math.min(12, Math.max(4, Math.floor(n("pleats", 8)))), ys = [-bw, -Math.min(hd, len - 10), -len].filter((y, i, a) => a.indexOf(y) === i);
      for (let k = 1; k < N; k++) line.push(D(ys.map((y) => { const X = xAt(edge, y); return [-X + 2 * X * k / N, y]; }), false));
      notes.push(`ひだ ${N} 本`);
    }
    if (on("seam_pocket")) notes.push("脇ポケット");
    if ((id === "tight" || id === "aline") && pos("yoke_depth")) {
      const yd = Math.min(n("yoke_depth", 0), len - 20), ys = -0.6 * yd, xs = xAt(edge, ys);
      line.push(`M${(-xs).toFixed(1)} ${(-ys).toFixed(1)}Q0 ${(1.4 * yd).toFixed(1)} ${xs.toFixed(1)} ${(-ys).toFixed(1)}`);
    }
    // 巻きスカート: 上前（着る人の左 = 画面の右）の前端は前中心から重なりの分、縦にまっすぐ
    if (!B && id === "aline" && pos("wrap_overlap")) { const ov = n("wrap_overlap", 0); line.push(D([[ov, 0], [ov, -len]], false)); notes.push(`巻きの重なり ${(ov / 10).toFixed(1)} cm`); }
    // 巻きスカート（仮の決め A-12）: 上前（着る人の左 = 画面の右から来る）の前端は、前中心から前の半分の半分だけ画面の左に、縦にまっすぐ。
    // ひもは着る人の右脇（画面の左）で結ぶ。ボタンは上前のベルトの端。後ろは、ベルトの上を回る長いひも
    if (id === "wrap") {
      // 前の重なりの欄（仮の決め A-17）があれば、前端をその割合で動かす。裾の丸み（A-19）は前端の下を丸くする
      const lapW = 0.15 * he + 0.1 * (waist + n("waist_ease", 10)) + 5, lap = pos("wrap_lap") ? Math.min(n("wrap_lap", 0), 2 * lapW) : lapW;
      const xe = -(pos("wrap_lap") ? lap / (2 * lapW) : 0.5) * wx0, q = Math.min(1, sc), tie = on("wrap_tie") && !h;
      const rd = pos("wrap_round") ? Math.min(n("wrap_round", 0), len / 2, Math.max(-xe - 5, 0)) : 0;
      if (!B) {
        line.push(rd > 0 ? `M${xe.toFixed(1)} 0L${xe.toFixed(1)} ${(len - rd).toFixed(1)}A${rd.toFixed(1)} ${rd.toFixed(1)} 0 0 0 ${(xe + rd).toFixed(1)} ${len.toFixed(1)}` : D([[xe, 0], [xe, -len]], false));
        if (tie) { garm.push(D([[-wx0, -bw / 2], [-wx0 - 34 * q, -bw / 2 + 20 * q], [-wx0 - 34 * q, -bw / 2 - 20 * q]]), D([[-wx0, -bw / 2], [-wx0 + 30 * q, -bw / 2 + 18 * q], [-wx0 + 30 * q, -bw / 2 - 18 * q]])); line.push(D([[-wx0 - 4, -bw / 2 - 6], [-wx0 - 22 * q, -bw / 2 - 150 * q]], false), D([[-wx0 + 4, -bw / 2 - 6], [-wx0 + 10 * q, -bw / 2 - 170 * q]], false)); }
        else line.push(`M${(xe + 12).toFixed(1)} ${(bw / 2).toFixed(1)}m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0`);
        notes.push(`前の重なり ${((pos("wrap_lap") ? lap : 0.15 * he + 0.1 * (waist + n("waist_ease", 10)) + 5) / 10).toFixed(1)} cm`);
        if (rd > 0) notes.push(`前端の裾の丸み ${(n("wrap_round", 0) / 10).toFixed(1)} cm`);
      } else if (tie) line.push(D([[-wx0, -bw / 2], [wx0, -bw / 2]], false));
      notes.push(tie ? "ひもで結ぶ（右脇）" : "ボタンどめ（2 個）");
    }
    if ((id === "tight" || id === "aline") && pos("side_slit")) { const h = Math.min(n("side_slit", 0), len - 20), hx = edge[edge.length - 1][0]; for (const s of [1, -1]) line.push(slitAt(s * hx, -len, h, s)); }
    if (pos("slit_length")) notes.push(`後ろスリット ${(n("slit_length", 0) / 10).toFixed(1)} cm`);
    if (B && (id === "tight" || id === "aline")) {
      // 後ろ中心: ファスナー（ベルトの下からあき止まり = ヒップの 2 cm 上、丈の半分まで）とその下の縫い目、裾のスリット
      const st = pos("slit_length") ? Math.min(n("slit_length", 0), len - 40) : 0;
      line.push(D([[0, -bw], [0, -len + st]], false));
      if (st) line.push(D([[-5, -len], [0, -len + st], [5, -len]], false));
      if (!pos("wrap_overlap")) { const z = -Math.min(hd - 20, len / 2); line.push(`M-6 ${(-z).toFixed(1)}h12`); notes.push("後ろファスナー"); }
    }
    if (B && (id === "flare" || id === "pleat" || (id === "gather" && !on("elastic_waist")))) notes.push("左脇ファスナー");
  } else if (id === "pants") {
    const len = n("length", 950), hx = fw(hip + n("hip_ease", 60)), cy = -(n("crotch_depth", 260) + n("crotch_ease", 15));
    const hw = fw(n("hem_width", 400)), x0 = Math.max(hx / 2 + 8, hw + 14);
    const leg = [[0, 0], [wx0, 0], [hx, -Math.min(hd, -cy)], [x0 + hw, -len], [Math.max(4, x0 - hw), -len], [4, cy]];
    for (const s of [1, -1]) garm.push(D(leg.map(([x, y]) => [s * x, y])));
    hemY = -len;
    const outer = [leg[1], leg[2], leg[3]], inner = [leg[5], leg[4]], bw = n("belt_width", 30);
    const across = (y) => { const a = xAt(inner, y), b = xAt(outer, y); return (s) => D([[s * a, y], [s * b, y]], false); };
    if (on("elastic_waist")) { line.push(wave(-wx0, -bw, wx0, -bw)); notes.push("ゴム入りウエスト"); }
    else {
      line.push(D([[-wx0, -bw], [wx0, -bw]], false));
      if (!B && pos("front_tuck")) for (const s of [1, -1]) line.push(D([[s * wx0 / 2, -bw], [s * wx0 / 2, -bw - 80]], false));
      if (!B && on("front_fly")) line.push(D([[-2, -bw], [-2 - 30, -bw - 20], [-2 - 30, 0.65 * cy], [-2, 0.73 * cy]], false));
    }
    loops(B ? [0, 0.67 * wx0, -0.67 * wx0] : [0.35 * wx0, -0.35 * wx0], bw);
    const fly = on("front_fly") && !on("elastic_waist");
    if (!B && !(fly && noPocket)) lowerPockets(outer, 120 * Math.min(1, hip / 840), 0.55, Math.max(-len + 30, cy), undefined, undefined, undefined, fly ? 32 + 10 * PK : 10);
    else {
      // 後ろヨーク: 後ろ中心で深さ、脇で半分（ベルトの下端から測る）
      const yd = n("back_yoke", 0), flap = on("back_pocket") && on("pocket_flap");
      if (yd > 0) { const ys = -bw - yd / 2, xs = xAt(outer, ys); line.push(D([[-xs, ys], [0, -bw - yd], [xs, ys]], false)); notes.push("後ろヨーク"); }
      if (on("back_pocket")) {
        // ヒップ 84 cm 未満は比例して小さく（仮の決め B-27、型紙と同じ 5 mm 単位）
        const r5 = (x) => Math.round(x / 5) * 5, pw = Math.max(60, r5(130 * Math.min(1, hip / 840))), kb = pw / 130;
        const r = lowerPockets(outer, bw + kb * (yd > 0 ? 0.75 * yd / kb + (flap ? 55 : 35) : 80), 0.5, Math.max(-len + 30, cy), pw, r5(140 * kb), "後ろポケット");
        if (r && flap) { const [x0, y, w] = r; for (const s of [1, -1]) line.push(D([[s * (x0 - 2), y + 15 * kb], [s * (x0 + w + 2), y + 15 * kb], [s * (x0 + w - 4), y - 25 * kb], [s * (x0 + 4), y - 25 * kb]])); }
      }
    }
    if (on("seam_pocket")) notes.push("脇ポケット");
    if (on("side_pocket")) notes.push("斜めの脇ポケット");
    if (on("hem_elastic")) { for (const s of [1, -1]) { const y = -len + 20, a = xAt(inner, y), b = xAt(outer, y); line.push(wave(s * a, y, s * b, y)); } notes.push("裾にゴム"); }
    else if (pos("turn_up")) { const y = -len + Math.min(n("turn_up", 0), len / 3); for (const s of [1, -1]) line.push(across(y)(s)); }
    else if (pos("hem_slit")) { const h = Math.min(n("hem_slit", 0), len + cy - 20); for (const s of [1, -1]) line.push(slitAt(s * (x0 + hw), -len, h, s)); }
    notes.push(`丈 ${(len / 10).toFixed(1)} cm`, `裾まわり（片脚）${(n("hem_width", 400) / 10).toFixed(0)} cm`);
  }
  else if (id === "jogger") {
    // ジョガーパンツ（仮の決め G-01）: ゴムのウエスト、膝から裾のリブへ細くなる脚。リブは裾の一周 × 長さの比の幅で描く
    const len = n("length", 920), hx = fw(hip + n("hip_ease", 40)), cy = -(n("crotch_depth", 260) + n("crotch_ease", 15));
    // 裾のリブなし（仮の決め G-18・G-21）: パンツと同じまっすぐな脚。裾の 3 cm 上に折り返しのステッチの線
    const plain = on("no_rib");
    const rib = plain ? 0 : Math.max(0, Math.min(n("hem_rib", 60), (len + cy) / 2)), yr = -len + rib;
    const hw = fw(n("hem_width", 300)), x0 = Math.max(hx / 2 + 8, hw + 14), rw = Math.min(hw * n("leg_ratio", 0.8), x0 - 4), xi = Math.max(4, x0 - hw);
    const leg = plain ? [[0, 0], [wx0, 0], [hx, -Math.min(hd, -cy)], [x0 + hw, -len], [xi, -len], [4, cy]] : [[0, 0], [wx0, 0], [hx, -Math.min(hd, -cy)], [x0 + hw, yr], [x0 + rw, yr], [x0 + rw, -len], [x0 - rw, -len], [x0 - rw, yr], [xi, yr], [4, cy]];
    for (const s of [1, -1]) garm.push(D(leg.map(([x, y]) => [s * x, y])));
    hemY = -len;
    const bw = n("belt_width", 40);
    line.push(wave(-wx0, -bw, wx0, -bw));
    if (plain) { const ys = -len + Math.min(30, (len + cy) / 2), ia = [[4, cy], [xi, -len]], oa = [leg[2], leg[3]]; for (const s of [1, -1]) line.push(D([[s * xAt(ia, ys), ys], [s * xAt(oa, ys), ys]], false)); }
    else for (const s of [1, -1]) line.push(D([[s * xi, yr], [s * (x0 + hw), yr]], false));
    notes.push(on("waist_rib") ? "ゴムのウエスト（リブ）" : "ゴムのウエスト", plain ? "裾は折り返し（リブなし）" : "裾はリブ");
    if (on("waist_cord") && !h) { if (!B) for (const s of [1, -1]) line.push(D([[s * 6, -bw / 2], [s * 14, -bw / 2 - 70]], false)); notes.push("ウエストのひも"); }
    const outer = [leg[1], leg[2], leg[3]];
    // ウエストベルトは脇ではぐ（仮の決め G-14）: 両脇にベルトの幅の短い縫い目
    for (const s of [1, -1]) { const x = s * (wx0 - 2); line.push(D([[x, 0], [x, -bw]], false)); }
    if (on("seam_pocket")) { if (!B) for (const s of [1, -1]) { const ya = -bw - 30, yb = Math.max(-bw - 180, cy); line.push(D([[s * (xAt(outer, ya) - 3), ya], [s * (xAt(outer, yb) - 3), yb]], false)); } notes.push("脇ポケット"); }
    // 斜めの口の脇ポケット・後ろポケット（仮の決め G-15・G-16）: パンツと同じ大きさ（ヒップ 84 cm 未満は比例して小さく、B-27・B-32）
    const kp = Math.min(1, hip / 840), r5 = (x) => Math.round(x / 5) * 5;
    if (on("side_pocket")) {
      // 口: ベルトの下でウエストの脇から 4 cm 内 → 脇の線の上を 17 cm 下（腰丈 − 1 cm まで）
      if (!B) for (const s of [1, -1]) { const yb = Math.max(-bw - Math.min(r5(170 * kp), Math.max(20, hd - 10)), cy + 10), xa = Math.max(8, xAt(outer, -bw) - r5(40 * kp) * 1.15 / 2); line.push(D([[s * xa, -bw], [s * xAt(outer, yb), yb]], false)); }
      notes.push("斜めの脇ポケット");
    }
    if (on("back_pocket")) {
      const pw = Math.max(60, r5(130 * kp)), kb = pw / 130;
      if (B) lowerPockets(outer, bw + 80 * kb, 0.5, Math.max(yr + 10, cy), pw, r5(140 * kb), "後ろポケット");
      else notes.push("後ろポケット");
    }
    if (plain) notes.push(`丈 ${(len / 10).toFixed(1)} cm`, `裾まわり（片脚）${(n("hem_width", 300) / 10).toFixed(0)} cm`);
    else notes.push(`丈 ${(len / 10).toFixed(1)} cm（リブを含む）`, `裾のリブ（片脚）${(n("hem_width", 300) * n("leg_ratio", 0.8) / 10).toFixed(0)} cm`);
  }
  else if (id === "salopette") {
    // サロペットスカート（仮の決め R-13）: ギャザースカートに、胸当て・肩ひも（後ろは交差かまっすぐ）・後ろ当てを描く。
    // 胸当ての幅は、型紙の幅を正面の幅の割合（PK）に縮めて描く
    const len = n("length", 600), W = waist + n("waist_ease", 10);
    skirt(len, W * n("gather", 2), null, 1);
    const edge = skirt.edge, bw = n("belt_width", 30), bb = on("back_bib"), cross = on("strap_cross");
    if (B && !bb) line.push(wave(-wx0, -bw, wx0, -bw));
    else line.push(D([[-xAt(edge, -bw), -bw], [xAt(edge, -bw), -bw]], false));
    const bh = Math.min(n("bib_height", 230), SY - 40 * sc), xt = Math.min(n("bib_width", 230) * PK / 2, wx0 - 6), xb = Math.min(xt + 20 * PK, wx0 - 2);
    const sw2 = n("strap_width", 30) * 0.9, off = Math.max(sw2 / 2, xt - sw2 / 2 - 5 * PK);
    // 肩の上の点: 首の横と肩先の間
    const sx = (nw - 8 + sw / 2) / 2, sy = (NY + SY) / 2;
    const strap = (x0, y0, x1, y1) => D([[x0 - sw2 / 2, y0], [x0 + sw2 / 2, y0], [x1 + sw2 / 2, y1], [x1 - sw2 / 2, y1]]);
    if (!B) {
      for (const s of [1, -1]) garm.push(strap(s * off, bh - 30 * sc, s * sx, sy));
      garm.push(D(mir([[xb, 0], [xt, bh]])));
      for (const s of [1, -1]) line.push(D([[s * off - 4, bh - 18 * sc], [s * off, bh - 14 * sc], [s * off + 4, bh - 18 * sc], [s * off, bh - 22 * sc]]));
      if (on("bib_pocket")) { const pw = 0.55 * 2 * xt, pd = 0.45 * bh; line.push(pocketD(-pw / 2, 0.15 * bh + pd, pw, pd)); notes.push("胸当てのポケット"); }
      notes.push("胸当て");
    } else {
      const bbh = bb ? 0.5 * bh : 0;
      for (const s of [1, -1]) garm.push(strap(s * (cross ? -off : off), bbh, s * sx, sy));
      if (bb) garm.push(D(mir([[xb, 0], [xt, bbh]])));
      notes.push(bb ? "後ろ当て・左脇あき（ボタン）" : "後ろはゴムのウエスト");
    }
    notes.push(cross ? "肩ひも（後ろで交差・ボタン 2 個）" : "肩ひも（まっすぐ・ボタン 2 個）");
    if (on("seam_pocket")) notes.push("脇ポケット");
  }
  else if (id === "camisole") {
    // キャミソール・スリップドレス（仮の決め U-15）: 胸の線（背丈 × 0.45）から裾までの台形に、前の上端（肩ひもの位置が頂点）と肩ひも。
    // 肩ひもの位置は、型紙の幅を正面の幅の割合（PK）に縮めて描く
    const len = n("below_waist", 200), be = bust + n("bust_ease", 80), yb = 0.45 * bl, rise = n("cami_rise", 85), dip = n("cami_dip", 30);
    const drop = yb + len, he = Math.max(be, hip + n("hip_ease", 80));
    const hemC = be + 4 * ((he - be) / 4 / (yb + 0.47 * bl) * drop + n("cami_flare", 0));
    const xb = fw(be), xh = Math.min(fw(hemC), xb + drop * Math.tan((35 * Math.PI) / 180));
    const xf = 0.105 * bust * PK, xk = 0.095 * bust * PK, sw2 = Math.max(3, n("cami_strap", 10) * 0.9);
    const sx = (nw - 8 + sw / 2) / 2, sy = (NY + SY) / 2;
    const strap = (x0, y0) => { for (const s of [1, -1]) garm.push(D([[s * (x0 - sw2 / 2), y0], [s * (x0 + sw2 / 2), y0], [s * (sx + sw2 / 2), sy], [s * (sx - sw2 / 2), sy]])); };
    if (!B) {
      const yt = yb + rise;
      strap(xf, yt);
      // 長さを変える金具（仮の決め U-23）: 前の上端のすぐ上にリング、その上に 8 の字カン（子どもの号には付けない）
      if (on("cami_adjuster") && !h) { const t = (y0) => { const u = (y0 - yt) / (sy - yt); return xf + (sx - xf) * u; }, r = sw2 / 2 + 2; for (const s of [1, -1]) for (const y0 of [yt + 15, yt + 75]) line.push(D([[s * (t(y0) - r), y0 - 3], [s * (t(y0) + r), y0 - 3], [s * (t(y0) + r), y0 + 3], [s * (t(y0) - r), y0 + 3]])); notes.push("長さを変える金具"); }
      garm.push(D(mir([[0, yt - dip], [0.5 * xf, yt - 0.8 * dip], [xf - sw2 / 2, yt], [xf + sw2 / 2, yt], [xf + 0.45 * (xb - xf), yb + 0.2 * rise], [xb, yb], [xh, -len]])));
      if (pos("cami_dart")) { const yd = yb - 0.12 * bl; for (const s of [1, -1]) line.push(D([[s * (xb + (xh - xb) * (yb - yd) / drop), yd], [s * (xf + 25 * PK), yd]], false)); notes.push("胸ダーツ"); }
    } else {
      const yt = yb + 15;
      strap(xk, yt);
      garm.push(D(mir([[0, yt], [xk + sw2 / 2, yt], [xk + 0.5 * (xb - xk), yb + 5], [xb, yb], [xh, -len]])));
    }
    hemY = Math.min(hemY, -len);
    notes.push(`丈 ${(len / 10).toFixed(1)} cm（ウエストから）`, `裾まわり ${(hemC / 10).toFixed(0)} cm`, "肩ひも・あきなし");
    if (on("bias_cut")) notes.push("バイアス裁ち");
    if (on("cami_binding")) notes.push("上端はバイアステープ");
  }
  else if (id === "french") {
    // フレンチスリーブのトップス・チュニック（仮の決め F-14）: 人台の肩の線に沿って首の横の点と袖口の端を置き、
    // 袖ぐりの底（胸の線 − 下がり）から裾までの台形につなぐ。衿ぐりの幅は、首の付け根より広げた分をそのまま人台の首の横に足す
    const len = n("below_waist", 200), be = bust + n("bust_ease", 160), ya = 0.45 * bl - n("french_drop", 30);
    const fall = ya + len, he = Math.max(be, hip + n("hip_ease", 120));
    const hemC = be + 4 * ((he - be) / 4 / (ya + 0.47 * bl) * fall + n("french_flare", 0));
    const xb = fw(be), xh = Math.min(fw(hemC), xb + fall * Math.tan((35 * Math.PI) / 180));
    const x0 = nw - 8, dxs = sw / 2 - x0, dys = SY - NY, ls = Math.hypot(dxs, dys) || 1;
    const gx = Math.min(sw / 2 - 20, x0 + Math.max(0, n("french_neck_width", 130) - (bust / 24 + 34))), gy = NY + dys * (gx - x0) / dxs;
    const slv = n("french_sleeve", 50), ex = sw / 2 + slv * dxs / ls, ey = SY + slv * dys / ls;
    const yc = Math.min(gy - 8, bl + 23 - n(B ? "french_neck_back" : "french_neck_front", B ? 30 : 100)), dn = gy - yc;
    const drop = B ? 0 : n("french_front_drop", 15);
    const half = [[0, yc], [0.5 * gx, yc + 0.134 * dn], [0.866 * gx, yc + 0.5 * dn], [gx, gy], [ex, ey], [(ex + xb) / 2 - 0.06 * (ey - ya), (ey + ya) / 2], [xb, ya], [xh, -len], [0.5 * xh, -len - 0.75 * drop]];
    garm.push(D(half.concat(drop ? [[0, -len - drop]] : [], half.slice().reverse().map(([x, y]) => [-x, y]))));
    const slit = B ? n("french_slit", 0) : 0;
    if (slit > 0) { line.push(D([[0, yc], [0, yc - slit]], false)); line.push(D([0, 1, 2, 3, 4, 5].map((k) => [7 + 3.5 * Math.cos(k * Math.PI / 3), yc - 7 + 3.5 * Math.sin(k * Math.PI / 3)]))); }
    hemY = Math.min(hemY, -len - drop);
    notes.push(`丈 ${(len / 10).toFixed(1)} cm（ウエストから）`, `裾まわり ${(hemC / 10).toFixed(0)} cm`, pos("french_slit") ? "フレンチスリーブ・後ろあき（ボタン）" : "フレンチスリーブ・あきなし");
  }
  else if (id === "apron") {
    // エプロン（仮の決め E-14）: 平らな本体を、正面の幅の割合（PK）に縮めて体の前に描く。後ろ姿は、脇から回った本体の端と、
    // 交差する肩ひも（か、首ひもと結んだ腰ひも）
    const len = n("apron_length", 550), W = n("apron_width", 800), wOnly = on("apron_waist"), tie = on("apron_tie") && !wOnly, cross = !wOnly && !tie;
    const xw = Math.max(40 * sc, Math.min(W * PK / 2, fw(hip) + 10 * sc)), sw2 = Math.max(6, n("apron_strap", 30) * 0.9);
    const bh = wOnly ? 0 : Math.min(n("apron_bib", 270), SY - 30 * sc), xt = wOnly ? xw : Math.min(n("apron_bib_width", 260) * PK / 2, xw - 10);
    const off = Math.max(sw2 / 2, xt - sw2 / 2);
    const sx = (nw - 8 + sw / 2) / 2, sy = (NY + SY) / 2;
    const strap = (x0, y0, x1, y1) => D([[x0 - sw2 / 2, y0], [x0 + sw2 / 2, y0], [x1 + sw2 / 2, y1], [x1 - sw2 / 2, y1]]);
    // 後ろの開き（片側）: 正面の幅に縮める。重なるときは 0
    const gap = Math.max(0, Math.min(xw - 12, (waist + 100 - W) / 2 * PK));
    if (!B) {
      if (cross) for (const s of [1, -1]) garm.push(strap(s * off, bh - 4, s * sx, sy));
      if (tie) for (const s of [1, -1]) garm.push(strap(s * off, bh - 4, s * (nw - 2), NY - 4));
      if (wOnly) garm.push(D(mir([[xw, 0], [xw, -len]])));
      else {
        const a = xw - xt, arm = [0, 1, 2, 3, 4].map((k) => { const t = (k * 22.5 * Math.PI) / 180; return [xw - a * Math.cos(t), bh - bh * Math.sin(t)]; });
        garm.push(D(mir(arm.concat([[xw, -len]]))));
      }
      if (wOnly) line.push(D([[-xw, -sw2], [xw, -sw2]], false));
      const pw = Math.min(n("apron_pocket", 300) * PK, 2 * xw - 30), pd = Math.min(200, Math.round(0.6 * n("apron_pocket", 300) / 5) * 5) * PK, py = -Math.min(100, Math.round(0.2 * len / 5) * 5);
      if (pos("apron_pocket") && pw > 30) { line.push(pocketD(-pw / 2, py, pw, pd)); if (pw > 150 * PK) line.push(D([[0, py], [0, py - pd]], false)); notes.push("ポケット"); }
    } else {
      // 脇から後ろへ回った本体（左右）。重なるときは 1 枚に見え、中心の少し横に端の線
      if (gap > 0) for (const s of [1, -1]) garm.push(D([[s * gap, 0], [s * xw, 0], [s * xw, -len], [s * gap, -len]]));
      else { garm.push(D(mir([[xw, 0], [xw, -len]]))); line.push(D([[8, 0], [8, -len]], false)); }
      const ex = Math.max(gap, 8);
      if (cross) for (const s of [1, -1]) garm.push(strap(s * sx, sy, -s * ex, 0));
      if (tie) line.push(D([[-(nw - 2), NY - 4], [0, NY - 12], [nw - 2, NY - 4]], false));
      if (!cross) {
        // 結んだ腰ひも: 中心の結び目と、輪 2 つ・垂れ 2 本
        const y0 = wOnly ? -sw2 / 2 : -4, q = Math.min(1, sc);
        if (wOnly) line.push(D([[-xw, -sw2], [xw, -sw2]], false));
        line.push(D([[-ex, y0], [ex, y0]], false));
        for (const s of [1, -1]) { line.push(D([[0, y0], [s * 34 * q, y0 + 16 * q], [s * 38 * q, y0 - 8 * q]])); line.push(D([[0, y0], [s * 14 * q, y0 - 70 * q]], false)); }
      }
    }
    hemY = Math.min(hemY, -len);
    notes.push(`丈 ${(len / 10).toFixed(1)} cm（ウエストから）`, wOnly ? "腰エプロン（ベルトと腰ひも）" : tie ? "首ひもと腰ひも（後ろで結ぶ）" : "肩ひもは後ろで交差（結ぶひもなし）");
  }
  else if (id === "smock") {
    // スモック（仮の決め X-16）: ゴムで絞った衿ぐり（首の付け根の少し外）から、肩の線と腕に沿って袖を描き、
    // 脇の上の端（胸の線 − 下がり）から裾までの台形につなぐ。ラグラン線は衿ぐりの端から脇の上の端へ
    const len = n("below_waist", 250), be = bust + n("bust_ease", 240), ya = 0.45 * bl - Math.round(0.08 * bl / 5) * 5, fall = ya + len;
    const hemC = be + 4 * n("smock_flare", 20);
    const xb = fw(be), xh = Math.min(fw(hemC), xb + fall * Math.tan((35 * Math.PI) / 180));
    const x0 = nw - 8, dxs = sw / 2 - x0, dys = SY - NY, ls = Math.hypot(dxs, dys) || 1;
    // 衿ぐりの端: 首の付け根の横から、ゴムの長さ（首回り × 1.3）の分だけ外
    const gx = Math.min(sw / 2 - 15 * sc, x0 + 0.3 * neck / (2 * Math.PI)), gy = NY + dys * (gx - x0) / dxs, yc = gy - (B ? 8 : 22) * sc;
    const S = n("smock_sleeve", 650), el = on("smock_cuff_elastic"), toTip = Math.hypot(sw / 2 - gx, SY - gy);
    const rem = Math.max(20 * sc, Math.min(armL + 10 * sc, S - toTip)), out = [Math.cos(0.21), Math.sin(0.21)];
    const armW = 60 * sc, cw = el ? armW + 16 * sc : Math.max(armW + 16 * sc, Math.min(n("smock_cuff", 280) * 0.36, armW + 60 * sc));
    const tip = [sw / 2 + 6 * sc, SY + 5 * sc];
    const co = [sw / 2 + armDir[0] * rem + out[0] * 8 * sc, SY + armDir[1] * rem + out[1] * 8 * sc], ci = [co[0] - cw * out[0], co[1] - cw * out[1]];
    // 袖下が脇の上の端より上に来ない（半袖）ように、内側の点は脇の上の端より外・下に
    const cin = [Math.max(ci[0], xb + 4 * sc), Math.min(ci[1], ya - 6 * sc)];
    const half = [[0, yc], [0.6 * gx, yc + 0.35 * (gy - yc)], [gx, gy], tip, co, cin, [xb, ya], [xh, -len]];
    garm.push(D(mir(half)));
    for (const s of [1, -1]) {
      line.push(D([[s * gx, gy], [s * xb, ya]], false));
      line.push(wave(s * 0.15 * gx, yc - 5 * sc, s * gx, gy - 6 * sc));
      if (el) { const u = 14 * sc; line.push(wave(s * (co[0] - armDir[0] * u), co[1] - armDir[1] * u, s * (cin[0] - armDir[0] * u), cin[1] - armDir[1] * u)); }
    }
    if (!B && pos("smock_pocket")) {
      const pw0 = n("smock_pocket", 140), pw = Math.min(pw0 * PK, xb - 24), pd = Math.round(1.1 * pw0 / 5) * 5 * PK, py = -Math.round(0.15 * len / 5) * 5, px = Math.max(pw / 2 + 8, 0.5 * xb);
      if (pw > 20) { for (const s of [1, -1]) line.push(pocketD(s * px - pw / 2, py, pw, pd)); notes.push("ポケット"); }
    }
    hemY = Math.min(hemY, -len);
    notes.push(`丈 ${(len / 10).toFixed(1)} cm（ウエストから）`, `裾まわり ${(hemC / 10).toFixed(0)} cm`, "ラグラン袖・衿ぐりゴム（ひも・ボタンなし）", el ? "袖口ゴム" : "袖口は三つ折り");
  }
  else if (id === "leggings") {
    // レギンス・スパッツ（仮の決め Y-16）: 体に沿うので、人台の脚の線のすぐ外をなぞる。裾は「丈」の高さ
    const len = Math.min(n("leggings_length", 900), WH - 10 * sc), g = 3 * sc, ew = Math.min(n("leggings_elastic", 25), 40);
    const outerB = [[fw(waist), 0], [fw(hip), -hd], [fw(hip) * 0.92, crotch], [fw(hip) * 0.55, -0.55 * WH], [fw(hip) * 0.42, -WH]];
    const innerB = [[10 * sc, crotch - 20 * sc], [16 * sc, -0.55 * WH], [12 * sc, -WH]];
    const xi = (y) => Math.max(2, xAt(innerB, y) - g);
    const leg = [[0, 0], ...outerB.filter((q) => q[1] > -len).map(([x, y]) => [x + g, y]), [xAt(outerB, -len) + g, -len], [xi(-len), -len], ...innerB.filter((q) => q[1] > -len).reverse().map(([x, y]) => [Math.max(2, x - g), y])];
    for (const s of [1, -1]) garm.push(D(leg.map(([x, y]) => [s * x, y])));
    hemY = -len;
    line.push(wave(-fw(waist) - g, -ew, fw(waist) + g, -ew));
    // 裾の折り返しのステッチ（裾の 2 cm 上）と、前中心・後ろ中心の縫い目（ウエストから股まで）
    const ys = -len + Math.min(20, (len + crotch) / 2);
    for (const s of [1, -1]) line.push(D([[s * xi(ys), ys], [s * (xAt(outerB, ys) + g), ys]], false));
    line.push(D([[0, -ew], [0, crotch - 20 * sc]], false));
    notes.push(`丈 ${(n("leggings_length", 900) / 10).toFixed(1)} cm（ウエストから）`, "よく伸びるニット・体に沿う脚", "ゴムのウエスト（ひもなし）", "脇の縫い目なし");
  }
  else if (id === "bloomers") {
    // かぼちゃパンツ（仮の決め BL-16）: ウエストから、ヒップの高さでふくらんで、股の少し下（股下の分）の裾でしぼむ。目安の形
    const ins = n("bloomers_inseam", 40), g = 4 * sc, ew = Math.min(n("bloomers_elastic", 15), 30);
    const yH = Math.max(crotch - ins, -WH + 20 * sc), split = yH < crotch - 20 * sc;
    const outerB = [[fw(waist), 0], [fw(hip), -hd], [fw(hip) * 0.92, crotch], [fw(hip) * 0.55, -0.55 * WH], [fw(hip) * 0.42, -WH]];
    const innerB = [[10 * sc, crotch - 20 * sc], [16 * sc, -0.55 * WH], [12 * sc, -WH]];
    const puff = Math.max(fw(hip) + g, Math.min(fw(hip + n("bloomers_ease", 235)), fw(hip) * 1.4));
    const xo = xAt(outerB, yH) + g, xi = split ? Math.max(2, xAt(innerB, yH) - g) : 0;
    const leg = [[0, 0], [fw(waist) + g, 0], [puff, 0.4 * yH], [puff, 0.8 * yH], [xo, yH], [xi, yH], [0, split ? crotch : yH]];
    for (const s of [1, -1]) garm.push(D(leg.map(([x, y]) => [s * x, y])));
    hemY = yH;
    line.push(wave(-fw(waist) - g, -ew, fw(waist) + g, -ew));
    // 裾のゴム（裾の少し上）と、前中心・後ろ中心の縫い目（ウエストから股まで）
    const ys = yH + Math.min(12 * sc, -yH / 4);
    for (const s of [1, -1]) line.push(wave(s * xi, ys, s * (xo + (puff - xo) * 0.12), ys));
    line.push(D([[0, -ew], [0, Math.max(crotch, yH)]], false));
    notes.push(`仕上がりのヒップ ${((n("hip", 470) + n("bloomers_ease", 235)) / 10).toFixed(1)} cm`, `脇の丈 ${((n("crotch_depth", 155) + n("bloomers_rise", 50) + ins) / 10).toFixed(1)} cm`, "ウエストと裾にゴム（ひも・スナップなし）", "脇の縫い目なし");
  }
  else if (id === "stai") {
    // スタイ（仮の決め ST-16）: 首のつけ根から胸へ下がる丸い形。後ろ姿は、首の後ろで重ねた帯と面ファスナー。目安の形
    const L = n("stai_length", 140), st = Math.min(n("stai_strap", 45), 60) * 0.8;
    const hw = Math.max(nw + st * 0.6, Math.min(n("stai_width", 240) / 2 * 0.85, fw(bust) * 1.1));
    const y0 = NY - (neck / 5 + 10);
    if (B) {
      garm.push(D(mir([[0, NY + 2], [nw - 2, NY + 4], [nw + st * 0.9, NY - 8], [nw + st * 0.5, NY - st * 0.9], [0, NY - st]])));
      const q = 9 * (st / 36);
      line.push(D([[-q, NY - st / 2 + q + 1], [q, NY - st / 2 + q + 1], [q, NY - st / 2 - q + 1], [-q, NY - st / 2 - q + 1]]));
      line.push(D([[q + 4, NY + 2], [q + 4, NY - st]], false));
      hemY = NY - st;
    } else {
      garm.push(D(mir([[0, y0], [nw * 0.5, y0 + (NY - y0) * 0.1], [nw * 0.85, y0 + (NY - y0) * 0.45], [nw - 2, NY], [Math.min(nw + st, hw), NY - 8], [hw, y0 - 0.3 * L], [hw * 0.97, y0 - 0.58 * L], [hw * 0.75, y0 - 0.86 * L], [hw * 0.38, y0 - 0.98 * L], [0, y0 - L]])));
      // 端のステッチ（下の丸みに沿って）
      line.push(D(mir([[hw - 5, y0 - 0.32 * L], [hw * 0.97 - 5, y0 - 0.57 * L], [hw * 0.75 - 4, y0 - 0.84 * L + 2], [hw * 0.38 - 2, y0 - 0.98 * L + 5], [0, y0 - L + 5]]), false));
      hemY = y0 - L;
    }
    notes.push(`留めた衿ぐり ${((n("neck", 250) + n("stai_ease", 40)) / 10).toFixed(1)} cm`, `丈 ${(L / 10).toFixed(1)} cm・幅 ${(n("stai_width", 240) / 10).toFixed(1)} cm`, "首の後ろを面ファスナーで留める", "ひも・スナップなし");
  }
  else if (id === "hat") {
    // 帽子（仮の決め Z-16）: 人台の頭にかぶせる。かぶり口は頭のてっぺんから「サイドの高さ」下、つばは傾きの向きへ
    const hh = Math.min(n("hat_height", 85), 1.5 * hry), top = hc[1] + hry + 4, yh = top - hh;
    const k = Math.min(1, Math.abs(yh - hc[1]) / hry), xw = hrx * Math.sqrt(1 - k * k) + 4;
    const ln = n("head", 560) + n("hat_ease", 15), tw = xw * Math.max(0.7, (ln - n("hat_taper", 60)) / ln);
    const bw = n("hat_brim", 60), al = n("hat_slope", 50) * Math.PI / 180;
    const tip = [xw + bw * Math.cos(al), yh - bw * Math.sin(al)];
    garm.push(D(mir([[tw, top], [xw, yh], tip])));
    line.push(D([[-xw, yh], [xw, yh]], false));
    // つばのステッチ（幅のまん中）
    line.push(D([[-(xw + tip[0]) / 2, (yh + tip[1]) / 2], [(xw + tip[0]) / 2, (yh + tip[1]) / 2]], false));
    notes.push(`かぶり口 ${(ln / 10).toFixed(1)} cm`, `サイドの高さ ${(n("hat_height", 85) / 10).toFixed(1)} cm`, `つばの幅 ${(bw / 10).toFixed(1)} cm・傾き ${n("hat_slope", 50).toFixed(0)}°`, "裏つき・あごひもなし");
  }
  else if (id === "tulip") {
    // チューリップハット（仮の決め TH-16）: 人台の頭にかぶせる。丸いクラウン（かぶり口は頭のてっぺんから クラウンの深さ × 0.7 下）と、
    // 傾きの向きへ下がるつば。はぎ目を 2 本（6 枚はぎの、正面に見える分）
    const cr = n("tulip_crown", 160), top = hc[1] + hry + 4, hh = Math.min(0.7 * cr, 1.5 * hry), yh = top - hh;
    const k = Math.min(1, Math.abs(yh - hc[1]) / hry), xw = hrx * Math.sqrt(1 - k * k) + 4;
    const ln = n("head", 560) + n("tulip_ease", 15), bw = n("tulip_brim", 60), al = n("tulip_slope", 60) * Math.PI / 180;
    const tip = [xw + bw * Math.cos(al), yh - bw * Math.sin(al)];
    const dome = [0, 15, 30, 45, 60, 75, 90].map((a) => [xw * Math.sin(a * Math.PI / 180), yh + hh * Math.cos(a * Math.PI / 180)]);
    garm.push(D(mir([...dome, tip])));
    line.push(D([[-xw, yh], [xw, yh]], false));
    for (const sg of [1, -1]) line.push(D([[0, top], [sg * 0.22 * xw, yh + 0.72 * hh], [sg * 0.4 * xw, yh + 0.3 * hh], [sg * 0.45 * xw, yh], [sg * 0.45 * tip[0], tip[1]]], false));
    notes.push(`かぶり口 ${(ln / 10).toFixed(1)} cm`, `クラウンの深さ ${(cr / 10).toFixed(1)} cm`, `つばの幅 ${(bw / 10).toFixed(1)} cm・傾き ${n("tulip_slope", 60).toFixed(0)}°`, "6 枚はぎ・裏つき・あごひもなし");
  }
  else if (id === "babyhat") {
    // ベビーの帽子（仮の決め BH-16）: チューリップハットと同じ描き方で、人台（ベビーの体つき）の頭にかぶせる。
    // かぶり口の高さは、丸み（かぶり口 ÷ 4 まで）を球の高さ（× 2 ÷ π）に直し、まっすぐな部分をそのまま足す。はぎ目を 2 本
    const cr = n("bhat_crown", 125), ln = n("head", 470) + n("bhat_ease", 15), dm = Math.min(cr, ln / 4);
    const top = hc[1] + hry + 4, hh = Math.min(dm * 2 / Math.PI + (cr - dm), 1.5 * hry), yh = top - hh;
    const k = Math.min(1, Math.abs(yh - hc[1]) / hry), xw = hrx * Math.sqrt(1 - k * k) + 4;
    const bw = n("bhat_brim", 40), al = n("bhat_slope", 60) * Math.PI / 180;
    const tip = [xw + bw * Math.cos(al), yh - bw * Math.sin(al)];
    const dome = [0, 15, 30, 45, 60, 75, 90].map((a) => [xw * Math.sin(a * Math.PI / 180), yh + hh * Math.cos(a * Math.PI / 180)]);
    garm.push(D(mir([...dome, tip])));
    line.push(D([[-xw, yh], [xw, yh]], false));
    for (const sg of [1, -1]) line.push(D([[0, top], [sg * 0.22 * xw, yh + 0.72 * hh], [sg * 0.4 * xw, yh + 0.3 * hh], [sg * 0.45 * xw, yh], [sg * 0.45 * tip[0], tip[1]]], false));
    notes.push(`かぶり口 ${(ln / 10).toFixed(1)} cm`, `クラウンの深さ ${(cr / 10).toFixed(1)} cm`, `つばの幅 ${(bw / 10).toFixed(1)} cm・傾き ${n("bhat_slope", 60).toFixed(0)}°`, "6 枚はぎ・裏つき", "あごひも・留め具なし");
  }
  else if (id === "babyvest") {
    // ベビーベスト（仮の決め BV-16）: 肩の線に沿って衿ぐりの点と肩先を置き、胸の線の脇から裾へ少し広がる。
    // 袖ぐりは、肩先から内へえぐって描く（正面の幅では、身幅と肩幅がほぼ同じになるため）。前は、中心で突き合わせた前端（線）と、丸い裾の角。目安の形
    const len = n("bvest_below", 95), be = bust + n("bvest_ease", 120), ya = bl - n("bvest_armhole", 130);
    const xb = fw(be), xh = xb + 0.8 * n("bvest_flare", 10);
    const x0 = nw - 8, dxs = sw / 2 - x0, dys = SY - NY;
    const gx = Math.min(sw / 2 - 15, x0 + 8), gy = NY + dys * (gx - x0) / dxs;
    const ex = sw / 2 + 4, ey = SY + dys * 4 / dxs;
    const nh = 0.05 * bust + 35, yc = B ? bl : Math.min(gy - 8, bl - (nh + 15 - nh / 3)), dn = gy - yc;
    const rr = B ? 0 : Math.min(n("bvest_round", 30), xh - 10, yc + len - 10);
    const half = [[0, yc], [0.5 * gx, yc + 0.134 * dn], [0.866 * gx, yc + 0.5 * dn], [gx, gy], [ex, ey], [ex - 9, ya + 0.45 * (ey - ya)], [ex - 9 + 0.4 * (xb - ex + 9), ya + 0.1 * (ey - ya)], [xb, ya], [xh, -len]];
    if (rr > 0) half.push([rr, -len], [0.29 * rr, -len + 0.29 * rr], [0, -len + rr]);
    garm.push(D(mir(half)));
    if (!B) line.push(D([[0, yc], [0, -len + rr]], false));
    hemY = Math.min(hemY, -len);
    notes.push(`仕上がりの胸囲 ${(be / 10).toFixed(1)} cm`, `着丈 ${((bl + len) / 10).toFixed(1)} cm`, "袖なし・前あき（留めずに羽織る）", "裏つき・ボタンやひもなし");
  }
  if (B) notes.unshift("後ろ姿");
  return { body, garm, line, notes, hemY, bounds: { x: Math.max(sw / 2 + 200 * sc, fw(hip) + 120 * sc, 260), top: hc[1] + hry + 15 * sc, bottom: WH + 20 } };
}
// 子どもの号を選んでいるときの身長（mm）
// 号の行。自分の寸法は、号の欄から寸法を直して自分の寸法になったときの元の号（仮の決め S-13）。
// 採寸プロフィールや開いたファイルの自分の寸法は元の号がないので、大人として扱う
// 自分の寸法に近い号（仮の決め S-16）: 今の表（元の号の表、なければ婦人）で、体の主な寸法の差の和がいちばん小さい行
const HINT_KEYS = ["bust", "waist", "hip", "shoulder_width"];
function nearestSize(g, cur) {
  // 帽子（仮の決め Z-12）は頭まわりの表で、頭まわりだけを比べる
  const t = (sizeRow(g.id) || {}).table || (g.default_size ? (g.sizes[0] || {}).table : "w"), rows = g.sizes.filter((r) => r.table === t);
  if (!rows.length) return null;
  // スタイ（仮の決め ST-12）は首回りだけを比べる
  const keys = (g.id === "hat" || g.id === "tulip" || g.id === "babyhat" ? ["head"] : g.id === "stai" ? ["neck"] : HINT_KEYS).filter((k) => rows.every((r) => Number.isFinite(r.values[k])) && Number.isFinite(cur[k]));
  if (!keys.length) return null;
  let best = rows[0], bd = Infinity;
  for (const r of rows) { const d = keys.reduce((a, k) => a + Math.abs(cur[k] - r.values[k]), 0); if (d < bd) { bd = d; best = r; } }
  return { row: best, diffs: keys.map((k) => [k, cur[k] - best.values[k]]) };
}
function sizeHint() {
  const el = $("sizehint"); if (!el) return;
  const g = G(), cur = state.values[g.id] || {};
  const n = (state.size || {})[g.id] === "custom" && (g.sizes || []).length ? nearestSize(g, cur) : null;
  if (!n) { el.textContent = ""; return; }
  const ja = (k) => ((g.fields.find((f) => f.name === k) || {}).ja || k).replace(/（.*?）/g, "");
  const ds = n.diffs.filter(([, d]) => Math.abs(d) >= 5).sort((a, b) => Math.abs(b[1]) - Math.abs(a[1])).slice(0, 3);
  const c = (mm) => (mm > 0 ? "+" : "−") + (Math.round(Math.abs(mm) / 5) / 2).toFixed(1);
  el.textContent = `いちばん近い号: ${n.row.label}（${ds.length ? ds.map(([k, d]) => `${ja(k)} ${c(d)} cm`).join("・") : "ほぼ同じ"}）`;
}
function sizeRow(id) {
  const g = state.meta.garments.find((x) => x.id === id);
  if (!g || !(g.sizes || []).length) return undefined;
  // 号を選ぶ前は、メタに最初の行があるアイテム（帽子 Z-12・かぼちゃパンツ BL-12）だけ、その行（ほかのアイテムは今までどおり、行なし）
  const s = (state.size || {})[id] || g.default_size;
  const name = s === "custom" ? (state.sizeFrom || {})[id] : s;
  return g.sizes.find((r) => r.name === name);
}
function figHeight(id) {
  const row = sizeRow(id);
  return row && kidTable(row.table) ? Number(row.name) * 10 : undefined;
}
// opt.suf: title/desc の id の接尾辞（1 ページに 2 枚置くとき）、opt.pal: 単体の HTML 用の固定色 { ink, mute, fill }
// 型紙で前のパッチポケットの付け位置が決まらなかったか（前あきのステッチに重なる）
const flyPocketClash = () => !!(state.draft && (state.draft.warnings || []).some((w) => /前あきのステッチ/.test(w.reason || "")));
function silhouetteSvg(id, v, ja, back, opt = {}) {
  const s = silhouette(id, v, figHeight(id), back, flyPocketClash()), b = s.bounds, W = 2 * b.x, H = b.top + b.bottom;
  const suf = opt.suf || "", pal = opt.pal || { ink: "var(--ink)", mute: "var(--mute)", fill: "color-mix(in srgb, var(--blue) 22%, transparent)" };
  const desc = `${ja}の${back ? "後ろ" : "正面"}のシルエット（目安）。${s.notes.join("、")}`;
  return `<svg class="sil" role="img" aria-labelledby="silt${suf} sild${suf}" viewBox="${(-b.x).toFixed(0)} ${(-b.top).toFixed(0)} ${W.toFixed(0)} ${H.toFixed(0)}"><title id="silt${suf}">仕上がりのイメージ${back ? "（後ろ）" : ""}</title><desc id="sild${suf}">${esc(desc)}</desc>` +
    s.body.map((d) => `<path d="${d}" fill="none" stroke="${pal.mute}" stroke-width="${(W / 400).toFixed(2)}" stroke-dasharray="${(W / 120).toFixed(1)} ${(W / 200).toFixed(1)}"/>`).join("") +
    s.garm.map((d) => `<path class="silg" d="${d}" fill="${pal.fill}" stroke="${pal.ink}" stroke-width="${(W / 250).toFixed(2)}" stroke-linejoin="round"/>`).join("") +
    s.line.map((d) => `<path d="${d}" fill="none" stroke="${pal.ink}" stroke-width="${(W / 300).toFixed(2)}"/>`).join("") + `</svg>`;
}
// 仕上がり寸法（目安）: 描いた仕上がり線から測る（点の編集も入る）。V-06
// 高さ y の水平線と仕上がり線の交点の幅 × 裁つ枚数（わ裁ちは 2）。前は前中心（x = 0）より外、シャツの後ろのタックはたたんだ幅
function finishedSizes(id, geo, v) {
  const by = (n) => geo.parts.find((p) => p.name === n);
  const stp = (p) => p.paths.filter((q) => q.role === "Stitch");
  const mult = (p) => (p.cutn && p.cutn[2] ? 2 : (p.cutn || [1])[0]);
  // p.stitch は仕上がり線を細かく取った閉じた輪郭、p.paths は製図の点
  const chord = (p, y, lo = -Infinity) => {
    const xs = [], q = p.stitch || [];
    for (let i = 0; i < q.length; i++) {
      const a = q[i], b = q[(i + 1) % q.length];
      if ((a[1] - y) * (b[1] - y) <= 0 && a[1] !== b[1]) xs.push(Math.max(lo, a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0])));
    }
    return xs.length < 2 ? 0 : Math.max(...xs) - Math.min(...xs);
  };
  const ys = (p) => (p.stitch || []).map((a) => a[1]);
  // 縦の線 x と輪郭の交点の上端 − 下端（丈、V-10）
  const vchord = (p, x) => {
    const ys2 = [], q = p.stitch || [];
    for (let i = 0; i < q.length; i++) {
      const a = q[i], b = q[(i + 1) % q.length];
      if ((a[0] - x) * (b[0] - x) <= 0 && a[0] !== b[0]) ys2.push(a[1] + ((x - a[0]) / (b[0] - a[0])) * (b[1] - a[1]));
    }
    return ys2.length < 2 ? 0 : Math.max(...ys2) - Math.min(...ys2);
  };
  const xmin = (p) => Math.min(...(p.stitch || []).map((a) => a[0])), xmax = (p) => Math.max(...(p.stitch || []).map((a) => a[0]));
  // 裾線: いちばん下の辺（両端が下端から 2 cm 以内で横向き）の長さの和
  const hemLen = (p) => {
    const y0 = Math.min(...ys(p));
    return p.curves.flatMap((c) => c.segs).filter((g) => { const a = g.pts[0], b = g.pts[g.pts.length - 1]; return a[1] < y0 + 20 && b[1] < y0 + 20 && Math.abs(b[0] - a[0]) > Math.abs(b[1] - a[1]); }).reduce((t, g) => t + g.len, 0);
  };
  // 線 0 の最初の辺が裾（フレア・ワンピースのスカート）。縫い代の値では選ばない（線ごとに変えられる）
  const hem0 = (p) => (p.curves[0] && p.curves[0].segs[0] ? p.curves[0].segs[0].len : 0);
  const out = [];
  const row = (label, fin, body, note) => { if (fin > 0 && isFinite(fin)) out.push({ label, finished: fin, body: body || null, ease: body ? fin - body : null, note: note || "" }); };
  if (id === "tight" || id === "aline") {
    const f = by("FrontSkirt"), b = by("BackSkirt");
    if (f && b) {
      // ヨークの深さは腰丈 − 3 cm までなので、ヒップの線はいつも下のスカート（裾が y = 0）にある
      { const y = v.length - v.hip_depth; row("ヒップ", 2 * (chord(f, y, 0) + chord(b, y)), v.hip, "腰丈の高さ"); }
      if (!v.slit_length && !v.wrap_overlap) row("裾回り", 2 * (hemLen(f) + hemLen(b)), null, "裾線の長さ");
      const fy = by("FrontYoke");
      row("スカート丈", vchord(f, 0.3) + (fy ? vchord(fy, 0.3) : 0), null, fy ? "前中心（ヨークを含む）" : "前中心");
    }
  } else if (id === "wrap") {
    // 巻きスカート（仮の決め A-11）: 着たとき（前中心どうしを合わせたとき）のウエスト・ヒップ・裾回りと、前の重なり・丈・ひも
    const f = by("WrapFront"), b = by("WrapBack"), fit = (state.draft && state.draft.fit) || {};
    if (f && b) {
      const y = v.length - v.hip_depth, ov = 2 * -xmin(f);
      row("ウエスト", fit.closed_waist, null, "前中心を合わせて着たとき（ベルトの前中心の合印の間。ウエスト + ゆとり）");
      row("ヒップ", 2 * chord(f, y, 0) + chord(b, y), v.hip, "腰丈の高さ（前中心を合わせて着たとき）");
      row("裾回り", 2 * (hem0(f) + (fit.wrap_round_hem || 0)) + hem0(b) - ov, null, "前中心を合わせて着たとき（重なりを除く）");
      row("前の重なり", ov, null, "上前と下前が重なる幅（前中心から左右へ半分ずつ）");
      row("スカート丈", vchord(f, 0.3), null, "前中心");
      if (fit.wrap_round_arc != null) row("前端の裾の丸み", v.wrap_round, null, "丸みの半径（前端と裾の角）");
      if (fit.tie_long) { row("長いひも", fit.tie_long, null, "下前のベルトの端から。左脇の通し口 → 後ろ → 右脇で結ぶ"); row("短いひも", fit.tie_short, null, "上前のベルトの端から"); }
    }
  } else if (id === "camisole") {
    // キャミソール（仮の決め U-16）: バスト（脇の上端のすぐ下）・ヒップ（ウエストから 背丈 × 0.47 下、裾より上のときだけ）・裾回り（最後の線）・丈・肩ひも
    const f = by("CamiFront"), b = by("CamiBack"), sp = by("CamiStrap"), fit = (state.draft && state.draft.fit) || {};
    if (f && b) {
      const yb = 0.45 * v.back_length, hy = -0.47 * v.back_length, last = (q) => ((q.curves || [])[q.curves.length - 1] || {}).len || 0;
      row("バスト", chord(f, yb - 1) + chord(b, yb - 1), v.bust, "脇の上端（胸の線）の一周");
      if (hy > Math.min(...ys(f)) + 5) row("ヒップ", chord(f, hy) + chord(b, hy), v.hip, "ウエストから 背丈 × 0.47 下の一周");
      row("裾回り", last(f) + last(b), null, "前後の裾の線");
      row("着丈", fit.front_length, null, "前の肩ひもの付け位置から裾まで（前中心の高さで）");
      row("脇丈", fit.side_back, null, "脇の上端から裾まで（前は胸ダーツを縫ったあと）");
    }
    // 長さを変える金具（仮の決め U-23）: 着たときの基準の長さ（前の上端から後ろの上端まで）と、型紙の帯の長さ
    if (sp && fit.adjuster_size != null) { row("肩ひもの長さ", fit.strap_run, null, `着たときの基準（前の上端から後ろの上端まで）。金具で ${(fit.strap_adjust / 10).toFixed(0)} cm まで長く、短くもできる`); row("肩ひもの帯", xmax(sp) - xmin(sp), null, `縫い代は別。リングのループ ${(fit.strap_loop / 10).toFixed(1)} cm を切り取る分を含む`); row("肩ひもの幅", (Math.max(...ys(sp)) - Math.min(...ys(sp))) / 2, null, `二つ折りの仕上がり（金具は内側の幅 ${Math.round(fit.adjuster_size)} mm）`); }
    else if (sp) { row("肩ひもの長さ", xmax(sp) - xmin(sp), null, "縫い代は別。着て合わせる余分 3 cm を含む"); row("肩ひもの幅", (Math.max(...ys(sp)) - Math.min(...ys(sp))) / 2, null, "二つ折りの仕上がり"); }
  } else if (id === "french") {
    // フレンチスリーブのトップス（仮の決め F-15）: バスト（袖ぐりの底のすぐ下）・ヒップ（腰の線が裾より上のときだけ）・裾回り・着丈・裄丈・袖口・衿ぐり
    const f = by("FrenchFront"), b = by("FrenchBack"), fit = (state.draft && state.draft.fit) || {};
    if (f && b) {
      const ya = 0.45 * v.back_length - (v.french_drop || 0), hy = -0.47 * v.back_length, last = (q) => ((q.curves || [])[q.curves.length - 1] || {}).len || 0;
      row("バスト", chord(f, ya - 1) + chord(b, ya - 1), v.bust, "袖ぐりの底のすぐ下の一周");
      if (fit.hip_round > 0) row("ヒップ", chord(f, hy) + chord(b, hy), v.hip, "ウエストから 背丈 × 0.47 下の一周");
      row("裾回り", last(f) + last(b), null, "前後の裾の線");
      row("着丈", fit.back_neck_length, null, "後ろ中心の衿ぐりから裾まで（首の付け根からは " + ((fit.nape_length || 0) / 10).toFixed(1) + " cm）");
      row("裄丈", fit.sleeve_reach, null, "後ろ中心から肩の線に沿って袖口まで");
      row("肩の縫い目", fit.shoulder_seam, null, "首の横から袖口まで");
      row("袖口の一周", fit.armhole_round, null, "腕を通す輪（前 + 後ろの袖口の線）");
      row("衿ぐりの一周", (fit.neck_front || 0) + (fit.neck_back || 0), null, "前 + 後ろの衿ぐり");
      row("頭を通す開き", fit.head_opening, null, (fit.back_slit != null ? "衿ぐりの一周 + 後ろあき × 2。" : "衿ぐりの一周。") + "頭まわり + 2 cm（" + ((fit.head_need || 0) / 10).toFixed(1) + " cm）以上");
      if (fit.back_slit != null) row("後ろあき", fit.back_slit, null, "後ろ中心の衿ぐりからあき止まりまで");
    }
  } else if (id === "smock") {
    // スモック（仮の決め X-15）: バスト（脇の上の端のすぐ下）・ヒップ（腰の線が裾より上のときだけ）・裾回り・着丈・袖丈・袖幅・袖口・衿ぐり・ゴム
    const f = by("SmockFront"), b = by("SmockBack"), sl = by("SmockSleeve"), fit = (state.draft && state.draft.fit) || {};
    if (f && b && sl) {
      const ya = 0.45 * v.back_length - Math.round(0.08 * v.back_length / 5) * 5, hy = -0.47 * v.back_length, L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      row("バスト", chord(f, ya - 1) + chord(b, ya - 1), v.bust, "脇の上の端のすぐ下の一周");
      if (fit.hip_round > 0) row("ヒップ", chord(f, hy) + chord(b, hy), v.hip, "ウエストから 背丈 × 0.47 下の一周");
      row("裾回り", L(f, 5) + L(b, 5), null, "前後の裾の線");
      row("着丈", fit.smock_back, null, "後ろ中心の衿ぐりから裾まで");
      row("袖丈", fit.smock_sleeve, null, "衿ぐりから袖口まで（袖のまん中で）");
      row("袖幅", fit.sleeve_width, null, "脇の上の端の高さの一周");
      row("袖口の一周", L(sl, 5), null, fit.cuff_elastic != null ? "絞る前。ゴムの目安は長袖の手首で " + cm1(fit.cuff_elastic) + " cm" : "ゴムなし（三つ折り）");
      row("衿ぐりの一周", L(f, 2) + L(b, 2) + 2 * L(sl, 2), null, "平らに伸ばした長さ（前 + 後ろ + 袖の上の辺 × 2）。頭まわり + 2 cm（" + cm1(fit.head_need || 0) + " cm）以上");
      row("衿ぐりのゴム", fit.neck_elastic, null, "目安（首回り × 1.3）。首に当てて、きつくない長さに");
      row("衿ぐりのバイアステープ", fit.neck_tape, null, "両折り 18 mm 幅。衿ぐりの一周 + 重ねる分 3 cm");
      if (fit.smock_pocket) { row("ポケットの幅", fit.smock_pocket[0], null, "前の左右に 1 枚ずつ"); row("ポケットの深さ", fit.smock_pocket[1], null, "口の折り返し 3 cm は別"); }
    }
  } else if (id === "leggings") {
    // レギンス・スパッツ（仮の決め Y-15）: 体より小さく作るので、体の寸法は並べない（ゆとりの色分けをしない）
    const lg = by("LeggingsLeg"), fit = (state.draft && state.draft.fit) || {};
    if (lg) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      row("ヒップ", fit.hip_round, null, "仕上がり（伸ばす前）。体のヒップ " + cm1(v.hip) + " cm × " + (v.leggings_fit || 0.9).toFixed(2));
      row("太もも（片脚）", fit.leggings_thigh, null, "股の高さの一周（伸ばす前）");
      if (fit.leggings_knee > 0) row("膝（片脚）", fit.leggings_knee, null, "股から 股下 × 0.45 下の一周（伸ばす前）");
      row("裾の一周（片脚）", L(lg, 5), null, v.leggings_hem > 0 ? "欄の値（伸ばす前）" : "脚の形を丈の高さで切った所（伸ばす前）");
      row("丈", fit.leggings_length, null, "ウエストから裾まで（脇の位置で）");
      row("股下", fit.inseam, null, "股下の縫い目の長さ（股から裾まで）");
      row("股ぐり（前）", fit.crotch_front, null, "前中心のウエストから股まで");
      row("股ぐり（後ろ）", fit.crotch_back, null, "後ろ中心のウエストから股まで");
      row("ウエストの上の辺", 2 * L(lg, 2), null, "左右 2 枚を縫い合わせた一周（伸ばす前。ゴムで縮める）");
      row("ウエストのゴム", fit.waist_elastic, null, "目安（ウエスト × 0.9）。重ねる分は別。おなかに当てて、きつくない長さに");
    }
  } else if (id === "bloomers") {
    // かぼちゃパンツ（仮の決め BL-15）: ヒップは体と並べる（ゆとり）。ほかは仕上がりだけ
    const bl = by("BloomersLeg"), fit = (state.draft && state.draft.fit) || {};
    if (bl) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      row("ヒップ", fit.hip_round, v.hip, "仕上がり（ゴムで縮める前。おむつの分とふくらみを含む）");
      row("ウエストの上の辺", 2 * L(bl, 2), null, "左右 2 枚を縫い合わせた一周（ゴムで縮める前）");
      row("ウエストのゴム", fit.waist_elastic, null, "目安（ウエスト × 0.9）。重ねる分は別。おなかに当てて、きつくない長さに");
      row("脇の丈", fit.bloomers_side, null, "ウエストの線から裾まで（脇の位置で。股上 + 足す量 + 股下）");
      row("股ぐり（前 + 後ろ）", L(bl, 3) + L(bl, 1), null, "前のウエストから股を通って後ろのウエストまで");
      row("裾の一周（片脚）", L(bl, 5), null, "ゴムで縮める前");
      row("裾のゴム（片脚）", fit.bloomers_leg_elastic, null, "目安（ヒップ × 0.55 + 1.5 cm）。重ねる分は別。太ももに巻いて、きつくない長さに");
    }
  } else if (id === "babyvest") {
    // ベビーベスト（仮の決め BV-15）: 胸囲は体の胸囲と並べる（ゆとり）。ほかは仕上がりだけ
    const bk = by("BabyVestBack"), fr = by("BabyVestFront"), fit = (state.draft && state.draft.fit) || {};
    if (bk && fr) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      // 胸の線（袖ぐりの下の端）のすぐ下で測る: 後ろ + 前 2 枚
      const y = (fit.bvest_length || 0) - (v.bvest_armhole || 0) - 0.1;
      row("胸囲", chord(bk, y) + 2 * chord(fr, y), v.bust, "胸の線で（後ろ + 前 2 枚。前中心で突き合わせたとき）");
      row("着丈", vchord(bk, (xmin(bk) + xmax(bk)) / 2), null, "後ろ中心で、衿ぐりから裾まで");
      row("肩幅", fit.bvest_shoulder, null, "左右の肩先の間");
      row("肩の縫い目", L(bk, 3), null, "衿ぐりから肩先まで");
      row("袖ぐりの一周", L(bk, 2) + L(fr, 2), null, "後ろ + 前");
      row("衿ぐりの一周", L(bk, 4) + 2 * L(fr, 4), null, "後ろ + 前 2 枚（前中心で突き合わせたとき）");
      row("脇の長さ", L(bk, 1), null, "袖ぐりの下から裾まで");
      row("裾の一周", L(bk, 0) + 2 * (L(fr, 0) + L(fr, 6)), null, "後ろ + 前 2 枚（角の丸みを含む）");
    }
  } else if (id === "stai") {
    // スタイ（仮の決め ST-15）: 衿ぐりは首回りと並べる（ゆとり）。ほかは仕上がりだけ
    const sp = by("Stai"), fit = (state.draft && state.draft.fit) || {};
    if (sp) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      row("衿ぐり（留めたとき）", L(sp, 2) - 2 * (fit.stai_tab_extra || 0), v.neck, "面ファスナーの中心どうしを重ねて留めたときの一周。首との間に大人の指が 2 本入るのが目安");
      row("衿ぐりの円の直径", fit.stai_neck_dia, null, "平らに置いたとき");
      row("幅", fit.stai_wid, null, "いちばん広い所");
      row("高さ", fit.stai_hgt, null, "帯の先から下の端まで（平らに置いたとき）");
      row("丈", fit.stai_length, null, "衿ぐりの前中心から下の端まで");
      row("首に回る帯の幅", fit.stai_strap, null, "面ファスナー（" + cm1(fit.stai_tape || 25) + " cm 角）を付ける所");
    }
  } else if (id === "hat") {
    // 帽子（仮の決め Z-15）: かぶり口は頭まわりと並べる（ゆとり）。ほかは仕上がりだけ
    const tp = by("HatTop"), sd = by("HatSide"), br = by("HatBrim"), fit = (state.draft && state.draft.fit) || {};
    if (tp && sd && br) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0;
      row("かぶり口（頭まわりの線）", 2 * L(sd, 0), v.head, "サイドの下の辺の一周（2 枚分）");
      row("トップの一周", L(tp, 0) + L(tp, 1), null, "サイドの上の辺と縫い合わせる");
      row("トップの縦", fit.hat_top_len, null, "前から後ろまで");
      row("トップの横", fit.hat_top_wid, null, "左から右まで（縦 × 0.88）");
      row("サイドの高さ", L(sd, 1), null, "頭まわりの線からトップまで（布に沿って）");
      row("つばの幅", L(br, 1), null, "頭まわりの線からつばの先まで");
      row("つばの外側の一周", 2 * L(br, 0), null, "ブリムの外側の辺（2 枚分）");
      row("かぶりの深さ", fit.hat_depth, null, "目安（サイドの高さ + トップの横の半分）");
      row("つばの先から先まで", fit.hat_span, null, "目安（かぶったときの横幅）");
    }
  } else if (id === "tulip") {
    // チューリップハット（仮の決め TH-15）: かぶり口は頭まわりと並べる（ゆとり）。ほかは仕上がりだけ
    const pn = by("TulipPanel"), fit = (state.draft && state.draft.fit) || {};
    if (pn) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, np = fit.tulip_panels || 6;
      row("かぶり口（頭まわりの線）", fit.head_line, v.head, `パネルの、頭まわりの線での幅（${np} 枚分）`);
      row("パネルの幅", fit.tulip_panel, null, `頭まわりの線で（かぶり口 ÷ ${np}）`);
      row("クラウンの深さ", fit.tulip_crown, null, "てっぺんから頭まわりの線まで（パネルのまん中で、布に沿って）");
      row("つばの幅", fit.tulip_brim, null, "頭まわりの線から裾まで（パネルのまん中で）");
      row("はぎ目の長さ", L(pn, 1), null, "てっぺんから裾の角まで（となりのパネルと縫い合わせる）");
      row("裾の一周", np * L(pn, 0), null, `パネルの裾（${np} 枚分）`);
      row("つばの先から先まで", fit.tulip_span, null, "目安（かぶったときの横幅）");
      row("つばの下がり", fit.tulip_drop, null, "目安（かぶり口から裾まで、まっすぐ下へ）");
    }
  } else if (id === "babyhat") {
    // ベビーの帽子（仮の決め BH-15）: かぶり口は頭まわりと並べる（ゆとり）。ほかは仕上がりだけ
    const pn = by("BabyHatPanel"), fit = (state.draft && state.draft.fit) || {};
    if (pn) {
      const L = (q, i) => ((q.curves || [])[i] || {}).len || 0, np = fit.bhat_panels || 6;
      row("かぶり口（頭まわりの線）", fit.head_line, v.head, `パネルの、頭まわりの線での幅（${np} 枚分）`);
      row("パネルの幅", fit.bhat_panel, null, `頭まわりの線で（かぶり口 ÷ ${np}）`);
      row("クラウンの深さ", fit.bhat_crown, null, "てっぺんから頭まわりの線まで（パネルのまん中で、布に沿って）");
      row("つばの幅", fit.bhat_brim, null, "頭まわりの線から裾まで（パネルのまん中で）");
      row("はぎ目の長さ", L(pn, 1), null, "てっぺんから裾の角まで（となりのパネルと縫い合わせる）");
      row("裾の一周", np * L(pn, 0), null, `パネルの裾（${np} 枚分）`);
      row("つばの先から先まで", fit.bhat_span, null, "目安（かぶったときの横幅）");
      row("つばの下がり", fit.bhat_drop, null, "目安（かぶり口から裾まで、まっすぐ下へ。目にかからないか確かめる）");
    }
  } else if (id === "apron") {
    // エプロン（仮の決め E-15）: 本体の幅・丈・着丈（胸当ての上から裾）・胸当ての幅・ひもの長さ・頭を通す輪・後ろの開き・ポケット
    const a = by("ApronBody"), fit = (state.draft && state.draft.fit) || {};
    if (a) {
      const yy = ys(a), top = Math.max(...yy), low = Math.min(...yy);
      row("本体の幅", chord(a, low + 1), null, "脇から脇まで（平らに置いた幅）");
      row("丈", -low, null, "ウエストから裾まで");
      if (fit.apron_kind !== "waist") { row("着丈", top - low, null, "胸当ての上の辺から裾まで"); row("胸当ての幅", chord(a, top - 1), null, "上の辺"); }
      const note = `仕上がり幅 ${cm1(fit.strap_width || 0)} cm。縫い代は別`;
      if (fit.strap_length != null) row("肩ひもの長さ", fit.strap_length, null, `2 本。${note}。着て合わせる余分 3 cm を含む`);
      if (fit.neck_length != null) row("首ひもの長さ", fit.neck_length, null, `1 本。${note}`);
      if (fit.belt_length != null) row("ベルトの長さ", fit.belt_length, null, `1 枚。${note}`);
      if (fit.tie_length != null) row("腰ひもの長さ", fit.tie_length, null, `2 本。${note}`);
      if (fit.head_opening != null) row("頭を通す輪", fit.head_opening, null, "頭まわり + 2 cm（" + cm1(fit.head_need || 0) + " cm）以上");
      if (fit.back_open != null) row(fit.back_open >= 0 ? "後ろの開き" : "後ろの重なり", Math.abs(fit.back_open), null, "ウエスト + 服の分 10 cm と本体の幅の差");
      if (fit.apron_pocket) { row("ポケットの幅", fit.apron_pocket[0], null, "中心に 1 枚"); row("ポケットの深さ", fit.apron_pocket[1], null, "口の折り返し 3 cm は別"); }
    }
  } else if (id === "flare") {
    // 扇の外側の弧（線 0）。バイアスの落ちで短くなった分も入る
    const f = by("FrontFlare"), b = by("BackFlare");
    if (f && b) row("裾回り", mult(f) * hem0(f) + mult(b) * hem0(b), null, "裾線の長さ");
  } else if (id === "gather") {
    let k = 1; while (by(`FrontTier${k + 1}`)) k++;
    const f = by(`FrontTier${k}`), b = by(`BackTier${k}`);
    if (f && b) row("裾回り", mult(f) * hemLen(f) + mult(b) * hemLen(b), null, "いちばん下の段の裾");
  } else if (id === "salopette") {
    // サロペットスカート（仮の決め R-14・R-19）: 裾回り、ウエスト（後ろゴムは開き）、胸当て、肩ひも、左脇のあき
    const f = by("FrontTier1"), b = by("BackTier1"), fbelt = by("SalopetteFrontBelt"), bbelt = by("SalopetteBackBelt"), belt = by("SalopetteBelt"), bib = by("Bib"), bk = by("BackBib"), sp = by("Strap");
    const ymax = (p) => Math.max(...ys(p)), ymin = (p) => Math.min(...ys(p));
    if (f && b) row("裾回り", hemLen(f) + hemLen(b), null, "スカートの裾");
    if (fbelt && bbelt) row("ウエストの開き", xmax(fbelt) - xmin(fbelt) + xmax(bbelt) - xmin(bbelt), null, "前のベルト + 後ろのベルト（ゴムで縮める前。はくときに通る一周）");
    if (belt) row("ウエスト", xmax(belt) - xmin(belt) - 30, null, "ベルトの長さ（持ち出し 3 cm を除く。ウエスト + ゆとり）");
    if (bib) { row("胸当ての幅（上）", chord(bib, ymax(bib) - 0.5), null, "上の辺"); row("胸当ての幅（下）", chord(bib, ymin(bib) + 0.5), null, "ベルトに付ける辺"); row("胸当ての高さ", ymax(bib) - ymin(bib), null, "ベルトの上から"); }
    if (bk) row("後ろ当ての高さ", ymax(bk) - ymin(bk), null, "ベルトの上から");
    const so = by("SideOpeningFacing");
    if (so) row("左脇のあき", ymax(so) - ymin(so) - 20, null, "ウエストの縫い目からあき止まりの印まで");
    if (sp) { row("肩ひもの長さ", xmax(sp) - xmin(sp), null, "付け側の端から先まで（内側のボタンは先から 5 cm、外側は 2 cm）"); row("肩ひもの幅", (ymax(sp) - ymin(sp)) / 2, null, "二つ折りの仕上がり"); }
  } else if (id === "pants") {
    const f = by("FrontPants"), b = by("BackPants");
    if (f && b) {
      // 前あきの持ち出しは別のパーツ、後ろヨークはヒップの線より上なので、そのまま測れる。
      // タックは折り目より脇側を (y − ひざ) / (ウエスト − ひざ) の割合で広げるので、その分を引く（ウエストは丈 + 1 cm、pants.rs）。
      // 脇ポケットの口がヒップの線より下で終わる（子どもの小さい号）ときは、脇線が分かれて測れないので出さない
      const y = v.length - v.hip_depth, sp = (stp(f)[1] || {}).pts;
      if (sp && sp.length >= 2 && !(v.side_pocket && sp[sp.length - 1][1] < y)) {
        const tk = v.front_tuck ? v.front_tuck * Math.min(1, Math.max(0, (y - sp[1][1]) / (v.length + 10 - sp[1][1]))) : 0;
        row("ヒップ", 2 * (chord(f, y) - tk + chord(b, y)), v.hip, v.front_tuck ? "腰丈の高さ（タック分を除く）" : "腰丈の高さ");
      }
      // わたり: 股の先（前後とも左端の点）のすぐ下で 1 本の脚
      const tip = (p) => { const pts = p.stitch; const t = pts.reduce((m, a) => (a[0] < m[0] ? a : m), pts[0]); return t[1] - 3; };
      row("わたり（片脚）", chord(f, tip(f)) + chord(b, tip(b)), null, "股の高さ");
      row("裾回り（片脚）", hemLen(f) + hemLen(b), null, "裾線の長さ");
      if (!v.side_pocket && f.curves[1]) row("脇丈", f.curves[1].len, null, "前の脇線");
    }
  } else if (id === "jogger") {
    // ジョガーパンツ（仮の決め G-03・G-05・G-07）: 脚はリブの幅だけ短い。丈はリブを含む
    const f = by("FrontPants"), b = by("BackPants"), wf = by("JoggerWaistFront"), wb = by("JoggerWaistBack"), ar = by("AnkleRib"), plain = v.no_rib >= 0.5, rib = plain ? 0 : v.hem_rib || 0;
    if (f && b) {
      const y = v.length - rib - v.hip_depth;
      row("ヒップ", 2 * (chord(f, y) + chord(b, y)), v.hip, "腰丈の高さ");
      const tip = (p) => { const pts = p.stitch; const t = pts.reduce((m, a) => (a[0] < m[0] ? a : m), pts[0]); return t[1] - 3; };
      row("わたり（片脚）", chord(f, tip(f)) + chord(b, tip(b)), null, "股の高さ");
      // 裾のリブなし（仮の決め G-18・G-21）: 裾線がそのまま仕上がり。脇丈にリブは足さない
      row("裾回り（片脚）", hemLen(f) + hemLen(b), null, plain ? "裾線の長さ" : "脚の裾（リブを付ける線。リブで縮まる）");
      if (ar) row("裾のリブ（片脚）", xmax(ar) - xmin(ar), null, "リブの長さ（一周、伸ばして裾に付ける）");
      // ウエストベルトは脇ではぐ前・後ろの 2 枚（仮の決め G-14）: 合わせた長さ
      if (wf && wb) row("ウエストベルト", xmax(wf) - xmin(wf) + xmax(wb) - xmin(wb), null, (v.waist_rib ? "リブの長さ（伸ばしてウエストに付け、ゴムで縮める）" : "ウエストの開き（ゴムで縮める）") + "。前 + 後ろ");
      // 斜めの脇ポケット（仮の決め G-15）は前の脇線が口で切れるので、後ろの脇線で測る
      const sl = v.side_pocket ? b.curves[1] : f.curves[1];
      if (sl) row("脇丈", sl.len + rib, null, (v.side_pocket ? "後ろの脇線" : "前の脇線") + (plain ? "" : "（裾のリブを含む）"));
    }
  } else if (id === "hoodie" || id === "cardigan" || id === "sweat") {
    // トレーナー（仮の決め Q-12）: パーカーと同じ表に、衿ぐりのリブと、ラグラン袖の裄丈を足す
    // パーカー（仮の決め H-16）: 前あきは前身頃が左右 2 枚。着丈と袖丈はリブを含む
    // カーディガン（仮の決め D-17）: 前身頃は左右 2 枚で、前中心から前立ての幅の半分ずつ控えてある。ボタンを掛けた 1 周には前立ての幅 1 本分を足す
    const fb = by("FrontTee") || by("FrontHoodie") || by("FrontCardigan"), bb = by("BackTee"), sl = by("TeeSleeve"), hr = by("HemRib"), cr = by("CuffRib");
    const cb = by("CardiganBand"), nr = by("CardiganNeckRib"), bw = id === "cardigan" ? v.band_width || 0 : 0;
    if (fb && bb) {
      const top = Math.min(Math.max(...ys(fb)), Math.max(...ys(bb)));
      let best = 0;
      // カーディガンの前身頃は、前端の線（V あきの上では前端の線の延長）から脇まで測る（V あきの開きは引かない）
      const fwid = (y) => { if (id !== "cardigan") return chord(fb, y); const q = fb.stitch || []; let mx = -Infinity; for (let i = 0; i < q.length; i++) { const a = q[i], b = q[(i + 1) % q.length]; if (a[1] !== b[1] && (a[1] - y) * (b[1] - y) <= 0) mx = Math.max(mx, a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])); } return mx > -Infinity ? mx - xmin(fb) : 0; };
      for (let y = 30; y < top; y += 2) { const w = mult(fb) * fwid(y) + chord(bb, y); if (w > best) best = w; }
      row("バスト", best + bw, v.bust, bw ? "袖ぐりの底の高さ（ボタンを掛けた 1 周）" : "袖ぐりの底の高さ");
      const yf = Math.min(...ys(fb)) + 3, yb = Math.min(...ys(bb)) + 3;
      row("裾回り", mult(fb) * chord(fb, yf) + chord(bb, yb) + bw, null, bw ? "身頃の裾（ボタンを掛けた 1 周。リブで縮まるので、ゆとりは出しません）" : "身頃の裾（リブを付ける線。リブで縮まるので、ゆとりは出しません）");
      // パーカーの裾のリブは脇ではぐ（仮の決め H-20）: かぶりは前・後ろ同じ形の 2 枚、前あきは後ろ 1 枚 + 前 2 枚
      if (hr) row("裾のリブ", 2 * (xmax(hr) - xmin(hr)), null, `リブの長さの合計（${cm1(xmax(hr) - xmin(hr))} cm × 2、脇ではぐ前・後ろの 2 枚。伸ばして身頃の裾に付ける）`);
      const hrb = by("HemRibBack"), hrf = by("HemRibFront");
      if (hrb && hrf) row("裾のリブ", xmax(hrb) - xmin(hrb) + 2 * (xmax(hrf) - xmin(hrf)), null, `リブの長さの合計（後ろ ${cm1(xmax(hrb) - xmin(hrb))} cm + 前 ${cm1(xmax(hrf) - xmin(hrf))} cm × 2、脇ではぐ。伸ばして身頃の裾に付ける）`);
      row("着丈", vchord(bb, (xmin(bb) + xmax(bb)) / 2) + (v.hem_rib || 0), null, "後ろ中心（裾のリブを含む）");
      const nbd = by("CardiganNeckBand");
      if (cb) row("前立て", xmax(cb) - xmin(cb), null, nr ? "1 枚の長さ（裾のリブの下から衿ぐりのリブの上まで）" : "1 枚の長さ（裾のリブの下から V あき止まりまで）");
      if (nbd) row("衿ぐりの帯", xmax(nbd) - xmin(nbd), null, "1 枚の長さ（V あき止まりから後ろ中心まで。左右 2 枚をはぐ。伸ばして付ける）");
      if (nr) row("衿ぐりのリブ", xmax(nr) - xmin(nr), null, "リブの長さ（前端から前端まで。伸ばして衿ぐりに付ける）");
      if (fb.name === "FrontHoodie") row("前あきのファスナー", vchord(fb, xmin(fb) + 0.3) + (v.hem_rib || 0), null, "裾のリブの下から衿ぐりまで（オープンファスナー）");
    }
    const nkr = id === "sweat" && by("NeckRib");
    if (nkr) row("衿ぐりのリブ", xmax(nkr) - xmin(nkr), null, "リブの長さ（一周、伸ばして衿ぐりに付ける）");
    // パーカー・カーディガンのラグラン袖（仮の決め H-21・D-21）も、トレーナーと同じ測り方
    if (sl && (id === "sweat" ? v.sweat_raglan >= 0.5 : id === "hoodie" ? v.hoodie_raglan >= 0.5 : v.cardigan_raglan >= 0.5) && stp(sl).length >= 10) {
      // ラグラン袖（仕上がり線の並び: 後ろの袖下・袖ぐりの下・ラグラン線・衿ぐり・肩のダーツ 2 本・衿ぐり・ラグラン線・袖ぐりの下・前の袖下・袖口）
      const ps = stp(sl), last = (q) => q.pts[q.pts.length - 1], apex = last(ps[4]), snp = ps[4].pts[0], nn = ps[3].pts[0], aa = ps[2].pts[0];
      const low = Math.min(...ps.flatMap((q) => q.pts.map((a) => a[1])));
      row("袖幅", chord(sl, Math.min(last(ps[0])[1], ps[9].pts[0][1]) - 2), null, "袖下の端の高さ");
      row("袖丈", apex[1] - low + (v.cuff_rib || 0), null, "肩先（肩のダーツの先）から（袖口のリブを含む）");
      // 裄丈: 後ろ身頃のラグラン線と袖の後ろのラグラン線の向きの差から、袖へ移した衿ぐりの幅（横の成分）を戻す
      if (bb) {
        const bs = stp(bb), cx = (xmin(bb) + xmax(bb)) / 2;
        const sym = bs.filter((q) => Math.abs(q.pts[0][0] + last(q)[0] - 2 * cx) < 0.5 && Math.abs(q.pts[0][1] - last(q)[1]) < 0.5).sort((a, b) => b.pts[0][1] - a.pts[0][1])[0];
        const rg = sym && bs[bs.indexOf(sym) + 1];
        if (rg) {
          const n0 = rg.pts[0], a0 = last(rg), phi = Math.atan2(nn[1] - aa[1], nn[0] - aa[0]) - Math.atan2(n0[1] - a0[1], n0[0] - a0[0]);
          const wx = Math.cos(phi) * (snp[0] - nn[0]) + Math.sin(phi) * (snp[1] - nn[1]);
          row("裄丈", n0[0] - cx + wx + Math.hypot(apex[0] - snp[0], apex[1] - snp[1]) + apex[1] - low + (v.cuff_rib || 0), null, "後ろ中心から肩先を通って袖口まで（袖口のリブを含む）");
        }
      }
      if (cr) row("袖口のリブ", xmax(cr) - xmin(cr), null, "リブの長さ（一周、伸ばして袖口に付ける）");
    } else if (sl) {
      const ps = stp(sl), cap = ps.reduce((m, q) => (Math.max(...q.pts.map((a) => a[1])) > Math.max(...m.pts.map((a) => a[1])) ? q : m), ps[0]);
      const y = Math.min(cap.pts[0][1], cap.pts[cap.pts.length - 1][1]) - 2;
      row("袖幅", chord(sl, y), null, "袖山の下");
      const top = (sl.stitch || []).reduce((m, a) => (a[1] > m[1] ? a : m), sl.stitch[0]);
      row("袖丈", vchord(sl, top[0]) + (v.cuff_rib || 0), null, v.shoulder_drop > 0 ? `袖山から（袖口のリブを含む。肩を落とした ${+(v.shoulder_drop / 10).toFixed(1)} cm の分、袖丈の欄より短い）` : "袖山から（袖口のリブを含む）");
      if (cr) row("袖口のリブ", xmax(cr) - xmin(cr), null, "リブの長さ（一周、伸ばして袖口に付ける）");
    }
  } else {
    // 身頃: 胴の上（y 30 以上）でいちばん広い所 = 袖ぐりの底の高さ
    const fb = by("FrontBodice") || by("FrontTee"), bb = by("BackBodice") || by("BackTee");
    if (fb && bb) {
      const tee = fb.name === "FrontTee", top = Math.min(Math.max(...ys(fb)), Math.max(...ys(bb)));
      let best = 0;
      const pleat = v.back_pleat || 0;
      for (let y = 30; y < top; y += 2) {
        const w = mult(fb) * chord(fb, y, tee ? -Infinity : 0) + mult(bb) * Math.max(0, chord(bb, y) - pleat);
        if (w > best) best = w;
      }
      row("バスト", best, v.bust, "袖ぐりの底の高さ");
      if (tee) { const yf = Math.min(...ys(fb)) + 3, yb = Math.min(...ys(bb)) + 3; row("裾回り", chord(fb, yf) + chord(bb, yb), v.hip, "裾"); }
      // 着丈: 後ろ中心（身頃は左端、T シャツは真ん中）。ワンピースは後ろスカートの左の辺（後ろ中心）を足す
      const ds = by("DressBackSkirt");
      // 後ろヨーク・ペプラムはパーツごとの後ろ中心（左端）の高さを足す（後ろのタックで左端はパーツごとに違う）
      const sy = by("ShirtYoke"), pb = by("PeplumBack"), cb = (p) => vchord(p, xmin(p) + 0.3);
      row("着丈", vchord(bb, tee ? (xmin(bb) + xmax(bb)) / 2 : xmin(bb) + (jacketLike(id) && (v.back_vent || 0) > 0 ? 40.3 : 0.3)) + (sy ? cb(sy) : 0) + (pb ? cb(pb) : 0) + (ds ? cb(ds) : 0), null, sy ? "後ろ中心（ヨークを含む）" : pb ? "後ろ中心（ペプラムを含む）" : "後ろ中心");
    }
    // ベストの前丈（仮の決め W-10）: 首の横の高さから、前中心のとがりの先まで（まっすぐ下へ測る）
    if (id === "vest" && fb) row("前丈", Math.max(...ys(fb)) - Math.min(...ys(fb)), null, (v.vest_point || 0) > 0 ? "首の横の高さから前中心のとがりの先まで" : "首の横の高さから前中心の裾まで");
    const df = by("DressFrontSkirt"), db = by("DressBackSkirt");
    if (df && db) row("裾回り", mult(df) * hem0(df) + mult(db) * hem0(db), null, "スカートの裾線の長さ");
    // 前あきのワンピース（仮の決め B-40）: ボタンを掛けた 1 周（左右の持ち出しの重なりは 1 回だけ数える = 前端から前中心までを引く）
    const dh = by("DressFrontSkirtHalf"), dfit = (state.draft && state.draft.fit) || {};
    if (dh && db && dfit.dress_ext) row("裾回り", 2 * (hem0(dh) - dfit.dress_ext) + mult(db) * hem0(db), null, "スカートの裾線の長さ（ボタンを掛けた 1 周）");
    // ジャケット・コートの裾回り（仮の決め J-65）: 前は前中心（x = 0）から脇、後ろは後ろ中心（ベンツの持ち出しは除く）から脇までの
    // 裾線（下端から 4 cm 以内の横向きの辺。裾広がりのカーブも入る）の長さ × 2。ボタンを掛けた 1 周（持ち出しの重なりは数えない）
    // 開衿（仮の決め B-52・B-53）: 衿の後ろ中心の幅と、1 個目のボタンの高さ
    if (id === "bodice_sleeve_shirt" && (v.open_collar || 0) >= 0.5 && by("OpenCollar")) {
      row("衿の幅（後ろ中心）", (v.stand_height || 0) + (v.shirt_collar_width || 0), null, "開衿の衿腰 + 衿幅（折り返す前の幅）");
      row("1 個目のボタン", v.open_collar_first, null, "衿ぐりの前中心から下へ。ここから上を折り返す（折り返り止まり）");
    }
    // シャツワンピースの脇スリット（仮の決め B-49）
    if (id === "bodice_sleeve_shirt" && (v.shirt_dress || 0) >= 0.5 && (v.shirt_side_slit || 0) > 0 && !((v.shirttail || 0) > 0)) row("脇スリット", v.shirt_side_slit, null, "両脇の裾からスリット止まりの合印まで（前後で同じ）");
    if (jacketLike(id) && fb && bb) {
      const hemFrom = (p, lo) => {
        const q = p.stitch || [], y0 = Math.min(...ys(p));
        let t = 0;
        for (let i = 0; i < q.length; i++) {
          let a = q[i], b = q[(i + 1) % q.length];
          if (!(a[1] < y0 + 40 && b[1] < y0 + 40) || Math.abs(b[0] - a[0]) <= Math.abs(b[1] - a[1]) || Math.max(a[0], b[0]) <= lo) continue;
          const cut = (u, w) => { const f = (lo - u[0]) / (w[0] - u[0]); return [lo, u[1] + f * (w[1] - u[1])]; };
          if (a[0] < lo) a = cut(a, b); else if (b[0] < lo) b = cut(b, a);
          t += Math.hypot(b[0] - a[0], b[1] - a[1]);
        }
        return t;
      };
      const hf = hemFrom(fb, 0), hb = hemFrom(bb, xmin(bb) + ((v.back_vent || 0) > 0 ? 40 : 0));
      if (hf > 0 && hb > 0) row("裾回り", 2 * (hf + hb), null, "裾線の長さ（前中心〜後ろ中心 × 2。持ち出しの重なりは除く）");
      // コートの脇のスリット（C-25）: 後ろ身頃に芯の印（FUSE SLIT）があるとき、裾から止まりの合印まで
      if (id === "coat" && (v.coat_side_slit || 0) > 0 && (bb.labels || []).some((l) => /^FUSE SLIT /.test(l.en || ""))) row("脇のスリット", v.coat_side_slit, null, "両脇の裾からスリット止まりの合印まで（前後で同じ）");
    }
    const sl = by("Sleeve") || by("TeeSleeve");
    const us = by("UpperSleeve"), ns = by("UnderSleeve");
    if (us && ns) {
      // 2 枚袖: 内袖の袖下の点（上の線の谷）のすぐ下で、外袖 + 内袖
      const y = Math.min(...stp(ns).slice(1, 3).flatMap((q) => q.pts.map((a) => a[1]))) - 2;
      row("袖幅", chord(us, y) + chord(ns, y), null, "袖山の下（外袖 + 内袖）");
      const top = us.stitch.reduce((m, a) => (a[1] > m[1] ? a : m), us.stitch[0]);
      row("袖丈", vchord(us, top[0]), null, "袖山から");
      // 袖口のあき（J-28）: 外袖の折り山の線（ダーツの線として入っている）の高さ
      if ((v.sleeve_vent || 0) > 0 && (us.darts || []).length) { const ys = us.darts.flat().map((q) => q[1]); row("袖口のあき", Math.max(...ys) - Math.min(...ys), null, "袖口からあき止まりまで（後ろの縫い目）"); }
    }
    if (sl && !v.raglan) {
      // 袖山の線（いちばん上の点を含む線）の端の低いほうのすぐ下
      const ps = stp(sl), cap = ps.reduce((m, q) => (Math.max(...q.pts.map((a) => a[1])) > Math.max(...m.pts.map((a) => a[1])) ? q : m), ps[0]);
      const y = Math.min(cap.pts[0][1], cap.pts[cap.pts.length - 1][1]) - 2;
      row("袖幅", chord(sl, y), null, "袖山の下");
      const top = (sl.stitch || []).reduce((m, a) => (a[1] > m[1] ? a : m), sl.stitch[0]);
      row("袖丈", vchord(sl, top[0]) + (v.cuff_height || 0), null, v.cuff_height ? "袖山から（カフスを含む）" : id === "tee" && v.shoulder_drop > 0 ? `袖山から（肩を落とした ${+(v.shoulder_drop / 10).toFixed(1)} cm の分、袖丈の欄より短い）` : "袖山から");
    }
  }
  // ゆとりの目安（V-07）: 表に出す 0.5 cm 単位の値で分ける（mm）。織物の身頃・スカート・パンツと編み物の T シャツで別
  // キャミソールのバイアス裁ち（仮の決め U-04・U-16）は、ゆとり 3 cm から（生地が伸びて体に沿う）
  // 帽子（仮の決め Z-03）: かぶり口のゆとりは 0.5〜4 cm
  // かぼちゃパンツ（仮の決め BL-03）: ヒップのゆとりは ヒップ × 0.25 から 40 cm まで
  // スタイ（仮の決め ST-03）: 首回りのゆとりは 3〜6 cm
  // チューリップハット（仮の決め TH-03）: かぶり口のゆとりは、バケットハットと同じ 0.5〜4 cm
  // ベビーベスト（仮の決め BV-03）: 胸囲のゆとりは 胸囲 × 0.15 から 25 cm まで
  // ベビーの帽子（仮の決め BH-03）: かぶり口のゆとりは 0.5〜2.5 cm（大きすぎると、ずれて顔にかかる）
  const band = id === "babyhat" ? [5, 25] : id === "babyvest" ? [Math.ceil(0.15 * (v.bust || 0) / 5) * 5, 250] : id === "tulip" ? [5, 40] : id === "stai" ? [30, 60] : id === "bloomers" ? [Math.ceil(0.25 * (v.hip || 0) / 5) * 5, 400] : id === "hat" ? [5, 40] : id === "smock" ? [100, 320] : id === "french" ? [60, 240] : id === "camisole" && v.bias_cut >= 0.5 ? [30, 180] : id === "tight" || id === "aline" || id === "wrap" ? [20, 80] : id === "pants" ? [40, 120] : id === "tee" ? [0, 100] : id === "hoodie" ? [80, 260] : id === "sweat" ? [60, 240] : id === "cardigan" ? [40, 200] : id === "jogger" ? [20, 100] : [60, 180];
  for (const r of out) if (r.ease != null) { const e = Math.round(r.ease / 5) * 5; r.fit = e < band[0] ? "tight" : e > band[1] ? "loose" : "normal"; }
  return out;
}
// サイズ展開の仕上がり寸法（V-08）: 行 = 号、列 = 今の号の表と同じ項目。セルは 仕上がり（ゆとり）
function gradeFinished(cur) {
  const c = (mm) => (Math.round(mm / 5) / 2).toFixed(1), labs = cur.map((r) => r.label);
  let h = `<table id="fingrade" style="margin-top:6px"><tr><th>号</th>${labs.map((l) => `<th>${esc(l)}</th>`).join("")}</tr>`;
  for (const x of state.grades) {
    const rs = x.parts ? finishedSizes(state.garment, { parts: x.parts }, toSend(x.vals)) : [];
    h += `<tr><td>${esc(sizeLabel(x.size))}${x.mismatch ? "*" : ""}</td>` + labs.map((l) => {
      const r = rs.find((q) => q.label === l);
      if (!r) return `<td style="text-align:right">—</td>`;
      return `<td style="text-align:right">${c(r.finished)}${r.ease != null ? `（${r.ease >= 0 ? "+" : ""}${c(r.ease)}${r.fit !== "normal" ? " " + FIT_JA[r.fit] : ""}）` : ""}</td>`;
    }).join("") + `</tr>`;
  }
  return h + `</table><p class="hint">サイズ展開: 各号の型紙から測った値（cm）。かっこはゆとり。* は点の編集を移せなかった号、— は製図できなかった号です。</p>`;
}
// きつめのゆとりを標準に戻す（仮の決め V-09）: 行 → ゆとりの欄、戻す値は今の号の行か欄の既定。今より大きくなるものだけ
function easeFixes(rows) {
  const g = G(), cur = state.values[g.id] || {}, row = sizeRow(g.id), out = [];
  const fieldOf = (r) => (r.label === "ヒップ" ? "hip_ease" : r.label === "バスト" ? "bust_ease" : r.label === "裾回り" && g.id === "tee" ? "hip_ease" : null);
  for (const r of rows) {
    if (r.fit !== "tight") continue;
    const k = fieldOf(r), f = k && g.fields.find((x) => x.name === k), el = k && $("f-" + k);
    if (!f || !el || el.readOnly || out.some((x) => x.k === k)) continue;
    const t = row && Number.isFinite(row.values[k]) ? row.values[k] : f.default;
    if (Number.isFinite(cur[k]) && t > cur[k] + 0.01) out.push({ k, f, t, label: r.label });
  }
  return out;
}
function easeFix() {
  const fx = easeFixes(finishedSizes(state.garment, state.geo, toSend(state.values[state.garment] || {})));
  if (!fx.length) return;
  snapshot();
  for (const x of fx) $("f-" + x.k).value = +(x.t / per(x.f)).toFixed(2);
  if (redraft()) msg(`${fx.map((x) => `${x.label}のゆとりを ${cm1(x.t)} cm`).join("、")}にしました。元に戻すで戻せます。`);
  else { applyDoc(JSON.parse(state.undo.pop())); }
  if ($("easefix")) $("easefix").focus(); else if ($("finbox")) $("finbox").querySelector("summary").focus();
}
// 寸法表の CSV（仮の決め V-11）: 行 = 項目 × 仕上がり／ゆとり、列 = 号（サイズ展開がオンなら展開の号、オフなら今の号）。
// Excel 向けに BOM と CRLF。ゆとりに + を付けない（式として読まれる）。編集を移せなかった号・製図できなかった号は「備考」の行に
function finishedCsv() {
  const cur = finishedSizes(state.garment, state.geo, toSend(state.values[state.garment] || {}));
  const cols = state.grade && state.grades ? state.grades.map((x) => ({ name: sizeLabel(x.size), rows: x.parts ? finishedSizes(state.garment, { parts: x.parts }, toSend(x.vals)) : null, note: x.error ? "製図できません" : x.mismatch ? "点の編集なし" : "" }))
    : [{ name: sizeLabel($("size").value), rows: cur, note: "" }];
  const c = (mm) => (Math.round(mm / 5) / 2).toFixed(1), q = (t) => (/[",\r\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t);
  const lines = [["項目", "種別", ...cols.map((x) => x.name)]];
  for (const r of cur) {
    const cell = (k) => cols.map((x) => { const v = x.rows && x.rows.find((y) => y.label === r.label); return v && v[k] != null ? c(v[k]) : ""; });
    lines.push([r.label, "仕上がり (cm)", ...cell("finished")]);
    if (r.ease != null) lines.push([r.label, "ゆとり (cm)", ...cell("ease")]);
  }
  if (cols.some((x) => x.note)) lines.push(["備考", "", ...cols.map((x) => x.note)]);
  return "\uFEFF" + lines.map((l) => l.map(q).join(",")).join("\r\n") + "\r\n";
}
const FIT_JA = { tight: "きつめ", normal: "ふつう", loose: "ゆったり" };
function finishedTable(rows, cls) {
  const c = (mm) => (Math.round(mm / 5) / 2).toFixed(1);
  return `<table class="${cls || ""}"><tr><th>項目</th><th>仕上がり</th><th>採寸</th><th>ゆとり</th><th>目安</th></tr>` +
    rows.map((r) => `<tr><td>${esc(r.label)}</td><td style="text-align:right">${c(r.finished)} cm</td><td style="text-align:right">${r.body ? c(r.body) + " cm" : "—"}</td><td style="text-align:right">${r.ease != null ? (r.ease >= 0 ? "+" : "") + c(r.ease) + " cm" : "—"}</td><td>${r.fit ? FIT_JA[r.fit] : ""}</td></tr>`).join("") + `</table>` +
    (rows.some((r) => r.fit === "tight") ? `<p class="hint" data-fit="tight">きつめの所は、動くと窮屈かもしれません。ゆとりの欄を増やすと楽になります。</p>` : "");
}
function propPane() {
  const el = $("tab-prop");
  const g = state.geo, sel = state.sel;
  if (!g) { el.innerHTML = ""; return; }
  const get = (n) => g.parts.find((r) => r.name === n);
  let h = "";
  if (sel && sel.kind === "piece" && get(sel.piece)) {
    const r = get(sel.piece), b = bboxOf(r.stitch);
    const darts = r.paths.filter((p) => p.role === "Dart" && p.pts.length === 3).reduce((s, p) => s + segLen(p.pts[0], p.pts[2]), 0);
    h += `<h2>${esc(r.ja)}${r.edited ? "（編集あり）" : ""}</h2><dl class="kv">`;
    h += `<dt>幅 × 高さ</dt><dd>${cm1(b.x1 - b.x0)} × ${cm1(b.y1 - b.y0)} cm</dd><dt>仕上がり線の外周</dt><dd>${cm1(r.perimeter)} cm</dd><dt>面積</dt><dd>${(r.area / 100).toFixed(0)} cm²</dd>`;
    if (darts) h += `<dt>ダーツ分の合計</dt><dd>${cm1(darts)} cm</dd>`;
    h += `<dt>裁つ枚数</dt><dd>${cutText(r.cutn)}</dd>`;
    h += `<dt>編集点</dt><dd>${r.handles.length}</dd></dl>`;
    h += `<label class="chk"><input type="checkbox" data-out="${esc(r.name)}" ${skipped(r.name) ? "" : "checked"}>このパーツを PDF・DXF・SVG に出力する</label>`;
    if (state.grade && state.grades) {
      h += `<h2>サイズ展開</h2><table class="kv" style="display:table;width:100%;font-size:13px"><tr><th style="text-align:left">号</th><th>幅</th><th>高さ</th><th>外周</th></tr>`;
      let prev = null;
      for (const gs of state.grades) {
        const p = gs.parts && gs.parts.find((q) => q.name === r.name);
        if (!p) { h += `<tr><td>${esc(sizeLabel(gs.size))}</td><td colspan="3">—</td></tr>`; continue; }
        const b = bboxOf(p.stitch), w = b.x1 - b.x0, ht = b.y1 - b.y0;
        const pitch = (v, k) => (prev ? ` <small>(${v - prev[k] >= 0 ? "+" : ""}${cm1(v - prev[k])})</small>` : "");
        h += `<tr><td>${esc(sizeLabel(gs.size))}</td><td style="text-align:right">${cm1(w)}${pitch(w, "w")}</td><td style="text-align:right">${cm1(ht)}${pitch(ht, "h")}</td><td style="text-align:right">${cm1(p.perimeter)}${pitch(p.perimeter, "p")}</td></tr>`;
        prev = { w, h: ht, p: p.perimeter };
      }
      h += `</table><p class="hint">cm。括弧は一つ小さい号との差です。</p>`;
    }
  } else if (sel && sel.kind === "handle" && get(sel.piece) && get(sel.piece).handles[sel.hi]) {
    const r = get(sel.piece), hd = r.handles[sel.hi];
    h += `<h2>編集点（${esc(r.ja)}）</h2>`;
    h += `<label class="row"><span>X（cm）</span><input id="px" type="number" step="0.1" value="${cm1(hd.pos[0])}"></label>`;
    h += `<label class="row"><span>Y（cm）</span><input id="py" type="number" step="0.1" value="${cm1(hd.pos[1])}"></label>`;
    h += `<dl class="kv"><dt>製図位置からのずれ</dt><dd>${cm1(hd.pos[0] - hd.orig[0])}, ${cm1(hd.pos[1] - hd.orig[1])} cm</dd></dl>`;
    h += `<button class="tb" id="hreset" style="border-color:var(--line)">この点を製図位置に戻す</button>`;
  } else if (sel && sel.kind === "line") {
    const sum = (g) => g.reduce((t, r) => t + segOf(r).len, 0);
    const list = (g, col) => g.map((r) => `<dt><i style="display:inline-block;width:10px;height:10px;border-radius:2px;background:${col};margin-right:6px"></i>${esc(lineName(r))}</dt><dd>${cm1(segOf(r).len)} cm</dd>`).join("");
    h += `<h2>線の長さ</h2><dl class="kv">${list(sel.a, "var(--sel)")}`;
    if (sel.a.length > 1) h += `<dt><b>合計</b></dt><dd><b>${cm1(sum(sel.a))} cm</b></dd>`;
    h += `</dl>`;
    if (sel.b.length) {
      h += `<h2>比べる線</h2><dl class="kv">${list(sel.b, "var(--lineb)")}`;
      if (sel.b.length > 1) h += `<dt><b>合計</b></dt><dd><b>${cm1(sum(sel.b))} cm</b></dd>`;
      const d = sum(sel.a) - sum(sel.b);
      h += `<dt><b>差</b><br><small>青緑 − 橙</small></dt><dd><b>${d >= 0 ? "+" : ""}${cm1(d)} cm</b></dd></dl>`;
    }
    h += `<p class="hint">Shift+クリックで線を足し、Alt+クリックで比べる線（橙）を足します。もう一度押すと外れます。</p>`;
    const mine = notchList().map((n, i) => ({ n, i })).filter(({ n }) => segOf(n) && sel.a.concat(sel.b).some((r) => sameRef(r, n)));
    if (mine.length) {
      h += `<h2>合印</h2>`;
      for (const { n, i } of mine) {
        const sg = segOf(n), { len } = arcInfo(sg.pts);
        h += `<label class="row"><span>${esc(lineName(n))}（全長 ${cm1(len)} cm）の始点から（cm）</span><input data-nat="${i}" type="number" step="0.1" value="${+(n.t * len / 10).toFixed(2)}"></label><button class="tb" data-ndel="${i}" style="border-color:var(--line);margin-bottom:6px">この合印を消す</button>`;
      }
    }
    if (sel.a.length === 1 && sel.b.length === 1) {
      const src = notchList().filter((n) => sameRef(n, sel.a[0]));
      if (src.length) h += `<h2>合印を写す</h2><p class="hint">青緑の線の合印 ${src.length} 個を、橙の線の同じ長さの位置に足します。</p><button class="tb" id="ncopy0" style="border-color:var(--line)">始点からの長さで写す</button> <button class="tb" id="ncopy1" style="border-color:var(--line)">終点からの長さで写す</button>`;
    }
    if (sel.a.length) {
      const al = sel.a.map((r) => segOf(r).allow).filter((v) => v != null);
      const same = al.length === sel.a.length && al.every((v) => Math.abs(v - al[0]) < 0.05);
      const spec = sel.a.some((r) => (state.seams[state.garment] || {})[seamKey(r)] != null);
      h += `<h2>縫い代${sel.a.length > 1 ? `（選んだ ${sel.a.length} 本）` : ""}</h2>`;
      h += `<label class="row"><span>縫い代（cm）${spec ? " *" : ""}</span><input id="seamv" type="number" step="0.1" min="0" max="6" value="${same ? +(al[0] / 10).toFixed(2) : ""}" placeholder="${same ? "" : "いろいろ"}"></label>`;
      if (spec) h += `<button class="tb" id="seamreset" style="border-color:var(--line)">標準の縫い代に戻す</button>`;
      h += `<p class="hint">選んだ線（青緑）の縫い代を変えます。0 から 6 cm。* は標準から変えた線です。</p>`;
    }
  } else {
    h += `<p class="hint">パーツか編集点をクリックすると、ここに寸法が出ます。仕上がり線をクリックすると、その線の長さが出ます。</p>`;
    {
      const bk = !!state.silBack, sv = toSend(state.values[state.garment] || {}), si = silhouette(state.garment, sv, figHeight(state.garment), bk, flyPocketClash());
      const edited = Object.keys(state.edits).some((k) => k.startsWith(state.garment + "|"));
      h += `<details id="silbox" class="sew"${state.silOpen !== false ? " open" : ""}><summary>仕上がりのイメージ（目安）</summary><div class="silsw" role="group" aria-label="図の向き"><button class="tb" data-silb="0" aria-pressed="${!bk}">前</button><button class="tb" data-silb="1" aria-pressed="${bk}">後ろ</button></div>${silhouetteSvg(state.garment, sv, G().ja, bk)}<p class="hint">${esc(si.notes.join("・"))}。欄の値から作った${bk ? "後ろ" : "正面"}の模式図で、型紙の形そのものではありません${edited ? "（点の編集は反映しません）" : ""}。</p></details>`;
    }
    {
      const fr = finishedSizes(state.garment, state.geo, toSend(state.values[state.garment] || {}));
      if (state.garment === "pleat") h += `<p class="hint" id="finnote">仕上がり寸法: プリーツの裾はひだを含む長さで、着たときの幅はひだの開き方で変わるので出しません。</p>`;
      if (fr.length) h += `<details id="finbox" class="sew"${state.finOpen !== false ? " open" : ""}><summary>仕上がり寸法（目安）</summary>${finishedTable(fr)}${easeFixes(fr).length ? `<button type="button" class="tb" id="easefix" style="border-color:var(--line)">ゆとりを標準に戻す</button>` : ""}<button type="button" class="tb" id="fincsv" style="border-color:var(--line)">寸法表を保存（CSV）</button>${state.grade && state.grades ? gradeFinished(fr) : ""}<p class="hint">描いた仕上がり線から測った値です（点の編集も入ります）。ゆとり = 仕上がり − 採寸。縫い代・ひだ・ギャザー・布の伸びは含みません。</p></details>`;
    }
    h += cutList(g.parts);
    const sw = sewSteps(g.parts, state.garment, state.values[state.garment] || {});
    h += `<details id="sewsteps" class="sew"${state.sewOpen ? " open" : ""}><summary>縫う順番（あらまし）</summary><ol>${sw.map((t) => `<li>${esc(t)}</li>`).join("")}</ol><p class="hint">一般的な順番の目安で、仮の決めです。作り方メモにも入ります。</p></details>`;
  }
  const c = checks();
  if (c.length) {
    h += `<h2>縫い合わせのチェック</h2><dl class="kv">`;
    for (const [n, v, lim, note, unit] of c) h += `<dt>${esc(n)}<br><small>${esc(note)}</small></dt><dd style="color:${lim != null && Math.abs(v) > lim ? "var(--cut)" : "inherit"}">${unit === "ratio" ? v.toFixed(2) + " 倍" : (v >= 0 ? "+" : "") + cm1(v) + " cm"}</dd>`;
    h += `</dl><p class="hint">点を動かすと長さが変わります。脇線・衿付けの差が目安（スカート・身頃・衿 0.3 cm、パンツ 0.6 cm）を超えると赤で表示します。</p>`;
  }
  if (state.grade && state.grades) h += `<button class="tb" id="nestpdf" style="border-color:var(--line);margin-top:8px">ネスト図（全サイズ）を PDF で保存</button>`;
  el.innerHTML = h;
  if ($("sewsteps")) $("sewsteps").addEventListener("toggle", (e) => { state.sewOpen = e.target.open; });
  if ($("silbox")) $("silbox").addEventListener("toggle", (e) => { state.silOpen = e.target.open; });
  if ($("finbox")) $("finbox").addEventListener("toggle", (e) => { state.finOpen = e.target.open; });
  if ($("easefix")) $("easefix").addEventListener("click", easeFix);
  if ($("fincsv")) $("fincsv").addEventListener("click", () => save(baseName() + "-sizes.csv", finishedCsv(), "寸法表（CSV）"));
  for (const b of el.querySelectorAll("[data-silb]")) b.addEventListener("click", () => { state.silBack = b.dataset.silb === "1"; propPane(); const f = el.querySelector(`[data-silb="${b.dataset.silb}"]`); if (f) f.focus(); });
  if ($("nestpdf")) $("nestpdf").addEventListener("click", nestPdf);
  if ($("seamv")) $("seamv").addEventListener("change", () => {
    const v = parseFloat($("seamv").value);
    if (!Number.isFinite(v) || v < 0 || v > 6) { msg("縫い代は 0〜6 cm にしてください", true); return; }
    snapshot();
    const m = (state.seams[state.garment] = { ...(state.seams[state.garment] || {}) });
    for (const r of sel.a) m[seamKey(r)] = Math.round(v * 100) / 10;
    rebuild();
  });
  el.querySelectorAll("[data-nat]").forEach((inp) => inp.addEventListener("change", () => {
    const i = +inp.dataset.nat, list = notchList().slice(), n = list[i], { len } = arcInfo(segOf(n).pts);
    const v = parseFloat(inp.value) * 10;
    if (!Number.isFinite(v)) return;
    list[i] = { ...n, t: Math.max(3, Math.min(len - 3, v)) / len };
    setNotches(list);
  }));
  el.querySelectorAll("[data-ndel]").forEach((b) => b.addEventListener("click", () => { const i = +b.dataset.ndel; setNotches(notchList().filter((_, k) => k !== i)); }));
  for (const [id, fromEnd] of [["ncopy0", false], ["ncopy1", true]]) if ($(id)) $(id).addEventListener("click", () => {
    const a = sel.a[0], b = sel.b[0], la = arcInfo(segOf(a).pts).len, lb = arcInfo(segOf(b).pts).len;
    const add = notchList().filter((n) => sameRef(n, a)).map((n) => {
      const s = fromEnd ? la - n.t * la : n.t * la, at = Math.max(3, Math.min(lb - 3, fromEnd ? lb - s : s));
      return { piece: b.piece, ci: b.ci, si: b.si, t: at / lb };
    });
    setNotches([...notchList(), ...add]);
    msg(`合印を ${add.length} 個写しました。`);
  });
  if ($("seamreset")) $("seamreset").addEventListener("click", () => {
    snapshot();
    const m = (state.seams[state.garment] = { ...(state.seams[state.garment] || {}) });
    for (const r of sel.a) delete m[seamKey(r)];
    rebuild();
  });
  const setPt = () => {
    const hd = get(sel.piece).handles[sel.hi];
    const x = parseFloat($("px").value) * 10, y = parseFloat($("py").value) * 10;
    if (!Number.isFinite(x) || !Number.isFinite(y)) return;
    snapshot(); moveHandle(hd, [x, y]); rebuild();
  };
  if ($("px")) { $("px").addEventListener("change", setPt); $("py").addEventListener("change", setPt); }
  if ($("hreset")) $("hreset").addEventListener("click", () => { const hd = get(sel.piece).handles[sel.hi]; snapshot(); moveHandle(hd, hd.orig); rebuild(); });
}
// ---- 出力するパーツ（外したパーツは PDF・DXF・SVG に出さない。用尺・メモ・ネスト図は全部）。このブラウザに残し、作業ファイルには入れない ----
const SKIP_STORE = "appare-craft-web/skip/v1";
state.skip = (() => { try { const d = JSON.parse(localStorage.getItem(SKIP_STORE) || "{}"); const o = {}; for (const [k, v] of Object.entries(d && typeof d === "object" ? d : {})) if (Array.isArray(v)) o[k] = [...new Set(v.filter((x) => typeof x === "string" && x.length <= 60))].slice(0, 60); return o; } catch (e) { return {}; } })();
const skipped = (name) => (state.skip[state.garment] || []).includes(name);
function outCount() { const ps = state.geo ? state.geo.parts : []; return { n: ps.length, m: ps.filter((p) => !skipped(p.name)).length }; }
function setSkip(names, off) {
  const cur = new Set(state.skip[state.garment] || []);
  for (const n of names) if (off) cur.add(n); else cur.delete(n);
  state.skip = { ...state.skip, [state.garment]: [...cur] };
  try { localStorage.setItem(SKIP_STORE, JSON.stringify(state.skip)); } catch (e) { /* 残せなくても使える */ }
  outBadge(); draw();
}
function outBadge() {
  const { n, m } = outCount(), tag = m < n ? `（${m}/${n}）` : "";
  $("pdf").textContent = "PDF（実寸）" + tag; $("dxfsave").textContent = "DXF" + tag; $("svgsave").textContent = "SVG" + tag;
}
const exportParts = () => partsForOps().filter((p) => !skipped(p.name));
// 外したパーツがあるときはファイル名に -part、メッセージに「n パーツのうち m」
function exportTag() { const { n, m } = outCount(); return m < n ? { suffix: "-part", note: `（${n} パーツのうち ${m} を出力）`, en: ` (${m} of ${n} pieces)` } : { suffix: "", note: "", en: "" }; }
const partsForOps = () => state.geo.parts.map(({ name, stitch, cut, darts, grain, notch, labels, userNotch }) => ({ name, stitch, cut, darts, grain, notch: [...notch, ...(userNotch || []).map((u) => u.line)], labels }));
function markPane() {
  const m = state.marker, el = $("mkres");
  if (!m) { el.innerHTML = ""; return; }
  if (m.error) {
    let t = m.error;
    for (const p of (state.geo ? state.geo.parts : [])) t = t.split(p.name).join(p.ja);
    if (/入りません/.test(t)) {
      // 入らないパーツの、生地幅の向き（地の目に直角）の長さを添える（縫い代込み。仮の決め M-07）。
      // 用尺の文だけで、どのパーツがどれだけ長いかが分かる（とても長い丈の前立て・リブなど）
      const hit = /^(.+?)が使える幅 [\d.]+ cm に入りません$/.exec(t);
      const across = (q) => { const g = (q.grain || []).filter((x) => x.length >= 2).map((x) => [x[0], x[x.length - 1]]).sort((x, y) => Math.hypot(y[1][0] - y[0][0], y[1][1] - y[0][1]) - Math.hypot(x[1][0] - x[0][0], x[1][1] - x[0][1]))[0]; if (!g || !(q.cut || []).length) return 0; const [a, b] = g, l = Math.hypot(b[0] - a[0], b[1] - a[1]); if (!(l > 0)) return 0; const pr = q.cut.map((c) => (c[0] * (b[1] - a[1]) - c[1] * (b[0] - a[0])) / l); return Math.max(...pr) - Math.min(...pr); };
      const len = hit ? Math.max(0, ...(state.geo ? state.geo.parts : []).filter((q) => bareJa(q.ja || "") === hit[1]).map(across)) : 0;
      if (len > 0) t += `（${hit[1]}は、生地幅の向きに ${cm1(len)} cm あります。縫い代込み）`;
      const knit = state.garment === "hoodie" || state.garment === "cardigan" || state.garment === "sweat";
      t += $("folded").checked ? "。二つ折りをやめるか、生地幅を広くしてください。" : knit ? "。生地幅を広くするか、丈・身幅を小さくしてください。" : "。生地幅を広くするか、フレアスカートなら広がりの角度を小さくしてください。";
    }
    el.innerHTML = `<p class="warn">${esc(t)}</p>`; return;
  }
  const len = m.length, uw = m.usable;
  const pic = (r, id) => {
    const sc = 280 / Math.max(r.length, 1), uw = r.usable;
    // 柄の繰り返しの格子（薄い線）
    let grid = "";
    const [ra, rc] = r.repeat || [0, 0];
    if (ra > 0) for (let x = 0; x <= r.length; x += ra) grid += `<path d="M${(x * sc).toFixed(1)} 0V${(uw * sc).toFixed(1)}" stroke="var(--mute)" stroke-opacity=".35" stroke-width=".5"/>`;
    if (rc > 0) for (let y = 0; y <= uw; y += rc) grid += `<path d="M0 ${((uw - y) * sc).toFixed(1)}H${(r.length * sc).toFixed(1)}" stroke="var(--mute)" stroke-opacity=".35" stroke-width=".5"/>`;
    // 二つ折りは下の辺が折り山（太い線）
    const fold = r.folded ? `<path d="M0 ${(uw * sc).toFixed(1)}H${(r.length * sc).toFixed(1)}" stroke="var(--ink)" stroke-width="1.6"/>` : "";
    const svg = grid + fold + r.placed.map((p) => `<path d="${p.outline.map((q, i) => (i ? "L" : "M") + (q[0] * sc).toFixed(1) + " " + ((uw - q[1]) * sc).toFixed(1)).join("")}Z" fill="var(--sel)" fill-opacity=".18" stroke="var(--sel)" stroke-width=".8"/>`).join("");
    return `<svg id="${id}" class="mkpic" viewBox="-2 -2 ${(r.length * sc + 4).toFixed(0)} ${(uw * sc + 4).toFixed(0)}"><rect x="0" y="0" width="${(r.length * sc).toFixed(1)}" height="${(uw * sc).toFixed(1)}" fill="none" stroke="var(--mute)" stroke-dasharray="3 2"/>${svg}</svg>`;
  };
  const kv = (r) => `<dl class="kv"><dt>並べた長さ</dt><dd>${cm1(r.length)} cm</dd><dt>生地の使用率</dt><dd>${(r.efficiency * 100).toFixed(0)}%</dd><dt>${r.folded ? "置いた数（2 層で裁つ）" : "パーツの枚数"}</dt><dd>${r.placed.length}</dd></dl>`;
  let lh = "";
  if (m.lining) {
    const L = m.lining;
    lh = `<h2>裏地の用尺（生地幅 ${esc(L.width)} cm）</h2>`;
    if (L.error) {
      let t = L.error;
      for (const p of (state.geo ? state.geo.parts : [])) t = t.split(p.name).join(p.ja);
      lh += `<p class="warn">${esc(t)}。裏地の生地幅を広くしてください。</p>`;
    } else lh += `<div class="res">${L.meters.toFixed(1)} m</div>` + kv(L) + pic(L, "mklin") + `<button class="tb" id="mklpdf" style="border-color:var(--line)">裏地のマーキング図を PDF で保存</button>`;
  }
  if (m.fusible) {
    const F = m.fusible;
    lh += `<h2>接着芯の用尺（芯の幅 ${esc(F.width)} cm）</h2>`;
    if (F.error) {
      let t = F.error;
      for (const p of (state.geo ? state.geo.parts : [])) t = t.split(p.name).join(p.ja);
      lh += `<p class="warn">${esc(t)}。芯の幅を広くしてください。</p>`;
    } else lh += `<div class="res">${F.meters.toFixed(1)} m</div>` + kv(F) + pic(F, "mkfus") + `<button class="tb" id="mkfpdf" style="border-color:var(--line)">芯のマーキング図を PDF で保存</button>`;
  }
  const ja = (n) => { const p = state.geo && state.geo.parts.find((q) => q.name === n); return p ? p.ja : n; };
  const fold = m.folded ? `<p class="note">二つ折り（下の辺が折り山）。1 回で 2 枚、輪のパーツは折り山に付けて 1 枚。${(() => {
    // 輪で裁つことにした 1 枚だけのパーツ（長方形のスカート・T シャツの身頃など）: 幅が広くて入らないもの（R-17）と、入るけれど輪のほうが用尺が短い（同じ）もの（M-08）
    const short = m.fold_shorter || [], wide = (m.auto_fold || []).filter((n) => !short.includes(n)), names = (a) => esc(a.map(ja).join("・"));
    const how = "型紙を中心で半分に折り、中心の線を折り山に合わせて輪で裁ちます（図は半分の形、仮の決め）。";
    const two = m.two_layer_meters;
    return (wide.length ? `${names(wide)}は 1 枚が使える幅（${cm1(m.usable)} cm）より広いので、${how}` : "")
      + (short.length ? `${names(short)}は、2 層で置くより${two == null ? "並べやすい" : two > m.meters ? `用尺が短い（2 層では ${two.toFixed(1)} m）` : "布の無駄が少ない（用尺は同じ、余分の 1 枚を裁たない）"}ので、${how}` : "");
  })()}${m.spare.length ? `${esc(m.spare.map(ja).join("・"))}は 1 枚余分に裁てます（使いません）。` : ""}</p>` : "";
  const plain = m.plain_meters != null ? `<p class="note">柄合わせなしなら ${m.plain_meters.toFixed(1)} m（柄合わせで +${(m.meters - m.plain_meters).toFixed(1)} m）。</p>` : "";
  el.innerHTML = `<div class="${m.stale ? "stale" : ""}"><div class="res">${m.meters.toFixed(1)} m</div>` + fold + plain + kv(m) + pic(m, "mk") +
    (m.stale ? `<p class="warn">型紙が変わりました。もう一度計算してください。</p>` : "") +
    `<button class="tb" id="mkpdf" style="border-color:var(--line)">マーキング図を PDF で保存</button>` + lh + `</div>`;
  $("mkpdf").addEventListener("click", () => save(`marker-${state.garment}-${$("fw").value}cm${m.folded ? "-folded" : ""}.pdf`, fromB64(m.pdf), "マーキング図の PDF"));
  if ($("mkfpdf")) $("mkfpdf").addEventListener("click", () => save(`marker-fusible-${state.garment}-${m.fusible.width}cm.pdf`, fromB64(m.fusible.pdf), "芯のマーキング図の PDF"));
  if ($("mklpdf")) $("mklpdf").addEventListener("click", () => save(`marker-lining-${state.garment}-${m.lining.width}cm.pdf`, fromB64(m.lining.pdf), "裏地のマーキング図の PDF"));
}

// ---- 編集 ----
function moveHandle(h, to) {
  const d = [to[0] - h.orig[0], to[1] - h.orig[1]];
  const zero = Math.hypot(d[0], d[1]) < 1e-9;
  for (const [i, j] of h.refs) { const k = ekey(h.piece, i, j); if (zero) delete state.edits[k]; else state.edits[k] = d; }
}
// 作業全体（アイテム、号、採寸値、点の編集）。元に戻す・保存・自動保存はこれを単位にする。
// B-31 より前のファイル・自動保存の編集を、A ラインとワンピースのスカートの縫い代の元線の脇に 1 点（出来上がりの裾の角）
// 増えた形に合わせる: 元線の脇の上の点の編集を 1 つ後ろへ、増えた角には出来上がり線の角の編集を写す
// [アイテム, パーツ名, 元線の脇の線, 出来上がり線の角（線, 点）]。ヨーク・巻きのときは線の並びが違うので写さない。
// ワンピースは広がり（skirt_flare）があるときだけ形が変わる
const HEM_FOLD = [
  ...["FrontSkirt", "BackSkirt", "FrontSkirtLining", "BackSkirtLining"].map((p) => ["aline", p, 6, 1, 0]),
  ...["DressFrontSkirt", "DressBackSkirt", "DressFrontLining", "DressBackLining"].map((p) => ["dress", p, 5, 1, 0]),
  ...["DressFrontSkirt", "DressFrontLining"].map((p) => ["dress", p, 7, 3, 1]),
];
function migrateHemFold(edits, values) {
  const av = (values && values.aline) || {}, dv = (values && values.dress) || {};
  for (const [g, p, i, si, sj] of HEM_FOLD) {
    if (g === "aline" && (av.yoke_depth > 0 || av.wrap_overlap > 0)) continue;
    if (g === "dress" && !(dv.skirt_flare > 0)) continue;
    const k = (j) => `${g}|${p}|${i}|${j}`;
    const old = k(1);
    if (!edits[old] && !edits[`${g}|${p}|${si}|${sj}`]) continue;
    const moved = edits[old];
    delete edits[old];
    if (moved) edits[k(2)] = moved;
    const corner = edits[`${g}|${p}|${si}|${sj}`];
    if (corner) edits[k(1)] = corner.slice();
  }
}
const docOf = () => ({ app: "appare-craft-web", version: 1, hemFold: 1, garment: state.garment, size: state.size, sizeFrom: state.sizeFrom || {}, values: state.values, edits: state.edits, seams: state.seams, notches: state.notches, pops: state.pops, layers: state.layers, grade: state.grade });
function snapshot() { state.undo.push(JSON.stringify(docOf())); if (state.undo.length > 200) state.undo.shift(); state.redo = []; }
function undoRedo(from, to) { if (!from.length) return; to.push(JSON.stringify(docOf())); applyDoc(JSON.parse(from.pop())); }
// 読み込んだ作業を検証して当てはめる。通らなければ false。
function cleanDoc(d) {
  if (!d || typeof d !== "object" || d.app !== "appare-craft-web" || d.version !== 1) return null;
  const ids = state.meta.garments.map((g) => g.id);
  const out = { garment: ids.includes(d.garment) ? d.garment : ids[0], size: {}, values: {}, edits: {}, seams: {}, notches: {}, pops: {}, layers: { ...state.layers }, grade: !!d.grade };
  for (const g of state.meta.garments) {
    const s = d.size && d.size[g.id];
    if (typeof s === "string" && (s === "custom" || g.sizes.some((r) => r.name === s))) out.size[g.id] = s;
    // 自分の寸法の元の号（子どもの扱いを続けるため）。表にない名前は捨てる
    const sf = d.sizeFrom && d.sizeFrom[g.id];
    if (typeof sf === "string" && g.sizes.some((r) => r.name === sf)) (out.sizeFrom = out.sizeFrom || {})[g.id] = sf;
    const v = d.values && d.values[g.id];
    if (v && typeof v === "object") {
      const vv = {};
      for (const f of g.fields) if (Number.isFinite(v[f.name])) vv[f.name] = v[f.name];
      out.values[g.id] = vv;
    }
  }
  for (const [k, v] of Object.entries(d.edits || {})) {
    const parts = k.split("|");
    if (parts.length === 4 && ids.includes(parts[0]) && Array.isArray(v) && v.length === 2 && v.every(Number.isFinite)) out.edits[k] = [v[0], v[1]];
  }
  if (!d.hemFold) migrateHemFold(out.edits, d.values);
  for (const [k] of LAYERS) if (d.layers && typeof d.layers[k] === "boolean") out.layers[k] = d.layers[k];
  for (const [g, m] of Object.entries(d.seams && typeof d.seams === "object" ? d.seams : {})) {
    if (!ids.includes(g) || !m || typeof m !== "object") continue;
    for (const [k, v] of Object.entries(m)) {
      const p = k.split("|");
      if (p.length === 3 && /^\d+$/.test(p[1]) && /^\d+$/.test(p[2]) && Number.isFinite(v) && v >= 0 && v <= 60) (out.seams[g] = out.seams[g] || {})[k] = v;
    }
  }
  for (const [g, list] of Object.entries(d.notches && typeof d.notches === "object" ? d.notches : {})) {
    if (!ids.includes(g) || !Array.isArray(list)) continue;
    const ok = list.filter((n) => n && typeof n.piece === "string" && Number.isInteger(n.ci) && n.ci >= 0 && Number.isInteger(n.si) && n.si >= 0 && Number.isFinite(n.t) && n.t >= 0 && n.t <= 1).slice(0, 500);
    if (ok.length) out.notches[g] = ok.map(({ piece, ci, si, t }) => ({ piece, ci, si, t }));
  }
  const isInt = (v) => Number.isInteger(v) && v >= 0;
  for (const [g, list] of Object.entries(d.pops && typeof d.pops === "object" ? d.pops : {})) {
    if (!ids.includes(g) || !Array.isArray(list)) continue;
    const ok = list.filter((o) => o && (o.op === "ins" || o.op === "del") && typeof o.piece === "string" && Array.isArray(o.paths) && o.paths.length >= 1 && o.paths.length <= 8 &&
      o.paths.every((e) => e && isInt(e.i) && isInt(e.j) && isInt(e.n) && e.n >= 2 && (o.op === "del" || (Number.isInteger(e.s) && e.s >= 1 && e.s < PER)))).slice(0, 300);
    if (ok.length) out.pops[g] = ok.map((o) => ({ op: o.op, piece: o.piece, paths: o.paths.map((e) => (o.op === "ins" ? { i: e.i, j: e.j, s: e.s, n: e.n } : { i: e.i, j: e.j, n: e.n })) }));
  }
  return out;
}
function applyDoc(d) {
  state.garment = d.garment; state.size = d.size; state.sizeFrom = d.sizeFrom || {}; state.values = d.values; state.edits = d.edits; state.seams = d.seams || {}; state.notches = d.notches || {}; state.pops = d.pops || {};
  state.layers = d.layers || state.layers; state.grade = !!d.grade; state.style = null;
  state.sel = null; state.measure = []; state.marker = null;
  $("garment").value = state.garment;
  $("grade").setAttribute("aria-pressed", String(state.grade));
  layersPane(); patternPane();
  if (!redraft()) {
    // 製図できない値なら、このアイテムの値を既定に戻す
    state.values[state.garment] = {}; delete state.size[state.garment];
    patternPane(); redraft();
  }
  markPane();
}
let saveTimer = null;
function autosave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => { try { localStorage.setItem(STORE, JSON.stringify(docOf())); } catch (e) { /* 保存できない表示では何もしない */ } }, 500);
}
const STORE = "appare-craft-web/v1";
function msg(t, err) { $("msg").textContent = t; $("msg").className = err ? "err" : ""; }

// ---- 操作 ----
let drag = null, space = false;
// 指で押したときは当たり判定を広げる（HIT 倍）
let HIT = 1;
const pt = (e) => { const b = cv.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
function nearestHandle(sx, sy, r = 10 * HIT) {
  let best = null, bd = r;
  state.geo.parts.forEach((p) => p.handles.forEach((h) => { const [x, y] = toScreen(h.pos); const d = Math.hypot(x - sx, y - sy); if (d < bd) { bd = d; best = h; } }));
  return best;
}
function press(e, sx, sy) {
  if (state.tool === "pan" || space || e.button === 1) { drag = { kind: "pan", sx, sy, cx: state.view.cx, cy: state.view.cy }; cv.style.cursor = "grabbing"; return; }
  if (state.tool === "measure") {
    const h = nearestHandle(sx, sy);
    const w = h ? h.pos.slice() : toWorld(sx, sy);
    state.measure = state.measure.length !== 1 ? [w] : [state.measure[0], w];
    draw(); return;
  }
  if (state.tool === "point") { pointTool(e, sx, sy); return; }
  if (state.tool === "notch") {
    // 自分の合印の近くなら消す、仕上がり線の近くなら足す
    let hit = null, hd = 8 * HIT;
    for (const p of state.geo.parts) for (const un of p.userNotch || []) {
      const [x, y] = toScreen(un.pos), d = Math.hypot(x - sx, y - sy);
      if (d < hd) { hd = d; hit = un; }
    }
    if (hit) { setNotches(notchList().filter((_, i) => i !== hit.idx)); msg("合印を消しました。"); return; }
    const ln = hitLine(sx, sy);
    if (!ln) { drag = { kind: "pan", sx, sy, cx: state.view.cx, cy: state.view.cy }; return; }
    const sg = segOf(ln), { len } = arcInfo(sg.pts);
    if (len < 8) { msg("短すぎる線には合印を付けられません。", true); return; }
    let at = arcOf(sg.pts, toWorld(sx, sy));
    if (!e.shiftKey) at = Math.round(at / 5) * 5;
    at = Math.max(3, Math.min(len - 3, at));
    setNotches([...notchList(), { ...ln, t: at / len }]);
    msg(`合印を足しました: 線の始点から ${cm1(at)} cm（全長 ${cm1(len)} cm）。もう一度クリックすると消えます。`);
    return;
  }
  const t = e.target;
  if (t.dataset && t.dataset.h) {
    const [pi, hi] = t.dataset.h.split(":").map(Number);
    const r = state.geo.parts[pi];
    state.sel = { kind: "handle", piece: r.name, hi };
    snapshot();
    drag = { kind: "handle", h: r.handles[hi], moved: false };
    showTab("prop"); draw(); propPane(); return;
  }
  const ln = hitLine(sx, sy);
  const addKey = e.shiftKey || e.altKey;
  if (ln) {
    const cur = state.sel && state.sel.kind === "line" ? state.sel : null;
    if (cur && addKey) {
      const grp = e.altKey ? "b" : "a", other = e.altKey ? "a" : "b";
      cur[other] = cur[other].filter((r) => !sameRef(r, ln));
      const had = cur[grp].some((r) => sameRef(r, ln));
      cur[grp] = had ? cur[grp].filter((r) => !sameRef(r, ln)) : [...cur[grp], ln];
      if (!cur.a.length && !cur.b.length) state.sel = null;
    } else state.sel = e.altKey ? { kind: "line", a: [], b: [ln] } : { kind: "line", a: [ln], b: [] };
    showTab("prop"); draw(); propPane(); return;
  }
  if (t.dataset && t.dataset.piece) { state.sel = { kind: "piece", piece: t.dataset.piece }; showTab("prop"); }
  else {
    if (!(addKey && state.sel && state.sel.kind === "line")) state.sel = null;
    drag = { kind: "pan", sx, sy, cx: state.view.cx, cy: state.view.cy };
  }
  draw(); propPane();
}
// ---- 指の操作: 1 本指は動かすと移動（点の近くなら点を動かす）、動かさずに離すとタップ（マウスのクリックと同じ）。
// 2 本指はピンチで拡大縮小と移動。2 本目が来たら 1 本目の操作は取り消す ----
const touches = new Map();
let tap = null, pinch = null, pinchLift = false;
const SLOP = 6, TOUCH_HIT = 2.4;
function handleAt(sx, sy, r) {
  if (!state.layers.handle) return null;
  let best = null, bd = r;
  state.geo.parts.forEach((p, pi) => p.handles.forEach((h, hi) => { const [x, y] = toScreen(h.pos); const d = Math.hypot(x - sx, y - sy); if (d < bd) { bd = d; best = { pi, hi }; } }));
  return best;
}
function cancelTouchDrag() {
  if (drag && drag.kind === "handle") {
    if (drag.moved) { moveHandle(drag.h, drag.start); rebuild(); }
    state.undo.pop();
  }
  drag = null;
}
function touchDown(e, sx, sy) {
  touches.set(e.pointerId, [sx, sy]);
  if (touches.size === 2) {
    cancelTouchDrag(); tap = null; pinchLift = true;
    const [a, b] = [...touches.values()];
    pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, m: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] };
    return;
  }
  if (touches.size === 1 && !pinchLift) tap = { id: e.pointerId, sx, sy, moved: false };
}
function touchMove(e, sx, sy) {
  if (!touches.has(e.pointerId)) return false;
  touches.set(e.pointerId, [sx, sy]);
  if (pinch) {
    if (touches.size < 2) return true;
    const [a, b] = [...touches.values()];
    const d = Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    zoomAt(m[0], m[1], d / pinch.d);
    state.view.cx -= (m[0] - pinch.m[0]) / state.view.s; state.view.cy += (m[1] - pinch.m[1]) / state.view.s;
    pinch = { d, m }; draw();
    return true;
  }
  if (tap && tap.id === e.pointerId && !tap.moved) {
    if (Math.hypot(sx - tap.sx, sy - tap.sy) < SLOP) return true;
    tap.moved = true;
    const hh = state.tool === "select" ? handleAt(tap.sx, tap.sy, 10 * TOUCH_HIT) : null;
    if (hh) {
      const r = state.geo.parts[hh.pi], h = r.handles[hh.hi];
      state.sel = { kind: "handle", piece: r.name, hi: hh.hi };
      snapshot();
      drag = { kind: "handle", h, moved: false, start: h.pos.slice(), id: e.pointerId };
      showTab("prop"); propPane();
    } else drag = { kind: "pan", sx: tap.sx, sy: tap.sy, cx: state.view.cx, cy: state.view.cy, id: e.pointerId };
  }
  return false;
}
function touchUp(e) {
  if (!touches.has(e.pointerId)) return;
  touches.delete(e.pointerId);
  if (touches.size < 2) pinch = null;
  if (tap && tap.id === e.pointerId && !tap.moved && !pinchLift && e.type === "pointerup") {
    // タップ: 広い当たり判定で、マウスのクリックと同じことをする
    HIT = TOUCH_HIT;
    try {
      const hh = handleAt(tap.sx, tap.sy, 10 * TOUCH_HIT);
      const target = hh ? { dataset: { h: `${hh.pi}:${hh.hi}` } } : document.elementFromPoint(e.clientX, e.clientY) || cv;
      press({ target, shiftKey: false, altKey: false, button: 0, pointerId: e.pointerId }, tap.sx, tap.sy);
    } finally { HIT = 1; }
    if (drag) endDrag();
  }
  if (tap && tap.id === e.pointerId) tap = null;
  if (drag && drag.id === e.pointerId) endDrag();
  if (touches.size === 0) pinchLift = false;
}
cv.addEventListener("pointerdown", (e) => {
  if (!state.geo) return;
  const [sx, sy] = pt(e);
  cv.setPointerCapture(e.pointerId);
  if (e.pointerType === "touch") { touchDown(e, sx, sy); return; }
  press(e, sx, sy);
  if (drag && drag.id === undefined) drag.id = e.pointerId;
});
cv.addEventListener("pointermove", (e) => {
  if (!state.geo) return;
  const [sx, sy] = pt(e);
  if (e.pointerType === "touch" && touchMove(e, sx, sy)) return;
  if (drag && drag.id !== undefined && drag.id !== e.pointerId) return;
  const w = toWorld(sx, sy);
  $("sx").textContent = cm1(w[0]) + " cm"; $("sy").textContent = cm1(w[1]) + " cm";
  if (state.tool === "measure" && state.measure.length === 1) { const h = nearestHandle(sx, sy); state.hover = h ? h.pos : w; draw(); }
  if (!drag) return;
  if (drag.kind === "pan") {
    state.view.cx = drag.cx - (sx - drag.sx) / state.view.s; state.view.cy = drag.cy + (sy - drag.sy) / state.view.s; draw();
  } else if (drag.kind === "handle") {
    const to = e.shiftKey ? w : [Math.round(w[0]), Math.round(w[1])];
    drag.moved = true;
    moveHandle(drag.h, to);
    rebuild(true);
    msg(`点を移動中: 製図位置から ${cm1(to[0] - drag.h.orig[0])}, ${cm1(to[1] - drag.h.orig[1])} cm`);
  }
});
const endDrag = () => {
  if (drag && drag.kind === "handle") {
    if (!drag.moved) state.undo.pop();
    rebuild();
    msg(TOOL_HINT.select);
  }
  drag = null; cv.style.cursor = state.tool === "pan" ? "grab" : state.tool === "measure" || state.tool === "notch" || state.tool === "point" ? "crosshair" : "";
};
const pointerEnd = (e) => {
  if (e.pointerType === "touch") { touchUp(e); return; }
  if (!drag || drag.id === undefined || drag.id === e.pointerId) endDrag();
};
cv.addEventListener("pointerup", pointerEnd);
cv.addEventListener("pointercancel", pointerEnd);
$("wrap").addEventListener("gesturestart", (e) => e.preventDefault());
cv.addEventListener("wheel", (e) => { e.preventDefault(); const [sx, sy] = pt(e); zoomAt(sx, sy, Math.exp(-e.deltaY * 0.0015)); }, { passive: false });
function zoomAt(sx, sy, k) {
  const before = toWorld(sx, sy);
  state.view.s = Math.min(20, Math.max(0.05, state.view.s * k));
  const after = toWorld(sx, sy);
  state.view.cx += before[0] - after[0]; state.view.cy += before[1] - after[1];
  draw();
}
$("zin").addEventListener("click", () => zoomAt(W / 2, H / 2, 1.25));
$("zout").addEventListener("click", () => zoomAt(W / 2, H / 2, 0.8));
$("fit").addEventListener("click", fit);
$("undo").addEventListener("click", () => undoRedo(state.undo, state.redo));
$("redo").addEventListener("click", () => undoRedo(state.redo, state.undo));
$("reset").addEventListener("click", () => {
  const mine = Object.keys(state.edits).filter((k) => k.startsWith(state.garment + "|"));
  const ops = (state.pops[state.garment] || []).length;
  if (!mine.length && !ops) return;
  snapshot(); for (const k of mine) delete state.edits[k];
  state.pops = { ...state.pops, [state.garment]: [] }; state.sel = null;
  redraft(); msg("このアイテムの点の編集と、足した・消した点をすべて取り消しました（元に戻すで復元できます）。");
});

const TOOL_JA = { select: "選択", pan: "画面の移動", measure: "計測", notch: "合印", point: "点の追加・削除" };
// 点の追加・削除: 曲線の上をクリックで足す、曲線の途中の編集点をクリックで消す
function pointTool(e, sx, sy) {
  const draftPiece = (name) => state.draft.pieces.find((p) => p.name === name);
  const t = e.target;
  if (t.dataset && t.dataset.h) {
    const [pi, hi] = t.dataset.h.split(":").map(Number);
    const part = state.geo.parts[pi], h = part.handles[hi], dp = draftPiece(part.name);
    const paths = [];
    for (const [i, j] of h.refs) {
      const p = dp.paths[i];
      if (p.kind !== "spline" || (p.role !== "Stitch" && p.role !== "AllowanceBase")) { msg("この点は曲線以外の線（直線・ダーツ・合印）ともつながっているので消せません。", true); return; }
      if (j === 0 || j === p.pts.length - 1) { msg("曲線の端の点は消せません（隣の線とつながっています）。", true); return; }
      if (p.pts.length <= 3) { msg("曲線には点が 3 つ以上必要なので、これ以上消せません。", true); return; }
      paths.push({ i, j, n: p.pts.length });
    }
    if (!paths.some((x) => dp.paths[x.i].role === "Stitch")) { msg("仕上がり線の点だけ消せます。", true); return; }
    snapshot();
    for (const x of paths) shiftEdits(part.name, x.i, x.j, false);
    state.pops = { ...state.pops, [state.garment]: [...(state.pops[state.garment] || []), { op: "del", piece: part.name, paths }] };
    state.sel = null; redraft(); msg("点を消しました。");
    return;
  }
  const ln = hitLine(sx, sy);
  if (!ln) { drag = { kind: "pan", sx, sy, cx: state.view.cx, cy: state.view.cy }; return; }
  const part = state.geo.parts.find((p) => p.name === ln.piece), dp = draftPiece(ln.piece);
  const stitchIdx = dp.paths.map((p, i) => [p, i]).filter(([p]) => p.role === "Stitch").map(([, i]) => i);
  const i = stitchIdx[ln.ci], path = dp.paths[i];
  if (!path || path.kind !== "spline") { msg("点を足せるのは曲線だけです（直線には足せません）。", true); return; }
  // クリックに近い標本点 → 区間 j と目 s（2〜22）
  const pts = part.curves[ln.ci].segs[0].pts, w = toWorld(sx, sy);
  let k = 0, bd = Infinity;
  pts.forEach((q, kk) => { const d = Math.hypot(q[0] - w[0], q[1] - w[1]); if (d < bd) { bd = d; k = kk; } });
  let j = Math.min(Math.floor(k / PER), path.pts.length - 2), s = k - j * PER;
  s = Math.max(2, Math.min(PER - 2, s));
  const target = pts[j * PER + s];
  const n = path.pts.length;
  const entries = [{ i, j, s, n }];
  // 縫い代の元線の写し（同じ点の数で、対応する点がすべて 80 mm 以内。向きが逆なら逆の番号）
  dp.paths.forEach((p, i2) => {
    if (p.role !== "AllowanceBase" || p.kind !== "spline" || p.pts.length !== n) return;
    const near = (rev) => p.pts.every((q, m) => { const r = path.pts[rev ? n - 1 - m : m]; return Math.hypot(q[0] - r[0], q[1] - r[1]) < 80; });
    if (near(false)) entries.push({ i: i2, j, s, n });
    else if (near(true)) entries.push({ i: i2, j: n - 2 - j, s: PER - s, n });
  });
  snapshot();
  for (const x of entries) shiftEdits(part.name, x.i, x.j + 1, true);
  state.pops = { ...state.pops, [state.garment]: [...(state.pops[state.garment] || []), { op: "ins", piece: part.name, paths: entries }] };
  state.sel = null; redraft();
  // 足した点を、クリックした（編集後の）曲線の位置へ
  const np = state.geo.parts.find((p) => p.name === part.name);
  const nh = np && np.handles.find((hh) => hh.refs.some(([a, b]) => a === i && b === j + 1));
  if (nh && Math.hypot(nh.pos[0] - target[0], nh.pos[1] - target[1]) > 1e-6) { moveHandle(nh, target); rebuild(); }
  msg("点を足しました。ドラッグして形を直せます。編集点をクリックすると消せます。");
}
const TOOL_HINT = { select: "点（□）をドラッグすると線を直せます（Shift で 1 mm スナップを外す）。線をクリックすると長さが出ます。", pan: "ドラッグで画面を動かします。ホイールで拡大縮小。", point: "曲線の上をクリックすると点を足し、曲線の途中の編集点（□）をクリックすると消します。", notch: "仕上がり線をクリックすると合印を足します（5 mm 単位、Shift で自由）。合印をもう一度クリックすると消えます。", measure: "2 点をクリックすると距離を測ります。編集点の近くでは点に吸い付きます。Esc で消去。" };
function setTool(t) {
  state.tool = t; state.measure = []; state.hover = null;
  document.querySelectorAll("#tools button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.tool === t)));
  $("st").textContent = TOOL_JA[t]; msg(TOOL_HINT[t]);
  cv.style.cursor = t === "pan" ? "grab" : t === "measure" || t === "notch" || t === "point" ? "crosshair" : "";
  draw();
}
document.querySelectorAll("#tools button").forEach((b) => b.addEventListener("click", () => setTool(b.dataset.tool)));
const typing = () => { const a = document.activeElement; return a && (a.tagName === "INPUT" || a.tagName === "SELECT" || a.tagName === "TEXTAREA"); };
// 使い方のダイアログ（? キーかボタン）。開いている間はキャンバスのショートカットを止める
$("fields").addEventListener("focusin", (e) => { const f = e.target.dataset && e.target.dataset.f; if (f && MEASURE_HOW[f]) showHow(f); });
$("howlist").innerHTML = Object.entries(MEASURE_HOW).map(([k, t]) => `<dt>${esc({ waist: "ウエスト", hip: "ヒップ", hip_depth: "腰丈", length: "丈（スカート・パンツ）", skirt_length: "スカート丈（ワンピース）", bust: "胸囲", back_length: "背丈", shoulder_width: "肩幅", neck: "首回り", sleeve_length: "袖丈", crotch_depth: "股上" }[k])}</dt><dd>${esc(t)}</dd>`).join("") + `<dt>共通</dt><dd>${esc(HOW_NOTE)}</dd>`;
const helpDlg = $("helpdlg");
const openHelp = () => { if (!helpDlg.open) helpDlg.showModal(); };
$("help").addEventListener("click", openHelp);
$("helpclose").addEventListener("click", () => helpDlg.close());
helpDlg.addEventListener("click", (e) => { if (e.target === helpDlg) helpDlg.close(); });
window.addEventListener("keydown", (e) => {
  if (document.querySelector("dialog[open]")) return;
  if (typing()) return;
  if (e.key === "?") { e.preventDefault(); openHelp(); return; }
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === "z") { e.preventDefault(); e.shiftKey ? undoRedo(state.redo, state.undo) : undoRedo(state.undo, state.redo); return; }
  if (mod && e.key.toLowerCase() === "y") { e.preventDefault(); undoRedo(state.redo, state.undo); return; }
  if (mod) return;
  const k = e.key.toLowerCase();
  if (k === "v") setTool("select"); else if (k === "h") setTool("pan"); else if (k === "m") setTool("measure"); else if (k === "n") setTool("notch"); else if (k === "p") setTool("point"); else if (k === "f") fit();
  else if (e.key === "Escape") { state.measure = []; state.sel = null; draw(); propPane(); }
  else if (e.key === " ") { space = true; cv.style.cursor = "grab"; e.preventDefault(); }
});
window.addEventListener("keyup", (e) => { if (e.key === " ") { space = false; cv.style.cursor = ""; } });

function showTab(t) {
  document.querySelectorAll(".tabs button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.tab === t)));
  for (const n of ["pat", "lay", "prop", "mark"]) $("tab-" + n).hidden = n !== t;
}
document.querySelectorAll(".tabs button").forEach((b) => b.addEventListener("click", () => showTab(b.dataset.tab)));
$("tab-lay").addEventListener("change", (e) => { const k = e.target.dataset.layer; if (k) { state.layers[k] = e.target.checked; draw(); autosave(); } });

$("garment").addEventListener("change", () => {
  state.garment = $("garment").value; state.style = null; state.sel = null; state.measure = []; state.marker = null;
  patternPane(); redraft(); fit(); markPane();
});
$("size").addEventListener("change", () => { const prev = state.size[state.garment] || defSize(G()); state.size[state.garment] = $("size").value; applySize($("size").value, prev); if ($("f-dartless")) shapeToggled("dartless", DARTLESS_PIECES, "身頃のウエスト"); if ($("f-shirt_yoke")) shapeToggled("shirt_yoke", ["BackBodice", "ShirtYoke"], "後ろ身頃"); if ($("f-front_yoke")) shapeToggled("front_yoke", FRONT_YOKE_PIECES, "前の肩"); if ($("f-shirttail")) shapeToggled("shirttail", ["FrontBodice", "BackBodice"], "裾"); if ($("f-front_placket")) shapeToggled("front_placket", PLACKET_PIECES, "前あき"); redraft(); });
$("fields").addEventListener("click", (e) => {
  const sm = e.target.closest("summary");
  if (sm) { const d = sm.parentElement; state.open = { ...state.open, [d.dataset.grp]: !d.open }; return; }
  const b = e.target.closest("[data-preset]"); if (b) sleevePreset(b.dataset.preset);
  const pb = e.target.closest("[data-ppreset]"); if (pb) pantsPreset(pb.dataset.ppreset);
  const lb = e.target.closest("[data-lpreset]"); if (lb) skirtPreset(lb.dataset.lpreset);
});
$("fields").addEventListener("input", (e) => {
  // 帽子（仮の決め Z-12）は、頭まわりを直すと自分の寸法になる（号の表が頭まわりの表なので）
  // スタイ（仮の決め ST-12）は、首回りを直すと自分の寸法になる
  if (["waist", "hip", "bust"].includes(e.target.dataset.f) || ((state.garment === "hat" || state.garment === "tulip" || state.garment === "babyhat") && e.target.dataset.f === "head") || (state.garment === "stai" && e.target.dataset.f === "neck")) {
    const was = state.size[state.garment] || defSize(G());
    if (was !== "custom") state.sizeFrom = { ...(state.sizeFrom || {}), [state.garment]: was };
    $("size").value = "custom"; state.size[state.garment] = "custom";
  }
  for (const [f, pieces, what, cut] of SHAPE_TOGGLES) if (e.target.dataset.f === f) shapeToggled(f, pieces, what, cut);
  redraft();
});
$("mkrun").addEventListener("click", () => {
  if (!state.geo) return;
  const rp = [parseFloat($("rpa").value) || 0, parseFloat($("rpc").value) || 0].map((v) => Math.round(v * 100) / 10);
  const r = call({ op: "marker", parts: partsForOps(), fabric_width: parseFloat($("fw").value) * 10, one_way: $("oneway").checked, folded: $("folded").checked, repeat: rp, match: (state.draft && state.draft.fit && state.draft.fit.match) || {} });
  state.marker = r.ok ? { ...r, repeat: rp } : { error: r.reason };
  if (state.marker.error == null && state.geo.parts.some((p) => p.name.endsWith("Lining"))) {
    // 裏地は別の生地: 裏地のパーツだけを、裏地の生地幅に向き自由で並べる
    const lw = $("lfw").value, L = call({ op: "marker", parts: partsForOps(), fabric_width: parseFloat(lw) * 10, one_way: false, lining: true });
    state.marker.lining = L.ok ? { ...L, width: lw } : { error: L.reason, width: lw };
  }
  if (state.marker.error == null && state.geo.parts.some((p) => p.fusn)) {
    // 接着芯: 芯を貼るパーツだけを、芯の幅に向き自由で並べる
    const fw = $("ifw").value, F = call({ op: "marker", parts: partsForOps(), fabric_width: parseFloat(fw) * 10, one_way: false, fusible: true });
    state.marker.fusible = F.ok ? { ...F, width: fw } : { error: F.reason, width: fw };
  }
  markPane();
});

// ---- 保存 ----
function baseName() { return `${state.garment}-${$("size").value}`; }
async function save(filename, data, what) {
  try {
    const dl = window.claude && typeof window.claude.use === "function" ? await window.claude.use("downloads") : undefined;
    if (dl) { await dl.save({ filename, data }); msg(`${what}を保存しました。`); return; }
    if (dl === null) { msg("この表示では保存できません。claude.ai で開くと保存できます。", true); return; }
    const url = URL.createObjectURL(new Blob([data]));
    const a = document.createElement("a"); a.href = url; a.download = filename; document.body.append(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 2000); msg(`${what}を保存しました。`);
  } catch (e) {
    if (e && e.code === "declined") msg("保存を取りやめました。"); else msg(`保存できませんでした（${(e && (e.code || e.message)) || "不明なエラー"}）。`, true);
  }
}
// 印刷の紙（このブラウザに残す。作業ファイルには入れない）
const PAPERS = { a4: ["a4", 0, ""], a4o: ["a4", 10, "-a4-glue"], a3: ["a3", 0, "-a3"], a3o: ["a3", 10, "-a3-glue"], single: ["single", 0, "-large"] };
const PAPER_STORE = "appare-craft-web/paper/v1";
function paperOpts() { const [paper, overlap] = PAPERS[$("paper").value] || PAPERS.a4; return { paper, overlap }; }
const paperSuffix = () => (PAPERS[$("paper").value] || PAPERS.a4)[2];
function pdfDone(r, what) {
  if (r.width) {
    const big = Math.min(r.width, r.height) > 914 ? "幅 91.4 cm のロールにも入らないので、コピー店に相談してください。" : Math.min(r.width, r.height) <= 610 ? "幅 61 cm のロールに入ります。" : "幅 91.4 cm のロールに入ります。";
    return `${what}（大判 1 枚、${(r.width / 10).toFixed(1)} × ${(r.height / 10).toFixed(1)} cm。${big}）`;
  }
  return `${what}（${r.pages} ページ）`;
}
try { const v = localStorage.getItem(PAPER_STORE); if (v && PAPERS[v]) $("paper").value = v; } catch (e) { /* 読めなければ A4 */ }
$("paper").addEventListener("change", () => { try { localStorage.setItem(PAPER_STORE, $("paper").value); } catch (e) { /* 残せなくても使える */ } });
// ---- PDF の日本語: 日本語の文字をブラウザのフォントで白黒の絵（1 bit、12 px/mm）にして、PDF に画像で入れる ----
const PDFJA_STORE = "appare-craft-web/pdfja/v1";
const JA_PX = 12, JA_H = 4.0, JA_NOTE_H = 2.8;
const JA_FONT = '"Hiragino Sans","Hiragino Kaku Gothic ProN","Yu Gothic","YuGothic","Meiryo","Noto Sans JP","Noto Sans CJK JP","IPAGothic",sans-serif';
try { const v = localStorage.getItem(PDFJA_STORE); if (v !== null) $("pdfja").checked = v === "1"; } catch (e) { /* 既定は ON */ }
$("pdfja").addEventListener("change", () => { try { localStorage.setItem(PDFJA_STORE, $("pdfja").checked ? "1" : "0"); } catch (e) { /* 残せなくても使える */ } });
// 文字 1 行を絵に。h は文字の大きさ（mm）。だめなら null
function jaImage(text, h) {
  let px = h * JA_PX;
  const cv = document.createElement("canvas"), cx = cv.getContext("2d");
  if (!cx) return null;
  const font = () => `${px}px ${JA_FONT}`;
  cx.font = font();
  let m = cx.measureText(text);
  let w = Math.ceil((m.actualBoundingBoxLeft || 0) + m.actualBoundingBoxRight) + 2;
  if (w > 2400) { px = px * 2390 / w; cx.font = font(); m = cx.measureText(text); w = Math.ceil((m.actualBoundingBoxLeft || 0) + m.actualBoundingBoxRight) + 2; }
  const asc = Math.ceil(m.actualBoundingBoxAscent) + 1, desc = Math.max(0, Math.ceil(m.actualBoundingBoxDescent)) + 1;
  const rows = asc + desc, cols = Math.max(1, Math.min(2400, w));
  if (!(rows > 0 && rows <= 120 && cols > 0)) return null;
  cv.width = cols; cv.height = rows;
  cx.font = font(); cx.fillStyle = "#000"; cx.textBaseline = "alphabetic";
  cx.fillText(text, 1 + (m.actualBoundingBoxLeft || 0), asc);
  const a = cx.getImageData(0, 0, cols, rows).data, bpr = Math.ceil(cols / 8);
  let hex = "", ink = 0;
  for (let y = 0; y < rows; y++) {
    for (let b = 0; b < bpr; b++) {
      let v = 0;
      for (let k = 0; k < 8; k++) { const x = b * 8 + k; if (x < cols && a[(y * cols + x) * 4 + 3] >= 128) { v |= 0x80 >> k; ink++; } }
      hex += (v < 16 ? "0" : "") + v.toString(16);
    }
  }
  if (!ink) return null;
  return { cols, rows, hex, w: cols / JA_PX, h: rows / JA_PX, descent: desc / JA_PX };
}
// このブラウザに日本語のフォントがあるか（無いと「裁」と「断」が同じ四角になる）
let jaFontOk = null;
function jaFont() {
  if (jaFontOk === null) { const a = jaImage("裁", 4), b = jaImage("断", 4); jaFontOk = !!(a && b && a.hex !== b.hex); }
  return jaFontOk;
}
// PDF の op に日本語の絵を足す。日本語を使わないとき・使えないときは英字のまま。戻り値は「英字にした」理由（無ければ ""）
function withJa(q, noteJa) {
  if (!$("pdfja").checked) return "";
  if (!jaFont()) return "（このブラウザに日本語のフォントが見つからないので、PDF の文字は英字にしました）";
  q.note_ja = noteJa;
  const l = call({ op: "pdf_texts", parts: q.parts, counts: !!q.counts, note_ja: noteJa, overlap: q.overlap || 0 });
  if (!l.ok) return "";
  const images = {};
  for (const s of l.texts) { const im = jaImage(s, s === noteJa ? JA_NOTE_H : JA_H); if (im) images[s] = im; }
  q.images = images;
  // 決まり文句（ページ配置図の見出しは大きめ、ほかは小さめ）
  const ui = {};
  for (const [k, s] of Object.entries(l.ui || {})) { const im = jaImage(s, k === "page_map" ? 4.5 : k === "print_100" ? 2.8 : 3); if (im) ui[k] = im; }
  q.ui_images = ui;
  return "";
}
const sizeJa = () => { const o = $("size").selectedOptions[0]; return o ? o.textContent : ""; };
$("pdf").addEventListener("click", () => {
  if (!state.geo) return;
  const ed = state.geo.parts.some((r) => r.edited);
  const g = G();
  const note = `SAMPLE - provisional formulas, not checked by a pattern maker. ${g.id} size ${$("size").value}${ed ? " (edited)" : ""}`;
  const parts = exportParts(), tg = exportTag();
  if (!parts.length) { msg("出力するパーツがありません（プロパティの裁断の一覧で「出力」にチェックを入れてください）。", true); return; }
  const q = { op: "pdf", parts, note: note + tg.en, counts: true, ...paperOpts() };
  const why = withJa(q, `見本・仮の式（パタンナー未確認）。${g.ja} ${sizeJa()}${ed ? "（手直しあり）" : ""}${tg.note}`);
  const r = call(q);
  if (!r.ok) { msg(r.reason, true); return; }
  save(baseName() + tg.suffix + paperSuffix() + ".pdf", fromB64(r.pdf), pdfDone(r, "PDF") + tg.note + why);
});
$("dxfsave").addEventListener("click", () => {
  if (!state.geo) return;
  const parts = exportParts(), tg = exportTag();
  if (!parts.length) { msg("出力するパーツがありません（プロパティの裁断の一覧で「出力」にチェックを入れてください）。", true); return; }
  const r = call({ op: "dxf", parts, counts: true });
  if (!r.ok) { msg(r.reason, true); return; }
  save(baseName() + tg.suffix + ".dxf", r.dxf, "DXF" + tg.note);
});
// 型紙の絵（SVG）: mm の座標で y を反転。保存用は mm の大きさ、メモ用は viewBox だけ
function patternSvg(mm) {
  const parts = mm ? state.geo.parts.filter((r) => !skipped(r.name)) : state.geo.parts;
  const b = bboxOf(parts.flatMap((r) => r.cut.length ? r.cut : r.stitch)), pad = 20;
  const D = (pts, c) => pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(2) + " " + (-p[1]).toFixed(2)).join("") + (c ? "Z" : "");
  let s = "";
  for (const r of parts) {
    if (r.cut.length) s += `<path d="${D(r.cut, true)}" fill="none" stroke="#c1121f" stroke-width="0.5"/>`;
    s += `<path d="${D(r.stitch, true)}" fill="none" stroke="#10131a" stroke-width="0.8"/>`;
    for (const p of r.darts.concat(r.grain)) s += `<path d="${D(p)}" fill="none" stroke="#0b4f8a" stroke-width="0.5"/>`;
    for (const g of r.grain) for (const h of grainHeads(g)) s += `<path d="${D(h)}" fill="none" stroke="#0b4f8a" stroke-width="0.5"/>`;
    for (const p of r.notch) s += `<path d="${D(p)}" fill="none" stroke="#10131a" stroke-width="0.8"/>`;
    for (const p of r.foldmark || []) s += `<path d="${D(p)}" fill="none" stroke="#0b4f8a" stroke-width="0.6"/>`;
    if ((r.foldmark || []).length) { const [a, b] = r.foldmark[0]; s += `<text x="${(a[0] + 6).toFixed(1)}" y="${(-(a[1] + b[1]) / 2).toFixed(1)}" font-size="14" fill="#0b4f8a">わ</text>`; }
    for (const l of r.labels) s += `<text x="${l.at[0].toFixed(1)}" y="${(-l.at[1]).toFixed(1)}" font-size="16" text-anchor="middle">${esc(l.ja)}</text>`;
    if (r.labels[0]) s += `<text x="${r.labels[0].at[0].toFixed(1)}" y="${(-r.labels[0].at[1] + 18).toFixed(1)}" font-size="12" text-anchor="middle">${esc(cutText(r.cutn) + (r.fusn ? `・芯 ${r.fusn[0]} 枚` : ""))}</text>`;
  }
  const w = b.x1 - b.x0 + 2 * pad, h = b.y1 - b.y0 + 2 * pad;
  const size = mm ? ` width="${w.toFixed(1)}mm" height="${h.toFixed(1)}mm"` : ` style="width:100%;height:auto"`;
  return `<svg xmlns="${NS}"${size} viewBox="${(b.x0 - pad).toFixed(1)} ${(-b.y1 - pad).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)}">${s}</svg>`;
}
$("tab-prop").addEventListener("change", (e) => { const n = e.target.dataset && e.target.dataset.out; if (n) setSkip([n], !e.target.checked); });
$("tab-prop").addEventListener("click", (e) => {
  const b = e.target.closest("[data-outall]"); if (!b || !state.geo) return;
  setSkip(state.geo.parts.map((p) => p.name), b.dataset.outall === "0"); propPane();
});
$("svgsave").addEventListener("click", () => {
  if (!state.geo) return;
  const tg = exportTag();
  if (!outCount().m) { msg("出力するパーツがありません（プロパティの裁断の一覧で「出力」にチェックを入れてください）。", true); return; }
  save(baseName() + tg.suffix + ".svg", patternSvg(true), "SVG" + tg.note);
});
// 縫う順番のあらまし（一般的な順番の目安、仮の決め）。パーツの名前と値から並べる
function sewSteps(parts, garment, vals) {
  const st = sewStepsOf(parts, garment, vals);
  // 子どもの号のジャケット・コート・ベスト（仮の決め S-17〜S-19）: 子ども服の安全の考え方（JIS L 4129 ほか）をひとこと
  // 子どもの号のパーカー（仮の決め H-13）
  // 子どもの号のジョガーパンツ（仮の決め G-09）
  if (garment === "jogger" && figHeight(garment))
    st.push("子ども服の安全: ウエストや裾に、外へ出るひもやコードは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。ゴムはきつくしすぎない。");
  // 子どもの号のカーディガン（仮の決め D-16）
  if (garment === "cardigan" && figHeight(garment))
    st.push("子ども服の安全: ボタンは、取れて口に入れないようにしっかり付ける（丈夫な糸で、裏に力ボタンか当て布を）。首まわりや裾に、ひもやコードは付けない（JIS L 4129 の考え方）。");
  // 子どもの号の巻きスカート（仮の決め A-08・A-14）
  if (garment === "wrap" && figHeight(garment))
    st.push("子ども服の安全: ひも・リボン・コードは付けない（外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）。ボタンは、取れて口に入れないようにしっかり付ける（丈夫な糸で、裏に力ボタンか当て布を）。");
  // 子どもの号のキャミソール（仮の決め U-13）
  if (garment === "camisole" && figHeight(garment))
    st.push("子ども服の安全: 肩ひもは両端をしっかり縫い付け、結ぶひも・リボン・長さを変える金具・垂れ下がる端は付けない（首まわり・肩のひもは引っかかるおそれがあります。JIS L 4129 の考え方）。");
  // 子どもの号のフレンチスリーブのトップス（仮の決め F-13）
  if (garment === "french" && figHeight(garment))
    st.push("子ども服の安全: 後ろあきのボタンは、取れて口に入れないようにしっかり付ける（丈夫な糸で、裏に当て布を）。ループは糸か細い共布で小さく作り、結ぶひも・リボン・垂れ下がる端は付けない（首まわりのひもは引っかかるおそれがあります。JIS L 4129 の考え方）。");
  // 子どもの号のエプロン（仮の決め E-12）
  if (garment === "apron" && figHeight(garment))
    st.push("子ども服の安全: 肩ひもは両端をしっかり縫い付け（四角に縫って、中に × のステッチ）、首にかけるひも・結ぶひも・リボン・垂れ下がる端は付けない（首まわりのひも・外に出たひもの端は引っかかるおそれがあります。JIS L 4129 の考え方）。着たまま遊具で遊ばせない。");
  // 子どもの号のスモック（仮の決め X-13）
  if (garment === "smock" && figHeight(garment))
    st.push("子ども服の安全: 衿ぐりと袖口は、中に通したゴムだけで絞り、絞るひも（ドローコード）・結ぶひも・リボン・垂れ下がる端は付けない（首まわりのひもは引っかかるおそれがあります。JIS L 4129 の考え方）。ゴムは首に当てて、指が 2 本入るゆるさにし、きつくしない。ゴムの端は重ねてしっかり縫い、通し口は縫いふさぐ。名札は安全ピンではなく、縫い付けるかアイロン接着のものにする。");
  // 子どもの号のレギンス（仮の決め Y-13）
  if (garment === "leggings" && figHeight(garment))
    st.push("子ども服の安全: ウエストや裾に、外へ出るひも・コード・リボンは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。ウエストのゴムはきつくしすぎず（おなかに当てて、指が 2 本入るゆるさ）、端は重ねてしっかり縫う。");
  // ベビー・子どもの号のかぼちゃパンツ（仮の決め BL-13）
  if (garment === "bloomers" && figHeight(garment))
    st.push((figHeight(garment) < 1000 ? "ベビー服の安全: ひも・リボン・コードは付けない（首や指にからまるおそれがあります）。ボタン・スナップ・ビーズ・ワッペンなど、取れて口に入るものは付けない（この型紙は、留め具を 1 つも使いません）。ゴムは、ウエストも裾もきつくしすぎず（指が 2 本入るゆるさ。はかせて 10 分ほどで、赤い跡が付かないか確かめる）、通し口をしっかり縫いふさいで、端が出てこないようにする。縫い代の端は肌に当たらないように始末し（袋縫いか折り伏せ縫いがやさしい）、まち針・しつけ糸・糸くずが残っていないか、はかせる前に裏返して確かめる。生地は、洗ってある綿のやわらかい織物（ダブルガーゼ・ブロードなど）を。" : "子ども服の安全: ウエストや裾に、外へ出るひも・コード・リボンは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。ボタン・ビーズなど、取れて口に入る飾りは付けない。ゴムはきつくしすぎず（指が 2 本入るゆるさ）、通し口をしっかり縫いふさぐ。"));
  // スタイ（仮の決め ST-13）: 号の表はベビーだけ。自分の寸法でも、開いたファイルでも、いつも出す
  if (garment === "stai")
    st.push("ベビー服の安全: 寝かせるとき・車や抱っこひもで眠ったとき・目を離すときは、スタイを必ず外す（首に回る物は、引っかかると首が締まるおそれがあります。面ファスナーは、強く引くとはがれることが多い留め具ですが、必ず外れるとは限りません）。ひも・リボン・コードで結ぶ形にはしない。ボタン・スナップ・ビーズ・ワッペンなど、取れて口に入るものは付けない（家で打つスナップは、打ち方が悪いと取れることがあるので、この型紙では使いません）。面ファスナーは、四辺を縫ってから対角にも縫い、洗うたびに、はがれかけ・糸のほつれがないか確かめる（取れかけていたら使わない）。かたい面が首に当たらない向きに付け、角は丸く切る。留めたとき、首との間に大人の指が 2 本入るゆるさにする。ぬれたままにせず、こまめに替える。まち針・糸くずが残っていないか、使う前に確かめる。生地は、洗ってある綿のやわらかい織物（ダブルガーゼなど。裏はタオル地・ガーゼ）を。");
  // ベビーベスト（仮の決め BV-13）: 号の表はベビーと子どもだけ。自分の寸法でも、開いたファイルでも、いつも出す（身長が分からないときはベビーの文）
  if (garment === "babyvest")
    st.push(!(figHeight(garment) >= 1000) ? "ベビー服の安全: この型紙には、ボタン・スナップ・ひも・リボン・面ファスナー・フードを入れていません。前は留めずに羽織る形です（首や胸もとのひも・リボンは、からまって首が締まるおそれがあります。ボタンと、家で打つスナップは、取れると口に入る大きさの部品になります）。留め具や飾り（ボタン・スナップ・ビーズ・ワッペン・ポンポン・ループ）を、あとから付けない。寝かせるとき・車や抱っこひもで眠ったときは脱がせる（はだけた前身頃が顔にかかる・熱がこもるおそれがあります）。前がはだけて気になるときも、ひもやボタンで留めず、ゆとりの小さい号にするか、かぶって着る服にする。縫い代は表と裏の間に全部かくれるが、まち針・しつけ糸・糸くずが残っていないか、返す前と着せる前に確かめる。端のステッチがほつれていないか、洗うたびに確かめる。生地は、洗ってある綿のやわらかい織物（ダブルガーゼ・ブロード・ネルなど）を。" : "子ども服の安全: この型紙には、ボタン・スナップ・ひも・リボン・フードを入れていません。前は留めずに羽織る形です。前を結ぶひも・リボン・コード、フードは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。ビーズ・ポンポンなど、取れて口に入る飾りは付けない。まち針・糸くずが残っていないか、着せる前に確かめる。");
  // ベビーの帽子（仮の決め BH-13）: 号の表はベビーだけ。自分の寸法でも、開いたファイルでも、いつも出す
  if (garment === "babyhat")
    st.push("ベビー服の安全: この型紙には、あごひも・あごゴム・結ぶひも・リボン・スナップ・面ファスナー・てっぺんのボタンやポンポンを入れていません（あごや首にかかるひも・ゴムは、引っかかると首が締まるおそれがあります。ボタンと、家で打つスナップ・ポンポン・ビーズは、取れると口に入る大きさの部品になります）。留め具や飾りを、あとから付けない。留める物がないので、脱げやすく、ずれやすい帽子です: 脱げて気になるときも、ひもやゴムで留めず、「頭まわりのゆとり」の小さい値・小さい号で作り直す。寝かせるとき・ベビーカーや車・抱っこひもで眠ったとき・目を離すときは脱がせる（ずれた帽子が顔をおおう・熱がこもるおそれがあります）。室内では脱がせる。首がすわる前（号 50・60 のころ）は、後ろのつばが寝具や背もたれに押されて帽子が前へずれやすいので、抱いている人が顔を見ていられるときだけかぶせる。つばが目にかかっていないか、かぶせるたびに確かめる。きつくないか、外したあと、おでこに赤い跡が付いていないか確かめる（頭はすぐ大きくなります）。縫い代は表と裏の間に全部かくれるが、まち針・しつけ糸・糸くずが残っていないか、返す前とかぶせる前に確かめる。生地は、洗ってある綿のやわらかい薄手の織物（ダブルガーゼ・ブロード・リップルなど）を。接着芯・かたい芯・ワイヤーは入れない。");
  // 子どもの号の帽子（仮の決め Z-13）
  if (garment === "hat" && figHeight(garment))
    st.push("子ども用の安全: この型紙には、あごひも・あごゴム・サイズを絞るひも・飾りのリボンやコードを入れていません（首に掛かるひもは、遊具などに引っかかると首が締まるおそれがあります）。園や学校の決まりであごゴムを付けるときは、強く引くと外れる作り（片方をスナップで留める・市販の安全パーツを使う）にし、長く垂らさない。ボタン・ビーズなど、取れて口に入る飾りは付けない。つばで前が見えにくくならないか、かぶって歩いて確かめる。");
  // 子どもの号のチューリップハット（仮の決め TH-13）
  if (garment === "tulip" && figHeight(garment))
    st.push("子ども用の安全: この型紙には、あごひも・あごゴム・サイズを絞るひも・飾りのリボンやコードを入れていません（首に掛かるひもは、遊具などに引っかかると首が締まるおそれがあります）。園や学校の決まりであごゴムを付けるときは、強く引くと外れる作り（片方をスナップで留める・市販の安全パーツを使う）にし、長く垂らさない。てっぺんのくるみボタン・ポンポン・ビーズなど、取れて口に入る飾りは付けない。つばが目にかかって前が見えにくくならないか、かぶって歩いて確かめる。");
  // 子どもの号のサロペットスカート（仮の決め R-15）
  if (garment === "salopette" && figHeight(garment))
    st.push("子ども服の安全: ボタンは、取れて口に入れないようにしっかり付ける（丈夫な糸で、裏に力ボタンか当て布を）。肩ひもの先はボタンから 2 cm までにし、垂れ下がる端やひも・コード・リボンは付けない（JIS L 4129 の考え方）。後ろのゴムはきつくしすぎない。");
  // 子どもの号のトレーナー（仮の決め Q-10）
  if (garment === "sweat" && figHeight(garment))
    st.push("子ども服の安全: 首まわりや裾に、ひもやコードは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。衿ぐりのリブは、頭が楽に通るか仮に合わせてから縫う。");
  if (garment === "hoodie" && figHeight(garment))
    st.push("子ども服の安全: フードや首まわりにひもは付けない（遊具などに引っかかるおそれがあります。JIS L 4129 の考え方）。" + (parts.some((p) => p.name === "FrontHoodie") ? "ファスナーの引き手に長い飾りやひもを付けない。" : ""));
  if ((jacketLike(garment) || garment === "vest") && figHeight(garment))
    st.push("子ども服の安全: ボタンなどの小さな部品は、取れて口に入れないようにしっかり付ける（力ボタンや丈夫な糸で）。首まわり・裾・背中に、引っかかるひもやコードは付けない（JIS L 4129 の考え方）。");
  return st;
}
function sewStepsOf(parts, garment, vals) {
  const has = (n) => parts.some((p) => p.name === n), pre = (n) => parts.some((p) => p.name.startsWith(n));
  const longFacing = () => has("FrontFacingLong") || has("FrontFacingRight");
  // 前あきのワンピース（仮の決め B-37）: 前スカートが半分 2 枚のとき
  const dressOpen = garment === "dress" && has("DressFrontSkirtHalf"), dressFit = (state.draft && state.draft.fit) || {}, dressBtn = dressFit.dress_buttons || [0, 0];
  // ワンピースの衿（仮の決め B-42〜B-44）: 衿は、スカートを付けて見返しを 1 本にしたあとで付ける
  const dressCol = dressOpen ? dressFit.dress_collar || "" : "";
  const any = (f) => parts.some(f), on = (k) => (vals[k] || 0) >= 0.5, v = (k) => vals[k] || 0;
  // ジャケットの前の合わせ（仮の決め J-23）: 型紙は同じで、ボタンホールを作る側だけ号の表（婦人・紳士）で変わる
  const jacketLap = jacketLike(garment) ? (sizeRow(garment) || {}).table : undefined;
  const st = [];
  const fuseHem = any((p) => (p.labels || []).some((l) => /^FUSE HEM /.test(l.en || "")));
  // 後ろのベンツ（J-16〜J-19）
  // 袖口のあき（J-28〜J-31。2 枚袖の外袖・内袖に持ち出しがあるとき）
  const sleeveVent = jacketLike(garment) && v("sleeve_vent") > 0 && has("UpperSleeve") && has("UnderSleeve");
  // コートの脇のスリット（C-21〜C-25。後ろ身頃に芯の印があるとき）
  const sideSlit = garment === "coat" && v("coat_side_slit") > 0 && any((p) => (p.labels || []).some((l) => /^FUSE SLIT /.test(l.en || "")));
  // 切り替えなしのシャツワンピース（仮の決め B-47〜B-49）: 前身頃・後ろ身頃の脇にスリット止まりの合印があるとき
  const shirtDress = garment === "bodice_sleeve_shirt" && on("shirt_dress"), shirtFit = (state.draft && state.draft.fit) || {};
  const shirtSlit = shirtDress && v("shirt_side_slit") > 0 && !(v("shirttail") > 0);
  const vent = jacketLike(garment) && v("back_vent") > 0, fuseVent = any((p) => (p.labels || []).some((l) => /^FUSE VENT /.test(l.en || "")));
  if (any((p) => p.fusn)) st.push("接着芯を貼る（裁断の一覧の「芯」の枚数）。" + (jacketLike(garment) ? "前身頃は全体に、見返しにも貼る。" + (has("TailoredCollar") ? "衿は表衿・裏衿の両方に貼る（表衿の芯は半身を左右 2 枚、後ろ中心で突き合わせる。裏衿の芯は裏衿と同じバイアスで 2 枚）。" : "") + (fuseHem ? "後ろ身頃の裾と袖口は、裁ち端から折り代 + 1 cm の帯（パーツに書いた高さ）に貼る（折り山を 1 cm 越える）。" + (sleeveVent ? "袖口のあきがあるので、外袖・内袖の袖口の帯は持ち出しも入れて、あき止まりの 1 cm 上まで貼る。" : "") : "") + (fuseVent ? "後ろ身頃のベンツの持ち出しにも、後ろ中心の 1 cm 内・ベンツ止まりの 1 cm 上まで貼る（左右とも）。" : "") + (sideSlit ? "後ろ身頃の脇のスリットの見返しにも、脇線の 1 cm 内・見返しの上の端の 1 cm 上まで貼る（左右とも。前身頃は全体に貼るので見返しも入る）。" : "") : garment === "vest" ? "前身頃は全体に、見返しにも貼る" + (has("VestWelt") ? "（腰の箱ポケットの口布も）" : "") + "。" : ""));
  const bodLin = has("FrontBodiceLining");
  // ジャケットの裏地（身頃と袖、見返しつき。J-07〜）
  const jl = has("FrontJacketLining");
  const plk = has("FrontPlacket");
  // シャツワンピースのボタンの文（仮の決め B-48）。表前立てのときは数と間隔だけ
  // 開衿（仮の決め B-53・B-54）のボタンの文: 1 個目が折り返り止まり
  const openFirst = shirtFit.open_collar ? `開衿の 1 個目のボタンは衿ぐりの前中心から ${cm1(shirtFit.open_collar.first)} cm 下（折り返り止まり。型紙の印の位置）。そこから上は折り返すので、ボタンは付けない（上まで留めたいときは、衿ぐりのすぐ下に小さいボタンと糸ループを足す）。` : "";
  const shirtButtons = (only) => (only ? "" : "前あきにボタンホールを作り、ボタンを付ける。") + (shirtFit.open_collar ? `ボタンは ${shirtFit.shirt_dress_buttons} 個（型紙の印の位置。1 個目から同じ間隔で ${cm1(shirtFit.shirt_dress_pitch || 0)} cm）。${openFirst}` : `ボタンは ${1 + shirtFit.shirt_dress_buttons} 個（台衿 1 個 + 身頃 ${shirtFit.shirt_dress_buttons} 個。型紙の印の位置。台衿のボタンから同じ間隔で ${cm1(shirtFit.shirt_dress_pitch || 0)} cm）。`) + `いちばん下のボタンは裾の 15 cm 上で、そこから裾までは開けておく（歩くゆとり。裾まで留めたいときは、同じ間隔で印を足す）。`;
  st.push(bodLin ? "縫い代の端をロックミシンかジグザグミシンで始末する（身頃の裏地に包まれる縫い代はしなくてよい）。" : jl ? "縫い代の端をロックミシンかジグザグミシンで始末する（裏地に隠れる縫い代は、ほつれにくい生地ならしなくてよい）。" : "縫い代の端をロックミシンかジグザグミシンで始末する（裏地・見返しの見えない端も）。");
  const darts = any((p) => p.darts && p.darts.length && !p.name.endsWith("Lining") && p.name !== "Waistband" && p.name !== "BeltLoop"
    && p.name !== "Cuff" && !p.name.startsWith("Placket") && p.name !== "FrontPlacket" && p.name !== "BowTie" && !(plk && p.name === "FrontBodice" && p.darts.every((d) => d.length <= 2)) && !(p.name === "Sleeve" && has("Cuff")) && p.name !== "UpperSleeve" && p.name !== "UnderSleeve"); // カフスつきの袖の印はタック（袖口の手順で書く）。2 枚袖の印は袖口のあきの折り山（J-29）
  const lining = any((p) => p.name.endsWith("Lining"));
  const seamPocket = any((p) => p.name.startsWith("SeamPocketBag"));
  if (garment === "tee") {
    // ニット: 縫い代の始末はロックミシン（4 本糸）で縫い合わせと同時にするのが一般的
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    const raglan = has("TeeSleeve") && on("raglan"), hood = has("Hood");
    if (has("KangarooPocket")) st.push("前のポケットの斜めの口は裏に伸び止めテープを貼り、縫い代を 1 回折ってステッチ（ニットはほつれないので三つ折りにしなくてよい）。ほかの辺の縫い代を裏へ折り、前身頃の印に合わせて置き、口を残して上と両脇の縦の辺と下を縫い付ける。口の両端は返し縫いでしっかり留める。");
    if (raglan) {
      st.push("袖の肩のダーツを縫う（首の横から袖山の頂点へ）。");
      st.push("身頃と袖をラグラン線で縫い合わせる（合印は前 1 本・後ろ 2 本、袖の右が前。脇・袖下の端から衿ぐりまで、身頃と袖は同じ長さなので伸ばさない）。");
    } else st.push("前と後ろの肩を縫う（伸びないように肩に伸び止めテープを入れるとよい）。");
    if (hood) {
      st.push("フード 2 枚を中表に重ね、後ろの丸みを縫う。");
      st.push("フードの前の端を折り代の線で三つ折りにして縫う。");
      st.push("フードを衿ぐりに中表に合わせ、前中心で左右の前の端を突き合わせて縫う（付け線の合印を" + (raglan ? "ラグラン線と肩のダーツ" : "肩") + "に合わせる）。");
      st.push("縫い代を身頃側に倒し、表からステッチで押さえる（後ろは伸び止めテープで包んでもよい）。");
    } else st.push("リブを中表に輪にして縫い、外表に二つ折りにする。リブの四つ割りの印を衿ぐりの前中心・後ろ中心・両肩に合わせ、リブを伸ばしながら衿ぐりに縫い付ける。");
    if (has("ArmholeRib")) {
      st.push("脇を縫う。");
      st.push("袖ぐりのリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を脇に、中央の印を肩に合わせ、リブを少し伸ばしながら袖ぐりに縫い付ける。縫い代は身頃側に倒す。");
      st.push("裾を折り代の線で折り、ツインニードルかカバーステッチ（なければ伸縮縫い）で押さえる。");
      return st;
    }
    if (!raglan) st.push("袖山の合印（前 1 本・後ろ 2 本、頂点は肩）を袖ぐりに合わせて袖を付ける（いせは入れない）。");
    st.push("脇と袖下を続けて縫う。");
    st.push("裾と袖口を折り代の線で折り、ツインニードルかカバーステッチ（なければ伸縮縫い）で押さえる。");
    return st;
  }
  if (garment === "jogger") {
    // ジョガーパンツ（仮の決め G-01〜G-24）。ニットなので T シャツと同じ縫い方
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    const cord = any((p) => (p.labels || []).some((l) => /^EYELET/.test(l.en || "")));
    if (cord) st.push("ウエストベルトのひもの穴の印の裏に 2 cm 角の接着芯を貼り、ハトメを打つか、小さいボタンホールを作る（外側になる 1 枚だけ、2 か所）。");
    // 後ろポケット・斜めの脇ポケット（仮の決め G-15）。ニットなので口に伸び止めテープを貼る
    if (has("BackPocket")) st.push("後ろポケットの口の折り代の裏に伸び止めテープ（か細い接着芯）を貼り、口を折ってステッチ。まわりの縫い代を裏へ折り、後ろパンツの印に合わせて縫い付ける（口の両端は返し縫いでしっかり留める）。");
    if (has("SidePocketFacing")) st.push("斜めの脇ポケットを作る: 前パンツの口の裏に伸び止めテープを貼り、袋布（口側）を中表に合わせて口を縫い、表に返してステッチ。向こう布を袋布（向こう側）に重ねて縫い付け、2 枚の袋布のまわりを縫う。ウエストと脇で仮どめする。");
    if (seamPocket) st.push("脇ポケットを作る（袋布を前後の脇の合印の間に付け、口の裏に伸び止めテープを貼る）。");
    st.push(seamPocket ? "脇を縫う（ポケットの口を残し、袋布のまわりを続けて縫う）。" : "脇を縫う。");
    st.push("股下を縫う。");
    st.push("左右を合わせて股上を縫う（前から後ろまで続けて。伸ばしながら 2 度縫いにすると丈夫）。");
    // 裾のリブなし（仮の決め G-18）: 裾は折り代の線で 1 回折って押さえる（T シャツの裾と同じ）
    if (has("AnkleRib")) st.push("裾のリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を股下に、中央の印を脇に合わせ、リブを伸ばしながら脚の裾に縫い付ける。縫い代は脚の側に倒す。");
    else st.push("裾を折り代の線（3 cm）で 1 回折り、ツインニードルかカバーステッチ（なければ伸縮縫い）で押さえる（ニットはほつれないので三つ折りにしなくてよい）。");
    st.push("前と後ろのウエストベルトを中表に合わせ、両脇を縫って輪にする（片方の脇の、内側になる半分にゴムの通し口を 3 cm 残す。" + (cord ? "ひもの穴は前のベルトの外側になる半分。" : "") + "）。外表に二つ折りにし、ベルトの縫い目をパンツの両脇に、中央の印を前中心・後ろ中心に合わせ、" + (on("waist_rib") ? "リブを伸ばしながら" : "") + "ウエストに縫い付ける。縫い代はパンツの側に倒す。");
    st.push("通し口からゴムを通し、端を 2 cm 重ねて縫い、通し口を閉じる。ゴムがねじれないように、後ろ中心と両脇で縫い目に落としミシンで留めるとよい。");
    if (cord) st.push("ひもを片方の穴から通してゴムの外側を一周させ、もう片方の穴へ出し、両端を結ぶかコードエンドを付ける（抜けないように後ろ中心で 1 か所縫い止めるとよい）。");
    return st;
  }
  if (garment === "cardigan") {
    // カーディガン（仮の決め D-01〜D-20）。ニットなので T シャツ・パーカーと同じ縫い方
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    const crew = has("CardiganNeckRib"), lap = (sizeRow(garment) || {}).table;
    if (has("CardiganPocket")) st.push("ポケット（左右）の口は裏に伸び止めテープを貼り、折り山の印で裏へ折ってステッチ。両脇と底の縫い代を裏へ折り、左右の前身頃の印に合わせて置き、口を残して両脇と底を縫い付ける（口の両端は返し縫いでしっかり留める）。");
    // ラグラン袖（仮の決め D-21〜D-23）: 肩と袖付けの代わりに、肩のダーツとラグラン線。帯・リブの合印はラグラン線と肩のダーツに合わせる
    const rag = on("cardigan_raglan");
    if (rag) {
      st.push("袖の肩のダーツを縫う（衿ぐりの端から袖山の頂点 = 肩先へ。左右の袖とも）。縫い代は後ろへ倒す。");
      st.push("左右の前身頃と袖の前（袖の右の側）、後ろ身頃と袖の後ろを、ラグラン線で中表に縫い合わせる（合印は前 1 本・後ろ 2 本。脇・袖下の端から衿ぐりまで、身頃と袖は同じ長さなので伸ばさない）。縫い代は袖側に倒し、表からステッチで押さえてもよい。");
    } else {
      st.push("前と後ろの肩を縫う（伸びないように肩に伸び止めテープを入れるとよい）。");
      st.push("袖山の合印（前 1 本・後ろ 2 本、頂点は肩）を袖ぐりに合わせて袖を付ける（いせは入れない）。");
    }
    st.push("脇と袖下を続けて縫う。");
    st.push("袖口のリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を袖下に、中央の印を袖の中心に合わせ、リブを伸ばしながら袖口に縫い付ける。縫い代は袖側に倒す。");
    st.push("裾のリブは、後ろ 1 枚の両端に前 2 枚を中表に縫い合わせて 1 本にし（はぎ目が両脇）、縫い代を割る。輪にしないで外表に二つ折りにし、両端を左右の前端に、はぎ目を両脇に、後ろの印を後ろ中心に合わせ、リブを伸ばしながら身頃の裾に縫い付ける。縫い代は身頃側に倒す。");
    if (crew) {
      st.push("衿ぐりのリブを外表に二つ折りにし、両端を左右の前端に、印を" + (rag ? "左右の前のラグラン線・肩のダーツ・後ろのラグラン線と後ろ中心" : "両肩と後ろ中心") + "に合わせ、リブを伸ばしながら衿ぐりに縫い付ける。縫い代は身頃側に倒す。");
      st.push("前立て（2 枚）は、上と下の端をそれぞれ中表に二つ折りにして端を縫い、表に返して外表に二つ折りにする。下の端を裾のリブの下に、上の端を衿ぐりのリブの上に、合印を裾のリブと衿ぐりのリブの縫い目に合わせ、伸ばさないで前端に縫い付ける。");
    } else {
      st.push("衿ぐりの帯 2 枚を、後ろ中心の端どうしで中表に縫い合わせて縫い代を割り、その両端に前立て（左右）の V あき止まりの端を中表に縫い合わせて 1 本にする（V あき止まりのはぎ目の縫い代は、いちばん上のボタン穴にかからないように、衿ぐりの帯の側へ倒す）。裾の端は中表に二つ折りにして端を縫い、表に返して、全体を外表に二つ折りにする。");
      st.push("前立てを身頃に中表に合わせる: 下の端を裾のリブの下に、合印を裾のリブの縫い目と" + (rag ? "前のラグラン線・肩のダーツ・後ろのラグラン線" : "肩") + "に、はぎ目を V あき止まりと後ろ中心に合わせ、前端（裾から V あき止まり）は伸ばさず、V の線は少しだけ、" + (rag ? "袖の上と後ろの衿ぐり" : "後ろの衿ぐり") + "は伸ばしながら縫い付ける。");
    }
    st.push("前立ての縫い代を身頃側に倒し、表からステッチで押さえる（後ろの衿ぐりは伸び止めテープで包んでもよい）。");
    st.push("ボタン穴の印（前立てのまん中に縦の穴）の裏に、伸びない接着芯を細く貼ってからボタン穴を作る（" + (lap === "m" ? "紳士は着る人の左の前立て。左が上に重なる" : lap === "k" ? "女の子は着る人の右、男の子は左の前立てが目安。どちらでもよい" : "婦人は着る人の右の前立て。右が上に重なる") + "）。もう片方の前立ての同じ印にボタンを付ける。");
    return st;
  }
  if (garment === "sweat") {
    // トレーナー（仮の決め Q-14）。ニットなので T シャツ・パーカーと同じ縫い方
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    if (on("sweat_raglan")) {
      st.push("袖の肩のダーツを縫う（衿ぐりの端から袖山の頂点 = 肩先へ。左右の袖とも）。縫い代は後ろへ倒す。");
      st.push("前身頃と袖の前（袖の右の側）、後ろ身頃と袖の後ろを、ラグラン線で中表に縫い合わせる（合印は前 1 本・後ろ 2 本。脇・袖下の端から衿ぐりまで、身頃と袖は同じ長さなので伸ばさない）。縫い代は袖側に倒し、表からステッチで押さえてもよい。");
      st.push("衿ぐりのリブを中表に輪にして縫い、外表に二つ折りにする。衿ぐりを前中心・後ろ中心で四つに折って印を付け、リブの輪の縫い目を後ろ中心に、四つ割りの印を前中心と左右の印に合わせ、リブを伸ばしながら衿ぐりに縫い付ける。縫い代は身頃側に倒す。");
    } else {
      st.push("前と後ろの肩を縫う（伸びないように肩に伸び止めテープを入れるとよい）。");
      st.push("衿ぐりのリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を後ろ中心に、四つ割りの印を前中心と両肩の近くに合わせ、リブを伸ばしながら衿ぐりに縫い付ける。縫い代は身頃側に倒す。");
      st.push("袖山の合印（前 1 本・後ろ 2 本、頂点は肩）を袖ぐりに合わせて袖を付ける（いせは入れない）。");
    }
    st.push("脇と袖下を続けて縫う。");
    st.push("袖口のリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を袖下に、中央の印を袖の中心に合わせ、リブを伸ばしながら袖口に縫い付ける。縫い代は袖側に倒す。");
    st.push("裾のリブ 2 枚（前・後ろ）を中表に重ねて両端を縫い、輪にして縫い代を割り、外表に二つ折りにする。はぎ目を両脇に、まん中の印を前中心と後ろ中心に合わせ、リブを伸ばしながら身頃の裾に縫い付ける。縫い代は身頃側に倒す。");
    return st;
  }
  if (garment === "hoodie") {
    // パーカー（仮の決め H-01〜H-20）。ニットなので T シャツと同じ縫い方
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    const zip = has("FrontHoodie"), g3 = has("HoodGusset"), cord = any((p) => (p.labels || []).some((l) => /^EYELET/.test(l.en || "")));
    if (cord) st.push("フードのひもの穴の印の裏に 2 cm 角の接着芯を貼り、ハトメを打つか、小さいボタンホールを作る（左右のフード）。");
    if (has("KangarooPocket")) st.push("前のポケットの斜めの口は裏に伸び止めテープを貼り、縫い代を 1 回折ってステッチ（ニットはほつれないので三つ折りにしなくてよい）。上の辺と両脇の縦の辺の縫い代を裏へ折り、前身頃の印に合わせて置き、口を残して上と両脇の縦の辺を縫い付ける（口の両端は返し縫いでしっかり留める）。下の辺は前身頃の裾に仮止めする（裾のリブと一緒に縫う）。");
    if (has("KangarooHalf")) st.push("前のポケット（左右）の斜めの口は裏に伸び止めテープを貼り、縫い代を 1 回折ってステッチ。上の辺と脇の縦の辺の縫い代を裏へ折り、左右の前身頃の印に合わせて置き、口を残して上と脇の縦の辺を縫い付ける（口の両端は返し縫い）。下の辺は裾に、前中心の辺は前中心に仮止めする（裾のリブ・ファスナーと一緒に縫う）。");
    // ラグラン袖（仮の決め H-21〜H-23）: 肩と袖付けの代わりに、肩のダーツとラグラン線。フードの合印はラグラン線と肩のダーツに合わせる
    const rag = on("hoodie_raglan");
    if (rag) {
      st.push("袖の肩のダーツを縫う（衿ぐりの端から袖山の頂点 = 肩先へ。左右の袖とも）。縫い代は後ろへ倒す。");
      st.push((zip ? "左右の前身頃" : "前身頃") + "と袖の前（袖の右の側）、後ろ身頃と袖の後ろを、ラグラン線で中表に縫い合わせる（合印は前 1 本・後ろ 2 本。脇・袖下の端から衿ぐりまで、身頃と袖は同じ長さなので伸ばさない）。縫い代は袖側に倒し、表からステッチで押さえてもよい。");
    } else {
      st.push("前と後ろの肩を縫う（伸びないように肩に伸び止めテープを入れるとよい）。");
      st.push("袖山の合印（前 1 本・後ろ 2 本、頂点は肩）を袖ぐりに合わせて袖を付ける（いせは入れない）。");
    }
    st.push("脇と袖下を続けて縫う。");
    st.push("袖口のリブを中表に輪にして縫い、外表に二つ折りにする。輪の縫い目を袖下に、中央の印を袖の中心に合わせ、リブを伸ばしながら袖口に縫い付ける。縫い代は袖側に倒す。");
    // 裾のリブは脇ではぐ（仮の決め H-20）
    st.push(zip ? "裾のリブは、後ろ 1 枚の両端に前 2 枚を中表に縫い合わせて 1 本にし（はぎ目が両脇）、縫い代を割る。輪にしないで外表に二つ折りにし、両端を左右の前中心に、はぎ目を両脇に、後ろの印を後ろ中心に合わせ、リブを伸ばしながら身頃の裾に縫い付ける" + (has("KangarooHalf") ? "（ポケットの下の辺も一緒に）。" : "。") : "裾のリブ 2 枚（前・後ろ）を中表に重ねて両端を縫い、輪にして縫い代を割り、外表に二つ折りにする。はぎ目を両脇に、まん中の印を前中心と後ろ中心に合わせ、リブを伸ばしながら身頃の裾に縫い付ける" + (has("KangarooPocket") ? "（ポケットの下の辺も一緒に）。" : "。"));
    st.push(g3 ? "フードの脇（左右）とまちを、まん中の合印を合わせて中表に縫う（まちの折り代のある端が前、後ろ中心の印のある端が衿ぐり）。縫い代はまち側に倒して表からステッチで押さえる。" : "フード 2 枚を中表に重ね、後ろの丸みを縫う。");
    st.push("フードの前の端を折り代の線で三つ折りにして縫う" + (cord ? "（ひもの通り道になる。穴は表側の 1 枚だけに開いている）。" : "。"));
    st.push((zip ? "フードを衿ぐりに中表に合わせ、前の端を左右の前中心（ファスナーを付ける出来上がり線）に合わせて縫う" : "フードを衿ぐりに中表に合わせ、前中心で左右の前の端を突き合わせて縫う") + "（付け線の合印を" + (rag ? "前から順に、前のラグラン線・肩のダーツ・後ろのラグラン線に" : "肩に") + (g3 ? "、まちの印を後ろ中心に" : "") + "合わせる" + (rag && g3 ? "。合印が 2 本だけのときは、後ろのラグラン線はまちにかかる" : "") + "）。");
    st.push("縫い代を身頃側に倒し、表からステッチで押さえる（後ろは伸び止めテープで包んでもよい）。");
    if (zip) st.push("左右の前中心の縫い代に伸び止めテープを貼り、オープンファスナー（裾のリブの下から衿ぐりまでの長さ。長いものは上で切って止める）を中表に合わせて縫う。縫い代を身頃側に倒し、表からステッチで押さえる。");
    if (cord) st.push("ひもを片方の穴から通して反対の穴へ出し、両端を結ぶかコードエンドを付ける（抜けないように後ろ中心で 1 か所縫い止めるとよい）。");
    return st;
  }
  if (garment === "salopette") {
    // サロペットスカート（仮の決め R-16・R-18・R-19）
    const bb = has("BackBib"), cross = on("strap_cross");
    const sof = parts.find((p) => p.name === "SideOpeningFacing"), sofY = sof ? (sof.stitch || []).map((q) => q[1]) : [];
    const sideOpen = sofY.length ? Math.max(...sofY) - Math.min(...sofY) - 20 : 0;
    st.push("肩ひもを作る: 中表に二つ折りにして長い辺と先（ボタンの印の側）を縫い、表に返してまわりにステッチ。2 本作る。");
    if (has("BibPocket")) st.push("胸当てのポケットの口を折り返し（3 cm）で折って縫い、まわりの縫い代を裏へ折り、表になる胸当ての印に縫い付ける（口の両端は返し縫いでしっかり留める）。");
    st.push("表になる胸当ての裏の、ボタン穴の印のまわりに接着芯を貼る。胸当ての表と裏を中表に合わせ、両脇と上の辺を縫って表に返し、まわりにステッチ。上の両角にボタン穴（縦）を作る。");
    if (bb) st.push("後ろ当ても表と裏を中表に合わせ、上の辺の両角（端から 0.5 cm 内）に肩ひもの付け側の端を挟んで、両脇と上の辺を縫い、表に返してステッチ" + (cross ? "（肩ひもは後ろで交差させるので、ねじれないように向きを確かめる）" : "") + "。");
    if (seamPocket) st.push("脇ポケットの袋布を、前後の脇の合印の間に付ける。");
    if (bb) st.push("右脇を縫う" + (seamPocket ? "（ポケット口は縫い残す）" : "") + "。左脇はあき止まりの印（ウエストの縫い目から " + cm1(sideOpen) + " cm 下）から下を縫う。");
    // 左脇あきの見返しと持ち出し（仮の決め R-18・R-19）: 前の端は見返しで始末し、後ろの端に二つ折りの持ち出しを付ける（前が上に重なる）
    if (bb && has("SideOpeningFacing")) {
      st.push("脇あきの見返しと持ち出しの裏に接着芯を貼る。見返しを前スカートの左脇のあきの端に中表に合わせ（上の辺をウエスト、あき止まりの印どうしを合わせる）、あき止まりまで縫って裏へ返し、端にステッチ。見返しの奥の辺とあき止まりから下の 2 cm は、端をかがって前スカートの縫い代に留める。");
      st.push("持ち出しを折り山の印で外表に二つ折りにし、後ろスカートの左脇のあきの端に、2 枚重ねた辺を中表に合わせてあき止まりまで縫う（縫い代は 3 枚一緒にかがって後ろへ倒す）。持ち出しは前の見返しの下に重なる。あき止まりで、見返しと持ち出しの下の端を重ねて縫い代に縫い止める。");
    }
    else st.push("両脇を縫う" + (seamPocket ? "（ポケット口は縫い残し、袋布のまわりを続けて縫う）" : "") + "。");
    if (bb) {
      st.push("スカートの上の辺にギャザーを寄せ（持ち出しにはギャザーを寄せない）、表のベルトの下の辺に、合印（W/8 ごと）を合わせて縫う。ベルトの左の端を前のあきの端に、右の端の持ち出し 3 cm を後ろの持ち出しの上に合わせる。");
      st.push("表のベルトと裏のベルトを中表に合わせ、上の辺の印に合わせて胸当て（前中心）と後ろ当て（後ろ中心）の下の辺を間に挟み、上の辺と両端を縫って表に返す。裏のベルトの下の辺を折ってウエストの縫い目にまつるか、表から落としミシンで留める。");
      st.push("ベルトの持ち出し（後ろの左の端）にボタンを付け、前の左の端にボタン穴を作る（かぎホックやスナップでもよい）。あきの中ほどに、見返しと持ち出しを留めるスナップを 1 組付ける。");
    } else {
      st.push("前のベルト（表・裏）と後ろのベルトを両脇で縫い合わせる: 後ろのベルトを外表に二つ折りにして、その両端を、中表に合わせた前のベルトの表と裏の間に挟んで縫う。");
      st.push("前のベルトの表と裏の間に、上の辺の印に合わせて胸当ての下の辺を挟み、上の辺を縫って表に返す。");
      st.push("前スカートの上の辺にギャザーを寄せ、合印を合わせて前のベルトの下の辺に縫う。後ろスカートの上の辺は、二つ折りの後ろのベルトと同じ長さのまま縫い合わせる。");
      st.push("後ろのベルトにゴムを通し、両端を脇の縫い目に 1 cm ずつ縫い止める。前のベルトの裏の下の辺を折って、ウエストの縫い目にまつるか落としミシンで留める。");
      st.push("肩ひもの付け側の端を、後ろのベルトの上の辺の印" + (cross ? "（後ろで交差させ、右肩のひもを左の印へ、左肩のひもを右の印へ）" : "") + "に合わせ、ベルトの裏に重ねて、ゴムを伸ばしながら四角く縫い止める。");
    }
    st.push("裾を始末する（折り代の線で三つ折り）。");
    st.push("肩ひもの先のボタンの印 2 か所にボタンを付ける（内側のボタンが基準の長さ、外側のボタンで 3 cm 長くなる）。着て長さを確かめ、合わなければボタンの位置を変える。");
    return st;
  }
  if (garment === "french") {
    // フレンチスリーブのトップス・チュニック（仮の決め F-18）
    const ffit = (state.draft && state.draft.fit) || {}, slit = ffit.back_slit != null;
    st.push("前後の肩を縫う（首の横から袖口まで）。縫い代は後ろへ倒すか、割って始末する。");
    st.push("前見返しと後ろ見返しの肩を縫って輪にし、縫い代を割る。外の端を始末する（ロックミシンか、5 mm 折ってステッチ）。");
    if (slit) st.push(`後ろあきのループを作る（糸ループか、共布のバイアスを細く縫って返したもの。ボタンが通る長さ）。後ろ身頃の表の、後ろ中心の衿ぐりのすぐ下（着る人の左側）に、輪を内へ向けて仮に留める。`);
    st.push("身頃と見返しを中表に合わせ（肩の縫い目と" + (slit ? "後ろ中心の切り込みの線" : "前後の中心の合印") + "を合わせる）、衿ぐりをぐるりと縫う。" + (slit ? `続けて、後ろ中心の切り込みの線の両側を、衿ぐりで 5 mm 離し、あき止まり（衿ぐりから ${cm1(ffit.back_slit)} cm）で 1 針横に渡して細い V の形に縫う。線の上を、あき止まりの際まで切り込む（縫い目を切らない）。` : ""));
    st.push("衿ぐりの縫い代を 5 mm に切りそろえ、カーブに切り込みを入れる。見返しを表に返して、見返しの側に控えてアイロンで整え、見返しと縫い代だけにステッチをかける（控えステッチ）。見返しは肩の縫い代に留める。");
    if (slit) st.push("後ろあきの上の端の、ループの反対の側（着る人の右側）にボタンを 1 個付ける。");
    st.push("袖口を始末する: 縫い代を半分ずつの三つ折り（1 cm の縫い代なら 5 mm ずつ）にして縫う。カーブがきついときは、バイアステープで裏へ返して始末する。脇を縫う前に、平らなまま縫うとやさしい。");
    st.push("前後の脇を、袖口から裾まで続けて縫う（ウエストの合印を合わせる）。縫い代を始末し、袖口の所は後ろへ倒して 1 cm ほど返し縫いで押さえる。");
    st.push("裾を三つ折り（折り代の半分ずつ）にして縫う。" + (v("french_front_drop") > 0 ? "前の裾は中心が少し下がっている（前下がり）ので、カーブに沿って折る。" : ""));
    st.push(slit ? "着方: 後ろあきのボタンを外して、頭からかぶって着る。" : "着方: あきはないので、頭からかぶって着る。頭が通りにくいときは、衿ぐりを広くするか、後ろあきを付ける。");
    return st;
  }
  if (garment === "smock") {
    // スモック（仮の決め X-16）
    const sfit = (state.draft && state.draft.fit) || {}, hem = v("hem_allowance") || 30, el = sfit.cuff_elastic != null;
    const fold = `折り代 ${cm1(hem)} cm を三つ折り（1 cm 折ってから残りを折る）`;
    // 裏地・見返しはないので、縫い代の端の始末は、縫い合わせる 3 種類の線だけ
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("水通しをして、地の目を整えてから裁つ。ラグラン線・袖下・脇の縫い代の端は、縫ったあとで 2 枚一緒にロックミシンかジグザグミシンで始末する（衿ぐりはバイアステープで、袖口と裾は三つ折りで包む）。");
    if (has("SmockPocket")) st.push("ポケットを作る（2 枚）: 口を折り返し（3 cm）で三つ折りにして縫い、まわりの縫い代を裏へ折る。前身頃の表の印（口の両端の L 字と、底の中心の印）に合わせて、左右に縫い付ける（口の両端は返し縫いか三角に縫ってしっかり留める）。");
    st.push("袖と身頃のラグラン線を縫う: 袖 2 枚を、前身頃と後ろ身頃の間に 1 枚ずつ中表に合わせ、4 本のラグラン線を衿ぐりから脇の上の端まで縫う（袖は左右同じ形なので、どちらの辺を前にしてもよい）。縫い代は 2 枚一緒に始末して、身頃の側へ倒す。衿ぐりが 1 つの輪になる。");
    st.push(`衿ぐりにゴム通しを付ける: バイアステープ（両折り 18 mm 幅、${cm1(sfit.neck_tape || 0)} cm）の片方の折り目を開き、衿ぐりの表に中表に合わせて、折り目の上を一周縫う（始まりと終わりは後ろ中心で 1 cm 折って突き合わせ、ここがゴムの通し口になる）。テープを裏へ返して、衿ぐりの際とテープの端の 2 か所にステッチをかける。`);
    st.push(`衿ぐりにゴムを通す: 8〜10 mm 幅のゴムを通し、両端を 1〜2 cm 重ねてしっかり縫う。長さの目安は ${cm1(sfit.neck_elastic || 0)} cm + 重ねる分（首回り × 1.3。首に当てて、指が 2 本入るゆるさに合わせる）。通し口は手でまつってふさぐ。ひもを通して結ぶ形にはしない。`);
    st.push("袖下と脇を続けて縫う: 袖口から脇の上の端を通って裾まで、前後を中表に合わせて 1 本で縫う（脇の上の端で、ラグラン線の縫い目どうしを合わせる）。縫い代を始末して後ろへ倒す。" + (el ? "袖口の折り代の所は、ゴムの通し口として 2 cm 縫い残す。" : ""));
    st.push(el ? `袖口を${fold}にして、ゴム通しを縫う。8〜10 mm 幅のゴムを通し、両端を重ねてしっかり縫ってから、通し口を縫いふさぐ。ゴムの長さの目安は、長袖の手首で ${cm1(sfit.cuff_elastic)} cm + 重ねる分（半袖は腕に巻いて、きつくない長さに決める）。` : `袖口を${fold}にして縫う（ゴムは通さない）。`);
    st.push(`裾を${fold}にして縫う。`);
    st.push("着方: あき・ひも・ボタンはないので、頭からかぶって着る（衿ぐりのゴムが伸びて頭が通る）。");
    return st;
  }
  if (garment === "leggings") {
    // レギンス・スパッツ（仮の決め Y-16）。ニットなので T シャツ・ジョガーパンツと同じ縫い方
    const lfit = (state.draft && state.draft.fit) || {};
    st.splice(st.length - 1, 1, "ニット用の針（ボールポイント）と糸を使い、縫い合わせはロックミシン（4 本糸）か伸縮縫い（細かいジグザグ）にする。");
    st.push("生地は、よく伸びるニット（ポリウレタン入りの天竺・スムース・ベア天竺など。横に 1.7 倍より伸びるもの）を使う。地の目線を生地の縦に合わせ、いちばん伸びる向きが体を一周するように置いて、左右対称に 2 枚裁つ（生地を中表に二つ折りにして 2 枚重ねて裁つと、左右ができる）。");
    st.push("前と後ろを確かめる: 股ぐりの合印が 1 つの側が前、2 つの側が後ろ（後ろのほうが、股ぐりが長く、上の辺が高い）。上の辺と裾の合印は、脇の位置と脚の中心。");
    st.push("股下を縫う（1 枚ずつ）: 中表に折って、前側と後ろ側の股下の線を合わせ、股から裾まで縫う。筒が 2 本できる。");
    st.push("股ぐりを縫う: 片方の筒を表に返して、もう片方の筒の中に入れ（中表になる）、股下の縫い目どうしと前後の合印を合わせて、前のウエストから股を通って後ろのウエストまで続けて縫う（伸ばしながら 2 度縫いにすると丈夫）。");
    st.push(`ウエストにゴムを付ける: ${cm1(vals.leggings_elastic || 25)} cm 幅のゴムを ${cm1(lfit.waist_elastic || 0)} cm + 重ねる分 2 cm に切り、端を重ねて縫って輪にする（おなかに当てて、きつくない長さに合わせる）。ゴムと上の辺をそれぞれ 4 等分して印を付け（上の辺は前中心・後ろ中心・左右の脇の合印）、ゴムを上の辺の裏に、端をそろえて重ね、伸ばしながらジグザグで縫い付ける。折り代 ${cm1(lfit.leggings_casing || 0)} cm を裏へ折ってゴムをくるみ、折った端を伸ばしながらジグザグかツインニードルで押さえる。ひもを通す形にはしない。`);
    st.push(`裾を折り代 ${cm1(v("hem_allowance") || 20)} cm で 1 回折り、ツインニードルかカバーステッチ（なければ伸縮縫い）で押さえる（ニットはほつれないので三つ折りにしなくてよい）。`);
    st.push("着方: あき・ひも・ボタンはないので、足を入れて引き上げてはく。きつすぎるときは、「仕上がり ÷ 体の寸法」を大きくして作り直す。");
    return st;
  }
  if (garment === "bloomers") {
    // かぼちゃパンツ（仮の決め BL-16）。織物。脇の縫い目はなく、縫うのは股下と股ぐりだけ
    const bfit = (state.draft && state.draft.fit) || {};
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("生地は、薄手〜中肉のやわらかい綿の織物（ダブルガーゼ・ブロード・シーチング・リップル・薄手のリネンなど）。水通しをして、地の目を整えてから、左右対称に 2 枚裁つ（生地を中表に二つ折りにして 2 枚重ねて裁つと、左右ができる）。厚い生地は、ギャザーがごろつくので向かない。");
    st.push("前と後ろを確かめる: 股ぐりの合印が 1 つの側が前、2 つの側が後ろ（後ろのほうが、股ぐりが長く、上の辺が高い）。上の辺と裾の合印は、脇の位置。");
    st.push("股ぐりを縫う: 2 枚を中表に合わせ、前の股ぐりどうし・後ろの股ぐりどうしを、それぞれ上の辺から股まで縫う（カーブは 2 度縫いにすると丈夫）。縫い代は 2 枚一緒にロックミシンかジグザグミシンで始末して片側へ倒す（肌にやさしくするなら、袋縫いか折り伏せ縫いに）。" + (bfit.bloomers_casing ? "後ろの股ぐりの上の端は、ゴムの通し口として、折り代の中で 2 cm 縫い残す。" : ""));
    st.push(`股下を縫う: 前と後ろの股下の線を中表に合わせ（股ぐりの縫い目どうしを合わせる）、片方の裾から股を通ってもう片方の裾まで、1 本で続けて縫う（片脚 ${cm1(bfit.inseam || 0)} cm）。縫い代を始末して後ろへ倒す。裾の折り代の所は、ゴムの通し口として片脚に 1 か所、1.5 cm 縫い残す。`);
    st.push(`ウエストのゴム通しを作る: 上の辺を、折り代 ${cm1(bfit.bloomers_casing || 0)} cm の三つ折り（1 cm 折ってから残りを折る）にして、折った端の際を一周縫う。${cm1(vals.bloomers_elastic || 15)} cm 幅のゴムを ${cm1(bfit.waist_elastic || 0)} cm + 重ねる分 2 cm に切って通し、端を重ねてしっかり縫ってから、通し口を縫いふさぐ（おなかに当てて、指が 2 本入るゆるさに合わせる）。ひもを通す形にはしない。`);
    st.push(`裾のゴム通しを作る: 裾を、折り代 ${cm1(bfit.bloomers_hem_fold || 20)} cm の三つ折り（0.5 cm 折ってから 1.5 cm 折る）にして、折った端の際を一周縫う。6〜8 mm 幅のやわらかいゴムを 片脚 ${cm1(bfit.bloomers_leg_elastic || 0)} cm + 重ねる分 2 cm に切って通し、端を重ねてしっかり縫ってから、通し口を縫いふさぐ（太ももに巻いて、きつくない長さに合わせる）。`);
    st.push("着方: あき・ひも・ボタン・スナップはないので、足を入れて引き上げてはく。きつい・浅いときは、「ヒップのゆとり」「股上に足す量」を大きくして作り直す。");
    return st;
  }
  if (garment === "stai") {
    // スタイ（仮の決め ST-16）。表と裏を中表に縫って返す。縫い代は中に全部かくれるので、端の始末はしない
    const sfit = (state.draft && state.draft.fit) || {}, tape = cm1(sfit.stai_tape || 25);
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("生地は、表が薄手〜中肉のやわらかい綿の織物（ダブルガーゼ・ブロード・シーチング・リップルなど）、裏は水を吸う生地（タオル地・ガーゼ・ワッフルなど。表と同じ生地でもよい）。水通しをして、地の目を整えてから、同じ型紙で 表 1 枚・裏 1 枚を裁つ（左右が同じ形なので、裏返して使っても同じ。裁断の一覧の枚数は、表と裏を合わせた数）。厚く吸わせたいときは、間にガーゼかネルを 1 枚はさむ（同じ型紙で裁ち、裏布に重ねて 1 枚として扱う）。ビニールやラミネートは使わない。");
    st.push(`面ファスナーを先に付ける（縫い合わせる前。縫い目が外に出ない）: ${tape} cm 幅の縫い付ける面ファスナーを ${tape} cm に切り、四つの角を丸く切る。型紙の四角の印（左の帯の先）を、表布にも裏布にも、布の表から写す。表布の印に かたい面（フック）、裏布の印に やわらかい面（ループ）を置き、四辺の際を縫ってから、対角にも ×（ばつ）の形に縫う（返し縫いをしっかり）。アイロン接着・両面テープ・接着剤だけで付けない（はがれて口に入るおそれ）。こうすると、留めたとき、かたい面は下になる帯の上を向き、首には当たらない。`);
    st.push(`表布と裏布を中表に合わせ、合印（下の端のまん中・衿ぐりの前中心）と帯の先を合わせて、まち針で留める。下の端の、カーブがゆるい所に返し口を 6 cm 残して、縫い代 ${cm1(vals.seam_allowance || 10)} cm でぐるりと縫う（衿ぐりと帯の先のカーブは、針目を細かくしてゆっくり。返し口の両端は返し縫い）。`);
    st.push("カーブの縫い代に切り込みを入れる: 衿ぐり（へこんだカーブ）は 1 cm おきに、縫い目の 1〜2 mm 手前まで切り込む。帯の先と外まわり（出たカーブ）は、縫い代を 4〜5 mm に切りそろえるか、V 字に切り取る。縫い目を切らないように。");
    st.push("返し口から表に返し、目打ちか箸の先で帯の先とカーブを中から押し出して、アイロンで整える。返し口の縫い代を中へ折り込む。");
    st.push("端から 3〜5 mm の所を、ぐるりと一周ステッチで押さえる（返し口もこれでふさがる。洗っても形がくずれにくく、縫い代が中で動かない）。面ファスナーの上は、ステッチが重ならないように端を通る。");
    st.push(`留めて確かめる: 面ファスナーの中心どうしを重ねて留めたときの衿ぐりは ${cm1(sfit.stai_neck_round || 0)} cm。首に当てて、大人の指が 2 本入るゆるさか確かめる。きつい・ゆるいときは「首回り」「首回りのゆとり」を直して作り直す（面ファスナーをずらして留めると、かたい面が出て首に当たる）。`);
    st.push("使い方: ひも・リボン・ボタン・スナップは使わない。寝かせるとき・目を離すときは、必ず外す。洗うときは、面ファスナーを留めてから（ほかの洗濯物に引っかからない）。");
    return st;
  }
  if (garment === "hat") {
    // 帽子（仮の決め Z-16）。縫い代は表と裏の間に全部かくれるので、端の始末はしない
    const hfit = (state.draft && state.draft.fit) || {};
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("生地は、表が中肉の織物（ツイル・デニム・帆布の 11 号・コーデュロイ・厚手のリネンなど）、裏は薄手の織物（シーチング・ブロードなど。表と同じ生地でもよい）。水通しをして、地の目を整えてから裁つ。表: トップ 1 枚・サイド 2 枚・ブリム 2 枚、裏: 同じ型紙で トップ 1 枚・サイド 2 枚・ブリム 2 枚（裁断の一覧の枚数は、表と裏を合わせた数）。接着芯は表のブリム 2 枚に貼る（つばを張らせたいときは、裏のブリムにも貼る）。");
    st.push("サイドを輪にする（表・裏それぞれ）: サイド 2 枚を中表に合わせて、左右の端を縫い、縫い代を割る。短い辺が上（トップの側）、長い辺が下（かぶり口の側）。");
    st.push(`トップを付ける（表・裏それぞれ）: トップの合印 4 つ（前・後ろ・左・右）を、サイドの上の辺のまん中の合印 2 つとはぎ目 2 つに合わせて、中表にまち針で細かく留め、サイドを上にして一周縫う（一周 ${cm1(hfit.hat_top_round || 0)} cm。サイドの縫い代に 1 cm おきに浅い切り込みを入れると合わせやすい）。縫い代をサイドの側へ倒し、表だけ、縫い目の際にステッチをかける。裏は、一周のうち後ろの 10 cm ほどを縫い残して、返し口にしておく。`);
    st.push("ブリムを作る: 表のブリム 2 枚・裏のブリム 2 枚を、それぞれ中表に合わせて左右の端を縫い、輪にして縫い代を割る。表と裏のブリムを中表に重ねて、外側の辺（長い辺）を一周縫う。縫い代を 5 mm に切りそろえ、表に返してアイロンで整える。外側の端から 5 mm の所と、そこから内へ 7〜10 mm おきに、ぐるりと 4〜6 本ステッチをかける（つばが張り、形が保てる）。内側の辺は 2 枚を重ねて、縫い代の中で仮止めする。");
    st.push(`ブリムを表のクラウン（トップ + サイド）に付ける: 表のサイドの下の辺と、ブリムの内側の辺を中表に合わせ（表のブリムが表のサイドと向き合う。はぎ目どうし・まん中の合印どうしを合わせる）、縫い代の中で一周仮止めする（かぶり口の一周 ${cm1(hfit.head_line || 0)} cm）。`);
    st.push("裏のクラウンを付ける: 裏のクラウンを、表のクラウンとブリムの上から中表にかぶせ（ブリムをはさむ）、はぎ目と合印を合わせて、かぶり口を一周縫う。裏の返し口から表に返し、返し口をまつってふさぐ。裏を中へ入れて形を整え、かぶり口の際（サイドの側）にステッチをかけて、裏を落ち着かせる。");
    st.push("かぶって確かめる: きついときは「頭まわりのゆとり」を、浅いときは「サイドの高さ」を大きくして作り直す。あごひも・ゴム・ボタン・金具は使わない。");
    return st;
  }
  if (garment === "babyvest") {
    // ベビーベスト（仮の決め BV-16）。縫い代は表と裏の間に全部かくれるので、端の始末はしない
    const bfit = (state.draft && state.draft.fit) || {};
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("生地は、表が薄手〜中肉の織物（ダブルガーゼ・ブロード・シーチング・リネン・ネル・薄手のコーデュロイなど）、裏は肌ざわりのよい薄手の綿（ダブルガーゼ・ブロードなど。表と同じ生地でもよい）。厚い生地・キルティングは、肩の中を通して返しにくいので向かない。水通しをして、地の目を整えてから裁つ。表: 後ろ身頃 1 枚・前身頃 2 枚（左右対称に）、裏: 同じ型紙で 後ろ身頃 1 枚・前身頃 2 枚（裁断の一覧の枚数は、表と裏を合わせた数）。接着芯は使わない。");
    st.push(`肩を縫う（表・裏それぞれ）: 前身頃 2 枚を後ろ身頃に中表に合わせて、左右の肩を縫い（肩の縫い目 ${cm1(bfit.bvest_shoulder_seam || 0)} cm）、縫い代を割る。`);
    st.push("表と裏を合わせて、脇のほかを全部縫う: 表と裏を中表に重ね、肩の縫い目と後ろ中心の合印（衿ぐり・裾）を合わせる。(1) 片方の前の裾の脇から、裾 → 角の丸み → 前端 → 衿ぐり → 反対の前端 → 角の丸み → 裾の脇まで、ひと続きに縫う。(2) 後ろの裾を、脇から脇まで縫う。(3) 左右の袖ぐりを、脇から肩を通って脇まで縫う。どの線も、脇の出来上がり線の角で縫い止め、脇の縫い代は縫わない（脇は、あとで縫う）。");
    st.push("縫い代を 5 mm に切りそろえ、衿ぐり・袖ぐり・裾の角の丸みに 1 cm おきに浅い切り込みを入れる（縫い目を切らない）。前端と衿ぐりの角は、縫い代を斜めに切り落とす。");
    st.push("表に返す: 後ろ身頃の脇から、表と裏の間に手を入れ、肩の中を通して、前身頃を片方ずつ後ろへ引き出す。目打ちなどで角と丸みを整え（とがった物で突き破らない）、裏が表から見えないように、アイロンで押さえる。");
    st.push(`脇を縫う（左右とも）: 前と後ろの、表どうしを中表に合わせ（裏はよけておく）、袖ぐりの縫い目どうし・裾の縫い目どうしを合わせて、表の脇を縫う（脇 ${cm1(bfit.bvest_side || 0)} cm）。そのまま続けて、裏の脇を、上と下から 2 cm ずつ縫う。縫い代を割り、裏の脇の残りは、縫い代を折り込んで、細かくまつってふさぐ。`);
    st.push("端から 3〜5 mm の所に、前端・衿ぐり・裾をぐるりと 1 周、左右の袖ぐりを 1 周ずつ、ステッチをかける（表と裏がずれず、洗っても形が保てる）。");
    st.push("着せて確かめる: 服の上から着せて、きついときは「胸囲のゆとり」を、腕を通しにくいときは「袖ぐりの深さ」を大きくして作り直す。ボタン・スナップ・ひも・リボンなどの留め具は付けない。");
    return st;
  }
  if (garment === "tulip") {
    // チューリップハット（仮の決め TH-16）。縫い代は表と裏の間に全部かくれるので、端の始末はしない
    const tfit = (state.draft && state.draft.fit) || {}, np = tfit.tulip_panels || 6;
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push(`生地は、表が薄手〜中肉の織物（ブロード・シーチング・リネン・ダンガリー・オックス・薄手のデニムなど）、裏は薄手の織物（シーチング・ブロードなど。表と同じ生地でもよい）。水通しをして、地の目を整えてから裁つ。表: パネル ${np} 枚、裏: 同じ型紙で パネル ${np} 枚（裁断の一覧の枚数は、表と裏を合わせた数）。2 色の生地を 3 枚ずつ交互に並べてもよい。接着芯は使わない（つばを張らせたいときは、表のパネルの全体に薄い接着芯を貼る）。`);
    st.push(`パネルを 3 枚ずつはぐ（表・裏それぞれ）: 2 枚を中表に合わせ、てっぺん・頭まわりの線の合印・裾の角を合わせて、片側のはぎ目をてっぺんから裾まで縫う（はぎ目 ${cm1(tfit.tulip_seam || 0)} cm）。3 枚目を同じように足して、半分のクラウンを 2 つ作る。てっぺんは、縫い代の幅の所（出来上がり線の角）で縫い止める。クラウンの丸みの縫い代に 1.5 cm おきに浅い切り込みを入れ、縫い代を割る。`);
    st.push(`半分どうしを合わせる（表・裏それぞれ）: 2 つを中表に合わせ、てっぺんで ${np} 本のはぎ目が 1 点に集まるようにまち針で留めて、裾から てっぺんを通って反対の裾まで続けて縫う。てっぺんの縫い代は細く切って厚みを減らし、縫い代を割る。表だけ、はぎ目の両側の際にステッチをかける（縫い代が落ち着き、形が保てる）。裏は、はぎ目 1 本のクラウンの部分を 8 cm ほど縫い残して、返し口にしておく。`);
    st.push(`表と裏を合わせる: 表と裏を中表に重ね、はぎ目どうしを合わせて、裾を一周縫う（裾の一周 ${cm1(tfit.tulip_hem || 0)} cm）。縫い代を 5 mm に切りそろえる。`);
    st.push("裏の返し口から表に返し、返し口をまつってふさぐ。裏を中へ入れて形を整え、裾をアイロンで押さえて、裾の端から 5 mm の所にぐるりとステッチをかける。つばを張らせたいときは、そこから内へ 7〜10 mm おきに、頭まわりの線まで 3〜5 本ステッチを足す。");
    st.push("かぶって確かめる: きついときは「頭まわりのゆとり」を、浅いときは「クラウンの深さ」を大きくして作り直す。つばが目にかかるときは「つばの幅」を小さくする。あごひも・ゴム・ボタン・金具は使わない。");
    return st;
  }
  if (garment === "babyhat") {
    // ベビーの帽子（仮の決め BH-16）。縫い方はチューリップハットと同じ。縫い代は表と裏の間に全部かくれるので、端の始末はしない
    const hfit = (state.draft && state.draft.fit) || {}, np = hfit.bhat_panels || 6;
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push(`生地は、表も裏も、薄手のやわらかい綿の織物（ダブルガーゼ・ブロード・シーチング・リップルなど。裏は、汗を吸うガーゼがよい）。厚い生地（デニム・帆布）は、小さいパネルのはぎ目がてっぺんでごろつき、かたくなるので向かない。水通しをして、地の目を整えてから裁つ。表: パネル ${np} 枚、裏: 同じ型紙で パネル ${np} 枚（裁断の一覧の枚数は、表と裏を合わせた数）。接着芯・かたい芯は使わない。`);
    st.push(`パネルを 3 枚ずつはぐ（表・裏それぞれ）: 2 枚を中表に合わせ、てっぺん・頭まわりの線の合印・裾の角を合わせて、片側のはぎ目をてっぺんから裾まで縫う（はぎ目 ${cm1(hfit.bhat_seam || 0)} cm。小さいカーブなので、針目を細かくしてゆっくり）。3 枚目を同じように足して、半分のクラウンを 2 つ作る。てっぺんは、縫い代の幅の所（出来上がり線の角）で縫い止める。縫い代を 5 mm に切りそろえ、クラウンの丸みの縫い代に 1 cm おきに浅い切り込みを入れて、縫い代を割る。`);
    st.push(`半分どうしを合わせる（表・裏それぞれ）: 2 つを中表に合わせ、てっぺんで ${np} 本のはぎ目が 1 点に集まるようにまち針で留めて、裾から てっぺんを通って反対の裾まで続けて縫う。てっぺんの縫い代は細く切って厚みを減らし（頭のてっぺんに、かたいこぶを作らない）、縫い代を割る。裏は、はぎ目 1 本のクラウンの部分を 6 cm ほど縫い残して、返し口にしておく。`);
    st.push(`表と裏を合わせる: 表と裏を中表に重ね、はぎ目どうしを合わせて、裾を一周縫う（裾の一周 ${cm1(hfit.bhat_hem || 0)} cm）。縫い代を 5 mm に切りそろえる。`);
    st.push("裏の返し口から表に返し、返し口を細かくまつってふさぐ（糸の輪が残らないように）。裏を中へ入れて形を整え、裾をアイロンで押さえて、裾の端から 5 mm の所にぐるりとステッチをかける。つばを少し張らせたいときは、そこから内へ 7〜10 mm おきに 1〜2 本ステッチを足す（芯は入れない）。");
    st.push("かぶせて確かめる: きついときは「頭まわりのゆとり」を、浅いときは「クラウンの深さ」を大きくして作り直す。つばが目にかかるときは「つばの幅」を小さくする。あごひも・あごゴム・スナップ・ボタン・ポンポンなどの留め具や飾りは付けない。");
    return st;
  }
  if (garment === "apron") {
    // エプロン（仮の決め E-16）
    const afit = (state.draft && state.draft.fit) || {}, kind = afit.apron_kind || "cross", seam = cm1(v("seam_allowance") || 10), hem = v("hem_allowance") || 30;
    const fold = `折り代 ${cm1(hem)} cm を三つ折り（1 cm 折ってから残りを折る）`;
    // 端はどれも三つ折りで包むので、縫い代の端の始末はポケットだけ
    if (st.length && /^縫い代の端をロックミシン/.test(st[st.length - 1])) st.pop();
    st.push("本体の端はどれも三つ折りで包むので、ロックミシンは要らない（ポケットのまわりの縫い代だけ、ほつれやすい生地は始末する）。水通しをして、地の目を整えてから裁つ。");
    if (has("ApronPocket")) st.push("ポケットを作る: 口を折り返し（3 cm）で三つ折りにして縫い、まわりの縫い代を裏へ折る。本体の表の印（口の両端の L 字と、底の中心の印）に合わせて縫い付ける（口の両端は返し縫いか三角に縫ってしっかり留める）。" + (afit.apron_pocket && afit.apron_pocket[0] >= 240 ? "幅が広いので、中心に縦のステッチを 1 本入れて 2 つに仕切る。" : ""));
    st.push((kind === "cross" ? "肩ひも 2 本" : kind === "tie" ? "首ひも 1 本と腰ひも 2 本" : "腰ひも 2 本") + "を作る: 中表に二つ折りにして長い辺を縫い、表に返してアイロンで整える（縫い代を内へ折って四つ折りにし、端にステッチをかけてもよい）。" + (kind === "cross" ? "" : "腰ひもは、先になる端も縫い代を内へ折り込んで縫う。"));
    if (kind !== "waist") st.push(`左右の袖ぐりのカーブを始末する: 縫い代 ${seam} cm を半分ずつの三つ折りにして縫う。カーブで折りにくいときは、バイアステープ（両折り 12.7 mm 幅）で裏へ返して始末する。`);
    st.push(`左右の脇を三つ折り（縫い代の幅 ${seam} cm で 2 回折る）にして縫う。`);
    if (kind === "cross") st.push(`胸当ての上の辺を${fold}にする。肩ひもの端を、上の辺の両端（合印の外側）で折り目の下に挟み、折り代を縫う。肩ひもを上へ起こして、上の辺の際でもう一度縫って押さえる。`);
    if (kind === "tie") st.push(`胸当ての上の辺を${fold}にする。首ひもの両端を、上の辺の両端（合印の外側）で折り目の下に挟み（ねじれないように）、折り代を縫う。首ひもを上へ起こして、上の辺の際でもう一度縫って押さえる。`);
    st.push(`裾を${fold}にして縫う。`);
    if (kind === "cross") st.push("肩ひもを後ろで交差させ（着る人の左の肩のひもを右の脇へ、右の肩のひもを左の脇へ）、端を 1 cm 折り込んで、本体の脇の上の角（ウエストの高さ）の裏に仮に留める。着てみて長さを確かめ（余分 3 cm は切るか折り込む）、四角に縫って中に × のステッチをかけて、しっかり縫い付ける。");
    if (kind === "tie") st.push("腰ひもの端を 1 cm 折り込み、本体の脇の上の角（ウエストの高さ）の裏に重ねて、四角に縫って中に × のステッチをかける（左右）。");
    if (kind === "waist") {
      st.push("ベルトを付ける: ベルトと本体の上の辺を中表に合わせて縫い、縫い代をベルトの側へ倒す。ベルトの反対の辺と両端の縫い代を裏へ折り、二つ折りにする。");
      st.push("ベルトの両端に腰ひもの端を 1 cm 差し込み、ベルトのまわりを表からぐるりとステッチで押さえる（両端は返し縫いでひもをしっかり留める）。");
    }
    st.push(kind === "cross" ? "着方: 結ぶ所はないので、交差した肩ひもの間に頭を通し、左右の腕を肩ひもの外へ出してかぶる。" : kind === "tie" ? "着方: 首ひもの輪に頭を通し、腰ひもを後ろで結ぶ（長いひもは前へ回して結んでもよい）。" : "着方: ベルトをウエストに当て、腰ひもを後ろで結ぶ（長いひもは前へ回して結んでもよい）。");
    return st;
  }
  if (garment === "camisole") {
    // キャミソール・スリップドレス（仮の決め U-17。バイアステープの始末と長さを変える金具は U-22・U-23）
    const bias = on("bias_cut"), dart = v("cami_dart") > 0, cfit = (state.draft && state.draft.fit) || {}, tape = cfit.tape_neck != null, adj = cfit.adjuster_size != null;
    if (bias) st.push("バイアス裁ち: 生地を広げて、地の目線を生地のたて地に合わせて 1 枚ずつ裁つ（型紙は斜めに置くことになる）。裁ったあとは伸びやすいので、上端と脇に伸び止めのテープを貼るか、縫い代の中を粗くミシンで押さえる。");
    if (dart) st.push("前身頃の胸ダーツを縫い、下へ倒す。");
    st.push("肩ひもを作る: 中表に二つ折りにして長い辺を縫い、表に返してアイロンで整える。2 本。");
    if (adj) st.push(`それぞれの肩ひもの端から ${cm1(cfit.strap_loop)} cm を切り取り、リング（内側の幅 ${Math.round(cfit.adjuster_size)} mm）を通して二つ折りにする（リングのループ。2 個）。`);
    st.push("前後の脇を縫う（ウエストの合印を合わせる）。縫い代を始末する（薄い生地は袋縫いでもよい）。");
    if (!tape) st.push("前見返しと後ろ見返しの脇を縫って輪にし、下の端を始末する。");
    if (tape) st.push(`前の衿ぐり（左右の肩ひもの付け位置の間）をバイアステープ（両折り 12.7 mm 幅、${cm1(cfit.tape_neck)} cm）で始末する: テープの片方の折り目を開き、身頃の表に中表に重ねて、折り目を出来上がり線に合わせて縫う。縫い代を 0.5 cm に切りそろえてカーブに切り込みを入れ、テープを身頃の裏へ返して（表から見えないように少し控える）、テープの端にステッチをかける。`);
    if (adj) st.push("リングのループを前身頃の上端の頂点（左右）に、肩ひもの片方の端を後ろ身頃の上端の合印に、表側へ仮に留める（どちらも身頃の側へ下げておく。ループは端をそろえ、リングが下になる）。");
    else st.push("肩ひもを、前身頃の上端の頂点（左右）と後ろ身頃の上端の合印に、表側へ仮に留める（ひもは身頃の側へ下げておく）。着てみて長さを確かめてから、後ろの側で余分を切る。");
    const held = adj ? "リングのループと肩ひも" : "肩ひも";
    if (tape) st.push(`残りの上端（前の頂点から、袖ぐり・後ろの上端を通って反対の頂点まで）を、もう 1 本のバイアステープ（${cm1(cfit.tape_round)} cm）で同じように始末する。${held}は身頃とテープの間に挟む。テープの両端は 1 cm 折り込み、前の頂点で衿ぐりのテープの端を隠す。テープを裏へ返すと${held}が上へ起きるので、付け根を返し縫いで押さえる。`);
    else st.push(`身頃と見返しを中表に合わせ（中心の合印と脇を合わせる。${held}は間に挟む）、上端をぐるりと縫う。カーブと角に切り込みを入れて表に返し、見返しの側に控えてアイロンで整える。見返しは脇の縫い代に留める。`);
    if (adj) st.push("金具を通す: 肩ひもの先を 8 の字カンに通し（中央の棒の上を渡す）、前のリングに通して折り返し、8 の字カンの中央の棒に巻いて 2 cm 折り、しっかり縫い留める。8 の字カンを動かして長さを合わせる（左右 2 本）。");
    if (bias) st.push("裾を縫う前に、一晩つるしてバイアスの伸びを落ち着かせ、裾の長さをそろえる。");
    st.push("裾を細い三つ折り（折り代の半分ずつ）にして縫う。");
    st.push("着方: あきはないので、頭からかぶって着る。きついときは、バストのゆとりを大きくする。");
    return st;
  }
  if (garment === "wrap") {
    // 巻きスカート（仮の決め A-14）
    const tie = has("WrapTieLong"), wfit = (state.draft && state.draft.fit) || {}, round = wfit.wrap_round_arc != null;
    st.push(`ダーツを縫う（前スカートは 1 枚に ${wfit.wrap_ext_darts != null ? 2 + wfit.wrap_ext_darts : 3} 本ずつ、後ろスカートは 4 本）。中心の側へ倒す。`);
    if (seamPocket) st.push("脇ポケットの袋布を、前後の脇の合印の間に付ける。");
    st.push("後ろスカートの左右の脇に、前スカートを 1 枚ずつ縫い合わせる（腰の合印を合わせる" + (seamPocket ? "。ポケット口は縫い残し、袋布のまわりを続けて縫う" : "") + "）。縫い代を始末する。");
    if (round) {
      // 前端の裾の丸み（仮の決め A-20）: 丸みの所は縫い代だけで裁ち、バイアステープで始末する
      st.push("裾を始末する（折り代の線で折ってまつるか、ステッチ）。前スカートは、丸みの終わりの合印まで折る（折り代は合印の手前で細くなる）。");
      st.push("前端を三つ折り（1 cm、次に 1.5 cm）にして、ウエストから丸みの始まりの合印までステッチで押さえる。左右とも。");
      st.push(`前端の裾の丸みを始末する: バイアステープ（両折りの 1.2 cm 幅くらい。1 枚につき ${cm1(wfit.wrap_round_tape)} cm）を、丸みの出来上がり線に中表に合わせて縫う。両端は前端と裾の折り代の上に 3 cm ずつ重ねる。縫い代に切り込みを入れてテープを裏へ返し、アイロンで整えてステッチかまつりで留める（テープの端は折り込む）。左右とも。`);
    } else {
      st.push("裾を始末する（折り代の線で折ってまつるか、ステッチ）。前端の折り代の所まで続けて折る。");
      st.push("前端を三つ折り（1 cm、次に 1.5 cm）にして、ウエストから裾までステッチで押さえる。左右とも。");
    }
    if (tie) st.push("ひもを作る: 中表に二つ折りにして長い辺と片方の端を縫い、表に返してアイロンで整える。長いひもと短いひもの 2 本。");
    st.push("ウエストベルトの表になる側の半分に接着芯を貼る。" + (tie ? "左脇の合印の位置に、ひも通し口（縦のボタン穴かがり）を、表になる側と裏になる側の同じ位置に作る。" : ""));
    st.push("ベルトをスカートのウエストに中表に合わせて縫う。合印は左から 下前の前中心・右脇・後ろ中心・左脇・上前の前中心 で、両端がスカートの前端。");
    if (tie) st.push("ベルトを中表に二つ折りにして、端にひも（下前の端に長いひも、上前の端に短いひも）を挟んで両端を縫い、表に返す。裏の下の辺を折って、ウエストの縫い目にまつるか落としミシンで留める（ひも通し口は表と裏を合わせて、まわりをかがるか細くステッチ）。");
    else {
      st.push("ベルトを中表に二つ折りにして両端を縫い、表に返す。裏の下の辺を折って、ウエストの縫い目にまつるか落としミシンで留める。");
      st.push("ベルトの両端にボタン穴（横）を作る。外のボタンは下前のベルトの表の印に、内のボタン（平らなもの）は上前のベルトの裏の印に付ける。着てみて、きつい・ゆるいときはボタンの位置を動かす。");
    }
    st.push(tie ? "着方: 下前（着る人の右の前スカート）を体に当て、長いひもを左脇の通し口から外へ出す。上前を重ねて前中心の合印を合わせ、長いひもを後ろへ回して、右脇で短いひもと結ぶ。" : "着方: 下前（着る人の右の前スカート）の端のボタン穴を、上前のベルトの裏のボタンに掛ける。上前を重ねて、端のボタン穴を下前のベルトの表のボタンに掛ける。");
    return st;
  }
  if (["tight", "aline", "flare", "gather", "pleat"].includes(garment)) {
    const wrap = has("Tie"), elastic = on("elastic_waist");
    if (garment === "pleat") {
      st.push("前と後ろを右脇で縫い合わせる" + (seamPocket ? "（袋布を付けながら）" : "") + "。");
      st.push("裾を始末する（ひだを折る前に）。");
      st.push("ひだを置き線で折り、腰丈まで縫い止める。");
      st.push("左脇を縫い、ファスナーを付ける（あき止まりの合印まで）。");
    } else {
      if (darts) st.push("ダーツを縫う。");
      if (garment === "gather" && v("tiers") > 1) st.push("段ごとに脇をはぎ、下の段にギャザーを寄せて上の段に縫い合わせる。");
      if (has("FrontYoke")) st.push("ヨークと下のスカートを縫い合わせる。");
      if (has("Pocket")) st.push("貼りポケットの口を始末し、付け位置の印に縫い付ける。");
      const cbZip = (garment === "tight" || garment === "aline") && !wrap;
      if (cbZip) st.push("後ろ中心を縫い、ファスナーを付ける（あき止まりから下を縫う" + (v("slit_length") ? "。スリットも作る" : "") + "）。");
      if (wrap) st.push("前端を始末する（裏地があれば表と中表に縫って返す）。" + (v("slit_length") ? "後ろ中心はスリット止まりから上を縫い、スリットを作る。" : "後ろ中心は上まで縫う。"));
      const leftZip = garment === "flare" || (garment === "gather" && !elastic);
      st.push("脇を縫う" + (seamPocket ? "（袋布を付けながら、ポケット口は縫い残す）" : "") + (v("side_slit") ? "（裾はスリット止まりまで縫い残し、縫い代は別々に始末して割る）" : "") + (leftZip ? "。左脇はあきを残してファスナーを付ける" : "") + "。");
    }
    if (lining) st.push("裏地を同じように縫い（ダーツはタックでもよい）、あきの部分" + (v("side_slit") ? "と脇のスリット" : "") + "は縫い残す。表と外表に重ね、ウエストで仮どめする。");
    if (v("side_slit")) st.push("脇スリットの縫い代を割って二つ折りにし、まつる（裾を始末する前に）。");
    if (has("BeltLoop")) st.push("ベルト通しを作り、ベルトに挟んで付ける。");
    if (elastic) st.push("ベルト（ゴム通し）を付け、ゴムを通す。");
    else st.push(garment === "gather" ? "ウエストにギャザーを寄せ、ベルトを付ける。" : "ベルトを付ける" + (wrap ? "（両端にひもを付け、右脇のベルトの縫い目に通し口を残す）" : "") + "。");
    if (garment === "flare") st.push("一晩つるしてバイアスの伸びを落ち着かせてから、裾の長さをそろえる。");
    if (garment !== "pleat") st.push("裾を始末する" + (lining ? "（裏地の裾も別に始末する）" : "") + "。");
  } else if (garment === "pants") {
    if (darts) st.push("ダーツを縫う。");
    if (on("front_tuck")) st.push("前のタックをたたんで仮どめする。");
    if (has("BackYoke")) st.push("後ろヨークを縫い合わせる。");
    if (has("BackPocket")) st.push("後ろポケット" + (has("PocketFlap") ? "とフラップ" : "") + "を付ける。");
    if (has("SidePocketFacing") || seamPocket) st.push("脇ポケットを作る（袋布を前に付ける）。");
    if (has("FlyFacing")) st.push("前股上を縫い、前あき（ファスナー・見返し・持ち出し）を作る。");
    if (has("FrontKneeLining")) st.push("膝裏の下の端をロックで始末し、前パンツの裏に重ねて脇・股下・ウエストで仮どめする（タックやダーツは一緒にたたむ）。");
    st.push(v("hem_slit") ? "脇をスリット止まりから上を縫う（脇の縫い代は別々に始末して割る）。" : "脇を縫う。");
    st.push("股下を縫う。");
    st.push("左右を合わせて股上を縫う" + (has("FlyFacing") ? "（前あきの下から後ろまで）" : "") + "。");
    if (!has("FlyFacing") && !on("elastic_waist")) st.push("注: この型紙には前あきがありません（前あきを付けるか、ゴム入りウエストにしてください）。");
    if (has("BeltLoop")) st.push("ベルト通しを作り、ベルトに挟んで付ける。");
    st.push(on("elastic_waist") ? "ベルト（ゴム通し）を付け、ゴムを通す。" : "ベルトを付ける。");
    if (v("hem_slit")) st.push("スリットの縫い代を割って二つ折りにし、まつる。");
    st.push(v("turn_up") ? "裾を始末し、折り線でダブルに折り上げる。" : on("hem_elastic") && !v("hem_slit") ? "裾を三つ折りにしてゴム通しを縫い（股下に 2 cm の通し口を残す）、ゴムを通す。ゴムの長さは足首まわり + 2 cm が目安。" : "裾を始末する。");
  } else {
    // 身頃・ワンピース
    if (bodLin) {
      st.push("表と裏地それぞれ、ダーツを縫う。");
      if (has("ChestPocket")) st.push("胸ポケットを作り（口を折って縫い、まわりの縫い代を折る）、左前身頃の印に付ける。" + (has("ChestFlap") ? "フラップは表と裏を中表に縫って返し、付け線の印に縫い付けて下へ倒し、押さえる。" : ""));
      st.push("表と裏地それぞれ、肩を縫う。");
      st.push("表と裏地を中表に合わせて衿ぐり・袖ぐりを縫い（後ろ中心はあけておく）、カーブの縫い代に切り込みを入れ" + (v("neck_v") ? "（V ネックの底はきわまで）" : v("neck_square") ? "（スクエアネックの角はきわまで）" : "") + "、肩から後ろ中心へ引き出して表に返す。");
      st.push("表と裏地の脇を続けて縫う。");
      st.push(on("back_opening") ? "後ろ中心をあき止まりから下を縫い、衿ぐりの上にループとボタンを付ける。" : "後ろ中心を縫い、あき（ファスナーなど）を作る。");
      st.push(has("PeplumFront") ? "ペプラムの前後を脇と後ろ中心で縫い、裾を始末して、表と裏地の間に挟んでウエストを縫う（内側の弧に切り込み）。" : "裾は表と裏地を中表に縫って返すか、それぞれ始末する。");
      if (!on("back_opening")) st.push("注: この型紙には前あきがありません（衿ぐりが頭を通る大きさか確かめてください）。");
      return st;
    }
    if (garment === "vest") {
      // ベスト（仮の決め W-10）: 裏地つきは衿ぐり・前端・袖ぐり・裾を裏地と縫って返す。裏地なしは見返しと細い三つ折り
      const lap = (sizeRow(garment) || {}).table, nb = Math.round(v("buttons")) || 5;
      if (darts) st.push("ダーツを縫う（表）。");
      if (has("VestWelt")) st.push("腰の箱ポケットを作る（左右。前身頃に芯を貼り、ダーツを縫ったあと。口の印はダーツを縫った形で合わせる）。口布は芯を貼り、合印の線で中表に二つ折りにして両端を縫い、表に返す。前身頃の表の口の印に、口布の付け側（下の辺、わを下へ向ける）と袋布の 1 枚を重ねて、口の線を端から端まで縫う。その 1 cm 上に、もう 1 枚の袋布を口の線と平行に縫う（両端は口の端の 3 mm 内で止める）。2 本の縫い目のまん中を切り、両端は縫い止まりへ三角に切り込む。縫い代を 5 mm に切りそろえ、袋布を裏へ引き出して、口布を上へ起こす。口布の両端を身頃に押さえ（ミシンか、まつる）、裏で袋布 2 枚の底をそろえてまわりを縫い合わせる（袋布の底が裾にかかるときは、裾の 1 cm 上で切りそろえる）。");
      const backLin = any((p) => p.name === "BackBodice" && (p.labels || []).some((l) => l.en === "LINING CLOTH"));
      if (backLin) st.unshift("後ろ身頃（表）は裏地の布で裁つ（型紙は表の後ろ身頃のまま。" + (has("VestBeltTongue") ? "後ろのベルトも裏地の布で裁つ。" : "") + "用尺は裏地に数えています。すべりやすい布なので、裁つ前に地の目を通す）。");
      if (has("VestBeltTongue")) st.push("後ろのベルトを作る（2 本）。合印の線で中表に二つ折りにして、長い辺と付け側でない方の端を縫い（剣先の側は端をとがらせて縫ってもよい）、表に返してアイロンで整える（出来上がりの幅 2 cm）。尾錠の側は、端を尾錠に通して合印（端から 3 cm）で折り返し、縫い止める。後ろ身頃（表）の" + (darts ? "ダーツを縫ったあと、" : "") + "ウエストの付け位置の印（コの字。あいている側が脇）に、ベルトの付け側の端から合印までの 2 cm を重ねて四角く縫い止める（左右に 1 本ずつ、ベルトは後ろ中心へ向ける）。剣先の側を尾錠に通して締める。");
      st.push("表の後ろ中心を縫い（縫い代は割る）、肩を縫う。");
      if (jl) {
        st.push("裏地を縫う: " + (on("dartless") ? "" : "ダーツの位置は縦の印の 2 本を合わせてタックにたたみ（印の長さ＝上下 2 cm ずつだけ縫う）、") + "左右の後ろ中心を縫い、上端と裾の合印（もとの後ろ中心）で折って片側へ倒す（きせ 1 cm、ゆとりになる）。前見返しと後ろ見返しを肩で縫い、裏地の前の端と後ろの上の端を、見返しの内側の端と中表に縫う（縫い代は裏地側へ倒す）。裏地の肩も縫う。");
        st.push("表と、見返しの付いた裏地を中表に合わせ、前の裾（脇の手前まで）→ 前端の裾の角 → 前端 → V あき → 後ろの衿ぐり → 反対側の前端 → 前の裾 と続けて縫う。左右の袖ぐりも縫う（脇はあけておく）。前の裾のとがりと前端の角は縫い代を切り、V あき止まり・衿ぐり・袖ぐりのカーブには切り込みを入れる。");
        st.push("後ろ身頃の脇から手を入れ、肩を通して前身頃を引き出して表に返し、アイロンで整える（縫い目は裏地の側へ 1 mm 控える）。");
        st.push("脇を縫う: 表の前後・裏地の前後を、袖ぐりの縫い目を合わせて続けて縫う（片方の裏地の脇に返し口を 10 cm ほど残す）。縫い代は割る。");
        st.push("後ろの裾を、表と裏地を中表に合わせて縫い、返し口から表に返して、返し口をまつる。");
      } else {
        st.push(longFacing() ? "前見返しと後ろ見返しを肩で縫い、身頃と中表に合わせて、見返しの裾 → 前端 → V あき → 後ろの衿ぐり → 反対側の前端 → 見返しの裾 と続けて縫う。前端の角の縫い代を切り、V あき止まりと衿ぐりのカーブに切り込みを入れて表に返す。" : "衿ぐりと前端は、バイアス布などで始末する（見返し幅が 0 なので見返しはありません）。");
        st.push("脇を縫う。");
        st.push(has("FrontArmFacing") ? "袖ぐりの見返しの肩と脇を縫って輪にし、袖ぐりに中表に合わせて縫い、切り込みを入れて表に返す。見返しの端は肩と脇の縫い代に留める。" : "袖ぐりは、バイアス布などで始末する。");
        st.push("裾は 0.5 cm 幅の細い三つ折りにして縫う（前のとがりの角は、縫い代を斜めに折ってから三つ折りにする。前見返しは裾で中表に縫って返してから）。");
      }
      st.push(`前あきにボタンホールを作り、ボタンを ${nb} 個付ける（型紙の印の位置。1 個目は V あき止まりの高さ）。` + (lap === "m" ? "紳士の合わせ（着る人の左が上）: ボタンホールは着る人の左の前身頃に、ボタンは右の前身頃に付ける（左右の前身頃は同じ形）。" : lap === "w" ? "婦人の合わせ（着る人の右が上）: ボタンホールは着る人の右の前身頃に、ボタンは左の前身頃に付ける（左右の前身頃は同じ形）。" : ""));
      return st;
    }
    if (darts) st.push("ダーツを縫う。");
    if (vent) st.push(`後ろ中心を、衿ぐりからベンツ止まりの合印（裾から ${+(v("back_vent") / 10).toFixed(1)} cm）まで縫い、続けて持ち出しの上の斜めの辺を端まで縫う。縫い代は着る人の左へ倒す（右後ろの縫い代だけ、ベンツ止まりの角に切り込みを入れる）。左後ろの持ち出しは後ろ中心の折り山の線で裏へ折って見返しにし、右後ろの持ち出しは伸ばしたまま左後ろの下に重ねる（左が上）。`);
    else if (jacketLike(garment)) st.push("後ろ中心を縫う（縫い代は割る）。");
    if (jacketLike(garment) && has("Pocket")) st.push("腰のポケットを作り（口を折って縫い、まわりの縫い代を折る）、ダーツを縫ったあとの前身頃の印に左右とも付ける（裾を上げる前に）。" + (has("HipFlap") ? "腰のポケットのフラップは、表（芯を貼った 2 枚）と裏を中表に合わせ、付け側（上の辺）を残して縫って表に返し、アイロンで整える（裏は裏地で裁ってもよい）。ポケットの口の上の付け線の印（両端）に、フラップを上へ向けて中表に置いて縫い、縫い代を 5 mm に切りそろえてから下へ倒し、付け線から 5 mm の所を押さえる。" : ""));
    if (has("ChestPocket")) st.push("胸ポケットを作り（口を折って縫い、まわりの縫い代を折る）、左前身頃の印に付ける。" + (has("ChestFlap") ? "フラップは表と裏を中表に縫って返し、付け線の印に縫い付けて下へ倒し、押さえる。" : ""));
    // 胸の箱ポケット（仮の決め J-54）
    if (has("ChestWelt")) st.push("胸の箱ポケットを作る（左前身頃だけ。前身頃に芯を貼り、ダーツを縫ったあと）。口布は芯を貼り、合印の線で中表に二つ折りにして両端を縫い、表に返す。前身頃の表の口の印に、口布の付け側（下の辺、わを下へ向ける）と袋布の 1 枚を重ねて、口の線を端から端まで縫う。その 1 cm 上に、もう 1 枚の袋布を口の線と平行に縫う（両端は口の端の 3 mm 内で止める）。2 本の縫い目のまん中を切り、両端は縫い止まりへ三角に切り込む。縫い代を 5 mm に切りそろえ、袋布を裏へ引き出して、口布を上へ起こす。口布の両端を身頃に押さえ（ミシンか、まつる）、裏で袋布 2 枚の底をそろえてまわりを縫い合わせる。");
    if (has("ShirtYoke")) {
      const fold = on("back_fold"), pleat = v("back_pleat") > 0;
      if (fold) st.push(pleat ? "後ろ身頃は輪で裁ってあるので後ろ中心は縫わない。ボックスプリーツを合印でたたみ（外の折り山の合印を中の合印＝後ろ中心へ、左右から突き合わせる）、ヨーク線で仮どめする。" : "後ろ身頃とヨークは輪で裁ってあるので、後ろ中心は縫わない。");
      else st.push(pleat
        ? "左右の後ろ身頃の後ろ中心（ひだ分を出した端）を縫い、ヨーク線の合印で折って左右から突き合わせ（インバーテッドプリーツ）、ヨーク線で仮どめする。表ヨーク・裏ヨークもそれぞれ後ろ中心を縫う。"
        : "左右の後ろ身頃の後ろ中心を縫い、表ヨーク・裏ヨークもそれぞれ後ろ中心を縫う。");
      st.push("表ヨークと裏ヨークで後ろ身頃を挟んでヨーク線を縫い、表に返して押さえる（合印を合わせる）。");
      st.push(v("front_yoke") > 0
        ? "前身頃の前ヨーク線（肩より前へずらした縫い目）を表ヨークに縫い（中ほどの合印を合わせる）、裏ヨークの縫い代を折ってまつる（またはくるんで縫う）。ヨークの衿ぐりと袖ぐりの合印が、もとの肩の位置（台衿・袖山の頂点と合わせる）。"
        : "前身頃の肩を表ヨークの肩に縫い、裏ヨークの肩の縫い代を折ってまつる（またはくるんで縫う）。");
    } else st.push("肩を縫う。");
    // 2 枚袖（J-24〜）: 袖を筒にしてから付ける
    const two = has("UpperSleeve") && has("UnderSleeve");
    const sleeve = has("Sleeve") || two, all = has("FrontAllFacing"), arm = has("FrontArmFacing");
    if (all) st.push("一枚見返しを身頃と中表に合わせて衿ぐり・袖ぐりを縫い、肩から表に返す（脇を縫う前に）。");
    if (has("ShirtCollar")) st.push(dressCol ? "上衿を作り（表衿と裏衿を中表に合わせて外回りを縫い、表に返す）、台衿 2 枚の間に挟んで、台衿の上の線と前の丸みを縫っておく（上衿の合印を台衿の前中心の合印に合わせる。衿ぐりに付けるのは、スカートを付けて前端を見返しで始末したあと）。" : "上衿を作り、台衿に挟んで縫い、衿ぐりに付ける（後ろ見返しはなし）。");
    if (has("CollarStand") && !dressCol) st.push("台衿の左端（着る人の左）の印にボタンホールを作り、右端の十字の印にボタンを付ける。");
    // 開衿（仮の決め B-55）: 後ろ見返しなし。後ろ衿ぐりの縫い代は衿の中へ入れ、前は見返しで衿を挟む
    if (has("OpenCollar")) {
      st.push("開衿の衿を作る: 表衿（接着芯を貼った方）と裏衿を中表に合わせ、前の端 → 外回り → 反対の前の端 と縫う（付け線は縫わない）。衿先の縫い代を切って表に返し、縫い目を裏衿の側へ 1 mm 控えてアイロンで押さえる。");
      st.push("衿を身頃に仮に留める: 裏衿の側を身頃の表に重ね、衿の前の端を身頃の前中心に（持ち出しには付けない）、合印を肩の縫い目と後ろ中心に合わせる。前中心から肩の合印までは衿 2 枚を一緒に、肩から肩（後ろ衿ぐり）は裏衿だけを、衿ぐりにしつけで留める（表衿は、肩の合印で縫い代に切り込みを入れてよけておく）。");
      st.push("前見返しを付ける: 見返しの内側の端を始末し、肩の縫い代を折っておく。見返しを身頃と中表に合わせて衿を挟み、裾 → 前端 → 持ち出しの上の角 → 衿ぐり（肩の合印まで）と縫う。続けて後ろ衿ぐりは、裏衿と身頃だけを縫う（後ろ見返しはなし）。角の縫い代を切り、衿ぐりの縫い代に切り込みを入れて、見返しを表に返す。");
      st.push("後ろ衿ぐりの縫い代を衿の中へ倒し、表衿の縫い代を折り込んで縫い目にかぶせ、端にミシンをかける（またはまつる）。見返しの肩は、肩の縫い目の縫い代にまつる。1 個目のボタンから上を、見返しごと外へ折り返してアイロンで軽く形を付ける（折り返した所は見返しが表に出る）。");
    }
    else if (has("ShirtCollar") && on("button_down")) st.push("ボタンダウン: 上衿の衿先の印にボタンホールを作る。シャツを着せて（またはボディに着せて）前を留め、衿先を自然に落とした位置で穴の下に身頃の印を付け、小さいボタンを付ける。");
    else if (has("TailoredCollar")) {
      // テーラードカラー（J-32〜）: 裏衿は身頃に、表衿は見返しに付けてから、外回りを続けて縫う
      st.push("テーラードカラー: 裏衿（バイアス、左右 2 枚）の後ろ中心を中表に縫って縫い代を割り、身頃の衿ぐりに中表に縫う。裏衿の後ろ中心の縫い目と身頃の後ろ中心、首の横（衿の合印と肩の縫い目）、ゴージの角、" + (on("lapel_peaked") ? "衿の終わり（身頃のゴージ線の端。ピークドラペルは、ここからラペルの上の辺が肩の側へ上がり、ラペルの先が衿先より上へ出る）" : "衿の終わり（身頃のゴージ線の上、ラペルの先から 3.5 cm）") + "を合わせる。身頃のゴージの角は、縫う前に縫い代へ角のきわまで切り込みを入れる。衿の終わりでは出来上がり線の端で縫い止める（縫い代まで縫わない）。縫い代は割る。");
      st.push("前見返しと後ろ見返しを肩で縫い、表衿（後ろ中心を輪にして 1 枚）を見返しの衿ぐりに同じように縫って、縫い代を割る（後ろ中心は輪の折り目を合わせる）。");
      const joinTc = "表衿と裏衿、見返しと身頃を中表に合わせ、衿の後ろ中心 → 衿の外回り → 衿先 → 衿の終わり（刻みの奥）まで縫って止め、糸を切らずに針を落としてラペルの上の辺 → ラペルの先 → ラペルの外回り → 折り返り止まり → 前端 → 見返しの裾 と縫う（左右とも）。刻みの奥は 4 枚の縫い目が 1 点に集まるので、縫い代をよけて 1 針も重ねない。角の縫い代を切り、カーブに切り込みを入れて表に返す。折り返り止まりから上（ラペルと衿）は見返し・表衿の側が表に出るので縫い目を身頃・裏衿の側へ 1 mm 控え、下は見返しの側へ控えてアイロンで押さえる。衿ぐりの縫い代どうし（表衿と見返し、裏衿と身頃）を糸で留め、折り返り線で折って形を付ける。";
      if (!jl) st.push(joinTc);
      st.push("返りの分は型紙に入っている: 表衿の外回りは裏衿より 3 mm、見返しのラペルの外回りは身頃より 2 mm 大きい（折り返り止まりから 4 cm でなじむ）。外回りを縫うときは、後ろ中心・衿先・衿の終わり・ラペルの先・折り返り止まりの裁ち端をそろえてまち針を打ち、大きい側（表衿・見返し）を少しいせて縫う。とくに厚い布では、足りなければ表衿とラペルの見返しの外回りをもう 1〜2 mm 外で縫う。");
    }
    else if ((has("Collar") || has("FlatCollar")) && dressCol) st.push("衿を作っておく（表衿と裏衿を中表に合わせて外回りを縫い、表に返す）。" + (has("BackFacing") ? "前見返しと後ろ見返しを肩で縫っておく（衿は、スカートを付けたあとで、見返しと一緒に衿ぐりに付ける）。" : ""));
    else if (has("Collar") || has("FlatCollar")) st.push("衿を作り、見返しと一緒に衿ぐりに付ける。");
    else if (has("BowTie")) {
      st.push("ボウタイの 2 枚を後ろ中心で縫い合わせ" + (on("back_opening") || garment === "dress" ? "（後ろあきのときは縫わずに、端を始末してスナップやループで留める）" : "") + "、中表に二つ折りにして、前中心の合印から先（タイの部分）を縫って表に返す。");
      st.push("ボウタイの表の側を衿ぐりに中表に合わせ（後ろ中心・肩・前中心の合印をそろえる）て縫い、裏の側の縫い代を折って衿ぐりの縫い目にまつる。前で結ぶ。");
    }
    else if (has("FrontFacing") || longFacing()) st.push(jl ? "前見返しと後ろ見返しを肩で縫っておく（衿ぐりと前端は、あとで裏地を付けた見返しで始末する）。" : dressCol === "shirt" ? "前見返しは、スカートを付けたあとで前端に付ける（シャツカラーなので後ろ見返しはなく、衿ぐりの縫い代は台衿でくるむ）。" : dressOpen ? "前見返しと後ろ見返しを肩で縫っておく（衿ぐりと前端は、スカートを付けたあとで見返しで始末する）。" : "見返しで衿ぐりを始末する。");
    if (v("neck_v") && (has("FrontFacing") || longFacing() || all)) st.push("V ネックの底は、衿ぐりを縫った後に縫い代へ底のきわまで切り込みを入れてから表に返す。");
    if (v("neck_square") && has("FrontFacing")) st.push("スクエアネックの角は、衿ぐりを縫った後に縫い代へ角のきわまで切り込みを入れてから表に返す（角は角の目打ちで整える）。");
    const puff = on("puff_sleeve") && !v("sleeve_flare") && !v("cuff_height");
    if (sleeve && !two) st.push(puff ? "袖山の合印の間に粗ミシンを 2 本かけてギャザーを寄せ、袖ぐりに合わせて付ける。" : "袖山にいせを入れて、袖を袖ぐりに付ける。");
    if (has("PlacketOver")) st.push("袖口のあきの後ろ側に短冊、前側に剣ボロを付け、剣ボロの先をあき止まりの上で押さえる。タックをたたむ（袖下を縫う前に）。カフスのボタン穴は剣ボロ側の端に。");
    else if (has("Cuff")) st.push("袖口のあきとタックを作る（袖下を縫う前に）。");
    st.push((sleeve && !two ? "脇と袖下を続けて縫う。" : "脇を縫う。") + (sideSlit || shirtSlit ? `脇は、裾の側をスリット止まりの合印（裾から ${+(v(shirtSlit ? "shirt_side_slit" : "coat_side_slit") / 10).toFixed(1)} cm）まで縫い残し、止まりは返し縫いをする。止まりから上の縫い代は割る（見返しの上の斜めの辺の付け根で、縫い代に止まりのきわまで切り込みを入れると割りやすい）。` : ""));
    if (sideSlit) st.push("脇のスリットの見返し: 前後とも、見返し（脇線の外へ出た幅 4 cm + 縫い代）を脇線で裏へ折ってアイロンで押さえる。脇線が折り山で、スリットの端になる（前後・左右とも同じ作り）。裏地なしのときは、裾を折り上げてから見返しを折り、見返しの端の縫い代を折ってまつる。");
    if (shirtSlit) st.push("脇スリットの見返し: 前後とも、見返し（脇線の外へ出た幅 4 cm + 縫い代）の端の縫い代を折り、裾を折り代の線で三つ折りにして縫ってから、見返しを脇線で裏へ折ってアイロンで押さえる。脇線が折り山で、スリットの端になる（前後・左右とも同じ作り）。見返しの端を表からステッチで押さえ、スリット止まりの上はかんぬき止めか、斜めのステッチで補強する。");
    if (two) {
      st.push("外袖と内袖を中表に合わせ、後ろの縫い目（ひじの合印 2 本）と前の縫い目（ひじの合印 1 本）を縫って筒にする。縫い目の長さは同じなので、ひじの合印と上下の端を合わせて平らに縫う。縫い代は割る（前の縫い目は、ひじのあたりの縫い代をアイロンで少し伸ばすと落ち着く）。");
      if (sleeveVent) st.push(`袖口のあき（あきみせ＝開かない飾りのあき）: 後ろの縫い目は、袖山からあき止まりの合印（袖口から ${+(v("sleeve_vent") / 10).toFixed(1)} cm）まで縫い、続けて持ち出しの上の斜めの辺と外の端を、袖口の折り代の端まで縫う（外袖と内袖の持ち出しは同じ形）。あき止まりの角で内袖の縫い代だけに切り込みを入れ、あき止まりから上の縫い代は割り、持ち出しは 2 枚重ねたまま折り山の線（袖口とあき止まりを結ぶ線）で外袖の側へ倒す。外袖の持ち出しが見返しに、内袖の持ち出しがその下に重なる。`);
      st.push("袖山（外袖）にいせを入れ、内袖の袖下の合印（上の線の谷）を脇の縫い目に、外袖の頂点の合印を肩の縫い目に、前 1 本・後ろ 2 本の合印を袖ぐりの合印に合わせて、筒にした袖を袖ぐりに付ける。");
    }
    if (arm) st.push("袖ぐりの見返しで袖ぐりを始末する（脇を縫った後に）。");
    if (has("Cuff")) st.push("カフスを作って袖口に付ける。");
    else if (sleeve && puff && !on("sleeve_elastic")) st.push("袖口にもギャザーを寄せ、バイアス布で始末する（袖口の折り代は裁ち落とす）。");
    else if (sleeve && on("sleeve_elastic") && !v("sleeve_flare")) st.push("袖口を三つ折りにしてゴム通しを縫い（袖下に 2 cm の通し口を残す）、ゴムを通す。ゴムの長さは腕のその位置のまわり + 2 cm が目安。");
    else if (sleeve) st.push(jl ? "袖口を折り代の線で折り上げ、奥をまつる（三つ折りにしない）。" : "袖口を始末する。");
    if (sleeveVent) st.push(`袖口のあきの始末: 袖口は、倒した持ち出しも一緒に折り代の線で折り上げる（持ち出しの下の辺は、倒すと袖口の線に重なる向きに裁ってある）。外袖の十字の印に飾りボタンを ${ventButtons(v("sleeve_vent"))} 個ずつ、下の持ち出しまで通して付ける（ボタンホールは作らない）。${jl ? "裏地はあきのない形なので、袖口の裏地はそのまま 1 周まつる。" : ""}`);
    // 肩パッド（J-13）: 袖を付けて袖口を上げたあと、裏地を付ける前に
    if (jacketLike(garment) && v("shoulder_pad") > 0) st.push(`肩パッド（厚さ ${+(v("shoulder_pad") / 10).toFixed(1)} cm）を付ける: パッドの中心を肩の縫い目に合わせ、厚い端を袖ぐりの縫い代の端から袖の側へ 1 cm ほど出して置き、肩の縫い代と袖ぐりの縫い代に糸でゆるく留める（表にひびかないように）。型紙は肩先を厚さの分だけ上げ、袖山もその分高くしてある。${jl ? "" : "裏地なしなので、パッドは共布か裏地でくるんでから付けるとよい。"}`);
    // コートの裾広がり（C-19）: 裾のカーブの所の折り代のひとこと
    const flareHem = garment === "coat" && v("hem_flare") > 0 ? "裾広がりなので、裾は脇の近くでゆるいカーブになる。折り代の端はカーブの所で数 mm 余るので、アイロンで少しずついせ込んでからまつる（脇の縫い代は割ってから折り上げる）。" : "";
    if (jl) {
      st.push("裏地を縫う: " + (on("dartless") ? "" : "ダーツの位置は縦の印の 2 本を合わせてタックにたたみ（印の長さ＝上下 2 cm ずつだけ縫う）、") + "左右の後ろ中心を縫い、" + (two ? "肩・脇を縫い、袖は外袖と内袖の裏地を縫い合わせて筒にしてから付ける（表と同じ合印）。" : "肩・脇・袖下を縫って袖を付ける。") + "後ろ中心は上端と裾の合印（もとの後ろ中心）で折って片側へ倒す（きせ 1 cm、ゆとりになる）。");
      st.push("裏地の前の端と後ろの上の端を、見返しの内側の端と中表に縫う（後ろ中心のきせはたたんだまま。縫い代は裏地側へ倒す）。");
      st.push(has("TailoredCollar") ? "裏地の付いた見返し（表衿つき）を表（裏衿つき）と合わせる: 表衿と裏衿、見返しと身頃を中表に合わせ、衿の後ろ中心 → 衿の外回り → 衿先 → 衿の終わり（刻みの奥）まで縫って止め、続けてラペルの上の辺 → ラペルの先 → ラペルの外回り → 折り返り止まり → 前端 → 見返しの裾 と縫う（左右とも）。刻みの奥は縫い代をよけて 1 針も重ねない。角の縫い代を切り、カーブに切り込みを入れて表に返す。折り返り止まりから上は縫い目を身頃・裏衿の側へ 1 mm 控え、下は見返しの側へ控える。衿ぐりの縫い代どうしを糸で留め、折り返り線で折って形を付ける。" : "裏地の付いた見返しを表と中表に合わせ、前端・衿ぐり・見返しの裾を縫い、カーブの縫い代に切り込みを入れて表に返す。");
      st.push("表の裾を折り代の線で折り上げて奥をまつる（三つ折りにしない）。" + flareHem + "裏地の裾は縫い代 1 cm を折り、表の裾から 2 cm 上（表の折り代に 2 cm 重なる位置）にまつる。裏地が 1 cm ほどたるむのが、動きのゆとり（きせ）。");
      if (sideSlit) st.push("脇のスリットの裏地: 前後の裏地の脇は、見返しを折り返した形に切り欠いてある（裏地の脇はスリット止まりの 4 cm 上まで縫う）。表の裾を折り上げてから見返しを脇線で折り、見返しの下の端は裾の折り代に重ねてまつる。裏地の切り欠きの辺（斜めと縦）は、縫い代 1 cm を折って見返しの端（裁ち端から 1 cm）にまつる。斜めの辺の上の角は、裏地の縫い代に切り込みを入れる。");
      if (vent) st.push("ベンツの裏地: 後ろの裏地は左右同じ形（持ち出しの端まで出る形）で裁ってある。左後ろの裏地だけ、点線（折り返した見返しの端に合う縫い線）の外に縫い代 1 cm を付けて切り落とす。右後ろは裏地の端を持ち出しの端に、左後ろは点線を見返しの端に、それぞれ縫い代を折ってまつる（ベンツ止まりの上は、きせをたたんだまま斜めの辺に留める）。裾は表の持ち出し・見返しとも折り上げてから、裏地を重ねる。");
      st.push("裏地の袖口も同じように、表の袖口から 2 cm 上にまつる。肩先と袖ぐりの底で、表と裏地の縫い代どうしを糸で 1 cm ほどゆるく留める。");
    } else if (dressOpen) {
      // 前あきのワンピース（仮の決め B-37〜B-41）
      st.push("スカートを作る: 前スカート（左右 2 枚）と後ろスカートを脇で縫い、後ろスカートの後ろ中心を縫う（ファスナーは付けない）。上端にギャザーを寄せる。前スカートは、前中心の合印から脇まで寄せる（前端から前中心までの持ち出しには寄せない）。");
      st.push("身頃の後ろ中心を縫い、身頃とスカートをウエストで縫い合わせる（前端・前中心・まん中の合印・脇・後ろ中心をそろえる）。後ろ中心は、身頃・スカートとも「わ」にして裁ってもよい（そのときは後ろ中心に縫い代を付けない）。");
      const joinFacing = "前見返しの下の端にスカートの見返しを中表に縫い（ウエストの縫い目。縫い代は割る）、衿ぐりから裾まで 1 本の見返しにする。";
      if (dressCol === "shirt") {
        // シャツカラー（仮の決め B-43）: 前端を始末してから、台衿で衿ぐりをくるむ
        st.push(has("DressSkirtFacing")
          ? joinFacing + "見返しを身頃・スカートと中表に合わせ（ウエストの縫い目と前中心の合印をそろえる）、衿ぐりの出来上がり線の角 → 前端 → 裾の折り代の線 と縫う（左右とも。衿ぐりは縫わない）。角の縫い代を切って表に返し、見返しの衿ぐりを身頃の衿ぐりに重ねて仮どめする。見返しの内側の端は始末して、肩とウエストの縫い代に留める。"
          : "見返しを作っていないので、前端は三つ折りかテープなどで始末する（前端は、前中心から持ち出しの幅だけ外の線）。台衿を付ける前に済ませる。");
        st.push("台衿を衿ぐりに付ける: 台衿の 1 枚（身頃の表に付く側）を身頃の衿ぐりに中表に合わせ（後ろ中心・肩・前中心の合印。台衿の前の丸みの端を身頃の前端にそろえる）て縫い、縫い代を台衿の中へ倒す。もう 1 枚の台衿の縫い代を折って衿ぐりの縫い目にかぶせ、まつるか、表から台衿のまわりにステッチをかける（後ろ見返しはなし）。");
      } else if (dressCol) {
        // フラットカラー・スタンドカラー（仮の決め B-44）: 衿を身頃と見返しの間に挟む
        const end = dressCol === "stand" ? "衿の端は前中心の合印まで。前中心から前端までの持ち出しには衿が付かない" : "衿の端は前中心の合印まで";
        st.push(has("DressSkirtFacing")
          ? joinFacing + `衿を身頃の衿ぐりの表に重ねて仮どめする（後ろ中心・肩の合印を合わせる。${end}）。その上に見返しを中表に合わせ（ウエストの縫い目と前中心の合印をそろえる）、衿ぐり（衿を挟む）→ 前端 → 裾の折り代の線 と続けて縫う（左右とも）。角の縫い代を切り、衿ぐりのカーブに切り込みを入れて表に返す。見返しの内側の端は始末して、肩とウエストの縫い代に留める。`
          : `見返しを作っていないので、衿を身頃の衿ぐりの表に重ねて仮どめし（後ろ中心・肩の合印を合わせる。${end}）、バイアステープを重ねて衿ぐりを縫い、テープを裏へ倒してまつる。前端はテープなどで始末する（前端は、前中心から持ち出しの幅だけ外の線）。`);
      } else st.push(has("DressSkirtFacing")
        ? joinFacing + "見返しを身頃・スカートと中表に合わせ（ウエストの縫い目と前中心の合印をそろえる）、衿ぐり → 前端 → 裾の折り代の線 と続けて縫う（左右とも）。角の縫い代を切り、衿ぐりのカーブに切り込みを入れて表に返す。見返しの内側の端は始末して、肩とウエストの縫い代に留める。"
        : "見返しを作っていないので、衿ぐりと前端はバイアステープなどで始末する（前端は、前中心から持ち出しの幅だけ外の線）。");
      st.push("スカートの裾を折り代の線で折り上げて始末する" + (has("DressSkirtFacing") ? "（見返しの下の端は、裾の折り代に重ねてまつる）" : "") + "。");
      if (has("Sash")) st.push("共布ベルトの 2 枚を後ろ中心で縫い合わせ、中表に二つ折りして返し口を残して縫い、表に返して口をまつる。脇の縫い目に糸ループを作って通す" + (figHeight("dress") ? "。子ども服では、ずれて片側の端が長くならないよう、後ろ中心で身頃に縫い留める" : "") + "。");
    } else if (garment === "dress") {
      st.push("スカートを作り（脇を縫い、ギャザーを寄せる）、身頃とウエストで縫い合わせる。");
      st.push("後ろ中心を縫い、ファスナーを付ける（あき止まりから下を縫う）。見返しの端をファスナーの所で始末する。");
      st.push("スカートの裾を始末する" + (lining ? "（裏地の裾も別に）" : "") + "。");
      if (has("Sash")) st.push("共布ベルトの 2 枚を後ろ中心で縫い合わせ、中表に二つ折りして返し口を残して縫い、表に返して口をまつる。脇の縫い目に糸ループを作って通す" + (figHeight("dress") ? "。子ども服では、ずれて片側の端が長くならないよう、後ろ中心で身頃に縫い留める" : "") + "。");
    } else if (has("PeplumFront")) {
      st.push("ペプラムの前後を脇で縫い合わせ（後ろ中心も縫う）、裾を細い三つ折りかロックで始末する" + (longFacing() ? "。前端も三つ折りで始末する" : "") + "。");
      st.push("ペプラムを身頃のウエストに中表に合わせ（合印で前中心・脇・後ろ中心をそろえる）、内側の弧の縫い代に切り込みを入れて縫う。");
    } else st.push(v("below_waist") && v("shirttail") > 0 ? "裾は脇で上がるカーブなので、0.5〜0.6 cm 幅の細い三つ折りにして縫う（カーブの所はアイロンで少しずつ折る）" + (longFacing() ? "（前見返しは裾で中表に縫って返してから）" : "") + "。" : jacketLike(garment) && v("below_waist") ? "裾の端をロックミシンで始末し、折り代の線で折り上げて奥をまつる（三つ折りにしない）" + (longFacing() ? "（前見返しは裾で中表に縫って返してから）" : "") + "。" + flareHem + (vent ? "ベンツは、持ち出しと見返しの端をロックミシンで始末し、裾を折り上げてから見返しを折り山で折って裾にまつる。ベンツ止まりの斜めの辺を表から押さえる。" : "") : v("below_waist") ? "裾を折り代の線で三つ折りにして縫う" + (longFacing() ? "（前見返しは裾で中表に縫って返してから）" : "") + "。" : "裾を始末する。");
    if (plk) {
      st.push("左前（型紙の向きのまま裁った方）は、前立て線の内側の細い破線で前端を裁ち落としてある。表前立てを芯を貼ってから中表に左前の前端へ縫い、折り山で折り返して内側をくるみ、両端にステッチをかける。");
      st.push("表前立てにボタンホール（縦、印の位置）を作り、右前（見返しのある方）のボタン付けの印にボタンを付ける。" + (shirtDress && shirtFit.shirt_dress_buttons ? shirtButtons(true) : ""));
    } else if (longFacing() && jacketLike(garment) && has("TailoredCollar") && v("double_breasted") >= 0.5) {
      // ダブルの前合わせ（仮の決め J-60）
      const rows = lapelStyle(v("lapel_buttons")) || 2, top = jacketLap === "m" ? "紳士の合わせで、上前（上に重なる前身頃）は着る人の左。" : jacketLap === "w" ? "婦人の合わせで、上前（上に重なる前身頃）は着る人の右。" : "";
      st.push(`ダブルの前合わせのボタン: 2 列 × ${rows} 段（型紙の印の位置。ウエストをまん中に ${lapelPitch(vals.back_length) / 10} cm おき。左右の前身頃は同じ形）。${top}上前には、外の列（前端から ${dbLen(20, vals.shoulder_width) / 10} cm の横線の印）にボタンホールを作り、内の列（十字の印）に飾りのボタンを付ける。下前には、内の列（十字の印）にボタンを付けて、上前のボタンホールを掛ける。下前の前端は内側で留める: 下前の外の列のいちばん上の印にボタンホールを作り、上前の見返しの側の、内の列のいちばん上の印の所に小さいボタンを付ける。折り返り止まりは 1 段目の 1.5 cm 上で、そこから上は折り返すのでボタンは付けない。`);
    } else if (dressOpen) st.push(`前あきにボタンホールを作り（上に重なる側の前中心。婦人・子どもの女児は着る人の右、紳士・男児は左）、ボタンを付ける。` + (dressCol === "shirt" ? `ボタンは ${1 + dressBtn[0] + dressBtn[1]} 個（台衿 1 個 + 身頃 ${dressBtn[0]} 個 + スカート ${dressBtn[1]} 個。型紙の印の位置。台衿のボタンから同じ間隔で ${cm1(dressFit.dress_button_pitch || 0)} cm）。台衿は、身頃のボタンホールと同じ側の端にボタンホール（横）、反対の端の十字の印にボタンを付ける（型紙の印は、着る人の左がボタンホール。着る人の右を上に重ねるときは、印を左右逆に写す。台衿は左右対称）。` : `ボタンは ${dressBtn[0] + dressBtn[1]} 個（身頃 ${dressBtn[0]} 個 + スカート ${dressBtn[1]} 個。型紙の印の位置、間隔 ${cm1(dressFit.dress_button_pitch || 0)} cm）。`) + `ウエストの縫い目は 2 個のまん中に来る。いちばん下のボタンから裾までは開けておく（歩くゆとり）。`);
    else if (longFacing() && shirtDress && shirtFit.shirt_dress_buttons) st.push(shirtButtons());
    else if (longFacing()) st.push("前あきにボタンホールを作り、ボタンを付ける。" + (has("OpenCollar") ? openFirst : "") + (has("TailoredCollar") && lapelStyle(v("lapel_buttons")) ? `テーラードカラーのボタンは ${lapelStyle(v("lapel_buttons"))} 個（型紙の印の位置。ウエストをまん中に ${lapelPitch(vals.back_length) / 10} cm おき）。折り返り止まりは 1 個目のボタンの 1.5 cm 上で、そこから上は折り返すのでボタンは付けない。` : "") + (jacketLike(garment) ? jacketLap === "m" ? "紳士の合わせ（着る人の左が上）: ボタンホールは着る人の左の前身頃に、ボタンは右の前身頃に付ける（左右の前身頃は同じ形）。" : jacketLap === "w" ? "婦人の合わせ（着る人の右が上）: ボタンホールは着る人の右の前身頃に、ボタンは左の前身頃に付ける（左右の前身頃は同じ形）。" : "" : ""));
    else if (on("back_opening")) st.push("後ろ中心をあき止まりから下を縫う。あきは見返しのある所は見返しと一緒に、その下は縫い代を折ってステッチで始末し、衿ぐりの上にループとボタンを付ける。");
    else if (garment !== "dress") st.push("注: この型紙には前あきがありません（衿ぐりが頭を通る大きさか確かめてください）。");
  }
  return st;
}
// 作り方メモ: 日本語のまとめを 1 枚の HTML に（PDF は英字だけなので）
function specHtml() {
  const g = G(), sz = $("size").value, parts = state.geo.parts;
  const vals = state.values[state.garment] || {};
  const today = new Date().toLocaleDateString("ja-JP");
  const sizeJa = sizeLabel(sz, g);
  let h = `<!DOCTYPE html><html lang="ja"><head><meta charset="utf-8"><title>${esc(g.ja)} ${esc(sizeJa)} 作り方メモ</title>` +
    `<style>body{font-family:sans-serif;max-width:820px;margin:24px auto;padding:0 16px;color:#10131a;line-height:1.6}h1{font-size:22px}h2{font-size:17px;border-bottom:1px solid #ccc;margin-top:28px}` +
    `table{border-collapse:collapse;width:100%}td,th{border-bottom:1px solid #e3e3e3;padding:4px 6px;text-align:left}td.n{text-align:right;white-space:nowrap}.note{color:#555;font-size:13px}.red{color:#c1121f;font-weight:bold}svg{border:1px solid #ddd;margin-top:8px}svg.sil{border:0;display:block;width:220px;height:auto;margin:0}.sils{display:flex;flex-wrap:wrap;gap:16px;break-inside:avoid}.sils figure{margin:0;text-align:center}@media print{h2{break-after:avoid}svg{break-inside:avoid}}</style></head><body>`;
  h += `<h1>${esc(g.ja)}（${esc(sizeJa)}）作り方メモ</h1><p class="note">保存した日: ${esc(today)}。試作の型紙です。式や係数は仮の決めで、パタンナーの確認はまだです。このメモは今の号だけのものです。</p>`;
  // 仕上がりのイメージ（前・後ろ）: 単体の HTML なので固定色、id は 2 枚で別に
  {
    const sv = toSend(vals), pal = { ink: "#10131a", mute: "#5a6170", fill: "#cfdcf2" };
    const nf = silhouette(state.garment, sv, figHeight(state.garment), false, flyPocketClash()).notes, nb = silhouette(state.garment, sv, figHeight(state.garment), true).notes.slice(1);
    const notes = nf.concat(nb.filter((x) => !nf.includes(x)));
    const edn = parts.some((r) => r.edited);
    h += `<section style="break-inside:avoid"><h2>仕上がりのイメージ（目安）</h2><div class="sils">` +
      [[false, "前", "f"], [true, "後ろ", "b"]].map(([bk, cap, suf]) => `<figure>${silhouetteSvg(state.garment, sv, g.ja, bk, { suf: "-" + suf, pal })}<figcaption>${cap}</figcaption></figure>`).join("") +
      `</div><p class="note">${esc(notes.join("・"))}。欄の値から作った模式図で、型紙の形そのものではありません${edn ? "（点の編集は反映しません）" : ""}。</p></section>`;
  }
  {
    const fr = finishedSizes(state.garment, state.geo, toSend(vals));
    if (fr.length) h += `<section style="break-inside:avoid"><h2>仕上がり寸法（目安）</h2>${finishedTable(fr)}<p class="note">描いた仕上がり線から測った値です（点の編集も入ります）。ゆとり = 仕上がり − 採寸。縫い代・ひだ・ギャザー・布の伸びは含みません。</p></section>`;
  }
  h += `<h2>採寸・設定</h2><table>`;
  for (const f of g.fields) {
    const v = vals[f.name];
    if (v == null) continue;
    const t = f.unit === "flag" ? (v >= 0.5 ? "あり" : "なし") : `${+(v / per(f)).toFixed(2)} ${unitJa(f)}`;
    h += `<tr><td>${esc(fieldJa(g, f, vals))}</td><td class="n">${esc(t)}</td></tr>`;
  }
  h += `</table>`;
  const nSeam = Object.keys(state.seams[state.garment] || {}).length;
  if (nSeam) h += `<p class="note">縫い代を個別に変えた線が ${nSeam} 本あります（型紙の裁ち線に入っています）。</p>`;
  const ed = parts.filter((r) => r.edited).map((r) => bareJa(r.ja));
  if (ed.length) h += `<p class="note">点を手で直したパーツ: ${esc(ed.join("、"))}</p>`;
  h += `<h2>裁断の一覧</h2><table><tr><th>パーツ</th><th class="n">枚数</th><th class="n">接着芯</th></tr>`;
  let total = 0;
  for (const r of parts) { total += (r.cutn || [1])[0]; h += `<tr><td>${esc(bareJa(r.ja))}${liningCloth(r) ? "（裏地の布）" : ""}</td><td class="n">${esc(cutText(r.cutn))}</td><td class="n">${fusText(r)}</td></tr>`; }
  h += `<tr><td><b>合計</b></td><td class="n"><b>${total} 枚</b></td><td></td></tr></table>`;
  h += `<h2>縫う順番（あらまし）</h2><ol>${sewSteps(parts, state.garment, vals).map((t) => `<li>${esc(t)}</li>`).join("")}</ol><p class="note">一般的な順番の目安で、仮の決めです。生地や縫い方で前後します。</p>`;
  h += `<h2>用尺の目安</h2><table><tr><th>生地幅</th><th class="n">向き自由</th><th class="n">一方向の柄</th></tr>`;
  for (const fw of [110, 150]) {
    const cell = (one) => { const r = call({ op: "marker", parts: partsForOps(), fabric_width: fw * 10, one_way: one }); return r.ok ? `${r.meters.toFixed(1)} m` : "入りません"; };
    h += `<tr><td>${fw} cm</td><td class="n">${cell(false)}</td><td class="n">${cell(true)}</td></tr>`;
  }
  const hasLining = parts.some((r) => r.name.endsWith("Lining")), hasFus = parts.some((r) => r.fusn);
  const left = ["縮み", "柄合わせ"].concat(hasFus ? [] : ["接着芯"], hasLining ? [] : ["裏地"]).join("・");
  const below = [hasLining ? "裏地" : "", hasFus ? "接着芯" : ""].filter(Boolean).join("と");
  h += `</table><p class="note">1 枚ずつ並べたときの長さです。${left}は入っていません${below ? `（${below}は下の表）` : ""}。少し多めに買ってください。</p>`;
  if (hasLining) {
    h += `<h2>裏地の用尺</h2><table><tr><th>生地幅</th><th class="n">向き自由</th></tr>`;
    for (const fw of [90, 120]) {
      const r = call({ op: "marker", parts: partsForOps(), fabric_width: fw * 10, one_way: false, lining: true });
      h += `<tr><td>${fw} cm</td><td class="n">${r.ok ? `${r.meters.toFixed(1)} m` : "入りません"}</td></tr>`;
    }
    h += `</table>`;
  }
  if (hasFus) {
    h += `<h2>接着芯の用尺</h2><table><tr><th>芯の幅</th><th class="n">向き自由</th></tr>`;
    for (const fw of [90, 112]) {
      const r = call({ op: "marker", parts: partsForOps(), fabric_width: fw * 10, one_way: false, fusible: true });
      h += `<tr><td>${fw} cm</td><td class="n">${r.ok ? `${r.meters.toFixed(1)} m` : "入りません"}</td></tr>`;
    }
    h += `</table><p class="note">芯は裁断の一覧の「接着芯」の枚数を、パーツと同じ形（縫い代込み）で並べた長さです。カフスは二つ折りの全体に貼ります（仮の決め）。${parts.some((r) => (r.labels || []).some((l) => /^FUSE HEM /.test(l.en || ""))) ? "「帯」のパーツは、裾（袖口）の裁ち端から書いてある高さまでの帯だけを並べています。" : ""}</p>`;
  }
  const c = checks();
  if (c.length) {
    h += `<h2>縫い合わせのチェック</h2><table>`;
    for (const [n, v, lim, note, unit] of c) {
      const over = lim != null && Math.abs(v) > lim;
      const t = unit === "ratio" ? v.toFixed(2) + " 倍" : (v >= 0 ? "+" : "") + cm1(v) + " cm";
      h += `<tr><td>${esc(n)}<br><span class="note">${esc(note)}</span></td><td class="n${over ? " red" : ""}">${esc(t)}${over ? "（要確認）" : ""}</td></tr>`;
    }
    h += `</table>`;
  }
  const w = (state.draft.warnings || []).map((x) => x.reason);
  if (w.length) h += `<h2>注意</h2><ul>${w.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`;
  h += `<h2>型紙（縮小）</h2><p class="note">赤が裁ち線、黒が仕上がり線、青が地の目とダーツです。実寸の型紙は PDF で保存してください。</p>${patternSvg(false)}`;
  return h + `</body></html>`;
}
$("specsave").addEventListener("click", () => {
  if (!state.geo || !state.draft || state.draft.garment !== state.garment || state.draftOk === false) { msg("型紙ができていないので、メモを作れません。入力を直してください。", true); return; }
  save(baseName() + "-memo.html", specHtml(), "作り方メモ");
});

function nestPdf() {
  if (!state.grades) return;
  const parts = [];
  state.grades.forEach((gs, gi) => {
    if (!gs.parts) return;
    for (const p of gs.parts) {
      const [dx, dy] = gradeShift(p);
      const mv = (pts) => pts.map(([x, y]) => [x + dx, y + dy]);
      const lb = (p.labels[0] || { at: [0, 0], en: p.name });
      parts.push({ name: p.name, stitch: mv(p.stitch), cut: [], darts: [], grain: gi === 0 ? p.grain.map(mv) : [], notch: (p.userNotch || []).map((u) => mv(u.line)),
        labels: [{ at: [lb.at[0] + dx, lb.at[1] + dy - 14 * gi], en: `${lb.en} ${gs.size}`, ja: `${lb.ja || lb.en} ${sizeLabel(gs.size)}` }] });
    }
  });
  const q = { op: "pdf", parts, note: `SAMPLE - provisional grading (size-table items only). ${state.garment} sizes ${state.grades.map((g) => g.size).join("/")}`, ...paperOpts() };
  const why = withJa(q, `見本・仮のグレーディング（寸法表の項目だけ）。${G().ja} ${state.grades.map((x) => sizeLabel(x.size)).join("・")}`);
  const r = call(q);
  if (!r.ok) { msg(r.reason, true); return; }
  save(`${state.garment}-nest${paperSuffix()}.pdf`, fromB64(r.pdf), pdfDone(r, "ネスト図の PDF") + why);
}
function setGrade(on) {
  state.grade = on;
  $("grade").setAttribute("aria-pressed", String(on));
  $("morebtn").classList.toggle("on", on);
  computeGrades(); draw(); propPane(); autosave();
}
$("grade").addEventListener("click", () => setGrade(!state.grade));
window.addEventListener("keydown", (e) => { if (!document.querySelector("dialog[open]") && !typing() && !e.ctrlKey && !e.metaKey && e.key.toLowerCase() === "g") setGrade(!state.grade); });
$("new").addEventListener("click", () => {
  snapshot();
  applyDoc({ garment: state.meta.garments[0].id, size: {}, values: {}, edits: {}, seams: {}, notches: {}, pops: {}, layers: Object.fromEntries(LAYERS.map((l) => [l[0], l[3]])), grade: false });
  fit(); msg("新しい型紙にしました（元に戻すで前の作業に戻せます）。");
});
$("save").addEventListener("click", () => {
  const d = new Date(), pad = (n) => String(n).padStart(2, "0");
  save(`pattern-${state.garment}-${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}.json`, JSON.stringify(docOf(), null, 1), "作業ファイル");
});
$("open").addEventListener("click", () => $("file").click());
$("file").addEventListener("change", async () => {
  const f = $("file").files[0];
  $("file").value = "";
  if (!f) return;
  let d = null;
  try { d = cleanDoc(JSON.parse(await f.text())); } catch (e) { d = null; }
  if (!d) { msg("このファイルは型紙CADの作業ファイルではありません。", true); return; }
  snapshot(); applyDoc(d); fit();
  msg(`「${f.name}」を開きました。`);
});

// ---- 共有コード: 今のアイテムの作業だけを、圧縮して文字列に（AC1: = deflate-raw、AC0: = 圧縮なし） ----
const SHARE_MAX_TEXT = 200000, SHARE_MAX_BYTES = 2000000;
const hasCS = (() => { try { new CompressionStream("deflate-raw"); new DecompressionStream("deflate-raw"); return true; } catch (e) { return false; } })();
const roundDeep = (v) => (typeof v === "number" ? Math.round(v * 1e4) / 1e4 : Array.isArray(v) ? v.map(roundDeep) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, roundDeep(x)])) : v);
function sharePayload() {
  const g = state.garment, pick = (o) => (o && o[g] !== undefined ? { [g]: o[g] } : {});
  const edits = Object.fromEntries(Object.entries(state.edits).filter(([k]) => k.startsWith(g + "|")));
  return roundDeep({ app: "appare-craft-web", version: 1, hemFold: 1, garment: g, size: pick(state.size), values: pick(state.values), edits, seams: pick(state.seams), notches: pick(state.notches), pops: pick(state.pops) });
}
function b64url(bytes) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
function unb64url(s) {
  const b = atob(s.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((s.length + 3) % 4));
  const out = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) out[i] = b.charCodeAt(i);
  return out;
}
async function streamBytes(stream, max) {
  const r = stream.getReader(), parts = [];
  let n = 0;
  for (;;) {
    const { done, value } = await r.read();
    if (done) break;
    n += value.length;
    if (n > max) { r.cancel(); throw new Error("too big"); }
    parts.push(value);
  }
  const out = new Uint8Array(n);
  let o = 0;
  for (const v of parts) { out.set(v, o); o += v.length; }
  return out;
}
async function shareEncode() {
  const raw = new TextEncoder().encode(JSON.stringify(sharePayload()));
  if (!hasCS) return "AC0:" + b64url(raw);
  const z = await streamBytes(new Blob([raw]).stream().pipeThrough(new CompressionStream("deflate-raw")), SHARE_MAX_BYTES);
  return "AC1:" + b64url(z);
}
// 共有コードを作業に。だめなら理由の文字列を投げる
async function shareDecode(text) {
  const s = String(text || "").replace(/[\s\u200b-\u200d\ufeff]/g, "");
  if (s.length > SHARE_MAX_TEXT) throw new Error("共有コードが長すぎます。");
  if (!/^AC[01]:[A-Za-z0-9_-]+$/.test(s)) throw new Error("共有コードの形ではありません（AC1: で始まる文字列を、全部貼り付けてください）。");
  let bytes;
  try { bytes = unb64url(s.slice(4)); } catch (e) { throw new Error("共有コードが途中で切れているか、壊れています。"); }
  if (s[2] === "1") {
    if (!hasCS) throw new Error("このブラウザは圧縮した共有コードを読めません。新しいブラウザで開いてください。");
    try { bytes = await streamBytes(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw")), SHARE_MAX_BYTES); } catch (e) { throw new Error("共有コードが途中で切れているか、壊れています。"); }
  }
  let d;
  try { d = cleanDoc(JSON.parse(new TextDecoder().decode(bytes))); } catch (e) { d = null; }
  if (!d) throw new Error("型紙CADの共有コードではありません。");
  // 今の作業に、そのアイテムの分だけ差し替える（ほかのアイテムと表示の設定はそのまま）
  const g = d.garment, cur = JSON.parse(JSON.stringify(docOf()));
  const edits = Object.fromEntries(Object.entries(cur.edits).filter(([k]) => !k.startsWith(g + "|")));
  for (const [k, v] of Object.entries(d.edits)) if (k.startsWith(g + "|")) edits[k] = v;
  const put = (o, v) => { const x = { ...o }; if (v === undefined) delete x[g]; else x[g] = v; return x; };
  return { ...cur, garment: g, size: put(cur.size, d.size[g]), values: put(cur.values, d.values[g]), edits, seams: put(cur.seams, d.seams[g]), notches: put(cur.notches, d.notches[g]), pops: put(cur.pops, d.pops[g]), grade: state.grade, layers: state.layers };
}
async function shareOpen(text) {
  const doc = await shareDecode(text);
  snapshot(); applyDoc(doc); fit();
}
// ---- 狭い画面のメニュー（ふだん使わないボタンをしまう） ----
const moreOpen = () => $("top").classList.contains("open");
function setMore(on) { $("top").classList.toggle("open", on); $("morebtn").setAttribute("aria-expanded", String(on)); }
$("morebtn").addEventListener("click", () => setMore(!moreOpen()));
// 中のボタンを押したら閉じる（先に閉じてメニューのボタンにフォーカスを戻す。ダイアログはこのボタンに戻る）
$("more").addEventListener("click", (e) => { if (e.target.closest("button") && moreOpen()) { setMore(false); $("morebtn").focus(); } }, true);
document.addEventListener("pointerdown", (e) => { if (moreOpen() && !e.target.closest("#more,#morebtn")) setMore(false); }, true);
window.addEventListener("keydown", (e) => { if (e.key === "Escape" && moreOpen()) { setMore(false); $("morebtn").focus(); e.stopPropagation(); e.preventDefault(); } }, true);
const shareDlg = $("sharedlg");
$("share").addEventListener("click", async () => {
  $("sharecode").value = "作っています…"; $("sharein").value = ""; $("shareerr").textContent = ""; $("sharelen").textContent = "";
  if (!shareDlg.open) shareDlg.showModal();
  try { const c = await shareEncode(); $("sharecode").value = c; $("sharelen").textContent = `${c.length.toLocaleString()} 文字`; }
  catch (e) { $("sharecode").value = ""; $("shareerr").textContent = "共有コードを作れませんでした。"; }
});
$("sharecopy").addEventListener("click", () => {
  const ta = $("sharecode"), c = ta.value;
  const fallback = () => { ta.focus(); ta.select(); let ok = false; try { ok = document.execCommand("copy"); } catch (e) { ok = false; } $("shareerr").textContent = ok ? "コピーしました。" : "選んだ文字を Ctrl+C（Mac は ⌘+C）でコピーしてください。"; };
  if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(c).then(() => { $("shareerr").textContent = "コピーしました。"; }, fallback);
  else fallback();
});
$("shareopen").addEventListener("click", async () => {
  try { await shareOpen($("sharein").value); shareDlg.close(); msg("共有コードの型紙を開きました（元に戻すで前の作業に戻せます）。"); }
  catch (e) { $("shareerr").textContent = e.message; }
});
$("shareclose").addEventListener("click", () => shareDlg.close());
shareDlg.addEventListener("click", (e) => { if (e.target === shareDlg) shareDlg.close(); });
async function openHash() {
  const h = location.hash || "";
  if (!h.startsWith("#ac=")) return;
  try { await shareOpen(decodeURIComponent(h.slice(4))); msg("リンクの型紙を開きました（元に戻すで前の作業に戻せます）。"); }
  catch (e) { msg(e.message, true); }
  try { history.replaceState(null, "", location.pathname + location.search); } catch (e) { /* 消せなくても困らない */ }
}
window.addEventListener("hashchange", () => { if (state.meta) openHash(); });

// ---- 開始 ----
const ro = new ResizeObserver(() => { const b = $("wrap").getBoundingClientRect(); W = b.width; H = b.height; fit(); });
layersPane();
loadWasm().then(() => {
  state.meta = call({ op: "meta" });
  $("garment").innerHTML = state.meta.garments.map((g) => `<option value="${esc(g.id)}">${esc(g.ja)}</option>`).join("");
  $("loading").remove();
  let restored = null;
  try { const s = localStorage.getItem(STORE); restored = s && cleanDoc(JSON.parse(s)); } catch (e) { restored = null; }
  if (restored) { applyDoc(restored); msg("前回の作業を開きました。「新規」で最初からにできます。"); }
  else { patternPane(); redraft(); }
  ro.observe($("wrap"));
  openHash();
}).catch((e) => { $("loading").textContent = "製図の計算を読み込めませんでした: " + e.message; });
$("fsearch").addEventListener("input", (e) => { if (!e.isComposing) panelState(); });
$("fsearch").addEventListener("compositionend", () => panelState());
$("fopen").addEventListener("click", () => {
  state.openAll = !state.openAll;
  // 「すべて閉じる」は今のアイテムのグループを全部閉じる（開け直しは見出しを押す）
  if (!state.openAll) state.open = Object.fromEntries([...new Set(G().fields.map((f) => f.group))].map((g) => [g, false]));
  panelState();
});
$("styles").innerHTML = STYLE_GROUPS.map(([label, re]) => `<span class="sg">${esc(label)}</span>` + STYLE_PRESETS.map((p, i) => (p[4] ? p[4] === label : re.test(p[1])) ? `<button type="button" class="btn" data-style="${i}" title="${esc(p[3])}">${esc(p[0])}</button>` : "").join("")).join("");
$("profapply").addEventListener("click", profileApply);
$("profsave").addEventListener("click", profileSave);
$("profdel").addEventListener("click", profileDelete);
$("profname").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); profileSave(); } });
profilePane();
$("styles").addEventListener("click", (e) => { const b = e.target.closest("[data-style]"); if (b) stylePreset(+b.dataset.style); });
window.__cad = { state, checks, finishedSizes, toSend, migrateHemFold, silhouette, figHeight, silhouetteSvg, toScreen, specHtml, call, STYLE_PRESETS, SHAPE_TOGGLES, KID_STYLE, MEN_STYLE, RELABEL, fieldJa, KEEP_ON_STYLE, lapelPitch, dbLen, dbExt, docOf, applyDoc, PROFILE_STORE, shareEncode, shareDecode }; // 動作確認用
}
