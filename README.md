# APrint Studio

Desktop studio for barrel-organ books. This is a new implementation in modern language and toolchains.
This project is currently in alpha stage. Don't use it in production yet.



## Launch

Open the studio on the instrument bundles in `data/repository`:

```bash
cargo run --release -p aprint-studio -- --repository data/repository
```

`--repository` is a folder of `.instrumentbundle` files. The studio lists those instruments at startup. Without the flag, choose the folder from the File menu.

`--language` selects the interface language and overrides the saved one. The codes are `en`, `fr`, `nl`, and `de`. The studio remembers that choice for the next launch.

```bash
cargo run --release -p aprint-studio -- --repository data/repository --language fr
```

A path on the command line opens that file. A file manager can pass it on double-click. A `.book` opens in the studio. An `.instrumentbundle` opens in the instrument editor.

```bash
cargo run --release -p aprint-studio -- --repository data/repository tunes/plain.book
```
