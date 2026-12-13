#!/usr/bin/env bash
# Release wasm build of the studio, then the JS glue next to index.html.
# The wasm-bindgen CLI version must match the wasm-bindgen crate in Cargo.lock.
set -euo pipefail
root="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$root"
cargo build -p aprint-studio --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir crates/aprint-studio/web/pkg \
  target/wasm32-unknown-unknown/release/aprint_studio.wasm
