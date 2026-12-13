#!/usr/bin/env bash
# Build the release wasm studio and serve it.
# Usage: ./launch-web-studio.sh [port]
set -euo pipefail

root="$(cd "$(dirname "$0")" && pwd)"
port="${1:-8080}"

if ! [[ "$port" =~ ^[0-9]+$ ]] || (( port < 1 || port > 65535 )); then
  echo "Port must be a number from 1 to 65535, got: $port" >&2
  exit 1
fi

"$root/crates/aprint-studio/web/build.sh"

url="http://127.0.0.1:${port}/"
echo "APrint Studio: ${url}"
echo "This page needs a browser with WebGPU."

cd "$root/crates/aprint-studio/web"
exec python3 -m http.server "$port" --bind 127.0.0.1
