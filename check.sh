#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

# egui-snarl and egui-scale live under third_party/ and are path dependencies,
# so Cargo treats them as workspace members. Their code stays upstream.
# egui-snarl's egui-probe feature is an empty stub and does not compile.
exec cargo clippy --workspace --all-targets --all-features \
    --exclude egui-snarl \
    --exclude egui-scale \
    -- -D warnings
