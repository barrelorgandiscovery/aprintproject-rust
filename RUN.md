

cargo run --bin aprint-studio --release -- --repository data/repository/
cargo run --bin aprint-studio --release -- --mcp --repository data/repository --language fr
cargo run --bin aprint-studio --release -- --mcp-stdio --repository data/repository



cargo run --release -p aprint-model-editor -- --repository data/repository

cargo run --release -p aprint-model-editor --example measure_paint -- --repository data/repository

