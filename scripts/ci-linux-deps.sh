#!/usr/bin/env bash
# Install the system libraries the Linux studio links, and tell pkg-config
# where alsa.pc landed. alsa-sys fails the build when that file is missing.
set -euo pipefail

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
    build-essential \
    pkg-config \
    libasound2-dev \
    libxkbcommon-dev \
    "$@"

pc=""
for candidate in \
    /usr/lib/x86_64-linux-gnu/pkgconfig/alsa.pc \
    /usr/lib/aarch64-linux-gnu/pkgconfig/alsa.pc \
    /usr/lib/pkgconfig/alsa.pc \
    /usr/share/pkgconfig/alsa.pc
do
    if [[ -f "$candidate" ]]; then
        pc="$candidate"
        break
    fi
done
if [[ -z "$pc" ]]; then
    pc="$(find /usr/lib /usr/share -name 'alsa.pc' -print -quit 2>/dev/null || true)"
fi
if [[ -z "$pc" ]]; then
    echo "libasound2-dev did not install alsa.pc" >&2
    exit 1
fi

dir="$(dirname "$pc")"
path="${dir}${PKG_CONFIG_PATH:+:${PKG_CONFIG_PATH}}"
export PKG_CONFIG_PATH="$path"
if [[ -n "${GITHUB_ENV:-}" ]]; then
    echo "PKG_CONFIG_PATH=${path}" >> "$GITHUB_ENV"
fi

echo "alsa.pc is ${pc}"
pkg-config --libs --cflags alsa
