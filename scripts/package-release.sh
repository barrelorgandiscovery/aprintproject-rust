#!/usr/bin/env bash
# Pack the release programs, the license, and data/repository into one archive.
# Usage: scripts/package-release.sh <platform>
# Example: scripts/package-release.sh linux-x86_64
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

platform="${1:?platform name, for example linux-x86_64}"
version="$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
name="aprint-studio-${version}-${platform}"
stage="dist/${name}"

ext=""
if [[ "${RUNNER_OS:-}" == "Windows" ]]; then
    ext=".exe"
fi

bins=(
    aprint-studio
    aprint-recognize-gui
    aprint
    aprint-recognize
    aprint-model-editor
)

rm -rf "$stage"
mkdir -p "$stage"

for bin in "${bins[@]}"; do
    src="target/release/${bin}${ext}"
    if [[ ! -f "$src" ]]; then
        echo "missing ${src}" >&2
        exit 1
    fi
    cp "$src" "${stage}/"
    if [[ -z "$ext" ]]; then
        chmod +x "${stage}/${bin}"
        strip "${stage}/${bin}" || true
    fi
done

cp LICENSE README.md "$stage/"
mkdir -p "$stage/data"
cp -a data/repository "$stage/data/repository"

mkdir -p dist
if [[ -n "$ext" ]]; then
    zip_archive() {
        python3 -c "import shutil; shutil.make_archive(r'dist/${name}', 'zip', 'dist', r'${name}')"
    }
    if ! command -v python3 >/dev/null 2>&1; then
        zip_archive() {
            py -3 -c "import shutil; shutil.make_archive(r'dist/${name}', 'zip', 'dist', r'${name}')"
        }
    fi
    zip_archive
    echo "dist/${name}.zip"
else
    tar -C dist -czf "dist/${name}.tar.gz" "$name"
    echo "dist/${name}.tar.gz"
fi
