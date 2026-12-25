// docs/provisional-decisions.md の付録（コードから作る部分）を作り直す。
// 使い方: web/build.sh のあとで node web/tools/provisional.mjs（--check なら書かずに差分の有無だけ返す）
import { createRequire } from "node:module";
import { readFileSync, writeFileSync, readdirSync } from "node:fs";
const { chromium } = createRequire(import.meta.url)("playwright");
const root = new URL("../../", import.meta.url).pathname;
const read = (f) => readFileSync(root + f, "utf8");
const DOC = "docs/provisional-decisions.md";
const MARK = "<!-- ここから下は web/tools/provisional.mjs で作り直す。手で直さない -->";
const cm = (v) => +(v / 10).toFixed(2);
const out = [];
const b = await chromium.launch();
const p = await b.newPage();
await p.goto(new URL("../dist/index.html", import.meta.url).href);
await p.waitForTimeout(1500);
const meta = await p.evaluate(() => __cad.call({ op: "meta" }));
const presets = await p.evaluate(() => __cad.STYLE_PRESETS);
await b.close();

// A. サイズ表
out.push("", "## 付録 A. サイズ表（cm）", "", "ブラウザ版（pattern-web `WEB_SIZES`）。アイテムによって使う列が違います（スカートはウエスト・ヒップ、身頃は胸囲・ウエスト・肩幅・ヒップ）。", "");
const rows = [...read("crates/pattern-web/src/lib.rs").matchAll(/\("(\d+)", ([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)\),/g)];
out.push("| 号 | ウエスト | ヒップ | 胸囲 | 肩幅 |", "|---|---|---|---|---|");
for (const r of rows) out.push(`| ${r[1]} | ${cm(+r[2])} | ${cm(+r[3])} | ${cm(+r[4])} | ${cm(+r[5])} |`);
const sz = read("crates/pattern-core/src/sizes.rs");
const plug = [...sz.matchAll(/\("(\d+)", ([\d.]+), ([\d.]+)\)/g)];
const pb = Object.fromEntries([...sz.matchAll(/\("(\d+)", ([\d.]+)\)/g)].map((m) => [m[1], +m[2]]));
out.push("", "SolidCraft プラグイン版（pattern-core `sizes.rs`）。", "", "| 号 | ウエスト | ヒップ | 胸囲 |", "|---|---|---|---|");
for (const r of plug) out.push(`| ${r[1]} | ${cm(+r[2])} | ${cm(+r[3])} | ${pb[r[1]] ? cm(pb[r[1]]) : "—"} |`);

// B. 既定値
out.push("", "## 付録 B. 欄の既定値", "", "長さは cm、「チェック」は 0（なし）か 1（あり）。アイテムで既定が違う欄は、違う分を括弧に書きます。", "");
const by = new Map();
for (const g of meta.garments) for (const f of g.fields) {
  if (!by.has(f.name)) by.set(f.name, { f, vals: new Map() });
  const v = f.unit === "mm" ? cm(f.default) : f.default;
  const e = by.get(f.name).vals;
  if (!e.has(v)) e.set(v, []);
  e.get(v).push(g.ja);
}
const unit = (f) => (f.unit === "mm" ? "cm" : f.unit === "deg" ? "度" : f.unit === "ratio" ? "倍" : f.unit === "flag" ? "チェック" : f.unit === "count" ? "個" : f.unit);
out.push("| 欄 | 既定 | 単位 |", "|---|---|---|");
for (const { f, vals } of by.values()) {
  const list = [...vals.entries()].sort((a, b) => b[1].length - a[1].length);
  const main = list[0][0], rest = list.slice(1).map(([v, gs]) => `${gs.join("・")}は ${v}`);
  out.push(`| ${f.ja} | ${main}${rest.length ? `（${rest.join("、")}）` : ""} | ${unit(f)} |`);
}

// C. 定数
out.push("", "## 付録 C. プログラムの中の決まった値（定数）", "", "製図に関わるもの（長さは mm のまま）。範囲は（下限, 上限）。", "", "| ファイル | 名前 | 値 | 説明 |", "|---|---|---|---|");
const SKIP = new Set(["pdf.rs", "dxf.rs", "geom.rs", "emit.rs", "expr.rs", "model.rs", "lib.rs", "marker.rs"]);
const files = readdirSync(root + "crates/pattern-core/src").filter((f) => f.endsWith(".rs") && !f.includes("tests") && !SKIP.has(f)).sort().map((f) => "crates/pattern-core/src/" + f);
files.push("crates/pattern-web/src/lib.rs");
for (const file of files) {
  const lines = read(file).split("\n");
  lines.forEach((l, i) => {
    const m = l.match(/^\s*(?:pub(?:\(crate\))? )?const ([A-Z][A-Z0-9_]*): ([^=]+)= (.+);\s*$/);
    if (!m || !/\d/.test(m[3]) || /&str|\[&/.test(m[2])) return;
    let doc = [], k = i - 1;
    while (k >= 0 && /^\s*\/\/\//.test(lines[k])) doc.unshift(lines[k--].replace(/^\s*\/\/\/\s?/, ""));
    out.push(`| ${file.split("/").pop()} | \`${m[1]}\` | ${m[3].replace(/\|/g, "\\|")} | ${doc.join(" ").replace(/\|/g, "\\|")} |`);
  });
}

// D. README の「仮の決め」とコードの注記
out.push("", "## 付録 D. README と注記の「仮の決め」", "", "README（ブラウザ版の説明）の箇条のうち、「仮の決め」「仮置き」を含む文。", "");
const rd = read("README.md");
const sec = rd.slice(rd.indexOf("## ブラウザ版"), rd.indexOf("## 開発"));
for (const l of sec.split("\n")) {
  if (!l.startsWith("- ") || !/仮/.test(l)) continue;
  const head = l.slice(2).split(/[:：]/)[0];
  const ss = l.split("。").filter((s) => /仮/.test(s)).map((s) => s.replace(/^- [^:：]*[:：]\s*/, "").trim());
  out.push(`- **${head}**: ${ss.join("。")}。`);
}
out.push("", "コードの中の「仮」の注記。", "");
for (const file of [...files, "crates/pattern-core/src/marker.rs", "web/src/app.js"]) {
  read(file).split("\n").forEach((l, i) => {
    const c = l.match(/(?:\/\/!?|\/\/\/)\s*(.*仮.*)$/);
    if (c) out.push(`- ${file.split("/").pop()}:${i + 1} ${c[1].trim()}`);
  });
}

// E. 完成形
out.push("", "## 付録 E. 完成形のボタンの値", "", "号数か採寸の値はそのまま残し、ここにない欄は既定に戻してから当てます（長さは cm）。", "", "| 完成形 | アイテム | 値 | 説明 |", "|---|---|---|---|");
for (const [name, id, values, note] of presets) {
  const g = meta.garments.find((x) => x.id === id);
  const vs = Object.entries(values).map(([k, v]) => { const f = g.fields.find((x) => x.name === k); return `${f ? f.ja : k} ${f && f.unit === "mm" ? cm(v) : v}`; });
  out.push(`| ${name} | ${g.ja} | ${vs.join("、")} | ${note} |`);
}

// F. 入力できる範囲
out.push("", "## 付録 F. 入力できる範囲（製図エラーの文）", "", "`{…}` はその場で計算する値です。", "");
const msgs = new Set();
for (const file of [...files, "crates/pattern-core/src/marker.rs"]) {
  for (const m of read(file).matchAll(/"([^"\n]*(?:にしてください|以上にしてください|以下にしてください)[^"\n]*)"/g)) msgs.add(m[1].replace(/\{[^}]*\}/g, "{…}"));
}
for (const m of [...msgs].sort()) out.push(`- ${m}`);

const doc = read(DOC);
const i = doc.indexOf(MARK);
if (i < 0) throw new Error("marker not found");
const next = doc.slice(0, i + MARK.length) + "\n" + out.join("\n") + "\n";
if (process.argv.includes("--check")) {
  if (next !== doc) { console.log("docs/provisional-decisions.md が古いです（node web/tools/provisional.mjs で作り直してください）"); process.exit(1); }
  console.log("ok");
} else { writeFileSync(root + DOC, next); console.log(`wrote ${out.length} lines`); }
