// 完成形のプリセットごとに、出力を通しで確かめる（PDF・DXF・SVG・メモ・用尺・グレーディング・ネスト図）
import { createRequire } from "node:module";
import { readFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { chromium } = createRequire(import.meta.url)("playwright");
const tmp = mkdtempSync(join(tmpdir(), "cadp-"));
let failed = 0;
const check = (ok, what, info) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}${!ok && info ? " (" + info + ")" : ""}`); if (!ok) failed++; };
const b = await chromium.launch();
const ctx = await b.newContext({ viewport: { width: 1366, height: 820 }, acceptDownloads: true });
const p = await ctx.newPage();
const errs = [];
p.on("pageerror", (e) => errs.push(e.message));
p.on("console", (m) => m.type() === "error" && errs.push(m.text()));
// 待ち時間を決め打ちにしない（smoke.mjs と同じ）: 画面の更新（操作のハンドラーは同期）が終わるのを settle で、
// 条件がそろうのを until で待つ
const settle = (pg) => pg.evaluate(() => new Promise((r) => {
  const t = setTimeout(r, 1000); // 描画が止まっている表示でも進む
  requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(t); const c = new MessageChannel(); c.port1.onmessage = () => r(); c.port2.postMessage(0); }));
}));
const until = async (pg, f, arg) => { await pg.waitForFunction(f, arg, { timeout: 5000 }).catch(() => {}); await settle(pg); };
const ready = (pg) => until(pg, () => window.__cad && __cad.state.meta && __cad.state.geo && !document.getElementById("loading"));
await p.goto(new URL("../dist/index.html", import.meta.url).href);
await ready(p);
const dl = async (sel, name) => {
  const [d] = await Promise.all([p.waitForEvent("download", { timeout: 8000 }), p.click(sel)]);
  const f = join(tmp, name); await d.saveAs(f); return readFileSync(f);
};
const n = await p.evaluate(() => __cad.STYLE_PRESETS.length);
check(n === 56, "完成形は 56", n);
for (let i = 0; i < n; i++) {
  const name = await p.evaluate((i) => __cad.STYLE_PRESETS[i][0], i);
  await p.click("[data-tab=pat]");
  await p.click(`[data-style="${i}"]`); await settle(p);
  const perr = (await p.textContent("#perr")).trim();
  check(perr === "", `${name}: 製図（警告なし）`, perr);
  const parts = await p.evaluate(() => __cad.state.geo.parts.map((q) => q.name));
  const pdf = await dl("text=PDF（実寸）", `p${i}.pdf`);
  check(pdf.length > 2000 && pdf.slice(0, 5).toString() === "%PDF-", `${name}: PDF`, pdf.length);
  const dxf = (await dl("text=DXF", `p${i}.dxf`)).toString();
  // パーツごとに「CUT n」の文字が 1 つ（DXF のパーツ名は英字のラベル）
  const cuts = (dxf.match(/^CUT \d/gm) || []).length;
  check(dxf.includes("STITCH") && dxf.includes("EOF") && cuts === parts.length, `${name}: DXF（全パーツ）`, `${cuts} / ${parts.length}`);
  const svg = (await dl("#svgsave", `p${i}.svg`)).toString();
  check(svg.startsWith("<svg") || svg.includes("<svg"), `${name}: SVG`);
  check(!/NaN|undefined|Infinity/.test(svg), `${name}: SVG に NaN なし`);
  // 用尺（表地と、裏地があれば裏地・接着芯）
  await p.click("[data-tab=mark]"); await p.evaluate(() => { __cad.state.marker = null; }); await p.click("#mkrun"); await until(p, () => !!__cad.state.marker);
  const mk = (await p.textContent("#mkres")).trim();
  const st = await p.evaluate(() => __cad.state.marker);
  check(st && !st.error && /\d+(\.\d+)?\s*m/.test(mk) && !(st.fusible && st.fusible.error), `${name}: 用尺（表地・接着芯）`, mk.slice(0, 120));
  if (parts.some((q) => q.endsWith("Lining"))) check(/裏地の用尺/.test(mk) && st.lining && !st.lining.error, `${name}: 裏地の用尺`, mk.slice(0, 160));
  // メモ
  const memo = (await dl("#specsave", `p${i}.html`)).toString();
  check(memo.includes("縫う順番") && !/NaN|undefined|Infinity/.test(memo), `${name}: メモ`, (memo.match(/.{0,40}(NaN|undefined).{0,40}/) || [""])[0]);
  // グレーディングとネスト図
  await p.click("#grade"); await until(p, () => (__cad.state.grades || []).length > 0);
  const gr = await p.evaluate(() => (__cad.state.grades || []).map((g) => `${g.size}:${g.error ? "E " + g.error : g.mismatch ? "M" : "ok"}`));
  check(gr.length === 6 && gr.every((x) => x.endsWith(":ok")), `${name}: グレーディング`, gr.join(" "));
  await p.click("[data-tab=prop]"); await settle(p);
  if (await p.$("#nestpdf")) {
    const nest = await dl("#nestpdf", `n${i}.pdf`);
    check(nest.length > 2000, `${name}: ネスト図 PDF`);
  } else check(false, `${name}: ネスト図のボタン`);
  await p.click("#grade"); await until(p, () => !__cad.state.grade);
}
// 紳士・子どもの号でも、すべての見本が注意なしに当たる（子どもは KID_STYLE で差し替え）
const refused = [];
for (let i = 0; i < n; i++) {
  const [name, id] = await p.evaluate((i) => __cad.STYLE_PRESETS[i], i);
  const rows = await p.evaluate((id) => __cad.state.meta.garments.find((g) => g.id === id).sizes.filter((r) => r.table !== "w").map((r) => r.name), id);
  const bad = [];
  for (const r of rows) {
    await p.click("[data-tab=pat]");
    await p.selectOption("#garment", id); await settle(p);
    await p.selectOption("#size", r); await settle(p);
    await p.click(`[data-style="${i}"]`); await settle(p);
    const m = await p.textContent("#msg"), e = (await p.textContent("#perr")).trim();
    // 子どもの号で作れない見本があれば、理由を出して何も変えない（今はない。ダブルのジャケットの 100 は S-21 で当たるようになった）
    // （欄は前の号で当てた見本のままなので、製図の注意は見ない）
    const why = await p.evaluate(([i, id, r]) => {
      const nm = __cad.STYLE_PRESETS[i][0], k = __cad.KID_STYLE[nm], row = __cad.state.meta.garments.find((g) => g.id === id).sizes.find((x) => x.name === r);
      return (row.table === "k" && k && k[2] && k[2](row.values, Number(r))) || "";
    }, [i, id, r]);
    if (why) { if (!m.startsWith(`${name}を当てられませんでした（${why}`)) bad.push(`${r}: 断る文が出ない ${e || m.slice(0, 60)}`); refused.push(`${name} ${r}`); continue; }
    if (!m.startsWith(`${name}にしました`) || e) bad.push(`${r}: ${e || m.slice(0, 60)}`);
    // 見本が付けるもの（子どもの差し替えで 0 にしていないもの）が、使えない欄として 0 に戻されていない
    const lost = await p.evaluate(([i, id]) => {
      const [nm, , over] = __cad.STYLE_PRESETS[i], kid = (__cad.KID_STYLE[nm] || [{}])[0], sent = __cad.toSend(__cad.state.values[id] || {});
      return Object.keys(over).filter((k) => over[k] > 0 && !(k in kid && (kid[k] === 0 || kid[k] === null)) && !(sent[k] > 0));
    }, [i, id]);
    if (lost.length) bad.push(`${r}: 消えた ${lost.join(",")}`);
  }
  check(bad.length === 0, `${name}: 紳士・子どもの ${rows.length} 号で当たる`, bad.join(" / "));
  if (await p.evaluate((nm) => !!__cad.KID_STYLE[nm], name)) check(/子どもの号に合わせて/.test(await p.textContent("#msg")), `${name}: 子どもの号のひとこと`);
}
check(refused.join() === "", "子どもの号で断る見本はない（ダブルのジャケットの 100 も当たる、S-21）", refused.join());
check(errs.length === 0, `コンソールエラーなし`, errs.join(" / "));
await b.close();
process.exit(failed ? 1 : 0);
