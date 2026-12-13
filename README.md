# APrint Studio

Desktop studio for barrel-organ books.

## Launch

Open the studio on the instrument bundles in `data/repository`:

```bash
cargo run --release -p aprint-studio -- --repository data/repository
```

`--repository` is a folder of `.instrumentbundle` files. The studio lists those instruments at startup. Without the flag, choose the folder from the File menu.
