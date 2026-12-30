#!/usr/bin/env bash
# Assemble the GitHub Pages site. French is the book at /scripting/.
# English, German, and Dutch follow, at /en, /de, and /nl.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
repo="${DOCS_REPO:-}"
if [[ -z "$repo" && -n "${GITHUB_REPOSITORY:-}" ]]; then
  repo="${GITHUB_REPOSITORY#*/}"
fi
prefix=""
if [[ -n "$repo" && "$repo" != *.github.io ]]; then
  prefix="/${repo}"
fi

out="${DOCS_OUT:-$root/site}"
rm -rf "$out"
mkdir -p "$out"

build_book() {
  local src="$1"
  local dest="$2"
  local tmp
  tmp="$(mktemp -d)"
  cp -aL "$src/." "$tmp/"
  if [[ -n "$prefix" ]]; then
    sed -i "s|site-url = \"/|site-url = \"${prefix}/|" "$tmp/book.toml"
  fi
  mdbook build "$tmp"
  mkdir -p "$dest"
  cp -a "$tmp/book/." "$dest/"
  rm -rf "$tmp"
}

build_book "$root/docs/l10n/fr" "$out/scripting"
build_book "$root/docs/scripting" "$out/en/scripting"
build_book "$root/docs/l10n/de" "$out/de/scripting"
build_book "$root/docs/l10n/nl" "$out/nl/scripting"

python3 "$root/scripts/write-example-pages.py"
cp -a "$root/docs/pages/." "$out/"
mkdir -p "$out/mcp" "$out/images/mcp" "$out/exemples/books"
cp -a "$root/docs/mcp/." "$out/mcp/"
cp -a "$root/docs/images/." "$out/images/"
cp -a "$root/evals/flavor_tom_meijer/cartons/"*.book "$out/exemples/books/"
touch "$out/.nojekyll"

echo "site is $out"
echo "French guide: ${prefix}/scripting/"
echo "English guide: ${prefix}/en/scripting/"
echo "German guide: ${prefix}/de/scripting/"
echo "Dutch guide: ${prefix}/nl/scripting/"
