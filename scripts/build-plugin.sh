#!/usr/bin/env bash
# Build the fashion-pattern plugin: the component into package/fashion-pattern/ and
# dist/fashion-pattern.zip (manifest and component only; tests stay out).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p pattern-plugin --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/pattern_plugin.wasm \
  -o package/fashion-pattern/fashion-pattern.wasm
mkdir -p dist
rm -f dist/fashion-pattern.zip
(cd package/fashion-pattern && zip -q ../../dist/fashion-pattern.zip plugin.json fashion-pattern.wasm)
echo "built dist/fashion-pattern.zip"
