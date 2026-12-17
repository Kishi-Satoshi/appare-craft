#!/usr/bin/env bash
# ブラウザ版の型紙CADを 1 枚の HTML（web/dist/index.html）にする。
# pattern-web を wasm32 にビルドし、base64 で埋め込む。
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p pattern-web
mkdir -p web/dist
python3 - <<'PY'
import base64
wasm = open("target/wasm32-unknown-unknown/release/pattern_web.wasm", "rb").read()
head = open("web/src/head.html", encoding="utf-8").read()
body = open("web/src/body.html", encoding="utf-8").read()
app = open("web/src/app.js", encoding="utf-8").read()
html = head + body.replace("__WASM_BASE64__", base64.b64encode(wasm).decode()).replace("/*APP*/", app)
open("web/dist/index.html", "w", encoding="utf-8").write(html)
print(f"web/dist/index.html: {len(html.encode()) // 1024} KB (wasm {len(wasm) // 1024} KB)")
PY
