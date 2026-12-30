# APrint scripting guide

This folder is the English [mdBook](https://rust-lang.github.io/mdBook/). The published site opens the French book. English, German, and Dutch follow.

| Language | Source | Published path |
|---|---|---|
| Français | `docs/l10n/fr` | `/scripting/` |
| English | `docs/scripting` | `/en/scripting/` |
| Deutsch | `docs/l10n/de` | `/de/scripting/` |
| Nederlands | `docs/l10n/nl` | `/nl/scripting/` |

```bash
cargo install mdbook
mdbook serve docs/l10n/fr
scripts/build-docs-site.sh
```

`mdbook build` writes `book/` next to the book it built. That directory is build output. `scripts/build-docs-site.sh` assembles the four books, the home pages, and the example books into `site/`.

GitHub Actions publishes that site to [the project site](https://barrelorgandiscovery.github.io/aprintproject-rust/). The workflow is `.github/workflows/docs.yml`. It runs on a push to `main` that changes `docs/` or that workflow. Pages has to be set to GitHub Actions in the repository settings.

The names a script can call are registered in `crates/aprint-pipeline/src/script.rs`. A test in that crate fails when the English reference headings drift from those names, or when a translation drops one of those headings. The project skill `scripting-docs` is the checklist for keeping them together.
