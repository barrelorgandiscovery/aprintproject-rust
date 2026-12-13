---
name: rust-quality
description: >-
  Runs the APrint Rust quality gate and fixes Clippy findings in workspace
  crates. Use when the user mentions QA, quality, qualité, Clippy, check.sh,
  lints, warnings, or asks to clean up Rust code.
---

# Rust quality

The quality gate is `./check.sh` at the repository root. It runs Clippy on the workspace and fails on any warning.

## Gate

From the repository root:

```bash
./check.sh
```

The script runs:

```bash
cargo clippy --workspace --all-targets --all-features \
  --exclude egui-snarl --exclude egui-scale \
  -- -D warnings
```

`third_party/egui-snarl` and `third_party/egui-scale` are path dependencies inside the workspace, so Cargo treats them as members. The script excludes them. Do not edit `third_party/`.

Do not drop those `--exclude` flags to turn `--all-features` on for `egui-snarl`. Its `egui-probe` feature is an empty stub and does not compile.

Run the script after a Rust change that can affect lints, and again after every round of fixes, until it exits 0. Do not claim it passed without running it.

## What to fix

Fix the diagnostic in the workspace crate that produced it. Members to edit live under `crates/`.

Prefer the change Clippy suggests when it keeps the same behavior. When the suggestion would change behavior, fix the code so the lint no longer applies.

Do not silence a lint with `#[allow(...)]` unless the pattern is intentional and a one-line comment says why. Leave existing allows in place unless the user asked to remove them.

A warning in a test is still a failure. `--all-targets` lints tests and examples.

## Loop

1. Run `./check.sh`.
2. Fix the diagnostics. Stay inside the crate that reported them.
3. Run `./check.sh` again.
4. Stop when the script exits 0.

Do not add dependencies, features, or CI changes to make the gate pass.
