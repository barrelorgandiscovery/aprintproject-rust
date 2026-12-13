# APrint scripting guide

This folder is an [mdBook](https://rust-lang.github.io/mdBook/). The site has search. The pages are the reference and the tutorial for Lua in the model editor and for book transformations.

```bash
cargo install mdbook
mdbook serve docs/scripting
```

Open the address mdBook prints. The search box is in the title bar.

`mdbook build docs/scripting` writes the site to `docs/scripting/book/`. That directory is build output.

GitHub Actions publishes this book, under a short home page, to [the project site](https://barrelorgandiscovery.github.io/aprintproject-rust/). The workflow is `.github/workflows/docs.yml`. It runs on a push to `main` that changes `docs/` or that workflow. Pages has to be set to GitHub Actions in the repository settings.

The names a script can call are registered in `crates/aprint-pipeline/src/script.rs`. A test in that crate fails when the reference headings drift from those names. The project skill `scripting-docs` is the checklist for keeping the two together.
