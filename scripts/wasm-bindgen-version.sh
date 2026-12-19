#!/usr/bin/env bash
# Print the wasm-bindgen crate version pinned in Cargo.lock.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
awk '
  $0 == "name = \"wasm-bindgen\"" { getline; gsub(/"/, "", $3); print $3; exit }
' "$root/Cargo.lock"
