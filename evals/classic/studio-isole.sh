#!/usr/bin/env bash
# Second studio pour l'évaluation : son propre écran virtuel, sa propre
# configuration. La session ouverte sur le bureau n'est pas touchée.
#   ./studio-isole.sh [port] [écran]      (demande Xvfb)
# STUDIO choisit un autre binaire, par exemple target/debug/aprint-studio.
set -euo pipefail
PORT="${1:-9191}"; SCREEN="${2:-77}"
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
HOME_DIR="$(mktemp -d)"
printf 'pcm.!default { type null }\nctl.!default { type null }\n' > "$HOME_DIR/asound.conf"
Xvfb ":$SCREEN" -screen 0 1280x800x24 &
trap 'kill %1' EXIT
sleep 1
cd "$REPO"
env -u WAYLAND_DISPLAY DISPLAY=":$SCREEN" XDG_SESSION_TYPE=x11 \
  XDG_CONFIG_HOME="$HOME_DIR" XDG_DATA_HOME="$HOME_DIR" \
  ALSA_CONFIG_PATH="$HOME_DIR/asound.conf" PULSE_SERVER=none \
  "${STUDIO:-target/release/aprint-studio}" --mcp --mcp-port "$PORT" --repository data/repository --language fr
