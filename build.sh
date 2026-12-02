#!/usr/bin/env bash
# Rust 코어를 wasm으로 빌드해 web/pkg 에 출력한다.
# 필요: rustup target add wasm32-unknown-unknown, cargo install wasm-bindgen-cli --version 0.2.100
set -euo pipefail
cd "$(dirname "$0")/core"
cargo build --release --target wasm32-unknown-unknown --features wasm
wasm-bindgen --target web --out-dir ../web/pkg target/wasm32-unknown-unknown/release/corps_core.wasm
echo "built: web/pkg  (실행: cd web && python3 -m http.server 8000)"
