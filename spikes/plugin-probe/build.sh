#!/usr/bin/env bash
# Build the probe component into package/plugin-probe/plugin-probe.wasm.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/plugin_probe.wasm \
  -o package/plugin-probe/plugin-probe.wasm
echo "built package/plugin-probe/plugin-probe.wasm"
