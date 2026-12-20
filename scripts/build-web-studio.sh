#!/usr/bin/env bash
# Release wasm studio, JS glue, and the shipped instrument bundles.
# Usage: ./scripts/build-web-studio.sh [out-dir]
# Default out-dir is crates/aprint-studio/web.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/crates/aprint-studio/web}"
cd "$root"

need_bindgen() {
  local want
  want="$("$root/scripts/wasm-bindgen-version.sh")"
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "wasm-bindgen CLI is missing. Install wasm-bindgen-cli $want." >&2
    exit 1
  fi
  local got
  got="$(wasm-bindgen --version | awk '{ print $2 }')"
  if [[ "$got" != "$want" ]]; then
    echo "wasm-bindgen CLI $got does not match crate $want." >&2
    exit 1
  fi
}

need_bindgen

cargo build -p aprint-studio --lib --release --target wasm32-unknown-unknown
mkdir -p "$out/pkg" "$out/repository"
wasm-bindgen --target web --out-dir "$out/pkg" \
  target/wasm32-unknown-unknown/release/aprint_studio.wasm

if [[ "$(realpath "$out")" != "$(realpath "$root/crates/aprint-studio/web")" ]]; then
  cp "$root/crates/aprint-studio/web/index.html" "$out/index.html"
  cp "$root/crates/aprint-studio/web/capabilities.js" "$out/capabilities.js"
fi
if [[ "$(realpath "$root/crates/aprint-studio/web/splash.jpg")" != "$(realpath -m "$out/splash.jpg")" ]]; then
  cp "$root/crates/aprint-studio/web/splash.jpg" "$out/splash.jpg"
fi

rm -rf "$out/repository"
mkdir -p "$out/repository"
python3 - "$root/data/repository" "$out/repository" <<'PY'
import json
import os
import shutil
import sys

src, dest = sys.argv[1], sys.argv[2]
names = sorted(
    name
    for name in os.listdir(src)
    if name.endswith(".instrumentbundle") and os.path.isfile(os.path.join(src, name))
)
for name in names:
    shutil.copy2(os.path.join(src, name), os.path.join(dest, name))
with open(os.path.join(dest, "index.json"), "w", encoding="utf-8") as handle:
    json.dump({"bundles": names}, handle, indent=2)
    handle.write("\n")
print(f"{len(names)} instrument bundles")
PY

echo "web studio is $out"
