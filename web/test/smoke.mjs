// ブラウザ版の一通りの確認（Playwright）。使い方: ./web/build.sh のあと node web/test/smoke.mjs
// 出力は 1 行ずつ「ok  名前」か「FAIL 名前」、FAIL が 1 つでもあれば終了コード 1。4 コアで 2 分半ほど
// （phase 224: 決まった時間の待ちをやめ、状態を見て待つ。待ち方は下の settle / until / flush / ready）。
// 新しい確認を足すときも waitForTimeout は使わず、操作のあとは settle、非同期の結果は until で待つ。
// 全アイテムの描画、線の選択、縫い代、合印、保存→新規→開く、元に戻す、グレーディング、PDF/DXF/用尺。
import { createRequire } from "node:module";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { chromium } = createRequire(import.meta.url)("playwright");
const page_url = new URL("../dist/index.html", import.meta.url).href;
const tmp = mkdtempSync(join(tmpdir(), "cad-"));
let failed = 0;
const check = (ok, what, info) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}${!ok && info ? " (" + info + ")" : ""}`); if (!ok) failed++; };

const b = await chromium.launch();
// ---- 待ち方（phase 224）----
// 画面は操作のイベントの中で製図と描画まで済ませる（非同期は: 読み込み、500 ms 後の自動保存、ファイルを開く、共有コード、
// 表示の大きさが変わったあとの合わせ直し）。だから決まった時間は待たず、次のどれかで待つ。
//   settle(pg)   … 描画 2 回ぶん（大きさの変化に合わせ直すのを含む）が済むまで
//   until(pg, f) … 確かめたい状態 f になるまで（ならなければ進んで、後ろの check が FAIL を出す）
//   flush(pg)    … 予約済みの自動保存が済むまで（読み込み直す前に）
//   ready(pg)    … 読み込みと最初の製図が済むまで
// 自動保存の予約は、ページの setTimeout（1 秒以下）を数えて知る（アプリには手を入れない）。
const TRACK = () => {
  const st = window.setTimeout, ct = window.clearTimeout, pend = new Set();
  window.__pend = pend;
  window.setTimeout = (fn, ms, ...a) => {
    if (typeof fn !== "function" || ms > 1000) return st(fn, ms, ...a);
    const id = st(() => { pend.delete(id); fn(...a); }, ms);
    pend.add(id); return id;
  };
  window.clearTimeout = (id) => { pend.delete(id); ct(id); };
};
{
  const nc = b.newContext.bind(b);
  b.newContext = async (o) => { const c = await nc(o); await c.addInitScript(TRACK); return c; };
  b.newPage = async (o) => (await b.newContext(o)).newPage();
}
const settle = (pg) => pg.evaluate(() => new Promise((r) => {
  const t = setTimeout(r, 1000); // 描画が止まっている表示でも進む
  requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(t); const c = new MessageChannel(); c.port1.onmessage = () => r(); c.port2.postMessage(0); }));
}));
const until = async (pg, f, arg) => { await pg.waitForFunction(f, arg, { timeout: 5000 }).catch(() => {}); await settle(pg); };
const flush = (pg) => until(pg, () => !window.__pend || window.__pend.size === 0);
const ready = (pg) => until(pg, () => window.__cad && __cad.state.meta && __cad.state.geo && !document.getElementById("loading"));
const reload = async (pg) => { await flush(pg); await pg.reload(); await ready(pg); };
const ctx = await b.newContext({ viewport: { width: 1366, height: 820 }, acceptDownloads: true });
const p = await ctx.newPage();
const errs = [];
p.on("pageerror", (e) => errs.push(e.message));
p.on("console", (m) => m.type() === "error" && errs.push(m.text()));
await p.goto(page_url);
await p.waitForSelector("rect[data-h]");
// 設定パネル: はじめは採寸以外のグループが閉じている。検索・すべて開く
{
  const openOf = () => p.$$eval("#fields details.grp", (ds) => ds.map((d) => `${d.dataset.grp}:${d.open}`));
  const o0 = await openOf();
  check(o0.includes("body:true") && o0.some((x) => x.endsWith(":false")), "グループの折りたたみ", o0.join(" "));
  await p.fill("#fsearch", "ポケット"); await settle(p);
  const vis = await p.$$eval("#fields .fld", (fs) => fs.filter((f) => !f.hidden && f.closest("details").open).map((f) => f.dataset.q));
  check(vis.length > 0 && vis.every((q) => q.includes("ポケット")) && /件/.test(await p.textContent("#fsres")), "欄を探す", vis.join("|"));
  await p.fill("#fsearch", "ありえない欄"); await settle(p);
  check((await p.textContent("#fsres")).includes("見つかりません"), "欄が見つからない");
  await p.fill("#fsearch", ""); await settle(p);
  check(JSON.stringify(await openOf()) === JSON.stringify(o0), "検索を消すと元の開き方");
  await p.click("#fopen"); await settle(p);
  check((await openOf()).every((x) => x.endsWith(":true")), "すべて開く");
  // 閉じたグループの欄がエラーになったら、そのグループを開く
  await p.click("#fopen"); await settle(p);
  check((await openOf()).every((x) => x.endsWith(":false")), "すべて閉じる");
  const setv = (v) => p.evaluate((v) => { const e = document.getElementById("f-pocket_width"); e.value = v; e.dispatchEvent(new Event("input", { bubbles: true })); }, v);
  await setv("-5"); await settle(p);
  check(await p.$eval("details[data-grp=pocket]", (d) => d.open) && (await p.textContent("#perr")).trim() !== "", "エラーの欄のグループが開く");
  await setv("0"); await settle(p);
  await p.click("#fopen"); await settle(p);
}
const box = await p.$eval("#cv", (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top]; });
const st = (f) => p.evaluate(f);
// 区間の中で、編集点からいちばん離れた位置（画面座標）
const segPt = (piece, ci, si) => p.evaluate(([piece, ci, si]) => {
  const s0 = __cad.state, pp = s0.geo.parts.find((q) => q.name === piece), s = pp.curves[ci].segs[si].pts;
  const hs = s0.geo.parts.flatMap((q) => q.handles.map((h) => h.pos));
  let best = null, bd = -1;
  for (let i = 0; i < s.length - 1; i++) {
    const q = [(s[i][0] + s[i + 1][0]) / 2, (s[i][1] + s[i + 1][1]) / 2];
    const d = Math.min(...hs.map((h) => Math.hypot(h[0] - q[0], h[1] - q[1])));
    if (d > bd) { bd = d; best = q; }
  }
  return __cad.toScreen(best);
}, [piece, ci, si]);
const click = async (xy, mod) => {
  if (mod) await p.keyboard.down(mod);
  await p.mouse.click(box[0] + xy[0], box[1] + xy[1]);
  if (mod) await p.keyboard.up(mod);
  await settle(p);
};
const showPat = () => p.click("[data-tab=pat]");

// 全アイテム
const ids = await st(() => __cad.state.meta.garments.map((g) => g.id));
for (const id of ids) {
  await showPat(); await p.selectOption("#garment", id); await settle(p);
  const n = await st(() => __cad.state.geo.parts.length);
  // レギンス（Y-02）・かぼちゃパンツ（BL-02）・スタイ（ST-02）は、パーツ 1 つ（2 枚裁つ）
  check(n > (id === "leggings" || id === "bloomers" || id === "stai" || id === "tulip" || id === "babyhat" ? 0 : 1) && !(await p.$eval("#perr", (e) => e.classList.contains("err"))), `${id}: ${n} パーツ`);
}
await showPat(); await p.selectOption("#garment", "tight"); await settle(p);
const cut0 = await st(() => JSON.stringify(__cad.state.geo.parts[0].cut));

// 線の選択と縫い代
await click(await segPt("FrontSkirt", 1, 0));
check(await st(() => __cad.state.sel && __cad.state.sel.kind === "line"), "線を選べる");
await p.fill("#seamv", "2"); await p.press("#seamv", "Tab"); await settle(p);
check(await st(() => Math.abs(__cad.state.geo.parts[0].curves[1].segs[0].allow - 20) < 0.5), "縫い代 2 cm");

// 合印ツール
await p.click('[data-tool="notch"]');
await click(await segPt("FrontSkirt", 1, 0));
check(await st(() => __cad.state.geo.parts[0].userNotch.length === 1), "合印を足す");
const nline = await st(() => __cad.state.geo.parts[0].userNotch[0].line);
check(await st(() => { const u = __cad.state.geo.parts[0].userNotch[0]; const q = u.line[1]; const poly = __cad.state.geo.parts[0].stitch; let c = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const a = poly[i], b = poly[j]; if ((a[1] > q[1]) !== (b[1] > q[1]) && q[0] < a[0] + ((q[1] - a[1]) / (b[1] - a[1])) * (b[0] - a[0])) c = !c; } return c; }), "合印は内側向き");
const draftNotch = await st(() => __cad.state.geo.parts[0].notch.length);
const pos = await st(() => __cad.toScreen(__cad.state.geo.parts[0].userNotch[0].pos));
await click(pos);
check(await st(() => __cad.state.geo.parts[0].userNotch.length === 0 && __cad.state.geo.parts[0].notch.length) === draftNotch, "合印を消す（製図式の合印は残る）");
await p.keyboard.press("Control+z"); await settle(p);
check(await st(() => __cad.state.geo.parts[0].userNotch.length === 1), "元に戻すで合印が戻る");
// 相手の線へ写す
await p.click('[data-tool="select"]');
await click(await segPt("FrontSkirt", 1, 0));
await click(await segPt("BackSkirt", 1, 0), "Alt");
await p.click("#ncopy0"); await settle(p);
check(await st(() => __cad.state.geo.parts[1].userNotch.length === 1), "相手の線へ写す");

// 保存 → 新規 → 開く
const [ds] = await Promise.all([p.waitForEvent("download"), p.click("#save")]);
const file = join(tmp, "proj.json"); await ds.saveAs(file);
const doc = JSON.parse(readFileSync(file, "utf8"));
check(doc.notches && doc.notches.tight.length === 2 && doc.seams.tight, "作業ファイルに合印と縫い代");
await p.click("#new"); await settle(p);
check(await st(() => JSON.stringify(__cad.state.geo.parts[0].cut)) === cut0, "新規で最初に戻る");
await p.setInputFiles("#file", file); await until(p, () => document.getElementById("msg").textContent.includes("を開きました"));
check(await st(() => __cad.state.geo.parts[0].userNotch.length === 1 && __cad.state.geo.parts[1].userNotch.length === 1), "開くで合印が戻る");

// グレーディングとネスト図
await p.click("#grade"); await settle(p);
check(await st(() => __cad.state.grades.every((g) => g.parts && g.parts[0].userNotch.length === 1)), "グレーディングの全号に合印");
await click(await segPt("FrontSkirt", 0, 1));
await p.click("[data-tab=prop]");
const [dn] = await Promise.all([p.waitForEvent("download"), p.click("#nestpdf")]);
check(dn.suggestedFilename().endsWith(".pdf"), "ネスト図 PDF");
await p.click("#grade");

// 出力
const [dd] = await Promise.all([p.waitForEvent("download"), p.click("text=DXF")]);
const dxf = join(tmp, "x.dxf"); await dd.saveAs(dxf);
check(readFileSync(dxf, "utf8").includes("NOTCH"), "DXF に合印");
const [dp] = await Promise.all([p.waitForEvent("download"), p.click("text=PDF（実寸）")]);
check(dp.suggestedFilename().endsWith(".pdf"), "PDF");
await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
check(/m/.test(await p.textContent("#mkres")), "用尺");
await p.fill("#rpa", "8"); await p.fill("#rpc", "6"); await p.click("#mkrun"); await settle(p);
{
  const t = await p.textContent("#mkres");
  const r = await st(() => __cad.state.marker);
  check(/柄合わせなしなら/.test(t) && r.meters >= r.plain_meters && (await p.$$("#mk path[stroke-opacity]")).length > 3, "柄合わせの用尺", t.slice(0, 80));
}
await p.fill("#rpa", "0"); await p.fill("#rpc", "0");
// 二つ折り（M-05）: 半分の幅、折り山の線、結果のひとこと
await p.check("#folded"); await p.click("#mkrun"); await settle(p);
{
  const t = await p.textContent("#mkres"), r = await st(() => __cad.state.marker), flat = await st(() => __cad.call({ op: "marker", parts: __cad.state.geo.parts, fabric_width: 1100, one_way: false }));
  check(r.folded === true && Math.abs(r.usable * 2 - flat.usable) < 1e-6 && /二つ折り/.test(t) && (await p.$$("#mk path[stroke-width='1.6']")).length === 1, "二つ折りの用尺", t.slice(0, 80));
}
await p.uncheck("#folded");
// 仕上がり寸法（V-06）: 既定の号ではヒップ・バスト = 採寸 + ゆとり、全アイテムで NaN なし
await showPat();
{
  const fin = (id) => p.evaluate((id) => { const c = __cad.state; return c.garment === id ? __cad.finishedSizes(id, c.geo, __cad.toSend(c.values[id] || {})).map((r) => [r.label, r.finished, r.body, r.ease]) : null; }, id);
  const want = { tight: ["ヒップ", "hip"], pants: ["ヒップ", "hip"], bodice_sleeve: ["バスト", "bust"], tee: ["バスト", "bust"] };
  let bad = [];
  for (const id of await p.evaluate(() => [...document.querySelectorAll("#garment option")].map((o) => o.value))) {
    await p.selectOption("#garment", id); await settle(p);
    const r = await fin(id), v = await p.evaluate((id) => __cad.toSend(__cad.state.values[id] || {}), id);
    if (!r || r.some((x) => !isFinite(x[1]))) bad.push(id + " NaN");
    if (want[id]) { const [lab, f] = want[id], x = r.find((x) => x[0] === lab); if (!x || Math.abs(x[1] - (v[f] + v[f + "_ease"])) > 5) bad.push(id + " " + JSON.stringify(x)); }
    if (["tight", "pants", "bodice", "tee", "gather"].includes(id) && r.length && !(await p.$("#finbox"))) bad.push(id + " no box");
  }
  check(!bad.length, "仕上がり寸法の表", bad.join(", "));
  // 丈（V-10）: スカート丈 = 丈、着丈 = 背丈（腰丈は + 丈）、袖丈 = 袖丈、パンツの脇丈は脇線の長さ
  {
    const L = async (id) => { await p.selectOption("#garment", id); await settle(p); return p.evaluate((id) => { const c = __cad.state, v = __cad.toSend(c.values[id] || {}), r = __cad.finishedSizes(id, c.geo, v), g = (l) => (r.find((x) => x.label === l) || {}).finished; return { sk: g("スカート丈"), ki: g("着丈"), so: g("袖丈"), wa: g("脇丈"), side: id === "pants" ? c.geo.parts.find((q) => q.name === "FrontPants").curves[1].len : 0, v }; }, id); };
    const t = await L("tight"), bs = await L("bodice_sleeve"), te = await L("tee"), pa = await L("pants"), dr = await L("dress");
    const near = (a, b) => a != null && Math.abs(a - b) < 5;
    check(near(t.sk, t.v.length) && near(bs.ki, bs.v.back_length) && near(bs.so, bs.v.sleeve_length) && near(te.ki, te.v.back_length + te.v.below_waist) && near(pa.wa, pa.side) && near(dr.ki, dr.v.back_length + dr.v.skirt_length), "仕上がり寸法の丈", JSON.stringify([t.sk, bs.ki, bs.so, te.ki, pa.wa, dr.ki]));
    // ヨーク・後ろヨーク・ペプラム（V-10 の続き）
    const setf = async (n, v) => { if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); } if (v === true) await p.check("#f-" + n); else await p.fill("#f-" + n, String(v)); await p.dispatchEvent("#f-" + n, "change"); await settle(p); };
    const get = () => p.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values[c.garment] || {}), r = __cad.finishedSizes(c.garment, c.geo, v), g = (l) => (r.find((x) => x.label === l) || {}).finished; return { sk: g("スカート丈"), hip: g("ヒップ"), ki: g("着丈"), v }; });
    await p.selectOption("#garment", "tight"); await settle(p); await setf("yoke_depth", 8); const ty = await get(); await setf("yoke_depth", 0);
    await p.selectOption("#garment", "bodice_sleeve_shirt"); await settle(p); await setf("shirt_yoke", 7); const sy = await get(); await setf("shirt_yoke", 0);
    await p.selectOption("#garment", "bodice"); await settle(p); await setf("peplum", 15); const pp = await get(); await setf("peplum", 0);
    check(near(ty.sk, ty.v.length) && near(ty.hip, ty.v.hip + ty.v.hip_ease) && near(sy.ki, sy.v.back_length + sy.v.below_waist) && near(pp.ki, pp.v.back_length + pp.v.peplum), "仕上がり寸法の丈（ヨーク・ペプラム）", JSON.stringify([ty.sk, ty.hip, sy.ki, sy.v.below_waist, pp.ki, pp.v.peplum]));
    // タック・前あき・後ろヨークのパンツのヒップ（ジーンズ風・ワイドの完成形と、タック 3 cm）
    const ph = async () => p.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values[c.garment] || {}), r = __cad.finishedSizes(c.garment, c.geo, v).find((x) => x.label === "ヒップ"); return [r ? r.finished : null, v.hip + v.hip_ease]; });
    await p.selectOption("#garment", "pants"); await settle(p); await setf("front_tuck", 3); const pt = await ph(); await setf("front_tuck", 0);
    await setf("front_fly", true); await setf("back_yoke", 8); const pf = await ph(); await p.uncheck("#f-front_fly"); await p.dispatchEvent("#f-front_fly", "change"); await setf("back_yoke", 0);
    check([pt, pf].every(([a, b]) => a != null && Math.abs(a - b) < 5), "パンツのヒップ（タック・前あき・後ろヨーク）", JSON.stringify([pt, pf]));
    // 子ども 100 の脇ポケット（B-32）: 口が小さくなり、ヒップの線より上に収まるので仕上がりのヒップが出る
    await p.selectOption("#size", "100"); await settle(p); await setf("side_pocket", true); const pk = await ph();
    await p.uncheck("#f-side_pocket"); await p.dispatchEvent("#f-side_pocket", "change"); await settle(p); await p.selectOption("#size", "9"); await settle(p);
    check(pk[0] != null && Math.abs(pk[0] - pk[1]) < 5, "子どもの脇ポケット", JSON.stringify(pk));
  }
  // 裾回り（フレア・ワンピース）と、プリーツのひとこと
  const hemOf = async (id) => { await p.selectOption("#garment", id); await settle(p); return p.evaluate((id) => { const c = __cad.state, by = (n) => c.geo.parts.find((q) => q.name === n), L = (n) => by(n).curves[0].segs[0].len; const r = __cad.finishedSizes(id, c.geo, __cad.toSend(c.values[id] || {})); return { r: r.map((x) => [x.label, x.finished]), f: id === "flare" ? 2 * L("FrontFlare") : id === "dress" ? L("DressFrontSkirt") + 2 * L("DressBackSkirt") : 0, note: !!document.getElementById("finnote") }; }, id); };
  const fl = await hemOf("flare"), dr = await hemOf("dress"), pl = await hemOf("pleat");
  const near = (o, lab) => o.r.some((x) => x[0] === lab && Math.abs(x[1] - o.f) < 0.5);
  check(near(fl, "裾回り") && near(dr, "裾回り") && dr.r.some((x) => x[0] === "バスト") && pl.note && !pl.r.length, "仕上がり寸法（フレア・ワンピースの裾、プリーツ）", JSON.stringify([fl, dr, pl]));
  await p.selectOption("#garment", "tight"); await settle(p);
  check(/仕上がり寸法（目安）/.test(await st(() => __cad.specHtml())) && /\+4\.0 cm/.test(await p.textContent("#finbox")), "仕上がり寸法（メモ・ゆとり）");
  // ゆとりの目安（V-07）: 既定は ふつう、ヒップのゆとり 1 cm で きつめ とひとこと
  {
    const t0 = await p.textContent("#finbox");
    if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
    await p.fill("#f-hip_ease", "1"); await p.dispatchEvent("#f-hip_ease", "change"); await settle(p);
    const t1 = await p.textContent("#finbox");
    check(/ふつう/.test(t0) && !/きつめ/.test(t0) && /きつめ/.test(t1) && /窮屈/.test(t1), "ゆとりの目安", t1.slice(0, 120));
    // 標準に戻す（V-09）: ボタンでヒップのゆとり 4 cm、きつめが消える、元に戻すで 1 cm
    const b0 = !!(await p.$("#easefix"));
    await p.$eval("#easefix", (e) => e.click()); await settle(p); // プロパティタブは裏にあるので直接押す
    const v1 = await p.inputValue("#f-hip_ease"), t2 = await p.textContent("#finbox"), b1 = !!(await p.$("#easefix"));
    await p.click("#undo"); await settle(p);
    const v2 = await p.inputValue("#f-hip_ease");
    check(b0 && v1 === "4" && !/きつめ/.test(t2) && !b1 && v2 === "1", "ゆとりを標準に戻す", JSON.stringify([b0, v1, b1, v2]));
    await p.fill("#f-hip_ease", "4"); await p.dispatchEvent("#f-hip_ease", "change"); await settle(p);
  }
  // サイズ展開の仕上がり寸法（V-08）: 号の数だけ行、タイトのヒップのゆとりはどの号も +4.0、袖つきでも表が出る
  {
    await p.click("#grade"); await settle(p);
    const g = await p.evaluate(() => { const t = document.getElementById("fingrade"); return t ? { rows: t.rows.length - 1, n: __cad.state.grades.length, cells: [...t.rows].slice(1).map((r) => r.cells[1].textContent) } : null; });
    // 寸法表の CSV（V-11）: BOM、項目 × 種別の行、列 = 展開の号
    const [dcsv] = await Promise.all([p.waitForEvent("download"), p.$eval("#fincsv", (e) => e.click())]);
    const csvf = join(tmp, "s.csv"); await dcsv.saveAs(csvf);
    const cb = readFileSync(csvf), ct = cb.toString("utf8").replace(/^\uFEFF/, "").trim().split("\r\n");
    check(cb[0] === 0xef && dcsv.suggestedFilename().endsWith("-sizes.csv") && ct[0].split(",").length === g.n + 2 && /^ヒップ,仕上がり \(cm\),/.test(ct[1]) && /^ヒップ,ゆとり \(cm\),4\.0,/.test(ct[2]), "寸法表の CSV", JSON.stringify(ct.slice(0, 3)));
    await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
    const sl = await p.evaluate(() => { const t = document.getElementById("fingrade"); return t ? t.rows[0].textContent : ""; });
    await p.selectOption("#garment", "tight"); await settle(p);
    await p.click("#grade"); await settle(p);
    check(g && g.rows === g.n && g.n >= 3 && g.cells.every((c) => /（\+4\.0）/.test(c)) && /袖幅/.test(sl), "サイズ展開の仕上がり寸法", JSON.stringify([g, sl]));
  }
  // 自分の寸法に近い号（S-16）
  {
    await p.selectOption("#size", "9"); await settle(p);
    const h0 = await p.textContent("#sizehint");
    await p.fill("#f-hip", "92"); await p.dispatchEvent("#f-hip", "change"); await settle(p);
    const h1 = await p.textContent("#sizehint");
    await p.fill("#f-hip", "96"); await p.dispatchEvent("#f-hip", "change"); await settle(p);
    const h2 = await p.textContent("#sizehint");
    await p.selectOption("#size", "9"); await settle(p);
    check(h0 === "" && /いちばん近い号: 9 号（ヒップ \+1\.0 cm/.test(h1) && /いちばん近い号: 11 号/.test(h2) && (await p.textContent("#sizehint")) === "", "自分の寸法に近い号", JSON.stringify([h0, h1, h2]));
  }
}

await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
await p.fill("#f-pocket_width", "14"); await p.press("#f-pocket_width", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "Pocket")), "ポケット");
// 点の追加・削除: 袖山の曲線の途中に点を足し、消す
await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
await p.keyboard.press("p");
const capPt = await st(() => {
  const pp = __cad.state.geo.parts.find((q) => q.name === "Sleeve"), c = pp.curves.find((q) => q.n === 7);
  const hs = pp.handles.map((h) => h.pos); let best = null, bd = -1;
  for (const q of c.segs[0].pts) { const d = Math.min(...hs.map((h) => Math.hypot(h[0] - q[0], h[1] - q[1]))); if (d > bd) { bd = d; best = q; } }
  return __cad.toScreen(best);
});
const cvb = await p.$eval("#cv", (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top]; });
await p.mouse.click(cvb[0] + capPt[0], cvb[1] + capPt[1]); await settle(p);
check(await st(() => __cad.state.geo.parts.find((q) => q.name === "Sleeve").curves.some((c) => c.n === 8)), "曲線に点を足す");
check(!/NaN/.test(await p.textContent("#panel")), "点を足しても袖山と袖ぐりの比較が出る");
await p.keyboard.press("Control+z"); await settle(p);
check(await st(() => __cad.state.geo.parts.find((q) => q.name === "Sleeve").curves.some((c) => c.n === 7)), "点の追加を元に戻す");
// 完成形のプリセット: 全部を全号数で（wasm を直接）、画面でも順に押す
{
  const bad = await p.evaluate(() => {
    const out = [];
    for (const [name, id, values] of __cad.STYLE_PRESETS) {
      const g = __cad.state.meta.garments.find((x) => x.id === id);
      if (!g) { out.push(name + ": no garment"); continue; }
      for (const k of Object.keys(values)) if (!g.fields.some((f) => f.name === k)) out.push(`${name}: no field ${k}`);
      for (const s of g.sizes.filter((r) => r.table === "w")) {
        const d = __cad.call({ op: "draft", garment: id, values: { ...s.values, ...values } });
        if (!d.ok || d.warnings.length) out.push(`${name} ${s.name}: ${d.reason || d.warnings.map((w) => w.reason).join("/")}`);
      }
    }
    return out;
  });
  check(bad.length === 0, "完成形のプリセットが全号数で警告なし", bad.join(" | "));
  // 完成形「ダブルのジャケット」（J-62）: 婦人・紳士の全号で警告なし、ダブルの前合わせ・ピークドラペル・裏地・2 枚袖・腰のポケット
  {
    const r = await p.evaluate(() => {
      const [, id, values] = __cad.STYLE_PRESETS.find((x) => x[0] === "ダブルのジャケット");
      const g = __cad.state.meta.garments.find((x) => x.id === id), out = [];
      // 子どもの号（S-20）は見本の値を差し替えて当てるので、ここでは大人の号だけ
      const sizes = g.sizes.filter((s) => s.table !== "k");
      for (const s of sizes) {
        const d = __cad.call({ op: "draft", garment: id, values: { ...s.values, ...values } });
        const ps = d.ok ? d.pieces.map((q) => q.name) : [];
        if (!d.ok || d.warnings.length || !["TailoredCollar", "TailoredUnderCollar", "FrontFacingLong", "FrontJacketLining", "BackJacketLining", "UpperSleeve", "UnderSleeve", "Pocket"].every((n) => ps.includes(n))) out.push(`${s.name}: ${d.reason || d.warnings.map((w) => w.reason).join("/")} ${ps}`);
      }
      return { n: sizes.length, on: values.double_breasted === 1 && values.lapel_peaked === 1 && values.tailored_collar === 1, out };
    });
    check(r.n === 11 && r.on && r.out.length === 0, "完成形「ダブルのジャケット」は全号（婦人 6・紳士 5）で警告なし", r.out.join(" | "));
  }
  // 形が変わる欄の表（SHAPE_TOGGLES）: ジャケットの欄を入れ切りして、実際に形が変わるパーツ（線の点の数か、置き場所を除いた点の位置）が
  // 表のパーツに入っている（入っていないと、形が変わったあとに前の点の編集が残る）
  {
    const r = await p.evaluate(() => {
      const g = __cad.state.meta.garments.find((x) => x.id === "jacket"), out = [];
      const ON = { below_waist: [150, 250], back_vent: [180], sleeve_vent: [90], sleeve_flare: [40], cuff_height: [50], puff_amount: [30], lapel_buttons: [1, 2, 3], front_extension: [20] };
      const CTX = [{}, { tailored_collar: 1 }, { tailored_collar: 1, double_breasted: 1 },
        { tailored_collar: 1, lapel_peaked: 1, lining: 1, two_piece_sleeve: 1, sleeve_vent: 90, pocket_width: 100, pocket_depth: 140, chest_pocket: 1, back_vent: 180, shoulder_pad: 10 },
        { tailored_collar: 1, double_breasted: 1, lining: 1, two_piece_sleeve: 1, pocket_width: 100, pocket_depth: 140 }];
      const shape = (q) => { const [ox, oy] = q.paths[0].pts[0]; return JSON.stringify(q.paths.map((t) => [t.role, t.kind, t.pts.map((c) => [Math.round((c[0] - ox) * 1e4), Math.round((c[1] - oy) * 1e4)])])); };
      let seen = 0, pairs = 0;
      for (const [f, pieces] of __cad.SHAPE_TOGGLES) {
        const fl = g.fields.find((x) => x.name === f);
        if (!fl) continue;
        seen++;
        for (const s of g.sizes.filter((x) => x.name === "9" || x.name === "L")) for (const c of CTX) for (const on of ON[f] || [1]) {
          const a = __cad.call({ op: "draft", garment: "jacket", values: { ...s.values, ...c, [f]: 0 } });
          const b = __cad.call({ op: "draft", garment: "jacket", values: { ...s.values, ...c, [f]: on } });
          if (!a.ok || !b.ok) continue;
          pairs++;
          for (const q of a.pieces) { const t = b.pieces.find((x) => x.name === q.name); if (t && shape(q) !== shape(t) && !pieces.includes(q.name)) out.push(`${f}: ${q.name}`); }
        }
      }
      return { seen, pairs, out: [...new Set(out)] };
    });
    check(r.seen >= 14 && r.pairs > 100 && r.out.length === 0, "形が変わる欄の表（ジャケット）に、入れ切りで形が変わるパーツが入っている", JSON.stringify(r));
  }
  const before = await st(() => __cad.state.garment);
  const n = await p.evaluate(() => __cad.STYLE_PRESETS.length);
  let okAll = true, info = "";
  for (let i = 0; i < n; i++) {
    await p.click(`[data-style="${i}"]`); await settle(p);
    const e = (await p.textContent("#perr")).trim(), id = await st(() => __cad.state.garment);
    const want = await p.evaluate((i) => __cad.STYLE_PRESETS[i][1], i);
    if (id !== want || e.includes("にしてください") || !(await p.textContent("#stylenow")).includes("完成形")) { okAll = false; info += `${i}:${id}:${e} `; }
  }
  check(okAll, "完成形のボタンを順に押す", info);
  await p.keyboard.press("Control+z"); await settle(p);
  check(await st(() => __cad.state.garment) === await p.evaluate(() => __cad.STYLE_PRESETS[__cad.STYLE_PRESETS.length - 2][1]), "完成形を元に戻す");
  for (let i = 1; i < n; i++) { await p.keyboard.press("Control+z"); await settle(p); }
  check(await st(() => __cad.state.garment) === before && !(await p.textContent("#stylenow")), "元に戻すで完成形を選ぶ前に戻る");
}
// ツールバーは幅 1280 で 1 行
{
  const c = await b.newContext({ viewport: { width: 1280, height: 800 } }); const q = await c.newPage();
  await q.goto(new URL("../dist/index.html", import.meta.url).href); await ready(q);
  const h = await q.evaluate(() => document.getElementById("top").getBoundingClientRect().height);
  check(h < 50 && await q.getAttribute("#undo", "aria-label") === "元に戻す" && !(await q.isVisible("#morebtn")), "幅 1280 でツールバーが 1 行", h);
  await c.close();
}
// スマートフォン: メニューにしまってツールバーは 2 行
{
  const c = await b.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }); const q = await c.newPage();
  await q.goto(new URL("../dist/index.html", import.meta.url).href); await ready(q);
  const h = await q.evaluate(() => document.getElementById("top").getBoundingClientRect().height);
  check(h < 110 && !(await q.isVisible("#help")), "スマートフォンのツールバーは 2 行", h);
  await q.evaluate(() => { document.getElementById("msg").textContent = "保存できませんでした（とても長いお知らせの文。スマートフォンでも最後まで読めるように折り返して出します）。"; });
  const st = await q.evaluate(() => { const e = document.getElementById("status"), r = e.getBoundingClientRect(); return { h: r.height, ok: e.scrollHeight <= e.clientHeight + 1 && e.scrollWidth <= e.clientWidth + 1, bottom: Math.round(r.bottom), vh: innerHeight }; });
  check(st.ok && st.h > 28 && st.bottom <= st.vh && !(await q.isVisible("#sx")), "スマートフォンでお知らせが切れない", JSON.stringify(st));
  await q.tap("#morebtn"); await settle(q);
  check(await q.getAttribute("#morebtn", "aria-expanded") === "true" && await q.isVisible("#help"), "メニューを開く");
  await q.tap("#help"); await settle(q);
  check(await q.evaluate(() => document.getElementById("helpdlg").open) && !(await q.isVisible("#svgsave")), "メニューから使い方（メニューは閉じる）");
  await c.close();
}
// T シャツ（ニット）
{
  await p.selectOption("#garment", "tee"); await settle(p);
  const names = await st(() => __cad.state.geo.parts.map((q) => q.name).join(","));
  check(names === "FrontTee,BackTee,TeeSleeve,NeckRib", "T シャツのパーツ", names);
  check((await st(() => __cad.specHtml())).includes("リブを中表に輪にして"), "T シャツの縫う順番");
  await p.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await p.check("#f-raglan"); await p.dispatchEvent("#f-raglan", "change"); await settle(p);
  await p.check("#f-hood"); await p.dispatchEvent("#f-hood", "change"); await settle(p);
  const n2 = await st(() => __cad.state.geo.parts.map((q) => q.name).join(","));
  check(n2 === "FrontTee,BackTee,TeeSleeve,Hood", "ラグランパーカー（T シャツの作り）のパーツ", n2);
  const sp = await st(() => __cad.specHtml());
  check(sp.includes("ラグラン線で縫い合わせる") && sp.includes("後ろの丸みを縫う") && !sp.includes("リブを中表"), "ラグランパーカー（T シャツの作り）の縫う順番");
  // T-19: T シャツのラグラン袖も、ラグラン線の長さ（脇・袖下から衿ぐりまで）が身頃と袖で同じ。どの号でも
  const rg = await st(() => { const f = __cad.state.draft.fit; return [f.raglan_front - f.raglan_sleeve_front, f.raglan_back - f.raglan_sleeve_back, f.raglan_front, document.getElementById("fitinfo").textContent]; });
  check(Math.abs(rg[0]) < 0.05 && Math.abs(rg[1]) < 0.05 && rg[2] > 200 && /ラグラン線（脇・袖下から衿ぐりまで）は前 [\d.]+ cm・後ろ [\d.]+ cm で、身頃と袖で同じ長さに合わせました/.test(rg[3]) && sp.includes("身頃と袖は同じ長さなので伸ばさない"), "T シャツのラグラン袖: ラグラン線の長さが身頃と袖で合う", JSON.stringify(rg));
  const rgAll = await st(() => { const g = __cad.state.meta.garments.find((x) => x.id === "tee"), def = Object.fromEntries(g.fields.map((f) => [f.name, f.default])); return g.sizes.map((r) => { const d = __cad.call({ op: "draft", garment: "tee", values: { ...def, ...r.values, raglan: 1, hood: 1 } }); return d.ok ? Math.max(Math.abs(d.fit.raglan_front - d.fit.raglan_sleeve_front), Math.abs(d.fit.raglan_back - d.fit.raglan_sleeve_back)) : 99; }); });
  check(rgAll.length >= 17 && rgAll.every((x) => x < 0.05), "T シャツのラグラン袖: どの号でもラグラン線の長さが合う", JSON.stringify(rgAll));
  await p.uncheck("#f-raglan"); await p.dispatchEvent("#f-raglan", "change"); await settle(p);
  await p.uncheck("#f-hood"); await p.dispatchEvent("#f-hood", "change"); await settle(p);
  // 紳士・子どものサイズ表
  await p.selectOption("#size", "M"); await settle(p);
  check(await p.inputValue("#f-back_length") === "45" && await p.inputValue("#f-bust") === "90", "紳士 M の値", await p.inputValue("#f-back_length"));
  await p.selectOption("#size", "9"); await settle(p);
  check(await p.inputValue("#f-back_length") === "38" && await p.inputValue("#f-bust") === "83", "婦人 9 号に戻すと背丈も戻る", await p.inputValue("#f-back_length"));
  await p.selectOption("#size", "120"); await settle(p);
  check((await p.textContent("#perr")).trim() === "" && await p.inputValue("#f-sleeve_length") === "14", "子ども 120", await p.textContent("#perr"));
  await p.click("#grade"); await settle(p);
  const gs = await st(() => __cad.state.grades.map((x) => x.size + (x.error ? "!" : "")).join(","));
  check(gs === "100,110,120,130,140,150", "子どもの表だけでグレーディング", gs);
  check((await p.textContent("#glegend")).includes("子ども 150"), "凡例に表の名前", await p.textContent("#glegend"));
  await p.click("#grade"); await settle(p);
  await p.selectOption("#size", "9"); await settle(p);
  check(await p.inputValue("#f-sleeve_length") === "20", "婦人に戻すと袖丈も既定に", await p.inputValue("#f-sleeve_length"));
  await p.selectOption("#garment", "tight"); await settle(p);
}
// ダーツなし
{
  const darts = () => st(() => __cad.state.geo.parts.filter((q) => q.name === "FrontBodice" || q.name === "BackBodice").reduce((s, q) => s + q.darts.filter((d) => d.length > 2).length, 0)); // 2 点の線は前立て線などの印
  await p.selectOption("#garment", "bodice_sleeve_shirt"); await settle(p);
  await p.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  check(!(await p.isChecked("#f-dartless")) && (await darts()) > 0, "婦人のシャツはダーツあり");
  await p.selectOption("#size", "L"); await settle(p);
  check(await p.isChecked("#f-dartless") && (await darts()) === 0, "紳士のシャツはダーツなし");
  check(!(await st(() => __cad.specHtml())).includes("ダーツを縫う"), "ダーツなしの縫う順番");
  {
    const names = await st(() => __cad.state.geo.parts.map((q) => q.name).join(","));
    const sp = await st(() => __cad.specHtml());
    check(names.includes("ShirtYoke") && sp.includes("表ヨークと裏ヨークで後ろ身頃を挟んで") && !sp.includes("NaN"), "紳士のシャツは後ろヨークつき", names);
    check(sp.includes("ボックスプリーツ") && !sp.includes("インバーテッドプリーツ"), "紳士のシャツの後ろのひだ");
    check(names.includes("PlacketOver") && sp.includes("剣ボロ"), "紳士のシャツの剣ボロ", names);
    const fold = await st(() => __cad.state.geo.parts.filter((q) => q.cutn && q.cutn[2]).map((q) => q.name + q.cutn[0]).join(","));
    check(fold === "BackBodice1,ShirtYoke2" && sp.includes("ボックスプリーツ"), "紳士のシャツは後ろを輪で裁つ", fold);
    const ykn = await st(() => __cad.state.geo.parts.find((q) => q.name === "ShirtYoke").curves.length);
    check(ykn === 7 && sp.includes("前ヨーク線"), "紳士のシャツはヨークを前へ回す", ykn);
    const hemK = await st(() => __cad.state.draft.pieces.find((q) => q.name === "FrontBodice").paths.filter((q) => q.role === "Stitch")[5].kind);
    check(hemK === "spline" && sp.includes("細い三つ折り"), "紳士のシャツの裾はカーブ", hemK);
    const plk = await st(() => __cad.state.geo.parts.filter((q) => q.name === "FrontPlacket" || q.name === "FrontFacingRight").map((q) => q.name + q.cutn[0]).join(","));
    check(plk === "FrontFacingRight1,FrontPlacket1" && sp.includes("表前立て") && !sp.includes("ダーツを縫う"), "紳士のシャツの表前立て", plk);
    check(sp.includes("右端の十字の印にボタン"), "台衿のボタン付けの印");
    const bow = await st(() => { const r = __cad.call({ op: "draft", garment: "bodice_sleeve", values: { bow_tie: 500, back_opening: 1 } }); return r.pieces.map((q) => q.name).join(","); });
    check(bow.includes("BowTie") && !bow.includes("FrontFacing"), "ボウタイ", bow);
  }
  await p.selectOption("#size", "9"); await settle(p);
  check(!(await p.isChecked("#f-dartless")) && (await darts()) > 0, "婦人に戻すとダーツあり");
  await p.check("#f-dartless"); await p.dispatchEvent("#f-dartless", "change"); await settle(p);
  const w1 = await st(() => { const s = __cad.silhouette("bodice_sleeve_shirt", { ...__cad.state.values.bodice_sleeve_shirt }); return s.bounds; });
  check((await darts()) === 0 && w1, "チェックでダーツが消える");
  await p.uncheck("#f-dartless"); await p.dispatchEvent("#f-dartless", "change"); await settle(p);
  // 袖の柄合わせ
  await p.click("[data-tab=mark]"); await p.fill("#rpa", "8"); await p.fill("#rpc", "6"); await p.click("#mkrun"); await settle(p);
  const r = await st(() => __cad.state.marker);
  const sl = (r.placed || []).filter((q) => q.name === "Sleeve");
  const on = (v, k) => Math.abs(Math.round(v / k) * k - v) < 1e-6;
  check(sl.length === 2 && sl.every((q) => q.anchor && on(q.anchor[0], 80) && on(q.anchor[1], 60)), "袖も柄の格子に乗る", JSON.stringify(sl.map((q) => q.anchor)));
  check(atob(r.pdf).includes("Pattern repeat 80 x 60 mm"), "用尺の PDF に柄の格子");
  await p.fill("#rpa", "0"); await p.fill("#rpc", "0"); await p.click("[data-tab=pat]");
  await p.selectOption("#garment", "tight"); await settle(p);
}
// T シャツの柄合わせ（ボーダー）
{
  await p.selectOption("#garment", "tee"); await settle(p);
  await p.click("[data-tab=mark]"); await p.fill("#rpa", "5"); await p.fill("#rpc", "0"); await p.click("#mkrun"); await settle(p);
  const r = await st(() => __cad.state.marker);
  const on = (v) => Math.abs(Math.round(v / 50) * 50 - v) < 1e-6;
  const sl = (r.placed || []).filter((q) => q.name === "TeeSleeve");
  check(sl.length === 2 && (r.placed || []).every((q) => q.anchor && on(q.anchor[0])), "T シャツの袖と身頃がボーダーの格子に乗る", JSON.stringify((r.placed || []).map((q) => q.anchor)));
  await p.fill("#rpa", "0"); await p.click("[data-tab=pat]");
  await p.selectOption("#garment", "tight"); await settle(p);
}
// 仕上がりのイメージ
{
  const r = await st(() => {
    const out = {}, meta = __cad.call({ op: "meta" }).garments;
    const dv = (id) => Object.fromEntries(meta.find((g) => g.id === id).fields.map((f) => [f.name, f.default]));
    const nums = (si) => (si.body.concat(si.garm, si.line).join(" ").match(/-?[\d.]+|NaN|Infinity/g) || []);
    out.finite = meta.every((g) => nums(__cad.silhouette(g.id, dv(g.id))).every((x) => Number.isFinite(+x)) && __cad.silhouette(g.id, dv(g.id)).garm.length > 0);
    out.hem = __cad.silhouette("tight", { ...dv("tight"), length: 700 }).hemY < __cad.silhouette("tight", dv("tight")).hemY;
    const d = dv("dress");
    out.sleeveless = __cad.silhouette("dress", { ...d, dress_sleeveless: 1 }).garm.length === __cad.silhouette("dress", d).garm.length - 2;
    out.hood = __cad.silhouette("tee", { ...dv("tee"), hood: 1 }).line.length === __cad.silhouette("tee", dv("tee")).line.length + 1;
    out.legs = __cad.silhouette("pants", dv("pants")).garm.length === 2;
    out.kangaroo = __cad.silhouette("tee", { ...dv("tee"), kangaroo: 1 }).line.length === __cad.silhouette("tee", dv("tee")).line.length + 1;
    out.tank = __cad.silhouette("tee", { ...dv("tee"), tank: 1 }).garm.length === __cad.silhouette("tee", dv("tee")).garm.length - 2;
    { const r = __cad.call({ op: "draft", garment: "tee", values: { ...dv("tee"), tank: 1 } }); out.tankParts = r.ok === true; }
    // 子どもの体つき: 身長 100 cm で全体の高さ ≒ 身長、頭は 5〜6 頭身
    { const a = __cad.silhouette("dress", { ...dv("dress"), back_length: 380 }); out.adultHead = /a75\.6 105 /.test(a.body[1]); }
    { const k = __cad.silhouette("gather", { ...dv("gather"), waist: 500, length: 300 }, 1000), hH = k.bounds.top + k.bounds.bottom; out.kid = hH > 950 && hH < 1150 && /a(\d+(\.\d+)?) (\d+(\.\d+)?)/.test(k.body[1]) && (() => { const m = k.body[1].match(/a([\d.]+) ([\d.]+)/); return 2 * m[2] > 1000 / 6.2 && 2 * m[2] < 1000 / 5; })(); }
    const fl = __cad.silhouette("flare", { ...dv("flare"), sweep: 360 });
    out.cap = fl.bounds && Math.max(...(fl.garm[0].match(/-?[\d.]+/g).map(Number).filter((_, i) => i % 2 === 0))) < 700;
    // 細部: 欄を入れると線か注記が増える（旗は 0.5 以上だけ）
    const more = (id, extra) => { const a = __cad.silhouette(id, dv(id)), b = __cad.silhouette(id, { ...dv(id), ...extra }); return b.line.length + b.notes.length + b.garm.length > a.line.length + a.notes.length + a.garm.length && nums(b).every((x) => Number.isFinite(+x)); };
    out.details = [["gather", { elastic_waist: 1 }], ["pants", { elastic_waist: 1 }], ["pants", { hem_elastic: 1 }], ["pants", { turn_up: 40 }], ["pants", { hem_slit: 80 }], ["pants", { front_tuck: 25 }], ["pants", { front_fly: 1 }],
      ["tight", { yoke_depth: 100 }], ["aline", { wrap_overlap: 150 }], ["tight", { side_slit: 150 }], ["tight", { slit_length: 150 }], ["dress", { sash: 1 }], ["bodice_sleeve", { sleeve_elastic: 1 }]].filter(([id, e]) => !more(id, e)).map(([id, e]) => id + JSON.stringify(e)).join(",");
    out.details = out.details === "" || "FAILED " + out.details; if (out.details !== true) out.ok = false;
    out.flag04 = !more("dress", { sash: 0.4 });
    out.noElasticOnCuff = __cad.silhouette("bodice_sleeve", { ...dv("bodice_sleeve"), sleeve_elastic: 1, cuff_height: 50 }).line.length === __cad.silhouette("bodice_sleeve", { ...dv("bodice_sleeve"), cuff_height: 50 }).line.length;
    out.wrapX = __cad.silhouette("aline", { ...dv("aline"), wrap_overlap: 150 }).line.some((l) => l.startsWith("M150.0 "));
    // V-04: ポケット・ベルト通し・ひだ（線の増え方を正確に）
    const dl = (id, e, h) => __cad.silhouette(id, { ...dv(id), ...e }, h).line.length - __cad.silhouette(id, dv(id), h).line.length;
    out.v04 = [dl("tight", { pocket_width: 140 }) === 2, dl("pants", { pocket_width: 140 }) === 2, dl("dress", { pocket_width: 140 }) === 2, dl("gather", { pocket_width: 250, pocket_depth: 300 }) === 2,
      dl("flare", { belt_loops: 1 }) === 2, dl("pants", { belt_loops: 1 }) === 2, dl("pants", { belt_loops: 1, elastic_waist: 1 }) === dl("pants", { elastic_waist: 1 }), dl("aline", { belt_loops: 1, wrap_overlap: 150 }) === dl("aline", { wrap_overlap: 150 }),
      dl("flare", { belt_loops: 0.4 }) === 0, dl("bodice_sleeve_shirt", { chest_pocket: 1 }) === 1, dl("bodice_sleeve_shirt", { chest_pocket: 1, chest_flap: 1 }) === 2, dl("gather", { seam_pocket: 1 }) === 0,
      dl("pleat", { pleats: 4 }) === -4, dl("tight", { pocket_width: 140, length: 300 }) === 2].map((x, i) => (x ? "" : i)).join("");
    out.v04 = out.v04 === "" || "FAILED " + out.v04; if (out.v04 !== true) out.ok = false;
    // V-12: 前あきがあると前のポケットはステッチの線から離す。型紙で付け位置が決まらなければ描かない
    { const fp = { pocket_width: 100, front_fly: 1 }, s1 = __cad.silhouette("pants", { ...dv("pants"), ...fp }), s0 = __cad.silhouette("pants", { ...dv("pants"), pocket_width: 100 });
      const pk = (s) => s.line.slice(-2).map((l) => Math.min(...l.match(/-?[\d.]+/g).filter((_, i) => i % 2 === 0).map((x) => Math.abs(+x))));
      const sk = __cad.silhouette("pants", { ...dv("pants"), ...fp }, undefined, false, true);
      out.v12 = s1.line.length === s0.line.length + 1 && pk(s1).every((x) => x >= 39) && sk.line.length === s1.line.length - 2 && !sk.notes.includes("パッチポケット") && s1.notes.includes("パッチポケット");
      const k120 = __cad.call({ op: "meta" }).garments.find((x) => x.id === "pants").sizes.find((r) => r.table === "k" && r.name === "120");
      const kv = { ...k120.values, pocket_width: 100, elastic_waist: 0 };
      out.v12 = out.v12 && pk(__cad.silhouette("pants", kv, 1200)).some((x) => x < 32) && pk(__cad.silhouette("pants", { ...kv, front_fly: 1 }, 1200)).every((x) => x >= 39); if (!out.v12) out.ok = false; }
    // 裾のカーブ（腰丈）があっても胸ポケットを描く（B-26 の確認で見つかった脇の線の取り違え）
    out.chestTail = dl("bodice_sleeve_shirt", { chest_pocket: 1, below_waist: 250, shirttail: 60 }) - dl("bodice_sleeve_shirt", { below_waist: 250, shirttail: 60 }) === 1;
    { const s = __cad.silhouette("bodice_sleeve_shirt", { ...dv("bodice_sleeve_shirt"), chest_pocket: 1 }); out.chestRight = s.line[s.line.length - 1].match(/-?[\d.]+/g).filter((_, i) => i % 2 === 0).every((x) => +x > 0); }
    // V-05: 後ろ姿。後ろだけの線は後ろで増え前で増えない、前だけの線はその逆
    const db = (id, e, bk, base = {}) => __cad.silhouette(id, { ...dv(id), ...base, ...e }, undefined, bk).line.length - __cad.silhouette(id, { ...dv(id), ...base }, undefined, bk).line.length;
    const fb = (id, e, f, b, base) => db(id, e, false, base) === f && db(id, e, true, base) === b;
    out.v05 = [fb("bodice", { back_opening: 1 }, 0, 2), fb("tight", { slit_length: 150 }, 0, 1), fb("pants", { back_pocket: 1 }, 0, 2), fb("pants", { back_pocket: 1, pocket_flap: 1 }, 0, 4), fb("pants", { pocket_flap: 1 }, 0, 0),
      fb("bodice_sleeve_shirt", { shirt_yoke: 70 }, 0, 1), fb("bodice_sleeve_shirt", { back_pleat: 20 }, 0, 2, { shirt_yoke: 70 }), fb("bodice_sleeve_shirt", { back_pleat: 20 }, 0, 0), fb("pants", { back_yoke: 80 }, 0, 1),
      fb("bodice_sleeve_shirt", { chest_pocket: 1 }, 1, 0), fb("tight", { pocket_width: 140 }, 2, 0), fb("pants", { front_fly: 1 }, 1, 0), fb("tee", { kangaroo: 1 }, 1, 0), fb("aline", { wrap_overlap: 150 }, 1, -1),
      fb("tight", { belt_loops: 1 }, 2, 2), fb("flare", { belt_loops: 1 }, 2, 3), fb("pants", { belt_loops: 1 }, 2, 3), fb("tight", { slit_length: 150, length: 300 }, 0, 1)].map((x, i) => (x ? "" : i)).join("");
    out.v05 = out.v05 === "" || "FAILED " + out.v05; if (out.v05 !== true) out.ok = false;
    // 後ろポケットは子どものヒップ（56 cm）でも描き、大人より小さい（B-27）
    { const sb = (hip) => __cad.silhouette("pants", { ...dv("pants"), hip, waist: hip - 30, back_pocket: 1, pocket_flap: 1 }, undefined, true), base = (hip) => __cad.silhouette("pants", { ...dv("pants"), hip, waist: hip - 30 }, undefined, true);
      const ext = (s) => { const xs = s.line[s.line.length - 1].match(/-?[\d.]+/g).filter((_, i) => i % 2 === 0).map(Number); return Math.max(...xs) - Math.min(...xs); };
      const a = sb(900), k = sb(560); out.backPocketKid = a.line.length - base(900).line.length === 4 && k.line.length - base(560).line.length === 4 && ext(k) < ext(a); }
    out.backAll = meta.every((g) => { const b = __cad.silhouette(g.id, dv(g.id), undefined, true), k = __cad.silhouette(g.id, dv(g.id), 1100, true); return b.garm.length && k.garm.length && nums(b).concat(nums(k)).every((x) => Number.isFinite(+x)) && b.notes[0] === "後ろ姿"; });
    out.backHood = __cad.silhouette("tee", { ...dv("tee"), hood: 1 }, undefined, true).garm.length === __cad.silhouette("tee", dv("tee"), undefined, true).garm.length + 1;
    out.backZip = __cad.silhouette("tight", dv("tight"), undefined, true).notes.includes("後ろファスナー") && !__cad.silhouette("aline", { ...dv("aline"), wrap_overlap: 150 }, undefined, true).notes.includes("後ろファスナー") && __cad.silhouette("flare", dv("flare"), undefined, true).notes.includes("左脇ファスナー") && __cad.silhouette("dress", dv("dress"), undefined, true).notes.includes("後ろファスナー");
    { const s = __cad.silhouette("tight", { ...dv("tight"), pocket_width: 250, pocket_depth: 300, length: 350 }); out.pocketInside = s.line.slice(-2).every((d) => d.match(/-?[\d.]+/g).every((x, i) => i % 2 === 0 ? Math.abs(+x) < s.bounds.x : -x > s.hemY)); }
    return out;
  });
  check(Object.values(r).every(Boolean), "仕上がりのイメージ", JSON.stringify(r));
  await p.click("[data-tab=prop]"); await settle(p);
  check(await p.isVisible("#silbox svg[role=img]") && (await p.textContent("#silbox title")) === "仕上がりのイメージ", "プロパティにイメージの図");
  { const m = await st(() => __cad.specHtml()), ids = [...m.matchAll(/ id="([^"]+)"/g)].map((x) => x[1]), lab = [...m.matchAll(/aria-labelledby="([^"]+)"/g)].flatMap((x) => x[1].split(" "));
    const ok = (m.match(/class="sil"/g) || []).length === 2 && m.includes(">仕上がりのイメージ</title>") && m.includes(">仕上がりのイメージ（後ろ）</title>") && new Set(ids).size === ids.length && lab.every((x) => ids.includes(x)) && !m.includes("var(") && !m.includes("color-mix(") && m.includes("<figcaption>後ろ</figcaption>");
    const pp = await p.evaluate(() => document.querySelector("#silbox svg").getAttribute("aria-labelledby"));
    check(ok && pp === "silt sild", "作り方メモに前・後ろのイメージ", pp); }
  await p.click('#silbox [data-silb="1"]'); await settle(p);
  { const t = await p.textContent("#silbox title"), pr = await p.getAttribute('#silbox [data-silb="1"]', "aria-pressed"), foc = await p.evaluate(() => document.activeElement && document.activeElement.dataset.silb);
    check(t === "仕上がりのイメージ（後ろ）" && pr === "true" && foc === "1", "イメージを後ろ姿に切り替え", t + " " + pr + " " + foc); }
  await p.click('#silbox [data-silb="0"]'); await settle(p);
  check((await p.textContent("#silbox title")) === "仕上がりのイメージ", "イメージを前に戻す");
  await showPat();
}
// 共有コード
{
  await p.selectOption("#garment", "aline"); await settle(p);
  await p.fill("#f-flare", "7"); await p.press("#f-flare", "Tab"); await settle(p);
  await p.click("#share"); await until(p, () => document.getElementById("sharelen").textContent !== "");
  const code = await p.inputValue("#sharecode");
  check(/^AC1:[A-Za-z0-9_-]+$/.test(code) && code.length < 2000, "共有コードを作る", code.slice(0, 30) + " " + code.length);
  await p.click("#sharecopy"); await until(p, () => document.getElementById("shareerr").textContent !== "");
  check(/コピー/.test(await p.textContent("#shareerr")), "共有コードをコピー", await p.textContent("#shareerr"));
  await p.click("#shareclose");
  await p.fill("#f-flare", "3"); await p.press("#f-flare", "Tab"); await settle(p);
  await p.selectOption("#garment", "pants"); await settle(p);
  const n0 = await st(() => __cad.state.undo.length);
  await p.click("#share"); await until(p, () => document.getElementById("sharelen").textContent !== "");
  await p.fill("#sharein", "AC1:" + "@@@"); await p.click("#shareopen"); await until(p, () => document.getElementById("shareerr").textContent !== "");
  check((await p.textContent("#shareerr")).includes("形ではありません"), "壊れた共有コードは開かない");
  await p.fill("#sharein", code.slice(0, 20) + "\n" + code.slice(20)); await p.click("#shareopen"); await until(p, () => !document.getElementById("sharedlg").open);
  check(await st(() => __cad.state.garment) === "aline" && await p.inputValue("#f-flare") === "7" && !(await p.evaluate(() => document.getElementById("sharedlg").open)), "共有コードを開くと同じ型紙（改行が入っても）");
  // B-31 より前の編集: A ラインの元線の脇の腰の点（6|1）は 6|2 へ、増えた角（6|1）には出来上がりの角（1|0）の編集
  { const r = await st(() => { const e = { "aline|FrontSkirt|6|1": [1, 2], "aline|FrontSkirt|1|0": [3, 4], "aline|BackSkirt|6|1": [5, 6], "dress|DressFrontSkirt|7|1": [7, 8] }; __cad.migrateHemFold(e, { aline: {}, dress: {} }); return JSON.stringify(e); });
    const y = await st(() => { const e = { "aline|FrontSkirt|6|1": [1, 2] }; __cad.migrateHemFold(e, { aline: { yoke_depth: 6 } }); return JSON.stringify(e); });
    check(r === JSON.stringify({ "aline|FrontSkirt|1|0": [3, 4], "dress|DressFrontSkirt|7|1": [7, 8], "aline|FrontSkirt|6|2": [1, 2], "aline|FrontSkirt|6|1": [3, 4], "aline|BackSkirt|6|2": [5, 6] }) && y === JSON.stringify({ "aline|FrontSkirt|6|1": [1, 2] }), "前の版の A ラインの編集を引き継ぐ", r + " " + y);
    check(await st(() => __cad.docOf().hemFold === 1), "保存に新しい形の印"); }
  await p.keyboard.press("Control+z"); await settle(p);
  check(await st(() => __cad.state.garment) === "pants" && await st(() => __cad.state.undo.length) === n0, "共有コードを開く前に戻せる");
  // リンク（#ac=）で開く
  const url = new URL("../dist/index.html", import.meta.url).href + "#ac=" + code;
  await p.goto(url); await until(p, () => !location.hash);
  check(await st(() => __cad.state.garment) === "aline" && await p.inputValue("#f-flare") === "7" && !(await p.evaluate(() => location.hash)), "#ac= のリンクで開く");
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
}
// 出力するパーツを選ぶ
{
  await p.selectOption("#garment", "tight"); await settle(p);
  await p.keyboard.press("Escape"); await p.click("#cv", { position: { x: 5, y: 5 } }); await settle(p);
  await p.click('[data-tab="prop"]').catch(() => {}); await settle(p);
  const getDl = async (sel) => { const [d] = await Promise.all([p.waitForEvent("download", { timeout: 8000 }), p.click(sel)]); return { name: d.suggestedFilename(), t: (await import("node:fs")).readFileSync(await d.path(), "latin1") }; };
  await p.selectOption("#paper", "a4");
  const all = await getDl("#dxfsave"), cuts = (x) => (x.t.match(/CUT \d/g) || []).length;
  const n = await st(() => __cad.state.geo.parts.length);
  await p.uncheck('[data-out="Waistband"]'); await settle(p);
  check((await p.textContent("#pdf")).includes(`${n - 1}/${n}`), "外すと PDF のボタンに数が出る", await p.textContent("#pdf"));
  const part = await getDl("#dxfsave");
  check(cuts(part) === cuts(all) - 1 && part.name.endsWith("-part.dxf"), "外したパーツは DXF に出ない", `${cuts(all)} ${cuts(part)} ${part.name}`);
  const svg = await getDl("#svgsave");
  check(!svg.t.includes(await st(() => __cad.state.geo.parts.find((q) => q.name === "Waistband").ja)), "外したパーツは SVG に出ない");
  check((await st(() => __cad.specHtml())).includes(await st(() => __cad.state.geo.parts.find((q) => q.name === "Waistband").ja)), "メモには全部出る");
  await p.click('[data-outall="0"]'); await settle(p);
  await p.click("#pdf"); await settle(p);
  check((await p.textContent("#msg")).includes("出力するパーツがありません"), "全部外すと PDF を止める");
  await p.click('[data-outall="1"]'); await settle(p);
  check(await p.textContent("#pdf") === "PDF（実寸）", "すべて出力で元に戻る");
  await p.uncheck('[data-out="Waistband"]'); await settle(p);
  await p.click('[data-tab="pat"]'); await settle(p);
  await p.click('[data-style="7"]'); await settle(p);
  check(await p.textContent("#pdf") === "PDF（実寸）", "完成形を当てると出力の選択は戻る");
  await p.keyboard.press("Control+z"); await settle(p);
}
// 子どものワンピース: 号の値が見本を当てても残る（ノースリーブワンピース = 3 番目）
{
  await p.click('[data-tab="pat"]'); await settle(p);
  await p.selectOption("#garment", "dress"); await settle(p);
  await p.selectOption("#size", "100"); await settle(p);
  const sk0 = await st(() => __cad.state.values.dress.skirt_length);
  await p.click('[data-style="3"]'); await settle(p);
  const sk1 = await st(() => __cad.state.values.dress.skirt_length);
  check(sk0 > 0 && sk0 < 400 && sk1 === sk0 && !(await p.textContent("#perr")), "子どもの号で見本を当ててもスカート丈は子どものまま", [sk0, sk1]);
  // 子どもの号の共布ベルト（見本で付いた）: 結んだ先 30 cm は注意なし、欄で 50 cm にすると安全の目安の注意
  check(await st(() => __cad.state.values.dress.sash_tail) === 300, "子どもの共布ベルトは結んだ先 30 cm");
  await p.evaluate(() => { let d = document.getElementById("f-sash_tail").closest("details"); while (d) { d.open = true; d = d.parentElement.closest("details"); } });
  await p.fill("#f-sash_tail", "50"); await p.press("#f-sash_tail", "Enter"); await settle(p);
  check(/36 cm/.test(await p.textContent("#perr")), "子どもの共布ベルトが長いと注意", await p.textContent("#perr"));
  await p.keyboard.press("Control+z"); await settle(p);
  await p.keyboard.press("Control+z"); await settle(p);
  await p.selectOption("#size", "9"); await settle(p);
  // 子どものプリーツスカートに見本（プリーツスカート = 15 番目）: 丈とひだは子どもの号のまま
  await p.selectOption("#garment", "pleat"); await settle(p);
  await p.selectOption("#size", "100"); await settle(p);
  await p.click('[data-style="15"]'); await settle(p);
  const pv = await st(() => __cad.state.values.pleat);
  check(await st(() => __cad.figHeight("pleat")) === 1000 && await st(() => __cad.figHeight("tight")) === undefined, "子どもの号のイメージは身長 100 cm の体つき");
  check(pv.length === 350 && pv.pleats === 6 && pv.lining === 1 && !(await p.textContent("#perr")), "子どものスカートに見本: 丈・ひだは子どもの号の値", pv);
  await p.keyboard.press("Control+z"); await settle(p);
  // 子どもの号からウエストを直して自分の寸法にしても、子どもとして扱う（元の号を覚える）
  await p.evaluate(() => { let d = document.getElementById("f-waist").closest("details"); while (d) { d.open = true; d = d.parentElement.closest("details"); } });
  await p.fill("#f-waist", "50"); await p.press("#f-waist", "Enter"); await settle(p);
  check(await p.inputValue("#size") === "custom" && await st(() => __cad.figHeight("pleat")) === 1000, "子どもの号から直した自分の寸法も子どもの体つき");
  // 自分の寸法（子ども）で見本を 2 回当てても同じ値、直したウエストは残る。元に戻しても子どものまま
  await p.click('[data-style="15"]'); await settle(p);
  const c1 = await st(() => JSON.stringify(__cad.state.values.pleat));
  await p.click('[data-style="15"]'); await settle(p);
  const c2 = await st(() => JSON.stringify(__cad.state.values.pleat));
  const cv = JSON.parse(c2);
  check(c1 === c2 && cv.waist === 500 && cv.length === 350 && cv.pleats === 6, "自分の寸法（子ども）で見本を当て直しても同じ", c2);
  await p.keyboard.press("Control+z"); await settle(p);
  check(await st(() => __cad.figHeight("pleat")) === 1000, "元に戻しても子どもの体つきのまま");
  await p.keyboard.press("Control+z"); await settle(p);
  check(!(await st(() => __cad.state.values.pleat.lining)), "見本の前まで戻す");
  await p.selectOption("#size", "9"); await settle(p);
}
// 印刷の紙
{
  const media = async (v) => {
    await p.selectOption("#paper", v);
    const [d] = await Promise.all([p.waitForEvent("download", { timeout: 8000 }), p.click("#pdf")]);
    const f = await d.path(); const t = (await import("node:fs")).readFileSync(f, "latin1");
    return { name: d.suggestedFilename(), box: (t.match(/MediaBox \[0 0 ([\d.]+) ([\d.]+)\]/) || []).slice(1).map(Number), pages: (t.match(/\/Type \/Page /g) || []).length, glue: t.includes("glue"), m: await p.textContent("#msg") };
  };
  const a4 = await media("a4"), a3 = await media("a3"), a4o = await media("a4o"), big = await media("single");
  {
    // 日本語（既定 ON）: 文字は画像マスクで、OFF なら今までの英字
    const pdfOf = async () => { const [d] = await Promise.all([p.waitForEvent("download", { timeout: 8000 }), p.click("#pdf")]); return (await import("node:fs")).readFileSync(await d.path(), "latin1"); };
    await p.selectOption("#paper", "single");
    const ja = await pdfOf();
    (await import("node:fs")).writeFileSync("/tmp/ja.pdf", ja, "latin1");
    check(await p.isChecked("#pdfja") && (ja.match(/\/ImageMask true/g) || []).length >= 3 && !/\(SAMPLE/.test(ja), "PDF の文字が日本語（画像）", (ja.match(/\/ImageMask true/g) || []).length);
    await p.selectOption("#paper", "a4o");
    const jt = await pdfOf();
    check(!/Page map|Print at 100%|Overlap 10 mm|Test square/.test(jt), "PDF の決まり文句も日本語");
    await p.selectOption("#paper", "single");
    await p.uncheck("#pdfja");
    const en = await pdfOf();
    check(!en.includes("/ImageMask") && /\(SAMPLE/.test(en), "日本語を外すと英字の PDF");
    await p.check("#pdfja");
  }
  check(Math.round(a4.box[0]) === 595 && Math.round(a3.box[0]) === 842 && a3.pages < a4.pages, "A3 の PDF", `${a4.pages} ${a3.pages} ${a3.box}`);
  check(a4o.glue && a4o.pages >= a4.pages && a4o.name.endsWith("-a4-glue.pdf"), "のりしろ付きの PDF", `${a4o.pages} ${a4o.name}`);
  check(big.pages === 1 && big.box[1] > 842 && big.name.endsWith("-large.pdf") && big.m.includes("大判 1 枚"), "大判 1 枚の PDF", `${big.pages} ${big.box} ${big.m}`);
  await reload(p);
  check(await p.inputValue("#paper") === "single", "紙の選択は残る");
  await p.selectOption("#paper", "a4");
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
}
// 採寸プロフィール
{
  const saved = await st(() => JSON.stringify(__cad.docOf()));
  await p.evaluate(() => localStorage.setItem(__cad.PROFILE_STORE, "{broken"));
  await reload(p);
  check(await p.evaluate(() => document.querySelectorAll("#prof option").length) === 1, "壊れた採寸の保存は無視する");
  await p.selectOption("#garment", "tight"); await settle(p);
  await p.fill("#f-waist", "70"); await p.press("#f-waist", "Tab");
  await p.fill("#f-hip", "96"); await p.press("#f-hip", "Tab"); await settle(p);
  await p.click("#profsave"); await settle(p);
  check((await p.textContent("#msg")).includes("名前を入れて"), "名前なしでは採寸を保存しない");
  await p.fill("#profname", "テスト"); await p.click("#profsave"); await settle(p);
  check(await p.evaluate(() => [...document.querySelectorAll("#prof option")].some((o) => o.textContent === "テスト" && o.selected)), "採寸を保存すると一覧に出る");
  await p.fill("#f-waist", "60"); await p.press("#f-waist", "Tab"); await settle(p);
  await p.click("#profapply"); await settle(p);
  check(await p.inputValue("#f-waist") === "70" && await p.inputValue("#size") === "custom", "採寸を当てる", await p.inputValue("#f-waist"));
  await p.selectOption("#garment", "pants"); await settle(p);
  check(await p.inputValue("#f-waist") === "70" && await p.inputValue("#f-hip") === "96" && await p.inputValue("#size") === "custom", "ほかのアイテムにも採寸が入る");
  await p.selectOption("#garment", "bodice"); await settle(p);
  await p.fill("#f-bust", "88"); await p.press("#f-bust", "Tab"); await settle(p);
  await p.click("#profsave"); await settle(p);
  check(await p.evaluate((k) => { const d = JSON.parse(localStorage.getItem(k)); const v = d.list[0].values; return v.bust === 880 && v.waist === 700 && v.hip === 960; }, await p.evaluate(() => __cad.PROFILE_STORE)), "同じ名前で保存すると項目を足す");
  await reload(p);
  check(await p.evaluate(() => [...document.querySelectorAll("#prof option")].some((o) => o.textContent === "テスト")), "採寸は読み込み直しても残る");
  check(!(await st(() => JSON.stringify(__cad.docOf()))).includes("テスト"), "作業ファイルに採寸の一覧は入らない");
  // 製図できない採寸は当てずに元に戻す
  await p.evaluate((k) => localStorage.setItem(k, JSON.stringify({ v: 1, list: [{ name: "テスト", values: { bust: 880 } }, { name: "むり", values: { waist: 2900, bust: 100 } }] })), await p.evaluate(() => __cad.PROFILE_STORE));
  await reload(p);
  await p.selectOption("#garment", "bodice"); await settle(p);
  const bw = await p.inputValue("#f-waist");
  await p.selectOption("#prof", "1"); await p.click("#profapply"); await settle(p);
  check((await p.textContent("#msg")).includes("当てられませんでした") && await p.inputValue("#f-waist") === bw, "製図できない採寸は元に戻す");
  await p.selectOption("#prof", "1"); await p.click("#profdel"); await settle(p);
  check(await p.evaluate(() => document.querySelectorAll("#prof option").length) === 2, "採寸を消す");
  await p.evaluate((d) => { localStorage.removeItem(__cad.PROFILE_STORE); __cad.applyDoc(JSON.parse(d)); }, saved); await settle(p);
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
}
// 袖なしの脇を上げる
await p.keyboard.press("v");
await p.selectOption("#garment", "bodice"); await settle(p);
await p.fill("#f-neck_v", "6"); await p.press("#f-neck_v", "Tab"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("V ネックの底"), "V ネック");
await p.fill("#f-neck_v", "1"); await p.press("#f-neck_v", "Tab"); await settle(p);
check((await p.textContent("#perr")).includes("V ネック"), "V ネックの範囲");
await p.fill("#f-neck_v", "0"); await p.press("#f-neck_v", "Tab"); await settle(p);
await p.fill("#f-neck_wide", "3"); await p.press("#f-neck_wide", "Tab"); await settle(p);
{ const e = (await p.textContent("#perr")).trim(); check(!e.includes("にしてください") && await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontFacing")), "衿ぐりを広げる", e); }
await p.fill("#f-neck_wide", "0"); await p.press("#f-neck_wide", "Tab"); await settle(p);
await p.fill("#f-neck_v_back", "10"); await p.press("#f-neck_v_back", "Tab"); await settle(p);
{ const e = (await p.textContent("#perr")).trim(); check(!e.includes("にしてください") && await st(() => __cad.state.geo.parts.some((q) => q.name === "BackFacing")), "後ろ V ネック", e); }
await p.fill("#f-neck_v_back", "0"); await p.press("#f-neck_v_back", "Tab"); await settle(p);
// スクエアネック
await p.fill("#f-neck_square", "6"); await p.press("#f-neck_square", "Tab"); await settle(p);
{ const e = (await p.textContent("#perr")).trim(); check(!e.includes("にしてください") && await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontFacing")) && (await p.evaluate(() => __cad.specHtml())).includes("スクエアネックの角"), "スクエアネック", e); }
await p.fill("#f-neck_square", "0"); await p.press("#f-neck_square", "Tab"); await settle(p);
// ペプラム
await p.fill("#f-peplum", "12"); await p.press("#f-peplum", "Tab"); await settle(p);
{ const e = (await p.textContent("#perr")).trim(); check(!e.includes("にしてください") && await st(() => __cad.state.geo.parts.some((q) => q.name === "PeplumBack")) && (await p.evaluate(() => __cad.specHtml())).includes("ペプラム"), "ペプラム", e); }
await p.fill("#f-peplum", "0"); await p.press("#f-peplum", "Tab"); await settle(p);
// 丈を伸ばす（腰丈）
{
  const low = () => st(() => Math.min(...__cad.state.geo.parts.find((q) => q.name === "FrontBodice").stitch.map((q) => q[1])));
  const y0 = await low();
  check((await p.$("#f-hip")) !== null && (await p.$("#f-top_hem")) !== null, "腰囲と裾の折り代の欄がある");
  await p.fill("#f-below_waist", "20"); await p.press("#f-below_waist", "Tab"); await settle(p);
  const e = (await p.textContent("#perr")).trim(), y1 = await low();
  check(!e.includes("にしてください") && y1 < y0 - 190 && (await p.evaluate(() => __cad.specHtml())).includes("三つ折り"), "丈を伸ばす", `${e} ${y0} ${y1}`);
  await p.fill("#f-below_waist", "0"); await p.press("#f-below_waist", "Tab"); await settle(p);
}
const sideY = () => st(() => __cad.state.geo.parts.find((q) => q.name === "FrontBodice").curves.find((c) => c.n === 4).segs[0].pts.at(-1)[1]);
const sy0 = await sideY();
await p.fill("#f-armhole_raise", "1.5"); await p.press("#f-armhole_raise", "Tab"); await settle(p);
check(Math.abs((await sideY()) - sy0 - 15) < 0.01, "袖なしの脇を上げる");
const tipX = () => st(() => __cad.state.geo.parts.find((q) => q.name === "FrontBodice").curves.find((c) => c.n === 4).segs[0].pts[0][0]);
const tx0 = await tipX();
await p.fill("#f-shoulder_narrow", "2"); await p.press("#f-shoulder_narrow", "Tab"); await settle(p);
check((await tipX()) < tx0 - 15 && (await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontArmFacing"))), "袖なしの肩を狭める");
await p.check("#f-facing_combined"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontAllFacing") && !__cad.state.geo.parts.some((q) => q.name === "FrontArmFacing")), "一枚見返し");
// 袖丈の型: 半袖 + グレーディングでも全号製図できる
await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
await p.click("[data-preset=short]"); await settle(p);
check(parseFloat(await p.inputValue("#f-sleeve_length")) < 30 && (await p.textContent("#perr")) === "", "半袖");
if (!(await st(() => __cad.state.grades && __cad.state.grades.length))) { await p.click("#grade"); await settle(p); }
check(await st(() => __cad.state.grades.every((g) => g.parts)), "半袖でグレーディングの全号");
await p.selectOption("#garment", "bodice_sleeve_flat"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "FlatCollar")) && (await p.textContent("#perr")) === "", "フラットカラー");
await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
await p.fill("#f-sleeve_flare", "5"); await p.press("#f-sleeve_flare", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.find((q) => q.name === "Sleeve").curves.some((c) => c.n === 9)) && (await p.textContent("#perr")) === "", "フレア袖");
await p.fill("#f-front_extension", "2"); await p.press("#f-front_extension", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontFacingLong")) && (await p.textContent("#perr")) === "", "前あき");
await p.selectOption("#garment", "bodice_sleeve_shirt"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "CollarStand") && __cad.state.geo.parts.some((q) => q.name === "ShirtCollar")) && (await p.textContent("#perr")) === "", "シャツカラー");
await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
await p.fill("#f-sleeve_flare", "0"); await p.press("#f-sleeve_flare", "Tab"); await settle(p);
await p.fill("#f-cuff_height", "6"); await p.press("#f-cuff_height", "Tab"); await settle(p);
await p.click("[data-preset=long]"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "Cuff")) && (await p.textContent("#perr")) === "", "カフス");
await p.click("[data-preset=short]"); await settle(p);
check((await p.textContent("#perr")) === "", "カフス + 半袖");
check(await p.isDisabled("#f-sleeve_elastic"), "カフスのとき袖口ゴムは使わない");
await p.fill("#f-cuff_height", "0"); await p.press("#f-cuff_height", "Tab"); await settle(p);
await p.check("#f-sleeve_elastic"); await p.dispatchEvent("#f-sleeve_elastic", "change"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("ゴム通し"), "袖口ゴム");
await p.uncheck("#f-sleeve_elastic"); await p.dispatchEvent("#f-sleeve_elastic", "change"); await settle(p);
await p.check("#f-puff_sleeve"); await p.dispatchEvent("#f-puff_sleeve", "change"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("粗ミシン") && (await p.textContent("body")).includes("ギャザー分"), "パフスリーブ");
const pw = () => p.evaluate(() => { const c = __cad.state.geo.parts.find((q) => q.name === "Sleeve").paths.find((q) => q.role === "Stitch" && q.pts.length === 7).pts; return c[6][0] - c[0][0]; });
const w30 = await pw();
await p.fill("#f-puff_amount", "5"); await p.press("#f-puff_amount", "Tab"); await settle(p);
check(Math.abs((await pw()) - w30 - 40) < 0.01 && (await p.textContent("#perr")).trim() === "", "パフの切り開き");
await p.fill("#f-puff_amount", "3"); await p.press("#f-puff_amount", "Tab"); await settle(p);
await p.uncheck("#f-puff_sleeve"); await p.dispatchEvent("#f-puff_sleeve", "change"); await settle(p);
check(await p.evaluate(() => document.getElementById("f-puff_amount").readOnly), "パフでないとき切り開きは使わない");
await p.selectOption("#garment", "tight"); await settle(p);
await p.fill("#f-yoke_depth", "8"); await p.press("#f-yoke_depth", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontYoke")) && (await p.textContent("#perr")) === "", "ヨーク");
await p.fill("#f-yoke_depth", "0"); await p.press("#f-yoke_depth", "Tab"); await settle(p);
await p.selectOption("#garment", "pants"); await settle(p);
await p.check("#f-elastic_waist"); await settle(p);
check(await st(() => !__cad.state.geo.parts.find((q) => q.name === "FrontPants").paths.some((q) => q.role === "Dart")) && (await p.textContent("#perr")) === "", "ゴム入りウエスト");
await p.uncheck("#f-elastic_waist"); await settle(p);
await p.check("#f-hem_elastic"); await p.dispatchEvent("#f-hem_elastic", "change"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("足首まわり"), "裾ゴム");
await p.uncheck("#f-hem_elastic"); await p.dispatchEvent("#f-hem_elastic", "change"); await settle(p);
await p.selectOption("#garment", "tight"); await settle(p);
await p.fill("#f-slit_length", "15"); await p.press("#f-slit_length", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.find((q) => q.name === "BackSkirt").paths.filter((q) => q.role === "Stitch").pop().pts.length === 5) && (await p.textContent("#perr")) === "", "後ろスリット");
await p.fill("#f-slit_length", "0"); await p.press("#f-slit_length", "Tab"); await settle(p);
await p.fill("#f-side_slit", "15"); await p.press("#f-side_slit", "Tab"); await settle(p);
check((await p.textContent("#perr")) === "" && (await p.evaluate(() => __cad.specHtml())).includes("スリット止まりまで縫い残し"), "タイトの脇スリット");
await p.fill("#f-side_slit", "0"); await p.press("#f-side_slit", "Tab"); await settle(p);
await p.check("#f-belt_loops"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "BeltLoop")) && (await p.textContent("#perr")) === "", "スカートのベルト通し");
await p.uncheck("#f-belt_loops"); await settle(p);
await p.selectOption("#garment", "flare"); await settle(p);
await p.check("#f-belt_loops"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "BeltLoop")) && (await p.textContent("#perr")) === "", "フレアのベルト通し");
await p.uncheck("#f-belt_loops"); await settle(p);
await p.selectOption("#garment", "gather"); await settle(p);
await p.check("#f-elastic_waist"); await settle(p);
check(await st(() => document.getElementById("f-belt_loops").disabled), "ゴム入りのベルト通しは使わない欄");
await p.uncheck("#f-elastic_waist"); await settle(p);
await p.selectOption("#garment", "aline"); await settle(p);
await p.fill("#f-slit_length", "15"); await p.press("#f-slit_length", "Tab"); await settle(p);
check(await st(() => __cad.state.geo.parts.find((q) => q.name === "BackSkirt").paths.filter((q) => q.role === "Stitch").pop().pts.length === 5) && (await p.textContent("#perr")) === "", "A ラインの後ろスリット");
await p.fill("#f-slit_length", "0"); await p.press("#f-slit_length", "Tab"); await settle(p);
await p.selectOption("#garment", "pants"); await settle(p);
await p.check("#f-side_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "PocketBag")) && (await p.textContent("#perr")) === "", "脇ポケット");
await p.uncheck("#f-side_pocket"); await settle(p);
await p.selectOption("#garment", "dress"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "DressBackSkirt")) && (await p.textContent("#perr")) === "", "ワンピース");
await p.check("#f-dress_sleeveless"); await p.dispatchEvent("#f-dress_sleeveless", "change"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && await st(() => !__cad.state.geo.parts.some((q) => q.name === "Sleeve") && __cad.state.geo.parts.some((q) => q.name === "FrontArmFacing")) && await p.evaluate(() => document.getElementById("f-sleeve_length").readOnly), "ノースリーブのワンピース");
await p.check("#f-facing_combined"); await p.dispatchEvent("#f-facing_combined", "change"); await settle(p);
check((await p.textContent("#perr")).trim() === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "FrontAllFacing")), "ノースリーブのワンピースの一枚見返し");
await p.uncheck("#f-facing_combined"); await p.dispatchEvent("#f-facing_combined", "change"); await settle(p);
await p.uncheck("#f-dress_sleeveless"); await p.dispatchEvent("#f-dress_sleeveless", "change"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "Sleeve")), "ワンピースの袖に戻す");
await p.fill("#f-skirt_flare", "15"); await p.press("#f-skirt_flare", "Tab"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.find((q) => q.name === "DressBackSkirt").curves.length === 4), "裾広がりのスカート");
await p.selectOption("#garment", "pants"); await settle(p);
await p.click("[data-ppreset=wide]"); await settle(p);
check((await p.inputValue("#f-hem_width")) === "64" && (await p.textContent("#perr")) === "", "ワイドパンツ");
await p.click("[data-ppreset=crop]"); await settle(p);
check((await p.textContent("#perr")) === "", "クロップド");
await p.click("[data-ppreset=full]"); await settle(p);
await p.fill("#f-pocket_width", "0"); await p.press("#f-pocket_width", "Tab"); await settle(p);
await p.fill("#f-front_tuck", "3"); await p.press("#f-front_tuck", "Tab"); await settle(p);
check((await p.textContent("#perr")) === "", "前タック");
await p.fill("#f-front_tuck", "0"); await p.press("#f-front_tuck", "Tab"); await settle(p);
await p.fill("#f-front_tuck", "3"); await p.press("#f-front_tuck", "Tab"); await settle(p);
await p.check("#f-side_pocket"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "PocketBag")), "前タック + 脇ポケット");
await p.uncheck("#f-side_pocket"); await settle(p);
await p.fill("#f-front_tuck", "0"); await p.press("#f-front_tuck", "Tab"); await settle(p);
await p.check("#f-back_pocket"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "BackPocket")), "後ろポケット");
await p.uncheck("#f-back_pocket"); await settle(p);
await p.check("#f-front_fly"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "FlyShield")), "前あき");
await p.uncheck("#f-front_fly"); await settle(p);
await p.check("#f-belt_loops"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "BeltLoop")), "ベルト通し");
await p.uncheck("#f-belt_loops"); await settle(p);
check(await st(() => { const b = __cad.state.geo.parts.find((q) => q.name === "Waistband"); return !!b; }), "ウエストベルト（パンツ）");
await p.keyboard.press("Escape"); await settle(p);
check(await st(() => { const t = document.querySelector("#cutlist"); return !!t && t.rows.length === __cad.state.geo.parts.length + 2; }), "裁断の一覧の行の数");
await p.selectOption("#garment", "gather"); await settle(p);
check(await st(() => { const b = __cad.state.geo.parts.find((q) => q.name === "Waistband"); return !!b && b.notch.length === 8; }), "ギャザーのベルトの合印 8");
await p.selectOption("#garment", "dress"); await settle(p);
check(await st(() => { const b = __cad.state.geo.parts.find((q) => q.name === "BackBodice"); return !!b && b.notch.length >= 3; }), "ワンピースの後ろ身頃のウエストの合印");
await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
await p.fill("#f-back_yoke", "8"); await p.dispatchEvent("#f-back_yoke", "change"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "BackYoke")), "パンツの後ろヨーク");
await p.check("#f-back_pocket"); await settle(p);
check((await p.textContent("#perr")) === "" && await st(() => __cad.state.geo.parts.some((q) => q.name === "BackPocket")), "後ろヨークと後ろポケット");
await p.uncheck("#f-back_pocket"); await settle(p);
await p.fill("#f-back_yoke", "0"); await p.dispatchEvent("#f-back_yoke", "change"); await settle(p);
await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
await p.fill("#f-turn_up", "4"); await p.dispatchEvent("#f-turn_up", "change"); await settle(p);
check(await st(() => { const f = __cad.state.geo.parts.find((q) => q.name === "FrontPants"); return !!f && Math.min(...f.cut.map((q) => q[1])) < -100; }), "ダブル裾");
await p.fill("#f-turn_up", "0"); await p.dispatchEvent("#f-turn_up", "change"); await settle(p);
await showPat(); await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
check(await st(() => { const f = __cad.state.geo.parts.find((q) => q.name === "FrontBodice"), b = __cad.state.geo.parts.find((q) => q.name === "BackBodice"); return !!f && !!b && f.notch.length >= 2 && b.notch.length >= 3; }), "袖ぐりの合印");
await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
await p.check("#f-back_pocket"); await settle(p); await p.check("#f-pocket_flap"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "PocketFlap")), "後ろポケットのフラップ");
await p.uncheck("#f-pocket_flap"); await settle(p); await p.uncheck("#f-back_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "aline"); await settle(p);
await p.check("#f-lining"); await settle(p);
check(await st(() => {
  const g = __cad.state.geo.parts, lo = (n) => Math.min(...g.find((q) => q.name === n).stitch.map((q) => q[1]));
  return Math.abs(lo("FrontLining") - lo("FrontSkirt") - 25) < 0.5;
}), "スカートの裏地（裾 2.5 cm 上）");
await p.uncheck("#f-lining"); await settle(p);
await showPat(); await p.selectOption("#garment", "tight"); await settle(p);
await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBag")), "スカートの脇ポケット（袋布）");
await p.uncheck("#f-seam_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "gather"); await settle(p);
await p.check("#f-elastic_waist"); await settle(p); await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBag")), "ギャザースカートの脇ポケット");
await p.uncheck("#f-seam_pocket"); await settle(p); await p.uncheck("#f-elastic_waist"); await settle(p);
await showPat(); await p.selectOption("#garment", "dress"); await settle(p);
await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBag")), "ワンピースの脇ポケット");
await p.uncheck("#f-seam_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBag")), "パンツの脇ポケット（縫い目）");
await p.uncheck("#f-seam_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "flare"); await settle(p);
await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBagOne")), "フレアスカートの脇ポケット（右脇）");
await p.uncheck("#f-seam_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "gather"); await settle(p);
await p.check("#f-seam_pocket"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBagOne")), "ゴムなしギャザーの脇ポケット（右脇）");
await p.uncheck("#f-seam_pocket"); await settle(p);
await showPat(); await p.selectOption("#garment", "dress"); await settle(p);
await p.fill("#f-pocket_width", "12"); await p.dispatchEvent("#f-pocket_width", "change"); await settle(p);
check(await st(() => __cad.state.geo.parts.some((q) => q.name === "Pocket")), "ワンピースの貼りポケット");
await p.fill("#f-pocket_width", "0"); await p.dispatchEvent("#f-pocket_width", "change"); await settle(p);
{
  const rows = async () => p.evaluate(() => { const el = [...document.querySelectorAll("#panel dt")].map((d) => d.textContent); return el; });
  await showPat(); await p.selectOption("#garment", "bodice_sleeve"); await settle(p);
  await p.click('[data-tab="prop"]'); await p.keyboard.press("Escape"); await settle(p);
  let r = await rows();
  check(r.some((t) => t.includes("前後の脇線の差（身頃）")) && r.some((t) => t.includes("肩線のいせ分")), "身頃の縫い合わせのチェック");
  await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
  await p.click('[data-tab="prop"]'); await settle(p);
  r = await rows();
  check(r.some((t) => t.includes("前後の脇線の差（パンツ）")) && r.some((t) => t.includes("前後の股下線の差")), "パンツの縫い合わせのチェック");
  check(await p.evaluate(() => [...document.querySelectorAll("#panel dd")].every((d) => d.style.color !== "var(--cut)")), "既定のパンツは赤にならない");
}
{
  await showPat(); await p.selectOption("#garment", "flare"); await settle(p);
  const marks = () => p.evaluate(() => __cad.state.geo.parts.find((q) => q.name === "FrontFlare").paths.filter((q) => q.role === "Notch").length);
  const n0 = await marks();
  await p.fill("#f-pocket_width", "14"); await p.dispatchEvent("#f-pocket_width", "change"); await settle(p);
  check(await marks() === n0 + 6 && await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "Pocket")), "フレアのパッチポケット");
  await p.fill("#f-pocket_width", "0"); await p.dispatchEvent("#f-pocket_width", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "tight"); await settle(p);
  await p.click('[data-lpreset="midi"]'); await settle(p);
  check(await p.inputValue("#f-length") === "75", "スカート丈の型（ミディ）");
  await p.click("#undo"); await settle(p);
  check(await p.inputValue("#f-length") === "60", "スカート丈の型を元に戻す");
  await p.selectOption("#garment", "dress"); await settle(p);
  await p.click('[data-lpreset="long"]'); await settle(p);
  check(await p.inputValue("#f-skirt_length") === "90", "ワンピースのスカート丈の型（ロング）");
}
{
  await showPat(); await p.selectOption("#garment", "flare"); await settle(p);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => ["FrontFlareLining", "BackFlareLining"].every((n) => __cad.state.geo.parts.some((q) => q.name === n))), "フレアの裏地");
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
}
{
  const rows = () => p.evaluate(() => [...document.querySelectorAll("#panel dt")].map((d) => d.textContent));
  const noRed = () => p.evaluate(() => [...document.querySelectorAll("#panel dd")].every((d) => d.style.color !== "var(--cut)"));
  await showPat(); await p.selectOption("#garment", "bodice_sleeve_flat"); await settle(p);
  await p.click('[data-tab="prop"]'); await p.keyboard.press("Escape"); await settle(p);
  let r = await rows();
  check(r.some((t) => t.includes("袖下の左右の差")) && r.some((t) => t.includes("衿付けの差（フラットカラー）")) && await noRed(), "袖下とフラットカラーのチェック");
  await showPat(); await p.selectOption("#garment", "bodice_sleeve_shirt"); await settle(p);
  await p.click('[data-tab="prop"]'); await settle(p);
  r = await rows();
  check(r.some((t) => t.includes("衿付けの差（台衿）")) && r.some((t) => t.includes("上衿と台衿の差")) && await noRed(), "シャツカラーのチェック");
}
{
  await showPat(); await p.selectOption("#garment", "pleat"); await settle(p);
  const names = await p.evaluate(() => __cad.state.geo.parts.map((q) => q.name).join(","));
  check(names === "FrontPleat,BackPleat,Waistband", "プリーツスカート " + names);
  check(await p.$eval("#f-pleats", (e) => e.closest("label").textContent.includes("本")), "ひだの数の単位");
}
{
  await showPat(); await p.selectOption("#garment", "pleat"); await settle(p);
  await p.check("#f-seam_pocket"); await p.dispatchEvent("#f-seam_pocket", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "SeamPocketBagOne")), "プリーツの脇ポケット");
  await p.uncheck("#f-seam_pocket"); await p.dispatchEvent("#f-seam_pocket", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "tight"); await settle(p);
  check(await p.$eval("#f-waist", (e) => !!e.closest("label").querySelector("span.how[title]")), "ウエストの測り方（title）");
  await p.focus("#f-hip"); await settle(p);
  check((await p.textContent("#howhint")).includes("おしり"), "欄を選ぶと測り方が出る");
  check((await p.textContent("#howlist")).includes("首の付け根"), "使い方の採寸のしかた");
}
{
  await showPat(); await p.selectOption("#garment", "bodice"); await settle(p);
  check(await p.$$eval("#size option", (o) => o.map((x) => x.value).join(",")) === "5,7,9,11,13,15,100,110,120,130,140,150,custom", "号数 5〜15 と子ども");
  await p.selectOption("#size", "5"); await p.dispatchEvent("#size", "change"); await settle(p);
  { const e5 = (await p.textContent("#perr")).trim(); check(await p.inputValue("#f-shoulder_width") === "37" && e5 === "", "5 号の身頃 " + e5 + " " + await p.inputValue("#f-shoulder_width")); }
  await p.selectOption("#size", "9"); await p.dispatchEvent("#size", "change"); await settle(p);
  check(await p.inputValue("#f-shoulder_width") === "38", "9 号に戻すと肩幅も戻る");
}
{
  await showPat(); await p.selectOption("#garment", "dress"); await settle(p);
  await p.check("#f-sash"); await p.dispatchEvent("#f-sash", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "Sash")) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("共布ベルト"), "ワンピースの共布ベルト");
  await p.uncheck("#f-sash"); await p.dispatchEvent("#f-sash", "change"); await settle(p);
  await showPat(); await p.selectOption("#garment", "aline"); await settle(p);
  await p.fill("#f-wrap_overlap", "15"); await p.dispatchEvent("#f-wrap_overlap", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "Tie")) && (await p.textContent("#perr")).trim() === "", "A ラインの巻きスカート");
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.check("#f-seam_pocket"); await p.dispatchEvent("#f-seam_pocket", "change"); await settle(p);
  check(await p.evaluate(() => ["FrontLining", "SeamPocketBag", "Tie"].every((n) => __cad.state.geo.parts.some((q) => q.name === n))) && (await p.textContent("#perr")).trim() === "", "巻きスカートに裏地と脇ポケット");
  await p.fill("#f-yoke_depth", "6"); await p.dispatchEvent("#f-yoke_depth", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "FrontYoke")) && (await p.textContent("#perr")).trim() === "", "巻きスカートにヨーク");
  await p.fill("#f-yoke_depth", "0"); await p.dispatchEvent("#f-yoke_depth", "change"); await settle(p);
  await p.uncheck("#f-seam_pocket"); await p.dispatchEvent("#f-seam_pocket", "change"); await settle(p);
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.fill("#f-wrap_overlap", "0"); await p.dispatchEvent("#f-wrap_overlap", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "tight"); await settle(p);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(/裏地の用尺/.test(await p.textContent("#mkres")) && await p.isVisible("#mklin") && await p.isVisible("#mkpdf"), "裏地の用尺");
  check(await p.isVisible("#mklpdf") && await p.evaluate(() => (__cad.state.marker.lining.pdf || "").length > 100), "裏地のマーキング図 PDF");
  check(/接着芯の用尺/.test(await p.textContent("#mkres")) && await p.isVisible("#mkfpdf"), "接着芯の用尺（ベルト）");
  check((await p.evaluate(() => __cad.specHtml())).includes("接着芯の用尺"), "メモに接着芯の用尺");
  check((await p.evaluate(() => __cad.specHtml())).includes("・芯 1 枚"), "型紙の絵に芯の枚数");
  { const m = await p.evaluate(() => __cad.specHtml()); check(m.includes("縫う順番") && m.includes("ファスナー") && m.includes("裏地を同じように縫い"), "縫う順番（タイト + 裏地）"); }
  await p.click("[data-tab=prop]"); await settle(p);
  check(await p.$$eval("#sewsteps li", (l) => l.length) >= 3 && !(await p.$eval("#sewsteps", (d) => d.open)), "プロパティの縫う順番（閉じている）");
  await p.click("#sewsteps summary"); await settle(p);
  await p.click("[data-tab=pat]"); await p.click("[data-tab=prop]"); await settle(p);
  check(await p.$eval("#sewsteps", (d) => d.open), "縫う順番は開いたまま");
  check((await p.evaluate(() => __cad.specHtml())).includes("裏地の用尺"), "メモに裏地の用尺");
  await showPat(); await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "dress"); await settle(p);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => ["DressFrontLining", "DressBackLining"].every((n) => __cad.state.geo.parts.some((q) => q.name === n))) && (await p.textContent("#perr")).trim() === "", "ワンピースのスカートの裏地");
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "gather"); await settle(p);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => ["FrontGatherLining", "BackGatherLining"].every((n) => __cad.state.geo.parts.some((q) => q.name === n))) && (await p.textContent("#perr")).trim() === "", "ギャザースカートの裏地");
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
}
{
  // ジャケットの裏地（J-07〜）: 前・後ろ・袖の 3 枚、見返しは残る、裏地にも編集点、作り方メモに裏地の手順、裏地の用尺
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  const before = await p.evaluate(() => __cad.state.geo.parts.length);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate((n) => { const ps = __cad.state.geo.parts; return ps.length === n + 3 && ["FrontJacketLining", "BackJacketLining", "SleeveLining"].every((k) => { const l = ps.find((q) => q.name === k); return !!l && l.handles.length > 0 && l.darts.length === 0; }) && ps.some((q) => q.name === "FrontFacingLong") && ps.some((q) => q.name === "BackFacing"); }, before) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("裏地を縫う"), "ジャケットの裏地");
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(await p.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && !!m.lining && !m.lining.error && m.lining.length > 500; }) && /裏地の用尺/.test(await p.textContent("#mkres")), "ジャケットの裏地の用尺");
  await showPat(); await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate((n) => __cad.state.geo.parts.length === n, before), "ジャケットの裏地をやめると元のパーツ");
}
{
  // ジャケットの肩パッドの分（J-13）と接着芯（J-14）: 肩先が上がり袖山が合う、メモに肩パッドの手順、前身頃・裾・袖口の芯
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  const top = () => p.evaluate(() => { const f = __cad.state.draft.pieces.find((q) => q.name === "FrontBodice").paths.filter((q) => q.role === "Stitch")[2].pts; return f[f.length - 1][1]; });
  const y0 = await top();
  check(await p.evaluate(() => { const ps = __cad.state.geo.parts, f = (n) => ps.find((q) => q.name === n); return ["FrontBodice", "BackBodice", "Sleeve", "FrontFacingLong", "BackFacing"].every((n) => f(n).fusn && f(n).fusn[0] === 2); }) && /帯/.test(await p.evaluate(() => __cad.specHtml())) && !(await p.evaluate(() => __cad.specHtml())).includes("肩パッド（厚さ"), "ジャケットの接着芯（前身頃・裾・袖口）");
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
  await p.fill("#f-shoulder_pad", "1"); await p.dispatchEvent("#f-shoulder_pad", "change"); await settle(p);
  const y1 = await top();
  check(Math.abs(y1 - y0 - 10) < 1e-6 && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => Math.abs(__cad.state.draft.fit.cap_ease_actual - 25) < 1)) && (await p.evaluate(() => __cad.specHtml())).includes("肩パッド（厚さ 1 cm）"), "ジャケットの肩パッド 1 cm", `${y0} → ${y1}`);
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(await p.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && !!m.fusible && !m.fusible.error && m.fusible.placed.length === 10; }), "ジャケットの接着芯の用尺（帯を入れて 10 枚）");
  await showPat(); await p.fill("#f-shoulder_pad", "0"); await p.dispatchEvent("#f-shoulder_pad", "change"); await settle(p);
  check(Math.abs((await top()) - y0) < 1e-9, "肩パッドを 0 に戻すと元の肩先");
}
{
  // ジャケットの後ろのベンツ（J-16〜J-19）: 後ろ身頃に持ち出し 4 cm、メモに手順、裏地に左後ろの点線、芯の用尺、0 で元に戻る
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
  const backOf = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces.find((q) => q.name === "BackBodice")));
  const cb = () => p.evaluate(() => __cad.state.draft.pieces.find((q) => q.name === "BackBodice").paths.find((q) => q.role === "Stitch").pts);
  const b0 = await backOf(), c0 = await cb();
  check(c0.length === 2 && !(await p.evaluate(() => __cad.specHtml())).includes("ベンツ止まり"), "ジャケットのベンツは既定でなし");
  await p.fill("#f-back_vent", "18"); await p.dispatchEvent("#f-back_vent", "change"); await settle(p);
  const c1 = await cb(), memo = await p.evaluate(() => __cad.specHtml());
  check(c1.length === 5 && Math.abs(c1[1][0] - (c0[0][0] - 40)) < 1e-6 && Math.abs(c1[3][1] - (c0[0][1] + 180)) < 1e-6 && (await p.textContent("#perr")).trim() === "" && memo.includes("ベンツ止まりの合印（裾から 18 cm）") && memo.includes("ベンツの持ち出しにも") && !/NaN|undefined/.test(memo), "ジャケットのベンツ 18 cm（持ち出し 4 cm・メモ）", JSON.stringify(c1));
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => { const l = __cad.state.geo.parts.find((q) => q.name === "BackJacketLining"); return !!l && l.darts.length === 1; }) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("ベンツの裏地"), "ベンツの裏地（左後ろの点線）");
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(await p.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && !!m.fusible && !m.fusible.error && m.fusible.placed.length === 10 && !!m.lining && !m.lining.error; }), "ベンツつきの用尺（表地・裏地・芯）");
  await showPat(); await p.fill("#f-back_vent", "30"); await p.dispatchEvent("#f-back_vent", "change"); await settle(p);
  check(/ベンツが今の丈には長すぎます.*ウエストから下の丈を 32\.0 cm 以上/.test(await p.textContent("#perr")), "長すぎるベンツは止める（丈も書く）", (await p.textContent("#perr")).slice(0, 80));
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.fill("#f-back_vent", "0"); await p.dispatchEvent("#f-back_vent", "change"); await settle(p);
  check((await backOf()) === b0 && (await p.textContent("#perr")).trim() === "", "ベンツを 0 に戻すと元の後ろ身頃");
}
{
  // ジャケットの 2 枚袖（J-24〜J-27）: 既定はなし。外袖と内袖に分かれ、ほかのパーツは同じ、いせと袖丈・袖幅は 1 枚袖と同じ、
  // メモに筒にしてから付ける手順、裏地も 2 枚、用尺（表地・裏地・芯）、フレア袖とは使えない、やめると元に戻る
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  if (await p.getAttribute("#fopen", "aria-pressed") !== "true") { await p.click("#fopen"); await settle(p); }
  const all = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces));
  const rest = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces.filter((q) => !q.name.includes("Sleeve"))));
  const info = () => p.evaluate(() => { const c = __cad.state, r = __cad.finishedSizes("jacket", c.geo, __cad.toSend(c.values.jacket || {})), g = (l) => (r.find((x) => x.label === l) || {}).finished; return { so: g("袖丈"), sw: g("袖幅"), ease: c.draft.fit.cap_ease_actual, names: c.geo.parts.map((q) => q.name) }; });
  const a0 = await all(), r0 = await rest(), i0 = await info();
  check(!(await p.isChecked("#f-two_piece_sleeve")) && i0.names.includes("Sleeve") && !i0.names.includes("UpperSleeve") && !(await p.evaluate(() => __cad.specHtml())).includes("外袖と内袖を中表"), "ジャケットの 2 枚袖は既定でなし");
  await p.check("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
  const i1 = await info(), memo = await p.evaluate(() => __cad.specHtml());
  check((await p.textContent("#perr")).trim() === "" && i1.names.includes("UpperSleeve") && i1.names.includes("UnderSleeve") && !i1.names.includes("Sleeve") && (await rest()) === r0, "2 枚袖: 外袖と内袖（ほかのパーツは同じ）", i1.names.join());
  check(Math.abs(i1.so - i0.so) < 0.5 && Math.abs(i1.sw - i0.sw) < 1 && Math.abs(i1.ease - i0.ease) < 1e-9, "2 枚袖の袖丈・袖幅・いせは 1 枚袖と同じ", JSON.stringify([i0, i1]));
  check(memo.includes("外袖と内袖を中表に合わせ") && memo.includes("内袖の袖下の合印") && !memo.includes("脇と袖下を続けて縫う") && !/NaN|undefined/.test(memo), "2 枚袖のメモ（筒にしてから付ける）");
  check(await p.evaluate(() => { const ps = __cad.state.geo.parts, f = (n) => ps.find((q) => q.name === n); return ["UpperSleeve", "UnderSleeve"].every((n) => f(n).cutn[0] === 2 && f(n).cutn[1] && f(n).fusn && f(n).fusn[0] === 2 && f(n).handles.length > 0); }), "外袖・内袖は左右 2 枚ずつ、袖口に芯");
  {
    const rows = await p.evaluate(() => __cad.checks().map((r) => [r[0], r[1]]));
    check(rows.filter((r) => /外袖と内袖の縫い目の差/.test(r[0])).length === 2 && rows.filter((r) => /外袖と内袖の縫い目の差/.test(r[0])).every((r) => Math.abs(r[1]) < 0.01) && rows.some((r) => /いせ分/.test(r[0]) && Math.abs(r[1] - 25) < 1), "外袖と内袖の縫い目の長さが合い、いせは 2.5 cm", JSON.stringify(rows));
  }
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => { const ps = __cad.state.geo.parts.map((q) => q.name); return ["UpperSleeveLining", "UnderSleeveLining"].every((n) => ps.includes(n)) && !ps.includes("SleeveLining"); }) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("外袖と内袖の裏地"), "2 枚袖の裏地（外袖・内袖）");
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(await p.evaluate(() => { const m = __cad.state.marker, c = (l, n) => l.placed.filter((q) => q.name === n).length; return !!m && !m.error && !!m.fusible && !m.fusible.error && !!m.lining && !m.lining.error && c(m, "UpperSleeve") === 2 && c(m, "UnderSleeve") === 2 && c(m.lining, "UpperSleeveLining") === 2 && c(m.lining, "UnderSleeveLining") === 2 && c(m.fusible, "UpperSleeve") === 2 && c(m.fusible, "UnderSleeve") === 2; }), "2 枚袖の用尺（表地・裏地・芯）");
  await showPat();
  {
    // 袖口のあき（J-28〜J-31）: 2 枚袖のときだけ使える欄。外袖・内袖に持ち出し 3 cm、外袖に飾りボタン、芯の帯はあき止まりの 1 cm 上まで、裏地はそのまま
    const sl = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces.filter((q) => q.name.includes("Sleeve"))));
    const lin = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces.filter((q) => q.name.endsWith("SleeveLining"))));
    const s0 = await sl(), l0 = await lin(), rr = await rest();
    check(!(await p.evaluate(() => document.getElementById("f-sleeve_vent").readOnly)) && (await p.inputValue("#f-sleeve_vent")) === "0" && !(await p.evaluate(() => __cad.specHtml())).includes("あきみせ"), "袖口のあきは既定でなし（2 枚袖のとき入力できる）");
    await p.fill("#f-sleeve_vent", "9"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
    const memo2 = await p.evaluate(() => __cad.specHtml());
    const got = await p.evaluate(() => { const c = __cad.state, f = (n) => c.geo.parts.find((q) => q.name === n), d = (n) => c.draft.pieces.find((q) => q.name === n), st = (n) => d(n).paths.filter((q) => q.role === "Stitch"), r = __cad.finishedSizes("jacket", c.geo, __cad.toSend(c.values.jacket || {})), g = (l) => (r.find((x) => x.label === l) || {}).finished, v = __cad.toSend(c.values.jacket);
      return { up: st("UpperSleeve").map((q) => q.pts.length), un: st("UnderSleeve").map((q) => q.pts.length), du: f("UpperSleeve").darts.length, dn: f("UnderSleeve").darts.length, nu: d("UpperSleeve").paths.filter((q) => q.role === "Notch").length, fuse: ["UpperSleeve", "UnderSleeve"].map((n) => d(n).labels.map((l) => l.en).join()), fusn: ["UpperSleeve", "UnderSleeve"].map((n) => (f(n).fusn || [])[0]), vent: g("袖口のあき"), so: g("袖丈"), sw: g("袖幅"), back: __cad.silhouette("jacket", v, 0, true).notes.join(), front: __cad.silhouette("jacket", v, 0, false).notes.join(), nb: __cad.silhouette("jacket", v, 0, true).line.length - __cad.silhouette("jacket", { ...v, sleeve_vent: 0 }, 0, true).line.length }; });
    check((await p.textContent("#perr")).trim() === "" && got.up.join() === "6,17,6,4,2" && got.un.join() === "6,6,6,6,4,2" && got.du === 1 && got.dn === 1 && (await rest()) === rr && (await lin()) === l0, "袖口のあき 9 cm: 外袖・内袖に持ち出し（ほかのパーツと袖の裏地は同じ）", JSON.stringify(got));
    check(Math.abs(got.vent - 90) < 0.01 && Math.abs(got.so - i1.so) < 0.01 && Math.abs(got.sw - i1.sw) < 0.01, "袖口のあきの長さ 9 cm（袖丈・袖幅は変わらない）", JSON.stringify(got));
    check(got.fuse.every((t) => /FUSE HEM 140 MM/.test(t)) && got.fusn.every((n) => n === 2), "袖口の芯の帯はあき止まりの 1 cm 上まで（14 cm）", JSON.stringify(got.fuse));
    check(memo2.includes("あきみせ") && memo2.includes("あき止まりの合印（袖口から 9 cm）") && memo2.includes("飾りボタンを 3 個ずつ") && memo2.includes("裏地はあきのない形") && memo2.includes("あき止まりの 1 cm 上まで貼る") && !memo2.includes("ダーツを縫う") === !memo.includes("ダーツを縫う") && !/NaN|undefined/.test(memo2), "袖口のあきのメモ（あきみせ・飾りボタン 3 個）");
    check(/袖口のあき 9\.0 cm（飾りボタン 3 個ずつ）/.test(got.back) && /袖口のあき 9\.0 cm/.test(got.front) && got.nb === 8, "イメージ図（後ろ姿）に袖口のあきとボタン", JSON.stringify([got.back, got.nb]));
    {
      const rows = await p.evaluate(() => __cad.checks().map((r) => [r[0], r[1]]));
      check(rows.filter((r) => /外袖と内袖の縫い目の差/.test(r[0])).length === 2 && rows.filter((r) => /外袖と内袖の縫い目の差/.test(r[0])).every((r) => Math.abs(r[1]) < 0.01), "袖口のあきがあっても外袖と内袖の縫い目の長さが合う", JSON.stringify(rows));
    }
    await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
    check(await p.evaluate(() => { const m = __cad.state.marker, c = (l, n) => l.placed.filter((q) => q.name === n).length; return !!m && !m.error && !!m.fusible && !m.fusible.error && !!m.lining && !m.lining.error && c(m, "UpperSleeve") === 2 && c(m, "UnderSleeve") === 2 && c(m.fusible, "UpperSleeve") === 2 && c(m.fusible, "UnderSleeve") === 2; }), "袖口のあきつきの用尺（表地・裏地・芯）");
    await showPat(); await p.fill("#f-sleeve_vent", "13"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
    check(/袖口のあきの長さは/.test(await p.textContent("#perr")), "長すぎる袖口のあきは止める", (await p.textContent("#perr")).slice(0, 80));
    await p.fill("#f-sleeve_vent", "9"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
    // 2 枚袖をやめると欄は使わない（値は残り、製図には 0 を送る）
    await p.uncheck("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
    check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => document.getElementById("f-sleeve_vent").readOnly)) && (await p.inputValue("#f-sleeve_vent")) === "9" && (await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "Sleeve"))) && /2 枚袖のときに使えます/.test(await p.textContent("#un-sleeve_vent")), "1 枚袖に戻すと袖口のあきの欄は使わない（止まらない）", (await p.textContent("#perr")).slice(0, 80));
    await p.check("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
    await p.fill("#f-sleeve_vent", "0"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
    check((await sl()) === s0 && (await p.textContent("#perr")).trim() === "", "袖口のあきを 0 にすると元の 2 枚袖");
  }
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.fill("#f-sleeve_flare", "4"); await p.dispatchEvent("#f-sleeve_flare", "change"); await settle(p);
  check(/2 枚袖はふつうの袖/.test(await p.textContent("#perr")), "2 枚袖とフレア袖は一緒に使えない", (await p.textContent("#perr")).slice(0, 80));
  await p.fill("#f-sleeve_flare", "0"); await p.dispatchEvent("#f-sleeve_flare", "change"); await settle(p);
  await p.uncheck("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
  check((await all()) === a0 && (await p.textContent("#perr")).trim() === "", "2 枚袖をやめると元の袖");
}
{
  // 紳士のジャケット（J-20〜J-23）: 紳士 S〜XXL の表、ダーツなしの箱型・丈 28 cm・ボタン 5 個、メモに前の合わせ、完成形も当たる、婦人に戻すと元の値
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  await p.selectOption("#size", "9"); await settle(p);
  await p.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const darts = () => p.evaluate(() => __cad.state.geo.parts.filter((q) => q.name === "FrontBodice" || q.name === "BackBodice").reduce((s, q) => s + q.darts.filter((d) => d.length > 2).length, 0));
  const fin = () => p.evaluate(() => { const c = __cad.state, r = __cad.finishedSizes("jacket", c.geo, __cad.toSend(c.values.jacket || {})), g = (l) => r.find((x) => x.label === l) || {}; return { bust: g("バスト").finished, ease: g("バスト").ease, ki: g("着丈").finished, so: g("袖丈").finished }; });
  const w0 = await p.evaluate(() => JSON.stringify(__cad.state.draft.pieces));
  check(await p.evaluate(() => { const s = __cad.state.meta.garments.find((g) => g.id === "jacket").sizes; return s.filter((r) => r.table === "m").map((r) => r.name).join() === "S,M,L,XL,XXL" && s.filter((r) => r.table === "w").length === 6 && s.filter((r) => r.table === "k").map((r) => r.name).join() === "100,110,120,130,140,150"; }) && (await p.$$eval("#size optgroup", (o) => o.map((x) => x.label).join())) === "婦人,紳士,子ども（身長 cm）", "ジャケットの号は婦人・紳士・子ども（S-17）");
  check((await darts()) > 0 && (await p.evaluate(() => __cad.specHtml())).includes("婦人の合わせ（着る人の右が上）"), "婦人のジャケットはダーツあり、メモに婦人の合わせ");
  await p.selectOption("#size", "M"); await settle(p);
  const f = await fin(), memo = await p.evaluate(() => __cad.specHtml());
  check(await p.inputValue("#f-bust") === "90" && await p.inputValue("#f-back_length") === "45" && await p.inputValue("#f-below_waist") === "28" && await p.inputValue("#f-buttons") === "5" && await p.inputValue("#f-bust_ease") === "16" && await p.inputValue("#f-sleeve_length") === "61" && await p.isChecked("#f-dartless") && (await darts()) === 0 && (await p.textContent("#perr")).trim() === "", "紳士 M のジャケットの値（ダーツなし・警告なし）", (await p.textContent("#perr")).slice(0, 80));
  check(Math.abs(f.bust - 1060) < 1 && Math.abs(f.ease - 160) < 1 && Math.abs(f.ki - 730) < 1 && Math.abs(f.so - 610) < 1, "紳士 M のジャケットの仕上がり寸法（バスト 106・着丈 73・袖丈 61 cm）", JSON.stringify(f));
  check(memo.includes("紳士の合わせ（着る人の左が上）") && !memo.includes("婦人の合わせ") && !memo.includes("ダーツを縫う") && !/NaN|undefined/.test(memo), "紳士のジャケットのメモ（前の合わせ、ダーツなし）");
  const i = await p.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "ノーカラージャケット"));
  await p.click(`[data-style="${i}"]`); await settle(p);
  check(await p.evaluate(() => { const ps = __cad.state.geo.parts.map((q) => q.name), v = __cad.toSend(__cad.state.values.jacket); return ["FrontJacketLining", "BackJacketLining", "UpperSleeve", "UnderSleeve", "UpperSleeveLining", "UnderSleeveLining", "Pocket"].every((n) => ps.includes(n)) && !ps.includes("Sleeve") && !ps.includes("SleeveLining") && v.two_piece_sleeve === 1 && v.sleeve_vent === 90 && v.dartless === 1 && v.buttons === 5 && v.below_waist === 280 && v.back_vent === 180; }) && (await p.textContent("#perr")).trim() === "", "紳士 M に完成形のジャケット（号の丈・ボタン・ダーツなしは残る）", (await p.textContent("#perr")).slice(0, 80));
  { const k = (await fin()).ki; check(Math.abs(k - 730) < 1, "ベンツがあっても着丈は後ろ中心で測る（73 cm）", k); }
  { const f = await fin(); check(Math.abs(f.so - 610) < 1, "2 枚袖でも袖丈は外袖の袖山から（61 cm）", f.so); }
  await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
  check(await p.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && !!m.fusible && !m.fusible.error && !!m.lining && !m.lining.error; }), "紳士のジャケットの用尺（表地・裏地・芯）");
  await showPat();
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.fill("#f-sleeve_vent", "0"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
  await p.uncheck("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
  for (const k of ["pocket_width", "shoulder_pad", "back_vent"]) { await p.fill("#f-" + k, "0"); await p.dispatchEvent("#f-" + k, "change"); await settle(p); }
  await p.selectOption("#size", "9"); await settle(p);
  check(await p.inputValue("#f-back_length") === "38" && await p.inputValue("#f-below_waist") === "22" && await p.inputValue("#f-buttons") === "4" && await p.inputValue("#f-bust_ease") === "14" && !(await p.isChecked("#f-dartless")) && (await p.evaluate(() => JSON.stringify(__cad.state.draft.pieces))) === w0, "婦人 9 号に戻すと元のジャケット");
}
{
  // テーラードカラー（J-32〜J-37）: 欄は衿のグループ・既定オフ。オンで衿が増え、衿付けの差 0.1 cm 以内、メモ・イメージ図・用尺、オフで元の形
  await showPat(); await p.selectOption("#garment", "jacket"); await settle(p);
  await p.selectOption("#size", "9"); await settle(p);
  await p.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const all = () => p.evaluate(() => JSON.stringify(__cad.state.draft.pieces));
  const names = () => p.evaluate(() => __cad.state.geo.parts.map((q) => q.name));
  const w0 = await all();
  check(!(await p.isChecked("#f-tailored_collar")) && !(await names()).includes("TailoredCollar") && await p.evaluate(() => document.querySelector("#f-tailored_collar").closest("details").dataset.grp === "collar"), "テーラードカラーの欄は衿のグループで、既定はオフ");
  await p.check("#f-tailored_collar"); await p.dispatchEvent("#f-tailored_collar", "change"); await settle(p);
  const tcRow = () => p.evaluate(() => (__cad.checks().find((r) => r[0] === "衿付けの差（テーラードカラー）") || [])[1]);
  const part = (n) => p.evaluate((n) => { const q = __cad.state.geo.parts.find((x) => x.name === n); return q ? { cut: q.cutn[0], fus: q.fusn && q.fusn[0], ja: q.labels.map((l) => l.ja).join("|") } : null; }, n);
  {
    const c = await part("TailoredCollar"), uc = await part("TailoredUnderCollar"), f = await part("FrontBodice"), d = await tcRow();
    check(c && c.cut === 1 && c.fus === 2 && c.ja === "表衿（わ）" && uc && uc.cut === 2 && uc.fus === 2 && uc.ja === "裏衿（バイアス）" && /折り返り線/.test(f.ja) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.state.draft.warnings.length)) === 0, "テーラードカラー: 表衿は輪で 1 枚・裏衿はバイアスで 2 枚（芯は 2 枚ずつ）、前身頃に折り返り線、警告なし", JSON.stringify([c, uc, f]));
    const tr = await p.evaluate(() => { const r = __cad.checks().find((x) => x[0] === "表衿の返りの分の差（テーラードカラー）"), g = __cad.state.geo.parts, q = (n) => g.find((x) => x.name === n), a = q("TailoredCollar"), b = q("TailoredUnderCollar"), deg = (x) => { const s = x.grain[0], e = s[s.length - 1]; return Math.round(Math.atan2(e[1] - s[0][1], e[0] - s[0][0]) * 180 / Math.PI); }; return { row: r && r[1], w: a.curves[0].len - b.curves[0].len, ga: deg(a), gb: deg(b), fold: a.cutn[2], mir: b.cutn[1] }; });
    check(tr.row != null && Math.abs(tr.row) < 1e-6 && Math.abs(tr.w - 3) < 1e-6 && Math.abs(tr.ga) === 90 && Math.abs(tr.gb) % 90 === 45 && tr.fold === true && tr.mir === true, "表衿は裏衿より 3 mm 広く（返りの分）、裏衿の地の目は 45°、表衿は輪・裏衿は左右の対", JSON.stringify(tr));
    check(d != null && Math.abs(d) < 1, "テーラードカラーの衿付けの差は 0.1 cm 以内", d);
    const memo = await p.evaluate(() => __cad.specHtml());
    check(memo.includes("テーラードカラー: 裏衿（バイアス、左右 2 枚）の後ろ中心を中表に縫って") && memo.includes("衿は表衿・裏衿の両方に貼る") && memo.includes("返りの分は型紙に入っている") && !memo.includes("注（1 段目）") && memo.includes("ラペルの外回り → 折り返り止まり → 前端") && !memo.includes("見返しで衿ぐりを始末する") && !/NaN|undefined/.test(memo), "テーラードカラーの作り方メモ（裏地なし）");
    const sil = await p.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values.jacket), a = __cad.silhouette("jacket", v), b = __cad.silhouette("jacket", { ...v, tailored_collar: 0 }), k = __cad.silhouette("jacket", v, undefined, true); return { on: a.garm.length, off: b.garm.length, back: k.garm.length, note: a.notes.join(), bad: /NaN/.test(a.garm.join() + a.line.join() + k.garm.join()) }; });
    check(sil.on === sil.off + 4 && sil.back === sil.off + 1 && sil.note.includes("テーラードカラー") && !sil.bad, "テーラードカラーのイメージ図（ラペルと上衿が左右に、後ろ姿に衿）", JSON.stringify(sil));
  }
  // 完成形「テーラードジャケット」: 婦人の全号と紳士の全号で警告なし、衿付けの差 0.1 cm 以内
  const i = await p.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "テーラードジャケット"));
  await p.click(`[data-style="${i}"]`); await settle(p);
  {
    const bad = [];
    for (const sz of ["5", "7", "9", "11", "13", "15", "S", "M", "L", "XL", "XXL"]) {
      await p.selectOption("#size", sz); await settle(p);
      const ps = await names(), d = await tcRow(), er = (await p.textContent("#perr")).trim(), wn = await p.evaluate(() => __cad.state.draft ? __cad.state.draft.warnings.length : -1);
      if (!(["TailoredCollar", "TailoredUnderCollar", "FrontJacketLining", "UpperSleeve", "UnderSleeve", "Pocket"].every((n) => ps.includes(n)) && er === "" && wn === 0 && d != null && Math.abs(d) < 1)) bad.push(`${sz}: ${er} ${wn} ${d}`);
    }
    check(bad.length === 0, "テーラードジャケットは全号（婦人 6・紳士 5）で警告なし", bad.join(" / "));
    const memo = await p.evaluate(() => __cad.specHtml());
    check(memo.includes("裏地の付いた見返し（表衿つき）を表（裏衿つき）と合わせる") && memo.includes("紳士の合わせ") && !/NaN|undefined/.test(memo), "テーラードジャケットの作り方メモ（裏地つき・紳士）");
    await p.click("[data-tab=mark]"); await p.click("#mkrun"); await settle(p);
    check(await p.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && !!m.fusible && !m.fusible.error && !!m.lining && !m.lining.error; }), "テーラードジャケットの用尺（表地・裏地・芯）");
    await showPat();
    // 内袖の右に衿が並ぶ（重ならない）
    check(await p.evaluate(() => { const g = __cad.state.geo.parts, bx = (n) => { const q = g.find((x) => x.name === n).cut; return [Math.min(...q.map((c) => c[0])), Math.max(...q.map((c) => c[0]))]; }; return bx("TailoredCollar")[0] > bx("UnderSleeve")[1] + 50 && bx("TailoredUnderCollar")[0] > bx("TailoredCollar")[1] + 20; }), "衿は内袖の右に置く（表衿、その右に裏衿）");
  }
  // ボタンの型・ラペルの幅（J-43〜J-45）: 完成形のまま、型 1〜3 × 幅 5.5・9.5 cm で警告なし、衿付けの差 0.1 cm 以内、ボタンの印は型の数
  {
    const setF = async (k, x) => { await p.fill("#f-" + k, String(x)); await p.dispatchEvent("#f-" + k, "change"); await settle(p); };
    const btn = () => p.evaluate(() => { const f = __cad.state.draft.pieces.find((q) => q.name === "FrontBodice"); return f.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && Math.abs(q.pts[0][0] + 2) < 1e-6 && Math.abs(q.pts[1][0] - 10) < 1e-6).map((q) => q.pts[0][1]); });
    check(await p.evaluate(() => ["lapel_buttons", "lapel_width"].every((k) => document.querySelector("#f-" + k).closest("details").dataset.grp === "collar") && document.querySelector("#f-lapel_buttons").value === "2" && document.querySelector("#f-lapel_width").value === "7.5" && !!document.querySelector("#un-buttons")), "ボタンの型・ラペルの幅の欄は衿のグループで、完成形は 2 つボタン・7.5 cm（J-49）");
    // 完成形の 2 つボタン: ボタンの印は 2 個（10 cm おき）。ここから下はボタンの型 0（胸の高さから折り返す）を元にして確かめる
    { const ys = await btn(); check(ys.length === 2 && Math.abs(ys[0] - ys[1] - 100) < 1e-6, "完成形「テーラードジャケット」は 2 つボタン", String(ys)); }
    await setF("lapel_buttons", 0);
    check(await p.evaluate(() => !document.querySelector("#un-buttons")), "ボタンの型を 0 にすると「ボタンの数」が使える");
    const bad = [];
    for (const sz of ["9", "XL"]) {
      await p.selectOption("#size", sz); await settle(p);
      const d0 = await all(), b0 = await btn();
      for (const k of [1, 2, 3]) for (const w of ["5.5", "9.5"]) {
        await setF("lapel_buttons", k); await setF("lapel_width", w);
        const d = await tcRow(), er = (await p.textContent("#perr")).trim(), wn = await p.evaluate(() => __cad.state.draft ? __cad.state.draft.warnings.length : -1), ys = await btn();
        const un = await p.evaluate(() => !!document.querySelector("#un-buttons"));
        const sil = await p.evaluate(() => { const a = __cad.silhouette("jacket", __cad.toSend(__cad.state.values.jacket)); return { note: a.notes.join(), bad: /NaN/.test(a.garm.join() + a.line.join()) }; });
        if (!(er === "" && wn === 0 && d != null && Math.abs(d) < 1 && ys.length === k && ys.every((y, i) => i === 0 || Math.abs(ys[i - 1] - y - 100) < 1e-6) && un && sil.note.includes(`${k} つボタン・ラペルの幅 ${w} cm`) && !sil.bad)) bad.push(`${sz} ${k} ${w}: ${er} ${wn} ${d} ${ys} ${un} ${sil.note}`);
      }
      const memo = await p.evaluate(() => __cad.specHtml());
      if (!(memo.includes("テーラードカラーのボタンは 3 個") && !/NaN|undefined/.test(memo))) bad.push(`${sz}: メモ`);
      await setF("lapel_buttons", 0); await setF("lapel_width", "7.5");
      if ((await all()) !== d0 || String(await btn()) !== String(b0) || (await p.evaluate(() => !!document.querySelector("#un-buttons")))) bad.push(`${sz}: 既定に戻らない`);
    }
    check(bad.length === 0, "ボタンの型 1〜3 × ラペルの幅 5.5・9.5 cm: 警告なし・衿付けの差 0.1 cm 以内・ボタンの印とイメージ図・メモ、0・7.5 cm で元の形", bad.join(" / "));
    // ラペルの型・ゴージの高さ（J-47・J-48）: ピークドラペル × ゴージ 3・5 cm × 型 0・2 で警告なし、衿付けの差 0.1 cm 以内、イメージ図・メモ、既定に戻すと元の形
    {
      const setC = async (k, x) => { if (x) await p.check("#f-" + k); else await p.uncheck("#f-" + k); await p.dispatchEvent("#f-" + k, "change"); await settle(p); };
      check(await p.evaluate(() => ["lapel_peaked", "gorge_depth"].every((k) => document.querySelector("#f-" + k).closest("details").dataset.grp === "collar") && !document.querySelector("#f-lapel_peaked").checked && document.querySelector("#f-gorge_depth").value === "4" && !document.querySelector("#un-lapel_peaked") && !document.querySelector("#un-gorge_depth")), "ピークドラペル・ゴージの高さの欄は衿のグループで、既定はオフ・4 cm");
      const bad = [];
      const edge = () => p.evaluate(() => { const f = __cad.state.draft.pieces.find((q) => q.name === "FrontBodice").paths.filter((q) => q.role === "Stitch"), e = f[0].pts, n = f[1].pts; return { pk: e[e.length - 2], nt: e[e.length - 1], g: n[1], s: n[2] }; });
      for (const sz of ["9", "XL"]) {
        await p.selectOption("#size", sz); await settle(p);
        const d0 = await all(), e0 = await edge();
        for (const pk of [0, 1]) for (const gd of ["3", "5"]) for (const k of [0, 2]) {
          await setC("lapel_peaked", pk); await setF("gorge_depth", gd); await setF("lapel_buttons", k);
          const d = await tcRow(), er = (await p.textContent("#perr")).trim(), wn = await p.evaluate(() => __cad.state.draft ? __cad.state.draft.warnings.length : -1), e = er ? null : await edge();
          const sil = await p.evaluate(() => { const a = __cad.silhouette("jacket", __cad.toSend(__cad.state.values.jacket)); return { note: a.notes.join(), n: a.garm.length, bad: /NaN/.test(a.garm.join() + a.line.join()) }; });
          const memo = await p.evaluate(() => __cad.specHtml());
          const gl = e && Math.hypot(e.g[0] - e.s[0], e.g[1] - e.s[1]), tl = e && Math.hypot(e.pk[0] - e.nt[0], e.pk[1] - e.nt[1]);
          if (!(er === "" && wn === 0 && d != null && Math.abs(d) < 1 && Math.abs(gl - gd * 10) < 1e-6 && (pk ? tl > 38 && e.pk[1] > e.nt[1] : Math.abs(tl - 35) < 1e-6) && sil.note.includes(`ゴージの高さ ${gd}.0 cm`) && sil.note.includes("ピークドラペル") === !!pk && !sil.bad && memo.includes("ピークドラペルは") === !!pk && !/NaN|undefined/.test(memo))) bad.push(`${sz} ${pk} ${gd} ${k}: ${er} ${wn} ${d} ${gl} ${tl} ${sil.note}`);
        }
        await setC("lapel_peaked", 0); await setF("gorge_depth", "4"); await setF("lapel_buttons", 0);
        const e1 = await edge();
        if ((await all()) !== d0 || JSON.stringify(e1) !== JSON.stringify(e0)) bad.push(`${sz}: 既定に戻らない`);
      }
      check(bad.length === 0, "ピークドラペル × ゴージの高さ 3・5 cm × 型 0・2: 警告なし・衿付けの差 0.1 cm 以内・ラペルの先が上がる・イメージ図・メモ、既定で元の形", bad.join(" / "));
      await setF("gorge_depth", "6");
      check(/ゴージの高さ.*3〜5 cm/.test(await p.textContent("#perr")), "ゴージの高さは 3〜5 cm", (await p.textContent("#perr")).slice(0, 80));
      await setF("gorge_depth", "4");
      check((await p.textContent("#perr")).trim() === "", "ゴージの高さを既定に戻すと知らせが消える");
    }
    // 胸の箱ポケット（J-51〜J-54）: 9 号（型 0）・XL（型 2）で警告なし、パッチの布の代わりに口布と袋布、フラップは使わない欄、イメージ図・メモ、切ると元の形
    {
      const setC = async (k, x) => { if (x) await p.check("#f-" + k); else await p.uncheck("#f-" + k); await p.dispatchEvent("#f-" + k, "change"); await settle(p); };
      const d0 = await all();
      check(await p.evaluate(() => document.querySelector("#f-chest_welt").closest("details").dataset.grp === "pocket" && !document.querySelector("#f-chest_welt").checked && document.querySelector("#f-chest_welt").disabled && !!document.querySelector("#un-chest_welt")), "箱ポケットの欄はポケットのグループで、既定はオフ。胸ポケットなしでは使わない欄");
      const bad = [];
      for (const [sz, k] of [["9", 0], ["XL", 2]]) {
        await p.selectOption("#size", sz); await settle(p);
        await setF("lapel_buttons", k); await setC("chest_pocket", 1);
        const n0 = await names();
        await setC("chest_welt", 1);
        const n1 = await names(), er = (await p.textContent("#perr")).trim(), wn = await p.evaluate(() => __cad.state.draft ? __cad.state.draft.warnings.length : -1);
        const ui = await p.evaluate(() => ({ flap: document.querySelector("#f-chest_flap").disabled && /箱ポケット/.test((document.querySelector("#un-chest_flap") || {}).textContent || ""), fus: (__cad.state.geo.parts.find((q) => q.name === "ChestWelt") || {}).fusn, bag: (__cad.state.geo.parts.find((q) => q.name === "ChestWeltBag") || {}).cutn }));
        const sil = await p.evaluate(() => { const a = __cad.silhouette("jacket", __cad.toSend(__cad.state.values.jacket)); return { note: a.notes.join(), bad: /NaN/.test(a.garm.join() + a.line.join()) }; });
        const memo = await p.evaluate(() => __cad.specHtml());
        if (!(er === "" && wn === 0 && n0.includes("ChestPocket") && !n1.includes("ChestPocket") && n1.includes("ChestWelt") && n1.includes("ChestWeltBag") && n1.length === n0.length + 1 && ui.flap && ui.fus && ui.fus[0] === 1 && ui.bag && ui.bag[0] === 2 && sil.note.includes("胸の箱ポケット") && !sil.bad && memo.includes("胸の箱ポケットを作る") && !memo.includes("胸ポケットを作り") && !/NaN|undefined/.test(memo))) bad.push(`${sz} ${k}: ${er} ${wn} ${n1.join()} ${JSON.stringify(ui)} ${sil.note}`);
        await setC("chest_welt", 0);
        if (!(await names()).includes("ChestPocket") || (await names()).includes("ChestWelt")) bad.push(`${sz} ${k}: パッチに戻らない`);
        await setC("chest_pocket", 0);
      }
      await setF("lapel_buttons", 0);
      check(bad.length === 0, "胸の箱ポケット（9 号の型 0・XL の型 2）: 警告なし・口布（芯 1 枚）と袋布（2 枚）・フラップは使わない欄・イメージ図・メモ", bad.join(" / "));
      check((await all()) === d0 && (await p.textContent("#perr")).trim() === "", "箱ポケットと胸ポケットを切ると元の形");
    }
    // ダブルの前合わせ（J-55〜J-60）: M（ピークド・3 段）・XL（型 0 = 2 段。前の確認と同じ号に戻る）で警告なし、前端は前中心から 6 cm、ボタンは 2 列、持ち出し・ボタンの数は使わない欄、イメージ図・メモ、切ると元の形
    {
      const setC = async (k, x) => { if (x) await p.check("#f-" + k); else await p.uncheck("#f-" + k); await p.dispatchEvent("#f-" + k, "change"); await settle(p); };
      const d0 = await all();
      check(await p.evaluate(() => { const e = document.querySelector("#f-double_breasted"); return e.closest("details").dataset.grp === "collar" && !e.checked && !e.disabled && !document.querySelector("#un-double_breasted"); }), "ダブルの前合わせの欄は衿のグループで、既定はオフ");
      const bad = [];
      for (const [sz, k, pk] of [["M", 3, 1], ["XL", 0, 0]]) {
        await p.selectOption("#size", sz); await settle(p);
        await setF("lapel_buttons", k); await setC("lapel_peaked", pk); await setC("double_breasted", 1);
        const er = (await p.textContent("#perr")).trim(), wn = await p.evaluate(() => __cad.state.draft ? __cad.state.draft.warnings.length : -1), d = await tcRow(), rows = k || 2;
        const f = await p.evaluate(() => { const ps = __cad.state.draft.pieces, fr = ps.find((q) => q.name === "FrontBodice"), fa = ps.find((q) => q.name === "FrontFacingLong").paths.filter((q) => q.role === "Stitch"), nt = fr.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][1] === q.pts[1][1]); return { x: fr.paths.find((q) => q.role === "Stitch").pts[0][0], holes: nt.filter((q) => q.pts[0][0] === -42 && q.pts[1][0] === -30).length, inner: nt.filter((q) => q.pts[0][0] === 35 && q.pts[1][0] === 45).length, drop: Math.min(...fa[fa.length - 2].pts.map((q) => q[0])), un: ["front_extension", "buttons"].every((n) => /ダブルの前合わせ/.test((document.querySelector("#un-" + n) || {}).textContent || "")) }; });
        const sil = await p.evaluate(() => { const a = __cad.silhouette("jacket", __cad.toSend(__cad.state.values.jacket)); return { note: a.notes.join(), bad: /NaN/.test(a.garm.join() + a.line.join()) }; });
        const memo = await p.evaluate(() => __cad.specHtml());
        if (!(er === "" && wn === 0 && d != null && Math.abs(d) < 1 && f.x === -60 && f.holes === rows && f.inner === rows && f.drop >= 60 && f.un && sil.note.includes(`ダブルの前合わせ（ボタン 2 列 × ${rows} 段）`) && !sil.bad && memo.includes(`ダブルの前合わせのボタン: 2 列 × ${rows} 段`) && !/NaN|undefined/.test(memo))) bad.push(`${sz} ${k}: ${er} ${wn} ${d} ${JSON.stringify(f)} ${sil.note}`);
        await setC("double_breasted", 0); await setC("lapel_peaked", 0);
      }
      await setF("lapel_buttons", 0);
      check(bad.length === 0, "ダブルの前合わせ（M のピークド 3 段・XL の 2 段）: 警告なし・前端 6 cm・ボタン 2 列・見返しが内の列を覆う・使わない欄・イメージ図・メモ", bad.join(" / "));
      check((await all()) === d0 && (await p.textContent("#perr")).trim() === "", "ダブルの前合わせを切ると元の形");
    }
    // 範囲の外は知らせが出る
    await setF("lapel_width", "12");
    check(/ラペルの幅は 5.5〜9.5 cm/.test(await p.textContent("#perr")), "ラペルの幅は 5.5〜9.5 cm", (await p.textContent("#perr")).slice(0, 80));
    await setF("lapel_width", "7.5"); await setF("lapel_buttons", 4);
    check(/ボタンの型は 0/.test(await p.textContent("#perr")), "ボタンの型は 0〜3", (await p.textContent("#perr")).slice(0, 80));
    await setF("lapel_buttons", 0);
    check((await p.textContent("#perr")).trim() === "", "ボタンの型・ラペルの幅を既定に戻すと知らせが消える");
  }
  // 元に戻す: 完成形の値を外すと、衿なしの既定の形
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  await p.fill("#f-sleeve_vent", "0"); await p.dispatchEvent("#f-sleeve_vent", "change"); await settle(p);
  await p.uncheck("#f-two_piece_sleeve"); await p.dispatchEvent("#f-two_piece_sleeve", "change"); await settle(p);
  for (const k of ["pocket_width", "shoulder_pad", "back_vent"]) { await p.fill("#f-" + k, "0"); await p.dispatchEvent("#f-" + k, "change"); await settle(p); }
  await p.selectOption("#size", "9"); await settle(p);
  check((await names()).includes("TailoredCollar"), "号を変えてもテーラードカラーは残る");
  await p.uncheck("#f-tailored_collar"); await p.dispatchEvent("#f-tailored_collar", "change"); await settle(p);
  check((await all()) === w0, "テーラードカラーをやめると元の衿なしの形");
  // 持ち出しを 0 にするとテーラードカラーは作れない（知らせが出る）
  await p.check("#f-tailored_collar"); await p.dispatchEvent("#f-tailored_collar", "change"); await settle(p);
  await p.fill("#f-front_extension", "0"); await p.dispatchEvent("#f-front_extension", "change"); await settle(p);
  check(/テーラードカラーには前あきの持ち出しが要ります/.test(await p.textContent("#perr")), "テーラードカラーには持ち出しが要る", (await p.textContent("#perr")).slice(0, 80));
  await p.fill("#f-front_extension", "2"); await p.dispatchEvent("#f-front_extension", "change"); await settle(p);
  await p.uncheck("#f-tailored_collar"); await p.dispatchEvent("#f-tailored_collar", "change"); await settle(p);
  check((await all()) === w0 && (await p.textContent("#perr")).trim() === "", "テーラードカラーを外して元に戻る");
  check(await p.evaluate(() => ["lapel_buttons", "lapel_width", "lapel_peaked", "gorge_depth", "double_breasted"].every((k) => !!document.querySelector("#un-" + k))), "テーラードカラーでないとき、ラペルの欄（ボタンの型・幅・ピークド・ゴージ・ダブル）は使わない欄として知らせる");
}
{
  await showPat(); await p.selectOption("#garment", "bodice"); await settle(p);
  await p.check("#f-bodice_lining"); await p.dispatchEvent("#f-bodice_lining", "change"); await settle(p);
  check(await p.evaluate(() => { const ps = __cad.state.geo.parts, l = ps.find((q) => q.name === "FrontBodiceLining"); return !!l && l.handles.length === 0 && !ps.some((q) => q.name.includes("Facing")); }) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("裏地を中表"), "身頃の裏地");
  await p.check("#f-chest_pocket"); await p.dispatchEvent("#f-chest_pocket", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.filter((q) => q.name === "ChestPocket").length === 1) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("胸ポケットを作り"), "胸ポケット");
  await p.check("#f-chest_flap"); await p.dispatchEvent("#f-chest_flap", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "ChestFlap")) && (await p.textContent("#perr")).trim() === "", "胸ポケットのフラップ");
  await p.check("#f-pocket_round"); await p.dispatchEvent("#f-pocket_round", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.find((q) => q.name === "ChestPocket").paths.filter((q) => q.role === "Stitch").length === 6) && (await p.textContent("#perr")).trim() === "", "丸い底のポケット");
  await p.uncheck("#f-pocket_round"); await p.dispatchEvent("#f-pocket_round", "change"); await settle(p);
  await p.uncheck("#f-chest_flap"); await p.dispatchEvent("#f-chest_flap", "change"); await settle(p);
  await p.uncheck("#f-chest_pocket");
  check(await p.evaluate(() => document.getElementById("f-chest_flap").disabled), "胸ポケットなしのフラップは使わない欄");
  check(await p.evaluate(() => document.getElementById("f-pocket_round").disabled), "ポケットなしの丸い底は使わない欄"); await p.dispatchEvent("#f-chest_pocket", "change"); await settle(p);
  check(await p.evaluate(() => { const e = document.getElementById("f-facing_width"); return e.readOnly && e.getAttribute("aria-disabled") === "true" && !!document.getElementById("un-facing_width"); }), "使わない欄（見返し幅）");
  await p.check("#f-back_opening"); await p.dispatchEvent("#f-back_opening", "change"); await settle(p);
  check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("ループとボタン"), "後ろあき");
  await p.uncheck("#f-back_opening"); await p.dispatchEvent("#f-back_opening", "change"); await settle(p);
  await p.uncheck("#f-bodice_lining");
  check(await p.evaluate(() => { const e = document.getElementById("f-facing_width"); return !e.readOnly && !document.getElementById("un-facing_width"); }), "使わない欄を戻す"); await p.dispatchEvent("#f-bodice_lining", "change"); await settle(p);
  await showPat(); await p.selectOption("#garment", "pants"); await settle(p);
  await p.fill("#f-hem_slit", "8"); await p.dispatchEvent("#f-hem_slit", "input"); await settle(p);
  check((await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("スリット止まり"), "パンツの裾スリット");
  await p.fill("#f-hem_slit", "0"); await p.dispatchEvent("#f-hem_slit", "input"); await settle(p);
  await p.check("#f-knee_lining"); await p.dispatchEvent("#f-knee_lining", "change"); await settle(p);
  check(await p.evaluate(() => __cad.state.geo.parts.some((q) => q.name === "FrontKneeLining")) && (await p.textContent("#perr")).trim() === "" && (await p.evaluate(() => __cad.specHtml())).includes("膝裏"), "パンツの膝裏");
  await p.uncheck("#f-knee_lining"); await p.dispatchEvent("#f-knee_lining", "change"); await settle(p);
  for (const [g, words] of [["bodice_sleeve_shirt", ["台衿", "袖山"]], ["pants", ["股上", "股下"]], ["dress", ["身頃とウエストで縫い合わせる"]]]) {
    await showPat(); await p.selectOption("#garment", g); await settle(p);
    const m = await p.evaluate(() => __cad.specHtml());
    check(words.every((w) => m.includes(w)), "縫う順番 " + g);
  }
}
{
  await showPat(); await p.selectOption("#garment", "pleat"); await settle(p);
  await p.check("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
  check(await p.evaluate(() => ["FrontLining", "BackLining"].every((n) => __cad.state.geo.parts.some((q) => q.name === n))) && (await p.textContent("#perr")).trim() === "", "プリーツスカートの裏地");
  await p.uncheck("#f-lining"); await p.dispatchEvent("#f-lining", "change"); await settle(p);
}
{
  await showPat(); await p.selectOption("#garment", "flare"); await settle(p);
  const m = await p.evaluate(() => __cad.specHtml());
  check(m.includes("フレアスカート") && m.includes("裁断の一覧") && m.includes("用尺の目安") && m.includes("<svg") && m.includes('charset="utf-8"') && !/Flare/.test(m.replace(/<svg[\s\S]*<\/svg>/, "")), "作り方メモ");
  check(await p.isVisible("#specsave"), "メモのボタン");
}
await p.click("#help"); await settle(p);
check(await p.evaluate(() => document.getElementById("helpdlg").open && document.querySelectorAll("#helpdlg h3").length === 6), "使い方を開く");
const g0 = await st(() => __cad.state.grade);
await p.keyboard.press("g"); await settle(p);
check((await st(() => __cad.state.grade)) === g0, "使い方が開いている間はショートカットが効かない");
await p.keyboard.press("Escape"); await settle(p);
check(await p.evaluate(() => !document.getElementById("helpdlg").open), "Esc で閉じる");
await p.click("#cv", { position: { x: 5, y: 5 } }); await p.keyboard.press("?"); await settle(p);
check(await p.evaluate(() => document.getElementById("helpdlg").open), "? キーで開く");
await p.click("#helpclose"); await settle(p);
// 指の操作（タッチの画面）
{
  const tc = await b.newContext({ viewport: { width: 1024, height: 768 }, hasTouch: true, isMobile: false });
  const tp = await tc.newPage();
  tp.on("pageerror", (e) => errs.push(e.message));
  await tp.goto(new URL("../dist/index.html", import.meta.url).href); await ready(tp);
  await tp.selectOption("#garment", "tight"); await settle(tp);
  const cdp = await tc.newCDPSession(tp);
  const box = await tp.locator("#cv").boundingBox();
  const T = (type, pts) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: pts.map(([x, y], i) => ({ x: box.x + x, y: box.y + y, id: i })) });
  const ts = (f) => tp.evaluate(f);
  // ピンチで拡大
  const s0 = await ts(() => __cad.state.view.s);
  const cx = box.width / 2, cy = box.height / 2;
  await T("touchStart", [[cx - 40, cy]]); await T("touchStart", [[cx - 40, cy], [cx + 40, cy]]);
  for (let k = 1; k <= 5; k++) await T("touchMove", [[cx - 40 - 12 * k, cy], [cx + 40 + 12 * k, cy]]);
  await T("touchEnd", []); await settle(tp);
  const s1 = await ts(() => __cad.state.view.s);
  check(s1 > s0 * 1.4, "2 本指のピンチで拡大", `${s0} → ${s1}`);
  await tp.keyboard.press("f"); await settle(tp);
  // 点の 15 px 横を 1 本指でドラッグすると点が動く
  const hp = await ts(() => { const h = __cad.state.geo.parts[0].handles[1]; return { s: __cad.toScreen(h.pos), pos: h.pos.slice(), n: __cad.state.undo.length }; });
  const [hx, hy] = hp.s;
  await T("touchStart", [[hx + 15, hy]]);
  for (let k = 1; k <= 4; k++) await T("touchMove", [[hx + 15 + 6 * k, hy + 6 * k]]);
  await T("touchEnd", []); await settle(tp);
  const moved = await ts(() => __cad.state.geo.parts[0].handles[1].pos.slice());
  check(Math.hypot(moved[0] - hp.pos[0], moved[1] - hp.pos[1]) > 5 && await ts(() => __cad.state.undo.length) === hp.n + 1, "指で点の近くをドラッグすると点が動く", JSON.stringify(moved));
  await tp.keyboard.press("Control+z"); await settle(tp);
  // 点のドラッグ中に 2 本目の指が来たら、点は元に戻り、元に戻すの履歴も増えない
  const h2 = await ts(() => { const h = __cad.state.geo.parts[0].handles[1]; return { s: __cad.toScreen(h.pos), pos: h.pos.slice(), n: __cad.state.undo.length }; });
  await T("touchStart", [[h2.s[0], h2.s[1]]]);
  for (let k = 1; k <= 3; k++) await T("touchMove", [[h2.s[0] + 8 * k, h2.s[1]]]);
  await T("touchStart", [[h2.s[0] + 24, h2.s[1]], [h2.s[0] + 120, h2.s[1] + 40]]);
  await T("touchMove", [[h2.s[0] + 20, h2.s[1]], [h2.s[0] + 140, h2.s[1] + 50]]);
  await T("touchEnd", [[h2.s[0] + 20, h2.s[1]]]); await T("touchMove", [[h2.s[0] + 60, h2.s[1]]]); await T("touchEnd", []); await settle(tp);
  const back = await ts(() => __cad.state.geo.parts[0].handles[1].pos.slice());
  check(Math.hypot(back[0] - h2.pos[0], back[1] - h2.pos[1]) < 1e-6 && await ts(() => __cad.state.undo.length) === h2.n, "ピンチが来たら点のドラッグを取り消す", JSON.stringify(back));
  // 計測ツールは、指を離したときに 1 点目を置く（ピンチでは置かない）
  await tp.keyboard.press("m");
  await T("touchStart", [[cx, cy]]); await T("touchStart", [[cx, cy], [cx + 80, cy]]); await T("touchEnd", []); await settle(tp);
  check((await ts(() => __cad.state.measure.length)) === 0, "ピンチでは計測の点を置かない");
  await T("touchStart", [[cx, cy]]); await T("touchEnd", []); await settle(tp);
  check((await ts(() => __cad.state.measure.length)) === 1, "タップで計測の点を置く");
  await tc.close();
}
{
  // コート（C-01〜）: ジャケットと同じ欄で既定がコートの値、完成形「チェスターコート」が注意なし、イメージ図と用尺
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  await tp.selectOption("#garment", "coat"); await settle(tp);
  const r = await tp.evaluate(() => {
    const c = __cad.state, g = (id) => c.meta.garments.find((x) => x.id === id), v = __cad.toSend(c.values.coat || {});
    const names = (id) => g(id).fields.map((f) => f.name).filter((k) => k !== "hem_flare" && k !== "coat_side_slit").join();
    const s = __cad.silhouette("coat", v), sb = __cad.silhouette("coat", v, undefined, true), i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === "チェスターコート");
    return { same: names("coat") === names("jacket"), rows: g("coat").sizes.length, v: [v.below_waist, v.bust_ease, v.tailored_collar, v.lapel_buttons, v.back_vent], parts: c.geo.parts.map((q) => q.name), notes: s.notes.join() + sb.notes.join(), i, id: i >= 0 && __cad.STYLE_PRESETS[i][1] };
  });
  check(r.same && r.rows === 17 && r.v.join() === "600,200,1,3,350" && r.parts.includes("TailoredCollar") && /テーラードカラー/.test(r.notes) && /後ろのベンツ 35.0 cm/.test(r.notes) && (await tp.textContent("#perr")).trim() === "", "コートの既定（ジャケットと同じ欄・テーラードカラー・ベンツ）", JSON.stringify(r));
  // 裾広がり（C-14〜C-19）: コートだけの欄（既定 0）。6 cm で前後の脇が腰から下で 6 cm 外へ出て長さは同じ、裏地も付いてくる。イメージ図にも出る
  const fl = await tp.evaluate(() => {
    const c = __cad.state, g = (id) => c.meta.garments.find((x) => x.id === id), f = g("coat").fields.find((x) => x.name === "hem_flare"), v = { ...__cad.toSend(c.values.coat || {}), lining: 1 };
    const d0 = __cad.call({ op: "draft", garment: "coat", values: v }), d = __cad.call({ op: "draft", garment: "coat", values: { ...v, hem_flare: 60 } });
    const side = (d, n) => d.pieces.find((q) => q.name === n).paths.filter((t) => t.role === "Stitch")[4].pts, len = (a) => a.slice(1).reduce((s, q, i) => s + Math.hypot(q[0] - a[i][0], q[1] - a[i][1]), 0);
    const out = ["FrontBodice", "BackBodice", "FrontJacketLining", "BackJacketLining"].map((n) => { const a = side(d, n), b = side(d0, n), k = a.length; return [+(a[k - 1][0] - a[k - 2][0]).toFixed(2), +(len(a) - len(b)).toFixed(3)]; });
    const t = __cad.SHAPE_TOGGLES.find((x) => x[0] === "hem_flare"), s0 = __cad.silhouette("coat", v), s1 = __cad.silhouette("coat", { ...v, hem_flare: 60 });
    return { def: f && f.default, jacket: !!g("jacket").fields.find((x) => x.name === "hem_flare"), ok: d.ok && !d.warnings.length, out, t: !!t && t[1].join(), note: s1.notes.join(), note0: s0.notes.join(), same: s0.garm[0] === s1.garm[0] };
  });
  check(fl.def === 0 && !fl.jacket && fl.ok && fl.out.slice(0, 2).every((q) => q[0] === 60 && q[1] === 0) && fl.out.slice(2).every((q) => q[0] > 58 && q[0] < 60 && Math.abs(q[1]) < 0.5) && fl.out[2][1] === fl.out[3][1] && fl.t === "FrontBodice,BackBodice,FrontJacketLining,BackJacketLining" && /裾広がり 6.0 cm/.test(fl.note) && !/裾広がり/.test(fl.note0) && !fl.same, "コートの裾広がり（脇の長さは同じ・裏地も付いてくる・イメージ図）", JSON.stringify(fl));
  // 腰のポケットのフラップ（J-63・J-64）: ジャケットとコートの欄（既定 0）。フラップのパーツ（4 枚）とイメージ図の注記。
  // 裾回り（J-65）: 仕上がり寸法に出る。ベンツ・ダブルの持ち出しは数えず、裾広がり 6 cm で 24 cm あまり増える
  const hf = await tp.evaluate(() => {
    const c = __cad.state, g = (id) => c.meta.garments.find((x) => x.id === id), fld = (id) => g(id).fields.find((x) => x.name === "hip_flap"), v = { ...__cad.toSend(c.values.coat || {}), pocket_width: 160 };
    const run = (x) => { const d = __cad.call({ op: "draft", garment: "coat", values: x }); if (!d.ok) return [d.reason]; const r = __cad.call({ op: "render", seam: d.seam, pieces: d.pieces, counts: true }), row = __cad.finishedSizes("coat", { parts: r.parts.map((q, i) => ({ ...q, paths: d.pieces[i].paths })) }, x).find((q) => q.label === "裾回り"); return [d.warnings.length, r.parts.filter((q) => q.name === "HipFlap").map((q) => (q.cutn || [])[0]).join(), row ? Math.round(row.finished) : null]; };
    const s0 = __cad.silhouette("coat", v), s1 = __cad.silhouette("coat", { ...v, hip_flap: 1 });
    return { def: [fld("jacket"), fld("coat")].map((f) => f && f.default + f.unit).join(), other: !!fld("bodice_sleeve"), base: run(v), flap: run({ ...v, hip_flap: 1 }), flare: run({ ...v, hem_flare: 60 }), novent: run({ ...v, back_vent: 0 }), db: run({ ...v, double_breasted: 1 }), bare: run({ ...v, pocket_width: 0, hip_flap: 1 }), hip: v.hip + v.hip_ease, notes: [s0.notes.join(), s1.notes.join()], lines: s1.line.length - s0.line.length };
  });
  check(hf.def === "0flag,0flag" && !hf.other && hf.base.join() === `0,,${hf.base[2]}` && hf.flap.join() === `0,4,${hf.base[2]}` && Math.abs(hf.base[2] - hf.hip) <= 2 && hf.flare[2] - hf.base[2] >= 240 && hf.flare[2] - hf.base[2] <= 246 && hf.novent[2] === hf.base[2] && hf.db[2] === hf.base[2] && /フラップ/.test(hf.bare[0]) && hf.lines === 2 && /腰のパッチポケット（フラップつき）/.test(hf.notes[1]) && !/フラップ/.test(hf.notes[0]), "腰のポケットのフラップと、コートの裾回り（仕上がり寸法）", JSON.stringify(hf));
  // 脇のスリット（C-21〜C-25）: コートだけの欄（既定 0。裾広がりのすぐ下）。25 cm で前後の止まりの合印が同じ高さ、
  // 出来上がり線は同じ、裏地は脇から 4 cm 内へ切り欠き、後ろに芯の印。裾広がりと一緒・長すぎ・ポケットに近いと断る。
  // イメージ図・仕上がり寸法・形が変わる欄の表にも出て、裾広がりを入れると欄は使わない（送る値は 0）
  const sl = await tp.evaluate(() => {
    const c = __cad.state, g = (id) => c.meta.garments.find((x) => x.id === id), fs = g("coat").fields, i = fs.findIndex((x) => x.name === "coat_side_slit"), v = { ...__cad.toSend(c.values.coat || {}), lining: 1 };
    const dr = (x) => __cad.call({ op: "draft", garment: "coat", values: x }), d0 = dr(v), d = dr({ ...v, coat_side_slit: 250 });
    const st = (d, n, k) => d.pieces.find((q) => q.name === n).paths.filter((t) => t.role === "Stitch")[k].pts, same = ["FrontBodice", "BackBodice"].every((n) => JSON.stringify(st(d, n, 4).map((q) => q[1])) === JSON.stringify(st(d0, n, 4).map((q) => q[1])));
    const stop = ["FrontBodice", "BackBodice"].map((n) => { const e = st(d, n, 4).at(-1), t = d.pieces.find((q) => q.name === n).paths.filter((t) => t.role === "Notch" && Math.abs(t.pts[0][0] - (e[0] - 0.1)) < 1e-6 && t.pts[0][1] < -200); return t.length === 1 ? +(t[0].pts[0][1] - e[1]).toFixed(3) : null; });
    const lin = ["FrontJacketLining", "BackJacketLining"].map((n) => { const a = st(d, n, 4), b = st(d0, n, 4); return [a.length - b.length, +(a.at(-4)[0] - a.at(-1)[0]).toFixed(3), +(a.at(-2)[1] - a.at(-1)[1] - (n[0] === "B" ? 240 : 0) > 0)]; });
    const fuse = d.pieces.find((q) => q.name === "BackBodice").labels.map((l) => l.en).filter((t) => /^FUSE SLIT /.test(t)).join();
    const r = __cad.call({ op: "render", seam: d.seam, pieces: d.pieces, counts: true }), row = __cad.finishedSizes("coat", { parts: r.parts.map((q, k) => ({ ...q, paths: d.pieces[k].paths })) }, { ...v, coat_side_slit: 250 }).find((q) => q.label === "脇のスリット");
    const mk = __cad.call({ op: "marker", parts: r.parts, fabric_width: 900, one_way: true, lining: false, fusible: true });
    const t = __cad.SHAPE_TOGGLES.find((x) => x[0] === "coat_side_slit"), s0 = __cad.silhouette("coat", v), s1 = __cad.silhouette("coat", { ...v, coat_side_slit: 250 }), s2 = __cad.silhouette("coat", { ...v, coat_side_slit: 250 }, undefined, true);
    const bad = [{ hem_flare: 60, coat_side_slit: 250 }, { coat_side_slit: 320 }, { coat_side_slit: 270, pocket_width: 160 }].map((x) => { const e = dr({ ...v, ...x }); return !e.ok && e.field === "coat_side_slit"; });
    const sent = __cad.toSend({ ...v, hem_flare: 60, coat_side_slit: 250 }, g("coat")).coat_side_slit;
    return { def: i >= 0 && fs[i].default, prev: i > 0 && fs[i - 1].name, jacket: !!g("jacket").fields.find((x) => x.name === "coat_side_slit"), ok: d.ok && !d.warnings.length, same, stop, lin, fuse, row: row && row.finished, mk: mk.ok, t: !!t && t[1].join(), lines: [s1.line.length - s0.line.length, s2.line.length - __cad.silhouette("coat", v, undefined, true).line.length], note: s1.notes.join(), note0: s0.notes.join(), bad, sent };
  });
  check(sl.def === 0 && sl.prev === "hem_flare" && !sl.jacket && sl.ok && sl.same && sl.stop.join() === "250,250" && sl.lin.every((q) => q[0] === 2 && q[1] === 40) && sl.fuse === "FUSE SLIT 60 350 MM" && sl.row === 250 && sl.mk && sl.t === "FrontBodice,BackBodice,FrontJacketLining,BackJacketLining" && sl.lines.join() === "2,2" && /脇のスリット 25.0 cm/.test(sl.note) && !/スリット/.test(sl.note0) && sl.bad.every(Boolean) && sl.sent === 0, "コートの脇のスリット（前後で同じ長さ・裏地の切り欠き・芯・イメージ図・断る組み合わせ）", JSON.stringify(sl));
  await tp.click(`[data-style="${r.i}"]`); await settle(tp);
  const q = await tp.evaluate(() => { const c = __cad.state; return { g: c.garment, parts: c.geo.parts.map((x) => x.name), spec: __cad.specHtml() }; });
  check(r.id === "coat" && q.g === "coat" && ["UpperSleeve", "UnderSleeve", "FrontJacketLining", "Pocket", "ChestWelt"].every((k) => q.parts.includes(k)) && q.spec.includes("裏地を縫う") && (await tp.textContent("#perr")).trim() === "" && (await tp.textContent("#msg")).startsWith("チェスターコートにしました"), "完成形「チェスターコート」", JSON.stringify(q.parts));
  await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
  check(await tp.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && m.length > 2000 && m.length < 4500 && !!m.lining && !m.lining.error; }), "コートの用尺（長いパーツ）");
  // 脇のスリットを欄から入れる（チェスターコート = 腰のポケット 16 × 18 cm なので 26 cm まで）: 作り方メモに手順が出て、エラーなし
  await tp.evaluate(() => { const e = document.getElementById("f-coat_side_slit"); e.value = "25"; e.dispatchEvent(new Event("input", { bubbles: true })); }); await settle(tp);
  const sq = await tp.evaluate(() => { const c = __cad.state, spec = __cad.specHtml(); return { err: document.getElementById("perr").textContent.trim(), spec: ["スリット止まりの合印（裾から 25 cm）", "脇のスリットの見返し:", "脇のスリットの裏地:", "脇のスリットの見返しにも"].map((k) => spec.includes(k)), lab: c.geo.parts.find((x) => x.name === "BackBodice").labels.some((l) => /^FUSE SLIT /.test(l.en || "")) }; });
  check(sq.err === "" && sq.spec.every(Boolean) && sq.lab, "コートの脇のスリット（欄から入れて作り方メモに出る）", JSON.stringify(sq));
  await tp.close();
}
{
  // ベスト（W-01〜）: 袖・衿・ベンツの欄がなく、V あき・とがった裾・腰の箱ポケット・裏地。完成形「スーツのベスト」が注意なし
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  await tp.selectOption("#garment", "vest"); await settle(tp);
  const r = await tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "vest"), v = __cad.toSend(c.values.vest || {}), names = g.fields.map((f) => f.name);
    const s = __cad.silhouette("vest", v), sb = __cad.silhouette("vest", v, undefined, true), s0 = __cad.silhouette("vest", { ...v, vest_point: 0, vest_welt: 0 }), i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === "スーツのベスト");
    const fin = __cad.finishedSizes("vest", c.geo, v), f = (l) => (fin.find((q) => q.label === l) || {}).finished;
    const fb = c.geo.parts.find((q) => q.name === "FrontBodice"), low = fb.stitch.reduce((m, a) => (a[1] < m[1] ? a : m), fb.stitch[0]);
    return { names, hidden: ["sleeve_length", "tailored_collar", "back_vent", "shoulder_pad", "pocket_width", "hip_flap", "top_hem", "two_piece_sleeve", "chest_pocket"].filter((k) => names.includes(k)), rows: g.sizes.map((x) => x.table).join(""), v: [v.below_waist, v.bust_ease, v.vest_point, v.buttons, v.lining, v.vest_welt, v.armhole_raise, v.shoulder_narrow, v.front_extension, v.vest_v, v.vest_back_lining, v.vest_belt], parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`), notes: s.notes.join(), notesB: sb.notes.join(), lines: s.line.length - s0.line.length, i, id: i >= 0 && __cad.STYLE_PRESETS[i][1], grp: [...document.querySelectorAll("#styles .sg")].map((e) => e.textContent).includes("ベスト"), fin: [f("バスト"), f("着丈"), f("前丈")].map((x) => Math.round(x)), low: [Math.round(low[0]), Math.round(low[1])], perr: document.getElementById("perr").textContent.trim() };
  });
  check(r.names.length === 23 && r.hidden.length === 0 && r.rows === "wwwwwwmmmmmkkkkkk" && r.v.join() === "100,100,40,5,1,1,-20,20,15,100,1,0" && r.perr === "", "ベストの欄と既定（袖・衿・ベンツの欄なし、婦人・紳士・子どもの号）", JSON.stringify(r));
  check(r.parts.join() === "FrontBodice:2:2,BackBodice:2:,BackFacing:2:2,FrontFacingLong:2:2,FrontJacketLining:2:,BackJacketLining:2:,VestWelt:2:2,VestWeltBag:4:", "ベストのパーツ（裏地 2 枚・口布 2 枚・袋布 4 枚、袖なし）", r.parts.join());
  check(/V あき・前の裾は前中心でとがる（4.0 cm）/.test(r.notes) && /ボタン 5 個/.test(r.notes) && /腰の箱ポケット（左右）/.test(r.notes) && /裏地つき/.test(r.notes) && !/袖丈|V あき|箱ポケット|ベルト/.test(r.notesB) && /後ろ身頃は裏地の布/.test(r.notesB) && r.lines === 2, "ベストのイメージ図（V あき・とがり・ボタン・箱ポケット）", r.notes + " / " + r.notesB + " / " + r.lines);
  check(r.fin[0] > 900 && r.fin[0] < 940 && r.fin[1] === 480 && r.fin[2] > r.fin[1] + 60 && r.low[0] === 0 && r.low[1] === -161, "ベストの仕上がり寸法（前丈は前中心のとがりの先まで）", JSON.stringify([r.fin, r.low]));
  check(r.id === "vest" && r.grp, "完成形のグループ「ベスト」");
  // すべての号で完成形が注意なしに当たり、作り方メモ・用尺（表地・裏地・芯）が出る
  const bad = [];
  for (const size of ["5", "9", "15", "S", "XXL"]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${r.i}"]`); await settle(tp);
    const m = await tp.textContent("#msg"), e = (await tp.textContent("#perr")).trim();
    const spec = await tp.evaluate(() => __cad.specHtml());
    const lap = size === "S" || size === "XXL" ? "紳士の合わせ（着る人の左が上）" : "婦人の合わせ（着る人の右が上）";
    if (!m.startsWith("スーツのベストにしました") || e || !spec.includes(lap) || !spec.includes("肩を通して前身頃を引き出して表に返し") || !spec.includes("腰の箱ポケットを作る（左右") || /袖を|袖口|NaN|undefined/.test(spec.replace(/<svg[\s\S]*?<\/svg>/g, ""))) bad.push(`${size}: ${e || m.slice(0, 40)}`);
  }
  check(bad.length === 0, "完成形「スーツのベスト」（婦人・紳士の号、作り方メモ）", bad.join(" / "));
  await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
  check(await tp.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && m.length > 500 && m.length < 1600 && !!m.lining && !m.lining.error && !!m.fusible && !m.fusible.error; }), "ベストの用尺（表地・裏地・芯）", JSON.stringify(await tp.evaluate(() => { const m = __cad.state.marker; return m && [m.error, m.length, m.lining && m.lining.error, m.fusible && m.fusible.error]; })));
  await tp.click("[data-tab=pat]");
  const set = async (id, val) => { await tp.evaluate(([id, val]) => { const e = document.getElementById("f-" + id); if (e.type === "checkbox") { e.checked = !!val; e.dispatchEvent(new Event("change", { bubbles: true })); } else { e.value = String(val); e.dispatchEvent(new Event("input", { bubbles: true })); } }, [id, val]); await settle(tp); };
  // チェックの欄は、クリックと同じ input のイベントで切り替える
  const tick = async (id, val) => { await tp.evaluate(([id, val]) => { const e = document.getElementById("f-" + id); e.checked = !!val; e.dispatchEvent(new Event("input", { bubbles: true })); }, [id, val]); await settle(tp); };
  // V あき止まりの高さ（W-14・W-15）: 既定は婦人 10 cm・紳士 14 cm。前端の V の止まりと 1 個目のボタンがその高さ。範囲の外は理由を出す
  const vfront = () => tp.evaluate(() => { const c = __cad.state, d = __cad.call({ op: "draft", garment: "vest", values: __cad.toSend(c.values.vest || {}) }), f = d.pieces.find((q) => q.name === "FrontBodice"), st = f.paths.filter((q) => q.role === "Stitch"), bt = f.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && Math.abs(q.pts[0][0] + 2) < 1e-6 && Math.abs(q.pts[1][0] - 10) < 1e-6).map((q) => q.pts[0][1]).sort((a, b) => b - a); return { stop: st[0].pts[1], cf: st[0].pts[2], snp: st[1].pts[2], top: bt[0], n: bt.length, vv: __cad.toSend(c.values.vest || {}).vest_v, err: document.getElementById("perr").textContent.trim() }; });
  const straight = (q) => Math.abs((q.cf[0] - q.snp[0]) * (q.stop[1] - q.snp[1]) - (q.cf[1] - q.snp[1]) * (q.stop[0] - q.snp[0])) < 1e-3;
  const vm = await vfront();
  check(vm.vv === 140 && Math.abs(vm.stop[1] - 140) < 1e-6 && Math.abs(vm.stop[0] + 15) < 1e-6 && Math.abs(vm.top - 140) < 1e-6 && vm.n === 5 && straight(vm), "ベストの V あき止まり（紳士の号は 14 cm、1 個目のボタンは止まりの高さ、首の横から直線）", JSON.stringify(vm));
  await tp.selectOption("#size", "9"); await settle(tp); await tp.click(`[data-style="${r.i}"]`); await settle(tp);
  const vw = await vfront();
  check(vw.vv === 100 && Math.abs(vw.stop[1] - 100) < 1e-6 && Math.abs(vw.top - 100) < 1e-6 && vw.cf[1] > 140 && vw.cf[1] < 172.5 && straight(vw) && vw.err === "", "ベストの V あき止まり（婦人の号は 10 cm、胸の線より下）", JSON.stringify(vw));
  await set("vest_v", 6); const v6 = await vfront();
  check(Math.abs(v6.stop[1] - 60) < 1e-6 && Math.abs(v6.top - 60) < 1e-6 && straight(v6) && v6.err === "", "V あき止まりの高さを変えると V とボタンが付いてくる", JSON.stringify(v6));
  await set("vest_v", 20); const eHi = (await tp.textContent("#perr")).trim();
  await set("vest_v", 3); const eLo = (await tp.textContent("#perr")).trim();
  check(/V あき止まりの高さは 4〜17\.2 cm にしてください/.test(eHi) && /V あき止まりの高さは 4〜17\.2 cm/.test(eLo), "V あき止まりの高さの範囲（4 cm 〜 胸の線）は理由を出す", eHi + " / " + eLo);
  await set("vest_v", 10);
  // 後ろ身頃を裏地の布で裁つ（W-16）: 既定はオン。裁断の一覧に「（裏地の布）」、用尺は後ろ身頃が表地から裏地へ移る。型紙の線は同じ
  const cloth = async () => { await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp); const o = await tp.evaluate(() => { const c = __cad.state, m = c.marker, bb = c.geo.parts.find((q) => q.name === "BackBodice"); return { shell: m && m.length, lin: m && m.lining && m.lining.length, err: m && (m.error || (m.lining && m.lining.error)), cut: [...document.querySelectorAll("#cutlist tr td:first-child")].map((e) => e.textContent).join(), tag: bb.labels.map((l) => l.ja).join(), bcut: (bb.cutn || []).join(), stitch: JSON.stringify(c.geo.parts.filter((q) => !q.name.startsWith("VestBelt")).map((q) => [q.stitch, q.cut])), spec: __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, "") }; }); await tp.click("[data-tab=pat]"); return o; };
  const cOn = await cloth();
  await tick("vest_back_lining", 0); const cOff = await cloth();
  check(/後ろ身頃（裏地の布）/.test(cOn.cut) && /裏地の布で裁つ/.test(cOn.tag) && cOn.bcut === "2,true,false" && cOn.spec.includes("後ろ身頃（表）は裏地の布で裁つ") && cOn.spec.includes("<td>後ろ身頃（裏地の布）</td>") && !/裏地の布/.test(cOff.cut + cOff.tag + cOff.spec.replace(/後ろ身頃を裏地の布で裁つ（スーツのベストの作り[^<]*/g, "")), "後ろ身頃を裏地の布で裁つ（裁断の一覧・ラベル・作り方メモ）", JSON.stringify([cOn.cut, cOn.tag, cOff.cut, cOff.tag]));
  check(!cOn.err && !cOff.err && cOn.shell < cOff.shell - 100 && cOn.lin > cOff.lin + 100 && cOn.stitch === cOff.stitch, "後ろ身頃を裏地の布で裁つと、用尺は表地が減って裏地が増える（型紙の線は同じ）", JSON.stringify([cOn.shell, cOn.lin, cOff.shell, cOff.lin, cOn.err, cOff.err]));
  await tick("vest_back_lining", 1);
  // 後ろのベルト（W-17）: ベルト 2 本と後ろ身頃の付け位置の印。仕上がり寸法とほかのパーツは変わらない。イメージ図の後ろ姿と作り方メモに出る
  const belt = () => tp.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values.vest || {}), bb = c.geo.parts.find((q) => q.name === "BackBodice"), sb = __cad.silhouette("vest", v, undefined, true), s = __cad.silhouette("vest", v), spec = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""); const box = (n) => { const q = c.geo.parts.find((x) => x.name === n); if (!q) return null; const xs = q.stitch.map((a) => a[0]), ys = q.stitch.map((a) => a[1]); return [Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys)].map((x) => Math.round(x * 10) / 10); }; return { names: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), marks: bb.notch.filter((n) => n.length === 4).map((n) => n.map((a) => a.map((x) => Math.round(x * 10) / 10))), fin: JSON.stringify(__cad.finishedSizes("vest", c.geo, v).map((q) => [q.label, Math.round(q.finished * 100)])), rest: JSON.stringify(c.geo.parts.filter((q) => !q.name.startsWith("VestBelt")).map((q) => [q.stitch, q.cut])), t: box("VestBeltTongue"), k: box("VestBeltBuckle"), ja: c.geo.parts.filter((q) => q.name.startsWith("VestBelt")).map((q) => q.ja).join(), notesB: sb.notes.join(), linesB: sb.line.length, notes: s.notes.join(), step: spec.includes("後ろのベルトを作る（2 本）"), cut: [...document.querySelectorAll("#cutlist tr td:first-child")].map((e) => e.textContent).join(), err: document.getElementById("perr").textContent.trim(), warn: ((c.draft || {}).warnings || []).length }; });
  const b0 = await belt();
  await tick("vest_belt", 1); const b1 = await belt();
  check(b1.names === b0.names + ",VestBeltTongue:1:,VestBeltBuckle:1:" && b0.marks.length === 0 && b1.marks.length === 1 && b1.err === "" && b1.warn === 0, "後ろのベルト（ベルト 2 本と後ろ身頃の付け位置の印）", JSON.stringify([b1.names, b1.marks, b1.err]));
  const mk = b1.marks[0] || [[0, 0], [0, 0], [0, 0], [0, 0]];
  check(mk[1][1] === 10 && mk[2][1] === -10 && mk[0][0] - mk[1][0] === 20 && b1.t && b1.k && b1.t[1] === 40 && b1.k[1] === 40 && Math.abs(b1.t[0] - b1.k[0] - 60) < 0.11 && b1.t[0] > 140 && b1.t[0] < 220, "後ろのベルトの寸法（幅 2 cm の二つ折り、剣先の側が 6 cm 長い、印はウエストの高さ）", JSON.stringify([mk, b1.t, b1.k]));
  check(b1.fin === b0.fin && b1.rest.replace(/"notch"/g, "") === b0.rest.replace(/"notch"/g, "") && b1.notes === b0.notes, "後ろのベルトを付けても仕上がり寸法と身頃の線は変わらない", b1.fin + " / " + b0.fin);
  check(/後ろのベルト（尾錠）/.test(b1.notesB) && !/ベルト/.test(b0.notesB) && b1.linesB === b0.linesB + 2 && b1.step && !b0.step && /後ろのベルト 剣先の側（裏地の布）.*後ろのベルト 尾錠の側（裏地の布）/.test(b1.cut) && /裏地の布で 1 枚/.test(b1.ja), "後ろのベルトのイメージ図・作り方メモ・裁断の一覧（後ろ身頃と同じ裏地の布）", JSON.stringify([b1.notesB, b1.linesB, b0.linesB, b1.step, b1.cut, b1.ja]));
  const cB = await cloth();
  check(!cB.err && cB.shell === cOn.shell && cB.lin >= cOn.lin, "後ろのベルトは裏地の用尺に入る（表地は変わらない）", JSON.stringify([cB.shell, cB.lin, cOn.shell, cOn.lin, cB.err]));
  await tick("vest_back_lining", 0); const b2 = await belt();
  check(!/裏地の布/.test(b2.cut + b2.ja) && /後ろのベルト 剣先の側/.test(b2.cut), "後ろ身頃を表地で裁つと、後ろのベルトも表地", b2.cut);
  await tick("vest_back_lining", 1); await tick("vest_belt", 0);
  // 裏地を切ると袖ぐりの見返し、箱ポケットを切ると口布と袋布がなくなる。とがり 0 でまっすぐな裾。後ろ身頃を裏地の布で裁つ欄は使わない
  await set("lining", 0); await set("vest_welt", 0); await set("vest_point", 0);
  const u = await tp.evaluate(() => { const c = __cad.state, spec = __cad.specHtml(), fb = c.geo.parts.find((q) => q.name === "FrontBodice"), ys = fb.stitch.filter((a) => a[0] <= 0.01).map((a) => a[1]); return { parts: c.geo.parts.map((q) => q.name).join(), err: document.getElementById("perr").textContent.trim(), spec: ["袖ぐりの見返しの肩と脇を縫って輪にし", "細い三つ折り"].map((k) => spec.includes(k)), nolin: !spec.includes("裏地を縫う"), flat: Math.max(...ys.filter((y) => y < -100)) - Math.min(...ys) }; });
  check(u.parts === "FrontBodice,BackBodice,BackFacing,FrontFacingLong,FrontArmFacing,BackArmFacing" && u.err === "" && u.spec.every(Boolean) && u.nolin && u.flat < 0.01, "ベストの裏地なし・ポケットなし・まっすぐな裾", JSON.stringify(u));
  const un = await tp.evaluate(() => { const c = __cad.state, bb = c.geo.parts.find((q) => q.name === "BackBodice"), e = document.getElementById("f-vest_back_lining"), row = e.closest("label") || e.parentElement; return { tag: bb.labels.map((l) => l.ja).join(), cut: [...document.querySelectorAll("#cutlist tr td:first-child")].map((x) => x.textContent).join(), why: (document.getElementById("un-vest_back_lining") || {}).textContent || "", dis: e.disabled }; });
  check(!/裏地の布/.test(un.tag + un.cut) && /後ろ身頃も表地/.test(un.why) && un.dis, "裏地を付けないときは後ろ身頃も表地（印なし、欄は使わない）", JSON.stringify(un));
  // 持ち出し 0 は理由つきで止まる
  await set("front_extension", 0);
  const e0 = (await tp.textContent("#perr")).trim();
  check(/ベストには前あきの持ち出しが要ります/.test(e0), "ベストの持ち出し 0 は理由を出す", e0);
  await tp.close();
}
{
  // 子どものジャケット・コート・ベスト（S-17〜S-20）: 子どもの号が選べ、見本は子どもの大きさの値で注意なしに当たる
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const tv = (id) => tp.evaluate((id) => __cad.toSend(__cad.state.values[id] || {}), id);
  const pick = async (id, size) => { await tp.click("[data-tab=pat]"); await tp.selectOption("#garment", id); await settle(tp); await tp.selectOption("#size", size); await settle(tp); };
  const style = async (name) => { await tp.click("[data-tab=pat]"); const i = await tp.evaluate((n) => __cad.STYLE_PRESETS.findIndex((x) => x[0] === n), name); await tp.click(`[data-style="${i}"]`); await settle(tp); return [await tp.textContent("#msg"), (await tp.textContent("#perr")).trim()]; };
  for (const id of ["jacket", "coat", "vest"]) {
    await pick(id, "9");
    const opts = await tp.$$eval("#size option", (o) => o.map((x) => x.value).join(","));
    check(opts === "5,7,9,11,13,15,S,M,L,XL,XXL,100,110,120,130,140,150,custom", `${id}: 婦人・紳士・子どもの号`, opts);
    const bad = [];
    for (const size of ["100", "110", "120", "130", "140", "150"]) { await pick(id, size); const e = (await tp.textContent("#perr")).trim(); if (e || !(await tp.evaluate(() => __cad.state.draftOk))) bad.push(`${size}: ${e}`); }
    check(bad.length === 0, `${id}: 子どもの 6 号が注意なしで製図できる`, bad.join(" / "));
    check(await tp.evaluate((id) => __cad.figHeight(id), id) === 1500, `${id}: 子どもの体つきのイメージ`);
  }
  // 大人の号では見本は今までどおり（肩パッド 1 cm・ポケット 13 × 14 cm・ベンツ 18 cm）
  await pick("jacket", "9");
  let [m, e] = await style("テーラードジャケット"), v = await tv("jacket");
  check(m.startsWith("テーラードジャケットにしました") && !/子どもの号/.test(m) && !e && v.shoulder_pad === 10 && v.pocket_width === 130 && v.pocket_depth === 140 && v.back_vent === 180 && v.sleeve_vent === 90, "大人の号のテーラードジャケットは今までどおり", JSON.stringify(v));
  // 子ども 100: 肩パッドなし、ポケット 9 × 9 cm、ベンツ 10 cm、袖口のあき 6 cm、ラペル 5.5 cm、丈 17.5 cm
  await pick("jacket", "100");
  [m, e] = await style("テーラードジャケット"); v = await tv("jacket");
  check(/子どもの号に合わせて/.test(m) && !e && v.shoulder_pad === 0 && v.pocket_width === 90 && v.pocket_depth === 90 && v.back_vent === 100 && v.sleeve_vent === 60 && v.lapel_width === 55 && v.below_waist === 175 && v.lapel_buttons === 2 && v.two_piece_sleeve === 1 && v.lining === 1, "子ども 100 のテーラードジャケット（子どもの大きさの値）", JSON.stringify(v) + e);
  const memo = await tp.evaluate(() => __cad.specHtml());
  check(/子ども服の安全: ボタンなどの小さな部品/.test(memo) && /ひもやコードは付けない/.test(memo) && !/NaN|undefined|Infinity/.test(memo.replace(/<svg[\s\S]*?<\/svg>/g, "")), "子どもの号の作り方メモに安全のひとこと");
  await tp.click("#grade"); await settle(tp);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`).join(" "));
  check(gr === "100:ok 110:ok 120:ok 130:ok 140:ok 150:ok", "子どものテーラードジャケットのグレーディング（6 号が同じ形の組み立て）", gr);
  await tp.click("#grade"); await settle(tp);
  await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
  check(await tp.evaluate(() => { const k = __cad.state.marker; return !!k && !k.error && k.length > 300 && k.length < 1500 && !!k.lining && !k.lining.error && !!k.fusible && !k.fusible.error; }), "子ども 100 のジャケットの用尺（表地・裏地・芯）", JSON.stringify(await tp.evaluate(() => { const k = __cad.state.marker; return k && [k.error, k.length]; })));
  // ダブルのジャケット（S-21）: 100 でも当たる。持ち出し 4 cm・外の列は前端から 1.5 cm・ボタンは 6.5 cm おき・見返しとラペルの幅は号の値
  [m, e] = await style("ダブルのジャケット"); v = await tv("jacket");
  const dbShape = () => tp.evaluate(() => { const d = __cad.state.draft, fr = d.pieces.find((q) => q.name === "FrontBodice"), nt = fr.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][1] === q.pts[1][1]), x = fr.paths.find((q) => q.role === "Stitch").pts[0][0], off = -x - __cad.dbLen(20, __cad.state.values.jacket.shoulder_width), ys = nt.filter((q) => Math.abs(q.pts[0][0] + off + 2) < 1e-6 && Math.abs(q.pts[1][0] + off - 10) < 1e-6).map((q) => q.pts[0][1]).sort((a, b) => b - a), cb = d.pieces.find((q) => q.name === "TailoredUnderCollar").paths.find((q) => q.role === "Stitch").pts; return { x, off, rows: ys.length, pitch: ys[0] - ys[1], inner: nt.filter((q) => Math.abs(q.pts[0][0] - off + 5) < 1e-6).length, collar: cb[0][1] - cb[1][1], warn: d.warnings.length, un: (document.querySelector("#un-front_extension") || {}).textContent || "" }; });
  let ds = await dbShape();
  check(m.startsWith("ダブルのジャケットにしました") && /子どもの号に合わせて/.test(m) && !e && v.double_breasted === 1 && v.facing_width === 55 && v.lapel_width === 55 && v.shoulder_pad === 0, "子ども 100 のダブルのジャケットが当たる（見返し 5.5 cm・ラペルの幅は号の値）", m + JSON.stringify(v) + e);
  check(ds.x === -40 && ds.off === 25 && ds.rows === 2 && ds.inner === 2 && ds.pitch === 65 && ds.collar === 46 && ds.warn === 0 && /持ち出しは 4 cm に決まります/.test(ds.un), "子ども 100 のダブル: 持ち出し 4 cm・列は前中心の左右 2.5 cm・ボタン 6.5 cm おき・衿の幅 1.8 + 2.8 cm", JSON.stringify(ds));
  const memoDb = await tp.evaluate(() => __cad.specHtml());
  check(memoDb.includes("ウエストをまん中に 6.5 cm おき") && memoDb.includes("外の列（前端から 1.5 cm の横線の印）") && !/NaN|undefined|Infinity/.test(memoDb.replace(/<svg[\s\S]*?<\/svg>/g, "")), "子ども 100 のダブルの作り方メモ（ボタンの間隔と列の位置は子どもの値）");
  const silDb = await tp.evaluate(() => { const a = __cad.silhouette("jacket", __cad.toSend(__cad.state.values.jacket)); return { note: a.notes.join(), bad: /NaN/.test(a.garm.join() + a.line.join()) }; });
  check(silDb.note.includes("ダブルの前合わせ（ボタン 2 列 × 2 段）") && !silDb.bad, "子ども 100 のダブルのイメージ図", silDb.note);
  await tp.click("#grade"); await settle(tp);
  const grDb = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`).join(" "));
  await tp.click("#grade"); await settle(tp);
  check(grDb === "100:ok 110:ok 120:ok 130:ok 140:ok 150:ok", "子ども 100 のダブルのジャケットのグレーディング（6 号が同じ形の組み立て）", grDb);
  // 子どもの 6 号とも、app.js の式（lapelPitch・dbLen）と製図（wasm）が同じ値
  const mirror = [];
  for (const size of ["100", "110", "120", "130", "140", "150"]) {
    await pick("jacket", size); [m, e] = await style("ダブルのジャケット"); ds = await dbShape();
    const want = await tp.evaluate(() => { const x = __cad.state.values.jacket; return [__cad.dbExt(x.shoulder_width), __cad.lapelPitch(x.back_length), 55, x.facing_width]; });
    if (!m.startsWith("ダブルのジャケットにしました") || e || ds.warn || ds.x !== -want[0] || ds.pitch !== want[1] || ds.rows !== 2 || ds.inner !== 2 || want[2] !== want[3] || want[0] > 55) mirror.push(`${size}: ${e || m.slice(0, 30)} ${JSON.stringify(ds)} ${want}`);
  }
  check(mirror.length === 0, "子どもの 6 号のダブルのジャケット: 持ち出しとボタンの間隔が app.js の式と製図で同じ・注意なし", mirror.join(" / "));
  check(await tp.evaluate(() => __cad.dbExt(370) === 60 && __cad.dbExt(380) === 60 && __cad.dbLen(20, undefined) === 20 && __cad.dbExt(NaN) === 60 && __cad.dbExt(undefined) === 60 && __cad.dbLen(20, 470) === 20 && __cad.lapelPitch(380) === 100 && __cad.lapelPitch(undefined) === 100 && __cad.lapelPitch(450) === 100 && __cad.dbExt(260) === 40 && __cad.dbExt(360) === 55 && __cad.dbLen(20, 260) === 15 && __cad.lapelPitch(250) === 65 && __cad.lapelPitch(0) === 65), "大人の肩幅・背丈（と値がないとき）は 6 cm・2 cm・10 cm のまま");
  // 子ども 100 のコート（既定は 3 つボタン）: ボタンは 6.5 cm おきで、折り返り止まりはウエストの 8 cm 上（10 cm おきでは 11.5 cm 上で、ラペルが短かった）
  await pick("coat", "100");
  const c100 = await tp.evaluate(() => { const d = __cad.state.draft, fr = d.pieces.find((q) => q.name === "FrontBodice"), ys = fr.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][0] === -2 && q.pts[1][0] === 10).map((q) => q.pts[0][1]).sort((a, b) => b - a), roll = fr.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][1] !== q.pts[1][1] && Math.hypot(q.pts[0][0] - q.pts[1][0], q.pts[0][1] - q.pts[1][1]) > 60)[0]; return { ys: ys.map((y) => y - ys[1]), brk: roll ? roll.pts[0][1] - ys[1] : null, len: roll ? Math.hypot(roll.pts[0][0] - roll.pts[1][0], roll.pts[0][1] - roll.pts[1][1]) : 0, warn: d.warnings.length }; });
  check(c100.ys.join() === "65,0,-65" && c100.brk === 80 && c100.len > 150 && c100.warn === 0 && (await tp.textContent("#perr")).trim() === "", "子ども 100 のコート: ボタン 6.5 cm おき・折り返り止まりはウエストの 8 cm 上", JSON.stringify(c100));
  // チェスターコート 150: ひざ上の丈、ベンツと肩パッドなし
  await pick("coat", "150");
  [m, e] = await style("チェスターコート"); v = await tv("coat");
  check(/ひもは付けません/.test(m) && !e && v.below_waist === 455 && v.back_vent === 0 && v.shoulder_pad === 0 && v.pocket_width === 125 && v.pocket_depth === 145 && v.sleeve_vent === 60 && v.chest_welt === 1, "子ども 150 のチェスターコート", JSON.stringify(v) + e);
  // スーツのベスト 120: ボタン 4 個・丈は号の値。後ろのベルトを付けると安全の目安の注意
  await pick("vest", "120");
  [m, e] = await style("スーツのベスト"); v = await tv("vest");
  check(/子どもの号に合わせて/.test(m) && !e && v.buttons === 4 && v.below_waist === 75 && v.vest_point === 30 && v.bust_ease === 130 && !v.vest_belt, "子ども 120 のスーツのベスト", JSON.stringify(v) + e);
  await tp.evaluate(() => { const el = document.getElementById("f-vest_belt"); el.checked = true; el.dispatchEvent(new Event("input", { bubbles: true })); }); await settle(tp);
  e = (await tp.textContent("#perr")).trim();
  check(/後ろのベルト（尾錠）は付けないのが目安/.test(e) && await tp.evaluate(() => __cad.state.draftOk), "子どものベストの後ろのベルトは注意を出す（製図はできる）", e);
  await pick("vest", "9");
  await tp.evaluate(() => { const el = document.getElementById("f-vest_belt"); el.checked = true; el.dispatchEvent(new Event("input", { bubbles: true })); }); await settle(tp);
  check((await tp.textContent("#perr")).trim() === "", "大人の号のベストの後ろのベルトは注意なし", await tp.textContent("#perr"));
  check(terrs.length === 0, "子どものジャケット・コート・ベスト: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // サロペットスカート（R-01〜R-19）: ギャザースカートに胸当て・肩ひも。後ろゴム（あきなし）か、後ろ当て + 左脇あき。交差・ポケットを選べる
  // （製図は欄の change・input の中で同期に終わるので、待ちは短くてよい。全体の時間を延ばさない）
  const tp = await b.newPage(); await tp.goto(page_url); await tp.waitForSelector("rect[data-h]");
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "salopette"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "salopette"), v = __cad.toSend(c.values.salopette || {}), h = __cad.figHeight("salopette");
    const s = __cad.silhouette("salopette", v, h), sb = __cad.silhouette("salopette", v, h, true), fin = __cad.finishedSizes("salopette", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    return { names: g.fields.map((x) => x.name), rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["裾回り", "ウエストの開き", "ウエスト", "胸当ての幅（上）", "胸当ての幅（下）", "胸当ての高さ", "後ろ当ての高さ", "肩ひもの長さ", "肩ひもの幅"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, holes: c.geo.parts.filter((q) => (q.labels || []).some((l) => l.en === "BUTTONHOLE" || l.en === "BUTTON")).map((q) => q.name).join(), chk: __cad.checks(c.geo, "salopette").map((x) => `${x[0]}=${(+x[1]).toFixed(2)}`).join() };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const r = await look();
  check(r.names.join() === "waist,length,back_length,waist_ease,gather,seam_allowance,hem_allowance,belt_width,bib_width,bib_height,strap_width,strap_cross,bib_pocket,back_bib,seam_pocket" && r.rows === "wwwwwwkkkkkk" && [r.v.gather, r.v.length, r.v.back_length, r.v.bib_width, r.v.bib_height, r.v.strap_width, r.v.strap_cross, r.v.bib_pocket, r.v.back_bib, r.v.seam_pocket].join() === "2,600,380,230,230,30,1,0,0,0" && r.perr === "", "サロペットスカートの欄と既定（婦人と子どもの号、ギャザー 2 倍・交差）", JSON.stringify([r.names, r.rows, r.v, r.perr]));
  check(r.parts === "FrontTier1:1:,BackTier1:1:,SalopetteFrontBelt:2:1,SalopetteBackBelt:1:,Bib:2:,Strap:2:" && r.holes === "Bib,Strap", "サロペットスカートのパーツ（前のベルト・胸当て・肩ひもは 2 枚、芯は前のベルトの 1 枚、ボタンとボタン穴の印）", r.parts + " " + r.holes);
  check(r.notes === "丈 60.0 cm,裾まわり 130 cm,胸当て,肩ひも（後ろで交差・ボタン 2 個）" && r.notesB === "後ろ姿,丈 60.0 cm,裾まわり 130 cm,後ろはゴムのウエスト,肩ひも（後ろで交差・ボタン 2 個）" && r.shapes.join() === "4,3,3,1", "サロペットスカートのイメージ図（胸当て・肩ひも、後ろは交差とゴム）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "裾回り,ウエストの開き,胸当ての幅（上）,胸当ての幅（下）,胸当ての高さ,肩ひもの長さ,肩ひもの幅" && r.f.join() === "1300,975,NaN,230,270,230,NaN,666,30" && r.ease === "", "サロペットスカートの仕上がり寸法", JSON.stringify([r.fin, r.f, r.ease]));
  check(/ウエストの開きは 97\.5 cm（前のベルト 32\.5 cm \+ 後ろのベルト 65\.0 cm。あきなしで、はいて着る）、後ろのゴムは 28\.8 cm/.test(r.fit) && /肩ひもは 66\.6 cm（内側のボタンで合い、外側のボタンで 3 cm 長くなる）、ボタンは直径 1\.8 cm くらいを 4 個/.test(r.fit), "サロペットスカートの合わせ込みの文", r.fit);
  check(["肩ひもを作る", "上の両角にボタン穴（縦）を作る", "前のベルトの表と裏の間に、上の辺の印に合わせて胸当ての下の辺を挟み", "後ろのベルトにゴムを通し", "後ろで交差させ", "肩ひもの先のボタンの印 2 か所にボタンを付ける"].every((k) => r.spec.includes(k)) && !/ポケット|後ろ当て|ファスナー|左脇|子ども服の安全/.test(r.spec) && !r.bad, "サロペットスカートの縫う順番（後ろゴム・交差）");
  check(r.chk === "ウエストのギャザー分量=2.00", "サロペットスカートの縫い合わせのチェック", r.chk);
  // まっすぐの肩ひも + 胸当てのポケット + 脇ポケット
  await flag("strap_cross", 0); await flag("bib_pocket", 1); await flag("seam_pocket", 1);
  const z = await look();
  check(z.parts === "FrontTier1:1:,BackTier1:1:,SalopetteFrontBelt:2:1,SalopetteBackBelt:1:,Bib:2:,BibPocket:1:,Strap:2:,SeamPocketBag:4:" && z.perr === "" && z.f[7] === 621, "まっすぐの肩ひも（62.1 cm）・胸当てのポケット・脇ポケット（袋布 4 枚）", z.parts + " " + z.perr + " " + z.f);
  check(/胸当てのポケット/.test(z.notes) && /肩ひも（まっすぐ・ボタン 2 個）/.test(z.notesB) && /脇ポケット/.test(z.notes) && z.shapes.join() === "4,4,3,1" && ["胸当てのポケットの口を折り返し", "脇ポケットの袋布"].every((k) => z.spec.includes(k)) && !z.spec.includes("後ろで交差") && !z.bad, "イメージ図と縫う順番（まっすぐ・ポケット）", z.notes + " / " + z.shapes);
  // 後ろ当て: 一周のベルト（左脇あき）・後ろ当て、肩ひもは後ろ当ての高さだけ短い。脇ポケットは右脇だけ
  await flag("back_bib", 1);
  const y = await look();
  check(y.parts === "FrontTier1:1:,BackTier1:1:,SalopetteBelt:2:1,Bib:2:,BibPocket:1:,BackBib:2:,SideOpeningFacing:1:1,SideOpeningUnderlap:1:1,Strap:2:,SeamPocketBagOne:2:" && y.perr === "" && y.f[7] === 621 - 115 && y.f[2] === 650 && y.f[6] === 115 && y.ease === "", "後ろ当て（一周のベルト・後ろ当て 2 枚、肩ひもは 11.5 cm 短い、右脇だけの袋布）", y.parts + " " + y.perr + " " + y.f + " " + y.ease);
  check(/ウエストベルトは 65\.0 cm（持ち出し 3 cm 別、左脇あき）/.test(y.fit) && !/ゴム/.test(y.fit) && /後ろ当て・左脇あき（ボタン）/.test(y.notesB) && y.shapes[2] === 4 && ["後ろ当ても表と裏を中表に合わせ", "左脇はあき止まり", "ベルトの持ち出し（後ろの左の端）にボタン"].every((k) => y.spec.includes(k)) && !/ゴム/.test(y.spec) && !y.bad, "後ろ当ての合わせ込みの文・イメージ図・縫う順番（ゴムなし）", y.fit + " / " + y.notesB);
  // 左脇あきの見返しと持ち出し（R-18・R-19）: あきは 18 cm（9 号）。パーツの名前・あき止まりの印・合わせ込みの文・仕上がり寸法・縫う順番
  const so = await tp.evaluate(() => { const c = __cad.state, by = (n) => c.geo.parts.find((q) => q.name === n), fin = __cad.finishedSizes("salopette", c.geo, __cad.toSend(c.values.salopette)); return { ja: ["SideOpeningFacing", "SideOpeningUnderlap"].map((n) => by(n).ja), end: ["FrontTier1", "BackTier1"].map((n) => by(n).labels.map((l) => l.ja).join("/")), open: Math.round((fin.find((q) => q.label === "左脇のあき") || {}).finished), fit: c.draft.fit.side_opening }; });
  check(so.ja.join() === "脇あきの見返し,脇あきの持ち出し" && so.end.join() === "前スカート/あき止まり,後ろスカート/あき止まり" && so.open === 180 && so.fit === 180, "左脇あきの見返し・持ち出し（芯 1 枚ずつ）とあき止まりの印（あき 18 cm）", JSON.stringify(so));
  check(/左脇のあきはウエストの縫い目から 18\.0 cm（あき止まりの印まで。前の端に見返し、後ろの端に持ち出しを付ける）/.test(y.fit) && ["ウエストの縫い目から 18.0 cm 下", "脇あきの見返しと持ち出しの裏に接着芯を貼る", "持ち出しを折り山の印で外表に二つ折りにし", "スナップを 1 組付ける"].every((k) => y.spec.includes(k)) && !y.spec.includes("12 cm くらい"), "左脇あきの合わせ込みの文と縫う順番（見返し・持ち出し）", y.fit);
  await flag("back_bib", 0); await flag("strap_cross", 1); await flag("bib_pocket", 0); await flag("seam_pocket", 0);
  const so0 = await look();
  check(!/SideOpening/.test(so0.parts) && !/左脇のあき/.test(so0.fin) && !/脇あきの見返し|脇あきの持ち出し/.test(so0.spec.join ? so0.spec.join() : so0.spec), "後ろゴムでは、脇あきの見返し・持ち出しを作らない", so0.parts);
  // 二つ折りの 150 cm 幅: 婦人 15 号は前後のスカートが 76 cm（縫い代込み）で使える幅 74 cm を超えるので、輪で裁つ（R-17）。
  // 13 号は入るが、輪のほうが用尺が短い（2 層で 2.1 m、輪で 1.3 m）ので輪で裁つ（M-08）。文は理由ごとに変える
  for (const [size, wide] of [["15", true], ["13", false]]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", "150"); await tp.check("#folded"); await tp.click("#mkrun"); await settle(tp);
    const mk = await tp.evaluate(() => { const m = __cad.state.marker || {}; return { err: m.error || "", auto: (m.auto_fold || []).join(), short: (m.fold_shorter || []).join(), two: m.two_layer_meters, spare: (m.spare || []).join(), fold: (m.placed || []).filter((q) => q.fold).map((q) => q.name).sort().join(), meters: m.meters, text: document.getElementById("mkres").textContent }; });
    const wideText = /前スカート・後ろスカートは 1 枚が使える幅（74\.0 cm）より広いので、型紙を中心で半分に折り、中心の線を折り山に合わせて輪で裁ちます/.test(mk.text);
    const shortText = /前スカート・後ろスカートは、2 層で置くより用尺が短い（2 層では 2\.1 m）ので、型紙を中心で半分に折り、中心の線を折り山に合わせて輪で裁ちます/.test(mk.text);
    check(mk.err === "" && mk.auto === "FrontTier1,BackTier1" && mk.fold === "BackTier1,FrontTier1" && !/Tier/.test(mk.spare) && mk.meters === 1.3 && mk.short === (wide ? "" : "FrontTier1,BackTier1") && (wide ? mk.two === undefined : mk.two === 2.1) && wideText === wide && shortText === !wide, `二つ折りの 150 cm 幅（${size} 号）: 前後のスカートを輪で裁つ（${wide ? "幅が広くて入らない" : "入るが輪のほうが短い"}、文で伝える）`, JSON.stringify(mk));
    await tp.uncheck("#folded"); await tp.click("#mkrun"); await settle(tp);
    const op = await tp.evaluate(() => { const m = __cad.state.marker || {}; return { auto: (m.auto_fold || []).join(), fold: (m.placed || []).filter((q) => q.fold).length, text: document.getElementById("mkres").textContent }; });
    check(op.auto === "" && op.fold === 0 && !/輪で裁ちます/.test(op.text), `広げて並べる（${size} 号）: 輪にしない`, JSON.stringify(op).slice(0, 200));
    await tp.click("[data-tab=pat]"); await settle(tp);
  }
  // ギャザースカート（9 号、二つ折りの 150 cm 幅）: 用尺は 2 層と同じ 1.3 m。同じなら輪（余分の 1 枚を裁たない、M-08）
  {
    await tp.selectOption("#garment", "gather"); await settle(tp);
    await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", "150"); await tp.check("#folded"); await tp.click("#mkrun"); await settle(tp);
    const mk = await tp.evaluate(() => { const m = __cad.state.marker || {}; return { err: m.error || "", short: (m.fold_shorter || []).join(), two: m.two_layer_meters, meters: m.meters, spare: (m.spare || []).join(), text: document.getElementById("mkres").textContent }; });
    check(mk.err === "" && mk.short === "FrontTier1,BackTier1" && mk.two === mk.meters && !/Tier/.test(mk.spare) && /前スカート・後ろスカートは、2 層で置くより布の無駄が少ない（用尺は同じ、余分の 1 枚を裁たない）ので、型紙を中心で半分に折り/.test(mk.text), "ギャザースカートの二つ折り: 用尺が同じなら輪で裁つ（文で伝える）", JSON.stringify(mk).slice(0, 400));
    await tp.uncheck("#folded"); await tp.click("[data-tab=pat]"); await tp.selectOption("#garment", "salopette"); await settle(tp);
  }
  await tp.selectOption("#size", "9"); await settle(tp);
  // 子どもの号: 丈・背丈・胸当て・肩ひもの幅は号の値。作り方メモに安全のひとこと
  await tp.selectOption("#size", "100"); await settle(tp);
  const k = await look();
  check([k.v.waist, k.v.length, k.v.back_length, k.v.bib_width, k.v.bib_height, k.v.strap_width].join() === "480,300,250,145,150,25" && k.perr === "" && k.f.join() === "980,735,NaN,145,185,150,NaN,463,25" && /ボタンは直径 1\.5 cm/.test(k.fit), "子どもの号の値（100: 丈 30 cm・胸当て 14.5 × 15 cm・肩ひも 2.5 cm 幅）", JSON.stringify([k.v, k.f, k.perr]));
  check(k.spec.includes("子ども服の安全: ボタンは、取れて口に入れないようにしっかり付ける") && k.spec.includes("垂れ下がる端やひも・コード・リボンは付けない") && !k.bad, "子どもの号の作り方メモ（安全のひとこと）");
  // 完成形「サロペットスカート」: 胸当てのポケット + 脇ポケット。号の値（胸当ての幅など）は残る
  const pi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "サロペットスカート"));
  check(pi >= 0 && await tp.evaluate(() => [...document.querySelectorAll("#styles .btn")].filter((e) => e.textContent === "サロペットスカート").length === 1), "完成形「サロペットスカート」のボタン", pi);
  for (const [size, bw, len] of [["5", 215, 600], ["9", 230, 600], ["15", 260, 600], ["100", 145, 300], ["150", 205, 455]]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${pi}"]`); await settle(tp);
    const q = await look();
    check(q.perr === "" && q.parts === "FrontTier1:1:,BackTier1:1:,SalopetteFrontBelt:2:1,SalopetteBackBelt:1:,Bib:2:,BibPocket:1:,Strap:2:,SeamPocketBag:4:" && q.v.bib_pocket === 1 && q.v.seam_pocket === 1 && q.v.back_bib === 0 && q.v.strap_cross === 1 && q.v.bib_width === bw && q.v.length === len && !q.bad, `完成形「サロペットスカート」（${size}）: ポケットつき・後ろゴム・交差、胸当ての幅と丈は号の値`, JSON.stringify([q.perr, q.parts, q.v]));
  }
  // 範囲の外はエラーの文（cm）。ギャザー分量が少ないと「はきにくい」の注意
  await tp.selectOption("#size", "9"); await settle(tp);
  await tp.fill("#f-bib_height", "30"); await tp.dispatchEvent("#f-bib_height", "input"); await settle(tp);
  check(/背丈の 3\/4（28\.5 cm）まで/.test(await tp.textContent("#perr")), "胸当ての高さの範囲の文", await tp.textContent("#perr"));
  await tp.fill("#f-bib_height", "23"); await tp.dispatchEvent("#f-bib_height", "input"); await settle(tp);
  await tp.fill("#f-gather", "1.5"); await tp.dispatchEvent("#f-gather", "input"); await settle(tp);
  check(/はきにくいかもしれません/.test(await tp.textContent("#perr")), "ギャザー分量が少ないと、はきにくいの注意", await tp.textContent("#perr"));
  check(terrs.length === 0, "サロペットスカート: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // ジョガーパンツ（G-01〜G-17）: ニットのゴムのウエスト・裾のリブ・細くなる脚。リブのベルト・ひも（大人だけ）・脇ポケット（縫い目か斜めの口）・後ろポケットを選べる
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "jogger"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "jogger"), v = __cad.toSend(c.values.jogger || {}), h = __cad.figHeight("jogger");
    const s = __cad.silhouette("jogger", v, h), sb = __cad.silhouette("jogger", v, h, true), fin = __cad.finishedSizes("jogger", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n"), cord = document.getElementById("f-waist_cord");
    return { names: g.fields.map((x) => x.name), rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["ヒップ", "わたり（片脚）", "裾回り（片脚）", "裾のリブ（片脚）", "ウエストベルト", "脇丈"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, eyelet: c.geo.parts.some((q) => (q.labels || []).some((l) => l.en === "EYELET")), cordOff: cord.disabled, cordWhy: (document.getElementById("un-waist_cord") || {}).textContent || "", chk: __cad.checks(c.geo, "jogger").map((x) => x[0]).join() };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const r = await look();
  check(r.names.join() === "waist,hip,hip_depth,crotch_depth,length,hem_width,hip_ease,crotch_ease,seam_allowance,belt_width,no_rib,hem_rib,leg_ratio,waist_rib,waist_cord,side_pocket,seam_pocket,back_pocket" && r.rows === "wwwwwwmmmmmkkkkkk" && [r.v.hip_ease, r.v.length, r.v.hem_width, r.v.belt_width, r.v.hem_rib, r.v.leg_ratio, r.v.waist_rib, r.v.waist_cord, r.v.seam_pocket, r.v.side_pocket, r.v.back_pocket].join() === "40,920,300,40,60,0.8,0,0,0,0,0" && r.perr === "", "ジョガーパンツの欄と既定（婦人・紳士・子どもの号、ひもなし）", JSON.stringify([r.names, r.rows, r.perr]));
  check(r.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,AnkleRib:2:", "ジョガーパンツのパーツ（ウエストベルトは脇ではぐ前・後ろ 1 枚ずつ・裾のリブ 2 枚、芯なし）", r.parts);
  check(/^ゴムのウエスト,裾はリブ,丈 92\.0 cm（リブを含む）,裾のリブ（片脚）24 cm$/.test(r.notes) && /^後ろ姿,ゴムのウエスト/.test(r.notesB) && r.lines.join() === "5,5", "ジョガーパンツのイメージ図（ゴムのウエスト・ベルトの脇の縫い目・リブの線）", r.notes + " / " + r.lines);
  check(r.fin === "ヒップ,わたり（片脚）,裾回り（片脚）,裾のリブ（片脚）,ウエストベルト,脇丈" && r.f.join() === "950,581,300,240,940,934" && r.ease === "ヒップ:normal", "ジョガーパンツの仕上がり寸法（脇丈はリブを含む）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/ウエストの開きは 94\.1 cm、ウエストベルトは前 47\.5 cm・後ろ 46\.5 cm（脇ではぐ 2 枚）、ゴムは 57\.6 cm（重ね 2 cm 別）です。裾のリブは片脚 24\.0 cm/.test(r.fit) && !/ひも|リブ。伸ばして付ける/.test(r.fit), "ジョガーパンツの合わせ込みの文", r.fit);
  check(["ニット用の針", "裾のリブを中表に輪にして縫い", "前と後ろのウエストベルトを中表に合わせ、両脇を縫って輪にする", "通し口からゴムを通し"].every((k) => r.spec.includes(k)) && !/ひも|ポケット|ダーツ|前あき|裾を始末する/.test(r.spec) && !r.bad, "ジョガーパンツの縫う順番（リブ・ゴム通しのベルト）");
  check(r.chk === "前後の脇線の差（パンツ）,前後の股下線の差", "ジョガーパンツの縫い合わせのチェック", r.chk);
  // リブのベルト + ひも（大人）+ 脇ポケット
  await flag("waist_rib", 1); await flag("waist_cord", 1); await flag("seam_pocket", 1);
  const z = await look();
  check(z.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,AnkleRib:2:,SeamPocketBag:4:" && z.perr === "" && z.eyelet, "リブのベルト・ひも・脇ポケット（袋布 4 枚、ひもの穴の印）", z.parts + " " + z.perr);
  check(z.f[4] === 752 && z.f[0] === 950 && /ウエストベルトは前 38\.0 cm・後ろ 37\.2 cm（脇ではぐ 2 枚）（リブ。伸ばして付ける）/.test(z.fit) && /ウエストのひもは 114\.0 cm くらい/.test(z.fit), "リブのベルトは開き × 0.8。ひもの長さが出る", JSON.stringify(z.f) + z.fit);
  check(/ゴムのウエスト（リブ）/.test(z.notes) && /ウエストのひも/.test(z.notes) && /脇ポケット/.test(z.notes) && z.lines.join() === "9,5", "イメージ図（リブのベルト・ひも・脇ポケット）", z.notes + " / " + z.lines);
  check(["ハトメを打つか", "脇ポケットを作る", "リブを伸ばしながらウエストに縫い付ける", "ひもを片方の穴から通して"].every((k) => z.spec.includes(k)) && !z.spec.includes("子ども服の安全") && !z.bad, "ひも・脇ポケットの縫う順番");
  // 斜めの口の脇ポケット・後ろポケット（G-15・G-16）: パンツと同じ作り。縫い目の脇ポケットとは同時に使えない
  await flag("side_pocket", 1);
  const x2 = await look();
  check(/脇ポケット（縫い目）と脇ポケット（斜めの口）は同時に使えません/.test(x2.perr), "縫い目の脇ポケットと斜めの脇ポケットは同時に使えない", x2.perr);
  await flag("seam_pocket", 0); await flag("back_pocket", 1);
  const y = await look();
  check(y.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,AnkleRib:2:,PocketBag:4:,SidePocketFacing:2:,BackPocket:2:" && y.perr === "" && y.eyelet && !y.bad, "斜めの脇ポケット（袋布 4 枚・向こう布 2 枚）と後ろポケット（2 枚）", y.parts + " " + y.perr);
  check(/斜めの脇ポケット/.test(y.notes) && /後ろポケット/.test(y.notes) && /後ろポケット/.test(y.notesB) && /斜めの脇ポケット/.test(y.notesB) && y.lines.join() === "9,7", "イメージ図（前に斜めの口、後ろに後ろポケット）", y.notes + " / " + y.notesB + " / " + y.lines);
  check(["後ろポケットの口の折り代の裏に伸び止めテープ", "斜めの脇ポケットを作る"].every((q) => y.spec.includes(q)) && !y.spec.includes("脇ポケットを作る（袋布を前後の脇の合印の間に付け") && y.fin === "ヒップ,わたり（片脚）,裾回り（片脚）,裾のリブ（片脚）,ウエストベルト,脇丈" && Math.abs(y.f[5] - z.f[5]) <= 6 && y.f[4] === 752, "斜めの脇ポケット・後ろポケットの縫う順番と仕上がり寸法（脇丈は後ろの脇線）", JSON.stringify([y.fin, y.f, z.f]));
  check(y.chk === "前後の股下線の差", "斜めの脇ポケットのときの縫い合わせのチェック（脇線の差は見ない）", y.chk);
  await tp.selectOption("#size", "100"); await settle(tp);
  const y1 = await look();
  check(y1.perr === "" && y1.parts === y.parts && !y1.eyelet && !y1.bad && /後ろポケット/.test(y1.notesB), "子どもの号（100）でも斜めの脇ポケットと後ろポケットを作れる（小さく）", y1.parts + " " + y1.perr);
  await tp.selectOption("#size", "9"); await settle(tp);
  await flag("side_pocket", 0); await flag("back_pocket", 0); await flag("seam_pocket", 1);
  // 子どもの号: ひもは付けない（欄は読むだけ、製図には送らない、穴の印なし、作り方メモに安全のひとこと）
  await tp.selectOption("#size", "120"); await settle(tp);
  const k = await look();
  check(k.cordOff && /JIS L 4129/.test(k.cordWhy) && k.v.waist_cord === 0 && !k.eyelet && k.perr === "" && !/ひも/.test(k.notes) && !/ウエストのひもは/.test(k.fit), "子どもの号ではウエストのひもを付けない（欄は使えない・印なし・注意なし）", JSON.stringify([k.cordOff, k.cordWhy, k.v.waist_cord, k.eyelet, k.perr]));
  check(k.spec.includes("子ども服の安全: ウエストや裾に、外へ出るひもやコードは付けない") && !k.spec.includes("ハトメ") && !k.bad, "子どもの号の作り方メモ（ひもなし・安全のひとこと）");
  check(k.v.hem_rib === 40 && k.v.belt_width === 30 && k.v.length === 680 && k.v.hem_width === 235 && k.f[0] === 710 && k.f[3] === 188 && k.ease === "ヒップ:normal", "子どもの号の値（リブ 4 cm・ベルト 3 cm、丈と裾は号の値）", JSON.stringify([k.v, k.f, k.ease]));
  // 大人の号に戻すと、ひもが戻る
  await tp.selectOption("#size", "L"); await settle(tp);
  const m = await look();
  check(!m.cordOff && m.v.waist_cord === 1 && m.eyelet && m.perr === "" && m.f[0] === 1020 && m.v.length === 990 && m.v.hem_width === 360, "紳士の号ではひもを付けられる（丈 99 cm・裾 36 cm）", JSON.stringify([m.cordOff, m.v.waist_cord, m.eyelet, m.perr, m.f]));
  // 完成形「ジョガーパンツ」はアイテム「ジョガーパンツ（ニット）」。織物のパンツの作りは「裾ゴムのパンツ」
  const ps = await tp.evaluate(() => ["ジョガーパンツ", "裾ゴムのパンツ"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }));
  check(ps.map((x) => x[1]).join() === "jogger,pants" && await tp.evaluate(() => [...document.querySelectorAll("#styles .btn")].filter((e) => e.textContent === "ジョガーパンツ").length === 1), "完成形「ジョガーパンツ」はアイテム「ジョガーパンツ（ニット）」（織物の作りは「裾ゴムのパンツ」）", JSON.stringify(ps));
  for (const size of ["9", "M", "100", "150"]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${ps[0][0]}"]`); await settle(tp);
    const q = await look();
    check(q.perr === "" && q.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,AnkleRib:2:,SeamPocketBag:4:" && q.v.seam_pocket === 1 && q.v.side_pocket === 0 && q.v.back_pocket === 0 && q.v.waist_cord === 0 && q.v.waist_rib === 0 && !q.eyelet && !q.bad, `完成形「ジョガーパンツ」（${size}）: 脇ポケットつき・ひもなし`, JSON.stringify([q.perr, q.parts, q.v]));
  }
  // 裾のリブなし（G-18〜G-22）: 完成形「スウェットパンツ」「スウェットのショートパンツ」。裾のリブはなく、裾は 3 cm の折り返し。リブの欄は使えない
  const sw = await tp.evaluate(() => ["スウェットパンツ", "スウェットのショートパンツ"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1], !!__cad.KID_STYLE[n]]; }));
  check(sw.every((x) => x[0] >= 0 && x[1] === "jogger" && x[2]), "完成形「スウェットパンツ」「スウェットのショートパンツ」はアイテム「ジョガーパンツ（ニット）」（子どもの号の差し替えあり）", JSON.stringify(sw));
  const ribState = () => tp.evaluate(() => ({ off: ["hem_rib", "leg_ratio"].map((k) => document.getElementById("f-" + k).readOnly), why: (document.getElementById("un-hem_rib") || {}).textContent || "", raw: __cad.state.values.jogger, tog: (__cad.SHAPE_TOGGLES.find((x) => x[0] === "no_rib") || [])[1], unused: __cad.state.geo.parts.filter((q) => q.name === "FrontPants" || q.name === "BackPants").map((q) => Math.round(Math.min(...q.cut.map((a) => a[1])))) }));
  // 紳士のスウェットパンツの裾の一周は号で変わる（G-24: 表の裾幅 − 2 cm。S 40〜XXL 48 cm）。婦人は 40 cm のまま
  const want = { "9": [[920, 400], [450, 600]], "15": [[920, 400], [450, 600]], "S": [[950, 400], [450, 600]], "M": [[970, 420], [450, 600]], "L": [[990, 440], [450, 600]], "XL": [[1000, 460], [450, 600]], "XXL": [[1010, 480], [450, 600]], "100": [[540, 270], [252, 390]], "150": [[890, 395], [410, 575]] };
  // 裾のリブなしの欄の名前（G-23）: 丈と裾の一周の欄に「リブ」を出さない。リブありに戻すと元の名前
  const labs = () => tp.evaluate(() => ["length", "hem_width", "hem_rib", "leg_ratio"].map((k) => document.getElementById("f-" + k).closest("label").querySelector("span").textContent));
  const lab0 = await labs();
  for (const size of Object.keys(want)) for (const [j, short] of [[0, false], [1, true]]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${sw[j][0]}"]`); await settle(tp);
    const q = await look(), u = await ribState(), nm = short ? "スウェットのショートパンツ" : "スウェットパンツ";
    check(q.perr === "" && q.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,SeamPocketBag:4:" && q.v.no_rib === 1 && q.v.seam_pocket === 1 && q.v.waist_cord === 0 && !q.eyelet && !q.bad && [q.v.length, q.v.hem_width].join() === want[size][j].join(), `完成形「${nm}」（${size}）: 裾のリブなし・脇ポケットつき・注意なし（丈と裾の一周）`, JSON.stringify([q.perr, q.parts, q.v]));
    check(u.off.join() === "true,true" && /裾のリブを付けないので使いません/.test(u.why) && u.unused.join() === "-30,-30", `「${nm}」（${size}）: リブの欄は使えない。裁ち線は裾の 3 cm 下`, JSON.stringify(u));
    const lb = await labs();
    check(lb[0] === "パンツ丈（仕上がり。裾は折り返し）" && lb[1] === "裾の一周（仕上がり）" && !/リブ/.test(lb[0] + lb[1]) && lb[2] === lab0[2] && lb[3] === lab0[3], `「${nm}」（${size}）: 丈と裾の一周の欄の名前に「リブ」を出さない`, lb.join(" / "));
    check(q.fin === "ヒップ,わたり（片脚）,裾回り（片脚）,ウエストベルト,脇丈" && q.f[2] === q.v.hem_width && Math.abs(q.f[5] - (q.v.length + 14)) <= 12 && q.ease === "ヒップ:normal", `「${nm}」（${size}）: 仕上がり寸法（裾のリブの行なし。裾回りは裾の一周、脇丈は丈のまま）`, JSON.stringify([q.fin, q.f, q.ease]));
    check(new RegExp(`^ゴムのウエスト,裾は折り返し（リブなし）,脇ポケット,丈 ${(q.v.length / 10).toFixed(1)} cm,裾まわり（片脚）${(q.v.hem_width / 10).toFixed(0)} cm$`).test(q.notes) && /^後ろ姿,ゴムのウエスト,裾は折り返し（リブなし）/.test(q.notesB) && q.lines.join() === "7,5", `「${nm}」（${size}）: イメージ図（まっすぐな脚・裾の折り返しの線）`, q.notes + " / " + q.lines);
    check(/裾は 3 cm 折り返して縫う（リブなし）。/.test(q.fit) && !/裾のリブは片脚/.test(q.fit) && q.spec.includes("裾を折り代の線（3 cm）で 1 回折り") && !q.spec.includes("裾のリブを中表") && q.spec.includes("前と後ろのウエストベルトを中表に合わせ") && q.chk === "前後の脇線の差（パンツ）,前後の股下線の差", `「${nm}」（${size}）: 合わせ込みの文・縫う順番（裾は折り返し）・縫い合わせのチェック`, q.fit + " / " + q.chk);
  }
  const ust = await ribState();
  check(ust.tog.join() === "FrontPants,BackPants,AnkleRib", "裾のリブなしで形が変わるパーツ（SHAPE_TOGGLES）", JSON.stringify(ust.tog));
  // 自分で丈を短く: 股下 5 cm から（パンツと同じ）。リブありに戻すと、今までどおり断る
  await tp.selectOption("#size", "9"); await settle(tp);
  await tp.click(`[data-style="${sw[1][0]}"]`); await settle(tp);
  await tp.fill("#f-length", "32.5"); await tp.dispatchEvent("#f-length", "input"); await settle(tp);
  const s5 = await look();
  await tp.fill("#f-length", "32.4"); await tp.dispatchEvent("#f-length", "input"); await settle(tp);
  const s4 = await tp.textContent("#perr");
  check(s5.parts.startsWith("FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,SeamPocketBag") && !s5.bad && /股下 5 cm から/.test(s4), "裾のリブなしの丈は股下 5 cm から（パンツと同じ決まり）", s5.perr + " / " + s4);
  await tp.fill("#f-length", "45"); await tp.dispatchEvent("#f-length", "input"); await settle(tp);
  const sheetJa = () => tp.evaluate(() => { const g = __cad.state.meta.garments.find((x) => x.id === "jogger"), v = __cad.state.values.jogger; return ["length", "hem_width"].map((k) => __cad.fieldJa(g, g.fields.find((f) => f.name === k), v)).join(); });
  const sj1 = await sheetJa();
  await flag("no_rib", 0);
  const lab1 = await labs(), sj0 = await sheetJa();
  check(lab0.join() === "パンツ丈（裾のリブを含む）,裾の一周（リブを付ける線）,裾のリブの幅（仕上がり）,裾のリブの長さ ÷ 裾の一周（倍）" && lab1.join() === lab0.join() && sj1 === "パンツ丈（仕上がり。裾は折り返し）,裾の一周（仕上がり）" && sj0 === "パンツ丈（裾のリブを含む）,裾の一周（リブを付ける線）", "リブありに戻すと欄の名前も戻る（仕様書の表も同じ名前）", lab0.join() + " / " + lab1.join() + " / " + sj1);
  const back0 = await ribState();
  check(/20〜50 cm/.test(await tp.textContent("#perr")) && back0.off.join() === "false,false", "リブありに戻すと、裾の一周 60 cm は今までどおり断る（リブの欄は使える）", await tp.textContent("#perr"));
  // 完成形「ジョガーパンツ」に戻すと、裾のリブが戻る（前の完成形の値は残らない）
  await tp.click(`[data-style="${ps[0][0]}"]`); await settle(tp);
  const jb = await look();
  check(jb.perr === "" && jb.parts === "FrontPants:2:,BackPants:2:,JoggerWaistFront:1:,JoggerWaistBack:1:,AnkleRib:2:,SeamPocketBag:4:" && jb.v.no_rib === 0 && jb.v.hem_width === 300 && jb.v.length === 920 && jb.f.join() === "950,581,300,240,940,934", "完成形「ジョガーパンツ」に戻すと裾のリブ・丈・裾の一周が戻る", JSON.stringify([jb.perr, jb.parts, jb.v, jb.f]));
  // 範囲の外はエラーの文（cm）
  await tp.fill("#f-hem_width", "60"); await tp.dispatchEvent("#f-hem_width", "input"); await settle(tp);
  check(/20〜50 cm/.test(await tp.textContent("#perr")), "裾の一周の範囲の文", await tp.textContent("#perr"));
  check(terrs.length === 0, "ジョガーパンツ: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // パーカー（H-01〜H-16）: フード・前のポケット・裾と袖口のリブ。前あきのファスナー・3 枚はぎ・ひも（大人だけ）を選べる
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  await tp.selectOption("#garment", "hoodie"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "hoodie"), v = __cad.toSend(c.values.hoodie || {}), h = __cad.figHeight("hoodie");
    const s = __cad.silhouette("hoodie", v, h), sb = __cad.silhouette("hoodie", v, h, true), fin = __cad.finishedSizes("hoodie", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n"), cord = document.getElementById("f-hood_cord");
    return { names: g.fields.map((x) => x.name), rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "着丈", "袖丈", "裾のリブ", "袖口のリブ", "前あきのファスナー"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, eyelet: c.geo.parts.some((q) => (q.labels || []).some((l) => l.en === "EYELET")), cordOff: cord.disabled, cordWhy: (document.getElementById("un-hood_cord") || {}).textContent || "" };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const num = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "input"); await settle(tp); };
  const r = await look();
  check(r.names.length === 27 && r.names.includes("hoodie_raglan") && r.v.hoodie_raglan === 0 && r.names.includes("shoulder_drop") && r.v.shoulder_drop === 0 && !["raglan", "hood", "tank", "rib_width", "rib_ratio"].some((k) => r.names.includes(k)) && r.rows === "wwwwwwmmmmmkkkkkk" && [r.v.bust_ease, r.v.below_waist, r.v.sleeve_length, r.v.hem_rib, r.v.cuff_rib, r.v.hem_ratio, r.v.cuff_ratio, r.v.hood_gusset, r.v.front_zip, r.v.kangaroo, r.v.hood_cord].join() === "160,250,600,60,60,0.85,0.8,0,0,1,0" && r.perr === "", "パーカーの欄と既定（婦人・紳士・子どもの号、ひもなし）", JSON.stringify([r.names, r.rows, r.perr]));
  check(r.parts === "FrontTee:1:,BackTee:1:,TeeSleeve:2:,Hood:2:,KangarooPocket:1:,HemRib:2:,CuffRib:2:", "パーカーのパーツ（フード 2 枚・ポケット・裾のリブは脇ではぐ前・後ろの 2 枚・袖口のリブ 2 枚）", r.parts);
  check(/フード,裾と袖口はリブ,前のポケット/.test(r.notes) && !/ファスナー|ひも/.test(r.notes) && /フード/.test(r.notesB) && r.lines.join() === "5,3", "パーカーのイメージ図（フード・リブの線・ポケット）", r.notes + " / " + r.lines);
  check(r.fin === "バスト,裾回り,裾のリブ,着丈,袖幅,袖丈,袖口のリブ" && r.f.slice(0, 5).join() === "990,630,600,856,192" && r.ease === "バスト:normal", "パーカーの仕上がり寸法（着丈と袖丈はリブを含む）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/フードの付け線は衿ぐり（51\.1 cm）に合わせました。裾のリブは合わせて 85\.6 cm（脇ではぐ前・後ろの 2 枚。身頃の裾 100\.\d cm/.test(r.fit) && !/ファスナー|ひも/.test(r.fit), "パーカーの合わせ込みの文", r.fit);
  check(["袖口のリブを中表に輪にして縫い", "裾のリブ 2 枚（前・後ろ）を中表に重ねて両端を縫い", "はぎ目を両脇に、まん中の印を前中心と後ろ中心に", "フード 2 枚を中表に重ね", "前中心で左右の前の端を突き合わせて縫う", "下の辺は前身頃の裾に仮止めする"].every((k) => r.spec.includes(k)) && !/ファスナー|ひも|折り代の線で折り、ツインニードル/.test(r.spec) && !r.bad, "パーカーの縫う順番（リブ・フード・ポケット）");
  // 前あきのファスナー + 3 枚はぎ + ひも（大人）
  await flag("front_zip", 1); await num("hood_gusset", 8); await flag("hood_cord", 1);
  const z = await look();
  check(z.parts === "FrontHoodie:2:,BackTee:1:,TeeSleeve:2:,Hood:2:,HoodGusset:1:,KangarooHalf:2:,HemRibBack:1:,HemRibFront:2:,CuffRib:2:" && z.perr === "" && z.eyelet, "前あきのファスナー・3 枚はぎ・ひも（前身頃とポケットは左右 2 枚、まち 1 枚、ひもの穴の印）", z.parts + " " + z.perr);
  check(z.f[0] === 990 && z.f[1] === 630 && z.f[3] === 856 && /裾のリブは合わせて 85\.6 cm（脇ではぐ後ろ 1 枚・前 2 枚。/.test(z.fit) && z.f[5] === 536 && /オープンファスナーは 53\.6 cm/.test(z.fit) && /フードのひもは 114\.0 cm くらい/.test(z.fit), "前あきでも胸回りと着丈は同じ。ファスナーとひもの長さが出る", JSON.stringify(z.f) + z.fit);
  check(/フード（3 枚はぎ）/.test(z.notes) && /前あきのファスナー/.test(z.notes) && /フードのひも/.test(z.notes) && z.lines[0] === 6, "イメージ図（3 枚はぎ・ファスナー・ひも）", z.notes);
  check(["裾のリブは、後ろ 1 枚の両端に前 2 枚を", "輪にしないで外表に二つ折りにし、両端を左右の前中心に", "フードの脇（左右）とまちを", "オープンファスナー（裾のリブの下から衿ぐりまで", "ハトメを打つか", "ひもを片方の穴から通して"].every((k) => z.spec.includes(k)) && !z.spec.includes("子ども服の安全") && !z.bad, "前あきの縫う順番（まち・ファスナー・ひも）");
  // 子どもの号: ひもは付けない（欄は読むだけ、製図には送らない、穴の印なし、作り方メモに安全のひとこと）
  await tp.selectOption("#size", "120"); await settle(tp);
  const k = await look();
  check(k.cordOff && /JIS L 4129/.test(k.cordWhy) && k.v.hood_cord === 0 && !k.eyelet && k.perr === "" && !/ひも/.test(k.notes) && !/フードのひもは/.test(k.fit), "子どもの号ではフードのひもを付けない（欄は使えない・印なし・注意なし）", JSON.stringify([k.cordOff, k.cordWhy, k.v.hood_cord, k.eyelet, k.perr]));
  check(k.spec.includes("子ども服の安全: フードや首まわりにひもは付けない") && k.spec.includes("ファスナーの引き手に長い飾りやひもを付けない") && !k.spec.includes("ハトメ") && !k.bad, "子どもの号の作り方メモ（ひもなし・安全のひとこと）");
  check(k.v.hem_rib === 40 && k.v.sleeve_length === 410 && k.f[1] === 490 && k.f[2] === 410 && k.ease === "バスト:normal", "子どもの号の値（リブ 4 cm、着丈・袖丈は号の値）", JSON.stringify([k.v.hem_rib, k.v.sleeve_length, k.f, k.ease]));
  // 大人の号に戻すと、ひもが戻る
  await tp.selectOption("#size", "L"); await settle(tp);
  const m = await look();
  check(!m.cordOff && m.v.hood_cord === 1 && m.eyelet && m.perr === "" && m.f[0] === 1120, "紳士の号ではひもを付けられる", JSON.stringify([m.cordOff, m.v.hood_cord, m.eyelet, m.perr, m.f]));
  // 完成形「パーカー」「ジップパーカー」と、T シャツの作りの「ラグランパーカー」
  const ps = await tp.evaluate(() => ["パーカー", "ジップパーカー", "ラグランパーカー"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }));
  check(ps.map((x) => x[1]).join() === "hoodie,hoodie,tee" && await tp.evaluate(() => [...document.querySelectorAll("#styles .btn")].filter((e) => e.textContent === "パーカー").length === 1), "完成形「パーカー」はアイテム「パーカー」（T シャツの作りは「ラグランパーカー」）", JSON.stringify(ps));
  const bad = [];
  for (const [size, want] of [["9", "FrontTee,BackTee,TeeSleeve,Hood,KangarooPocket,HemRib,CuffRib"], ["XXL", ""], ["100", ""], ["150", ""]]) {
    for (const [name, i] of [["パーカー", ps[0][0]], ["ジップパーカー", ps[1][0]]]) {
      await tp.selectOption("#garment", "hoodie"); await settle(tp);
      await tp.selectOption("#size", size); await settle(tp);
      await tp.click(`[data-style="${i}"]`); await settle(tp);
      const msg = await tp.textContent("#msg"), e = (await tp.textContent("#perr")).trim(), q = await look();
      const zip = name === "ジップパーカー", kid = size === "100" || size === "150";
      if (!msg.startsWith(`${name}にしました`) || e || q.eyelet || q.v.hood_cord !== 0 || q.parts.includes("FrontHoodie") !== zip || q.parts.includes("HoodGusset") !== zip || (zip && q.v.hood_gusset !== (kid ? 60 : 80)) || q.bad || (want && !zip && q.parts.replace(/:\d:/g, "") !== want)) bad.push(`${size} ${name}: ${e || msg.slice(0, 40)} ${q.parts}`);
    }
  }
  check(bad.length === 0, "完成形「パーカー」「ジップパーカー」（婦人・紳士・子どもの号、ひもなし）", bad.join(" / "));
  await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
  check(await tp.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && m.length > 600 && m.length < 2500; }), "パーカーの用尺", JSON.stringify(await tp.evaluate(() => { const m = __cad.state.marker; return m && [m.error, m.length]; })));
  await tp.click("[data-tab=pat]");
  // グレーディング（子どもの 6 号が同じ組み立てで重なる）
  await tp.click("#grade"); await settle(tp);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E" : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), "パーカーのグレーディング（子どもの 6 号）", gr.join(" "));
  await tp.click("#grade"); await settle(tp);
  // 範囲の外は理由つきで止まる（まちの幅、リブを含む丈）
  await tp.selectOption("#size", "9"); await settle(tp);
  await num("hood_gusset", 3);
  const e1 = (await tp.textContent("#perr")).trim();
  await num("hood_gusset", 0); await num("below_waist", 12);
  const e2 = (await tp.textContent("#perr")).trim();
  check(/フードのまちの幅は 6〜10 cm（0 で 2 枚はぎ）/.test(e1) && /裾のリブ 6\.0 cm を含む）は 16\.0〜56\.0 cm/.test(e2), "パーカーの範囲の外は理由を出す", e1 + " / " + e2);
  // 落とした肩（H-17〜H-19・T-14〜T-18）: 0 は今までと同じ。入れると袖山が低く・袖幅が広く・袖が短くなる。身幅が足りないときは落とせる量を言う
  await num("below_waist", 25);
  const sleeveOf = () => tp.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values.hoodie || {}), fin = __cad.finishedSizes("hoodie", c.geo, v), f = (l) => (fin.find((q) => q.label === l) || {}), s = __cad.silhouette("hoodie", v, __cad.figHeight("hoodie")); return { w: f("袖幅").finished, l: f("袖丈").finished, note: f("袖丈").note || "", cap: c.draft.fit.cap_height, ah: c.draft.fit.armhole_front + c.draft.fit.armhole_back, geo: JSON.stringify(c.geo.parts.map((q) => [q.name, q.stitch, q.cut, q.notch])), v, notes: s.notes.join(), lines: s.line.length, perr: document.getElementById("perr").textContent.trim(), ok: c.draftOk }; });
  const d0 = await sleeveOf();
  await num("shoulder_drop", 6);
  const d6 = await sleeveOf();
  await num("shoulder_drop", 4);
  const d4 = await sleeveOf();
  await num("shoulder_drop", 0);
  const d00 = await sleeveOf();
  check(/肩を落とす量が身幅に比べて大きすぎます（今のバストとゆとりでは 4\.9 cm まで/.test(d6.perr) && !d6.ok, "落とした肩: 身幅が足りないときは落とせる量を言う", d6.perr);
  check(d4.perr === "" && d4.ok && d4.cap < d0.cap - 30 && d4.w > d0.w + 5 && Math.abs(d0.l - d4.l - 40) < 1.5 && /肩を落とした 4 cm の分/.test(d4.note) && /落とした肩 4 cm/.test(d4.notes) && d4.lines === d0.lines + 2 && !/落とした肩/.test(d0.notes), "落とした肩 4 cm: 袖山が低く・袖幅が広く・袖は 4 cm 短い（姿の絵に袖付けの線）", JSON.stringify([d4.perr, d0.cap, d4.cap, d0.w, d4.w, d0.l, d4.l, d4.note, d4.notes, d0.lines, d4.lines]));
  check(d00.geo === d0.geo && d00.perr === "", "落とした肩を 0 に戻すと元の型紙と同じ");
  const bi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "ビッグシルエットのパーカー"));
  const bigBad = [];
  for (const size of ["5", "9", "15", "S", "XXL", "100", "120", "150"]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${bi}"]`); await settle(tp);
    const msg = await tp.textContent("#msg"), q = await sleeveOf(), kid = /^1\d\d$/.test(size), l = await look();
    // 比べる相手: 同じ値で、肩だけ落とさない製図
    const plain = await tp.evaluate((v) => { const wOf = (d) => { const xs = d.pieces.find((x) => x.name === "TeeSleeve").paths.filter((x) => /^stitch$/i.test(x.role)).flatMap((x) => x.pts.map((a) => a[0])); return Math.max(...xs) - Math.min(...xs); }; const d = __cad.call({ op: "draft", garment: "hoodie", values: { ...v, shoulder_drop: 0 } }); return { cap: d.fit.cap_height, w: wOf(d), w1: wOf(__cad.state.draft), l: v.sleeve_length }; }, q.v);
    if (!msg.startsWith("ビッグシルエットのパーカーにしました") || q.perr || !q.ok || q.v.shoulder_drop !== (kid ? 20 : 60) || (kid && q.v.armhole_drop !== 0) || q.v.bust_ease !== (kid ? 200 : 280) || q.v.hood_cord !== 0 || l.eyelet || l.bad || !(q.cap < plain.cap - 0.8 * q.v.shoulder_drop) || !(plain.w1 > plain.w + 15) || Math.abs(plain.l - q.l - q.v.shoulder_drop) > 1.5 || l.parts.replace(/:\d:/g, "") !== "FrontTee,BackTee,TeeSleeve,Hood,KangarooPocket,HemRib,CuffRib" || (kid && !/子どもの号に合わせて/.test(msg))) bigBad.push(`${size}: ${q.perr || msg.slice(0, 30)} ${JSON.stringify([q.v.shoulder_drop, q.v.bust_ease, plain.cap, q.cap, plain.w, plain.w1, plain.l, q.l])}`);
  }
  check(bi >= 0 && bigBad.length === 0, "完成形「ビッグシルエットのパーカー」（婦人・紳士・子どもの号: ゆとり 28 cm・肩 6 cm、子どもは 20 cm・2 cm）", bigBad.join(" / "));
  await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
  check(await tp.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error && m.length > 400; }), "ビッグシルエットのパーカーの用尺");
  await tp.click("[data-tab=pat]");
  // T シャツ: ラグラン袖・袖なしでは欄を使わない（理由を出し、製図には 0 を送る）。落とすときだけゆとりを 30 cm まで入れられる
  await tp.selectOption("#garment", "tee"); await settle(tp);
  await tp.selectOption("#size", "9"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const teeLook = () => tp.evaluate(() => { const c = __cad.state, el = document.getElementById("f-shoulder_drop"); return { off: el.readOnly, why: (document.getElementById("un-shoulder_drop") || {}).textContent || "", sent: __cad.toSend(c.values.tee || {}).shoulder_drop, perr: document.getElementById("perr").textContent.trim(), ok: c.draftOk, cap: c.draft && c.draft.fit.cap_height, parts: c.geo.parts.map((q) => q.name).join() }; });
  await num("bust_ease", 20);
  const t0 = await teeLook();
  await num("shoulder_drop", 5); await num("bust_ease", 20);
  const t1 = await teeLook();
  await num("bust_ease", 10);
  const t2 = await teeLook();
  await num("bust_ease", 20);
  await flag("raglan", 1);
  const t3 = await teeLook();
  await flag("raglan", 0); await flag("tank", 1);
  const t4 = await teeLook();
  await flag("tank", 0);
  const t5 = await teeLook();
  check(/バストのゆとりは −4〜15 cm/.test(t0.perr) && t1.perr === "" && t1.ok && /身幅に比べて大きすぎます/.test(t2.perr), "T シャツの落とした肩: 落とすときだけゆとり 30 cm まで、身幅が足りないと理由を出す", JSON.stringify([t0.perr, t1.perr, t2.perr]));
  check(t3.off && /ラグラン袖には肩先がない/.test(t3.why) && t3.sent === 0 && /15 cm/.test(t3.perr) && t4.off && /袖なしでは肩を落としません/.test(t4.why) && t4.sent === 0 && !t5.off && t5.sent === 50 && t5.perr === "" && t5.cap < 60, "T シャツの落とした肩: ラグラン袖・袖なしでは欄を使わない（理由つき、0 を送る）", JSON.stringify([t3, t4, t5]));
  // ---- 217: 211〜216 の残り ----
  const applyStyle = async (nm) => { await tp.click("[data-tab=pat]"); await tp.click(`[data-style="${await tp.evaluate((nm) => __cad.STYLE_PRESETS.findIndex((x) => x[0] === nm), nm)}"]`); await settle(tp); await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; })); };
  const pick = async (id, size) => { await tp.click("[data-tab=pat]"); await tp.selectOption("#garment", id); await settle(tp); await tp.selectOption("#size", size); await settle(tp); await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; })); };
  const cmOf = async (...ids) => { const o = []; for (const id of ids) o.push(await tp.inputValue("#f-" + id)); o.push((await tp.textContent("#perr")).trim()); return o.join(); };
  // 完成形を切り替えたとき、前の完成形が決めたゆとりは残さない（V-15）。自分で直したゆとりは残る
  {
    const got = [];
    await pick("hoodie", "9");
    await applyStyle("ビッグシルエットのパーカー"); got.push(await cmOf("bust_ease", "shoulder_drop"));
    await applyStyle("パーカー"); got.push(await cmOf("bust_ease", "shoulder_drop"));
    await num("bust_ease", 22); await applyStyle("ジップパーカー"); got.push(await cmOf("bust_ease", "shoulder_drop"));
    await applyStyle("ビッグシルエットのパーカー"); await applyStyle("ジップパーカー"); got.push(await cmOf("bust_ease", "shoulder_drop"));
    check(got.join(" / ") === "28,6, / 16,0, / 22,0, / 16,0,", "完成形の切り替え: ビッグシルエットのゆとり 28 cm はパーカーに残らない（自分で直した 22 cm は残る）", got.join(" / "));
    // 紳士・子どもの号は号の値（18・12 cm）、自分の寸法（胸囲を直した 9 号）は既定の 16 cm で、直した胸囲は残る
    const rows = [];
    for (const [size, big, plain] of [["M", "28,6,", "18,0,"], ["120", "20,2,", "12,0,"]]) {
      await pick("hoodie", size);
      await applyStyle("ビッグシルエットのパーカー"); const a = await cmOf("bust_ease", "shoulder_drop");
      await applyStyle("パーカー"); const z = await cmOf("bust_ease", "shoulder_drop");
      if (a !== big || z !== plain) rows.push(`${size}: ${a} → ${z}`);
    }
    await pick("hoodie", "9"); await num("bust", 85);
    const cs = await tp.inputValue("#size");
    await applyStyle("ビッグシルエットのパーカー"); const c1 = await cmOf("bust", "bust_ease");
    await applyStyle("パーカー"); const c2 = await cmOf("bust", "bust_ease");
    check(rows.length === 0 && cs === "custom" && c1 === "85,28," && c2 === "85,16,", "完成形の切り替え: 紳士・子ども・自分の寸法でも前の完成形のゆとりが残らない", JSON.stringify([rows, cs, c1, c2]));
    await pick("tee", "9");
    await applyStyle("ラグランパーカー"); const t1 = await cmOf("bust_ease");
    await applyStyle("Tシャツ"); const t2 = await cmOf("bust_ease");
    await num("bust_ease", 7); await applyStyle("ロングスリーブT"); const t3 = await cmOf("bust_ease");
    check(t1 === "12," && t2 === "4," && t3 === "7,", "完成形の切り替え: ラグランパーカーのゆとり 12 cm は T シャツに残らない", JSON.stringify([t1, t2, t3]));
  }
  // グレーディング（V-16）: 肩を落とした T シャツ・パーカー、子どもの号のベスト・パーカーで、どの号も重なる
  {
    const grades = async () => { if (!(await tp.evaluate(() => __cad.state.grade))) await tp.click("#grade"); await settle(tp); const g = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E" : g.mismatch ? "M" : "ok"}`).join(" ")); const why = await tp.evaluate(() => (document.getElementById("gwhy") || {}).textContent || ""); const tips = await tp.$$eval("#glegend span[title]", (xs) => xs.length); await tp.click("#grade"); await settle(tp); return { g, why, tips }; };
    const bad = [];
    const want = { 9: "5:ok 7:ok 9:ok 11:ok 13:ok 15:ok", M: "S:ok M:ok L:ok XL:ok XXL:ok", 120: "100:ok 110:ok 120:ok 130:ok 140:ok 150:ok" };
    for (const [id, size, style, set] of [["hoodie", "9", "ビッグシルエットのパーカー", {}], ["hoodie", "M", "ビッグシルエットのパーカー", {}], ["hoodie", "120", "ビッグシルエットのパーカー", {}], ["hoodie", "120", "ジップパーカー", {}], ["hoodie", "M", "ジップパーカー", { bust_ease: 28, shoulder_drop: 4 }], ["tee", "9", "Tシャツ", { bust_ease: 25, shoulder_drop: 4 }], ["tee", "M", "Tシャツ", { bust_ease: 25, shoulder_drop: 4 }], ["tee", "120", "Tシャツ", { bust_ease: 20, shoulder_drop: 2 }], ["vest", "120", "スーツのベスト", {}], ["vest", "120", null, { lining: 0 }]]) {
      await pick(id, size);
      if (style) await applyStyle(style);
      for (const [k, x] of Object.entries(set)) { if (k === "lining") await flag(k, x); else await num(k, x); }
      const e = (await tp.textContent("#perr")).trim(), r = await grades();
      if (e || r.g !== want[size] || r.why || r.tips) bad.push(`${id} ${size} ${style || ""} ${JSON.stringify(set)}: ${e} ${r.g} ${r.why}`);
    }
    check(bad.length === 0, "グレーディング: 肩を落とした T シャツ・パーカー、子どもの号のベスト・パーカーでどの号も重なる", bad.join(" / "));
    // 小さい号で肩を落とす量が身幅に入らないときは、その号を重ねず、理由を凡例に出す
    await pick("hoodie", "13"); await applyStyle("パーカー"); await num("shoulder_drop", 4);
    const e = (await tp.textContent("#perr")).trim(), r = await grades();
    check(e === "" && r.g === "5:E 7:ok 9:ok 11:ok 13:ok 15:ok" && /^5 号が製図できない理由: 肩を落とす量が身幅に比べて大きすぎます（今のバストとゆとりでは 3\.9 cm まで/.test(r.why) && r.tips === 1, "グレーディング: 製図できない号は理由を凡例に出す", JSON.stringify([e, r]));
  }
  // 紳士のパーカーの丈は 25 cm（H-14。身頃の裾は腰の線の 1 cm 上）: 丈を 5 mm 変えても前身頃の線と点の数が同じ
  {
    await pick("hoodie", "M"); await applyStyle("パーカー");
    const shape = () => tp.evaluate(() => __cad.state.draft.pieces[0].paths.map((q) => q.pts.length).join());
    const b0 = await tp.inputValue("#f-below_waist"), s0 = await shape();
    await num("below_waist", 25.5); const s1 = await shape(), e1 = (await tp.textContent("#perr")).trim();
    check(b0 === "25" && s0 === s1 && e1 === "", "紳士のパーカーの丈 25 cm（裾は腰の線の 1 cm 上）", JSON.stringify([b0, s0, s1, e1]));
  }
  // 箱ポケットの口布の地の目線は 2 cm 以上（W-18）: 子どもの 100〜120 は 2 cm、大人は 2.4 cm のまま
  {
    const lens = [];
    for (const size of ["100", "110", "120", "150", "9", "M"]) {
      await pick("vest", size);
      lens.push(await tp.evaluate(() => { const g = __cad.state.draft.pieces.find((q) => q.name === "VestWelt").paths.find((q) => q.role === "Grain").pts; return (g[1][1] - g[0][1]).toFixed(1); }));
    }
    check(lens.join() === "20.0,20.0,20.0,22.8,24.0,24.0", "ベストの箱ポケットの口布の地の目線は 2 cm 以上", lens.join());
  }
  await tp.close();
}
// review_sheet.py（217）: --help・知らないオプション・.xlsx でない名前を、出力のファイル名にしない
{
  // カーディガン（D-01〜D-20）: ニットの前あき。前立てのリブ（ボタン穴の印）・裾と袖口のリブ。V ネックか丸首、ポケットを選べる
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "cardigan"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "cardigan"), v = __cad.toSend(c.values.cardigan || {}), h = __cad.figHeight("cardigan");
    const s = __cad.silhouette("cardigan", v, h), sb = __cad.silhouette("cardigan", v, h, true), fin = __cad.finishedSizes("cardigan", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n"), band = c.geo.parts.find((q) => q.name === "CardiganBand");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.readOnly || e.disabled); };
    return { names: g.fields.map((x) => x.name), rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "裾回り", "裾のリブ", "着丈", "前立て", "衿ぐりの帯", "衿ぐりのリブ", "袖幅", "袖丈", "袖口のリブ"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, holes: band ? (band.notch || []).filter((n) => n.length === 2 && Math.abs(n[0][1] - n[1][1]) < 1e-6 && Math.abs(Math.abs(n[0][0] - n[1][0]) - (c.draft.fit.button_diameter + 3)) < 1e-6).length : -1, btn: band ? (band.labels || []).map((l) => l.en).join() : "", vOff: off("v_depth"), dOff: off("neck_drop"), why: ["v_depth", "neck_drop"].map((k) => (document.getElementById("un-" + k) || {}).textContent || "").join("|"), chk: __cad.checks(c.geo, "cardigan").map((x) => x[0]).join() };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const num = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "input"); await settle(tp); };
  const r = await look();
  check(r.names.join() === "bust,hip,back_length,shoulder_width,neck,bust_ease,hip_ease,seam_allowance,below_waist,cardigan_raglan,v_neck,v_depth,neck_drop,neck_widen,armhole_drop,shoulder_drop,sleeve_length,cuff_width,band_width,band_ratio,band_buttons,hem_rib,hem_ratio,cuff_rib,cuff_ratio,cardigan_pocket" && r.rows === "wwwwwwmmmmmkkkkkk" && [r.v.bust_ease, r.v.below_waist, r.v.sleeve_length, r.v.v_neck, r.v.v_depth, r.v.band_width, r.v.band_buttons, r.v.hem_rib, r.v.cardigan_pocket].join() === "100,220,580,1,220,30,5,50,0", "カーディガンの欄と既定（V ネック・前立て 3 cm・ボタン 5 個）、号は婦人・紳士・子ども", JSON.stringify(r.v));
  check(r.parts === "FrontCardigan:2:,BackTee:1:,TeeSleeve:2:,CardiganBand:2:,CardiganNeckBand:2:,HemRibBack:1:,HemRibFront:2:,CuffRib:2:" && r.perr === "", "カーディガンのパーツ（前身頃 2・前立て 2・衿ぐりの帯 2・裾のリブは後ろ 1 + 前 2、芯なし）", r.parts + " " + r.perr);
  check(/^着丈（首の横から）61\.0 cm,胸まわりのゆとり 10\.0 cm,袖丈 58\.0 cm,V ネック（首の横から 22 cm）,前立て 3 cm・ボタン 5 個,裾と袖口はリブ$/.test(r.notes) && /^後ろ姿,.*V ネック（首の横から 22 cm）/.test(r.notesB) && r.lines.join() === "10,3", "カーディガンのイメージ図（V ネック・前立て・ボタン 5 個・リブの線）", r.notes + " / " + r.lines);
  check(r.fin === "バスト,裾回り,裾のリブ,着丈,前立て,衿ぐりの帯,袖幅,袖丈,袖口のリブ" && r.f.filter((x) => !Number.isNaN(x)).join() === "930,956,835,600,395,311,395,580,176" && r.ease === "バスト:100:normal", "カーディガンの仕上がり寸法（バストはボタンを掛けた 1 周 = 胸囲 + 10 cm、着丈と袖丈はリブを含む）", r.fin + " " + r.f + " " + r.ease);
  check(/前立ては 1 枚 39\.5 cm（裾のリブの下から V あき止まりまで。伸ばさずに付ける）、衿ぐりの帯は 1 枚 31\.1 cm（V あき止まりと後ろ中心ではぐ 2 枚。/.test(r.fit) && /裾のリブは合わせて 83\.5 cm（脇ではぐ後ろ 1 枚・前 2 枚。身頃の裾 92\.8 cm/.test(r.fit) && /ボタンは 5 個（9\.0 cm おき。直径 1\.5 cm くらい）/.test(r.fit), "カーディガンの合わせの文（前立て・リブ・ボタン）", r.fit);
  check(r.holes === 5 && r.btn === "FRONT BAND,BUTTON" && r.dOff && !r.vOff && /V ネックでは使いません/.test(r.why), "前立てにボタン穴の印 5 つ。V ネックでは「前の衿ぐりを下げる量」は使わない欄", JSON.stringify([r.holes, r.btn, r.dOff, r.vOff, r.why]));
  check(["ニット用の針", "裾のリブは、後ろ 1 枚の両端に前 2 枚を", "衿ぐりの帯 2 枚を、後ろ中心の端どうしで", "前立て（左右）の V あき止まりの端を中表に縫い合わせて 1 本に", "衿ぐりの帯の側へ倒す", "はぎ目を V あき止まりと後ろ中心に合わせ", "V の線は少しだけ、後ろの衿ぐりは伸ばしながら", "婦人は着る人の右の前立て"].every((k) => r.spec.includes(k)) && !/フード|ファスナー|ダーツ|子ども服の安全|ポケット/.test(r.spec) && !r.bad && r.chk === "", "カーディガンの作り方メモ（V ネック・婦人）", r.spec.slice(-300));
  // 丸首 + ポケット + ボタン 7 個
  await flag("v_neck", 0); await flag("cardigan_pocket", 1); await num("band_buttons", 7);
  const z = await look();
  check(z.parts === "FrontCardigan:2:,BackTee:1:,TeeSleeve:2:,CardiganPocket:2:,CardiganBand:2:,CardiganNeckRib:1:,HemRibBack:1:,HemRibFront:2:,CuffRib:2:" && z.perr === "" && z.holes === 7, "丸首・ポケット・ボタン 7 個（衿ぐりのリブ 1 枚・ポケット 2 枚、ボタン穴の印 7 つ）", z.parts + " " + z.perr + " " + z.holes);
  check(z.fin === "バスト,裾回り,裾のリブ,着丈,前立て,衿ぐりのリブ,袖幅,袖丈,袖口のリブ" && z.f.filter((x) => !Number.isNaN(x)).join() === "930,956,835,600,547,405,395,580,176" && /前立ては 1 枚 54\.7 cm（裾のリブの下から衿ぐりのリブの上まで/.test(z.fit) && /衿ぐりのリブは 40\.5 cm（衿ぐり 47\.7 cm/.test(z.fit) && /ボタンは 7 個（8\.5 cm おき/.test(z.fit), "丸首の仕上がり寸法と合わせの文（前立てはまっすぐ、衿ぐりのリブ = 衿ぐり × 0.85）", z.f + " " + z.fit);
  check(z.vOff && !z.dOff && /丸首なので使いません/.test(z.why) && /丸首（衿ぐりのリブ）,前立て 3 cm・ボタン 7 個,裾と袖口はリブ,ポケット（左右）$/.test(z.notes) && z.lines.join() === "14,3", "丸首では「V あき止まりの深さ」は使わない欄。イメージ図（丸首・ボタン 7 個・ポケット）", JSON.stringify([z.vOff, z.dOff, z.why, z.notes, z.lines]));
  check(["ポケット（左右）の口は裏に伸び止めテープ", "衿ぐりのリブを外表に二つ折りにし", "上の端を衿ぐりのリブの上に"].every((k) => z.spec.includes(k)) && !z.spec.includes("後ろ中心の端どうし") && !z.bad, "丸首・ポケットの作り方メモ", z.spec.slice(-300));
  // 号: 紳士と子ども
  const sized = {};
  for (const size of ["L", "100", "150"]) { await tp.selectOption("#size", size); await settle(tp); sized[size] = await look(); }
  check(Object.values(sized).every((q) => q.perr === "" && !q.bad && q.holes === 7) && sized.L.f[0] === 1080 && sized.L.ease === "バスト:140:normal" && sized.L.v.below_waist === 240 && sized.L.spec.includes("紳士は着る人の左の前立て") && !sized.L.spec.includes("子ども服の安全"), "紳士の号（ゆとり 14 cm・丈 24 cm、ボタン穴は左の前立て）", JSON.stringify([sized.L.perr, sized.L.f, sized.L.ease]));
  check([sized["100"].v.band_width, sized["100"].v.hem_rib, sized["100"].v.cuff_rib, sized["100"].v.neck_widen, sized["100"].v.sleeve_length].join() === "25,40,40,0,330" && sized["100"].f[0] === 620 && sized["150"].v.sleeve_length === 495 && ["100", "150"].every((k) => sized[k].spec.includes("子ども服の安全: ボタンは、取れて口に入れないようにしっかり付ける") && sized[k].spec.includes("女の子は着る人の右、男の子は左")), "子どもの号（前立て 2.5 cm・リブ 4 cm、作り方メモにボタンの安全のひとこと）", JSON.stringify(sized["100"].v));
  // 完成形
  const ps = await tp.evaluate(() => ["カーディガン", "丸首のカーディガン"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }));
  const styled = [];
  for (const size of ["9", "XXL", "100", "150"]) for (const k of [0, 1]) {
    await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${ps[k][0]}"]`); await settle(tp);
    const q = await look(); styled.push([size, k, q]);
  }
  check(ps.map((x) => x[1]).join() === "cardigan,cardigan" && ps.every((x) => x[0] >= 0), "完成形「カーディガン」「丸首のカーディガン」はアイテム「カーディガン（ニット）」", JSON.stringify(ps));
  for (const [size, k, q] of styled) {
    const want = k === 0 ? [1, 5, 1] : [0, 7, 0];
    check(q.perr === "" && !q.bad && [q.v.v_neck, q.v.band_buttons, q.v.cardigan_pocket].join() === want.join() && q.holes === want[1] && q.parts.includes("CardiganPocket") === (k === 0) && q.parts.includes("CardiganNeckRib") === (k === 1) && q.parts.includes("CardiganNeckBand:2:") === (k === 0), `完成形「${k === 0 ? "カーディガン" : "丸首のカーディガン"}」（${size}）: 注意なしで作れる`, q.perr + " " + q.parts);
  }
  // V あき止まりの深さは号の値（婦人 22 cm、紳士・子どもは背丈 × 0.58）。丸首では使わないので既定を送る
  check(styled.filter((x) => x[1] === 0).map((x) => x[2].v.v_depth).join() === "220,280,145,205" && styled.filter((x) => x[1] === 1).every((x) => x[2].v.v_depth === 220), "V あき止まりの深さは号の値（9 号 22・XXL 28・100 14.5・150 20.5 cm）", styled.map((x) => x[2].v.v_depth).join());
  // 範囲の外はエラーの文（cm）
  await num("band_width", 6);
  check(/前立ての幅は 2〜5 cm/.test(await tp.textContent("#perr")), "前立ての幅の範囲の文", await tp.textContent("#perr"));
  // 222（D-19・H-20）: どの号・完成形も、110 cm 幅・150 cm 幅（一方向）・二つ折りの 150 cm 幅に入る
  // （紳士の V ネックの前立てと、パーカーの裾のリブ 1 本は、二つ折りに入らなかった）
  {
    const names = ["カーディガン", "丸首のカーディガン", "パーカー", "ジップパーカー", "ビッグシルエットのパーカー"];
    const idx = await tp.evaluate((ns) => ns.map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }), names);
    const nofit = []; let n = 0;
    for (let k = 0; k < names.length; k++) for (const size of ["9", "15", "S", "XL", "XXL", "100", "150"]) {
      await tp.selectOption("#garment", idx[k][1]); await settle(tp);
      await tp.selectOption("#size", size); await settle(tp);
      await tp.click(`[data-style="${idx[k][0]}"]`); await settle(tp);
      const res = await tp.evaluate(() => {
        const c = __cad.state, parts = c.geo.parts.map(({ name, stitch, cut, darts, grain, notch, labels }) => ({ name, stitch, cut, darts, grain, notch, labels }));
        const long = c.geo.parts.filter((q) => /Rib|Band/.test(q.name)).map((q) => Math.max(...q.cut.map((a) => a[0])) - Math.min(...q.cut.map((a) => a[0])));
        return { perr: document.getElementById("perr").textContent.trim(), long: Math.max(...long), mk: [[1100, false, false], [1500, true, false], [1500, true, true]].map(([fabric_width, one_way, folded]) => { const r = __cad.call({ op: "marker", parts, fabric_width, one_way, folded }); return r.ok ? "" : `${fabric_width}${folded ? "二つ折り" : ""}: ${r.reason}`; }).filter(Boolean) };
      });
      n++;
      if (res.perr || res.mk.length || !(res.long <= 740)) nofit.push(`${names[k]} ${size}: ${res.perr} ${res.mk.join("、")} ${res.long}`);
    }
    check(idx.every((x) => x[0] >= 0) && n === 35 && nofit.length === 0, "カーディガンとパーカーの完成形 × 号: 110 cm 幅・150 cm 幅（一方向）・二つ折りの 150 cm 幅に入る（リブと前立ては 74 cm まで）", nofit.join(" / "));
    // 画面の用尺: 紳士 XXL のカーディガン（V ネック）を二つ折りの 150 cm 幅で
    await tp.selectOption("#garment", "cardigan"); await settle(tp);
    await tp.selectOption("#size", "XXL"); await settle(tp);
    await tp.click(`[data-style="${idx[0][0]}"]`); await settle(tp);
    await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", "150"); await tp.check("#folded"); await tp.click("#mkrun"); await settle(tp);
    const mx = await tp.evaluate(() => { const m = __cad.state.marker; return m && [m.error || "", m.folded, m.usable, m.length]; });
    check(mx && mx[0] === "" && mx[1] === true && mx[2] === 740 && mx[3] > 1000 && mx[3] < 2500, "紳士 XXL のカーディガンが二つ折りの 150 cm 幅に入る（前立ては V あき止まりではぐ）", JSON.stringify(mx));
    // M-07: とても長い丈で 110 cm 幅に入らないときは、入らないパーツの名前と長さを言う
    await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
    await tp.selectOption("#size", "9"); await settle(tp);
    await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
    await flag("v_neck", 0); await flag("cardigan_pocket", 0);
    await num("band_buttons", 10); await num("hem_rib", 10); await num("band_width", 5); await num("back_length", 52); await num("below_waist", 60);
    const long = await tp.evaluate(() => { const c = __cad.state, q = c.geo.parts.find((x) => x.name === "CardiganBand"); return [document.getElementById("perr").textContent.trim(), c.values.cardigan.below_waist, Math.max(...q.cut.map((a) => a[0])) - Math.min(...q.cut.map((a) => a[0]))]; });
    await tp.click("[data-tab=mark]"); await tp.click("#mkrun"); await settle(tp);
    const t110 = (await tp.textContent("#mkres")).trim();
    await tp.check("#folded"); await tp.selectOption("#fw", "150"); await tp.click("#mkrun"); await settle(tp);
    const tfold = (await tp.textContent("#mkres")).trim();
    await tp.uncheck("#folded"); await tp.click("#mkrun"); await settle(tp);
    const ok150 = await tp.evaluate(() => { const m = __cad.state.marker; return !!m && !m.error; });
    check(long[1] === 600 && long[2] > 1080 && t110 === `前立てが使える幅 108 cm に入りません（前立ては、生地幅の向きに ${(long[2] / 10).toFixed(1)} cm あります。縫い代込み）。生地幅を広くするか、丈・身幅を小さくしてください。` && tfold === `前立てが使える幅 74 cm に入りません（前立ては、生地幅の向きに ${(long[2] / 10).toFixed(1)} cm あります。縫い代込み）。二つ折りをやめるか、生地幅を広くしてください。` && ok150, "とても長い丈: 用尺の文が、入らないパーツの名前と長さを言う（110 cm 幅・二つ折り。広げた 150 cm 幅には入る）", JSON.stringify([long, t110, tfold, ok150]));
    await tp.click("[data-tab=pat]");
  }
  check(terrs.length === 0, "カーディガン: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // トレーナー（Q-01〜Q-14）: ニットのラグラン袖。衿ぐり・裾・袖口のリブ。ラグラン線の長さは身頃と袖で同じ。切るとふつうの袖
  const tp = await b.newPage(); await tp.goto(page_url); await tp.waitForTimeout(1500);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "sweat"); await tp.waitForTimeout(600);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "sweat"), v = __cad.toSend(c.values.sweat || {}), h = __cad.figHeight("sweat");
    const s = __cad.silhouette("sweat", v, h), sb = __cad.silhouette("sweat", v, h, true), fin = __cad.finishedSizes("sweat", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n"), fit = c.draft.fit;
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.readOnly || e.disabled); };
    return { names: g.fields.map((x) => x.name), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), sleeve: (c.geo.parts.find((q) => q.name === "TeeSleeve") || {}).ja, notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "裾回り", "裾のリブ", "着丈", "衿ぐりのリブ", "袖幅", "袖丈", "裄丈", "袖口のリブ"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, rag: fit.raglan_front == null ? null : [fit.raglan_front - fit.raglan_sleeve_front, fit.raglan_back - fit.raglan_sleeve_back, fit.raglan_front, fit.raglan_back], yuki: fit.yuki, dOff: off("shoulder_drop"), why: (document.getElementById("un-shoulder_drop") || {}).textContent || "", chk: __cad.checks(c.geo, "sweat").map((x) => x[0]).join() };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await tp.waitForTimeout(600); };
  const num = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "input"); await tp.waitForTimeout(600); };
  const r = await look();
  check(r.ja === "トレーナー（ニット・ラグラン袖）" && r.names.join() === "bust,hip,back_length,shoulder_width,neck,bust_ease,hip_ease,seam_allowance,below_waist,sweat_raglan,neck_drop,neck_widen,armhole_drop,shoulder_drop,sleeve_length,cuff_width,rib_width,rib_ratio,hem_rib,hem_ratio,cuff_rib,cuff_ratio" && r.rows === "wwwwwwmmmmmkkkkkk" && [r.v.bust_ease, r.v.below_waist, r.v.sleeve_length, r.v.sweat_raglan, r.v.rib_width, r.v.rib_ratio, r.v.hem_rib, r.v.cuff_rib].join() === "140,240,580,1,25,0.8,60,60", "トレーナーの欄と既定（ラグラン袖・ゆとり 14 cm・リブ 6 cm）、号は婦人・紳士・子ども", JSON.stringify(r.v));
  check(r.parts === "FrontTee:1:,BackTee:1:,TeeSleeve:2:,NeckRib:1:,HemRib:2:,CuffRib:2:" && r.sleeve.startsWith("ラグラン袖") && r.perr === "" && r.chk === "", "トレーナーのパーツ（前後の身頃 1・ラグラン袖 2・衿ぐりのリブ 1・裾のリブ 2・袖口のリブ 2、芯なし）", r.parts + " " + r.sleeve + " " + r.perr);
  check(r.rag && Math.abs(r.rag[0]) < 0.05 && Math.abs(r.rag[1]) < 0.05 && r.rag[2] > 200 && r.rag[3] > r.rag[2] && /ラグラン線（脇・袖下から衿ぐりまで）は前 26\.7 cm・後ろ 29\.6 cm で、身頃と袖で同じ長さに合わせました。裄丈（後ろ中心から肩先を通って袖口まで）は 77\.6 cm。衿ぐりのリブは 40\.2 cm（衿ぐり 50\.2 cm/.test(r.fitinfo) && /裾のリブは合わせて 83\.6 cm（脇ではぐ前・後ろの 2 枚。身頃の裾 98\.4 cm に伸ばして付ける）、袖口のリブは 19\.2 cm/.test(r.fitinfo), "ラグラン線の長さは身頃と袖で同じ（前・後ろとも差 0.05 mm 未満）。合わせの文に裄丈とリブ", JSON.stringify(r.rag) + " " + r.fitinfo);
  check(r.fin === "バスト,裾回り,裾のリブ,着丈,衿ぐりのリブ,袖幅,袖丈,裄丈,袖口のリブ" && r.f.join() === "970,983,836,620,402,422,580,775,192" && r.ease === "バスト:140:normal" && Math.abs(r.f[7] - r.yuki) < 2, "トレーナーの仕上がり寸法（バスト = 胸囲 + 14 cm、着丈と袖丈はリブを含む、裄丈は製図の値と合う）", r.fin + " " + r.f + " " + r.ease + " " + r.yuki);
  check(/^着丈（首の横から）63\.0 cm,胸まわりのゆとり 14\.0 cm,袖丈 58\.0 cm,ラグラン袖,丸首（衿ぐりのリブ）,裾と袖口はリブ$/.test(r.notes) && /^後ろ姿,.*ラグラン袖/.test(r.notesB) && r.lines.join() === "5,5", "トレーナーのイメージ図（ラグラン線 2 本・袖口のリブ 2 本・裾のリブ、前後とも）", r.notes + " / " + r.lines);
  check(["ニット用の針", "袖の肩のダーツを縫う", "ラグラン線で中表に縫い合わせる", "身頃と袖は同じ長さなので伸ばさない", "衿ぐりのリブを中表に輪にして", "裾のリブ 2 枚（前・後ろ）"].every((k) => r.spec.includes(k)) && !/フード|ファスナー|ボタン|子ども服の安全|ポケット|前と後ろの肩を縫う/.test(r.spec) && !r.bad, "トレーナーの作り方メモ（ラグラン袖・婦人）", r.spec.slice(-300));
  check(r.dOff && /ラグラン袖には肩先がない/.test(r.why), "ラグラン袖では「肩を落とす量」は使わない欄", JSON.stringify([r.dOff, r.why]));
  // 用尺: 110 cm 幅と、二つ折りの 150 cm 幅（M-08 で身頃を輪で裁てる）
  const mark = async (fw, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", fw); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await tp.waitForFunction(() => !!__cad.state.marker, null, { timeout: 8000 }).catch(() => {}); const st = await tp.evaluate(() => { const m = __cad.state.marker; return m ? { err: m.error || "", meters: m.meters, auto: (m.auto_fold || []).join() } : null; }); await tp.click("[data-tab=pat]"); return st; };
  const m110 = await mark("110", false), m150f = await mark("150", true);
  await tp.click("[data-tab=mark]"); await tp.uncheck("#folded"); await tp.click("[data-tab=pat]");
  check(m110 && !m110.err && m110.meters > 0.8 && m110.meters < 2.2 && m150f && !m150f.err && m150f.meters > 0.8 && m150f.meters < 2.2, "トレーナーの用尺（110 cm 幅と、二つ折りの 150 cm 幅）", JSON.stringify([m110, m150f]));
  // ふつうの袖
  await flag("sweat_raglan", 0);
  const z = await look();
  check(z.parts === r.parts && z.sleeve.startsWith("袖（") && z.rag === null && z.perr === "" && z.fin === "バスト,裾回り,裾のリブ,着丈,衿ぐりのリブ,袖幅,袖丈,袖口のリブ" && z.f[6] === 580 && !z.dOff && /ふつうの袖,丸首/.test(z.notes) && z.lines.join() === "3,3", "ラグラン袖を切るとふつうの袖（肩に縫い目。裄丈の行はなく、肩を落とす量が使える）", z.parts + " " + z.sleeve + " " + z.fin + " " + z.lines);
  check(["前と後ろの肩を縫う", "袖山の合印（前 1 本・後ろ 2 本、頂点は肩）"].every((k) => z.spec.includes(k)) && !/ラグラン|ダーツ/.test(z.spec) && !z.bad && !/ラグラン線/.test(z.fitinfo) && /裄丈/.test(z.fitinfo), "ふつうの袖の作り方メモと合わせの文", z.spec.slice(0, 300));
  await num("shoulder_drop", 3);
  const zd = await look();
  check(zd.perr === "" && zd.v.shoulder_drop === 30 && /落とした肩 3 cm/.test(zd.notes), "ふつうの袖では肩を 3 cm 落とせる", zd.perr + " " + zd.notes);
  await num("shoulder_drop", 0); await flag("sweat_raglan", 1);
  // 号: 紳士と子ども
  const sized = {};
  for (const size of ["15", "L", "XXL", "100", "150"]) { await tp.selectOption("#size", size); await tp.waitForTimeout(600); sized[size] = await look(); }
  check(Object.values(sized).every((q) => q.perr === "" && !q.bad && q.chk === "" && q.rag && Math.abs(q.rag[0]) < 0.05 && Math.abs(q.rag[1]) < 0.05 && Math.abs(q.f[7] - q.yuki) < 2), "婦人 15・紳士・子どもの号でもラグラン線が合い、注意なしで作れる", JSON.stringify(Object.entries(sized).map(([k, q]) => [k, q.perr, q.rag])));
  check(sized.L.f[0] === 1100 && sized.L.ease === "バスト:160:normal" && sized.L.v.below_waist === 250 && sized.L.v.sleeve_length === 630 && !sized.L.spec.includes("子ども服の安全"), "紳士の号（ゆとり 16 cm・丈 25 cm・袖丈 63 cm）", JSON.stringify([sized.L.f, sized.L.ease, sized.L.v.sleeve_length]));
  check([sized["100"].v.hem_rib, sized["100"].v.cuff_rib, sized["100"].v.rib_width, sized["100"].v.neck_widen, sized["100"].v.neck_drop, sized["100"].v.sleeve_length].join() === "40,40,20,0,30,330" && sized["100"].f[0] === 620 && sized["150"].v.sleeve_length === 495 && ["100", "150"].every((k) => sized[k].spec.includes("子ども服の安全: 首まわりや裾に、ひもやコードは付けない")), "子どもの号（リブ 4 cm・衿ぐりのリブ 2 cm、作り方メモに安全のひとこと）", JSON.stringify(sized["100"].v));
  // 完成形
  const ps = await tp.evaluate(() => ["ラグラントレーナー", "トレーナー"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }));
  check(ps.map((x) => x[1]).join() === "sweat,sweat" && ps.every((x) => x[0] >= 0), "完成形「ラグラントレーナー」「トレーナー」はアイテム「トレーナー（ニット・ラグラン袖）」", JSON.stringify(ps));
  for (const size of ["9", "XXL", "100", "150"]) for (const k of [0, 1]) {
    await tp.selectOption("#size", size); await tp.waitForTimeout(400);
    await tp.click(`[data-style="${ps[k][0]}"]`); await tp.waitForTimeout(700);
    const q = await look();
    check(q.perr === "" && !q.bad && q.v.sweat_raglan === (k === 0 ? 1 : 0) && (q.rag !== null) === (k === 0) && q.sleeve.startsWith(k === 0 ? "ラグラン袖" : "袖（"), `完成形「${k === 0 ? "ラグラントレーナー" : "トレーナー"}」（${size}）: 注意なしで作れる`, q.perr + " " + q.parts);
  }
  // 範囲の外はエラーの文（cm）
  await num("hem_rib", 12);
  check(/裾のリブの幅は 3〜10 cm/.test(await tp.textContent("#perr")), "裾のリブの幅の範囲の文", await tp.textContent("#perr"));
  check(terrs.length === 0, "トレーナー: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // 巻きスカート（A-01〜A-21）: A ラインの形の前スカート 2 枚（前中心から半分の半分だけ先まで）・後ろスカート 1 枚・ベルト。ひもかボタンで留める
  const tp = await b.newPage(); await tp.goto(page_url); await tp.waitForSelector("rect[data-h]");
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "wrap"); await tp.waitForTimeout(150);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "wrap"), v = __cad.toSend(c.values.wrap || {}), h = __cad.figHeight("wrap");
    const s = __cad.silhouette("wrap", v, h), sb = __cad.silhouette("wrap", v, h, true), fin = __cad.finishedSizes("wrap", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly); };
    return { names: g.fields.map((x) => x.name), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["ウエスト", "ヒップ", "裾回り", "前の重なり", "スカート丈", "長いひも", "短いひも"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, marks: c.geo.parts.filter((q) => (q.labels || []).some((l) => /BUTTON|TIE SLIT/.test(l.en))).map((q) => q.name + ":" + q.labels.map((l) => l.en).filter((e) => /BUTTON|TIE SLIT/.test(e)).join("+")).join(), chk: __cad.checks(c.geo, "wrap").map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), tOff: off("wrap_tie"), why: (document.getElementById("un-wrap_tie") || {}).textContent || "" };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await tp.waitForTimeout(150); };
  const r = await look();
  check(r.ja === "巻きスカート（ラップ）" && r.names.join() === "waist,hip,hip_depth,length,hip_ease,waist_ease,seam_allowance,hem_allowance,belt_width,side_curve_adj,waist_curve_adj,flare,wrap_lap,wrap_round,wrap_tie,seam_pocket" && r.rows === "wwwwwwkkkkkk" && [r.v.length, r.v.flare, r.v.wrap_tie, r.v.seam_pocket, r.v.wrap_lap, r.v.wrap_round].join() === "600,40,0,0,0,0" && r.perr === "" && !r.tOff, "巻きスカートの欄と既定（婦人と子どもの号、ボタンどめ）", JSON.stringify([r.names, r.rows, r.v, r.perr]));
  check(r.parts === "WrapFront:2:,WrapBack:1:,Waistband:1:1" && r.marks === "Waistband:BUTTONHOLE+BUTTONHOLE+BUTTON+BUTTON" && r.chk === "ベルトとウエストの縫い目の差=0.00", "巻きスカートのパーツ（前スカート 2 枚・後ろ 1 枚・ベルトに芯 1 枚、ボタンとボタン穴の印、ベルト = ウエストの縫い目）", r.parts + " " + r.marks + " " + r.chk);
  check(r.notes === "丈 60.0 cm,裾まわり 111 cm,前の重なり 21.3 cm,ボタンどめ（2 個）" && r.notesB === "後ろ姿,丈 60.0 cm,裾まわり 111 cm,ボタンどめ（2 個）" && r.shapes.join() === "1,3,1,1" && !r.bad, "巻きスカートのイメージ図（上前の前端とボタン。後ろは縫い目なし）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "ウエスト,ヒップ,裾回り,前の重なり,スカート丈" && r.f.slice(0, 5).join() === "653,950,1110,213,600" && r.ease === "ヒップ:40:normal", "巻きスカートの仕上がり寸法（着たときのウエスト・ヒップ・裾回り、重なり）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/前中心から 10\.6 cm 先まで.*21\.3 cm 重なります。ウエストベルトは 82\.0 cm.*着たときのウエストは 65\.3 cm.*ボタンは直径 1\.8 cm くらいを 2 個/.test(r.fit), "巻きスカートの合わせの文（重なり・ベルト・ボタン）", r.fit);
  check(/ダーツを縫う（前スカートは 1 枚に 3 本ずつ、後ろスカートは 4 本）/.test(r.spec) && /前端を三つ折り（1 cm、次に 1\.5 cm）/.test(r.spec) && /ベルトの両端にボタン穴（横）/.test(r.spec) && /着方: 下前/.test(r.spec) && !/ひも/.test(r.spec) && !/ファスナー/.test(r.spec), "巻きスカートの縫う順番（ボタンどめ: ひも・ファスナーなし）", r.spec);
  // ひもで結ぶ + 脇ポケット
  await flag("wrap_tie", true); await flag("seam_pocket", true);
  const r2 = await look();
  check(r2.parts === "WrapFront:2:,WrapBack:1:,Waistband:1:1,WrapTieLong:1:,WrapTieShort:1:,SeamPocketBag:4:" && r2.marks === "Waistband:TIE SLIT" && r2.perr === "", "巻きスカートのひも（長い・短いの 2 本、ベルトにひも通し口、袋布 4 枚）", r2.parts + " " + r2.marks + " " + r2.perr);
  check(r2.notes === "丈 60.0 cm,裾まわり 111 cm,脇ポケット,前の重なり 21.3 cm,ひもで結ぶ（右脇）" && r2.shapes.join() === "3,4,1,2" && r2.fin === "ウエスト,ヒップ,裾回り,前の重なり,スカート丈,長いひも,短いひも" && r2.f.join() === "653,950,1110,213,600,890,400" && !r2.bad, "巻きスカートのひも: イメージ図（右脇の結び目、後ろを回るひも）と仕上がり寸法", JSON.stringify([r2.notes, r2.shapes, r2.fin, r2.f]));
  check(/ひもは長い方 89\.0 cm・短い方 40\.0 cm（幅 2\.0 cm）/.test(r2.fit) && /ひもを作る/.test(r2.spec) && /ひも通し口（縦のボタン穴かがり）/.test(r2.spec) && /脇ポケットの袋布/.test(r2.spec) && /右脇で短いひもと結ぶ/.test(r2.spec) && !/ボタン穴（横）/.test(r2.spec), "巻きスカートのひも: 合わせの文と縫う順番", r2.fit + r2.spec);
  // 用尺: 広げた 110 cm 幅と、二つ折りの 150 cm 幅（後ろスカートは輪、M-08）
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await tp.waitForFunction(() => !!__cad.state.marker, null, { timeout: 8000 }).catch(() => {}); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 1.6 && m1.auto === "" && !m1.err && m2.meters === 1.4 && m2.auto === "WrapBack" && /後ろスカート.*輪で裁ちます/.test(m2.txt), "巻きスカートの用尺（110 cm 幅 1.6 m、二つ折りの 150 cm 幅は後ろスカートを輪にして 1.4 m）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 子どもの号: ひもの欄は使えず、ボタンどめになる（注意なし）。作り方メモに安全のひとこと。大人の号に戻すとひもに戻る
  await tp.selectOption("#size", "120"); await tp.waitForTimeout(200);
  const k = await look();
  check(k.tOff && /子どもの号では、ひもは付けずにボタンで留めます/.test(k.why) && k.v.wrap_tie === 0 && k.perr === "" && k.parts === "WrapFront:2:,WrapBack:1:,Waistband:1:1,SeamPocketBag:4:" && k.marks === "Waistband:BUTTONHOLE+BUTTONHOLE+BUTTON+BUTTON", "子どもの巻きスカート: ひもの欄は使えず、ボタンどめ", JSON.stringify([k.tOff, k.why, k.v, k.perr, k.parts, k.marks]));
  check([k.v.waist, k.v.hip, k.v.hip_depth, k.v.length, k.v.flare].join() === "520,650,140,350,30" && k.notes === "丈 35.0 cm,裾まわり 81 cm,脇ポケット,前の重なり 16.1 cm,ボタンどめ（2 個）" && k.f.slice(0, 5).join() === "533,690,810,162,350" && k.chk === "ベルトとウエストの縫い目の差=0.00" && !k.bad, "子どもの巻きスカート: 号の値・イメージ図・仕上がり寸法", JSON.stringify([k.v, k.notes, k.f, k.chk]));
  check(/子ども服の安全: ひも・リボン・コードは付けない/.test(k.spec) && /ボタンは、取れて口に入れないようにしっかり付ける/.test(k.spec) && !/ひもを作る/.test(k.spec), "子どもの巻きスカート: 作り方メモ（ひもなし・ボタンの安全）", k.spec);
  await tp.selectOption("#size", "9"); await tp.waitForTimeout(200);
  const a = await look();
  check(!a.tOff && a.v.wrap_tie === 1 && /WrapTieLong/.test(a.parts) && a.perr === "", "巻きスカート: 婦人の号に戻すと、ひもの欄がまた使える", JSON.stringify([a.tOff, a.v, a.parts, a.perr]));
  // 前の重なりの欄（A-17・A-18）: 0 で今までどおり。値を入れると、ベルト・合印・ひも・仕上がり寸法が付いていく
  const num = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "input"); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const front = () => tp.evaluate(() => { const c = __cad.state, q = c.geo.parts.find((x) => x.name === "WrapFront"), fit = c.draft.fit, bx = c.geo.parts.find((x) => x.name === "Waistband").stitch.map((p) => p[0]); return { curves: q.curves.length, darts: q.darts.length, labels: q.labels.map((l) => l.en).join(), xmin: Math.round(Math.min(...q.stitch.map((p) => p[0]))), band: Math.round(Math.max(...bx) - Math.min(...bx)), fitBand: Math.round(fit.band_length), ext: fit.wrap_ext_darts, arc: fit.wrap_round_arc, tape: fit.wrap_round_tape, keys: Object.keys(fit).filter((k) => /^wrap_(ext|round)/.test(k)).join() }; });
  const f0 = await front();
  check(f0.curves === 5 && f0.darts === 3 && f0.keys === "" && f0.xmin === -106, "巻きスカート: 新しい欄が 0 のときは今までどおり（線 5 本・ダーツ 3 本・合わせの値は増えない）", JSON.stringify(f0));
  await num("wrap_lap", 30);
  const l1 = await look(), g1 = await front();
  check(l1.perr === "" && l1.v.wrap_lap === 300 && l1.f[3] === 300 && g1.xmin === -150 && g1.darts === 3 && g1.ext === 1 && g1.band === g1.fitBand && g1.band > f0.band && l1.chk === "ベルトとウエストの縫い目の差=0.00" && l1.f[0] === a.f[0] && l1.f[1] === a.f[1] && l1.f[5] < a.f[5], "前の重なり 30 cm: 前端が前中心から 15 cm、ベルトが長くなり、ウエスト・ヒップは同じ、長いひもは短くなる", JSON.stringify([l1.perr, l1.f, g1, a.f]));
  check(/前中心から 15\.0 cm 先まで.*30\.0 cm 重なります。前中心から先のダーツは 1 本です/.test(l1.fit) && /前の重なり 30\.0 cm/.test(l1.notes) && /1 枚に 3 本ずつ/.test(l1.spec) && !l1.bad, "前の重なり 30 cm: 合わせの文・イメージ図・縫う順番", l1.fit + " / " + l1.notes);
  await num("wrap_lap", 12);
  const l2 = await look(), g2 = await front();
  check(/前の重なりが 15 cm より狭いと/.test(l2.perr) && l2.f[3] === 120 && g2.darts === 2 && g2.ext === 0 && /1 枚に 2 本ずつ/.test(l2.spec) && l2.chk === "ベルトとウエストの縫い目の差=0.00" && g2.band < f0.band, "前の重なり 12 cm: 狭いという注意、前中心から先のダーツなし（前スカートは 2 本）、ベルトが短くなる", JSON.stringify([l2.perr, l2.f, g2]));
  await num("wrap_lap", 40);
  const l3 = await look(), g3 = await front();
  check(l3.perr === "" && l3.f[3] === 400 && g3.darts === 4 && g3.ext === 2 && /1 枚に 4 本ずつ/.test(l3.spec) && l3.chk === "ベルトとウエストの縫い目の差=0.00" && !l3.bad, "前の重なり 40 cm: 前中心から先にダーツ 2 本（前スカートは 4 本）", JSON.stringify([l3.perr, l3.f, g3]));
  await num("wrap_lap", 5);
  const e1 = (await tp.textContent("#perr")).trim();
  await num("wrap_lap", 60);
  const e2 = (await tp.textContent("#perr")).trim();
  check(/前の重なりは 10 cm 以上にしてください/.test(e1) && /前の重なりは 10〜42\.5 cm（前のウエストの幅の 2 倍/.test(e2), "前の重なりの範囲の文（10 cm から、前のウエストの幅の 2 倍まで）", e1 + " / " + e2);
  await num("wrap_lap", 0);
  // 前端の裾の丸み（A-19・A-20）: 出来上がり線に丸みの線が 1 本増え、丸みの所は縫い代だけ。裾回りは変わらない
  await num("wrap_round", 5);
  const d1 = await look(), h1 = await front();
  check(d1.perr === "" && h1.curves === 6 && /ROUND HEM/.test(h1.labels) && Math.abs(h1.arc - 78.4) < 0.5 && h1.tape === 140 && h1.xmin === -106 && d1.fin === "ウエスト,ヒップ,裾回り,前の重なり,スカート丈,前端の裾の丸み,長いひも,短いひも" && Math.abs(d1.f[2] - a.f[2]) <= 1 && d1.f[3] === 213 && !d1.bad, "前端の裾の丸み 5 cm: 丸みの線・文字・バイアステープの長さ、裾回りと重なりは同じ", JSON.stringify([d1.perr, h1, d1.fin, d1.f]));
  check(/前端の裾の丸みは長さ 7\.8 cm.*バイアステープを 1 枚につき 14\.0 cm/.test(d1.fit) && /前端の裾の丸み 5\.0 cm/.test(d1.notes) && /丸みの始まりの合印までステッチ/.test(d1.spec) && /バイアステープ.*14\.0 cm/.test(d1.spec) && !/ウエストから裾までステッチ/.test(d1.spec), "前端の裾の丸み: 合わせの文・イメージ図・縫う順番（バイアステープで始末）", d1.fit + " / " + d1.notes);
  const cutOk = await tp.evaluate(() => { const q = __cad.state.geo.parts.find((x) => x.name === "WrapFront"), near = (p) => Math.min(...q.stitch.map((s) => Math.hypot(s[0] - p[0], s[1] - p[1]))); const d = q.cut.map(near); return [Math.min(...d), Math.max(...d)]; });
  check(cutOk[0] > 9.5 && cutOk[1] < 46, "前端の裾の丸み: 裁ち切り線は出来上がり線から 1 cm 以上外（丸みの所は縫い代、裾は折り代）", cutOk.join());
  await num("wrap_round", 2);
  const e3 = (await tp.textContent("#perr")).trim();
  await num("wrap_round", 20);
  const e4 = (await tp.textContent("#perr")).trim();
  check(/前端の裾の丸みは 3 cm 以上にしてください/.test(e3) && /前端の裾の丸みは 3〜9\.6 cm にしてください/.test(e4), "前端の裾の丸みの範囲の文（3 cm から、前中心の 1 cm 手前まで）", e3 + " / " + e4);
  await num("wrap_round", 0);
  const z = await look(), fz = await front();
  check(z.perr === "" && z.parts === a.parts && z.f.join() === a.f.join() && z.notes === a.notes && JSON.stringify(fz) === JSON.stringify({ ...f0, band: fz.band, fitBand: fz.fitBand }), "巻きスカート: 新しい欄を 0 に戻すと元どおり", JSON.stringify([z.perr, z.f, fz]));
  // 完成形「裾の丸い巻きスカート」（A-21）
  await tp.click("text=裾の丸い巻きスカート"); await settle(tp);
  const p1 = await look(), q1 = await front();
  check(p1.perr === "" && p1.v.wrap_round === 50 && p1.v.wrap_tie === 1 && p1.v.wrap_lap === 0 && q1.curves === 6 && /WrapTieLong/.test(p1.parts), "完成形「裾の丸い巻きスカート」: 丸み 5 cm・ひもで結ぶ", JSON.stringify([p1.perr, p1.v, q1]));
  check(terrs.length === 0, "巻きスカート: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // キャミソール・スリップドレス（U-01〜U-26）: 前後の身頃 1 枚ずつ・上端の見返し・肩ひも 2 本。あきなし（かぶって着る）。バイアス裁ちを選べる
  const tp = await b.newPage(); await tp.goto(page_url); await tp.waitForSelector("rect[data-h]");
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "camisole"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "camisole"), v = __cad.toSend(c.values.camisole || {}), h = __cad.figHeight("camisole");
    const s = __cad.silhouette("camisole", v, h), sb = __cad.silhouette("camisole", v, h, true), fin = __cad.finishedSizes("camisole", c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly); };
    const grain = (n) => { const pp = c.geo.parts.find((x) => x.name === n); if (!pp) return "-"; const q = pp.grain[0], a = q[0], z = q[q.length - 1]; return Math.round(Math.atan2(z[1] - a[1], z[0] - a[0]) * 180 / Math.PI); };
    return { names: g.fields.map((x) => x.name), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), darts: c.geo.parts.map((q) => (q.darts || []).length).join(""), grain: ["CamiFront", "CamiBack", "CamiFrontFacing", "CamiBackFacing", "CamiStrap"].map(grain).join(), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "ヒップ", "裾回り", "着丈", "脇丈", "肩ひもの長さ", "肩ひもの幅"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks(c.geo, "camisole").map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), bOff: off("bias_cut") };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const r = await look();
  check(r.ja === "キャミソール・スリップドレス" && r.names.join() === "bust,hip,back_length,below_waist,bust_ease,hip_ease,seam_allowance,hem_allowance,cami_rise,cami_dip,cami_dart,cami_flare,cami_strap,bias_cut,cami_binding,cami_adjuster" && r.rows === "wwwwwwkkkkkk" && [r.v.below_waist, r.v.bust_ease, r.v.cami_rise, r.v.cami_dip, r.v.cami_dart, r.v.cami_strap, r.v.bias_cut].join() === "200,80,85,30,20,10,0" && r.perr === "" && !r.bOff, "キャミソールの欄と既定（婦人と子どもの号、たて地）", JSON.stringify([r.names, r.rows, r.v, r.perr]));
  check(r.parts === "CamiFront:1:,CamiBack:1:,CamiFrontFacing:1:,CamiBackFacing:1:,CamiStrap:2:" && r.darts === "20000" && r.grain === "90,90,90,90,0" && r.chk === "前後の脇線の差=0.00,前の上端と見返しの差=0.00,後ろの上端と見返しの差=0.00,見返しの脇の差=0.00", "キャミソールのパーツ（身頃と見返し 1 枚ずつ・肩ひも 2 本、前に胸ダーツ 2 本、脇と上端が合う）", r.parts + " " + r.darts + " " + r.grain + " " + r.chk);
  check(r.notes === "胸ダーツ,丈 20.0 cm（ウエストから）,裾まわり 99 cm,肩ひも・あきなし" && r.notesB === "後ろ姿,丈 20.0 cm（ウエストから）,裾まわり 99 cm,肩ひも・あきなし" && r.shapes.join() === "3,2,3,0" && !r.bad, "キャミソールのイメージ図（肩ひも 2 本と身頃、前に胸ダーツ）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "バスト,ヒップ,裾回り,着丈,脇丈,肩ひもの長さ,肩ひもの幅" && r.f.join() === "910,990,994,456,364,355,10" && r.ease === "バスト:80:normal,ヒップ:80:normal", "キャミソールの仕上がり寸法（バスト + 8 cm、ヒップ + 8 cm、肩ひも 35.5 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/肩ひもは 35\.5 cm（仕上がり幅 1\.0 cm.*を 2 本。前後の脇は 36\.4 cm（前は胸ダーツ 2\.0 cm を縫ったあと）で同じ長さです。あきはなく、かぶって着ます（仕上がりのバスト 91\.0 cm）/.test(r.fit) && !/バイアス/.test(r.fit), "キャミソールの合わせの文（肩ひも・脇・かぶって着る）", r.fit);
  check(/前身頃の胸ダーツを縫い/.test(r.spec) && /肩ひもを作る/.test(r.spec) && /身頃と見返しを中表に合わせ/.test(r.spec) && /裾を細い三つ折り/.test(r.spec) && /着方: あきはないので、頭からかぶって着る/.test(r.spec) && !/ファスナー|肩を縫う|バイアス|子ども服の安全/.test(r.spec), "キャミソールの縫う順番（ダーツ・肩ひも・見返し・裾。ファスナーなし）", r.spec);
  // かぶれないゆとりは断る（バイアス裁ちなら 3 cm から）
  await setv("bust_ease", 4);
  const e1 = await look();
  check(/かぶって着るので、バストのゆとりは 6 cm 以上/.test(e1.perr), "キャミソール: ゆとり 4 cm は断る（あきなし）", e1.perr);
  await flag("bias_cut", true); await setv("cami_dart", 0); await setv("below_waist", 60); await setv("cami_flare", 3);
  const r2 = await look();
  check(r2.perr === "" && r2.grain === "45,45,45,45,0" && r2.darts === "00000" && /バイアス裁ち/.test(r2.notes) && !/胸ダーツ/.test(r2.notes) && r2.shapes.join() === "3,0,3,0" && !r2.bad, "スリップドレス: バイアス裁ち（地の目 45°、肩ひもはたて地）・ダーツなし・ゆとり 4 cm", JSON.stringify([r2.perr, r2.grain, r2.darts, r2.notes, r2.shapes]));
  check(r2.f.join() === "870,1044,1248,856,757,355,10" && r2.ease === "バスト:40:normal,ヒップ:134:normal" && r2.chk === "前後の脇線の差=0.00,前の上端と見返しの差=0.00,後ろの上端と見返しの差=0.00,見返しの脇の差=0.00" && /バイアス裁ち: 生地を広げて 1 枚ずつ裁ち/.test(r2.fit) && /バイアス裁ち: 生地を広げて/.test(r2.spec) && /一晩つるしてバイアスの伸びを落ち着かせ/.test(r2.spec) && !/胸ダーツを縫い/.test(r2.spec), "スリップドレス: 仕上がり寸法・合わせの文・縫う順番（広げて裁つ・つるす）", JSON.stringify([r2.f, r2.chk, r2.fit]));
  // 用尺: バイアス裁ちは広げた生地（110 cm 幅）。たて地に戻すと、二つ折りで身頃を輪にできる（M-08）
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false);
  await tp.click("[data-tab=pat]"); await flag("bias_cut", false); await setv("bust_ease", 8);
  const m2 = await mk(150, true);
  check(m1.meters === 1.7 && m1.auto === "" && !m1.err && m2.meters === 2 && /CamiFront/.test(m2.auto) && /CamiBack/.test(m2.auto) && !m2.err, "キャミソールの用尺（バイアス裁ちは広げた 110 cm 幅、たて地の二つ折りは身頃を輪に）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 子どもの号: 胸ダーツなし・肩ひも 1.5 cm・丈と上端は号の値。作り方メモに安全のひとこと
  await tp.selectOption("#size", "120"); await settle(tp);
  const k = await look();
  check([k.v.bust, k.v.hip, k.v.back_length, k.v.below_waist, k.v.cami_rise, k.v.cami_dip, k.v.cami_dart, k.v.cami_strap, k.v.bias_cut].join() === "600,650,280,170,60,20,0,15,0" && k.perr === "" && k.darts === "00000" && k.parts === "CamiFront:1:,CamiBack:1:,CamiFrontFacing:1:,CamiBackFacing:1:,CamiStrap:2:", "子どものキャミソール: 号の値（ダーツなし・肩ひも 1.5 cm）", JSON.stringify([k.v, k.perr, k.darts, k.parts]));
  check(k.f.join() === "681,834,851,356,283,275,15" && k.chk === "前後の脇線の差=0.00,前の上端と見返しの差=0.00,後ろの上端と見返しの差=0.00,見返しの脇の差=0.00" && !k.bad && /子ども服の安全: 肩ひもは両端をしっかり縫い付け、結ぶひも・リボン/.test(k.spec) && !/胸ダーツを縫い/.test(k.spec), "子どものキャミソール: 仕上がり寸法・作り方メモ（結ぶひもなし）", JSON.stringify([k.f, k.chk, k.spec.slice(-200)]));
  await tp.selectOption("#size", "9"); await settle(tp);
  const a = await look();
  check(a.v.cami_dart === 20 && a.v.cami_strap === 10 && a.darts === "20000" && a.perr === "", "キャミソール: 婦人の号に戻すと、胸ダーツと肩ひもの幅が戻る", JSON.stringify([a.v, a.darts, a.perr]));
  // 上端のバイアステープの始末と、長さを変える金具（U-21〜U-26）: 既定はオフ。選ぶと見返しがなくなり、肩ひもが長くなる
  const base = JSON.stringify([a.parts, a.f, a.fit, a.spec, a.notes, a.chk]);
  const more = () => tp.evaluate(() => { const c = __cad.state, v = __cad.toSend(c.values.camisole || {}), fin = __cad.finishedSizes("camisole", c.geo, v), e = document.getElementById("f-cami_adjuster"); return { v, fit: c.draft.fit, fin: fin.map((r) => `${r.label}=${Math.round(r.finished)}`).join(), aOff: e.disabled || e.readOnly, aOn: e.checked, bOn: document.getElementById("f-cami_binding").checked, msg: document.getElementById("msg").textContent }; });
  const a0 = await more();
  check(a0.v.cami_binding === 0 && a0.v.cami_adjuster === 0 && !a0.aOff && a0.fit.tape_neck == null && a0.fit.adjuster_size == null, "キャミソール: バイアステープの始末と金具は既定でオフ（合わせの値も足さない）", JSON.stringify([a0.v, a0.fit]));
  await flag("cami_binding", true);
  const bt = await look(), bm = await more();
  check(bt.perr === "" && bt.parts === "CamiFront:1:,CamiBack:1:,CamiStrap:2:" && bt.darts === "200" && bt.chk === "前後の脇線の差=0.00" && bm.fit.tape_neck === 210 && bm.fit.tape_round === 820 && bt.f.join() === a.f.join() && !bt.bad, "バイアステープの始末: 見返しがなくなり、身頃と肩ひもは同じ（テープ 21 cm + 82 cm）", JSON.stringify([bt.perr, bt.parts, bt.chk, bm.fit, bt.f]));
  check(/上端はバイアステープで始末します（見返しなし）: 両折り 12\.7 mm 幅のテープを、前の衿ぐりに 21\.0 cm、袖ぐりから後ろの上端のひと回りに 82\.0 cm/.test(bt.fit) && /前の衿ぐり（左右の肩ひもの付け位置の間）をバイアステープ（両折り 12\.7 mm 幅、21\.0 cm）で始末する/.test(bt.spec) && /もう 1 本のバイアステープ（82\.0 cm）/.test(bt.spec) && /肩ひもは身頃とテープの間に挟む/.test(bt.spec) && !/見返し/.test(bt.spec.split("\n").slice(1).join("\n")) && /上端はバイアステープ/.test(bt.notes) && /上端はバイアステープ/.test(bt.notesB), "バイアステープの始末: 合わせの文・縫う順番（見返しの行がない）・イメージ図のひとこと", JSON.stringify([bt.fit, bt.spec, bt.notes]));
  await flag("cami_adjuster", true);
  const at = await look(), am = await more();
  check(at.perr === "" && at.parts === "CamiFront:1:,CamiBack:1:,CamiStrap:2:" && am.fit.strap_length === 430 && am.fit.adjuster_size === 10 && am.fit.strap_loop === 50 && am.fit.strap_adjust === 60 && am.fin.endsWith(",肩ひもの長さ=323,肩ひもの帯=430,肩ひもの幅=10") && at.f.slice(0, 5).join() === a.f.slice(0, 5).join() && !at.bad, "長さを変える金具: 肩ひもの帯 43 cm（基準 32.3 cm + 金具の分 + ループ）、金具 10 mm", JSON.stringify([at.perr, at.parts, am.fit, am.fin]));
  check(/肩ひもは 43\.0 cm（仕上がり幅 1\.0 cm、縫い代は別）を 2 本。縫って返してから 5\.0 cm ずつ切り取ってリングのループにします。金具は内側の幅 10 mm の 8 の字カンとリングを 2 個ずつ。着たときの基準の長さは 32\.3 cm で、6\.0 cm まで長くできます/.test(at.fit) && !/余分 3 cm を含む）を 2 本/.test(at.fit) && /端から 5\.0 cm を切り取り、リング（内側の幅 10 mm）/.test(at.spec) && /リングのループと肩ひもは身頃とテープの間に挟む/.test(at.spec) && /金具を通す: 肩ひもの先を 8 の字カンに通し/.test(at.spec) && !/後ろの側で余分を切る/.test(at.spec) && /長さを変える金具/.test(at.notes) && !/長さを変える金具/.test(at.notesB) && at.shapes.join() === "3,6,3,0", "長さを変える金具: 合わせの文・縫う順番（ループ・金具を通す。余分は切らない）・イメージ図（前の肩ひもに金具 4 つ）", JSON.stringify([at.fit, at.spec, at.notes, at.notesB, at.shapes]));
  // 見返しのまま金具だけ: 見返しに挟む。肩ひもの幅 3 cm は金具が合わないので断る
  await flag("cami_binding", false);
  const af = await look();
  check(af.perr === "" && af.parts === "CamiFront:1:,CamiBack:1:,CamiFrontFacing:1:,CamiBackFacing:1:,CamiStrap:2:" && /リングのループと肩ひもは間に挟む/.test(af.spec) && /身頃と見返しを中表に合わせ/.test(af.spec) && !/バイアステープ/.test(af.spec) && af.chk === a.chk, "長さを変える金具（見返しのまま）: 見返しとの間に挟む", JSON.stringify([af.perr, af.parts, af.spec]));
  await setv("cami_strap", 3);
  const ae = await look();
  check(/長さを変える金具を付けるときは、肩ひもの幅を 2\.5 cm 以下に/.test(ae.perr), "長さを変える金具: 肩ひもの幅 3 cm は断る", ae.perr);
  await setv("cami_strap", 1.3);
  const aw = await more();
  check(aw.fit.adjuster_size === 15 && aw.fit.strap_length === 430, "長さを変える金具: 肩ひも 1.3 cm には 15 mm の金具", JSON.stringify(aw.fit));
  await setv("cami_strap", 1);
  // 子どもの号: 金具の欄は使えず、チェックしたままでも製図には 0 を送る（肩ひもは両端を縫い付ける）
  await tp.selectOption("#size", "120"); await settle(tp);
  const kt = await look(), km = await more();
  const why = await tp.evaluate(() => (document.getElementById("un-cami_adjuster") || {}).textContent || "");
  check(km.aOff && km.v.cami_adjuster === 0 && km.fit.adjuster_size == null && km.fit.strap_length === 275 && kt.perr === "" && /子どもの号では、長さを変える金具は付けません/.test(why) && !/金具を通す|リングのループ/.test(kt.spec) && /後ろの側で余分を切る/.test(kt.spec) && !/長さを変える金具/.test(kt.notes), "子どもの号: 長さを変える金具の欄は使えない（製図には 0、肩ひもは 27.5 cm のまま）", JSON.stringify([km, why.slice(0, 120), kt.notes]));
  await tp.selectOption("#size", "9"); await settle(tp);
  await flag("cami_adjuster", false);
  const back0 = await look();
  check(JSON.stringify([back0.parts, back0.f, back0.fit, back0.spec, back0.notes, back0.chk]) === base, "キャミソール: 2 つの欄をオフに戻すと、元の出力と同じ", back0.fit);
  // 完成形「アジャスターつきキャミソール」: 婦人は両方オン、子どもの号は金具だけオフ（バイアステープの始末は残す）
  const pi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((s) => s[0] === "アジャスターつきキャミソール"));
  await tp.click(`[data-style="${pi}"]`); await settle(tp);
  const p1 = await more(), p1l = await look();
  check(pi >= 0 && p1.v.cami_binding === 1 && p1.v.cami_adjuster === 1 && p1.v.below_waist === 200 && p1.v.cami_dart === 20 && p1l.perr === "" && /^アジャスターつきキャミソールにしました/.test(p1.msg) && p1.fit.adjuster_size === 10 && p1.fit.tape_round === 820, "完成形「アジャスターつきキャミソール」（バイアステープの始末 + 金具）", JSON.stringify([pi, p1.v, p1l.perr, p1.msg.slice(0, 40)]));
  await tp.selectOption("#size", "130"); await settle(tp);
  await tp.click(`[data-style="${pi}"]`); await settle(tp);
  const p2 = await more(), p2l = await look();
  check(p2.v.cami_binding === 1 && p2.v.cami_adjuster === 0 && !p2.aOn && p2l.perr === "" && p2l.parts === "CamiFront:1:,CamiBack:1:,CamiStrap:2:" && /子どもの号では長さを変える金具を付けません/.test(p2.msg) && /子どもの号に合わせて/.test(p2.msg) && p2.fit.adjuster_size == null && p2.fit.tape_neck > 0 && /子ども服の安全/.test(p2l.spec), "完成形「アジャスターつきキャミソール」の子どもの号（金具なし・バイアステープの始末）", JSON.stringify([p2.v, p2l.perr, p2.msg.slice(0, 120), p2.fit]));
  check(terrs.length === 0, "キャミソール: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // パーカー・カーディガンのラグラン袖（H-21〜H-24・D-21〜D-24）: 切（既定）は今までどおり。入れるとラグラン線が身頃と袖で合い、
  // フードの付け線・衿ぐりの帯は袖の上の衿ぐりも通る。表に裄丈、図にラグラン線、メモに肩のダーツとラグラン線、「肩を落とす量」は使わない欄
  const tp = await b.newPage(); await tp.goto(page_url); await tp.waitForTimeout(1500);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const look = (id) => tp.evaluate((id) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === id), v = __cad.toSend(c.values[id] || {}), h = __cad.figHeight(id);
    const s = __cad.silhouette(id, v, h), sb = __cad.silhouette(id, v, h, true), fin = __cad.finishedSizes(id, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n"), fit = c.draft.fit;
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.readOnly || e.disabled); };
    const notch = (n) => ((c.geo.parts.find((q) => q.name === n) || {}).notch || []).length;
    return { names: g.fields.map((x) => x.name), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}`).join(), sleeve: (c.geo.parts.find((q) => q.name === "TeeSleeve") || {}).ja, notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => r.label).join(), yukiRow: f("裄丈"), sleeveRow: f("袖丈"), spec, bad: /NaN|undefined|Infinity/.test(memo), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, fit, rag: fit.raglan_front == null ? null : [fit.raglan_front - fit.raglan_sleeve_front, fit.raglan_back - fit.raglan_sleeve_back, fit.raglan_front, fit.raglan_back], yuki: fit.yuki, dOff: off("shoulder_drop"), why: (document.getElementById("un-shoulder_drop") || {}).textContent || "", chk: __cad.checks(c.geo, id).map((x) => x[0]).join(), hoodNotch: notch("Hood"), bandNotch: notch("CardiganNeckBand"), ribNotch: notch("CardiganNeckRib") };
  }, id);
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await tp.waitForTimeout(600); };
  const num = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "input"); await tp.waitForTimeout(600); };
  const open = async (id) => { await tp.selectOption("#garment", id); await tp.waitForTimeout(600); await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; })); };
  const mark = async (fw, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", fw); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await tp.waitForFunction(() => !!__cad.state.marker, null, { timeout: 8000 }).catch(() => {}); const st = await tp.evaluate(() => { const m = __cad.state.marker; return m ? { err: m.error || "", meters: m.meters } : null; }); await tp.uncheck("#folded"); await tp.click("[data-tab=pat]"); return st; };
  // パーカー
  await open("hoodie");
  const h0 = await look("hoodie");
  check(h0.names.includes("hoodie_raglan") && h0.names.indexOf("hoodie_raglan") === h0.names.indexOf("below_waist") + 1 && !h0.names.includes("raglan") && h0.v.hoodie_raglan === 0 && h0.rag === null && h0.sleeve.startsWith("袖（") && !/裄丈/.test(h0.fin) && !/ラグラン/.test(h0.notes + h0.spec + h0.fitinfo) && !h0.dOff, "パーカーの欄「ラグラン袖にする」は既定で切（今までどおりのふつうの袖）", JSON.stringify([h0.names, h0.v.hoodie_raglan, h0.fin]));
  await flag("hoodie_raglan", 1);
  const h1 = await look("hoodie");
  check(h1.perr === "" && h1.chk === "" && h1.parts === h0.parts && h1.sleeve.startsWith("ラグラン袖") && h1.rag && Math.abs(h1.rag[0]) < 0.05 && Math.abs(h1.rag[1]) < 0.05 && h1.rag[2] > 200 && h1.rag[3] > h1.rag[2], "パーカーのラグラン袖: パーツは同じ名前・枚数で、ラグラン線は身頃と袖で同じ長さ（差 0.05 mm 未満）", JSON.stringify(h1.rag) + " " + h1.perr + " " + h1.parts);
  check(Math.abs(h1.fit.hood_base - h1.fit.neckline) < 1e-6 && Math.abs(h1.fit.neckline - h0.fit.neckline) < 3 && h1.hoodNotch === h0.hoodNotch + 2 && /ラグラン線（脇・袖下から衿ぐりまで）は前 26\.9 cm・後ろ 29\.9 cm で、身頃と袖で同じ長さに合わせました。裄丈（後ろ中心から肩先を通って袖口まで）は 79\.6 cm。フードの付け線は、袖の上の衿ぐりも通ります。/.test(h1.fitinfo), "フードの付け線は身頃と袖の上の衿ぐりに合い、合印は前のラグラン線・肩のダーツ・後ろのラグラン線（3 本）。合わせの文に裄丈", JSON.stringify([h1.fit.hood_base, h1.fit.neckline, h0.fit.neckline, h0.hoodNotch, h1.hoodNotch]) + " " + h1.fitinfo.slice(-160));
  check(/袖幅,袖丈,裄丈,袖口のリブ/.test(h1.fin) && Math.abs(h1.yukiRow - h1.yuki) < 2 && h1.sleeveRow === 600 && /ラグラン袖/.test(h1.notes) && /ラグラン袖/.test(h1.notesB) && h1.lines[0] === h0.lines[0] + 2 && h1.lines[1] === h0.lines[1] + 2, "仕上がり寸法に裄丈（製図の値と合う）、袖丈は肩先から 60 cm。イメージ図にラグラン線 2 本（前後とも）", JSON.stringify([h1.fin, h1.yukiRow, h1.yuki, h1.sleeveRow, h1.lines, h0.lines]));
  check(["袖の肩のダーツを縫う", "前身頃と袖の前（袖の右の側）、後ろ身頃と袖の後ろを、ラグラン線で中表に縫い合わせる", "身頃と袖は同じ長さなので伸ばさない", "付け線の合印を前から順に、前のラグラン線・肩のダーツ・後ろのラグラン線に合わせる"].every((k) => h1.spec.includes(k)) && !/前と後ろの肩を縫う|袖山の合印/.test(h1.spec) && !h1.bad && h1.dOff && /ラグラン袖には肩先がない/.test(h1.why), "パーカーのラグラン袖の作り方メモ。「肩を落とす量」は使わない欄", h1.spec.slice(0, 400) + " " + h1.why);
  const hm = await mark("110", false), hmf = await mark("150", true);
  check(hm && !hm.err && hm.meters > 1 && hm.meters < 3 && hmf && !hmf.err, "パーカーのラグラン袖の用尺（110 cm 幅と、二つ折りの 150 cm 幅）", JSON.stringify([hm, hmf]));
  await flag("front_zip", 1); await num("hood_gusset", 8);
  const hz = await look("hoodie");
  check(hz.perr === "" && hz.chk === "" && /^FrontHoodie:2,BackTee:1,TeeSleeve:2,Hood:2,HoodGusset:1/.test(hz.parts) && hz.rag && Math.abs(hz.rag[0]) < 0.05 && Math.abs(hz.rag[1]) < 0.05 && Math.abs(hz.fit.hood_base - hz.fit.neckline) < 1e-6 && hz.fit.zip_length > 400 && hz.spec.includes("左右の前身頃と袖の前") && hz.spec.includes("まちの印を後ろ中心に合わせる"), "前あき・3 枚はぎでもラグラン線とフードの付け線が合う", hz.perr + " " + hz.parts + " " + JSON.stringify(hz.rag));
  const sizedH = {};
  for (const size of ["5", "15", "S", "XXL", "100", "130", "150"]) { await tp.selectOption("#size", size); await tp.waitForTimeout(600); sizedH[size] = await look("hoodie"); }
  check(Object.values(sizedH).every((q) => q.perr === "" && q.chk === "" && !q.bad && q.v.hoodie_raglan === 1 && q.rag && Math.abs(q.rag[0]) < 0.05 && Math.abs(q.rag[1]) < 0.05 && Math.abs(q.yukiRow - q.yuki) < 2), "婦人・紳士・子どもの号でも、前あきのラグラン袖のパーカーが注意なしに作れ、ラグラン線が合う", JSON.stringify(Object.entries(sizedH).map(([k, q]) => [k, q.perr, q.chk, q.rag, q.yukiRow, q.yuki])));
  await flag("hoodie_raglan", 0);
  const hb = await look("hoodie");
  check(hb.perr === "" && hb.rag === null && !hb.dOff && !/裄丈/.test(hb.fin), "ラグラン袖を切ると元に戻る（肩を落とす量が使える）", hb.perr + " " + hb.fin);
  // 完成形
  const ps = await tp.evaluate(() => ["リブのラグランパーカー", "ラグランカーディガン", "ラグランパーカー"].map((n) => { const i = __cad.STYLE_PRESETS.findIndex((x) => x[0] === n); return [i, i >= 0 && __cad.STYLE_PRESETS[i][1]]; }));
  check(ps.map((x) => x[1]).join() === "hoodie,cardigan,tee" && ps.every((x) => x[0] >= 0), "完成形「リブのラグランパーカー」はパーカー、「ラグランカーディガン」はカーディガン（T シャツの「ラグランパーカー」は残る）", JSON.stringify(ps));
  for (const size of ["9", "XXL", "100", "150"]) {
    await open("hoodie"); await tp.selectOption("#size", size); await tp.waitForTimeout(400);
    await tp.click(`[data-style="${ps[0][0]}"]`); await tp.waitForTimeout(700);
    const q = await look("hoodie");
    check(q.perr === "" && q.chk === "" && !q.bad && q.v.hoodie_raglan === 1 && q.v.front_zip === 0 && q.rag && Math.abs(q.rag[0]) < 0.05 && Math.abs(q.rag[1]) < 0.05 && /^FrontTee:1,BackTee:1,TeeSleeve:2,Hood:2,KangarooPocket:1,HemRib:2,CuffRib:2$/.test(q.parts), `完成形「リブのラグランパーカー」（${size}）: 注意なしで作れる`, q.perr + " " + q.parts);
  }
  // カーディガン
  await open("cardigan"); await tp.selectOption("#size", "9"); await tp.waitForTimeout(400);
  await tp.click(`[data-style="${await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "カーディガン"))}"]`); await tp.waitForTimeout(700);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const c0 = await look("cardigan");
  check(c0.names.includes("cardigan_raglan") && !c0.names.includes("raglan") && c0.v.cardigan_raglan === 0 && c0.rag === null && !/裄丈/.test(c0.fin) && !/ラグラン/.test(c0.notes + c0.spec + c0.fitinfo), "カーディガンの欄「ラグラン袖にする」は既定で切", JSON.stringify([c0.names, c0.fin]));
  await flag("cardigan_raglan", 1);
  const c1 = await look("cardigan");
  check(c1.perr === "" && c1.chk === "" && c1.parts === c0.parts && c1.sleeve.startsWith("ラグラン袖") && c1.rag && Math.abs(c1.rag[0]) < 0.05 && Math.abs(c1.rag[1]) < 0.05 && c1.fit.band_length === c0.fit.band_length && c1.fit.front_edge === c0.fit.front_edge && Math.abs(c1.fit.neckline - c0.fit.neckline) < 3 && Math.abs(c1.fit.neck_band_length - c0.fit.neck_band_length) < 12 && c1.bandNotch === c0.bandNotch + 4, "カーディガンのラグラン袖（V ネック）: ラグラン線が合い、前立て・V あき止まりは同じ、衿ぐりの帯の合印は 3 本", JSON.stringify([c1.rag, c1.fit.neck_band_length, c0.fit.neck_band_length, c1.bandNotch, c0.bandNotch]) + " " + c1.perr);
  check(/ラグラン線（脇・袖下から衿ぐりまで）は前 25\.4 cm・後ろ 28\.0 cm で、身頃と袖で同じ長さに合わせました。裄丈（後ろ中心から肩先を通って袖口まで）は 77\.6 cm。衿ぐりの帯・リブは、袖の上の衿ぐりも通ります。/.test(c1.fitinfo) && /袖幅,袖丈,裄丈,袖口のリブ/.test(c1.fin) && Math.abs(c1.yukiRow - c1.yuki) < 2 && c1.sleeveRow === 580 && /ラグラン袖/.test(c1.notes) && c1.lines[0] === c0.lines[0] + 2 && c1.lines[1] === c0.lines[1] + 2 && c1.dOff, "カーディガンのラグラン袖: 合わせの文・裄丈の行・イメージ図のラグラン線・「肩を落とす量」は使わない欄", c1.fitinfo.slice(-170) + " " + JSON.stringify([c1.fin, c1.yukiRow, c1.yuki, c1.sleeveRow, c1.lines, c0.lines, c1.dOff]));
  check(["袖の肩のダーツを縫う", "左右の前身頃と袖の前（袖の右の側）、後ろ身頃と袖の後ろを、ラグラン線で中表に縫い合わせる", "合印を裾のリブの縫い目と前のラグラン線・肩のダーツ・後ろのラグラン線に", "袖の上と後ろの衿ぐりは伸ばしながら"].every((k) => c1.spec.includes(k)) && !/前と後ろの肩を縫う|袖山の合印/.test(c1.spec) && !c1.bad, "カーディガンのラグラン袖の作り方メモ", c1.spec.slice(0, 500));
  const cm1_ = await mark("110", false), cmf = await mark("150", true);
  check(cm1_ && !cm1_.err && cm1_.meters > 0.8 && cm1_.meters < 2.6 && cmf && !cmf.err, "カーディガンのラグラン袖の用尺（110 cm 幅と、二つ折りの 150 cm 幅）", JSON.stringify([cm1_, cmf]));
  await num("band_buttons", 7); await flag("v_neck", 0);
  const cc = await look("cardigan");
  await flag("cardigan_raglan", 0);
  const cc0 = await look("cardigan");
  check(cc.perr === "" && cc.chk === "" && cc.rag && Math.abs(cc.rag[0]) < 0.05 && Math.abs(cc.rag[1]) < 0.05 && cc0.rag === null && cc.parts === cc0.parts && Math.abs(cc.fit.neck_rib_length - cc0.fit.neck_rib_length) < 8 && cc.ribNotch === cc0.ribNotch + 8 && cc.spec.includes("印を左右の前のラグラン線・肩のダーツ・後ろのラグラン線と後ろ中心に合わせ"), "丸首のカーディガンのラグラン袖: 衿ぐりのリブは衿ぐり全体から決まり、合印は 7 本", JSON.stringify([cc.rag, cc.fit.neck_rib_length, cc0.fit.neck_rib_length, cc.ribNotch, cc0.ribNotch]) + " " + cc.perr);
  for (const size of ["9", "XXL", "100", "150"]) {
    await open("cardigan"); await tp.selectOption("#size", size); await tp.waitForTimeout(400);
    await tp.click(`[data-style="${ps[1][0]}"]`); await tp.waitForTimeout(700);
    const q = await look("cardigan");
    check(q.perr === "" && q.chk === "" && !q.bad && q.v.cardigan_raglan === 1 && q.v.v_neck === 1 && q.rag && Math.abs(q.rag[0]) < 0.05 && Math.abs(q.rag[1]) < 0.05 && Math.abs(q.yukiRow - q.yuki) < 2 && /^FrontCardigan:2,BackTee:1,TeeSleeve:2,CardiganBand:2,CardiganNeckBand:2,HemRibBack:1,HemRibFront:2,CuffRib:2$/.test(q.parts), `完成形「ラグランカーディガン」（${size}）: 注意なしで作れる`, q.perr + " " + q.parts + " " + JSON.stringify([q.yukiRow, q.yuki]));
  }
  check(terrs.length === 0, "パーカー・カーディガンのラグラン袖: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // 前あきのワンピース（B-37〜B-41）: 持ち出し 0（既定）は今までどおり後ろファスナー。入れると前スカートが左右 2 枚になり、
  // ボタンがウエストの縫い目をはさんで同じ間隔で裾の手前まで続く。スカートの見返し、図の前中心とボタン、メモの縫う順番
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "dress"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate(() => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "dress"), v = __cad.toSend(c.values.dress || {}), h = __cad.figHeight("dress");
    const s = __cad.silhouette("dress", v, h), sb = __cad.silhouette("dress", v, h, true), fin = __cad.finishedSizes("dress", c.geo, v);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly || e.getAttribute("aria-disabled") === "true"); };
    const part = (n) => c.geo.parts.find((q) => q.name === n), notch = (n) => ((part(n) || {}).notch || []).length;
    return { names: g.fields.map((x) => x.name), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), notes: s.notes.join(), notesB: sb.notes.join(), lines: [s.line.length, sb.line.length], fin: fin.map((r) => `${r.label}=${Math.round(r.finished)}:${r.note}`).join(), chk: __cad.checks().filter((r) => /ギャザー/.test(r[0])).map((r) => `${r[0]}=${r[1].toFixed(3)}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, fit: c.draft.fit, bOff: off("buttons"), backNotch: notch("DressBackSkirt"), msg: document.getElementById("msg").textContent };
  });
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const mark = async (fw) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", fw); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); const st = await tp.evaluate(() => { const m = __cad.state.marker; return m && { err: m.error || (m.fusible && m.fusible.error) || "", meters: m.meters, fus: m.fusible && m.fusible.meters }; }); await tp.click("[data-tab=pat]"); await settle(tp); return st; };
  const d0 = await look();
  const snap = (q) => JSON.stringify([q.parts, q.fin, q.chk, q.spec, q.notes, q.notesB, q.lines, q.fitinfo, q.backNotch]);
  check(d0.names.includes("front_extension") && d0.names.indexOf("buttons") === d0.names.indexOf("front_extension") + 1 && d0.v.front_extension === 0 && d0.v.buttons === 4 && d0.bOff && d0.fit.dress_buttons == null && /^FrontBodice:2:,BackBodice:2:,Sleeve:2:,FrontFacing:2:2,BackFacing:2:2,DressFrontSkirt:1:,DressBackSkirt:2:$/.test(d0.parts) && /後ろファスナー/.test(d0.notesB) && !/前あき/.test(d0.notes + d0.spec + d0.fitinfo) && d0.spec.includes("後ろ中心を縫い、ファスナーを付ける"), "ワンピースの欄「前あきの持ち出し」は既定で 0（今までどおり後ろファスナー。ボタンの数は使わない欄）", JSON.stringify([d0.names, d0.v.front_extension, d0.v.buttons, d0.bOff, d0.parts, d0.notesB]));
  await setv("front_extension", 1.5);
  const d1 = await look();
  check(d1.perr === "" && !d1.bad && !d1.bOff && d1.v.front_extension === 15 && d1.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,BackFacing:2:2,FrontFacingLong:2:2,DressFrontSkirtHalf:2:,DressBackSkirt:2:,DressSkirtFacing:2:2" && d1.backNotch === d0.backNotch - 1, "前あきのワンピース: 前スカートは左右 2 枚、スカートの見返し（芯 2 枚）、後ろスカートにあき止まりの印なし", d1.perr + " " + d1.parts + " " + d1.backNotch);
  check(d1.fit.dress_buttons.join() === "4,5" && Math.abs(d1.fit.dress_button_pitch - 87.58) < 0.01 && /前あきのボタンは 9 個（身頃 4 個 \+ スカート 5 個、間隔 8\.8 cm。ウエストの縫い目は 2 個のまん中）。いちばん下のボタンから裾までは開きます。後ろ中心は縫い合わせます（ファスナーなし）。/.test(d1.fitinfo), "前あきのワンピース: ボタンは身頃 4 個 + スカート 5 個、間隔 8.8 cm（合わせの文）", d1.fitinfo);
  check(d1.chk === "前スカートのギャザー分量=1.800,後ろスカートのギャザー分量=1.800" && d1.chk === d0.chk && /裾回り=\d+:スカートの裾線の長さ（ボタンを掛けた 1 周）/.test(d1.fin) && d1.fin.replace("（ボタンを掛けた 1 周）", "") === d0.fin, "前あきのワンピース: ギャザー分量と仕上がり寸法（裾回りはボタンを掛けた 1 周）は後ろファスナーのときと同じ", d1.chk + " / " + d1.fin + " / " + d0.fin);
  check(/前あき（ボタン）/.test(d1.notes) && /前あき（ボタン）/.test(d1.notesB) && !/後ろファスナー/.test(d1.notesB) && d1.lines[0] > d0.lines[0] + 9 && d1.lines[1] === d0.lines[1] - 2, "前あきのワンピース: イメージ図の前に前中心の線とボタン、後ろにファスナーなし", JSON.stringify([d1.notes, d1.notesB, d1.lines, d0.lines]));
  check(["前スカート（左右 2 枚）と後ろスカートを脇で縫い、後ろスカートの後ろ中心を縫う（ファスナーは付けない）", "前端から前中心までの持ち出しには寄せない", "前見返しの下の端にスカートの見返しを中表に縫い", "衿ぐり → 前端 → 裾の折り代の線 と続けて縫う", "ボタンは 9 個（身頃 4 個 + スカート 5 個。型紙の印の位置、間隔 8.8 cm）", "いちばん下のボタンから裾までは開けておく"].every((k) => d1.spec.includes(k)) && !/ファスナーを付ける（|見返しで衿ぐりを始末する。/.test(d1.spec), "前あきのワンピース: メモの縫う順番（スカートを付けてから見返しで衿ぐりと前端、ボタン）", d1.spec);
  const dm = await mark("110");
  check(dm && !dm.err && dm.meters > 1.5 && dm.meters < 4 && dm.fus > 0, "前あきのワンピースの用尺（110 cm 幅、接着芯も）", JSON.stringify(dm));
  await setv("buttons", 6);
  const d6 = await look();
  check(d6.perr === "" && d6.fit.dress_buttons[0] === 6 && d6.fit.dress_buttons[1] > 5 && d6.fit.dress_button_pitch < d1.fit.dress_button_pitch && /身頃 6 個/.test(d6.fitinfo), "前あきのワンピース: 身頃のボタンを 6 個にすると間隔が狭くなり、スカートのボタンも増える", d6.perr + " " + d6.fitinfo);
  await setv("buttons", 4);
  await flag("lining", true);
  const dl = await look();
  check(/前あきのワンピースには、まだスカートの裏地を付けられません/.test(dl.perr), "前あきのワンピース: スカートの裏地とは一緒に使えない（理由を言って止める）", dl.perr);
  await flag("lining", false);
  await flag("seam_pocket", true); await flag("sash", true); await setv("skirt_flare", 8);
  const dp = await look();
  check(dp.perr === "" && !dp.bad && /SeamPocketBag:4:/.test(dp.parts) && /Sash:2:/.test(dp.parts) && dp.spec.includes("共布ベルトの 2 枚を後ろ中心で縫い合わせ"), "前あきのワンピース: 裾の広がり・脇ポケット・共布ベルトと一緒に作れる", dp.perr + " " + dp.parts);
  await flag("seam_pocket", false); await flag("sash", false); await setv("skirt_flare", 0);
  await setv("front_extension", 0);
  const db0 = await look();
  check(db0.perr === "" && snap(db0) === snap(d0) && db0.bOff, "前あきの持ち出しを 0 に戻すと元に戻る（後ろファスナー）", db0.perr + " " + db0.parts);
  // 完成形「前あきワンピース」: 婦人・子どもの号で注意なしに作れる（子どもの小さい号は身頃のボタン 3 個）
  const pi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "前あきワンピース"));
  check(pi >= 0 && (await tp.evaluate((i) => __cad.STYLE_PRESETS[i][1], pi)) === "dress", "完成形「前あきワンピース」はワンピース", pi);
  for (const [size, nb] of [["5", 4], ["9", 4], ["15", 4], ["100", 3], ["120", 3], ["150", 4]]) {
    await tp.selectOption("#garment", "dress"); await settle(tp); await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${pi}"]`); await settle(tp);
    const q = await look();
    check(q.perr === "" && !q.bad && q.v.front_extension === 15 && q.v.buttons === nb && q.fit.dress_buttons[0] === nb && q.fit.dress_buttons[1] >= 2 && q.fit.dress_button_pitch >= 50 && q.fit.dress_button_pitch <= 115 && /^FrontBodice:2:,BackBodice:2:,Sleeve:2:,BackFacing:2:2,FrontFacingLong:2:2,DressFrontSkirtHalf:2:,DressBackSkirt:2:,DressSkirtFacing:2:2,SeamPocketBag:4:$/.test(q.parts) && q.chk === "前スカートのギャザー分量=1.500,後ろスカートのギャザー分量=1.500" && (nb === 4 && +size < 100 || /子どもの号に合わせて/.test(q.msg)), `完成形「前あきワンピース」（${size}）: 注意なしで作れる`, JSON.stringify([q.perr, q.v.buttons, q.fit.dress_buttons, q.fit.dress_button_pitch, q.parts, q.chk]));
  }
  check(terrs.length === 0, "前あきのワンピース: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // ワンピースの衿（B-42〜B-46）: 前あきのワンピースにシャツカラー（台衿つき）・フラットカラー・スタンドカラーのどれか 1 つ。
  // 選ばなければ今までどおり。前あきでないときは衿の欄は使わない欄。シャツカラーは台衿のボタンから同じ間隔
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  await tp.selectOption("#garment", "dress"); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const CF = ["shirt_collar", "stand_height", "shirt_collar_width", "point_length", "collar_drop", "flat_collar_width", "collar_height", "collar_rise"], NF = ["neck_v", "neck_wide", "neck_v_back", "neck_square"];
  const look = () => tp.evaluate(([CF, NF]) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === "dress"), v = __cad.toSend(c.values.dress || {}), h = __cad.figHeight("dress");
    const s = __cad.silhouette("dress", v, h), sb = __cad.silhouette("dress", v, h, true);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly || e.getAttribute("aria-disabled") === "true"); };
    const why = (k) => { const e = document.getElementById("un-" + k); return e ? e.textContent : ""; };
    return { group: CF.map((k) => (g.fields.find((f) => f.name === k) || {}).group).join(), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), garm: [s.garm.length, sb.garm.length], lines: [s.line.length, sb.line.length], chk: __cad.checks().filter((r) => /衿/.test(r[0])).map((r) => `${r[0]}=${r[1].toFixed(1)}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, fit: (c.draft || {}).fit || {}, off: CF.concat(NF).filter(off).join(), why: [why("shirt_collar"), why("stand_height"), why("neck_v"), why("collar_rise")], msg: document.getElementById("msg").textContent };
  }, [CF, NF]);
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const mark = async (fw) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", fw); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); const st = await tp.evaluate(() => { const m = __cad.state.marker; return m && { err: m.error || (m.fusible && m.fusible.error) || "", meters: m.meters, fus: m.fusible && m.fusible.meters }; }); await tp.click("[data-tab=pat]"); await settle(tp); return st; };
  const snap = (q) => JSON.stringify([q.parts, q.chk, q.spec, q.garm, q.lines, q.fitinfo]);
  const d0 = await look();
  check(d0.group === Array(8).fill("collar").join() && d0.off === CF.join() && /衿は前あきのときに付けられます/.test(d0.why[0]) && d0.v.shirt_collar === 0 && d0.v.flat_collar_width === 0 && d0.v.collar_height === 0 && d0.fit.dress_collar == null && !/Collar/.test(d0.parts) && d0.garm.join() === "4,4", "ワンピースの衿の欄: 既定は衿なし。前あきでないときは 8 つとも使わない欄（理由つき）", JSON.stringify([d0.group, d0.off, d0.why, d0.parts, d0.garm]));
  await setv("front_extension", 1.5);
  const d1 = await look();
  check(d1.perr === "" && d1.off === "stand_height,shirt_collar_width,point_length,collar_drop,collar_rise" && d1.why[1] === "シャツカラーにするときに使えます" && d1.why[3] === "スタンドカラーを付けるときに使えます" && d1.fit.dress_collar == null && !/Collar/.test(d1.parts) && !/衿は/.test(d1.fitinfo), "前あきにすると衿を選べる（選ぶまでは衿なしのまま）", JSON.stringify([d1.perr, d1.off, d1.why, d1.parts]));
  // シャツカラー（B-42・B-43）
  await flag("shirt_collar", true);
  const ds = await look();
  check(ds.perr === "" && !ds.bad && ds.fit.dress_collar === "shirt" && ds.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,CollarStand:2:1,ShirtCollar:2:1,FrontFacingLong:2:2,DressFrontSkirtHalf:2:,DressBackSkirt:2:,DressSkirtFacing:2:2" && ds.off === "flat_collar_width,collar_height,collar_rise,neck_v,neck_wide,neck_v_back,neck_square" && /衿ぐりは丸首のままです/.test(ds.why[2]), "シャツカラーのワンピース: 台衿と上衿（2 枚ずつ・芯 1 枚）、後ろ見返しなし。ほかの衿と衿ぐりの形の欄は使わない欄", JSON.stringify([ds.perr, ds.parts, ds.off, ds.why]));
  check(ds.fit.dress_buttons.join() === "4,6" && Math.abs(ds.fit.dress_button_pitch - 74.78) < 0.01 && /前あきのボタンは 11 個（台衿 1 個 \+ 身頃 4 個 \+ スカート 6 個、台衿のボタンから同じ間隔で 7\.5 cm。ウエストの縫い目は 2 個のまん中）。.*衿はシャツカラー（台衿と上衿。台衿は前端まで）です。/.test(ds.fitinfo) && ds.fit.dress_button_pitch < d1.fit.dress_button_pitch, "シャツカラーのワンピース: ボタンは台衿 1 個 + 身頃 4 個 + スカート 6 個、台衿から同じ間隔 7.5 cm（合わせの文）", ds.fitinfo);
  check(ds.chk === "衿付けの差（台衿）=0.0,上衿と台衿の差=0.0", "シャツカラーのワンピース: 台衿の付け線は衿ぐりと、上衿は台衿の上辺と同じ長さ（寸法チェック）", ds.chk);
  check(ds.garm.join() === "7,5" && ds.lines[0] === d1.lines[0] + 2 && ds.lines[1] === d1.lines[1], "シャツカラーのワンピース: イメージ図に台衿と上衿、ボタンは台衿から（2 個増える）", JSON.stringify([ds.garm, ds.lines, d1.lines]));
  check(["台衿 2 枚の間に挟んで、台衿の上の線と前の丸みを縫っておく", "シャツカラーなので後ろ見返しはなく、衿ぐりの縫い代は台衿でくるむ", "衿ぐりの出来上がり線の角 → 前端 → 裾の折り代の線 と縫う（左右とも。衿ぐりは縫わない）", "台衿を衿ぐりに付ける: 台衿の 1 枚（身頃の表に付く側）を身頃の衿ぐりに中表に合わせ", "ボタンは 11 個（台衿 1 個 + 身頃 4 個 + スカート 6 個。型紙の印の位置。台衿のボタンから同じ間隔で 7.5 cm）", "着る人の右を上に重ねるときは、印を左右逆に写す"].every((k) => ds.spec.includes(k)) && !/見返しで衿ぐりを始末する。|衿ぐり → 前端 → 裾|衿ぐりに付ける（後ろ見返しはなし）。|台衿の左端（着る人の左）の印に/.test(ds.spec) && ds.spec.indexOf("台衿を衿ぐりに付ける") > ds.spec.indexOf("身頃とスカートをウエストで縫い合わせる"), "シャツカラーのワンピース: メモの縫う順番（前端を見返しで始末してから台衿を付ける）", ds.spec);
  const dm = await mark("110");
  check(dm && !dm.err && dm.meters > 1.5 && dm.meters < 4 && dm.fus > 0, "シャツカラーのワンピースの用尺（110 cm 幅、接着芯も）", JSON.stringify(dm));
  await setv("stand_height", 4); await setv("shirt_collar_width", 5.5);
  const dh = await look();
  check(dh.perr === "" && Math.abs(dh.fit.dress_button_pitch - ds.fit.dress_button_pitch - 5 / 4.5) < 0.01, "台衿を 1 cm 高くすると、ボタンの始まりが 0.5 cm 上がって間隔が少し広がる", dh.perr + " " + dh.fit.dress_button_pitch);
  await setv("stand_height", 3); await setv("shirt_collar_width", 4.5);
  // フラットカラー（B-44）: シャツカラーを切って衿幅を入れる（シャツカラーの間は、ほかの衿の欄は読むだけ = 衿は 1 つ）
  await flag("shirt_collar", false);
  await setv("flat_collar_width", 6);
  const df = await look();
  check(df.perr === "" && !df.bad && df.fit.dress_collar === "flat" && df.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,FlatCollar:2:1,BackFacing:2:2,FrontFacingLong:2:2,DressFrontSkirtHalf:2:,DressBackSkirt:2:,DressSkirtFacing:2:2" && df.fit.dress_buttons.join() === "4,5" && Math.abs(df.fit.dress_button_pitch - d1.fit.dress_button_pitch) < 1e-9 && /^衿付けの差（フラットカラー）=-?[0-2]\.\d$/.test(df.chk) && df.garm.join() === "5,5" && /衿はフラットカラー（丸衿。前中心まで）です。/.test(df.fitinfo) && df.off === "stand_height,shirt_collar_width,point_length,collar_drop,collar_height,collar_rise,neck_v,neck_wide,neck_v_back,neck_square", "フラットカラーのワンピース: 丸衿（2 枚）、見返しは前後とも、ボタンは衿なしの前あきと同じ", JSON.stringify([df.perr, df.parts, df.fit.dress_buttons, df.chk, df.garm, df.off]));
  check(["衿を作っておく（表衿と裏衿を中表に合わせて外回りを縫い、表に返す）。前見返しと後ろ見返しを肩で縫っておく", "衿を身頃の衿ぐりの表に重ねて仮どめする（後ろ中心・肩の合印を合わせる。衿の端は前中心の合印まで）", "衿ぐり（衿を挟む）→ 前端 → 裾の折り代の線 と続けて縫う", "ボタンは 9 個（身頃 4 個 + スカート 5 個。型紙の印の位置、間隔 8.8 cm）"].every((k) => df.spec.includes(k)) && !/台衿|衿を作り、見返しと一緒に衿ぐりに付ける。/.test(df.spec), "フラットカラーのワンピース: メモの縫う順番（衿を身頃と見返しの間に挟む）", df.spec);
  // スタンドカラー（B-44）
  await setv("flat_collar_width", 0); await setv("collar_height", 3.5);
  const dt = await look();
  check(dt.perr === "" && !dt.bad && dt.fit.dress_collar === "stand" && /,Collar:2:1,BackFacing:2:2,FrontFacingLong:2:2,/.test(dt.parts) && Math.abs(dt.fit.collar_residual) < 1 && /衿の付け線は衿ぐりに合わせました/.test(dt.fitinfo) && /衿はスタンドカラー（前中心で突き合わせ。持ち出しには衿が付きません）です。/.test(dt.fitinfo) && dt.garm.join() === "5,5" && dt.spec.includes("前中心から前端までの持ち出しには衿が付かない") && dt.off === "stand_height,shirt_collar_width,point_length,collar_drop,neck_v,neck_wide,neck_v_back,neck_square", "スタンドカラーのワンピース: 衿の付け線を衿ぐりに合わせる。衿は前中心まで", JSON.stringify([dt.perr, dt.parts, dt.fit.collar_residual, dt.garm, dt.off]));
  await setv("facing_width", 0);
  const dn = await look();
  check(dn.perr === "" && !/Facing/.test(dn.parts) && dn.spec.includes("バイアステープを重ねて衿ぐりを縫い") && dn.spec.includes("衿を作っておく（表衿と裏衿を中表に合わせて外回りを縫い、表に返す）。\n"), "スタンドカラーのワンピース: 見返しを作らないときは、衿ぐりをバイアステープで始末する", dn.perr + " " + dn.parts);
  await setv("facing_width", 6);
  // 前あきをやめると衿も付かない（欄の値は残る）。戻すと衿も戻る
  await setv("front_extension", 0);
  const db0 = await look();
  check(db0.perr === "" && snap(db0) === snap(d0) && db0.off === CF.join() && db0.v.collar_height === 0, "前あきの持ち出しを 0 に戻すと衿なしの後ろファスナーに戻る（衿の欄は使わない欄）", db0.perr + " " + db0.parts);
  await setv("front_extension", 1.5);
  const db1 = await look();
  check(snap(db1) === snap(dt), "前あきに戻すと、入れてあったスタンドカラーも戻る", db1.parts);
  await setv("collar_height", 0);
  check(snap(await look()) === snap(d1), "スタンドカラーの高さを 0 にすると衿なしの前あきに戻る");
  // 完成形「シャツワンピース」: 婦人・子どもの号で注意なしに作れる（子どもは小さめの衿、小さい号は身頃のボタン 3 個）
  const pi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "シャツワンピース"));
  check(pi >= 0 && (await tp.evaluate((i) => __cad.STYLE_PRESETS[i][1], pi)) === "dress", "完成形「シャツワンピース」はワンピース", pi);
  for (const [size, nb] of [["5", 4], ["9", 4], ["15", 4], ["100", 3], ["120", 3], ["150", 4]]) {
    await tp.selectOption("#garment", "dress"); await settle(tp); await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${pi}"]`); await settle(tp);
    const q = await look(), kid = +size >= 100;
    check(q.perr === "" && !q.bad && q.v.front_extension === 15 && q.v.shirt_collar === 1 && q.v.buttons === nb && q.v.stand_height === (kid ? 25 : 30) && q.v.shirt_collar_width === (kid ? 35 : 45) && q.v.point_length === (kid ? 50 : 70) && q.fit.dress_collar === "shirt" && q.fit.dress_buttons[0] === nb && q.fit.dress_buttons[1] >= 3 && q.fit.dress_button_pitch >= 55 && q.fit.dress_button_pitch <= 80 && q.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,CollarStand:2:1,ShirtCollar:2:1,FrontFacingLong:2:2,DressFrontSkirtHalf:2:,DressBackSkirt:2:,DressSkirtFacing:2:2,Sash:2:,SeamPocketBag:4:" && q.chk === "衿付けの差（台衿）=0.0,上衿と台衿の差=0.0" && (kid ? /子どもの号に合わせて/.test(q.msg) : /シャツワンピースにしました/.test(q.msg)), `完成形「シャツワンピース」（${size}）: 注意なしで作れる`, JSON.stringify([q.perr, q.v.buttons, q.v.stand_height, q.fit.dress_buttons, q.fit.dress_button_pitch, q.parts, q.chk]));
  }
  check(terrs.length === 0, "ワンピースの衿: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // 切り替えなしのシャツワンピース（B-47〜B-50）: シャツカラーのアイテムの「シャツワンピースにする」で、ウエストの縫い目なしで
  // 丈を 90 cm まで伸ばす。ボタンは台衿から同じ間隔で裾の 15 cm 上まで。両脇の裾にスリット。入れなければ今までどおり
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const SH = "bodice_sleeve_shirt";
  await tp.selectOption("#garment", SH); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate((SH) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === SH), v = __cad.toSend(c.values[SH] || {}), h = __cad.figHeight(SH);
    const s = __cad.silhouette(SH, v, h), sb = __cad.silhouette(SH, v, h, true);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly || e.getAttribute("aria-disabled") === "true"); };
    const why = (k) => { const e = document.getElementById("un-" + k); return e ? e.textContent : ""; };
    const fb = c.draft.pieces.find((q) => q.name === "FrontBodice");
    // ボタンの印（前中心の外 2 mm から内へ 12 mm の横線）と、スリット止まりの合印（脇線から内へ 5 mm の横線）
    const two = (q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][1] === q.pts[1][1];
    const btn = fb.paths.filter((q) => two(q) && Math.abs(q.pts[0][0] + 2) < 1e-6 && Math.abs(q.pts[1][0] - 10) < 1e-6).length;
    const stops = ["FrontBodice", "BackBodice"].map((n) => c.draft.pieces.find((q) => q.name === n).paths.filter((q) => two(q) && Math.abs(Math.abs(q.pts[0][0] - q.pts[1][0]) - 5) < 1e-6 && q.pts[0][1] < -300).length).join();
    const fin = __cad.finishedSizes(SH, c.geo, v);
    return { group: ["shirt_dress", "shirt_side_slit"].map((k) => (g.fields.find((f) => f.name === k) || {}).group).join(), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), lines: [s.line.length, sb.line.length], notes: s.notes.join("|"), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, fit: (c.draft || {}).fit || {}, off: off("shirt_side_slit"), why: why("shirt_side_slit"), msg: document.getElementById("msg").textContent, btn, stops, slitRow: (fin.find((r) => r.label === "脇スリット") || {}).finished, len: (fin.find((r) => r.label === "着丈") || {}).finished };
  }, SH);
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const mark = async (fw) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", fw); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); const st = await tp.evaluate(() => { const m = __cad.state.marker; return m && { err: m.error || (m.fusible && m.fusible.error) || "", meters: m.meters, fus: m.fusible && m.fusible.meters }; }); await tp.click("[data-tab=pat]"); await settle(tp); return st; };
  const snap = (q) => JSON.stringify([q.parts, q.spec, q.lines, q.fitinfo, q.btn, q.stops, q.len]);
  const s0 = await look();
  check(s0.group === "length,length" && s0.v.shirt_dress === 0 && s0.v.shirt_side_slit === 0 && s0.off && /「シャツワンピースにする」を入れると使えます/.test(s0.why) && s0.fit.shirt_dress_buttons == null && !/シャツワンピース/.test(s0.fitinfo + s0.notes), "シャツワンピースの欄: 既定は切（今までのシャツ）。脇スリットは使わない欄（理由つき）", JSON.stringify([s0.group, s0.off, s0.why, s0.notes]));
  // 入れないと丈は 40 cm まで（長くする方法を言って止める）
  await setv("below_waist", 60);
  const e0 = await look();
  check(/ウエストから下の丈は 40 cm までです。それより長くするときは「シャツワンピースにする」を入れてください（90 cm まで）/.test(e0.perr), "シャツワンピースにしないと丈は 40 cm まで（長くする方法を言う）", e0.perr);
  await flag("shirt_dress", true);
  const w0 = await look();
  check(/ボタンの間隔が 12 cm を超えました/.test(w0.perr) && w0.fit.shirt_dress_buttons === 5 && w0.btn === 5, "シャツワンピースにすると丈 60 cm で作れる（ボタン 5 個のままでは間隔が広いと注意）", w0.perr);
  await setv("buttons", 9);
  const s1 = await look();
  check(s1.perr === "" && !s1.bad && s1.fit.shirt_dress_buttons === 9 && s1.btn === 9 && Math.abs(s1.fit.shirt_dress_pitch - 87.39) < 0.01 && /シャツワンピースのボタンは 10 個（台衿 1 個 \+ 身頃 9 個、台衿のボタンから同じ間隔で 8\.7 cm）。いちばん下のボタンは裾の 15 cm 上で、そこから裾までは開きます。ウエストに縫い目はありません。/.test(s1.fitinfo) && Math.abs(s1.len - 980) < 1 && s1.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,CollarStand:2:1,ShirtCollar:2:1,FrontFacingLong:2:2", "シャツワンピース: 身頃のボタン 9 個で台衿から同じ間隔 8.7 cm、着丈 98 cm、パーツはシャツと同じ（合わせの文）", JSON.stringify([s1.perr, s1.fit, s1.btn, s1.len, s1.parts, s1.fitinfo]));
  check(/シャツワンピース（ボタン 10 個）/.test(s1.notes) && s1.lines[0] === 11 + (s0.lines[0] - 5) && s1.lines[1] === s0.lines[1] && s1.spec.includes("ボタンは 10 個（台衿 1 個 + 身頃 9 個。型紙の印の位置。台衿のボタンから同じ間隔で 8.7 cm）。いちばん下のボタンは裾の 15 cm 上で、そこから裾までは開けておく") && !s1.off, "シャツワンピース: イメージ図に前中心の線と台衿からのボタン 10 個、メモのボタンの文。脇スリットの欄が使える", JSON.stringify([s1.notes, s1.lines, s0.lines, s1.off]));
  // 台衿を高くすると、ボタンの始まりが上がって間隔が少し広がる（上衿も一緒に広げる）
  await setv("stand_height", 3.5); await setv("shirt_collar_width", 5);
  const sh = await look();
  check(sh.perr === "" && Math.abs(sh.fit.shirt_dress_pitch - s1.fit.shirt_dress_pitch - 2.5 / 9) < 0.01, "台衿を 0.5 cm 高くすると、間隔が 0.25 / 9 cm 広がる", sh.perr + " " + sh.fit.shirt_dress_pitch);
  await setv("stand_height", 3); await setv("shirt_collar_width", 4.5);
  // 脇スリット（B-49）
  await setv("shirt_side_slit", 15);
  const s2 = await look();
  check(s2.perr === "" && !s2.bad && s2.stops === "1,1" && s1.stops === "0,0" && s2.slitRow === 150 && s2.parts === s1.parts && s2.lines[0] === s1.lines[0] + 2 && s2.lines[1] === s1.lines[1] + 2 && /脇のスリット 15\.0 cm（両脇）/.test(s2.notes), "脇スリット 15 cm: 前後の身頃にスリット止まりの合印、仕上がり寸法の行、イメージ図の両脇（前姿・後ろ姿）", JSON.stringify([s2.perr, s2.stops, s2.slitRow, s2.lines, s1.lines, s2.notes]));
  check(["脇は、裾の側をスリット止まりの合印（裾から 15 cm）まで縫い残し", "脇スリットの見返し: 前後とも、見返し（脇線の外へ出た幅 4 cm + 縫い代）の端の縫い代を折り"].every((k) => s2.spec.includes(k)) && !/裏地の切り欠き|裏地なしのときは/.test(s2.spec) && !/脇スリット/.test(s1.spec), "脇スリット: メモの縫う順番（スリット止まりまで縫い残す・見返しを脇線で折る）", s2.spec);
  await setv("shirt_side_slit", 35);
  const e1 = await look();
  check(/脇スリットの長さは 0（なし）か 10〜31\.0 cm にしてください/.test(e1.perr), "脇スリットは今の丈で作れる長さまで（丈 60 cm で 31 cm）", e1.perr);
  await setv("shirt_side_slit", 15);
  const sm = await mark("110");
  check(sm && !sm.err && sm.meters > 1.6 && sm.meters < 3 && sm.fus > 0, "シャツワンピースの用尺（110 cm 幅、接着芯も）", JSON.stringify(sm));
  // 裾のカーブとは一緒に使えない（欄は読むだけにして、製図には 0 を送る）。戻すとスリットも戻る
  await setv("shirttail", 6);
  const s3 = await look();
  check(s3.perr === "" && s3.off && /裾のカーブとは一緒に使えません/.test(s3.why) && s3.v.shirt_side_slit === 0 && s3.stops === "0,0" && s3.slitRow == null && !/脇スリット/.test(s3.spec), "裾のカーブを入れると脇スリットは使わない欄（スリットなしで作る）", JSON.stringify([s3.perr, s3.off, s3.why, s3.stops]));
  await setv("shirttail", 0);
  check(snap(await look()) === snap(s2), "裾のカーブを 0 に戻すと脇スリットも戻る");
  // 後ろヨークとひだ・表前立てと一緒でも作れる（ヨークで切った後ろ身頃の脇にもスリット）
  await setv("shirt_yoke", 7); await setv("back_pleat", 2); await flag("front_placket", true);
  const s4 = await look();
  check(s4.perr === "" && !s4.bad && s4.stops === "1,1" && /ShirtYoke:4:/.test(s4.parts) && /FrontPlacket:1:/.test(s4.parts) && s4.btn === 9 && s4.spec.includes("表前立てにボタンホール（縦、印の位置）を作り、右前（見返しのある方）のボタン付けの印にボタンを付ける。ボタンは 10 個（台衿 1 個 + 身頃 9 個"), "シャツワンピース: 後ろヨーク・ひだ・表前立てと一緒に作れる（スリットとボタンはそのまま）", JSON.stringify([s4.perr, s4.stops, s4.parts, s4.btn]));
  await flag("front_placket", false); await setv("back_pleat", 0); await setv("shirt_yoke", 0);
  // 切ると今までのシャツに戻る（丈は 40 cm まで。スリットは使わない欄）
  await flag("shirt_dress", false);
  const e2 = await look();
  check(/シャツワンピースにする/.test(e2.perr), "シャツワンピースを切ると、丈 60 cm は作れない（理由を言う）", e2.perr);
  await setv("below_waist", 0); await setv("buttons", 5);
  const s5 = await look();
  check(snap(s5) === snap(s0) && s5.off && s5.v.shirt_side_slit === 0, "丈とボタンを戻すと、はじめのシャツと同じ（脇スリットの値は残るが使わない）", s5.perr + " " + s5.parts);
  // 完成形「ストレートシャツワンピース」: 婦人・紳士・子どもの号で注意なしに作れる（子どもはひざ丈 = 身長 × 0.28・ボタン 6 個・スリットなし）
  const pi = await tp.evaluate(() => __cad.STYLE_PRESETS.findIndex((x) => x[0] === "ストレートシャツワンピース"));
  const grp = await tp.evaluate((i) => { let e = document.querySelector(`[data-style="${i}"]`); while (e && !e.classList.contains("sg")) e = e.previousElementSibling; return e ? e.textContent : ""; }, pi);
  check(pi === 48 && (await tp.evaluate((i) => __cad.STYLE_PRESETS[i][1], pi)) === SH && grp === "ワンピース", "完成形「ストレートシャツワンピース」はシャツカラーのアイテムで、ワンピースの所に並ぶ", JSON.stringify([pi, grp]));
  for (const size of ["5", "9", "15", "M", "XXL", "100", "130", "150"]) {
    await tp.selectOption("#garment", SH); await settle(tp); await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${pi}"]`); await settle(tp);
    const q = await look(), kid = +size >= 100, below = kid ? Math.round(0.28 * +size * 10 / 5) * 5 : 600, nb = kid ? 6 : 9;
    check(q.perr === "" && !q.bad && q.v.shirt_dress === 1 && q.v.below_waist === below && q.v.buttons === nb && q.btn === nb && q.fit.shirt_dress_buttons === nb && q.fit.shirt_dress_pitch >= 55 && q.fit.shirt_dress_pitch <= 100 && q.v.shirt_side_slit === (kid ? 0 : 150) && q.stops === (kid ? "0,0" : "1,1") && q.v.shirttail === 0 && q.v.dartless === 1 && /^FrontBodice:[12]:,BackBodice:[12]:,ShirtYoke:[24]:,Sleeve:2:,/.test(q.parts) && /ChestPocket:1:$/.test(q.parts) && (kid ? /子どもの号に合わせて/.test(q.msg) && /脇スリットは丈が短いので付けません/.test(q.msg) : /ストレートシャツワンピースにしました/.test(q.msg)), `完成形「ストレートシャツワンピース」（${size}）: 注意なしで作れる`, JSON.stringify([q.perr, q.v.below_waist, q.v.buttons, q.fit, q.stops, q.parts, q.msg.slice(0, 40)]));
  }
  check(terrs.length === 0, "シャツワンピース: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // 開衿（オープンカラー、仮の決め B-51〜B-57）: シャツカラーのアイテムの衿を、台衿のない一枚衿にする。
  // 既定は切で今までのシャツ。入れると 台衿・上衿 → 衿 1 枚、1 個目のボタンが折り返り止まり。ボタンダウン・表前立ては使わない欄
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const SH = "bodice_sleeve_shirt";
  await tp.selectOption("#garment", SH); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate((SH) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === SH), raw = c.values[SH] || {}, v = __cad.toSend(raw), h = __cad.figHeight(SH);
    const s = __cad.silhouette(SH, v, h), sb = __cad.silhouette(SH, v, h, true);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const off = (k) => { const e = document.getElementById("f-" + k); return !!e && (e.disabled || e.readOnly || e.getAttribute("aria-disabled") === "true"); };
    const why = (k) => { const e = document.getElementById("un-" + k); return e ? e.textContent : ""; };
    const name = (k) => document.getElementById("f-" + k).closest("label").querySelector("span").textContent;
    const fb = ((c.draft || {}).pieces || []).find((q) => q.name === "FrontBodice");
    // ボタンの印（前中心の外 2 mm から内へ 12 mm の横線）の高さ（上から）
    const btn = fb ? fb.paths.filter((q) => q.role === "Notch" && q.pts.length === 2 && q.pts[0][1] === q.pts[1][1] && Math.abs(q.pts[0][0] + 2) < 1e-6 && Math.abs(q.pts[1][0] - 10) < 1e-6).map((q) => q.pts[0][1]).sort((a, b) => b - a) : [];
    const fin = __cad.finishedSizes(SH, c.geo, v), f = (l) => (fin.find((r) => r.label === l) || {}).finished;
    return { fields: ["open_collar", "open_collar_first"].map((k) => { const x = g.fields.find((q) => q.name === k); return x ? `${x.group}:${x.unit}:${x.default}` : ""; }).join(), v, raw, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], notes: s.notes.join("|"), notesB: sb.notes.join("|"), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fitinfo: document.getElementById("fitinfo").textContent, fit: (c.draft || {}).fit || {}, offs: ["open_collar_first", "collar_drop", "button_down", "front_placket", "stand_height", "shirt_collar_width", "point_length"].filter(off).join(), whyFirst: why("open_collar_first"), whyPlk: why("front_placket"), names: [name("stand_height"), name("shirt_collar_width")].join("|"), msg: document.getElementById("msg").textContent, btn, chk: __cad.checks().filter((x) => /衿/.test(x[0])).map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(1)}`).join(), collarW: f("衿の幅（後ろ中心）"), firstRow: f("1 個目のボタン"), toggle: (__cad.SHAPE_TOGGLES.find((t) => t[0] === "open_collar") || [])[1] };
  }, SH);
  const flag = async (id, on) => { if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const snap = (q) => JSON.stringify([q.parts, q.spec, q.shapes, q.fitinfo, q.btn, q.names, q.chk]);
  const o0 = await look();
  check(o0.fields === "collar:flag:0,collar:mm:80" && o0.v.open_collar === 0 && o0.offs === "open_collar_first" && /「開衿（オープンカラー）にする」を入れると使えます/.test(o0.whyFirst) && o0.fit.open_collar == null && /CollarStand:2:1,ShirtCollar:2:1/.test(o0.parts) && o0.names === "台衿の高さ|上衿の幅" && !/開衿/.test(o0.fitinfo + o0.notes + o0.spec) && o0.collarW == null && (o0.toggle || []).join() === "CollarStand,ShirtCollar,OpenCollar", "開衿の欄: 既定は切（今までのシャツ）。1 個目のボタンは使わない欄（理由つき）", JSON.stringify([o0.fields, o0.offs, o0.whyFirst, o0.parts, o0.names]));
  await flag("open_collar", true);
  const o1 = await look();
  check(o1.perr === "" && !o1.bad && o1.parts === "FrontBodice:2:,BackBodice:2:,Sleeve:2:,OpenCollar:2:1,FrontFacingLong:2:2" && o1.fit.open_collar.width === 75 && o1.fit.open_collar.first === 80 && Math.abs(o1.fit.open_collar.attach - o1.fit.open_collar.neck) < 0.5 && o1.chk === "衿付けの差（開衿）=0.0", "開衿にする: 台衿と上衿の代わりに衿 1 枚（2 枚裁ち・芯 1 枚）。後ろ見返しなし。付け線は衿ぐりと同じ長さ（寸法チェック）", JSON.stringify([o1.perr, o1.parts, o1.fit.open_collar, o1.chk]));
  check(o1.btn.length === 5 && o0.btn.length === 5 && Math.abs(o0.btn[0] - o1.btn[0] - 20) < 1e-6 && o1.btn[4] === o0.btn[4] && o1.firstRow === 80 && o1.collarW === 75 && /開衿（オープンカラー）: 衿は台衿のない 1 枚で、後ろ中心の幅は 7\.5 cm（衿腰 \+ 衿幅）。付け線は 19\.8 cm（片側）で、衿ぐりの後ろ中心から前中心まで（19\.8 cm）に付きます（持ち出しには付きません）。1 個目のボタンは衿ぐりの前中心から 8\.0 cm 下で、そこから上は見返しごと外へ折り返します。/.test(o1.fitinfo), "開衿: 1 個目のボタンは衿ぐりから 8 cm 下（今までより 2 cm 下）、いちばん下は同じ。合わせの文と仕上がり寸法の行", JSON.stringify([o1.btn, o0.btn, o1.firstRow, o1.collarW, o1.fitinfo]));
  check(o1.names === "衿腰（開衿の、折り返り線から付け線まで）|衿幅（開衿の、折り返って見える幅）" && o1.offs === "collar_drop,button_down,front_placket" && /開衿では使いません/.test(o1.whyPlk), "開衿: 台衿・上衿の欄の名前が衿腰・衿幅に変わる。上衿の反り・ボタンダウン・表前立ては使わない欄", JSON.stringify([o1.names, o1.offs, o1.whyPlk]));
  check(/開衿（オープンカラー）/.test(o1.notes) && /開衿（オープンカラー）/.test(o1.notesB) && o1.shapes[0] === o0.shapes[0] + 1 && o1.shapes[1] === o0.shapes[1] + 1 && o1.shapes[2] === o0.shapes[2] && o1.shapes[3] === o0.shapes[3], "開衿: イメージ図（前姿はラペルと衿が左右に 2 つずつ・前中心の線、後ろ姿は折り返った衿）", JSON.stringify([o1.notes, o1.shapes, o0.shapes]));
  check(["開衿の衿を作る: 表衿（接着芯を貼った方）と裏衿を中表に合わせ", "肩から肩（後ろ衿ぐり）は裏衿だけを、衿ぐりにしつけで留める", "見返しを身頃と中表に合わせて衿を挟み", "後ろ衿ぐりの縫い代を衿の中へ倒し", "開衿の 1 個目のボタンは衿ぐりの前中心から 8.0 cm 下（折り返り止まり。型紙の印の位置）。そこから上は折り返すので、ボタンは付けない"].every((k) => o1.spec.includes(k)) && !/台衿|上衿/.test(o1.spec) && /台衿/.test(o0.spec), "開衿: メモの縫う順番（衿を作る・仮に留める・見返しで挟む・後ろ衿ぐりを衿の中へ・1 個目のボタン）。台衿の文は出ない", o1.spec);
  // 衿の大きさは 台衿の高さ・上衿の幅の欄から。1 個目のボタンを下げすぎると止める（ウエスト丈では間隔が狭くなる）
  await setv("stand_height", 2.5); await setv("shirt_collar_width", 3.5);
  const o2 = await look();
  check(o2.perr === "" && o2.fit.open_collar.width === 60 && o2.collarW === 60, "開衿: 衿腰 2.5 + 衿幅 3.5 で後ろ中心の幅 6 cm", JSON.stringify([o2.perr, o2.fit.open_collar]));
  await setv("stand_height", 3); await setv("shirt_collar_width", 4.5);
  await setv("open_collar_first", 12);
  const e0 = await look();
  check(/ボタンの間が 4 cm より狭くなります/.test(e0.perr) && /「開衿の 1 個目のボタン」を小さくするか、丈を長くしても直せます/.test(e0.perr), "開衿: ウエスト丈で 1 個目を 12 cm 下げると止める（直し方を言う）", e0.perr);
  await setv("below_waist", 20);
  const o3 = await look();
  check(o3.perr === "" && Math.abs(o0.btn[0] - o3.btn[0] - 60) < 1e-6 && o3.firstRow === 120 && /12\.0 cm 下/.test(o3.fitinfo), "開衿: 腰丈 20 cm なら 1 個目を 12 cm 下にできる", JSON.stringify([o3.perr, o3.btn, o3.firstRow]));
  await setv("open_collar_first", 16);
  const e1 = await look();
  check(/開衿の 1 個目のボタンは、衿ぐりから 4〜15 cm 下にしてください/.test(e1.perr), "開衿: 1 個目のボタンは 4〜15 cm", e1.perr);
  await setv("open_collar_first", 8);
  await setv("facing_width", 0);
  const e2 = await look();
  check(/開衿には前見返しが要ります/.test(e2.perr), "開衿: 見返し幅 0 では作れない（理由を言う）", e2.perr);
  await setv("facing_width", 5);
  // 後ろヨーク・ひだ・裾のカーブ・胸ポケットと一緒に作れる
  await setv("shirt_yoke", 7); await setv("back_pleat", 2); await setv("shirttail", 4); await flag("chest_pocket", true);
  const o4 = await look();
  check(o4.perr === "" && !o4.bad && /ShirtYoke:4:/.test(o4.parts) && /OpenCollar:2:1/.test(o4.parts) && /ChestPocket:1:/.test(o4.parts) && !/BackFacing|CollarStand/.test(o4.parts) && o4.chk === "衿付けの差（開衿）=0.0", "開衿: 後ろヨーク・ひだ・裾のカーブ・胸ポケットと一緒に作れる", JSON.stringify([o4.perr, o4.parts, o4.chk]));
  await setv("shirttail", 0); await setv("back_pleat", 0); await setv("shirt_yoke", 0); await flag("chest_pocket", false);
  // シャツワンピースと一緒に（B-54）: 1 個目から同じ間隔で裾の 15 cm 上まで。台衿の 1 個を足さない
  await flag("shirt_dress", true); await setv("below_waist", 60); await setv("buttons", 9);
  const o5 = await look();
  check(o5.perr === "" && !o5.bad && o5.fit.shirt_dress_buttons === 9 && o5.btn.length === 9 && Math.abs(o5.btn[0] - o1.btn[0]) < 1e-6 && Math.abs((o5.btn[0] - o5.btn[8]) / 8 - o5.fit.shirt_dress_pitch) < 1e-6 && /シャツワンピースのボタンは 9 個（1 個目の折り返り止まりから同じ間隔で \d+\.\d cm）。いちばん下のボタンは裾の 15 cm 上で/.test(o5.fitinfo) && /シャツワンピース（ボタン 9 個）/.test(o5.notes) && o5.spec.includes("ボタンは 9 個（型紙の印の位置。1 個目から同じ間隔で") && !/台衿 1 個/.test(o5.fitinfo + o5.spec) && !/台衿/.test(o5.spec), "開衿のシャツワンピース: ボタン 9 個を 1 個目から同じ間隔で（台衿の 1 個を足さない。合わせの文・イメージ図・メモ）", JSON.stringify([o5.perr, o5.fit, o5.btn, o5.fitinfo, o5.notes]));
  await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", "110"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker);
  const om = await tp.evaluate(() => { const m = __cad.state.marker; return m && { err: m.error || (m.fusible && m.fusible.error) || "", meters: m.meters, fus: m.fusible && m.fusible.meters }; });
  await tp.click("[data-tab=pat]"); await settle(tp);
  check(om && !om.err && om.meters > 1.6 && om.meters < 3 && om.fus > 0, "開衿のシャツワンピースの用尺（110 cm 幅、接着芯も）", JSON.stringify(om));
  await flag("shirt_dress", false); await setv("below_waist", 0); await setv("buttons", 5);
  check(snap(await look()) === snap(o1), "丈とボタンを戻すと、はじめの開衿のシャツと同じ");
  // 表前立てを入れたシャツを開衿にすると、表前立ては使わない欄（値は残り、製図には「なし」を送る）。切ると戻る
  await flag("open_collar", false);
  check(snap(await look()) === snap(o0), "開衿を切ると、はじめのシャツと同じ");
  await flag("front_placket", true);
  const p0 = await look();
  await flag("open_collar", true);
  const p1 = await look();
  check(/FrontPlacket:1:/.test(p0.parts) && p1.perr === "" && p1.raw.front_placket === 1 && p1.v.front_placket === 0 && !/FrontPlacket/.test(p1.parts) && p1.parts === o1.parts, "表前立てつきのシャツを開衿にすると、表前立てなしで作る（値は残る）", JSON.stringify([p0.parts, p1.perr, p1.parts]));
  await flag("open_collar", false);
  check((await look()).parts === p0.parts, "開衿を切ると表前立てが戻る");
  await flag("front_placket", false);
  // 完成形「開衿シャツ」「パジャマの上着」: 婦人・紳士・子どもの号で注意なしに作れる（1 個目のボタンは 8・9・6 cm 下、子どもは小さめの衿）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const grpOf = (i) => tp.evaluate((i) => { let e = document.querySelector(`[data-style="${i}"]`); while (e && !e.classList.contains("sg")) e = e.previousElementSibling; return e ? e.textContent : ""; }, i);
  const [ci, pj] = [names.indexOf("開衿シャツ"), names.indexOf("パジャマの上着")];
  check(ci === 51 && pj === 52 && await grpOf(ci) === "トップス" && await grpOf(pj) === "トップス", "完成形「開衿シャツ」「パジャマの上着」はトップスの所に並ぶ", JSON.stringify([ci, pj]));
  for (const [pi, nm] of [[ci, "開衿シャツ"], [pj, "パジャマの上着"]]) for (const size of ["5", "9", "15", "S", "XXL", "100", "130", "150"]) {
    await tp.selectOption("#garment", SH); await settle(tp); await tp.selectOption("#size", size); await settle(tp);
    await tp.click(`[data-style="${pi}"]`); await settle(tp);
    const q = await look(), kid = +size >= 100, men = /^[SMLX]/.test(size), first = kid ? 60 : men ? 90 : 80, camp = pi === ci;
    const row = await tp.evaluate(([SH, size]) => __cad.state.meta.garments.find((g) => g.id === SH).sizes.find((r) => r.name === size).values, [SH, size]);
    const sl = camp ? (kid ? Math.round(0.55 * row.sleeve_length / 5) * 5 : men ? 270 : 250) : (row.sleeve_length || 550);
    check(q.perr === "" && !q.bad && q.v.open_collar === 1 && q.v.open_collar_first === first && q.fit.open_collar.first === first && q.fit.open_collar.width === (kid ? 60 : 75) && q.v.front_placket === 0 && q.v.button_down === 0 && q.v.cuff_height === 0 && q.v.shirttail === 0 && q.v.dartless === 1 && q.v.sleeve_length === sl && q.v.buttons === (men ? 7 : 5) && q.btn.length === (men ? 7 : 5) && (camp ? /ShirtYoke:[24]:/.test(q.parts) : !/ShirtYoke/.test(q.parts)) && /OpenCollar:2:1/.test(q.parts) && /ChestPocket:1:/.test(q.parts) && !/CollarStand|ShirtCollar|FrontPlacket|Cuff|BackFacing/.test(q.parts) && q.chk === "衿付けの差（開衿）=0.0" && (kid ? /子どもの号に合わせて/.test(q.msg) && /ひも・リボンなし/.test(q.msg) : q.msg.startsWith(`${nm}にしました`)), `完成形「${nm}」（${size}）: 注意なしで作れる`, JSON.stringify([q.perr, q.v.open_collar_first, q.v.sleeve_length, sl, q.v.buttons, q.btn.length, q.fit.open_collar, q.parts, q.chk, q.msg.slice(0, 60)]));
  }
  check(terrs.length === 0, "開衿: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // フレンチスリーブのトップス・チュニック（F-01〜F-20）: 身頃から続いた短い袖。前後の身頃と衿ぐりの見返しだけ。
  // あきなしでかぶれるかを頭まわりで確かめ、狭い衿ぐりは後ろあき（ボタンとループ）。子どもの号は後ろあきつき
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const FR = "french";
  await tp.selectOption("#garment", FR); await settle(tp);
  await tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  const look = () => tp.evaluate((FR) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === FR), v = __cad.toSend(c.values[FR] || {}), h = __cad.figHeight(FR);
    const s = __cad.silhouette(FR, v, h), sb = __cad.silhouette(FR, v, h, true), fin = __cad.finishedSizes(FR, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    return { names: g.fields.map((x) => x.name), units: [...new Set(g.fields.map((x) => x.unit))].join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), darts: c.geo.parts.map((q) => (q.darts || []).length).join(""), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "ヒップ", "裾回り", "着丈", "裄丈", "袖口の一周", "衿ぐりの一周", "頭を通す開き", "後ろあき"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), style: c.style || "", msg: document.getElementById("msg").textContent };
  }, FR);
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const CHK = "前後の脇線の差=0.00,前後の肩線の差=0.00,前後の袖口の差=0.00,前の衿ぐりと見返しの差=0.00,後ろの衿ぐりと見返しの差=0.00,見返しの肩の差=0.00";
  const PARTS = "FrenchFront:1:,FrenchBack:1:,FrenchFrontFacing:1:1,FrenchBackFacing:1:1";
  const r = await look();
  check(r.ja === "フレンチスリーブのトップス・チュニック" && r.names.join() === "bust,hip,shoulder_width,back_length,head,below_waist,bust_ease,hip_ease,seam_allowance,hem_allowance,french_neck_width,french_neck_front,french_neck_back,french_slit,french_sleeve,french_drop,french_flare,french_front_drop" && r.units === "mm" && r.rows === "wwwwwwkkkkkk" && [r.v.head, r.v.below_waist, r.v.bust_ease, r.v.french_neck_width, r.v.french_neck_front, r.v.french_neck_back, r.v.french_slit, r.v.french_sleeve, r.v.french_drop, r.v.french_front_drop].join() === "560,200,160,130,100,30,0,50,30,15" && r.perr === "" && r.offs === "", "フレンチスリーブの欄と既定（婦人と子どもの号、後ろあきなし、使えない欄なし）", JSON.stringify([r.names, r.units, r.rows, r.v, r.perr, r.offs]));
  check(r.parts === PARTS && r.darts === "0000" && r.chk === CHK, "フレンチスリーブのパーツ（身頃と見返し 1 枚ずつ、見返しに芯。脇・肩・袖口・衿ぐりが合う）", r.parts + " " + r.darts + " " + r.chk);
  check(r.notes === "丈 20.0 cm（ウエストから）,裾まわり 103 cm,フレンチスリーブ・あきなし" && r.notesB === "後ろ姿,丈 20.0 cm（ウエストから）,裾まわり 103 cm,フレンチスリーブ・あきなし" && r.shapes.join() === "1,0,1,0" && !r.bad, "フレンチスリーブのイメージ図（袖が続いた身頃、前後）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "バスト,ヒップ,裾回り,着丈,裄丈,肩の縫い目,袖口の一周,衿ぐりの一周,頭を通す開き" && r.f.slice(0, 8).join() === "990,1030,1034,573,248,426,598,598" && r.ease === "バスト:160:normal,ヒップ:120:normal", "フレンチスリーブの仕上がり寸法（バスト + 16 cm、袖口 42.6 cm、開き 59.8 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/頭を通す開きは 59\.8 cm（衿ぐりの一周 59\.8 cm。頭まわり \+ 2 cm = 58\.0 cm 以上）。あきはなく、かぶって着ます。袖口の一周は 42\.6 cm、前後の肩は 11\.3 cm・脇は 33\.7 cm で同じ長さです。/.test(r.fit), "フレンチスリーブの合わせの文（開き・袖口・肩と脇）", r.fit);
  check(/接着芯を貼る/.test(r.spec) && /前後の肩を縫う/.test(r.spec) && /身頃と見返しを中表に合わせ（肩の縫い目と前後の中心の合印を合わせる）/.test(r.spec) && /袖口を始末する/.test(r.spec) && /前後の脇を、袖口から裾まで続けて縫う/.test(r.spec) && /前下がり/.test(r.spec) && /着方: あきはないので、頭からかぶって着る/.test(r.spec) && !/ファスナー|袖を付ける|袖山|後ろあきのループ|子ども服の安全/.test(r.spec), "フレンチスリーブの縫う順番（肩・見返し・袖口・脇・裾。袖付けなし）", r.spec);
  // 頭が通らない衿ぐりは断り、要る後ろあきの長さを言う。言われた長さを入れると作れる
  await setv("french_neck_width", 9); await setv("french_neck_front", 7.5);
  const e1 = await look();
  const need = (e1.perr.match(/後ろあきの長さを ([\d.]+) cm 以上/) || [])[1];
  check(/頭を通す開きが 4\d\.\d cm で、頭まわり \+ 2 cm（58\.0 cm）に足りません/.test(e1.perr) && Number(need) >= 6, "フレンチスリーブ: 狭い衿ぐりは断る（要る後ろあきの長さを言う）", e1.perr);
  await setv("french_slit", need);
  const s1 = await look();
  check(s1.perr === "" && s1.darts === "0101" && s1.parts === PARTS && s1.chk === CHK && s1.f[8] === Number(need) * 10 && s1.f[7] >= 580 && /フレンチスリーブ・後ろあき（ボタン）/.test(s1.notesB) && s1.shapes.join() === "1,0,1,2" && !s1.bad, "フレンチスリーブ: 後ろあき（後ろ身頃と後ろ見返しに切り込みの線、後ろ姿にあきとボタン）", JSON.stringify([s1.perr, s1.darts, s1.f, s1.notesB, s1.shapes]));
  check(new RegExp(`\\+ 後ろあき ${Number(need).toFixed(1)} cm × 2`).test(s1.fit) && /ボタン 1 個（直径 1 cm くらい）と糸ループで留めます/.test(s1.fit) && /後ろあきのループを作る/.test(s1.spec) && /細い V の形に縫う/.test(s1.spec) && /ボタンを 1 個付ける/.test(s1.spec) && /着方: 後ろあきのボタンを外して/.test(s1.spec), "フレンチスリーブ: 後ろあきの合わせの文と縫う順番（ループ・V に縫う・ボタン）", s1.fit + " / " + s1.spec.slice(0, 300));
  // 5 mm 短い後ろあきは断る。腕が通らない袖口も断る
  await setv("french_slit", Number(need) - 0.5);
  const e2 = await look();
  check(/頭を通す開きが .*に足りません/.test(e2.perr), "フレンチスリーブ: 足りない後ろあきは断る", e2.perr);
  await setv("french_slit", 0); await setv("french_neck_width", 13); await setv("french_neck_front", 10);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.darts]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.darts]), "フレンチスリーブ: 欄を戻すと最初と同じ", JSON.stringify([back.f, back.perr]));
  await setv("head", 60);
  const e3 = await look();
  check(/頭まわり \+ 2 cm（62\.0 cm）に足りません/.test(e3.perr), "フレンチスリーブ: 頭まわりを大きくすると、既定の衿ぐりでは足りない", e3.perr);
  await setv("head", 56);
  await setv("french_sleeve", 11); await setv("french_drop", 1);
  const w1 = await look();
  check(/腕を上げにくい/.test(w1.perr), "フレンチスリーブ: 長い袖と高い袖ぐりの底は注意", w1.perr);
  await setv("french_sleeve", 5); await setv("french_drop", 3);
  // チュニック: 丈を伸ばして裾を広げる。用尺は広げた 110 cm 幅と、二つ折り（身頃を輪に）。接着芯は見返しだけ
  await setv("below_waist", 45); await setv("french_flare", 4);
  const t1 = await look();
  check(t1.perr === "" && t1.f[3] === 823 && t1.f[2] > t1.f[1] && t1.notes === "丈 45.0 cm（ウエストから）,裾まわり " + Math.round(t1.f[2] / 10) + " cm,フレンチスリーブ・あきなし" && t1.chk === CHK && !t1.bad, "チュニック: 丈 45 cm・裾の広がり（着丈 82.3 cm、裾回りはヒップより広い）", JSON.stringify([t1.perr, t1.f, t1.notes]));
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", fus: m.fusible ? m.fusible.meters : null, fusErr: (m.fusible || {}).error || "", txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters > 0.8 && m1.meters <= 2 && !m1.err && m1.fus > 0 && m1.fus <= 0.3 && !m1.fusErr && m2.meters > 0.5 && m2.meters <= 2 && /FrenchFront/.test(m2.auto) && /FrenchBack/.test(m2.auto) && !m2.err && /接着芯/.test(m1.txt), "フレンチスリーブの用尺（広げた 110 cm 幅、二つ折りの 150 cm 幅は身頃を輪に。接着芯は見返し）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ: 婦人の号で当たる。子どもの号では、衿ぐりが狭く後ろあきつき（号の値）で、安全のひとことが出る
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("フレンチスリーブのブラウス") === 49 && pi("フレンチスリーブのチュニック") === 50 && await tp.evaluate(() => [...document.querySelectorAll("#styles .sg")].find((e) => e.textContent === "トップス") && document.querySelector('[data-style="49"]').compareDocumentPosition([...document.querySelectorAll("#styles .sg")].find((e) => e.textContent === "ジャケット")) & 4) , "完成形は 72（フレンチスリーブの 2 つはトップスの所）", names.length + " " + pi("フレンチスリーブのブラウス"));
  await tp.click(`[data-style="${pi("フレンチスリーブのチュニック")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.below_waist === 450 && p1.v.french_flare === 40 && p1.v.french_slit === 0 && /フレンチスリーブのチュニックにしました/.test(p1.msg), "完成形「フレンチスリーブのチュニック」（丈 45 cm・裾の広がり 4 cm）", JSON.stringify([p1.perr, p1.v, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("フレンチスリーブのブラウス")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /フレンチスリーブのブラウスにしました/.test(p2.msg), "完成形「フレンチスリーブのブラウス」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  const kids = [];
  for (const sz of ["100", "110", "120", "130", "140", "150"]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("フレンチスリーブのチュニック")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("フレンチスリーブのブラウス")}"]`); await settle(tp);
    const k2 = await look();
    const ok = k0.perr === "" && k0.v.french_slit >= 70 && k0.v.french_slit <= 85 && k0.v.bust_ease === 120 && k0.v.french_sleeve === 30 && k0.darts === "0101" && k0.chk === CHK && k0.f[7] >= k0.v.head + 20 && k0.offs === "" && !k0.bad
      && /子ども服の安全: 後ろあきのボタンは、取れて口に入れないようにしっかり付ける/.test(k0.spec) && /結ぶひも・リボン・垂れ下がる端は付けない/.test(k0.spec) && /後ろあき（ボタン）/.test(k0.notes)
      && k1.perr === "" && k1.v.below_waist === 2 * Number(sz) && k1.v.french_flare === 30 && k1.v.french_slit === k0.v.french_slit && /子どもの号に合わせて/.test(k1.msg)
      && k2.perr === "" && k2.v.below_waist === k0.v.below_waist && (k2.v.french_flare || 0) === 0 && JSON.stringify(k2.f) === JSON.stringify(k0.f);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.v, k0.darts, k0.f, k1.perr, k1.v.below_waist, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(kids.length === 0, "子どものフレンチスリーブ: 6 つの号で、後ろあきつき（頭が通る）・安全のひとこと・完成形 2 つが当たる", kids.join(" / "));
  // 子どもの 120: 号の値
  await tp.selectOption("#size", "120"); await settle(tp);
  const k = await look();
  check([k.v.bust, k.v.hip, k.v.shoulder_width, k.v.back_length, k.v.head, k.v.below_waist, k.v.bust_ease, k.v.french_neck_width, k.v.french_neck_front, k.v.french_neck_back, k.v.french_slit, k.v.french_sleeve, k.v.french_drop, k.v.french_front_drop].join() === "600,650,300,280,525,170,120,85,60,20,80,30,20,5", "子どものフレンチスリーブ 120: 号の値（頭まわり 52.5 cm、後ろあき 8 cm）", JSON.stringify(k.v));
  // 婦人の号へ戻すと、後ろあきなしの広い衿ぐりに戻る。PDF・DXF・SVG も出る
  await tp.selectOption("#size", "9"); await settle(tp);
  const a = await look();
  check(a.v.french_slit === 0 && a.v.french_neck_width === 130 && a.v.bust_ease === 160 && a.darts === "0000" && a.perr === "" && JSON.stringify(a.f) === JSON.stringify(r.f), "フレンチスリーブ: 婦人の号に戻すと、後ろあきなしの既定に戻る", JSON.stringify([a.v, a.darts, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: ["FRENCH SLEEVE FRONT", "FRENCH SLEEVE BACK", "FRONT NECK FACING", "BACK NECK FACING"].every((t) => dxf.dxf.includes(t)) };
  });
  check(out.pdfOk && out.pages >= 6 && out.dxfOk && out.layers && out.labels, "フレンチスリーブの PDF・DXF（4 パーツ）", JSON.stringify(out));
  // グレーディング: 婦人の 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), "フレンチスリーブのグレーディング（婦人 6 号）", gr.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 使い方に項目がある
  check(await tp.evaluate(() => /フレンチスリーブのトップス・チュニック: アイテム/.test(document.body.innerHTML)), "使い方にフレンチスリーブの項目");
  check(terrs.length === 0, "フレンチスリーブ: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // エプロン（E-01〜E-20）: 平らな本体とひも。既定は結ぶひものない「後ろで交差する肩ひも」。首ひもと腰ひも・腰エプロンは
  // 欄で選ぶ（既定は切）。子どもの号では、結ぶひもを使う 2 つの欄は選べず、完成形も交差する肩ひもに差し替える
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const AP = "apron";
  await tp.selectOption("#garment", AP); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((AP) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === AP), v = __cad.toSend(c.values[AP] || {}), h = __cad.figHeight(AP);
    const s = __cad.silhouette(AP, v, h), sb = __cad.silhouette(AP, v, h, true), fin = __cad.finishedSizes(AP, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").map((x) => `${x.name}:${x.default}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, raw: c.values[AP] || {}, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), curves: (c.geo.parts[0].curves || []).length, notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["本体の幅", "丈", "着丈", "胸当ての幅", "肩ひもの長さ", "首ひもの長さ", "ベルトの長さ", "腰ひもの長さ", "頭を通す輪"].map(f), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, kind: (c.draft.fit || {}).apron_kind, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), style: c.style || "", msg: document.getElementById("msg").textContent };
  }, AP);
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const flag = async (id, on) => { await openAll(); if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await settle(tp); };
  const CROSS = "ApronBody:1:,ApronPocket:1:,ApronStrap:2:", TIE = "ApronBody:1:,ApronPocket:1:,ApronNeckStrap:1:,ApronTie:2:", WAIST = "ApronBody:1:,ApronPocket:1:,ApronBelt:1:,ApronTie:2:";
  const CHK = "左右の袖ぐりのカーブの差=0.00,左右の脇の差=0.00";
  const r = await look();
  check(r.ja === "エプロン" && r.names.join() === "waist,bust,back_length,head,seam_allowance,hem_allowance,apron_length,apron_width,apron_bib_width,apron_bib,apron_strap,apron_pocket,apron_tie,apron_tie_length,apron_waist" && r.flags === "apron_tie:0,apron_waist:0" && r.rows === "wwwwwwkkkkkk" && [r.v.waist, r.v.bust, r.v.back_length, r.v.head, r.v.hem_allowance, r.v.apron_length, r.v.apron_width, r.v.apron_bib_width, r.v.apron_bib, r.v.apron_strap, r.v.apron_pocket, r.v.apron_tie, r.v.apron_waist].join() === "640,830,380,560,30,550,800,260,270,30,300,0,0" && r.perr === "" && r.offs === "apron_tie_length", "エプロンの欄と既定（結ぶひもの欄 2 つは切。腰ひもの長さは使わない）", JSON.stringify([r.names, r.flags, r.rows, r.v, r.perr, r.offs]));
  check(r.parts === CROSS && r.kind === "cross" && r.curves === 6 && r.chk === CHK, "エプロンのパーツ（本体・ポケット 1 枚、交差する肩ひも 2 本。接着芯なし）", r.parts + " " + r.kind + " " + r.curves + " " + r.chk);
  check(r.notes === "ポケット,丈 55.0 cm（ウエストから）,肩ひもは後ろで交差（結ぶひもなし）" && r.notesB === "後ろ姿,丈 55.0 cm（ウエストから）,肩ひもは後ろで交差（結ぶひもなし）" && r.shapes.join() === "3,2,3,1" && !r.bad, "エプロンのイメージ図（前は胸当てと肩ひも・ポケット、後ろは交差する肩ひも）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "本体の幅,丈,着丈,胸当ての幅,肩ひもの長さ,頭を通す輪,後ろの重なり,ポケットの幅,ポケットの深さ" && r.f.join() === "800,550,820,260,550,NaN,NaN,NaN,1234", "エプロンの仕上がり寸法（幅 80・着丈 82・肩ひも 55 cm）", JSON.stringify([r.fin, r.f]));
  check(/肩ひもは 55\.0 cm（仕上がり幅 3\.0 cm、縫い代は別。着て合わせる余分 3 cm を含む）を 2 本。/.test(r.fit) && /頭からかぶって着ます（結ぶひもはありません）。頭を通す輪は 123\.4 cm（頭まわり \+ 2 cm = 58\.0 cm 以上）。後ろは 6\.0 cm 重なります/.test(r.fit) && /ポケットは幅 30\.0 × 深さ 18\.0 cm を中心に 1 枚（口はウエストから 10\.0 cm 下）/.test(r.fit), "エプロンの合わせの文（肩ひも・頭を通す輪・後ろの重なり・ポケット）", r.fit);
  check(/本体の端はどれも三つ折りで包む/.test(r.spec) && /ポケットを作る/.test(r.spec) && /中心に縦のステッチ/.test(r.spec) && /肩ひも 2 本を作る/.test(r.spec) && /左右の袖ぐりのカーブを始末する/.test(r.spec) && /左右の脇を三つ折り/.test(r.spec) && /肩ひもの端を、上の辺の両端/.test(r.spec) && /肩ひもを後ろで交差させ/.test(r.spec) && /着方: 結ぶ所はないので/.test(r.spec) && !/首ひも|腰ひも|ベルト|ロックミシンかジグザグ|接着芯|子ども服の安全/.test(r.spec), "エプロンの縫う順番（ポケット・ひも・袖ぐり・脇・上の辺・裾・肩ひもを交差して縫い付ける）", r.spec);
  // 首ひもと腰ひもで結ぶ: 本体は同じで、ひもが入れ替わる。腰ひもの長さの欄が使える
  await flag("apron_tie", true);
  const t1 = await look();
  check(t1.perr === "" && t1.parts === TIE && t1.kind === "tie" && t1.chk === CHK && t1.offs === "" && t1.f.join() === "800,550,820,260,NaN,505,NaN,700,705" && !t1.bad, "エプロン: 首ひもと腰ひもで結ぶ（首ひも 1 本 50.5 cm・腰ひも 2 本 70 cm）", JSON.stringify([t1.perr, t1.parts, t1.offs, t1.f]));
  check(/首ひもは 50\.5 cm（仕上がり幅 3\.0 cm。両端を胸当ての上の辺に縫い付ける輪）、腰ひもは 70\.0 cm を 2 本/.test(t1.fit) && /頭を通す輪は 70\.5 cm/.test(t1.fit) && t1.notes === "ポケット,丈 55.0 cm（ウエストから）,首ひもと腰ひも（後ろで結ぶ）" && t1.shapes.join() === "3,2,1,7" && /首ひも 1 本と腰ひも 2 本を作る/.test(t1.spec) && /首ひもの両端を、上の辺の両端/.test(t1.spec) && /腰ひもの端を 1 cm 折り込み/.test(t1.spec) && /着方: 首ひもの輪に頭を通し/.test(t1.spec) && !/肩ひも/.test(t1.spec), "エプロン: 結ぶ形の合わせの文・イメージ図・縫う順番", t1.fit + " / " + t1.notes + " / " + t1.shapes + " / " + t1.spec.slice(0, 200));
  await setv("apron_tie_length", 20);
  const t2 = await look();
  check(/腰ひもの長さは 30〜120 cm にしてください/.test(t2.perr), "エプロン: 短すぎる腰ひもは断る", t2.perr);
  await setv("apron_tie_length", 90);
  const t3 = await look();
  check(t3.perr === "" && t3.f[7] === 900, "エプロン: 腰ひも 90 cm", JSON.stringify([t3.perr, t3.f]));
  await setv("apron_tie_length", 70);
  // 腰エプロン: 本体は長方形（線 4 本）、ベルト 1 枚と腰ひも 2 本。胸当ての欄と「首ひもと腰ひも」は使わない
  await flag("apron_waist", true);
  const w1 = await look();
  check(w1.perr === "" && w1.parts === WAIST && w1.kind === "waist" && w1.curves === 4 && w1.chk === "ベルトと本体の上の辺の差=0.00,左右の脇の差=0.00" && w1.offs === "apron_bib_width,apron_bib,apron_tie" && /腰エプロンには胸当てがないので使いません/.test(w1.why) && w1.fin === "本体の幅,丈,ベルトの長さ,腰ひもの長さ,後ろの重なり,ポケットの幅,ポケットの深さ" && w1.f.join() === "800,550,NaN,NaN,NaN,NaN,800,700,NaN" && !w1.bad, "エプロン: 腰エプロン（長方形の本体・ベルト・腰ひも。胸当ての欄は使わない）", JSON.stringify([w1.perr, w1.parts, w1.curves, w1.chk, w1.offs, w1.fin, w1.f]));
  check(/ベルトは 80\.0 cm（本体の上の辺と同じ長さ。仕上がり幅 3\.0 cm）、腰ひもは 70\.0 cm を 2 本/.test(w1.fit) && w1.notes === "ポケット,丈 55.0 cm（ウエストから）,腰エプロン（ベルトと腰ひも）" && /ベルトを付ける/.test(w1.spec) && /ベルトの両端に腰ひもの端を/.test(w1.spec) && /着方: ベルトをウエストに当て/.test(w1.spec) && !/袖ぐり|胸当て|首ひも|肩ひも/.test(w1.spec), "エプロン: 腰エプロンの合わせの文・イメージ図・縫う順番", w1.fit + " / " + w1.notes + " / " + w1.spec.slice(0, 200));
  await flag("apron_waist", false); await flag("apron_tie", false);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes]), "エプロン: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 断る値と注意
  await setv("apron_bib", 36);
  const e1 = await look();
  check(/胸当ての高さは 10〜34 cm にしてください（上の辺は首の付け根より 4 cm 以上下）/.test(e1.perr), "エプロン: 高すぎる胸当ては断る", e1.perr);
  await setv("apron_bib", 27); await setv("apron_width", 34);
  const e2 = await look();
  check(/本体の幅は 36 cm 以上にしてください/.test(e2.perr), "エプロン: 胸当てより狭い本体は断る", e2.perr);
  await setv("apron_width", 38);
  const e3 = await look();
  check(/ポケットの幅は 28 cm 以下にしてください（脇から 5 cm 以上内に付けます）/.test(e3.perr), "エプロン: 本体に収まらないポケットは断る", e3.perr);
  await setv("apron_pocket", 0); await setv("apron_width", 50);
  const n1 = await look();
  check(/後ろが 24 cm 開きます/.test(n1.perr) && n1.parts === "ApronBody:1:,ApronStrap:2:" && !/ポケット/.test(n1.notes + n1.fin + n1.fit) && !/ポケットを作る/.test(n1.spec) && n1.f[4] > r.f[4], "エプロン: ポケットなし。狭い本体は後ろが開く注意（肩ひもは長くなる）", JSON.stringify([n1.perr, n1.parts, n1.notes, n1.f]));
  await setv("apron_width", 80); await setv("apron_pocket", 30);
  // 用尺: 広げた 110 cm 幅と、二つ折りの 150 cm 幅（本体を輪に）。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 0.9 && !m1.err && !m1.fus && m2.meters > 0.5 && m2.meters <= 1.5 && /ApronBody/.test(m2.auto) && !m2.err && !/接着芯の用尺/.test(m1.txt), "エプロンの用尺（広げた 110 cm 幅で 0.9 m、二つ折りの 150 cm 幅は本体を輪に。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 3 つ（エプロンの所）: 婦人の号ではそのまま当たる
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("クロスバックエプロン") === 53 && pi("胸当てエプロン") === 54 && pi("カフェエプロン") === 55 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")].map((e) => e.textContent); return sg.indexOf("エプロン") === sg.indexOf("キャミソール") + 1 && !!(document.querySelector('[data-style="53"]').compareDocumentPosition([...document.querySelectorAll("#styles .sg")].find((e) => e.textContent === "スカート")) & 4); }), "完成形は 72（エプロンの 3 つは「エプロン」の所）", names.length + " " + pi("クロスバックエプロン"));
  await tp.click(`[data-style="${pi("胸当てエプロン")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.apron_tie === 1 && p1.parts === TIE && /胸当てエプロンにしました（胸当てつき・首ひも/.test(p1.msg), "完成形「胸当てエプロン」（首ひもと腰ひも）", JSON.stringify([p1.perr, p1.v, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("カフェエプロン")}"]`); await settle(tp);
  const p2 = await look();
  check(p2.perr === "" && p2.v.apron_waist === 1 && p2.v.apron_length === 450 && p2.v.apron_width === 700 && p2.parts === WAIST && p2.f[6] === 700 && /カフェエプロンにしました/.test(p2.msg), "完成形「カフェエプロン」（腰エプロン・丈 45 cm・幅 70 cm）", JSON.stringify([p2.perr, p2.v, p2.f, p2.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("クロスバックエプロン")}"]`); await settle(tp);
  const p3 = await look();
  check(JSON.stringify([p3.parts, p3.f, p3.fit, p3.notes, p3.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /クロスバックエプロンにしました/.test(p3.msg), "完成形「クロスバックエプロン」は既定と同じ", JSON.stringify([p3.f, p3.msg.slice(0, 80)]));
  // 子どもの号: 結ぶひもを使う欄 2 つは選べず、どの完成形も交差する肩ひも（両端を縫い付ける）になる
  const kids = [];
  for (const sz of ["100", "110", "120", "130", "140", "150"]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("胸当てエプロン")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("カフェエプロン")}"]`); await settle(tp);
    const k2 = await look();
    await tp.click(`[data-style="${pi("クロスバックエプロン")}"]`); await settle(tp);
    const k3 = await look();
    const ok = k0.perr === "" && k0.parts === CROSS && k0.kind === "cross" && k0.chk === CHK && k0.offs === "apron_tie,apron_tie_length,apron_waist" && k0.v.apron_tie === 0 && k0.v.apron_waist === 0 && k0.v.apron_strap === 25 && k0.v.apron_length === 3 * Number(sz) && k0.f[8] >= k0.v.head + 120 && !k0.bad
      && /子どもの号では、結ぶひもは付けず、後ろで交差する肩ひも/.test(k0.why) && /子どもの号では、腰エプロンは作りません/.test(k0.why)
      && /子ども服の安全: 肩ひもは両端をしっかり縫い付け/.test(k0.spec) && /首にかけるひも・結ぶひも・リボン・垂れ下がる端は付けない/.test(k0.spec) && !/首ひも 1 本|腰ひも 2 本|ベルトを付ける/.test(k0.spec)
      && k1.perr === "" && k1.v.apron_tie === 0 && k1.parts === CROSS && /子どもの号では首ひも・腰ひもを付けません/.test(k1.msg) && /子どもの号に合わせて/.test(k1.msg) && JSON.stringify(k1.f) === JSON.stringify(k0.f)
      && k2.perr === "" && k2.v.apron_waist === 0 && k2.parts === CROSS && k2.v.apron_width === k0.v.apron_width && k2.v.apron_length === k0.v.apron_length && /ひもで結ぶだけの腰エプロンは作りません/.test(k2.msg) && JSON.stringify(k2.f) === JSON.stringify(k0.f)
      && k3.perr === "" && k3.parts === CROSS && JSON.stringify(k3.f) === JSON.stringify(k0.f) && /子どもの号に合わせて/.test(k3.msg);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.v, k0.f, k0.why.slice(0, 40), k1.perr, k1.v.apron_tie, k1.msg.slice(0, 60), k2.perr, k2.v.apron_waist, k2.f, k3.perr])}`);
  }
  check(kids.length === 0, "子どものエプロン: 6 つの号で、結ぶひもの欄は選べず、完成形 3 つとも交差する肩ひも・安全のひとこと", kids.join(" / "));
  // 子どもの 120: 号の値
  await tp.selectOption("#size", "120"); await settle(tp);
  const k = await look();
  check([k.v.waist, k.v.bust, k.v.back_length, k.v.head, k.v.apron_length, k.v.apron_width, k.v.apron_bib_width, k.v.apron_bib, k.v.apron_strap, k.v.apron_pocket].join() === "520,600,280,525,360,590,185,195,25,240" && k.f[4] === 435, "子どものエプロン 120: 号の値（幅 59・丈 36・胸当て 18.5 × 19.5 cm・肩ひも 43.5 cm）", JSON.stringify([k.v, k.f]));
  // 婦人の号で「首ひもと腰ひも」を入れてから子どもの号にすると、欄は入ったまま読むだけになり、製図には 0 が送られる。婦人の号に戻すとまた使える
  await tp.selectOption("#size", "9"); await settle(tp);
  await flag("apron_tie", true);
  const a1 = await look();
  await tp.selectOption("#size", "130"); await settle(tp);
  const a2 = await look();
  await tp.selectOption("#size", "9"); await settle(tp);
  const a3 = await look();
  check(a1.parts === TIE && a2.raw.apron_tie === 1 && a2.v.apron_tie === 0 && a2.parts === CROSS && a2.kind === "cross" && a2.perr === "" && /apron_tie/.test(a2.offs) && a3.v.apron_tie === 1 && a3.parts === TIE && a3.offs === "", "エプロン: 結ぶ形のまま子どもの号にすると、製図には交差する肩ひもが送られる（婦人の号に戻すとまた結ぶ形）", JSON.stringify([a1.parts, a2.raw.apron_tie, a2.v.apron_tie, a2.parts, a2.offs, a3.parts, a3.offs]));
  await flag("apron_tie", false);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f]) === JSON.stringify([r.parts, r.f]), "エプロン: 婦人の 9 号に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: ["APRON BODY", "APRON POCKET", "SHOULDER STRAP"].every((t) => dxf.dxf.includes(t)) };
  });
  check(out.pdfOk && out.pages >= 6 && out.dxfOk && out.layers && out.labels, "エプロンの PDF・DXF（3 パーツ）", JSON.stringify(out));
  // グレーディング: 婦人の 6 号で線の数がそろう（肩ひもの長さが号で変わる）
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), "エプロンのグレーディング（婦人 6 号）", gr.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 使い方に項目がある
  check(await tp.evaluate(() => /エプロン: アイテム「エプロン」は/.test(document.body.innerHTML)), "使い方にエプロンの項目");
  check(terrs.length === 0, "エプロン: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // スモック（X-01〜X-20）: ラグラン袖で、衿ぐりと袖口をゴムで絞る、織物のかぶりの上っ張り。前後の身頃・袖 2 枚・ポケット 2 枚だけ。
  // ひも・ボタン・金具を使う欄がないので、子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const SM = "smock";
  await tp.selectOption("#garment", SM); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((SM) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === SM), v = __cad.toSend(c.values[SM] || {}), h = __cad.figHeight(SM);
    const s = __cad.silhouette(SM, v, h), sb = __cad.silhouette(SM, v, h, true), fin = __cad.finishedSizes(SM, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").map((x) => `${x.name}:${x.default}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || [])[0]}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["バスト", "ヒップ", "裾回り", "着丈", "袖丈", "袖幅", "袖口の一周", "衿ぐりの一周", "衿ぐりのゴム", "衿ぐりのバイアステープ"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${r.label}:${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, SM);
  const setv = async (id, cm) => { await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const flag = async (id, on) => { await openAll(); if (on) await tp.check("#f-" + id); else await tp.uncheck("#f-" + id); await settle(tp); };
  const PARTS = "SmockFront:1:,SmockBack:1:,SmockSleeve:2:,SmockPocket:2:";
  const CHK = "前後の脇線の差=0.00,前のラグラン線の差=0.00,後ろのラグラン線の差=0.00,袖下の左右の差=0.00";
  const r = await look();
  check(r.ja === "スモック（ラグラン袖・衿ぐりゴム）" && r.names.join() === "bust,hip,back_length,neck,head,below_waist,bust_ease,seam_allowance,hem_allowance,smock_sleeve,smock_cuff,smock_cuff_elastic,smock_flare,smock_pocket" && r.flags === "smock_cuff_elastic:1" && r.rows === "wwwwwwkkkkkk" && [r.v.bust, r.v.hip, r.v.back_length, r.v.neck, r.v.head, r.v.below_waist, r.v.bust_ease, r.v.hem_allowance, r.v.smock_sleeve, r.v.smock_cuff, r.v.smock_cuff_elastic, r.v.smock_flare, r.v.smock_pocket].join() === "830,910,380,370,560,250,240,30,650,280,1,20,140" && r.perr === "" && r.offs === "" && !/ひも|コード|リボン|ボタン|金具/.test(r.names.join()), "スモックの欄と既定（チェックは袖口のゴムだけ。ひも・ボタンの欄はなく、使えない欄もない）", JSON.stringify([r.names, r.flags, r.rows, r.v, r.perr, r.offs]));
  check(r.parts === PARTS && r.curves === "6661" && r.chk === CHK, "スモックのパーツ（身頃 1 枚ずつ、袖とポケットは 2 枚。接着芯なし。ラグラン線と脇が合う）", r.parts + " " + r.curves + " " + r.chk);
  check(r.notes === "ポケット,丈 25.0 cm（ウエストから）,裾まわり 115 cm,ラグラン袖・衿ぐりゴム（ひも・ボタンなし）,袖口ゴム" && r.notesB === "後ろ姿,丈 25.0 cm（ウエストから）,裾まわり 115 cm,ラグラン袖・衿ぐりゴム（ひも・ボタンなし）,袖口ゴム" && r.shapes.join() === "1,8,1,6" && !r.bad, "スモックのイメージ図（前はラグラン線・衿ぐりと袖口のギャザー・ポケット、後ろはポケットなし）", r.notes + " / " + r.notesB + " / " + r.shapes);
  check(r.fin === "バスト,ヒップ,裾回り,着丈,袖丈,袖幅,袖口の一周,衿ぐりの一周,衿ぐりのゴム,衿ぐりのバイアステープ,ポケットの幅,ポケットの深さ" && r.f.join() === "1070,1135,1149,635,650,386,280,873,480,905" && r.ease === "バスト:240:normal,ヒップ:225:normal", "スモックの仕上がり寸法（バスト + 24 cm・着丈 63.5 cm・衿ぐり 87.3 cm・ゴム 48 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/平らに伸ばした衿ぐりの一周は 87\.3 cm（頭まわり \+ 2 cm = 58\.0 cm 以上）。衿ぐりはバイアステープ 90\.5 cm（両折り 18 mm 幅）をゴム通しにして、ゴムで絞ります（ゴムの長さの目安は 48\.0 cm = 首回り × 1\.3/.test(r.fit) && /ひも・ボタンはなく、かぶって着ます。ラグラン線は身頃と袖で 27\.8 cm、前後の脇は 38\.4 cm、袖下は 42\.7 cm です。袖口は折り代をゴム通しにして絞ります（ゴムの長さの目安は、長袖の手首で 19\.5 cm/.test(r.fit) && /ポケットは幅 14\.0 × 深さ 15\.5 cm を前身頃の左右に 1 枚ずつ（口はウエストから 4\.0 cm 下）/.test(r.fit), "スモックの合わせの文（衿ぐり・ゴム・テープ・ラグラン線・袖口・ポケット）", r.fit);
  check(/水通しをして、地の目を整えてから裁つ。ラグラン線・袖下・脇の縫い代の端は/.test(r.spec) && /ポケットを作る（2 枚）/.test(r.spec) && /袖と身頃のラグラン線を縫う/.test(r.spec) && /衿ぐりにゴム通しを付ける: バイアステープ（両折り 18 mm 幅、90\.5 cm）/.test(r.spec) && /衿ぐりにゴムを通す/.test(r.spec) && /ひもを通して結ぶ形にはしない/.test(r.spec) && /袖下と脇を続けて縫う/.test(r.spec) && /ゴムの通し口として 2 cm 縫い残す/.test(r.spec) && /袖口を折り代 3\.0 cm を三つ折り（1 cm 折ってから残りを折る）にして、ゴム通しを縫う/.test(r.spec) && /裾を折り代 3\.0 cm を三つ折り/.test(r.spec) && /着方: あき・ひも・ボタンはないので、頭からかぶって着る/.test(r.spec) && !/接着芯|ファスナー|見返し|裏地|ボタンを付ける|袖山|子ども服の安全/.test(r.spec), "スモックの縫う順番（ポケット・ラグラン線・衿ぐりのゴム通しとゴム・袖下と脇・袖口・裾）", r.spec);
  // 袖口のゴムを切る: 型紙は同じで、合わせの文・イメージ図・縫う順番からゴムが消える
  await flag("smock_cuff_elastic", false);
  const c1 = await look();
  check(c1.perr === "" && c1.parts === PARTS && c1.chk === CHK && JSON.stringify(c1.f) === JSON.stringify(r.f) && /袖口は三つ折りで、ゴムは通しません。/.test(c1.fit) && !/長袖の手首/.test(c1.fit + c1.spec) && /にして縫う（ゴムは通さない）/.test(c1.spec) && !/縫い残す/.test(c1.spec) && c1.notes === "ポケット,丈 25.0 cm（ウエストから）,裾まわり 115 cm,ラグラン袖・衿ぐりゴム（ひも・ボタンなし）,袖口は三つ折り" && c1.shapes.join() === "1,6,1,4" && !c1.bad, "スモック: 袖口のゴムを切る（型紙は同じ。袖口は三つ折りだけ）", JSON.stringify([c1.perr, c1.parts, c1.f, c1.notes, c1.shapes]) + c1.fit);
  await flag("smock_cuff_elastic", true);
  // 半袖: 袖丈を短く・袖口を広く
  await setv("smock_sleeve", 33); await setv("smock_cuff", 34);
  const s1 = await look();
  check(s1.perr === "" && s1.parts === PARTS && s1.chk === CHK && s1.f[4] === 330 && s1.f[6] === 340 && s1.f[7] === r.f[7] && /袖下は 10\.\d cm/.test(s1.fit) && !s1.bad, "スモック: 半袖（袖丈 33 cm・袖口 34 cm。袖下だけが短くなる）", JSON.stringify([s1.perr, s1.f]) + s1.fit.slice(0, 200));
  // 断る値と注意
  await setv("smock_sleeve", 20);
  const e1 = await look();
  check(/袖丈は 26 cm 以上にしてください（ラグラン線の下に、袖下が 3 cm 以上要ります）/.test(e1.perr), "スモック: 短すぎる袖丈は断る", e1.perr);
  await setv("smock_sleeve", 65); await setv("smock_cuff", 40);
  const e2 = await look();
  check(/袖口の一周は 38\.5 cm 以下にしてください（袖幅まで）/.test(e2.perr), "スモック: 袖幅より広い袖口は断る", e2.perr);
  await setv("smock_cuff", 28); await setv("hem_allowance", 1.5);
  const e3 = await look();
  check(/袖口にゴムを通すときは、折り代を 2 cm 以上にしてください/.test(e3.perr), "スモック: ゴム通しに足りない折り代は断る", e3.perr);
  await setv("hem_allowance", 3);
  await setv("bust", 50); await setv("hip", 50); await setv("neck", 26); await setv("bust_ease", 12); await setv("head", 62); await setv("smock_cuff", 20); await setv("smock_pocket", 0);
  const e4 = await look();
  check(/平らに伸ばした衿ぐりの一周が 5\d\.\d cm で、頭まわり \+ 2 cm（64\.0 cm）より小さく、かぶれません（バストのゆとりを増やしてください）/.test(e4.perr), "スモック: 頭が通らない衿ぐりは断る", e4.perr);
  await setv("bust", 83); await setv("hip", 91); await setv("neck", 37); await setv("bust_ease", 24); await setv("head", 56); await setv("smock_cuff", 28);
  const n1 = await look();
  check(n1.perr === "" && n1.parts === "SmockFront:1:,SmockBack:1:,SmockSleeve:2:" && !/ポケット/.test(n1.notes + n1.fin + n1.fit) && !/ポケットを作る/.test(n1.spec) && n1.shapes.join() === "1,6,1,6", "スモック: ポケットなし", JSON.stringify([n1.perr, n1.parts, n1.notes, n1.shapes]));
  await setv("smock_pocket", 30);
  const e5 = await look();
  check(/ポケットの幅は 8〜20 cm にしてください/.test(e5.perr), "スモック: 広すぎるポケットは断る", e5.perr);
  await setv("smock_pocket", 14); await setv("hip", 105);
  const w1 = await look();
  check(/ヒップまわりのゆとりが 9 cm と少なめです/.test(w1.perr), "スモック: ヒップのゆとりが少ないと注意", w1.perr);
  await setv("hip", 112);
  const e6 = await look();
  check(/ヒップ \+ 6 cm より小さくなります（バストのゆとりか裾の広がりを増やしてください）/.test(e6.perr), "スモック: ヒップが通らない値は断る", e6.perr);
  await setv("hip", 91);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes]), "スモック: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 用尺: 広げた 110 cm 幅と、二つ折りの 150 cm 幅（身頃を輪に）。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters > 1.2 && m1.meters <= 2.2 && !m1.err && !m1.fus && m2.meters > 1.0 && m2.meters <= 2.4 && /SmockFront/.test(m2.auto) && /SmockBack/.test(m2.auto) && !m2.err && !/接着芯の用尺/.test(m1.txt), "スモックの用尺（広げた 110 cm 幅、二つ折りの 150 cm 幅は身頃を輪に。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（トップスの所）: 婦人の号ではそのまま当たる
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("スモック") === 56 && pi("半袖のスモック") === 57 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const top = sg.find((e) => e.textContent === "トップス"), jk = sg.find((e) => e.textContent === "ジャケット"), el = document.querySelector('[data-style="56"]'); return !!(top.compareDocumentPosition(el) & 4) && !!(el.compareDocumentPosition(jk) & 4); }), "完成形は 72（スモックの 2 つはトップスの所）", names.length + " " + pi("スモック"));
  await tp.click(`[data-style="${pi("半袖のスモック")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.smock_sleeve === 330 && p1.v.smock_cuff === 340 && p1.v.smock_cuff_elastic === 0 && p1.parts === PARTS && p1.chk === CHK && /半袖のスモックにしました（ラグラン袖・衿ぐりはゴム/.test(p1.msg) && /袖口は三つ折り/.test(p1.notes), "完成形「半袖のスモック」（袖丈 33 cm・袖口 34 cm・袖口のゴムなし）", JSON.stringify([p1.perr, p1.v, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("スモック")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /スモックにしました/.test(p2.msg), "完成形「スモック」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 子どもの号: 読むだけになる欄はなく（ひも・ボタンの欄がない）、号の値と安全のひとこと。完成形 2 つとも当たる
  const kids = [];
  for (const sz of ["100", "110", "120", "130", "140", "150"]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("半袖のスモック")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("スモック")}"]`); await settle(tp);
    const k2 = await look();
    const ok = k0.perr === "" && k0.parts === PARTS && k0.chk === CHK && k0.offs === "" && k0.why === "" && k0.v.smock_cuff_elastic === 1 && k0.v.bust_ease === 220 && k0.v.below_waist === 2 * Number(sz) && k0.f[7] >= k0.v.head + 100 && k0.f[8] >= k0.v.neck + 80 && k0.f[7] >= 1.6 * k0.f[8] && k0.ease.split(",").every((x) => x.endsWith(":normal")) && !k0.bad
      && /子ども服の安全: 衿ぐりと袖口は、中に通したゴムだけで絞り、絞るひも（ドローコード）・結ぶひも・リボン・垂れ下がる端は付けない/.test(k0.spec) && /指が 2 本入るゆるさ/.test(k0.spec) && /名札は安全ピンではなく/.test(k0.spec)
      && k1.perr === "" && k1.v.smock_sleeve === Math.round(2.2 * Number(sz) / 5) * 5 && k1.v.smock_cuff === Math.round((0.3 * k0.v.bust + 100) / 5) * 5 && k1.v.smock_cuff_elastic === 0 && k1.v.below_waist === k0.v.below_waist && k1.parts === PARTS && k1.chk === CHK && /子どもの号に合わせて/.test(k1.msg) && /袖丈は身長 × 0\.22/.test(k1.msg)
      && k2.perr === "" && k2.v.smock_cuff_elastic === 1 && JSON.stringify(k2.f) === JSON.stringify(k0.f) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.v, k0.f, k0.ease, k1.perr, k1.v, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(kids.length === 0, "子どものスモック: 6 つの号で、使えない欄はなく、頭が通り、ゴムは首回りより長く、完成形 2 つが当たる・安全のひとこと", kids.join(" / "));
  // 子どもの 110: 号の値
  await tp.selectOption("#size", "110"); await settle(tp);
  const k = await look();
  check([k.v.bust, k.v.hip, k.v.back_length, k.v.neck, k.v.head, k.v.below_waist, k.v.bust_ease, k.v.smock_sleeve, k.v.smock_cuff, k.v.smock_pocket].join() === "560,600,265,280,520,220,220,450,200,95" && k.f.join() === "780,836,859,490,450,299,200,648,365,680", "子どものスモック 110: 号の値（バスト + 22 cm・着丈 49 cm・袖丈 45 cm・ゴム 36.5 cm）", JSON.stringify([k.v, k.f]));
  // 婦人の号へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "9"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f]) === JSON.stringify([r.parts, r.f]) && !/子ども服の安全/.test(a.spec), "スモック: 婦人の 9 号に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: ["SMOCK FRONT", "SMOCK BACK", "SMOCK SLEEVE", "SMOCK POCKET"].every((t) => dxf.dxf.includes(t)) };
  });
  check(out.pdfOk && out.pages >= 6 && out.dxfOk && out.layers && out.labels, "スモックの PDF・DXF（4 パーツ）", JSON.stringify(out));
  // グレーディング: 婦人の 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), "スモックのグレーディング（婦人 6 号）", gr.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 使い方に項目がある
  check(await tp.evaluate(() => /スモック: アイテム「スモック（ラグラン袖・衿ぐりゴム）」は/.test(document.body.innerHTML)), "使い方にスモックの項目");
  check(terrs.length === 0, "スモック: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // レギンス・スパッツ（Y-01〜Y-20）: よく伸びるニットで作る、体に沿うパンツ。パーツは脚の 1 つ（左右対称に 2 枚）だけ。
  // ひも・ボタン・金具を使う欄がないので、子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const LG = "leggings";
  await tp.selectOption("#garment", LG); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((LG) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === LG), v = __cad.toSend(c.values[LG] || {}), h = __cad.figHeight(LG);
    const s = __cad.silhouette(LG, v, h), sb = __cad.silhouette(LG, v, h, true), fin = __cad.finishedSizes(LG, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["ヒップ", "太もも（片脚）", "膝（片脚）", "裾の一周（片脚）", "丈", "股下", "股ぐり（前）", "股ぐり（後ろ）", "ウエストの上の辺", "ウエストのゴム"].map(f), ease: fin.filter((r) => r.ease != null).length, hemNote: (fin.find((q) => q.label === "裾の一周（片脚）") || {}).note || "", spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, LG);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "LeggingsLeg:2:true:";
  const r = await look();
  check(r.ja === "レギンス・スパッツ（ニット）" && r.names.join() === "waist,hip,crotch_depth,inseam,seam_allowance,hem_allowance,leggings_length,leggings_fit,leggings_hem,leggings_elastic" && r.flags === 0 && r.units === "leggings_fit:ratio" && r.rows === "wwwwwwkkkkkk" && [r.v.waist, r.v.hip, r.v.crotch_depth, r.v.inseam, r.v.seam_allowance, r.v.hem_allowance, r.v.leggings_length, r.v.leggings_fit, r.v.leggings_hem, r.v.leggings_elastic].join() === "640,910,260,650,10,20,900,0.9,0,25" && r.offs === "" && r.why === "" && r.perr === "", "レギンスの欄（採寸 6 + 形 4。チェックの欄・使えない欄はなく、婦人 6 + 子ども 6 号）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "6" && r.notches === "5" && r.chk === "股下の前後の差=0.00,ウエストの縮める分量=1.31", "レギンスのパーツ（脚の 1 つを左右対称に 2 枚。接着芯なし。股下の前側と後ろ側が合う）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk);
  check(r.notes === "丈 90.0 cm（ウエストから）,よく伸びるニット・体に沿う脚,ゴムのウエスト（ひもなし）,脇の縫い目なし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "2,4,2,4" && !r.bad, "レギンスのイメージ図（左右の脚・ウエストのゴム・裾のステッチ・中心の縫い目）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "ヒップ,太もも（片脚）,膝（片脚）,裾の一周（片脚）,丈,股下,股ぐり（前）,股ぐり（後ろ）,ウエストの上の辺,ウエストのゴム" && r.f.join() === "819,512,319,195,900,661,265,321,754,575" && r.ease === 0 && /脚の形を丈の高さで切った所/.test(r.hemNote), "レギンスの仕上がり寸法（ヒップ 81.9 cm = 体 × 0.9・裾 19.5 cm・股下 66.1 cm・ゴム 57.5 cm。体の寸法は並べない）", JSON.stringify([r.fin, r.f, r.ease, r.hemNote]));
  check(/よく伸びるニット用です。仕上がりのヒップは 81\.9 cm（体より小さく作り、生地が伸びて体に沿います）、裾の一周は 19\.5 cm。パーツは 1 つで、左右対称に 2 枚裁ちます/.test(r.fit) && /ウエストは上の辺 75\.4 cm を 3\.5 cm 折り返してゴムをくるみます（ゴムの長さの目安は 57\.5 cm = ウエスト × 0\.9、重ねる分は別。ひもは使いません）。股下の縫い目は 66\.1 cm（前側と後ろ側で同じ）、股ぐりは前 26\.5 cm・後ろ 32\.1 cm です。はくときに、ウエストは 1\.21 倍に伸び、裾はかかとを通すのに 1\.58 倍に伸びます/.test(r.fit), "レギンスの合わせの文（仕上がり・ゴム・股下と股ぐり・伸ばす倍率）", r.fit);
  check(/ニット用の針（ボールポイント）/.test(r.spec) && !/縫い代の端をロックミシン/.test(r.spec) && /生地は、よく伸びるニット/.test(r.spec) && /左右対称に 2 枚裁つ/.test(r.spec) && /股ぐりの合印が 1 つの側が前、2 つの側が後ろ/.test(r.spec) && /股下を縫う（1 枚ずつ）/.test(r.spec) && /股ぐりを縫う: 片方の筒を表に返して/.test(r.spec) && /ウエストにゴムを付ける: 2\.5 cm 幅のゴムを 57\.5 cm \+ 重ねる分 2 cm に切り/.test(r.spec) && /折り代 3\.5 cm を裏へ折ってゴムをくるみ/.test(r.spec) && /ひもを通す形にはしない/.test(r.spec) && /裾を折り代 2\.0 cm で 1 回折り/.test(r.spec) && /着方: あき・ひも・ボタンはないので/.test(r.spec) && !/子ども服の安全/.test(r.spec) && !/接着芯/.test(r.spec), "レギンスの縫う順番（股下 → 股ぐり → ウエストのゴム → 裾。ひもなし）", r.spec.slice(0, 500));
  // 丈を短く: 脚の形をその高さで切る（膝より上は膝の行がなく、裾が広い。かかとは伸ばさずに通る）
  await setv("leggings_length", 46);
  const s1 = await look();
  check(s1.perr === "" && s1.parts === PARTS && s1.f[3] === 380 && s1.f[4] === 460 && s1.f[5] === 211 && !/膝（片脚）/.test(s1.fin) && s1.f[0] === 819 && s1.f[6] === r.f[6] && /裾は伸ばさなくても足が通ります/.test(s1.fit) && /丈 46\.0 cm/.test(s1.notes) && s1.shapes.join() === "2,4,2,4" && !s1.bad, "レギンス: 丈 46 cm（3 分丈。裾 38 cm・股下 21.1 cm、股ぐりは同じ）", JSON.stringify([s1.perr, s1.f, s1.fin]) + s1.fit.slice(-120));
  await setv("leggings_length", 70);
  const s2 = await look();
  check(s2.perr === "" && s2.f[2] === 319 && s2.f[3] > 195 && s2.f[3] < 319 && s2.f[4] === 700, "レギンス: 丈 70 cm（7 分丈。膝の下で切る）", JSON.stringify([s2.perr, s2.f]));
  await setv("leggings_length", 90);
  // 裾の一周を欄で決める
  await setv("leggings_hem", 30);
  const h1 = await look();
  check(h1.perr === "" && h1.f[3] === 300 && h1.f[2] === 319 && /欄の値/.test(h1.hemNote) && /裾の一周は 30\.0 cm/.test(h1.fit) && h1.chk.startsWith("股下の前後の差=0.00"), "レギンス: 裾の一周 30 cm（欄の値）", JSON.stringify([h1.perr, h1.f, h1.hemNote]));
  await setv("leggings_hem", 60);
  const e1 = await look();
  check(/裾の一周は 0（脚の形のまま）か、10〜51\.1 cm にしてください（股の高さの脚の幅まで）/.test(e1.perr), "レギンス: 股の幅より広い裾は断る", e1.perr);
  await setv("leggings_hem", 15);
  const w1 = await look();
  check(/裾の一周 15\.0 cm は、かかと（目安 30\.8 cm）を通すのに 2\.0 倍に伸ばすことになります。1\.7 倍より伸びる生地でなければ、裾の一周を大きくしてください/.test(w1.perr) && w1.parts === PARTS, "レギンス: かかとが通りにくい裾は注意", w1.perr);
  await setv("leggings_hem", 0);
  // 断る値
  await setv("leggings_length", 95);
  const e2 = await look();
  check(/丈は 29〜91 cm にしてください（股上 \+ 3 cm から、股上 \+ 股下 = くるぶしまで）/.test(e2.perr), "レギンス: くるぶしより長い丈は断る", e2.perr);
  await setv("leggings_length", 90); await setv("leggings_fit", 0.6);
  const e3 = await look();
  check(/仕上がり ÷ 体の寸法は 0\.75〜1 にしてください（1 は体と同じ大きさ。伸びにくい生地ほど 1 に近く）/.test(e3.perr), "レギンス: 小さすぎる仕上がりの割合は断る", e3.perr);
  await setv("leggings_fit", 1);
  const f1 = await look();
  check(f1.perr === "" && f1.f[0] === 910 && f1.f[4] === 900 && f1.f[8] > r.f[8] && /仕上がりのヒップは 91\.0 cm/.test(f1.fit), "レギンス: 仕上がり ÷ 体 = 1（幅だけが変わる）", JSON.stringify([f1.perr, f1.f]));
  await setv("leggings_fit", 0.75); await setv("leggings_length", 91);
  const w2 = await look();
  check(/かかと（目安 30\.8 cm）を通すのに 1\.9 倍に伸ばすことになります。1\.7 倍より伸びる生地でなければ、仕上がり ÷ 体の寸法を大きくしてください/.test(w2.perr), "レギンス: 小さく作りすぎると、かかとが通りにくいと注意", w2.perr);
  await setv("leggings_fit", 0.9); await setv("leggings_length", 90); await setv("leggings_elastic", 5);
  const e4 = await look();
  check(/ウエストのゴムの幅は 1\.5〜4 cm にしてください/.test(e4.perr), "レギンス: ゴムの幅の範囲", e4.perr);
  await setv("leggings_elastic", 2.5); await setv("waist", 100); await setv("hip", 90); await setv("leggings_fit", 0.8);
  const e5 = await look();
  check(/仕上がりのヒップ 72\.0 cm が、ウエストのゴムの長さ 90 cm（ウエスト × 0\.9）より小さくなります/.test(e5.perr), "レギンス: ゴムより小さい仕上がりのヒップは断る", e5.perr);
  await setv("waist", 64); await setv("hip", 91); await setv("leggings_fit", 0.9);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes]), "レギンス: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 用尺: 広げた 110 cm 幅と、二つ折りの 150 cm 幅。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, auto: (m.auto_fold || []).join(), err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 200) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 1 && !m1.err && !m1.fus && m2.meters === 1 && m2.auto === "" && !m2.err && !/接着芯の用尺/.test(m1.txt), "レギンスの用尺（9 号は広げた 110 cm 幅・二つ折りの 150 cm 幅とも 1 m。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（パンツの所）: 婦人の号ではそのまま当たる
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("レギンス") === 58 && pi("3 分丈のスパッツ") === 59 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const pa = sg.find((e) => e.textContent === "パンツ"), el = document.querySelector('[data-style="58"]'), nx = sg[sg.indexOf(pa) + 1]; return sg[sg.length - 3] === pa && !!(pa.compareDocumentPosition(el) & 4) && !!(el.compareDocumentPosition(nx) & 4); }), "完成形は 72（レギンスの 2 つはパンツの所。その後ろは帽子・ベビー）", names.length + " " + pi("レギンス"));
  await tp.click(`[data-style="${pi("3 分丈のスパッツ")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.leggings_length === 460 && p1.v.leggings_hem === 0 && p1.v.leggings_fit === 0.9 && p1.parts === PARTS && p1.f[3] === 380 && /3 分丈のスパッツにしました（よく伸びるニット/.test(p1.msg) && /丈 46\.0 cm/.test(p1.notes), "完成形「3 分丈のスパッツ」（丈 46 cm = 股下 20 cm・裾 38 cm）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("レギンス")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /レギンスにしました/.test(p2.msg), "完成形「レギンス」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 仕上がりの割合は、完成形を当てても残る（生地で決まる値。ゆとりと同じ扱い）
  await setv("leggings_fit", 0.85);
  await tp.click(`[data-style="${pi("3 分丈のスパッツ")}"]`); await settle(tp);
  const p3 = await look();
  check(p3.perr === "" && p3.v.leggings_fit === 0.85 && p3.v.leggings_length === 460, "レギンス: 仕上がりの割合は完成形を当てても残る", JSON.stringify(p3.v));
  await setv("leggings_fit", 0.9);
  await tp.click(`[data-style="${pi("レギンス")}"]`); await settle(tp);
  // 子どもの号: 読むだけになる欄はなく（ひも・ボタンの欄がない）、号の値と安全のひとこと。完成形 2 つとも当たる
  const kids = [];
  for (const sz of ["100", "110", "120", "130", "140", "150"]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("3 分丈のスパッツ")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("レギンス")}"]`); await settle(tp);
    const k2 = await look();
    const ok = k0.perr === "" && k0.parts === PARTS && k0.chk.startsWith("股下の前後の差=0.00") && k0.offs === "" && k0.why === "" && k0.v.leggings_fit === 0.9 && k0.v.leggings_hem === 0 && k0.v.leggings_length === Math.round((k0.v.crotch_depth + k0.v.inseam - 10) / 5) * 5 && k0.f[0] === Math.round(0.9 * k0.v.hip) && k0.f[8] >= k0.f[9] + 20 && k0.f[3] < k0.f[2] && k0.ease === 0 && !k0.bad
      && /子ども服の安全: ウエストや裾に、外へ出るひも・コード・リボンは付けない/.test(k0.spec) && /指が 2 本入るゆるさ/.test(k0.spec) && /裾はかかとを通すのに 1\.5\d 倍/.test(k0.fit)
      && k1.perr === "" && k1.v.leggings_length === Math.round((k0.v.crotch_depth + 0.3 * k0.v.inseam) / 5) * 5 && k1.v.inseam === k0.v.inseam && k1.v.crotch_depth === k0.v.crotch_depth && k1.parts === PARTS && !/膝（片脚）/.test(k1.fin) && /子どもの号に合わせて/.test(k1.msg) && /股下は号の股下 × 0\.3/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.v, k0.f, k0.ease, k1.perr, k1.v, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(kids.length === 0, "子どものレギンス: 6 つの号で、使えない欄はなく、上の辺はゴムより長く、完成形 2 つが当たる・安全のひとこと", kids.join(" / "));
  // 子どもの 110: 号の値
  await tp.selectOption("#size", "110"); await settle(tp);
  const k = await look();
  check([k.v.waist, k.v.hip, k.v.crotch_depth, k.v.inseam, k.v.leggings_length].join() === "500,600,194,395,580" && k.f.join() === "540,338,211,150,580,400,194,238,499,450", "子どものレギンス 110: 号の値（ヒップ 54 cm・丈 58 cm・裾 15 cm・ゴム 45 cm）", JSON.stringify([k.v, k.f]));
  // 婦人の号へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "9"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f]) === JSON.stringify([r.parts, r.f]) && !/子ども服の安全/.test(a.spec), "レギンス: 婦人の 9 号に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("LEGGINGS LEG") };
  });
  check(out.pdfOk && out.pages >= 6 && out.dxfOk && out.layers && out.labels, "レギンスの PDF・DXF（1 パーツ）", JSON.stringify(out));
  // グレーディング: 婦人の 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), "レギンスのグレーディング（婦人 6 号）", gr.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 使い方に項目がある
  check(await tp.evaluate(() => /レギンス・スパッツ: アイテム「レギンス・スパッツ（ニット）」は/.test(document.body.innerHTML)), "使い方にレギンスの項目");
  check(terrs.length === 0, "レギンス: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // 帽子（バケットハット、Z-01〜Z-20）: 織物で作る、つばが下向きの帽子。パーツはトップ・サイド・ブリム（表と裏を同じ型紙で）。
  // 号の欄は、婦人の号の代わりに頭まわりの表（52〜62 cm、既定 56）と子ども。あごひも・ゴム・ボタン・金具を使う欄がないので、
  // 子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const HT = "hat";
  // ほかのアイテムの最初の号は今までどおり 9 号（帽子だけ、メタの default_size）
  const first = await tp.evaluate(() => ({ size: document.getElementById("size").value, defs: __cad.state.meta.garments.filter((g) => g.default_size).map((g) => `${g.id}:${g.default_size}`).join() }));
  await tp.selectOption("#garment", HT); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((HT) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === HT), v = __cad.toSend(c.values[HT] || {}), h = __cad.figHeight(HT);
    const s = __cad.silhouette(HT, v, h), sb = __cad.silhouette(HT, v, h, true), fin = __cad.finishedSizes(HT, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), box: c.geo.parts.map((q) => { const xs = q.stitch.map((a) => a[0]), ys = q.stitch.map((a) => a[1]); return [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round); }), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["かぶり口（頭まわりの線）", "トップの一周", "トップの縦", "トップの横", "サイドの高さ", "つばの幅", "つばの外側の一周", "かぶりの深さ", "つばの先から先まで"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, HT);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "HatTop:2:false:,HatSide:4:false:,HatBrim:4:false:2", CHK = "トップとサイドの差=0.00,サイドとブリムの差=0.00";
  const r = await look();
  check(first.size === "9" && first.defs === "hat:56,bloomers:80,stai:80,tulip:56,babyvest:80,babyhat:80" && r.size === "56" && r.opt === "頭まわり 56 cm" && r.groups === "頭まわり（cm）:6,子ども（身長 cm）:6" && r.hint === "", "帽子の号の欄（頭まわりの表 6 + 子ども 6。最初は 56 cm。かぼちゃパンツ・スタイのほかのアイテムは今までどおり 9 号）", JSON.stringify([first, r.size, r.opt, r.groups, r.hint]));
  check(r.ja === "帽子（バケットハット）" && r.names.join() === "head,seam_allowance,hat_ease,hat_height,hat_taper,hat_brim,hat_slope" && r.flags === 0 && r.units === "hat_slope:deg" && r.rows === "hhhhhhkkkkkk" && [r.v.head, r.v.seam_allowance, r.v.hat_ease, r.v.hat_height, r.v.hat_taper, r.v.hat_brim, r.v.hat_slope].join() === "560,10,15,85,60,60,50" && r.offs === "" && r.why === "" && r.perr === "", "帽子の欄（採寸 2 + 形 5。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "244" && r.notches === "421" && r.chk === CHK && r.box[0][1] + 60 === r.box[1][0] && r.box[1][1] + 60 === r.box[2][0] && r.box.every((q) => q[2] === 0), "帽子のパーツ（トップ 2・サイド 4・ブリム 4 枚。芯はブリムの 2 枚。横に並び、縫い合わせる辺が合う）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk + " " + JSON.stringify(r.box));
  check(r.notes === "かぶり口 57.5 cm,サイドの高さ 8.5 cm,つばの幅 6.0 cm・傾き 50°,裏つき・あごひもなし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "1,2,1,2" && !r.bad, "帽子のイメージ図（頭にかぶせたクラウンとつば）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "かぶり口（頭まわりの線）,トップの一周,トップの縦,トップの横,サイドの高さ,つばの幅,つばの外側の一周,かぶりの深さ,つばの先から先まで" && r.f.join() === "575,515,174,153,85,60,817,162,260" && r.ease === "15:normal", "帽子の仕上がり寸法（かぶり口 57.5 cm = 頭まわり + 1.5 cm・トップ 17.4 × 15.3 cm・つばの外側 81.7 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/かぶり口（頭まわりの線）は 57\.5 cm（頭まわり \+ ゆとり）。トップは縦 17\.4 × 横 15\.3 cm のだ円（一周 51\.5 cm）、サイドは高さ 8\.5 cm の帯（前後 2 枚）、ブリム（つば）は幅 6\.0 cm（前後 2 枚。外側の一周 81\.7 cm、かぶったときの先から先まで およそ 26\.0 cm）。かぶりの深さの目安は 16\.2 cm です。/.test(r.fit) && /表と裏を同じ型紙で裁ちます（トップ 2 枚・サイド 4 枚・ブリム 4 枚/.test(r.fit) && /あごひも・ゴム・ボタン・金具は使いません/.test(r.fit), "帽子の合わせの文（かぶり口・トップ・サイド・ブリム・枚数）", r.fit);
  check(/接着芯を貼る/.test(r.spec) && !/縫い代の端をロックミシン/.test(r.spec) && /生地は、表が中肉の織物/.test(r.spec) && /表: トップ 1 枚・サイド 2 枚・ブリム 2 枚、裏: 同じ型紙で/.test(r.spec) && /サイドを輪にする（表・裏それぞれ）/.test(r.spec) && /トップを付ける（表・裏それぞれ）: トップの合印 4 つ/.test(r.spec) && /一周 51\.5 cm/.test(r.spec) && /返し口にしておく/.test(r.spec) && /ブリムを作る: 表のブリム 2 枚・裏のブリム 2 枚/.test(r.spec) && /かぶり口の一周 57\.5 cm/.test(r.spec) && /裏のクラウンを付ける/.test(r.spec) && /あごひも・ゴム・ボタン・金具は使わない/.test(r.spec) && !/子ども用の安全/.test(r.spec), "帽子の縫う順番（サイド → トップ → ブリム → 表にブリム → 裏をかぶせる。ひもなし）", r.spec.slice(0, 500));
  // トップを小さくする量 0: サイドは長方形（まっすぐな筒）で、トップの一周がかぶり口と同じ
  await setv("hat_taper", 0);
  const t0 = await look();
  check(t0.perr === "" && t0.f[1] === 575 && t0.f[0] === 575 && t0.chk === CHK && Math.abs(t0.box[1][1] - t0.box[1][0] - 288) <= 1 && t0.box[1][3] === 85 && t0.parts === PARTS, "帽子: トップを小さくする量 0（サイドは長方形。トップの一周 = かぶり口）", JSON.stringify([t0.perr, t0.f, t0.chk, t0.box]));
  await setv("hat_taper", 6);
  // つばの幅と傾き: 水平に近いほど外側の一周が長い。内側の辺（かぶり口）は変わらない
  await setv("hat_slope", 20);
  const s1 = await look();
  await setv("hat_brim", 9); await setv("hat_slope", 35);
  const s2 = await look();
  check(s1.perr === "" && s1.f[6] === 929 && s1.f[0] === 575 && s1.chk === CHK && s2.perr === "" && s2.f[6] === 1038 && s2.f[5] === 90 && s2.f[8] === 330 && s2.chk === CHK && /つばの幅 9\.0 cm・傾き 35°/.test(s2.notes) && JSON.stringify(s2.box[0]) === JSON.stringify(r.box[0]) && JSON.stringify(s2.box[1]) === JSON.stringify(r.box[1]), "帽子: つばの傾き 20°・幅 9 cm 傾き 35°（外側の一周が変わり、トップとサイドは同じ）", JSON.stringify([s1.perr, s1.f, s2.perr, s2.f, s2.chk]));
  await setv("hat_brim", 6); await setv("hat_slope", 50);
  // 断る値
  await setv("head", 70);
  const e1 = await look();
  check(/頭まわりは 44〜66 cm にしてください/.test(e1.perr), "帽子: 頭まわりの範囲", e1.perr);
  await setv("head", 56); await setv("hat_brim", 13);
  const e2 = await look();
  check(/つばの幅は 3〜12 cm にしてください/.test(e2.perr), "帽子: つばの幅の範囲", e2.perr);
  await setv("hat_brim", 6); await setv("hat_slope", 80);
  const e3 = await look();
  check(/つばの傾きは 15〜75° にしてください（0 が水平、大きいほど下向き）/.test(e3.perr), "帽子: つばの傾きの範囲", e3.perr);
  await setv("hat_slope", 50); await setv("head", 45); await setv("hat_ease", 0); await setv("hat_taper", 14);
  const e4 = await look();
  check(/トップの一周 31\.0 cm が、頭まわりの線 45\.0 cm の 0\.7 倍より小さくなります（トップを小さくする量を 13\.5 cm 以下にしてください）/.test(e4.perr), "帽子: トップが小さすぎる値は断る", e4.perr);
  await setv("head", 56); await setv("hat_ease", 1.5); await setv("hat_taper", 6);
  // 注意: 浅いかぶり・広いつば・小さいゆとり
  await setv("hat_height", 6);
  const w1 = await look();
  check(/かぶりの深さ（サイドの高さ \+ トップの横の半分）13\.7 cm は浅く、脱げやすくなります（頭まわり × 0\.26 = 14\.6 cm 以上が目安/.test(w1.perr) && w1.parts === PARTS, "帽子: 浅いかぶりは注意", w1.perr);
  await setv("hat_height", 8.5); await setv("hat_brim", 11);
  const w2 = await look();
  check(/つばの幅 11\.0 cm は広く、芯が柔らかいと垂れて前が見えにくくなります/.test(w2.perr) && w2.parts === PARTS, "帽子: 広いつばは注意", w2.perr);
  await setv("hat_brim", 6); await setv("hat_ease", 0);
  const w3 = await look();
  check(/頭まわりのゆとり 0\.0 cm は小さく、縫い代と裏の厚みできつくなります/.test(w3.perr) && w3.ease === "0:tight", "帽子: 小さいゆとりは注意（仕上がり寸法は「きつい」）", JSON.stringify([w3.perr, w3.ease]));
  await setv("hat_ease", 1.5);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.box]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.box]), "帽子: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 用尺: 表と裏を合わせた 10 枚。接着芯はブリムの 2 枚
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 0.5 && !m1.err && m1.fus === 0.2 && /接着芯の用尺/.test(m1.txt) && m2.meters === 0.4 && !m2.err, "帽子の用尺（頭まわり 56 cm は広げた 110 cm 幅で 0.5 m、二つ折りの 150 cm 幅で 0.4 m。接着芯 0.2 m）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（帽子の所。いちばん後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("バケットハット") === 60 && pi("つばの広い日よけ帽子") === 61 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ha = sg.find((e) => e.textContent === "帽子"), el = document.querySelector('[data-style="60"]'); return sg[sg.length - 2] === ha && !!(ha.compareDocumentPosition(el) & 4); }), "完成形は 72（帽子の 2 つは「帽子」の所）", names.length + " " + pi("バケットハット"));
  await tp.click(`[data-style="${pi("つばの広い日よけ帽子")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.hat_brim === 90 && p1.v.hat_slope === 35 && p1.v.head === 560 && p1.v.hat_height === 85 && p1.parts === PARTS && p1.f[6] === 1038 && /つばの広い日よけ帽子にしました（つばを広く（幅 9 cm）/.test(p1.msg), "完成形「つばの広い日よけ帽子」（つばの幅 9 cm・傾き 35°）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("バケットハット")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /バケットハットにしました/.test(p2.msg), "完成形「バケットハット」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 頭まわりのゆとりは、完成形を当てても残る（ほかのアイテムのゆとりと同じ扱い）
  await setv("hat_ease", 2.5);
  await tp.click(`[data-style="${pi("つばの広い日よけ帽子")}"]`); await settle(tp);
  const p3 = await look();
  check(p3.perr === "" && p3.v.hat_ease === 25 && p3.v.hat_brim === 90 && p3.f[0] === 585, "帽子: 頭まわりのゆとりは完成形を当てても残る", JSON.stringify(p3.v));
  await setv("hat_ease", 1.5);
  await tp.click(`[data-style="${pi("バケットハット")}"]`); await settle(tp);
  // 頭まわりの表: 行を選ぶと、頭まわり・サイドの高さ・つばの幅が行の値になる。完成形を当てても行の値が残る
  const heads = [];
  for (const [sz, h, br] of [["52", 80, 55], ["54", 80, 55], ["56", 85, 60], ["58", 85, 60], ["60", 90, 65], ["62", 95, 65]]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const a0 = await look();
    await tp.click(`[data-style="${pi("つばの広い日よけ帽子")}"]`); await settle(tp);
    const a1 = await look();
    await tp.click(`[data-style="${pi("バケットハット")}"]`); await settle(tp);
    const a2 = await look();
    const ok = a0.perr === "" && a0.v.head === 10 * sz && a0.v.hat_height === h && a0.v.hat_brim === br && a0.f[0] === 10 * sz + 15 && a0.chk === CHK && a0.opt === `頭まわり ${sz} cm` && !/子ども用の安全/.test(a0.spec)
      && a1.perr === "" && a1.v.hat_brim === 90 && a1.v.hat_slope === 35 && a1.v.hat_height === h && a1.v.head === 10 * sz
      && a2.perr === "" && JSON.stringify(a2.v) === JSON.stringify(a0.v) && JSON.stringify(a2.f) === JSON.stringify(a0.f);
    if (!ok) heads.push(`${sz}: ${JSON.stringify([a0.perr, a0.v, a0.f, a0.chk, a1.perr, a1.v, a2.perr, a2.v])}`);
  }
  check(heads.length === 0, "帽子の頭まわりの表: 6 つの行で、サイドの高さ・つばの幅が行の値になり、完成形 2 つが注意なしに当たる", heads.join(" / "));
  // 子どもの号: 読むだけになる欄はなく（ひも・ゴム・ボタンの欄がない）、号の値と安全のひとこと。完成形 2 つとも当たる
  const kids = [];
  for (const [sz, head] of [["100", 510], ["110", 520], ["120", 525], ["130", 535], ["140", 540], ["150", 550]]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("つばの広い日よけ帽子")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("バケットハット")}"]`); await settle(tp);
    const k2 = await look();
    const hh = Math.round(0.15 * head / 5) * 5, br = Math.round(0.105 * head / 5) * 5;
    const ok = k0.perr === "" && k0.parts === PARTS && k0.chk === CHK && k0.offs === "" && k0.why === "" && k0.v.head === head && k0.v.hat_height === hh && k0.v.hat_brim === br && k0.v.hat_ease === 15 && k0.v.hat_slope === 50 && k0.f[0] === head + 15 && k0.ease === "15:normal" && !k0.bad
      && /子ども用の安全: この型紙には、あごひも・あごゴム・サイズを絞るひも・飾りのリボンやコードを入れていません/.test(k0.spec) && /強く引くと外れる作り/.test(k0.spec) && /取れて口に入る飾りは付けない/.test(k0.spec)
      && k1.perr === "" && k1.v.hat_brim === br + 20 && k1.v.hat_slope === 40 && k1.v.head === head && k1.v.hat_height === hh && k1.parts === PARTS && /子どもの号に合わせて/.test(k1.msg) && /あごひも・あごゴムは付けません/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && JSON.stringify(k2.v) === JSON.stringify(k0.v) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.v, k0.f, k0.ease, k1.perr, k1.v, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(kids.length === 0, "子どもの帽子: 6 つの号で、使えない欄はなく、頭まわりは身長から、完成形 2 つが当たる・安全のひとこと", kids.join(" / "));
  // 子どもの 110: 号の値
  await tp.selectOption("#size", "110"); await settle(tp);
  const k = await look();
  check([k.v.head, k.v.hat_height, k.v.hat_brim].join() === "520,80,55" && k.f.join() === "535,475,161,141,80,55,757,151,241" && k.opt === "子ども 110", "子どもの帽子 110: 号の値（頭まわり 52 cm・かぶり口 53.5 cm・サイド 8 cm・つば 5.5 cm）", JSON.stringify([k.v, k.f]));
  // グレーディング: 子どもの 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grk = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 頭まわりの表へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "56"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]) && !/子ども用の安全/.test(a.spec), "帽子: 頭まわり 56 cm に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: ["HAT TOP", "HAT SIDE", "HAT BRIM"].every((t) => dxf.dxf.includes(t)) };
  });
  check(out.pdfOk && out.pages >= 4 && out.dxfOk && out.layers && out.labels, "帽子の PDF・DXF（3 パーツ）", JSON.stringify(out));
  // グレーディング: 頭まわりの表の 6 行（52〜62 cm）で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.join() === "52:ok,54:ok,56:ok,58:ok,60:ok,62:ok" && grk.join() === "100:ok,110:ok,120:ok,130:ok,140:ok,150:ok", "帽子のグレーディング（頭まわりの表の 6 行。子どもの号では子どもの 6 号）", gr.join(" ") + " / " + grk.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 自分の寸法: 頭まわりを直すと「自分の寸法」になり、いちばん近い行を頭まわりで知らせる
  await setv("head", 57.5);
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && cu.hint === "いちばん近い号: 頭まわり 58 cm（頭まわり −0.5 cm）" && cu.f[0] === 590, "帽子: 自分の寸法（いちばん近い行を頭まわりで知らせる）", JSON.stringify([cu.size, cu.hint, cu.f, cu.perr]));
  // 保存 → 開き直しても、行と値が残る
  await tp.selectOption("#size", "60"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "52"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "60" && re.v.head === 600 && re.v.hat_height === 90 && re.perr === "", "帽子: 作業ファイルに行が残る（頭まわり 60 cm）", JSON.stringify([re.size, re.v, re.perr]));
  // 使い方に項目がある
  check(await tp.evaluate(() => /帽子（バケットハット）: アイテム「帽子（バケットハット）」は/.test(document.body.innerHTML)), "使い方に帽子の項目");
  check(terrs.length === 0, "帽子: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // かぼちゃパンツ・ブルマ（BL-01〜BL-20）: 織物で作る、ウエストと裾をゴムで絞る短いパンツ。パーツは脚の 1 つ（左右対称に 2 枚）。
  // 号の欄は、婦人の号の代わりにベビーの表（50〜95、既定 80）と子ども。ひも・ボタン・スナップ・金具を使う欄がないので、
  // ベビー・子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const BL = "bloomers";
  await tp.selectOption("#garment", BL); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((BL) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === BL), v = __cad.toSend(c.values[BL] || {}), h = __cad.figHeight(BL);
    const s = __cad.silhouette(BL, v, h), sb = __cad.silhouette(BL, v, h, true), fin = __cad.finishedSizes(BL, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, h, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((q) => q.label).join(), f: fin.map((q) => Math.round(q.finished)), ease: fin.filter((r) => r.ease != null).map((r) => `${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, BL);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "BloomersLeg:2:true:", CHK = "股下の前後の差=0.00,ウエストの縮める分量=1.75,裾の縮める分量=1.58";
  const r = await look();
  check(r.size === "80" && r.opt === "ベビー 80" && r.groups === "ベビー（身長 cm）:6,子ども（身長 cm）:6" && r.hint === "" && r.h === 800, "かぼちゃパンツの号の欄（ベビー 6 + 子ども 6。最初はベビー 80。婦人の号はない）", JSON.stringify([r.size, r.opt, r.groups, r.hint, r.h]));
  check(r.ja === "かぼちゃパンツ・ブルマ（ベビー・子ども）" && r.names.join() === "waist,hip,crotch_depth,seam_allowance,bloomers_ease,bloomers_rise,bloomers_inseam,bloomers_elastic" && r.flags === 0 && r.units === "" && r.rows === "bbbbbbkkkkkk" && [r.v.waist, r.v.hip, r.v.crotch_depth, r.v.seam_allowance, r.v.bloomers_ease, r.v.bloomers_rise, r.v.bloomers_inseam, r.v.bloomers_elastic].join() === "450,470,155,10,235,50,40,15" && r.offs === "" && r.why === "" && r.perr === "", "かぼちゃパンツの欄（採寸 4 + 形 4。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "6" && r.notches === "5" && r.chk === CHK, "かぼちゃパンツのパーツ（脚の 1 つを左右対称に 2 枚。芯なし。股下の前後が合う）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk);
  check(r.notes === "仕上がりのヒップ 70.5 cm,脇の丈 24.5 cm,ウエストと裾にゴム（ひも・スナップなし）,脇の縫い目なし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "2,4,2,4" && !r.bad, "かぼちゃパンツのイメージ図（ふくらんだ形・ウエストと裾のゴムの波線）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "ヒップ,ウエストの上の辺,ウエストのゴム,脇の丈,股ぐり（前 + 後ろ）,裾の一周（片脚）,裾のゴム（片脚）" && r.f.join() === "705,708,405,245,468,434,275" && r.ease === "235:normal", "かぼちゃパンツの仕上がり寸法（ヒップ 70.5 cm = ヒップ + 23.5 cm・脇の丈 24.5 cm・ゴムの目安 40.5 cm と 27.5 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/織物用です。仕上がりのヒップは 70\.5 cm（ヒップ \+ ゆとり。おむつの分とふくらみ）、脇の丈は 24\.5 cm（型紙の股上 20\.5 cm \+ 股下）/.test(r.fit) && /左右対称に 2 枚裁ちます（脇に縫い目はありません/.test(r.fit) && /上の辺 70\.8 cm を 3\.0 cm 折り返してゴムを通します（ゴムの長さの目安は 40\.5 cm = ウエスト × 0\.9/.test(r.fit) && /裾は一周 43\.4 cm を 2\.0 cm の三つ折りにしてゴムを通します（ゴムの長さの目安は片脚 27\.5 cm/.test(r.fit) && /股下の縫い目は 4\.2 cm（前側と後ろ側で同じ）、股ぐりは前 21\.1 cm・後ろ 25\.7 cm/.test(r.fit) && /ひも・ボタン・スナップ・金具は使いません/.test(r.fit), "かぼちゃパンツの合わせの文（ヒップ・脇の丈・ゴムの長さ・股ぐり）", r.fit);
  check(!/縫い代の端をロックミシン/.test(r.spec) && !/接着芯を貼る/.test(r.spec) && /生地は、薄手〜中肉のやわらかい綿の織物/.test(r.spec) && /股ぐりの合印が 1 つの側が前、2 つの側が後ろ/.test(r.spec) && /股ぐりを縫う: 2 枚を中表に合わせ/.test(r.spec) && /股下を縫う: 前と後ろの股下の線を中表に合わせ/.test(r.spec) && /片脚 4\.2 cm/.test(r.spec) && /ウエストのゴム通しを作る: 上の辺を、折り代 3\.0 cm の三つ折り/.test(r.spec) && /1\.5 cm 幅のゴムを 40\.5 cm \+ 重ねる分 2 cm/.test(r.spec) && /裾のゴム通しを作る: 裾を、折り代 2\.0 cm の三つ折り/.test(r.spec) && /片脚 27\.5 cm \+ 重ねる分 2 cm/.test(r.spec) && /ひもを通す形にはしない/.test(r.spec) && /ベビー服の安全: ひも・リボン・コードは付けない/.test(r.spec) && /取れて口に入るものは付けない（この型紙は、留め具を 1 つも使いません）/.test(r.spec) && /通し口をしっかり縫いふさいで/.test(r.spec) && /まち針・しつけ糸・糸くずが残っていないか/.test(r.spec), "かぼちゃパンツの縫う順番（股ぐり → 股下 → ウエストのゴム → 裾のゴム。ベビー服の安全のひとこと）", r.spec.slice(0, 600));
  // ゆとり・股上に足す量・股下: 幅・高さ・裾が変わる
  await setv("bloomers_ease", 27.5);
  const s1 = await look();
  await setv("bloomers_ease", 23.5); await setv("bloomers_rise", 7);
  const s2 = await look();
  await setv("bloomers_rise", 5); await setv("bloomers_inseam", 8);
  const s3 = await look();
  check(s1.perr === "" && s1.f[0] === 745 && s1.f[3] === 245 && s1.f[5] === 460 && s2.perr === "" && s2.f[0] === 705 && s2.f[3] === 265 && s2.f[4] > r.f[4] + 30 && s3.perr === "" && s3.f[3] === 285 && s3.f[5] === 410 && s3.f[4] === r.f[4] && /脇の丈 28\.5 cm/.test(s3.notes), "かぼちゃパンツ: ゆとり 27.5 cm・股上に足す量 7 cm・股下 8 cm（ヒップ・脇の丈・裾の一周が変わる）", JSON.stringify([s1.perr, s1.f, s2.perr, s2.f, s3.perr, s3.f]));
  await setv("bloomers_inseam", 4);
  // 断る値
  await setv("hip", 105);
  const e1 = await look();
  check(/ヒップは 30〜100 cm にしてください/.test(e1.perr), "かぼちゃパンツ: ヒップの範囲", e1.perr);
  await setv("hip", 47); await setv("bloomers_inseam", 13);
  const e2 = await look();
  check(/股下は 1〜12 cm にしてください/.test(e2.perr), "かぼちゃパンツ: 股下の範囲", e2.perr);
  await setv("bloomers_inseam", 4); await setv("waist", 60); await setv("hip", 50); await setv("bloomers_ease", 10);
  const e3 = await look();
  check(/上の辺の一周 60\.0 cm（ヒップ \+ ゆとり）が、ウエスト 60\.0 cm \+ 4 cm より小さく、おなかを通りません（ヒップのゆとりを 14\.0 cm 以上/.test(e3.perr), "かぼちゃパンツ: おなかを通らない値は断る", e3.perr);
  await setv("waist", 45); await setv("bloomers_ease", 8); await setv("bloomers_inseam", 12);
  const e4 = await look();
  check(/裾の一周 30\.5 cm が、裾のゴムの長さの目安 29 cm（ヒップ × 0\.55 \+ 1\.5 cm）\+ 2 cm より小さくなります/.test(e4.perr), "かぼちゃパンツ: 裾がゴムより小さくなる値は断る", e4.perr);
  await setv("hip", 47); await setv("bloomers_ease", 23.5); await setv("bloomers_inseam", 4);
  // 注意: 小さいゆとり・小さい股上に足す量
  await setv("bloomers_ease", 10);
  const w1 = await look();
  check(/ヒップのゆとり 10\.0 cm は小さく、ふくらみが出にくくなります（ヒップ × 0\.25 = 11\.8 cm 以上が目安/.test(w1.perr) && w1.parts === PARTS && w1.ease === "100:tight", "かぼちゃパンツ: 小さいゆとりは注意（仕上がり寸法は「きつい」）", JSON.stringify([w1.perr, w1.ease]));
  await setv("bloomers_ease", 23.5); await setv("bloomers_rise", 1);
  const w2 = await look();
  check(/股上に足す量 1\.0 cm は小さく、しゃがむと後ろが下がりやすくなります（2 cm 以上が目安。おむつの上からはくときは 5 cm ほどに）/.test(w2.perr) && w2.parts === PARTS, "かぼちゃパンツ: 小さい股上に足す量は注意", w2.perr);
  await setv("bloomers_rise", 5);
  // 体の寸法を直すと「自分の寸法」になる。80 に戻すと最初と同じ
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && /^いちばん近い号: ベビー 80/.test(cu.hint) && cu.h === 800, "かぼちゃパンツ: 自分の寸法（いちばん近い号をベビーの表で知らせる。安全のひとことは残る）", JSON.stringify([cu.size, cu.hint, cu.h, cu.perr]));
  await tp.selectOption("#size", "80"); await settle(tp);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.v]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.v]), "かぼちゃパンツ: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.v, back.perr]));
  // 用尺: 左右対称に 2 枚。接着芯なし
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(110, true);
  check(m1.meters === 0.4 && !m1.err && !m1.fus && !/接着芯の用尺/.test(m1.txt) && m2.meters === 0.4 && !m2.err, "かぼちゃパンツの用尺（ベビー 80 は 110 cm 幅で 0.4 m。広げても二つ折りでも。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（「ベビー」の所。いちばん後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("かぼちゃパンツ") === 62 && pi("すっきりしたブルマ") === 63 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ba = sg.find((e) => e.textContent === "ベビー"), el = document.querySelector('[data-style="62"]'); return sg[sg.length - 1] === ba && !!(ba.compareDocumentPosition(el) & 4); }), "完成形は 72（かぼちゃパンツの 2 つは「ベビー」の所）", names.length + " " + pi("かぼちゃパンツ"));
  await tp.click(`[data-style="${pi("すっきりしたブルマ")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.bloomers_ease === 175 && p1.v.bloomers_inseam === 25 && p1.v.bloomers_rise === 50 && p1.v.hip === 470 && p1.parts === PARTS && p1.f[0] === 645 && p1.f[3] === 230 && p1.ease === "175:normal" && /すっきりしたブルマにしました（織物・ウエストと裾にゴム・ふくらみを抑えた短い形（ゆとりは号の値 − 6 cm、股下は号の値 − 1\.5 cm/.test(p1.msg) && /子どもの号に合わせて/.test(p1.msg), "完成形「すっきりしたブルマ」（ベビー 80: ゆとり 17.5 cm・股下 2.5 cm）", JSON.stringify([p1.perr, p1.v, p1.f, p1.ease, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("かぼちゃパンツ")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk, p2.v]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk, r.v]) && /かぼちゃパンツにしました/.test(p2.msg), "完成形「かぼちゃパンツ」は既定と同じ", JSON.stringify([p2.f, p2.v, p2.msg.slice(0, 80)]));
  // ベビーの 6 号と子どもの 6 号: 読むだけになる欄はなく、号の値と安全のひとこと。完成形 2 つとも注意なしに当たる
  const ROWS = [["50", 330, 340, 115], ["60", 400, 410, 130], ["70", 420, 440, 140], ["80", 450, 470, 155], ["90", 470, 510, 170], ["95", 475, 535, 175], ["100", 480, 560, 180], ["110", 500, 600, 194], ["120", 520, 650, 208], ["130", 540, 700, 222], ["140", 560, 760, 236], ["150", 590, 820, 250]];
  const r5 = (x) => Math.round(x / 5) * 5, bads = [];
  for (const [sz, waist, hip, cd] of ROWS) {
    const baby = +sz < 100, ease = r5((baby ? 0.5 : 0.4) * hip), rise = baby ? 50 : 30, ins = r5(0.5 * sz);
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("すっきりしたブルマ")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("かぼちゃパンツ")}"]`); await settle(tp);
    const k2 = await look();
    const ok = k0.perr === "" && k0.parts === PARTS && k0.offs === "" && k0.why === "" && k0.h === 10 * sz && [k0.v.waist, k0.v.hip, k0.v.crotch_depth, k0.v.bloomers_ease, k0.v.bloomers_rise, k0.v.bloomers_inseam, k0.v.bloomers_elastic].join() === [waist, hip, cd, ease, rise, ins, 15].join() && k0.f[0] === hip + ease && k0.f[3] === cd + rise + ins && k0.f[2] === r5(0.9 * waist) && k0.f[6] === r5(0.55 * hip + 15) && k0.ease === `${ease}:normal` && /^股下の前後の差=0\.00,/.test(k0.chk) && !k0.bad && k0.opt === `${baby ? "ベビー" : "子ども"} ${sz}`
      && (baby ? /ベビー服の安全: ひも・リボン・コードは付けない/.test(k0.spec) && !/子ども服の安全/.test(k0.spec) : /子ども服の安全: ウエストや裾に、外へ出るひも・コード・リボンは付けない/.test(k0.spec) && !/ベビー服の安全/.test(k0.spec))
      && k1.perr === "" && k1.v.bloomers_ease === ease - 60 && k1.v.bloomers_inseam === ins - 15 && k1.v.bloomers_rise === rise && k1.v.hip === hip && k1.parts === PARTS && /normal$/.test(k1.ease) && /子どもの号に合わせて/.test(k1.msg) && /ひも・リボン・スナップは付けません/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && JSON.stringify(k2.v) === JSON.stringify(k0.v) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) bads.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.h, k0.v, k0.f, k0.ease, k0.opt, k1.perr, k1.v, k1.ease, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(bads.length === 0, "ベビー・子どものかぼちゃパンツ: 12 の号で、使えない欄はなく、号の値になり、完成形 2 つが当たる・安全のひとこと", bads.join(" / "));
  // イメージ図の体つき: ベビーは頭が大きい（50 で 4 頭身、80 で 4.9 頭身。100 から上は今までと同じ 5.5 頭身から）
  const heads = [];
  for (const sz of ["50", "80", "100"]) { await tp.selectOption("#size", sz); await settle(tp); heads.push(await tp.evaluate((BL) => { const v = __cad.toSend(__cad.state.values[BL] || {}), h = __cad.figHeight(BL), m = /a([\d.]+) ([\d.]+) 0 1 0/.exec(__cad.silhouette(BL, v, h).body.find((d) => /a[\d.]+ [\d.]+ 0 1 0/.test(d))); return +(h / (2 * m[2])).toFixed(2); }, BL)); }
  check(heads.join() === "4,4.9,5.5", "ベビーの号のイメージ図（頭身: 50 は 4、80 は 4.9、子ども 100 は 5.5）", heads.join());
  // 子どもの 110: 号の値。グレーディングは子どもの 6 号
  await tp.selectOption("#size", "110"); await settle(tp);
  const k = await look();
  check([k.v.waist, k.v.hip, k.v.crotch_depth, k.v.bloomers_ease, k.v.bloomers_rise, k.v.bloomers_inseam].join() === "500,600,194,240,30,55" && k.f.join() === "840,842,450,279,515,513,345" && k.opt === "子ども 110", "子どものかぼちゃパンツ 110: 号の値（仕上がりのヒップ 84 cm・脇の丈 27.9 cm）", JSON.stringify([k.v, k.f]));
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grk = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // ベビー 80 へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "80"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]) && /ベビー服の安全/.test(a.spec), "かぼちゃパンツ: ベビー 80 に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("BLOOMERS LEG") };
  });
  check(out.pdfOk && out.pages >= 2 && out.dxfOk && out.layers && out.labels, "かぼちゃパンツの PDF・DXF（1 パーツ）", JSON.stringify(out));
  // グレーディング: ベビーの表の 6 行（50〜95）で線の数がそろう。すっきりしたブルマでも、どの号も作れる
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  await tp.selectOption("#size", "95"); await settle(tp);
  await tp.click(`[data-style="${pi("すっきりしたブルマ")}"]`); await settle(tp);
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grs = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  const BG = "50:ok,60:ok,70:ok,80:ok,90:ok,95:ok";
  check(gr.join() === BG && grs.join() === BG && grk.join() === "100:ok,110:ok,120:ok,130:ok,140:ok,150:ok", "かぼちゃパンツのグレーディング（ベビーの表の 6 行。95 で当てたすっきりしたブルマも。子どもの号では子どもの 6 号）", gr.join(" ") + " / " + grs.join(" ") + " / " + grk.join(" "));
  // 保存 → 開き直しても、行と値が残る
  await tp.click(`[data-style="${pi("かぼちゃパンツ")}"]`); await settle(tp);
  await tp.selectOption("#size", "60"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "120"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "60" && re.v.hip === 410 && re.v.bloomers_ease === 205 && re.v.bloomers_rise === 50 && re.h === 600 && re.perr === "", "かぼちゃパンツ: 作業ファイルに行が残る（ベビー 60）", JSON.stringify([re.size, re.v, re.perr]));
  // ほかのアイテムの号の欄に、ベビーの行は出ない（レギンスは婦人 6 + 子ども 6 のまま）
  await tp.selectOption("#garment", "leggings"); await settle(tp);
  const og = await tp.evaluate(() => ({ groups: [...document.querySelectorAll("#size optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), size: document.getElementById("size").value, all: __cad.state.meta.garments.filter((g) => g.sizes.some((s) => s.table === "b")).map((g) => g.id).join() }));
  check(og.groups === "婦人:6,子ども（身長 cm）:6" && og.size === "9" && og.all === "bloomers,stai,babyvest,babyhat", "ベビーの表はかぼちゃパンツ・スタイ・ベビーベスト・ベビーの帽子だけ（ほかのアイテムの号の欄は今までどおり）", JSON.stringify(og));
  // 使い方に項目がある
  check(await tp.evaluate(() => /かぼちゃパンツ・ブルマ（ベビー・子ども）: アイテム「かぼちゃパンツ・ブルマ（ベビー・子ども）」は/.test(document.body.innerHTML)), "使い方にかぼちゃパンツの項目");
  check(terrs.length === 0, "かぼちゃパンツ: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // スタイ・よだれかけ（ST-01〜ST-20）: 織物で作る、丸い形のスタイ。パーツは 1 つ（表 1・裏 1）。首の後ろを、縫い付ける面ファスナーで留める。
  // 号の欄は、婦人の号の代わりにベビーの表（50〜95、既定 80）だけ。ひも・ボタン・スナップ・金具を使う欄がないので、
  // 号で読むだけになる欄はない。安全のひとこと（寝かせるときは外す・面ファスナーの付け方）は、号や自分の寸法に関わらずいつも出る
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const ST = "stai";
  await tp.selectOption("#garment", ST); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((ST) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === ST), v = __cad.toSend(c.values[ST] || {}), h = __cad.figHeight(ST);
    const s = __cad.silhouette(ST, v, h), sb = __cad.silhouette(ST, v, h, true), fin = __cad.finishedSizes(ST, c.geo, v);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, h, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opts: [...sel.options].map((o) => o.textContent).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((q) => q.label).join(), f: fin.map((q) => Math.round(q.finished)), ease: fin.filter((r) => r.ease != null).map((r) => `${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent, defs: c.meta.garments.filter((x) => x.default_size).map((x) => `${x.id}:${x.default_size}`).join() };
  }, ST);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "Stai:2:false:", CHK = "衿ぐりと首回りの差=0.00,左右の帯の先の差=0.00";
  const r = await look();
  check(r.size === "80" && r.opt === "ベビー 80" && r.groups === "" && r.opts === "ベビー 50,ベビー 60,ベビー 70,ベビー 80,ベビー 90,ベビー 95,自分の寸法" && r.hint === "" && r.h === 800 && r.defs === "hat:56,bloomers:80,stai:80,tulip:56,babyvest:80,babyhat:80", "スタイの号の欄（ベビー 6 だけ。最初はベビー 80。婦人・子どもの号はない）", JSON.stringify([r.size, r.opt, r.groups, r.opts, r.hint, r.h, r.defs]));
  check(r.ja === "スタイ・よだれかけ（ベビー）" && r.names.join() === "neck,seam_allowance,stai_ease,stai_length,stai_width,stai_strap" && r.flags === 0 && r.units === "" && r.rows === "bbbbbb" && [r.v.neck, r.v.seam_allowance, r.v.stai_ease, r.v.stai_length, r.v.stai_width, r.v.stai_strap].join() === "250,10,40,140,240,45" && r.offs === "" && r.why === "" && r.perr === "", "スタイの欄（採寸 2 + 形 4。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "4" && r.notches === "3" && r.chk === CHK, "スタイのパーツ（1 つを 表 1・裏 1 の 2 枚。芯なし。留めた衿ぐりが 首回り + ゆとり）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk);
  check(r.notes === "留めた衿ぐり 29.0 cm,丈 14.0 cm・幅 24.0 cm,首の後ろを面ファスナーで留める,ひも・スナップなし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "1,1,1,2" && !r.bad, "スタイのイメージ図（前は胸に下がる丸い形、後ろは重ねた帯と面ファスナー）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "衿ぐり（留めたとき）,衿ぐりの円の直径,幅,高さ,丈,首に回る帯の幅" && r.f.join() === "290,114,240,290,140,45" && r.ease === "40:normal", "スタイの仕上がり寸法（留めた衿ぐり 29 cm = 首回り + 4 cm・幅 24 × 高さ 29 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/織物用です。面ファスナーの中心どうしを重ねて留めたときの衿ぐりの一周は 29\.0 cm（首回り \+ ゆとり。首との間に大人の指が 2 本入るのが目安）、衿ぐりの円の直径は 11\.4 cm。全体は 幅 24\.0 × 高さ 29\.0 cm、丈（衿ぐりの前中心から下の端まで）は 14\.0 cm、首に回る帯の幅は 4\.5 cm です（幅は 20\.5〜30\.5 cm の間で作れます）/.test(r.fit) && /表と裏を同じ型紙で 1 枚ずつ裁ちます（左右が同じ形）/.test(r.fit) && /留め具は、縫い付ける面ファスナー（2\.5 cm 角）だけです/.test(r.fit) && /表布も裏布も、布の表を見て左の帯の先に付けます（表布にかたい面、裏布にやわらかい面）/.test(r.fit) && /ひも・リボン・ボタン・スナップは使いません。寝かせるとき・目を離すときは、必ず外します/.test(r.fit), "スタイの合わせの文（留めた衿ぐり・大きさ・面ファスナーの付け方・外すとき）", r.fit);
  check(!/縫い代の端をロックミシン/.test(r.spec) && !/接着芯を貼る/.test(r.spec) && /同じ型紙で 表 1 枚・裏 1 枚を裁つ/.test(r.spec) && /面ファスナーを先に付ける（縫い合わせる前/.test(r.spec) && /2\.5 cm 幅の縫い付ける面ファスナーを 2\.5 cm に切り、四つの角を丸く切る/.test(r.spec) && /表布の印に かたい面（フック）、裏布の印に やわらかい面（ループ）/.test(r.spec) && /四辺の際を縫ってから、対角にも ×（ばつ）の形に縫う/.test(r.spec) && /アイロン接着・両面テープ・接着剤だけで付けない/.test(r.spec) && /返し口を 6 cm 残して、縫い代 1\.0 cm でぐるりと縫う/.test(r.spec) && /衿ぐり（へこんだカーブ）は 1 cm おきに/.test(r.spec) && /ぐるりと一周ステッチで押さえる/.test(r.spec) && /留めたときの衿ぐりは 29\.0 cm/.test(r.spec), "スタイの縫う順番（面ファスナー → 中表に縫う → 切り込み → 返す → ステッチ → 留めて確かめる）", r.spec.slice(0, 600));
  check(/ベビー服の安全: 寝かせるとき・車や抱っこひもで眠ったとき・目を離すときは、スタイを必ず外す/.test(r.spec) && /必ず外れるとは限りません/.test(r.spec) && /ひも・リボン・コードで結ぶ形にはしない/.test(r.spec) && /家で打つスナップは、打ち方が悪いと取れることがあるので、この型紙では使いません/.test(r.spec) && /洗うたびに、はがれかけ・糸のほつれがないか確かめる/.test(r.spec) && /首との間に大人の指が 2 本入るゆるさ/.test(r.spec), "スタイのベビー服の安全のひとこと（外すとき・ひもとスナップを使わない・面ファスナーの確かめ）", r.spec.slice(-500));
  // ゆとり・丈・幅・帯の幅: 衿ぐり・高さ・幅・帯が変わる
  await setv("stai_ease", 5);
  const s1 = await look();
  await setv("stai_ease", 4); await setv("stai_length", 17);
  const s2 = await look();
  await setv("stai_length", 14); await setv("stai_width", 27);
  const s3 = await look();
  await setv("stai_width", 24); await setv("stai_strap", 5.5);
  const s4 = await look();
  check(s1.perr === "" && s1.f[0] === 300 && s1.f[1] > r.f[1] && s1.f[2] === 240 && s1.ease === "50:normal" && s2.perr === "" && s2.f[0] === 290 && s2.f[4] === 170 && s2.f[3] === r.f[3] + 30 && s2.f[2] === 240 && s3.perr === "" && s3.f[2] === 270 && s3.f[3] === r.f[3] && s3.f[0] === 290 && /幅 27\.0 cm/.test(s3.notes) && s4.perr === "" && s4.f[5] === 55 && s4.f[0] === 290 && s4.f[3] > r.f[3] + 8 && s4.chk === CHK, "スタイ: ゆとり 5 cm・丈 17 cm・幅 27 cm・帯の幅 5.5 cm（衿ぐり・高さ・幅・帯が変わり、留めた衿ぐりは合ったまま）", JSON.stringify([s1.perr, s1.f, s1.ease, s2.perr, s2.f, s3.perr, s3.f, s4.perr, s4.f, s4.chk]));
  await setv("stai_strap", 4.5);
  // 断る値
  await setv("stai_width", 19);
  const e1 = await look();
  check(/幅は 20\.5〜30\.5 cm にしてください（首回り・ゆとり・帯の幅・丈で決まる範囲/.test(e1.perr), "スタイ: 幅の範囲（帯の輪より細くはできない。作れる範囲を知らせる）", e1.perr);
  await setv("stai_width", 24); await setv("stai_ease", 9);
  const e2 = await look();
  check(/首回りのゆとりは 2〜8 cm にしてください/.test(e2.perr), "スタイ: ゆとりの範囲", e2.perr);
  await setv("stai_ease", 4); await setv("seam_allowance", 1.3);
  const e3 = await look();
  check(/縫い代は 0\.5〜1\.2 cm にしてください/.test(e3.perr), "スタイ: 縫い代の範囲（左右の帯の先の裁ち線が重ならない所まで）", e3.perr);
  await setv("seam_allowance", 1); await setv("stai_strap", 3.5);
  const e4 = await look();
  check(/首に回る帯の幅は 4〜6 cm にしてください/.test(e4.perr), "スタイ: 帯の幅の範囲（面ファスナーが入る幅）", e4.perr);
  await setv("stai_strap", 4.5);
  // 注意: きつい首・ゆるい首・長い丈
  await setv("stai_ease", 2.5);
  const w1 = await look();
  check(/首回りのゆとり 2\.5 cm は小さく、首がきつくなります（3 cm 以上が目安。留めたとき、首との間に大人の指が 2 本入るように）/.test(w1.perr) && w1.parts === PARTS && w1.ease === "25:tight", "スタイ: 小さいゆとりは注意（仕上がり寸法は「きつい」）", JSON.stringify([w1.perr, w1.ease]));
  await setv("stai_ease", 7);
  const w2 = await look();
  check(/首回りのゆとり 7\.0 cm は大きく、あごの下にすき間ができて/.test(w2.perr) && w2.parts === PARTS && w2.ease === "70:loose", "スタイ: 大きいゆとりは注意（仕上がり寸法は「ゆるい」）", JSON.stringify([w2.perr, w2.ease]));
  await setv("stai_ease", 4); await setv("stai_length", 21);
  const w3 = await look();
  check(/丈 21\.0 cm は長く、はいはいのときに手やひざで踏んで、首が引っぱられることがあります（20 cm までが目安/.test(w3.perr) && w3.parts === PARTS, "スタイ: 長い丈は注意（踏んで首が引っぱられる）", w3.perr);
  await setv("stai_length", 14);
  // 首回りを直すと「自分の寸法」になる。安全のひとことは残る。80 に戻すと最初と同じ
  await setv("neck", 25.3);
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && /^いちばん近い号: ベビー 80/.test(cu.hint) && cu.h === 800 && cu.f[0] === 293 && /ベビー服の安全: 寝かせるとき/.test(cu.spec), "スタイ: 自分の寸法（首回りを直すと切り替わる。いちばん近い号を首回りで知らせる。安全のひとことは残る）", JSON.stringify([cu.size, cu.hint, cu.h, cu.f, cu.perr]));
  // 元の号が分からない自分の寸法（開いたファイル・採寸プロフィール）でも、安全のひとことは出る
  const saved = await tp.evaluate(() => { const s = __cad.state.sizeFrom; __cad.state.sizeFrom = {}; return s; });
  const cu2 = await look();
  await tp.evaluate((s) => { __cad.state.sizeFrom = s; }, saved);
  check(cu2.h === undefined && /ベビー服の安全: 寝かせるとき・車や抱っこひもで眠ったとき・目を離すときは、スタイを必ず外す/.test(cu2.spec) && !cu2.bad, "スタイ: 元の号が分からない自分の寸法でも、安全のひとことが出る", JSON.stringify([cu2.h, cu2.spec.slice(-200)]));
  await setv("neck", 46);
  const e5 = await look();
  check(/首回りは 20〜45 cm にしてください/.test(e5.perr), "スタイ: 首回りの範囲", e5.perr);
  await tp.selectOption("#size", "80"); await settle(tp);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.v]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.v]), "スタイ: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.v, back.perr]));
  // 用尺: 同じ型紙を 2 枚。接着芯なし
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(110, true);
  check(m1.meters === 0.4 && !m1.err && !m1.fus && !/接着芯の用尺/.test(m1.txt) && m2.meters === 0.4 && !m2.err, "スタイの用尺（ベビー 80 は 110 cm 幅で 0.4 m。広げても二つ折りでも。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（「ベビー」の所。いちばん後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("スタイ") === 64 && pi("大きめのスタイ") === 65 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ba = sg.find((e) => e.textContent === "ベビー"), el = document.querySelector('[data-style="64"]'), bl = document.querySelector('[data-style="63"]'); return sg[sg.length - 1] === ba && sg.filter((e) => e.textContent === "ベビー").length === 1 && !!(ba.compareDocumentPosition(el) & 4) && !!(bl.compareDocumentPosition(el) & 4); }), "完成形は 72（スタイの 2 つは「ベビー」の所。かぼちゃパンツの後ろ）", names.length + " " + pi("スタイ"));
  await tp.click(`[data-style="${pi("大きめのスタイ")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.stai_length === 180 && p1.v.stai_width === 270 && p1.v.neck === 250 && p1.v.stai_ease === 40 && p1.parts === PARTS && p1.f[0] === 290 && p1.f[2] === 270 && p1.f[4] === 180 && p1.chk === CHK && /大きめのスタイにしました（織物・丈と幅を大きくした形（丈は号の値 \+ 4 cm、幅は号の値 \+ 3 cm/.test(p1.msg) && /子どもの号に合わせて/.test(p1.msg), "完成形「大きめのスタイ」（ベビー 80: 丈 18 cm・幅 27 cm。衿ぐりは同じ）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("スタイ")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk, p2.v]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk, r.v]) && /スタイにしました/.test(p2.msg), "完成形「スタイ」は既定と同じ", JSON.stringify([p2.f, p2.v, p2.msg.slice(0, 80)]));
  // ベビーの 6 号: 読むだけになる欄はなく、号の値と安全のひとこと。完成形 2 つとも注意なしに当たる
  const ROWS = [["50", 220], ["60", 230], ["70", 240], ["80", 250], ["90", 260], ["95", 265]];
  const r5 = (x) => Math.round(x / 5) * 5, bads = [];
  for (const [sz, neck] of ROWS) {
    const len = r5(sz * 1 + 60), wid = r5(0.96 * neck);
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("大きめのスタイ")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("スタイ")}"]`); await settle(tp);
    const k2 = await look();
    const ok = k0.perr === "" && k0.parts === PARTS && k0.offs === "" && k0.why === "" && k0.h === 10 * sz && [k0.v.neck, k0.v.seam_allowance, k0.v.stai_ease, k0.v.stai_length, k0.v.stai_width, k0.v.stai_strap].join() === [neck, 10, 40, len, wid, 45].join() && k0.f[0] === neck + 40 && k0.f[2] === wid && k0.f[4] === len && k0.ease === "40:normal" && k0.chk === CHK && !k0.bad && k0.opt === `ベビー ${sz}` && /ベビー服の安全: 寝かせるとき/.test(k0.spec) && !/子ども服の安全/.test(k0.spec)
      && k1.perr === "" && k1.v.stai_length === len + 40 && k1.v.stai_width === wid + 30 && k1.v.neck === neck && k1.parts === PARTS && k1.f[0] === neck + 40 && k1.chk === CHK && /子どもの号に合わせて/.test(k1.msg) && /ひも・リボン・スナップは付けません/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && JSON.stringify(k2.v) === JSON.stringify(k0.v) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) bads.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.h, k0.v, k0.f, k0.ease, k0.opt, k0.chk, k1.perr, k1.v, k1.f, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(bads.length === 0, "ベビーのスタイ: 6 つの号で、使えない欄はなく、号の値になり、完成形 2 つが当たる・安全のひとこと", bads.join(" / "));
  // ベビー 80 へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "80"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]) && /ベビー服の安全/.test(a.spec), "スタイ: ベビー 80 に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("BABY BIB") };
  });
  check(out.pdfOk && out.pages >= 2 && out.dxfOk && out.layers && out.labels, "スタイの PDF・DXF（1 パーツ）", JSON.stringify(out));
  // グレーディング: ベビーの表の 6 行（50〜95）で線の数がそろう。95 で当てた大きめのスタイでも、どの号も作れる
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  await tp.selectOption("#size", "95"); await settle(tp);
  await tp.click(`[data-style="${pi("大きめのスタイ")}"]`); await settle(tp);
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grs = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  await tp.selectOption("#size", "50"); await settle(tp);
  await tp.click(`[data-style="${pi("大きめのスタイ")}"]`); await settle(tp);
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grt = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  const BG = "50:ok,60:ok,70:ok,80:ok,90:ok,95:ok";
  check(gr.join() === BG && grs.join() === BG && grt.join() === BG, "スタイのグレーディング（ベビーの表の 6 行。95・50 で当てた大きめのスタイも）", gr.join(" ") + " / " + grs.join(" ") + " / " + grt.join(" "));
  // 保存 → 開き直しても、行と値が残る
  await tp.click(`[data-style="${pi("スタイ")}"]`); await settle(tp);
  await tp.selectOption("#size", "60"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "95"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "60" && re.v.neck === 230 && re.v.stai_length === 120 && re.v.stai_width === 220 && re.h === 600 && re.perr === "", "スタイ: 作業ファイルに行が残る（ベビー 60）", JSON.stringify([re.size, re.v, re.perr]));
  // サロペットスカートの胸当ての欄（bib_width など）とは別の欄・別のパーツ（名前がぶつからない）
  await tp.selectOption("#garment", "salopette"); await settle(tp);
  const sal = await tp.evaluate(() => ({ parts: __cad.state.geo.parts.map((q) => q.name).join(), stai: __cad.state.meta.garments.find((g) => g.id === "salopette").fields.filter((f) => /^stai_/.test(f.name)).length, bib: __cad.state.meta.garments.find((g) => g.id === "stai").fields.filter((f) => /^bib_/.test(f.name)).length, size: document.getElementById("size").value, groups: [...document.querySelectorAll("#size optgroup")].map((o) => `${o.label}:${o.children.length}`).join() }));
  check(/(^|,)Bib(,|$)/.test(sal.parts) && !/Stai/.test(sal.parts) && sal.stai === 0 && sal.bib === 0 && sal.size === "9" && sal.groups === "婦人:6,子ども（身長 cm）:6", "スタイとサロペットスカートの胸当ては、別の欄・別のパーツ（サロペットスカートの号の欄は今までどおり）", JSON.stringify(sal));
  // 使い方に項目がある
  check(await tp.evaluate(() => /スタイ・よだれかけ（ベビー）: アイテム「スタイ・よだれかけ（ベビー）」は/.test(document.body.innerHTML) && /寝かせるとき・目を離すときは、スタイを必ず外してください/.test(document.body.innerHTML)), "使い方にスタイの項目（外すときの注意つき）");
  check(terrs.length === 0, "スタイ: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // チューリップハット（6 枚はぎの帽子、TH-01〜TH-20）: 織物で作る、クラウンとつばが続いた帽子。型紙はパネル 1 つ（表 6 枚・裏 6 枚）。
  // 号の欄は、バケットハットと同じ頭まわりの表（52〜62 cm、既定 56）と子ども。あごひも・ゴム・ボタン・金具を使う欄がないので、
  // 子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const TL = "tulip";
  const first = await tp.evaluate(() => ({ size: document.getElementById("size").value, defs: __cad.state.meta.garments.filter((g) => g.default_size).map((g) => `${g.id}:${g.default_size}`).join(), n: __cad.state.meta.garments.length, last: __cad.state.meta.garments[30].id }));
  await tp.selectOption("#garment", TL); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((TL) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === TL), v = __cad.toSend(c.values[TL] || {}), h = __cad.figHeight(TL);
    const s = __cad.silhouette(TL, v, h), sb = __cad.silhouette(TL, v, h, true), fin = __cad.finishedSizes(TL, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), box: c.geo.parts.map((q) => { const xs = q.stitch.map((a) => a[0]), ys = q.stitch.map((a) => a[1]); return [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round); }), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((r) => r.label).join(), f: ["かぶり口（頭まわりの線）", "パネルの幅", "クラウンの深さ", "つばの幅", "はぎ目の長さ", "裾の一周", "つばの先から先まで", "つばの下がり"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, TL);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "TulipPanel:12:false:", CHK = "左右のはぎ目の差=0.00,裾の一周の差=0.00";
  const r = await look();
  check(first.size === "9" && first.n === 33 && first.last === TL && first.defs === "hat:56,bloomers:80,stai:80,tulip:56,babyvest:80,babyhat:80" && r.size === "56" && r.opt === "頭まわり 56 cm" && r.groups === "頭まわり（cm）:6,子ども（身長 cm）:6" && r.hint === "", "チューリップハットの号の欄（バケットハットと同じ、頭まわりの表 6 + 子ども 6。最初は 56 cm。31 個目のアイテム）", JSON.stringify([first, r.size, r.opt, r.groups, r.hint]));
  check(r.ja === "帽子（6 枚はぎのチューリップハット）" && r.names.join() === "head,seam_allowance,tulip_ease,tulip_crown,tulip_brim,tulip_slope" && r.flags === 0 && r.units === "tulip_slope:deg" && r.rows === "hhhhhhkkkkkk" && [r.v.head, r.v.seam_allowance, r.v.tulip_ease, r.v.tulip_crown, r.v.tulip_brim, r.v.tulip_slope].join() === "560,10,15,160,60,60" && r.offs === "" && r.why === "" && r.perr === "", "チューリップハットの欄（採寸 2 + 形 4。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "3" && r.notches === "2" && r.chk === CHK && JSON.stringify(r.box) === "[[-62,62,0,220]]", "チューリップハットのパーツ（パネル 1 つを 12 枚 = 表 6 + 裏 6。接着芯なし。線は 裾・左右のはぎ目、合印 2 つ。縦 22 cm × 裾の幅 12.4 cm）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk + " " + JSON.stringify(r.box));
  check(r.notes === "かぶり口 57.5 cm,クラウンの深さ 16.0 cm,つばの幅 6.0 cm・傾き 60°,6 枚はぎ・裏つき・あごひもなし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "1,3,1,3" && !r.bad, "チューリップハットのイメージ図（頭にかぶせた丸いクラウンとつば、はぎ目 2 本）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "かぶり口（頭まわりの線）,パネルの幅,クラウンの深さ,つばの幅,はぎ目の長さ,裾の一周,つばの先から先まで,つばの下がり" && r.f.join() === "575,96,160,60,220,763,243,52" && r.ease === "15:normal", "チューリップハットの仕上がり寸法（かぶり口 57.5 cm = 頭まわり + 1.5 cm・パネルの幅 9.6 cm・裾の一周 76.3 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/かぶり口（頭まわりの線）は 57\.5 cm（頭まわり \+ ゆとり）。型紙はパネル 1 つで、頭まわりの線での幅は 9\.6 cm（かぶり口 ÷ 6）、てっぺんから裾のまん中まで 22\.0 cm（クラウンの深さ 16\.0 cm \+ つばの幅 6\.0 cm）、はぎ目の長さは 22\.0 cm です。裾の一周は 76\.3 cm（かぶったときの先から先まで およそ 24\.3 cm、つばはかぶり口から およそ 5\.2 cm 下がります）。クラウンは、てっぺんから 14\.4 cm が丸み（半球を 6 つに割った形。その下 1\.6 cm は、はぎ目がまっすぐ）で、てっぺんに集まる角は 6 枚で 332° です/.test(r.fit) && /表と裏を同じ型紙で裁ちます（表 6 枚・裏 6 枚/.test(r.fit) && /接着芯は使いません。あごひも・ゴム・ボタン・金具は使いません/.test(r.fit), "チューリップハットの合わせの文（かぶり口・パネル・裾の一周・クラウンの丸みとまっすぐな部分・てっぺんの角・枚数）", r.fit);
  check(!/(^|\n)接着芯を貼る/.test(r.spec) && /接着芯は使わない/.test(r.spec) && !/縫い代の端をロックミシン/.test(r.spec) && /生地は、表が薄手〜中肉の織物/.test(r.spec) && /表: パネル 6 枚、裏: 同じ型紙で パネル 6 枚/.test(r.spec) && /パネルを 3 枚ずつはぐ（表・裏それぞれ）/.test(r.spec) && /はぎ目 22\.0 cm/.test(r.spec) && /半分どうしを合わせる（表・裏それぞれ）/.test(r.spec) && /6 本のはぎ目が 1 点に集まる/.test(r.spec) && /返し口にしておく/.test(r.spec) && /裾の一周 76\.3 cm/.test(r.spec) && /返し口をまつってふさぐ/.test(r.spec) && /あごひも・ゴム・ボタン・金具は使わない/.test(r.spec) && !/子ども用の安全/.test(r.spec), "チューリップハットの縫う順番（3 枚ずつはぐ → 半分どうし → 表と裏の裾を縫う → 返す。ひも・ボタンの行はない）", r.spec);
  // クラウンの深さ: 丸みの長さ（かぶり口 ÷ 4 = 14.4 cm）より深い分は、まっすぐな部分が伸びる（てっぺんの角は同じ）。つばの形（裾の一周）は変わらない
  await setv("tulip_crown", 18);
  const c1 = await look();
  check(c1.perr === "" && c1.f[2] === 180 && c1.f[5] === 763 && c1.box[0][3] === 240 && c1.box[0][1] === 62 && c1.f[4] === 240 && c1.chk === CHK && /てっぺんから 14\.4 cm が丸み（半球を 6 つに割った形。その下 3\.6 cm は、はぎ目がまっすぐ）で、てっぺんに集まる角は 6 枚で 332°/.test(c1.fit) && /クラウンの深さ 18\.0 cm/.test(c1.notes), "チューリップハット: クラウンの深さ 18 cm（まっすぐな部分が 2 cm 伸びて、パネルとはぎ目が 2 cm 長くなる。てっぺんの角と裾は同じ）", JSON.stringify([c1.perr, c1.f, c1.box, c1.fit.slice(150, 260)]));
  await setv("tulip_crown", 16);
  // つばの幅と傾き: 水平に近いほど裾の一周が長い。頭まわりの線での幅は変わらない
  await setv("tulip_slope", 75);
  const s1 = await look();
  await setv("tulip_brim", 7.5); await setv("tulip_slope", 50);
  const s2 = await look();
  check(s1.perr === "" && s1.f[5] === 673 && s1.f[0] === 575 && s1.f[1] === 96 && s1.chk === CHK && s2.perr === "" && s2.f[5] === 878 && s2.f[3] === 75 && s2.f[6] === 279 && s2.f[1] === 96 && s2.chk === CHK && /つばの幅 7\.5 cm・傾き 50°/.test(s2.notes) && s2.box[0][3] === 235, "チューリップハット: つばの傾き 75°・幅 7.5 cm 傾き 50°（裾の一周が変わり、頭まわりの線での幅は同じ）", JSON.stringify([s1.perr, s1.f, s2.perr, s2.f, s2.chk, s2.box]));
  await setv("tulip_brim", 6); await setv("tulip_slope", 60);
  // 断る値
  await setv("head", 70);
  const e1 = await look();
  check(/頭まわりは 44〜66 cm にしてください/.test(e1.perr), "チューリップハット: 頭まわりの範囲", e1.perr);
  await setv("head", 56); await setv("tulip_brim", 11);
  const e2 = await look();
  check(/つばの幅は 4〜10 cm にしてください/.test(e2.perr), "チューリップハット: つばの幅の範囲", e2.perr);
  await setv("tulip_brim", 6); await setv("tulip_slope", 40);
  const e3 = await look();
  check(/つばの傾きは 45〜80° にしてください（0 が水平、大きいほど下向き）/.test(e3.perr), "チューリップハット: つばの傾きの範囲", e3.perr);
  await setv("tulip_slope", 60); await setv("tulip_crown", 12.5);
  const e4 = await look();
  check(/クラウンの深さ 12\.5 cm は、かぶり口 57\.5 cm に対して浅く、てっぺんに集まる 6 枚の角の合計が 360° を超えて波打ちます（クラウンの深さを 13\.5 cm 以上にしてください）/.test(e4.perr), "チューリップハット: 浅すぎるクラウン（てっぺんが波打つ）は断る", e4.perr);
  await setv("tulip_crown", 16); await setv("tulip_brim", 4); await setv("tulip_slope", 45);
  const e5 = await look();
  check(/つばの幅 4\.0 cm・傾き 45° は、6 枚のパネルの裾では広げきれません（裾の弧が深くなりすぎます。つばの傾きを 52° 以上にするか、つばの幅を大きくしてください）/.test(e5.perr), "チューリップハット: 短いつばを水平に近く開く値は断る（作れる傾きを知らせる）", e5.perr);
  await setv("tulip_slope", 52);
  const e6 = await look();
  check(e6.perr === "" && e6.chk === CHK && e6.f[3] === 40, "チューリップハット: 知らせた傾き（52°）にすると作れる", JSON.stringify([e6.perr, e6.f, e6.chk]));
  await setv("tulip_brim", 6); await setv("tulip_slope", 60);
  // 注意: 浅いクラウン・深いクラウン・目にかかるつば・小さいゆとり
  await setv("tulip_crown", 14);
  const w1 = await look();
  check(/クラウンの深さ 14\.0 cm は浅く、脱げやすくなります（頭まわり × 0\.26 = 14\.6 cm 以上が目安）/.test(w1.perr) && w1.parts === PARTS && /クラウンは、てっぺんから 14\.0 cm が丸み（かぶり口の 4 分の 1 より浅いので、半球を縮めた形）で、てっぺんに集まる角は 6 枚で 339°/.test(w1.fit), "チューリップハット: 浅いクラウンは注意（丸みを深さに縮める。まっすぐな部分はない）", w1.perr + " " + w1.fit);
  await setv("tulip_crown", 19);
  const w2 = await look();
  check(/クラウンの深さ 19\.0 cm は深く、かぶり口が眉や耳より下がって、つばが目にかかります（頭まわり × 0\.33 = 18\.5 cm 以下が目安）/.test(w2.perr) && w2.parts === PARTS, "チューリップハット: 深いクラウンは注意", w2.perr);
  await setv("tulip_crown", 16); await setv("tulip_brim", 8);
  const w3 = await look();
  check(/つばが、かぶり口から 6\.9 cm 下がります（つばの幅 × sin 傾き）。目にかかって前が見えにくくなります（頭まわり × 0\.115 = 6\.4 cm 以下が目安/.test(w3.perr) && w3.parts === PARTS, "チューリップハット: 目にかかるつばは注意", w3.perr);
  await setv("tulip_brim", 6); await setv("tulip_ease", 0);
  const w4 = await look();
  check(/頭まわりのゆとり 0\.0 cm は小さく、縫い代と裏の厚みできつくなります/.test(w4.perr) && w4.ease === "0:tight", "チューリップハット: 小さいゆとりは注意（仕上がり寸法は「きつい」）", JSON.stringify([w4.perr, w4.ease]));
  await setv("tulip_ease", 1.5);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.box]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.box]), "チューリップハット: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 用尺: 表と裏を合わせた 12 枚。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 0.5 && !m1.err && m1.fus === null && !/接着芯の用尺/.test(m1.txt) && m2.meters === 0.3 && !m2.err, "チューリップハットの用尺（頭まわり 56 cm は広げた 110 cm 幅で 0.5 m、二つ折りの 150 cm 幅で 0.3 m。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（帽子の所。バケットハットの 2 つの後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("チューリップハット") === 66 && pi("つば広のチューリップハット") === 67 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ha = sg.find((e) => e.textContent === "帽子"), by = sg.find((e) => e.textContent === "ベビー"), el = document.querySelector('[data-style="66"]'), hat = document.querySelector('[data-style="61"]'); return sg[sg.length - 1] === by && !!(ha.compareDocumentPosition(el) & 4) && !!(hat.compareDocumentPosition(el) & 4) && !!(el.compareDocumentPosition(by) & 4); }), "完成形は 72（チューリップハットの 2 つは「帽子」の所、バケットハットの後ろ）", names.length + " " + pi("チューリップハット"));
  await tp.click(`[data-style="${pi("つば広のチューリップハット")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.tulip_brim === 75 && p1.v.tulip_slope === 50 && p1.v.head === 560 && p1.v.tulip_crown === 160 && p1.parts === PARTS && p1.f[5] === 878 && /つば広のチューリップハットにしました（6 枚はぎ・つばを広く（幅 7\.5 cm）/.test(p1.msg), "完成形「つば広のチューリップハット」（つばの幅 7.5 cm・傾き 50°）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("チューリップハット")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /チューリップハットにしました/.test(p2.msg), "完成形「チューリップハット」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 頭まわりのゆとりは、完成形を当てても残る（ほかのアイテムのゆとりと同じ扱い）
  await setv("tulip_ease", 2.5);
  await tp.click(`[data-style="${pi("つば広のチューリップハット")}"]`); await settle(tp);
  const p3 = await look();
  check(p3.perr === "" && p3.v.tulip_ease === 25 && p3.v.tulip_brim === 75 && p3.f[0] === 585, "チューリップハット: 頭まわりのゆとりは完成形を当てても残る", JSON.stringify(p3.v));
  await setv("tulip_ease", 1.5);
  await tp.click(`[data-style="${pi("チューリップハット")}"]`); await settle(tp);
  // 頭まわりの表: 行を選ぶと、頭まわり・クラウンの深さ・つばの幅が行の値になる。完成形を当てても行の値が残る
  const heads = [];
  for (const [sz, cr, br] of [["52", 150, 55], ["54", 155, 55], ["56", 160, 60], ["58", 170, 60], ["60", 175, 65], ["62", 180, 65]]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const a0 = await look();
    await tp.click(`[data-style="${pi("つば広のチューリップハット")}"]`); await settle(tp);
    const a1 = await look();
    await tp.click(`[data-style="${pi("チューリップハット")}"]`); await settle(tp);
    const a2 = await look();
    const ok = a0.perr === "" && a0.v.head === 10 * sz && a0.v.tulip_crown === cr && a0.v.tulip_brim === br && a0.f[0] === 10 * sz + 15 && a0.chk === CHK && a0.opt === `頭まわり ${sz} cm` && !/子ども用の安全/.test(a0.spec)
      && a1.perr === "" && a1.v.tulip_brim === 75 && a1.v.tulip_slope === 50 && a1.v.tulip_crown === cr && a1.v.head === 10 * sz
      && a2.perr === "" && JSON.stringify(a2.v) === JSON.stringify(a0.v) && JSON.stringify(a2.f) === JSON.stringify(a0.f);
    if (!ok) heads.push(`${sz}: ${JSON.stringify([a0.perr, a0.v, a0.f, a0.chk, a1.perr, a1.v, a2.perr, a2.v])}`);
  }
  check(heads.length === 0, "チューリップハットの頭まわりの表: 6 つの行で、クラウンの深さ・つばの幅が行の値になり、完成形 2 つが注意なしに当たる", heads.join(" / "));
  // 子どもの号: 読むだけになる欄はなく（ひも・ゴム・ボタンの欄がない）、号の値と安全のひとこと。完成形 2 つとも当たる
  const kids = [];
  for (const [sz, head] of [["100", 510], ["110", 520], ["120", 525], ["130", 535], ["140", 540], ["150", 550]]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("つば広のチューリップハット")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("チューリップハット")}"]`); await settle(tp);
    const k2 = await look();
    const cr = Math.round(0.29 * head / 5) * 5, br = Math.round(0.105 * head / 5) * 5;
    const ok = k0.perr === "" && k0.parts === PARTS && k0.chk === CHK && k0.offs === "" && k0.why === "" && k0.v.head === head && k0.v.tulip_crown === cr && k0.v.tulip_brim === br && k0.v.tulip_ease === 15 && k0.v.tulip_slope === 60 && k0.f[0] === head + 15 && k0.ease === "15:normal" && !k0.bad
      && /子ども用の安全: この型紙には、あごひも・あごゴム・サイズを絞るひも・飾りのリボンやコードを入れていません/.test(k0.spec) && /強く引くと外れる作り/.test(k0.spec) && /てっぺんのくるみボタン・ポンポン・ビーズなど、取れて口に入る飾りは付けない/.test(k0.spec)
      && k1.perr === "" && k1.v.tulip_brim === br + 15 && k1.v.tulip_slope === 50 && k1.v.head === head && k1.v.tulip_crown === cr && k1.parts === PARTS && /子どもの号に合わせて/.test(k1.msg) && /あごひも・あごゴムは付けません/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && JSON.stringify(k2.v) === JSON.stringify(k0.v) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) kids.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.v, k0.f, k0.ease, k1.perr, k1.v, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(kids.length === 0, "子どものチューリップハット: 6 つの号で、使えない欄はなく、頭まわりは身長から、完成形 2 つが注意なしに当たる・安全のひとこと", kids.join(" / "));
  // 子どもの 110: 号の値
  await tp.selectOption("#size", "110"); await settle(tp);
  const k = await look();
  check([k.v.head, k.v.tulip_crown, k.v.tulip_brim].join() === "520,150,55" && k.f.join() === "535,89,150,55,205,708,225,48" && k.opt === "子ども 110", "子どものチューリップハット 110: 号の値（頭まわり 52 cm・かぶり口 53.5 cm・クラウン 15 cm・つば 5.5 cm）", JSON.stringify([k.v, k.f]));
  // グレーディング: 子どもの 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grk = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 頭まわりの表へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "56"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]) && !/子ども用の安全/.test(a.spec), "チューリップハット: 頭まわり 56 cm に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("TULIP PANEL") };
  });
  check(out.pdfOk && out.pages >= 2 && out.dxfOk && out.layers && out.labels, "チューリップハットの PDF・DXF（パネル 1 つ）", JSON.stringify(out));
  // グレーディング: 頭まわりの表の 6 行（52〜62 cm）で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.join() === "52:ok,54:ok,56:ok,58:ok,60:ok,62:ok" && grk.join() === "100:ok,110:ok,120:ok,130:ok,140:ok,150:ok", "チューリップハットのグレーディング（頭まわりの表の 6 行。子どもの号では子どもの 6 号）", gr.join(" ") + " / " + grk.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 自分の寸法: 頭まわりを直すと「自分の寸法」になり、いちばん近い行を頭まわりで知らせる
  await setv("head", 57.5);
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && cu.hint === "いちばん近い号: 頭まわり 58 cm（頭まわり −0.5 cm）" && cu.f[0] === 590, "チューリップハット: 自分の寸法（いちばん近い行を頭まわりで知らせる）", JSON.stringify([cu.size, cu.hint, cu.f, cu.perr]));
  // 保存 → 開き直しても、行と値が残る
  await tp.selectOption("#size", "60"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "52"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "60" && re.v.head === 600 && re.v.tulip_crown === 175 && re.perr === "", "チューリップハット: 作業ファイルに行が残る（頭まわり 60 cm）", JSON.stringify([re.size, re.v, re.perr]));
  // バケットハットとは別の欄・別のパーツ（名前がぶつからない）。バケットハットの号の欄・既定は今までどおり
  await tp.selectOption("#garment", "hat"); await settle(tp);
  const hat = await tp.evaluate(() => ({ parts: __cad.state.geo.parts.map((q) => q.name).join(), tulip: __cad.state.meta.garments.find((g) => g.id === "hat").fields.filter((f) => /^tulip_/.test(f.name)).length, hatf: __cad.state.meta.garments.find((g) => g.id === "tulip").fields.filter((f) => /^hat_/.test(f.name)).length, size: document.getElementById("size").value, groups: [...document.querySelectorAll("#size optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), v: __cad.toSend(__cad.state.values.hat || {}), perr: document.getElementById("perr").textContent.trim() }));
  check(hat.parts === "HatTop,HatSide,HatBrim" && hat.tulip === 0 && hat.hatf === 0 && hat.size === "56" && hat.groups === "頭まわり（cm）:6,子ども（身長 cm）:6" && [hat.v.head, hat.v.hat_ease, hat.v.hat_height, hat.v.hat_taper, hat.v.hat_brim, hat.v.hat_slope].join() === "560,15,85,60,60,50" && hat.perr === "", "チューリップハットとバケットハットは、別の欄・別のパーツ（バケットハットの号の欄・既定は今までどおり）", JSON.stringify(hat));
  // 使い方に項目がある
  check(await tp.evaluate(() => /帽子（6 枚はぎのチューリップハット）: アイテム「帽子（6 枚はぎのチューリップハット）」は/.test(document.body.innerHTML)), "使い方にチューリップハットの項目");
  check(terrs.length === 0, "チューリップハット: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // ベビーベスト（BV-01〜BV-20）: 織物で作る、袖なし・前あきの裏つきベスト。パーツは 後ろ身頃・前身頃の 2 つ（表と裏を同じ型紙で 後ろ 2 枚・前 4 枚）。
  // 号の欄は、ベビーの表（50〜95、既定 80）と子ども。ボタン・スナップ・ひも・面ファスナーを使う欄がないので、
  // ベビー・子どもの号で読むだけになる欄はない（号の値と安全のひとことだけが変わる）
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const BV = "babyvest";
  const first = await tp.evaluate(() => ({ size: document.getElementById("size").value, defs: __cad.state.meta.garments.filter((g) => g.default_size).map((g) => `${g.id}:${g.default_size}`).join(), n: __cad.state.meta.garments.length, last: __cad.state.meta.garments[31].id }));
  await tp.selectOption("#garment", BV); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((BV) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === BV), v = __cad.toSend(c.values[BV] || {}), h = __cad.figHeight(BV);
    const s = __cad.silhouette(BV, v, h), sb = __cad.silhouette(BV, v, h, true), fin = __cad.finishedSizes(BV, c.geo, v);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, h, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), box: c.geo.parts.map((q) => { const xs = q.stitch.map((a) => a[0]), ys = q.stitch.map((a) => a[1]); return [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round); }), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], fin: fin.map((q) => q.label).join(), f: fin.map((q) => Math.round(q.finished)), ease: fin.filter((q) => q.ease != null).map((q) => `${Math.round(q.ease)}:${q.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly || e.getAttribute("aria-disabled") === "true"); }).map((x) => x.name).join(), msg: document.getElementById("msg").textContent };
  }, BV);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "BabyVestBack:2:false:,BabyVestFront:4:true:", CHK = "肩の差=0.00,脇の差=0.00";
  const FIN = "胸囲,着丈,肩幅,肩の縫い目,袖ぐりの一周,衿ぐりの一周,脇の長さ,裾の一周";
  const r = await look();
  check(first.size === "9" && first.n === 33 && first.last === BV && first.defs === "hat:56,bloomers:80,stai:80,tulip:56,babyvest:80,babyhat:80" && r.size === "80" && r.opt === "ベビー 80" && r.groups === "ベビー（身長 cm）:6,子ども（身長 cm）:6" && r.hint === "" && r.h === 800, "ベビーベストの号の欄（ベビー 6 + 子ども 6。最初はベビー 80。婦人の号はない。アイテムは 32 個）", JSON.stringify([first, r.size, r.opt, r.groups, r.hint, r.h]));
  check(r.ja === "ベビーベスト（袖なし・前あき。ベビー・子ども）" && r.names.join() === "bust,back_length,seam_allowance,bvest_ease,bvest_below,bvest_shoulder,bvest_armhole,bvest_flare,bvest_round" && r.flags === 0 && r.units === "" && r.rows === "bbbbbbkkkkkk" && [r.v.bust, r.v.back_length, r.v.seam_allowance, r.v.bvest_ease, r.v.bvest_below, r.v.bvest_shoulder, r.v.bvest_armhole, r.v.bvest_flare, r.v.bvest_round].join() === "480,210,10,120,95,230,130,10,30" && r.offs === "" && r.perr === "", "ベビーベストの欄（採寸 3 + 形 6。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "87" && r.notches === "20" && r.chk === CHK && JSON.stringify(r.box[0]) === "[-160,160,0,325]" && r.box[1][1] - r.box[1][0] === 160 && r.box[1][0] - r.box[0][1] === 80, "ベビーベストのパーツ（後ろ 2 枚 = 表 1 + 裏 1、前 4 枚 = 表 2 + 裏 2 を左右対称に。接着芯なし。肩と脇が前後で合う）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk + " " + JSON.stringify(r.box));
  check(r.notes === "仕上がりの胸囲 60.0 cm,着丈 30.5 cm,袖なし・前あき（留めずに羽織る）,裏つき・ボタンやひもなし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "1,1,1,0" && !r.bad, "ベビーベストのイメージ図（前は中心の前端の線、後ろは線なし）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === FIN && r.f.join() === "600,305,230,60,302,340,175,674" && r.ease === "120:normal", "ベビーベストの仕上がり寸法（胸囲 60 cm = 胸囲 + 12 cm・着丈 30.5 cm・袖ぐり 30.2 cm・衿ぐり 34 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/織物用です。仕上がりの胸囲は 60\.0 cm（胸囲 \+ ゆとり。服の上から着る分）、身幅は 30\.0 cm、着丈は 30\.5 cm（背丈 \+ ウエストから裾まで。後ろの衿ぐりの中心から）、肩幅は 23\.0 cm（肩の縫い目 6\.0 cm）、脇の長さは 17\.5 cm です。袖ぐりの一周は 30\.2 cm、衿ぐりの一周は 34\.0 cm（前中心で突き合わせたとき。衿ぐりの幅 11\.8 cm は胸囲から決まります）で、前の衿ぐりは後ろより 5\.4 cm 下がります/.test(r.fit) && /表と裏を同じ型紙で裁ちます（後ろ 2 枚・前 4 枚/.test(r.fit) && /前は中心で突き合わせて、留めずに羽織ります。ボタン・スナップ・ひも・リボン・面ファスナー・フードは使いません。接着芯は使いません/.test(r.fit), "ベビーベストの合わせの文（胸囲・着丈・肩・袖ぐり・衿ぐり・枚数・留め具なし）", r.fit);
  check(!/(^|\n)接着芯を貼る/.test(r.spec) && /接着芯は使わない/.test(r.spec) && !/縫い代の端をロックミシン/.test(r.spec) && /生地は、表が薄手〜中肉の織物/.test(r.spec) && /表: 後ろ身頃 1 枚・前身頃 2 枚（左右対称に）、裏: 同じ型紙で 後ろ身頃 1 枚・前身頃 2 枚/.test(r.spec) && /肩を縫う（表・裏それぞれ）/.test(r.spec) && /肩の縫い目 6\.0 cm/.test(r.spec) && /脇の出来上がり線の角で縫い止め、脇の縫い代は縫わない/.test(r.spec) && /肩の中を通して、前身頃を片方ずつ後ろへ引き出す/.test(r.spec) && /表の脇を縫う（脇 17\.5 cm）/.test(r.spec) && /細かくまつってふさぐ/.test(r.spec) && /留め具は付けない/.test(r.spec) && /ベビー服の安全: この型紙には、ボタン・スナップ・ひも・リボン・面ファスナー・フードを入れていません。前は留めずに羽織る形です/.test(r.spec) && /あとから付けない/.test(r.spec) && /寝かせるとき・車や抱っこひもで眠ったときは脱がせる/.test(r.spec) && !/子ども服の安全/.test(r.spec), "ベビーベストの縫う順番（肩 → 脇のほかを全部 → 返す → 脇 → ステッチ。ベビーの安全のひとこと。ボタン・ひもの行はない）", r.spec);
  // ゆとり: 身幅だけが変わる（衿ぐり・肩・着丈は同じ）。袖ぐりの深さ: 袖ぐりが長く、脇が短くなる
  await setv("bvest_ease", 16);
  const c1 = await look();
  await setv("bvest_ease", 12); await setv("bvest_armhole", 15);
  const c2 = await look();
  check(c1.perr === "" && c1.f[0] === 640 && c1.box[0][1] === 170 && c1.f[5] === r.f[5] && c1.f[3] === r.f[3] && c1.f[1] === 305 && c1.ease === "160:normal" && c1.chk === CHK && /仕上がりの胸囲 64\.0 cm/.test(c1.notes) && c2.perr === "" && c2.f[6] === 155 && c2.f[4] > r.f[4] + 35 && c2.f[5] === r.f[5] && c2.f[0] === 600 && c2.chk === CHK, "ベビーベスト: ゆとり 16 cm（身幅だけ変わる）・袖ぐりの深さ 15 cm（袖ぐりが長く、脇が 2 cm 短い。衿ぐりは同じ）", JSON.stringify([c1.perr, c1.f, c1.box, c1.ease, c2.perr, c2.f, c2.chk]));
  await setv("bvest_armhole", 13);
  // 丈・裾の広がり・角の丸み: 着丈と裾が変わる。丸み 0 では角ばった裾（前の線が 1 本減る）。脇の長さは広がりで変わらない
  await setv("bvest_below", 12.5); await setv("bvest_flare", 2);
  const s1 = await look();
  await setv("bvest_round", 0); await setv("bvest_flare", 0);
  const s2 = await look();
  check(s1.perr === "" && s1.f[1] === 335 && s1.f[6] === 205 && s1.box[0][1] === 170 && s1.curves === "87" && s1.chk === CHK && /着丈 33\.5 cm/.test(s1.notes) && s2.perr === "" && s2.curves === "86" && s2.f[6] === 205 && s2.box[0][1] === 150 && s2.f[7] === 600 && s2.chk === CHK, "ベビーベスト: 丈 12.5 cm・広がり 2 cm（着丈 33.5 cm。脇の長さは広がりで変わらない）と、広がり 0・丸み 0（裾の一周 = 仕上がりの胸囲）", JSON.stringify([s1.perr, s1.f, s1.box, s1.curves, s2.perr, s2.f, s2.box, s2.curves]));
  await setv("bvest_below", 9.5); await setv("bvest_flare", 1); await setv("bvest_round", 3);
  // 断る値
  await setv("bust", 85);
  const e1 = await look();
  check(/胸囲は 30〜80 cm にしてください/.test(e1.perr), "ベビーベスト: 胸囲の範囲", e1.perr);
  await setv("bust", 48); await tp.selectOption("#size", "80"); await settle(tp);
  await setv("bvest_shoulder", 16);
  const e2 = await look();
  check(/肩幅 16\.0 cm は、衿ぐりの幅 11\.8 cm（胸囲から決まります）に対して狭く、肩の縫い目がなくなります（肩幅を 17\.0 cm 以上にしてください）/.test(e2.perr), "ベビーベスト: 狭すぎる肩幅は断る（作れる値を知らせる）", e2.perr);
  await setv("bvest_shoulder", 17);
  const e3 = await look();
  await setv("bvest_shoulder", 29);
  const e4 = await look();
  check(e3.perr === "" && e3.chk === CHK && e3.f[2] === 170 && /肩幅 29\.0 cm は、身幅 30\.0 cm（（胸囲 \+ ゆとり）÷ 2）に対して広く、袖ぐりが作れません（肩幅を 28\.0 cm 以下にするか、ゆとりを大きくしてください）/.test(e4.perr), "ベビーベスト: 知らせた肩幅（17 cm）にすると作れる。広すぎる肩幅は断る", JSON.stringify([e3.perr, e3.f, e4.perr]));
  await setv("bvest_shoulder", 23); await setv("bvest_below", 2); await setv("bvest_armhole", 21);
  const e5 = await look();
  check(/袖ぐりの深さ 21\.0 cm は、着丈 23\.0 cm（背丈 \+ ウエストから裾まで）に対して深く、脇の縫い目がなくなります（袖ぐりの深さを 20\.0 cm 以下にするか、丈を長くしてください）/.test(e5.perr), "ベビーベスト: 深すぎる袖ぐり（脇がなくなる）は断る", e5.perr);
  await setv("bvest_below", 9.5); await setv("bvest_armhole", 13); await setv("bvest_round", 7);
  const e6 = await look();
  check(/前の裾の角の丸みは 0〜6 cm にしてください/.test(e6.perr), "ベビーベスト: 角の丸みの範囲", e6.perr);
  await setv("bvest_round", 3);
  // 注意: 小さいゆとり・浅い袖ぐり・長い丈
  await setv("bvest_ease", 6);
  const w1 = await look();
  check(/胸囲のゆとり 6\.0 cm は小さく、服の上から着せにくくなります（胸囲 × 0\.15 = 7\.2 cm 以上が目安。前は留めないので、はだけやすくもなります）/.test(w1.perr) && w1.parts === PARTS && w1.ease === "60:tight", "ベビーベスト: 小さいゆとりは注意（仕上がり寸法は「きつい」）", JSON.stringify([w1.perr, w1.ease]));
  await setv("bvest_ease", 12); await setv("bvest_armhole", 11);
  const w2 = await look();
  check(/袖ぐりの深さ 11\.0 cm は浅く、服の袖の上からは腕を通しにくく、わきに当たります（胸囲 ÷ 4 − 0\.5 cm = 11\.5 cm 以上が目安）/.test(w2.perr) && w2.parts === PARTS, "ベビーベスト: 浅い袖ぐりは注意", w2.perr);
  await setv("bvest_armhole", 13); await setv("bvest_below", 15);
  const w3 = await look();
  check(/ウエストから裾までの丈 15\.0 cm は長く、おしりの下まで来ます（背丈 × 0\.7 = 14\.7 cm までが目安/.test(w3.perr) && w3.parts === PARTS, "ベビーベスト: 長い丈は注意", w3.perr);
  await setv("bvest_below", 9.5);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.box, back.v]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.box, r.v]), "ベビーベスト: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr, back.v]));
  // 用尺: 表と裏を合わせた 6 枚。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 0.7 && !m1.err && m1.fus === null && !/接着芯の用尺/.test(m1.txt) && m2.meters === 0.4 && !m2.err, "ベビーベストの用尺（ベビー 80 は広げた 110 cm 幅で 0.7 m、二つ折りの 150 cm 幅で 0.4 m。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（「ベビー」の所。いちばん後ろ。スタイの後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("ベビーベスト") === 68 && pi("丈の長いベビーベスト") === 69 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ba = sg.find((e) => e.textContent === "ベビー"), ve = sg.find((e) => e.textContent === "ベスト"), el = document.querySelector('[data-style="68"]'), st = document.querySelector('[data-style="65"]'), w = document.querySelector('[data-style="67"]'); return sg[sg.length - 1] === ba && sg.filter((e) => e.textContent === "ベビー").length === 1 && !!(ba.compareDocumentPosition(el) & 4) && !!(st.compareDocumentPosition(el) & 4) && !!(w.compareDocumentPosition(ba) & 4) && !!(ve.compareDocumentPosition(ba) & 4); }), "完成形は 72（ベビーベストの 2 つは「ベビー」の所、スタイの後ろ。大人の「ベスト」の所ではない）", names.length + " " + pi("ベビーベスト"));
  await tp.click(`[data-style="${pi("丈の長いベビーベスト")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.bvest_below === 125 && p1.v.bvest_flare === 20 && p1.v.bust === 480 && p1.v.bvest_ease === 120 && p1.parts === PARTS && p1.f[1] === 335 && p1.chk === CHK && /丈の長いベビーベストにしました（織物・袖なし・前あき（留めずに羽織る）・おしりにかかる丈（ウエストから 背丈 × 0\.6）/.test(p1.msg) && /子どもの号に合わせて/.test(p1.msg), "完成形「丈の長いベビーベスト」（ベビー 80: ウエストから 12.5 cm・裾の広がり 2 cm）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 80)]));
  await tp.click(`[data-style="${pi("ベビーベスト")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk, p2.v]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk, r.v]) && /ベビーベストにしました/.test(p2.msg), "完成形「ベビーベスト」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 胸囲のゆとりは号の値: 号を選んでいるときは、完成形を当てると号の値に戻る（子どもの号のほかのアイテムと同じ）。
  // 自分の寸法では、胸囲・背丈・ゆとりが残る
  await setv("bvest_ease", 15);
  await tp.click(`[data-style="${pi("丈の長いベビーベスト")}"]`); await settle(tp);
  const p3 = await look();
  await setv("bust", 49); await setv("bvest_ease", 15);
  await tp.click(`[data-style="${pi("丈の長いベビーベスト")}"]`); await settle(tp);
  const p4 = await look();
  check(p3.perr === "" && p3.v.bvest_ease === 120 && p3.v.bvest_below === 125 && p3.f[0] === 600 && p4.perr === "" && p4.size === "custom" && p4.v.bust === 490 && p4.v.bvest_ease === 150 && p4.v.bvest_below === 125 && p4.f[0] === 640, "ベビーベスト: 号を選んでいるときは、ゆとりは完成形で号の値に戻る。自分の寸法では、胸囲とゆとりが残る", JSON.stringify([p3.v, p4.size, p4.v]));
  await tp.selectOption("#size", "80"); await settle(tp);
  await tp.click(`[data-style="${pi("ベビーベスト")}"]`); await settle(tp);
  // ベビーの表と子どもの表: 行を選ぶと、胸囲・背丈・ゆとり・丈・肩幅・袖ぐりの深さが行の値になる。使えない欄はない。完成形 2 つが注意なしに当たる
  const ROWS = [["50", 340, 150, 85, 70, 185, 95], ["60", 420, 170, 105, 75, 210, 115], ["70", 450, 190, 115, 85, 220, 125], ["80", 480, 210, 120, 95, 230, 130], ["90", 500, 230, 125, 105, 235, 135], ["95", 510, 240, 130, 110, 240, 140], ["100", 520, 250, 130, 115, 245, 140], ["110", 560, 265, 140, 120, 255, 150], ["120", 600, 280, 150, 125, 270, 160], ["130", 640, 300, 160, 135, 285, 170], ["140", 680, 320, 170, 145, 295, 180], ["150", 740, 350, 185, 160, 315, 195]];
  const bad = [];
  for (const [sz, bust, bl, ease, below, sh, arm] of ROWS) {
    await tp.selectOption("#size", sz); await settle(tp);
    const k0 = await look();
    await tp.click(`[data-style="${pi("丈の長いベビーベスト")}"]`); await settle(tp);
    const k1 = await look();
    await tp.click(`[data-style="${pi("ベビーベスト")}"]`); await settle(tp);
    const k2 = await look();
    const baby = +sz < 100, long = Math.round(0.6 * bl / 5) * 5;
    const ok = k0.perr === "" && k0.parts === PARTS && k0.chk === CHK && k0.offs === "" && k0.h === 10 * sz && [k0.v.bust, k0.v.back_length, k0.v.bvest_ease, k0.v.bvest_below, k0.v.bvest_shoulder, k0.v.bvest_armhole, k0.v.bvest_flare, k0.v.bvest_round].join() === [bust, bl, ease, below, sh, arm, 10, 30].join() && k0.f[0] === bust + ease && k0.f[1] === bl + below && k0.ease === `${ease}:normal` && k0.opt === `${baby ? "ベビー" : "子ども"} ${sz}` && !k0.bad
      && (baby ? /ベビー服の安全: この型紙には、ボタン・スナップ・ひも・リボン・面ファスナー・フードを入れていません/.test(k0.spec) && /寝かせるとき・車や抱っこひもで眠ったときは脱がせる/.test(k0.spec) && !/子ども服の安全/.test(k0.spec) : /子ども服の安全: この型紙には、ボタン・スナップ・ひも・リボン・フードを入れていません/.test(k0.spec) && /JIS L 4129 の考え方/.test(k0.spec) && !/ベビー服の安全/.test(k0.spec))
      && k1.perr === "" && k1.v.bvest_below === long && k1.v.bvest_flare === 20 && k1.v.bust === bust && k1.v.bvest_ease === ease && k1.parts === PARTS && k1.chk === CHK && k1.f[1] === bl + long && /子どもの号に合わせて/.test(k1.msg) && /ボタン・スナップ・ひも・リボンは付けません/.test(k1.msg)
      && k2.perr === "" && JSON.stringify(k2.f) === JSON.stringify(k0.f) && JSON.stringify(k2.v) === JSON.stringify(k0.v) && /子どもの号に合わせて/.test(k2.msg);
    if (!ok) bad.push(`${sz}: ${JSON.stringify([k0.perr, k0.parts, k0.offs, k0.h, k0.v, k0.f, k0.ease, k0.opt, k1.perr, k1.v, k1.f, k1.msg.slice(0, 60), k2.perr, k2.f])}`);
  }
  check(bad.length === 0, "ベビーベストの号: ベビー 6 + 子ども 6 の行で、使えない欄はなく、値が行の値になり、完成形 2 つが注意なしに当たる・安全のひとこと（ベビーと子どもで文が違う）", bad.join(" / "));
  // ベビー 50: いちばん小さい号でも、肩の縫い目は 4 cm 以上・衿ぐりは首回りの表（22 cm）より大きい
  await tp.selectOption("#size", "50"); await settle(tp);
  const k50 = await look();
  check(k50.f.join() === "425,220,185,43,215,303,125,499" && k50.opt === "ベビー 50", "ベビーベスト 50: 号の値（胸囲 42.5 cm・着丈 22 cm・肩の縫い目 4.3 cm・衿ぐり 30.3 cm）", JSON.stringify([k50.v, k50.f]));
  // グレーディング: ベビーの 6 号で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grb = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  await tp.selectOption("#size", "110"); await settle(tp);
  const k110 = await look();
  check(k110.f.join() === "700,385,255,69,353,361,235,774" && k110.opt === "子ども 110" && k110.h === 1100, "子どものベビーベスト 110: 号の値（胸囲 70 cm・着丈 38.5 cm）", JSON.stringify([k110.v, k110.f]));
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const grk = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(grb.join() === "50:ok,60:ok,70:ok,80:ok,90:ok,95:ok" && grk.join() === "100:ok,110:ok,120:ok,130:ok,140:ok,150:ok", "ベビーベストのグレーディング（ベビーの 6 号。子どもの号では子どもの 6 号）", grb.join(" ") + " / " + grk.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // ベビー 80 へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "80"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]) && /ベビー服の安全/.test(a.spec), "ベビーベスト: ベビー 80 に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("BABY VEST BACK") && dxf.dxf.includes("BABY VEST FRONT") };
  });
  check(out.pdfOk && out.pages >= 2 && out.dxfOk && out.layers && out.labels, "ベビーベストの PDF・DXF（後ろ身頃・前身頃）", JSON.stringify(out));
  // 自分の寸法: 胸囲を直すと「自分の寸法」になり、いちばん近い号をベビーの表で知らせる。安全のひとことは残る
  await setv("bust", 49);
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && /^いちばん近い号: ベビー 80/.test(cu.hint) && cu.h === 800 && cu.f[0] === 610 && /ベビー服の安全: この型紙には/.test(cu.spec), "ベビーベスト: 自分の寸法（胸囲を直すと切り替わる。いちばん近い号をベビーの表で知らせる。安全のひとことは残る）", JSON.stringify([cu.size, cu.hint, cu.h, cu.f, cu.perr]));
  // 保存 → 開き直しても、行と値が残る
  await tp.selectOption("#size", "90"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "50"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "90" && re.v.bust === 500 && re.v.back_length === 230 && re.v.bvest_below === 105 && re.perr === "", "ベビーベスト: 作業ファイルに行が残る（ベビー 90）", JSON.stringify([re.size, re.v, re.perr]));
  // 大人のベストとは別の欄・別のパーツ（名前がぶつからない）。かぼちゃパンツ・スタイの号の値（同じベビーの表）は今までどおり
  await tp.selectOption("#garment", "vest"); await settle(tp);
  const ot = await tp.evaluate(() => { const gs = __cad.state.meta.garments, of = (id) => gs.find((g) => g.id === id); return { parts: __cad.state.geo.parts.map((q) => q.name).filter((n) => /^BabyVest/.test(n)).length, bv: of("vest").fields.filter((f) => /^bvest_/.test(f.name)).length, vf: of("babyvest").fields.filter((f) => /^vest_/.test(f.name)).length, size: document.getElementById("size").value, bl: of("bloomers").sizes.map((s) => [s.values.waist, s.values.hip, s.values.crotch_depth].join(":")).slice(0, 6).join(), st: of("stai").sizes.map((s) => s.values.neck).join(), perr: document.getElementById("perr").textContent.trim() }; });
  check(ot.parts === 0 && ot.bv === 0 && ot.vf === 0 && ot.size === "9" && ot.bl === "330:340:115,400:410:130,420:440:140,450:470:155,470:510:170,475:535:175" && ot.st === "220,230,240,250,260,265" && ot.perr === "", "ベビーベストと大人のベストは、別の欄・別のパーツ。ベビーの表のほかの列（かぼちゃパンツ・スタイ）は今までどおり", JSON.stringify(ot));
  // 使い方に項目がある
  check(await tp.evaluate(() => /ベビーベスト（袖なし・前あき。ベビー・子ども）: アイテム「ベビーベスト（袖なし・前あき。ベビー・子ども）」は/.test(document.body.innerHTML)), "使い方にベビーベストの項目");
  check(terrs.length === 0, "ベビーベスト: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  // ベビーの帽子（BH-01〜BH-20）: 織物で作る、ベビー用の 6 枚はぎの帽子。形の式はチューリップハットと同じで、型紙はパネル 1 つ（表 6 枚・裏 6 枚）。
  // 号の欄は、ベビーの表（50〜95、既定 80）だけで、頭まわりはベビーの表の頭まわりの列（34〜50 cm）。あごひも・ゴム・スナップ・ボタンを使う欄がないので、
  // 号で読むだけになる欄はない。安全のひとことは、いつも出る。チューリップハットの欄・範囲（44〜66 cm）・号の表は今までどおり
  const tp = await b.newPage(); await tp.goto(page_url); await ready(tp);
  const terrs = []; tp.on("pageerror", (e) => terrs.push(e.message));
  const BH = "babyhat";
  const first = await tp.evaluate(() => ({ size: document.getElementById("size").value, defs: __cad.state.meta.garments.filter((g) => g.default_size).map((g) => `${g.id}:${g.default_size}`).join(), n: __cad.state.meta.garments.length, last: __cad.state.meta.garments[__cad.state.meta.garments.length - 1].id }));
  await tp.selectOption("#garment", BH); await settle(tp);
  const openAll = () => tp.$$eval("#fields details.grp", (ds) => ds.forEach((d) => { d.open = true; }));
  await openAll();
  const look = () => tp.evaluate((BH) => {
    const c = __cad.state, g = c.meta.garments.find((x) => x.id === BH), v = __cad.toSend(c.values[BH] || {}), h = __cad.figHeight(BH);
    const s = __cad.silhouette(BH, v, h), sb = __cad.silhouette(BH, v, h, true), fin = __cad.finishedSizes(BH, c.geo, v), f = (l) => Math.round((fin.find((q) => q.label === l) || {}).finished);
    const memo = __cad.specHtml().replace(/<svg[\s\S]*?<\/svg>/g, ""), spec = [...memo.matchAll(/<li>(.*?)<\/li>/g)].map((x) => x[1]).join("\n");
    const sel = document.getElementById("size");
    return { names: g.fields.map((x) => x.name), flags: g.fields.filter((x) => x.unit === "flag").length, units: g.fields.filter((x) => x.unit !== "mm").map((x) => `${x.name}:${x.unit}`).join(), ja: g.ja, rows: g.sizes.map((x) => x.table).join(""), v, h, size: sel.value, groups: [...sel.querySelectorAll("optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), opts: [...sel.options].map((o) => o.textContent).join(), opt: sel.selectedOptions[0] ? sel.selectedOptions[0].textContent : "", hint: document.getElementById("sizehint").textContent, parts: c.geo.parts.map((q) => `${q.name}:${(q.cutn || []).slice(0, 2).join(":")}:${(q.fusn || [""])[0]}`).join(), curves: c.geo.parts.map((q) => (q.curves || []).length).join(""), notches: c.geo.parts.map((q) => (q.notch || []).length).join(""), box: c.geo.parts.map((q) => { const xs = q.stitch.map((a) => a[0]), ys = q.stitch.map((a) => a[1]); return [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round); }), notes: s.notes.join(), notesB: sb.notes.join(), shapes: [s.garm.length, s.line.length, sb.garm.length, sb.line.length], top: Math.round(s.bounds.top), fin: fin.map((r) => r.label).join(), f: ["かぶり口（頭まわりの線）", "パネルの幅", "クラウンの深さ", "つばの幅", "はぎ目の長さ", "裾の一周", "つばの先から先まで", "つばの下がり"].map(f), ease: fin.filter((r) => r.ease != null).map((r) => `${Math.round(r.ease)}:${r.fit}`).join(), spec, bad: /NaN|undefined|Infinity/.test(memo + s.garm.join() + s.line.join() + sb.garm.join() + sb.line.join()), perr: document.getElementById("perr").textContent.trim(), fit: document.getElementById("fitinfo").textContent, chk: __cad.checks().map((x) => `${x[0]}=${Math.abs(+x[1]).toFixed(2)}`).join(), offs: g.fields.filter((x) => { const e = document.getElementById("f-" + x.name); return e && (e.disabled || e.readOnly); }).map((x) => x.name).join(), why: [...document.querySelectorAll("#fields .hint.unused")].map((e) => e.textContent).join(" / "), msg: document.getElementById("msg").textContent };
  }, BH);
  const setv = async (id, cm) => { await openAll(); await tp.fill("#f-" + id, String(cm)); await tp.dispatchEvent("#f-" + id, "change"); await settle(tp); };
  const PARTS = "BabyHatPanel:12:false:", CHK = "左右のはぎ目の差=0.00,裾の一周の差=0.00";
  const SAFE = /ベビー服の安全: この型紙には、あごひも・あごゴム・結ぶひも・リボン・スナップ・面ファスナー・てっぺんのボタンやポンポンを入れていません/;
  const r = await look();
  check(first.size === "9" && first.n === 33 && first.last === BH && first.defs === "hat:56,bloomers:80,stai:80,tulip:56,babyvest:80,babyhat:80" && r.size === "80" && r.opt === "ベビー 80" && r.groups === "" && r.opts === "ベビー 50,ベビー 60,ベビー 70,ベビー 80,ベビー 90,ベビー 95,自分の寸法" && r.hint === "" && r.h === 800, "ベビーの帽子の号の欄（ベビー 6 だけ。最初はベビー 80。頭まわりの表・子ども・婦人の号はない。33 個目のアイテム）", JSON.stringify([first, r.size, r.opt, r.groups, r.opts, r.hint, r.h]));
  check(r.ja === "ベビーの帽子（6 枚はぎのチューリップハット）" && r.names.join() === "head,seam_allowance,bhat_ease,bhat_crown,bhat_brim,bhat_slope" && r.flags === 0 && r.units === "bhat_slope:deg" && r.rows === "bbbbbb" && [r.v.head, r.v.seam_allowance, r.v.bhat_ease, r.v.bhat_crown, r.v.bhat_brim, r.v.bhat_slope].join() === "470,10,15,125,40,60" && r.offs === "" && r.why === "" && r.perr === "", "ベビーの帽子の欄（採寸 2 + 形 4。チェックの欄・使えない欄はない）", JSON.stringify([r.names, r.units, r.rows, r.v, r.offs, r.perr]));
  check(r.parts === PARTS && r.curves === "3" && r.notches === "2" && r.chk === CHK && JSON.stringify(r.box) === "[[-50,50,0,165]]", "ベビーの帽子のパーツ（パネル 1 つを 12 枚 = 表 6 + 裏 6。接着芯なし。線は 裾・左右のはぎ目、合印 2 つ。縦 16.5 cm × 裾の幅 9.9 cm）", r.parts + " " + r.curves + " " + r.notches + " " + r.chk + " " + JSON.stringify(r.box));
  check(r.notes === "かぶり口 48.5 cm,クラウンの深さ 12.5 cm,つばの幅 4.0 cm・傾き 60°,6 枚はぎ・裏つき,あごひも・留め具なし" && r.notesB === "後ろ姿," + r.notes && r.shapes.join() === "1,3,1,3" && !r.bad, "ベビーの帽子のイメージ図（ベビーの体つきの頭にかぶせた丸いクラウンとつば、はぎ目 2 本）", JSON.stringify([r.notes, r.notesB, r.shapes, r.bad]));
  check(r.fin === "かぶり口（頭まわりの線）,パネルの幅,クラウンの深さ,つばの幅,はぎ目の長さ,裾の一周,つばの先から先まで,つばの下がり" && r.f.join() === "485,81,125,40,165,611,194,35" && r.ease === "15:normal", "ベビーの帽子の仕上がり寸法（かぶり口 48.5 cm = 頭まわり + 1.5 cm・パネルの幅 8.1 cm・裾の一周 61.1 cm・つばの下がり 3.5 cm）", JSON.stringify([r.fin, r.f, r.ease]));
  check(/織物用です。かぶり口（頭まわりの線）は 48\.5 cm（頭まわり \+ ゆとり）。型紙はパネル 1 つで、頭まわりの線での幅は 8\.1 cm（かぶり口 ÷ 6）、てっぺんから裾のまん中まで 16\.5 cm（クラウンの深さ 12\.5 cm \+ つばの幅 4\.0 cm）、はぎ目の長さは 16\.5 cm です。裾の一周は 61\.1 cm（かぶったときの先から先まで およそ 19\.4 cm、つばはかぶり口から およそ 3\.5 cm 下がります。目にかからないか、かぶせて確かめてください）。クラウンは、てっぺんから 12\.1 cm が丸み（半球を 6 つに割った形。その下 0\.4 cm は、はぎ目がまっすぐ）です/.test(r.fit) && /チューリップハット）」と同じで、クラウンを浅く、つばを短くしてあります/.test(r.fit) && /表と裏を同じ型紙で裁ちます（表 6 枚・裏 6 枚/.test(r.fit) && /接着芯は使いません。あごひも・あごゴム・結ぶひも・スナップ・面ファスナー・てっぺんのボタンやポンポンは使いません（留め具は 1 つもありません）/.test(r.fit), "ベビーの帽子の合わせの文（かぶり口・パネル・裾の一周・つばの下がり・クラウンの丸み・枚数・留め具なし）", r.fit);
  check(!/(^|\n)接着芯を貼る/.test(r.spec) && /接着芯・かたい芯は使わない/.test(r.spec) && !/縫い代の端をロックミシン/.test(r.spec) && /生地は、表も裏も、薄手のやわらかい綿の織物/.test(r.spec) && /表: パネル 6 枚、裏: 同じ型紙で パネル 6 枚/.test(r.spec) && /パネルを 3 枚ずつはぐ（表・裏それぞれ）/.test(r.spec) && /はぎ目 16\.5 cm/.test(r.spec) && /半分どうしを合わせる（表・裏それぞれ）/.test(r.spec) && /頭のてっぺんに、かたいこぶを作らない/.test(r.spec) && /返し口にしておく/.test(r.spec) && /裾の一周 61\.1 cm/.test(r.spec) && /返し口を細かくまつってふさぐ/.test(r.spec) && /あごひも・あごゴム・スナップ・ボタン・ポンポンなどの留め具や飾りは付けない/.test(r.spec), "ベビーの帽子の縫う順番（3 枚ずつはぐ → 半分どうし → 表と裏の裾を縫う → 返す。ひも・ボタン・芯の行はない）", r.spec);
  check(SAFE.test(r.spec) && /留め具や飾りを、あとから付けない/.test(r.spec) && /脱げて気になるときも、ひもやゴムで留めず/.test(r.spec) && /寝かせるとき・ベビーカーや車・抱っこひもで眠ったとき・目を離すときは脱がせる/.test(r.spec) && /首がすわる前（号 50・60 のころ）は/.test(r.spec) && /つばが目にかかっていないか、かぶせるたびに確かめる/.test(r.spec) && /接着芯・かたい芯・ワイヤーは入れない/.test(r.spec) && !/子ども用の安全/.test(r.spec) && !/強く引くと外れる作り/.test(r.spec), "ベビーの帽子の安全のひとこと（あごひも・留め具・飾りなし。あとから付けない。眠ったら脱がせる。あごゴムを勧める文はない）", r.spec.slice(-700));
  // クラウンの深さ: 丸みの長さ（かぶり口 ÷ 4 = 12.1 cm）より深い分は、まっすぐな部分が伸びる。つばの形（裾の一周）は変わらない
  await setv("bhat_crown", 14);
  const c1 = await look();
  check(c1.perr === "" && c1.f[2] === 140 && c1.f[5] === 611 && c1.box[0][3] === 180 && c1.box[0][1] === 50 && c1.f[4] === 180 && c1.chk === CHK && /てっぺんから 12\.1 cm が丸み（半球を 6 つに割った形。その下 1\.9 cm は、はぎ目がまっすぐ）/.test(c1.fit) && /クラウンの深さ 14\.0 cm/.test(c1.notes), "ベビーの帽子: クラウンの深さ 14 cm（まっすぐな部分が 1.5 cm 伸びて、パネルとはぎ目が 1.5 cm 長くなる。裾は同じ。注意はまだ出ない）", JSON.stringify([c1.perr, c1.f, c1.box, c1.fit.slice(150, 300)]));
  await setv("bhat_crown", 12.5);
  // つばの幅と傾き: 水平に近いほど裾の一周が長い。頭まわりの線での幅は変わらない
  await setv("bhat_slope", 75);
  const s1 = await look();
  await setv("bhat_brim", 5); await setv("bhat_slope", 50);
  const s2 = await look();
  check(s1.perr === "" && s1.f[5] === 550 && s1.f[0] === 485 && s1.f[1] === 81 && s1.chk === CHK && s2.perr === "" && s2.f[5] === 687 && s2.f[3] === 50 && s2.f[6] === 219 && s2.f[1] === 81 && s2.chk === CHK && /つばの幅 5\.0 cm・傾き 50°/.test(s2.notes) && s2.box[0][3] === 175, "ベビーの帽子: つばの傾き 75°・幅 5 cm 傾き 50°（裾の一周が変わり、頭まわりの線での幅は同じ）", JSON.stringify([s1.perr, s1.f, s2.perr, s2.f, s2.chk, s2.box]));
  await setv("bhat_brim", 4); await setv("bhat_slope", 60);
  // 断る値
  await setv("head", 56);
  const e1 = await look();
  check(/頭まわりは 32〜54 cm にしてください（ベビーの帽子。これより大きい頭まわりは、アイテム「帽子（6 枚はぎのチューリップハット）」で作れます）/.test(e1.perr), "ベビーの帽子: 頭まわりの範囲（32〜54 cm。大きい頭まわりはチューリップハットへ）", e1.perr);
  await setv("head", 31);
  const e1b = await look();
  check(/頭まわりは 32〜54 cm にしてください/.test(e1b.perr), "ベビーの帽子: 頭まわりの下限（32 cm）", e1b.perr);
  await setv("head", 47); await setv("bhat_brim", 8);
  const e2 = await look();
  check(/つばの幅は 2〜7 cm にしてください/.test(e2.perr), "ベビーの帽子: つばの幅の範囲", e2.perr);
  await setv("bhat_brim", 4); await setv("bhat_slope", 40);
  const e3 = await look();
  check(/つばの傾きは 45〜80° にしてください（0 が水平、大きいほど下向き）/.test(e3.perr), "ベビーの帽子: つばの傾きの範囲", e3.perr);
  await setv("bhat_slope", 60); await setv("bhat_crown", 10.5);
  const e4 = await look();
  check(/クラウンの深さ 10\.5 cm は、かぶり口 48\.5 cm に対して浅く、てっぺんに集まる 6 枚の角の合計が 360° を超えて波打ちます（クラウンの深さを 11\.0 cm 以上にしてください）/.test(e4.perr), "ベビーの帽子: 浅すぎるクラウン（てっぺんが波打つ）は断る", e4.perr);
  await setv("bhat_crown", 12.5); await setv("bhat_brim", 3); await setv("bhat_slope", 50);
  const e5 = await look();
  check(/つばの幅 3\.0 cm・傾き 50° は、6 枚のパネルの裾では広げきれません（裾の弧が深くなりすぎます。つばの傾きを 55° 以上にするか、つばの幅を大きくしてください）/.test(e5.perr), "ベビーの帽子: 短いつばを水平に近く開く値は断る（作れる傾きを知らせる）", e5.perr);
  await setv("bhat_slope", 55);
  const e6 = await look();
  check(e6.perr === "" && e6.chk === CHK && e6.f[3] === 30, "ベビーの帽子: 知らせた傾き（55°）にすると作れる", JSON.stringify([e6.perr, e6.f, e6.chk]));
  await setv("bhat_brim", 4); await setv("bhat_slope", 60);
  // 注意: 浅いクラウン・深いクラウン・目にかかるつば・広いつば・小さいゆとり・大きいゆとり
  await setv("bhat_crown", 11);
  const w1 = await look();
  check(/クラウンの深さ 11\.0 cm は浅く、脱げやすくなります（頭まわり × 0\.24 = 11\.3 cm 以上が目安）/.test(w1.perr) && w1.parts === PARTS && /クラウンは、てっぺんから 11\.0 cm が丸み（かぶり口の 4 分の 1 より浅いので、半球を縮めた形）です/.test(w1.fit), "ベビーの帽子: 浅いクラウンは注意（丸みを深さに縮める。まっすぐな部分はない）", w1.perr + " " + w1.fit);
  await setv("bhat_crown", 15);
  const w2 = await look();
  check(/クラウンの深さ 15\.0 cm は深く、かぶり口が眉より下がって、帽子が目にかかります（頭まわり × 0\.3 = 14\.1 cm 以下が目安）/.test(w2.perr) && w2.parts === PARTS, "ベビーの帽子: 深いクラウンは注意（チューリップハットより手前で出る）", w2.perr);
  await setv("bhat_crown", 12.5); await setv("bhat_brim", 5.5);
  const w3 = await look();
  check(/つばが、かぶり口から 4\.8 cm 下がります（つばの幅 × sin 傾き）。ベビーの目にかかります（頭まわり × 0\.095 = 4\.5 cm 以下が目安/.test(w3.perr) && !/広く/.test(w3.perr) && w3.parts === PARTS, "ベビーの帽子: 目にかかるつばは注意", w3.perr);
  await setv("bhat_brim", 6); await setv("bhat_slope", 45);
  const w3b = await look();
  check(/つばの幅 6\.0 cm は広く、寝かせたとき・ベビーカーや抱っこひもで、後ろのつばが押されて帽子が前へずれ、顔にかかりやすくなります（頭まわり × 0\.125 = 5\.9 cm 以下が目安）/.test(w3b.perr) && !/下がります/.test(w3b.perr) && w3b.parts === PARTS, "ベビーの帽子: 広いつばは注意（後ろのつばが押される）", w3b.perr);
  await setv("bhat_brim", 4); await setv("bhat_slope", 60); await setv("bhat_ease", 0);
  const w4 = await look();
  await setv("bhat_ease", 3);
  const w5 = await look();
  check(/頭まわりのゆとり 0\.0 cm は小さく、縫い代と裏の厚みできつくなります。ベビーの頭をしめつけないように/.test(w4.perr) && w4.ease === "0:tight" && /頭まわりのゆとり 3\.0 cm は大きく、帽子がずれて顔にかかりやすくなります（2\.5 cm 以下が目安。あごひもで留める形にはしません）/.test(w5.perr) && w5.ease === "30:loose", "ベビーの帽子: 小さいゆとり・大きいゆとりは注意（仕上がり寸法は「きつい」「ゆるい」）", JSON.stringify([w4.perr, w4.ease, w5.perr, w5.ease]));
  await setv("bhat_ease", 1.5);
  const back = await look();
  check(JSON.stringify([back.parts, back.f, back.fit, back.spec, back.notes, back.chk, back.offs, back.shapes, back.box]) === JSON.stringify([r.parts, r.f, r.fit, r.spec, r.notes, r.chk, r.offs, r.shapes, r.box]), "ベビーの帽子: 欄を戻すと最初と同じ", JSON.stringify([back.parts, back.f, back.perr]));
  // 用尺: 表と裏を合わせた 12 枚。接着芯はない
  const mk = async (w, fold) => { await tp.click("[data-tab=mark]"); await tp.selectOption("#fw", String(w)); if (fold) await tp.check("#folded"); else await tp.uncheck("#folded"); await tp.evaluate(() => { __cad.state.marker = null; }); await tp.click("#mkrun"); await until(tp, () => !!__cad.state.marker); return tp.evaluate(() => { const m = __cad.state.marker || {}; return { meters: m.meters, err: m.error || "", fus: m.fusible ? m.fusible.meters || 0 : null, txt: document.getElementById("mkres").textContent.slice(0, 300) }; }); };
  const m1 = await mk(110, false), m2 = await mk(150, true);
  check(m1.meters === 0.4 && !m1.err && m1.fus === null && !/接着芯の用尺/.test(m1.txt) && m2.meters === 0.2 && !m2.err, "ベビーの帽子の用尺（ベビー 80 は広げた 110 cm 幅で 0.4 m、二つ折りの 150 cm 幅で 0.2 m。接着芯なし）", JSON.stringify([m1, m2]));
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  // 完成形 2 つ（ベビーの所。ベビーベストの 2 つの後ろ）
  const names = await tp.evaluate(() => __cad.STYLE_PRESETS.map((q) => q[0]));
  const pi = (nm) => names.indexOf(nm);
  check(names.length === 72 && pi("ベビーの帽子") === 70 && pi("つば広のベビーの帽子") === 71 && await tp.evaluate(() => { const sg = [...document.querySelectorAll("#styles .sg")]; const ha = sg.find((e) => e.textContent === "帽子"), by = sg.find((e) => e.textContent === "ベビー"), el = document.querySelector('[data-style="70"]'), bv = document.querySelector('[data-style="69"]'), tl = document.querySelector('[data-style="67"]'); return sg[sg.length - 1] === by && !!(by.compareDocumentPosition(el) & 4) && !!(bv.compareDocumentPosition(el) & 4) && !!(tl.compareDocumentPosition(by) & 4) && !!(ha.compareDocumentPosition(tl) & 4); }), "完成形は 72（ベビーの帽子の 2 つは「ベビー」の所、ベビーベストの後ろ。「帽子」の所はバケットハットとチューリップハットのまま）", names.length + " " + pi("ベビーの帽子"));
  await tp.click(`[data-style="${pi("つば広のベビーの帽子")}"]`); await settle(tp);
  const p1 = await look();
  check(p1.perr === "" && p1.v.bhat_brim === 50 && p1.v.bhat_slope === 50 && p1.v.head === 470 && p1.v.bhat_crown === 125 && p1.parts === PARTS && p1.f[5] === 687 && /つば広のベビーの帽子にしました（/.test(p1.msg) && /号の値 \+ 1 cm/.test(p1.msg) && /あごひも・あごゴム・スナップ・てっぺんの飾りは付けません/.test(p1.msg), "完成形「つば広のベビーの帽子」（つばの幅 = 号の値 + 1 cm・傾き 50°。注意なし）", JSON.stringify([p1.perr, p1.v, p1.f, p1.msg.slice(0, 120)]));
  await tp.click(`[data-style="${pi("ベビーの帽子")}"]`); await settle(tp);
  const p2 = await look();
  check(JSON.stringify([p2.parts, p2.f, p2.fit, p2.notes, p2.chk]) === JSON.stringify([r.parts, r.f, r.fit, r.notes, r.chk]) && /ベビーの帽子にしました/.test(p2.msg), "完成形「ベビーの帽子」は既定と同じ", JSON.stringify([p2.f, p2.msg.slice(0, 80)]));
  // 頭まわりのゆとりは、完成形を当てても残る（チューリップハットと同じ扱い。号の行はゆとりを持たない）
  await setv("bhat_ease", 2);
  await tp.click(`[data-style="${pi("つば広のベビーの帽子")}"]`); await settle(tp);
  const p3 = await look();
  check(p3.perr === "" && p3.v.bhat_ease === 20 && p3.v.bhat_brim === 50 && p3.f[0] === 490, "ベビーの帽子: 頭まわりのゆとりは完成形を当てても残る", JSON.stringify(p3.v));
  await setv("bhat_ease", 1.5);
  await tp.click(`[data-style="${pi("ベビーの帽子")}"]`); await settle(tp);
  // ベビーの表: 行を選ぶと、頭まわり・クラウンの深さ・つばの幅が行の値になる。読むだけの欄はない。完成形 2 つとも注意なしに当たる
  const rowsBad = [];
  for (const [sz, head, cr, br] of [["50", 340, 90, 30], ["60", 410, 110, 35], ["70", 445, 120, 40], ["80", 470, 125, 40], ["90", 490, 130, 45], ["95", 500, 135, 45]]) {
    await tp.selectOption("#size", sz); await settle(tp);
    const a0 = await look();
    await tp.click(`[data-style="${pi("つば広のベビーの帽子")}"]`); await settle(tp);
    const a1 = await look();
    await tp.click(`[data-style="${pi("ベビーの帽子")}"]`); await settle(tp);
    const a2 = await look();
    const ok = a0.perr === "" && a0.parts === PARTS && a0.chk === CHK && a0.offs === "" && a0.why === "" && a0.h === 10 * sz && a0.v.head === head && a0.v.bhat_crown === cr && a0.v.bhat_brim === br && a0.v.bhat_ease === 15 && a0.v.bhat_slope === 60 && a0.f[0] === head + 15 && a0.ease === "15:normal" && a0.opt === `ベビー ${sz}` && !a0.bad && SAFE.test(a0.spec) && !/子ども用の安全/.test(a0.spec)
      // どの号でも、かぶり口は頭まわりの線のすぐ下（まっすぐな部分が 1 cm より短い）、つばの下がりは 頭まわり × 0.095 より小さい
      && a0.f[2] - (head + 15) / 4 > 0 && a0.f[2] - (head + 15) / 4 < 8 && a0.f[7] < 0.095 * head
      && a1.perr === "" && a1.v.bhat_brim === br + 10 && a1.v.bhat_slope === 50 && a1.v.bhat_crown === cr && a1.v.head === head && a1.parts === PARTS && a1.f[7] < 0.095 * head && /号の値 \+ 1 cm/.test(a1.msg)
      && a2.perr === "" && JSON.stringify(a2.v) === JSON.stringify(a0.v) && JSON.stringify(a2.f) === JSON.stringify(a0.f);
    if (!ok) rowsBad.push(`${sz}: ${JSON.stringify([a0.perr, a0.parts, a0.offs, a0.h, a0.v, a0.f, a0.ease, a0.chk, a1.perr, a1.v, a1.f, a1.msg.slice(0, 60), a2.perr, a2.v])}`);
  }
  check(rowsBad.length === 0, "ベビーの帽子のベビーの表: 6 つの号で、使えない欄はなく、頭まわりは表の列、クラウンの深さ・つばの幅が号の値になり、完成形 2 つが注意なしに当たる・安全のひとこと", rowsBad.join(" / "));
  // ベビー 50: 号の値（いちばん小さい頭まわり。チューリップハットでは作れない大きさ）
  await tp.selectOption("#size", "50"); await settle(tp);
  const k = await look();
  check([k.v.head, k.v.bhat_crown, k.v.bhat_brim].join() === "340,90,30" && k.f.join() === "355,59,90,30,120,449,143,26" && k.opt === "ベビー 50" && JSON.stringify(k.box) === "[[-36,36,0,120]]" && k.perr === "", "ベビーの帽子 50: 号の値（頭まわり 34 cm・かぶり口 35.5 cm・クラウン 9 cm・つば 3 cm。パネルは 縦 12 cm × 裾の幅 7.3 cm）", JSON.stringify([k.v, k.f, k.box, k.perr]));
  const m3 = await mk(110, false);
  await tp.uncheck("#folded"); await tp.selectOption("#fw", "110"); await tp.click("[data-tab=pat]");
  check(m3.meters > 0 && m3.meters <= 0.3 && !m3.err, "ベビーの帽子 50 の用尺（広げた 110 cm 幅で 0.3 m 以内）", JSON.stringify(m3));
  // ベビー 80 へ戻すと既定に戻る。PDF・DXF も出る
  await tp.selectOption("#size", "80"); await settle(tp);
  const a = await look();
  check(a.perr === "" && JSON.stringify([a.parts, a.f, a.v]) === JSON.stringify([r.parts, r.f, r.v]), "ベビーの帽子: ベビー 80 に戻すと既定と同じ", JSON.stringify([a.parts, a.f, a.v, a.perr]));
  const out = await tp.evaluate(async () => {
    const c = __cad.state, parts = c.geo.parts;
    const pdf = __cad.call({ op: "pdf", parts, note: "T" }), dxf = __cad.call({ op: "dxf", parts });
    return { pages: pdf.pages, pdfOk: pdf.ok, dxfOk: dxf.ok, layers: ["CUT", "STITCH", "GRAIN", "NOTCH", "LABEL"].every((t) => dxf.dxf.includes(t)), labels: dxf.dxf.includes("BABY HAT PANEL"), tulip: dxf.dxf.includes("TULIP PANEL") };
  });
  check(out.pdfOk && out.pages >= 1 && out.dxfOk && out.layers && out.labels && !out.tulip, "ベビーの帽子の PDF・DXF（パネル 1 つ）", JSON.stringify(out));
  // グレーディング: ベビーの表の 6 行で線の数がそろう
  await tp.click("#grade"); await until(tp, () => (__cad.state.grades || []).length > 0);
  const gr = await tp.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.join() === "50:ok,60:ok,70:ok,80:ok,90:ok,95:ok", "ベビーの帽子のグレーディング（ベビーの表の 6 行）", gr.join(" "));
  await tp.click("#grade"); await until(tp, () => !__cad.state.grade);
  // 自分の寸法: 頭まわりを直すと「自分の寸法」になり、いちばん近い行を頭まわりで知らせる。安全のひとことは出たまま
  await setv("head", 46);
  const cu = await look();
  check(cu.size === "custom" && cu.perr === "" && cu.hint === "いちばん近い号: ベビー 80（頭まわり −1.0 cm）" && cu.h === 800 && cu.f[0] === 475 && SAFE.test(cu.spec), "ベビーの帽子: 自分の寸法（頭まわりを直すと切り替わる。いちばん近い行を頭まわりで知らせる。安全のひとことは出たまま）", JSON.stringify([cu.size, cu.hint, cu.h, cu.f, cu.perr]));
  // 保存 → 開き直しても、行と値が残る
  await tp.selectOption("#size", "90"); await settle(tp);
  const doc = await tp.evaluate(() => JSON.stringify(__cad.docOf()));
  await tp.selectOption("#size", "50"); await settle(tp);
  await tp.evaluate((d) => { __cad.applyDoc(JSON.parse(d)); }, doc); await settle(tp);
  const re = await look();
  check(re.size === "90" && re.v.head === 490 && re.v.bhat_crown === 130 && re.v.bhat_brim === 45 && re.perr === "", "ベビーの帽子: 作業ファイルに行が残る（ベビー 90）", JSON.stringify([re.size, re.v, re.perr]));
  // チューリップハット・バケットハットは今までどおり: 別の欄・別のパーツ。頭まわりの表（52〜62 cm）と子どもだけで、ベビーの行はない。
  // 頭まわりの下限は 44 cm のまま（ベビー 50・60 の頭まわりは断る）。かぼちゃパンツ・スタイ・ベビーベストの号の値（同じベビーの表）も今までどおり
  await tp.selectOption("#garment", "tulip"); await settle(tp);
  await openAll();
  const tl0 = await tp.evaluate(() => { const gs = __cad.state.meta.garments, of = (id) => gs.find((g) => g.id === id); return { parts: __cad.state.geo.parts.map((q) => q.name).join(), bh: ["tulip", "hat"].map((id) => of(id).fields.filter((f) => /^bhat_/.test(f.name)).length).join(), tf: of("babyhat").fields.filter((f) => /^(tulip|hat)_/.test(f.name)).length, size: document.getElementById("size").value, groups: [...document.querySelectorAll("#size optgroup")].map((o) => `${o.label}:${o.children.length}`).join(), hatg: of("hat").sizes.map((s) => s.table).join(""), v: __cad.toSend(__cad.state.values.tulip || {}), perr: document.getElementById("perr").textContent.trim(), bl: of("bloomers").sizes.filter((s) => s.table === "b").map((s) => `${s.values.waist}:${s.values.hip}:${s.values.crotch_depth}`).join(), st: of("stai").sizes.map((s) => s.values.neck).join(), bv: of("babyvest").sizes.filter((s) => s.table === "b").map((s) => `${s.values.bust}:${s.values.back_length}`).join(), bhh: of("babyhat").sizes.map((s) => s.values.head).join() }; });
  await tp.fill("#f-head", "43"); await tp.dispatchEvent("#f-head", "change"); await settle(tp);
  const tl1 = await tp.evaluate(() => document.getElementById("perr").textContent.trim());
  await tp.fill("#f-head", "56"); await tp.dispatchEvent("#f-head", "change"); await settle(tp);
  check(tl0.parts === "TulipPanel" && tl0.bh === "0,0" && tl0.tf === 0 && tl0.size === "56" && tl0.groups === "頭まわり（cm）:6,子ども（身長 cm）:6" && tl0.hatg === "hhhhhhkkkkkk" && [tl0.v.head, tl0.v.tulip_ease, tl0.v.tulip_crown, tl0.v.tulip_brim, tl0.v.tulip_slope].join() === "560,15,160,60,60" && tl0.perr === "" && /頭まわりは 44〜66 cm にしてください/.test(tl1) && tl0.bl === "330:340:115,400:410:130,420:440:140,450:470:155,470:510:170,475:535:175" && tl0.st === "220,230,240,250,260,265" && tl0.bv === "340:150,420:170,450:190,480:210,500:230,510:240" && tl0.bhh === "340,410,445,470,490,500", "ベビーの帽子とチューリップハット・バケットハットは、別の欄・別のパーツ（チューリップハットの号の欄・既定・頭まわりの下限 44 cm は今までどおり。ベビーの表の値も今までどおり）", JSON.stringify([tl0, tl1]));
  // 使い方に項目がある
  check(await tp.evaluate(() => /ベビーの帽子（6 枚はぎのチューリップハット）: アイテム「ベビーの帽子（6 枚はぎのチューリップハット）」は/.test(document.body.innerHTML)), "使い方にベビーの帽子の項目");
  check(terrs.length === 0, "ベビーの帽子: エラーなし", terrs.join(" / "));
  await tp.close();
}
{
  const { spawnSync } = await import("node:child_process");
  const { readdirSync, existsSync } = await import("node:fs");
  const tool = new URL("../tools/review_sheet.py", import.meta.url).pathname, dir = mkdtempSync(join(tmpdir(), "rs-"));
  const run = (...a) => spawnSync("python3", [tool, ...a], { cwd: dir, encoding: "utf8" });
  const h = run("--help"), bogus = run("--bogus"), none = run(), txt = run("out.txt"), two = run("a.xlsx", "b.xlsx"), left = readdirSync(dir).join();
  const ok = run("ok.xlsx");
  check(h.status === 0 && /Usage: python3 web\/tools\/review_sheet\.py OUT\.xlsx/.test(h.stdout) && bogus.status === 2 && /unknown option: --bogus/.test(bogus.stderr) && none.status === 2 && txt.status === 2 && two.status === 2 && left === "" && ok.status === 0 && /\d+ rows, \d+ notes -> ok\.xlsx/.test(ok.stdout) && existsSync(join(dir, "ok.xlsx")), "review_sheet.py の引数（--help・知らないオプション・.xlsx でない名前では何も書かない）", JSON.stringify([h.status, bogus.status, bogus.stderr.slice(0, 60), none.status, txt.status, two.status, left, ok.status, (ok.stderr || "").slice(-120)]));
}
check(errs.length === 0, `コンソールエラーなし ${errs.join(" / ")}`);
await b.close();
process.exit(failed ? 1 : 0);
