#!/usr/bin/env bash
# Release wasm build of the studio, then the JS glue and shipped instruments
# next to index.html. The wasm-bindgen CLI version must match Cargo.lock.
set -euo pipefail
root="$(cd "$(dirname "$0")/../../.." && pwd)"
"$root/scripts/build-web-studio.sh" "$root/crates/aprint-studio/web"
