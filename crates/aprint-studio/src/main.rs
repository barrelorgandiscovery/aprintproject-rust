#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(not(target_arch = "wasm32"))]
use clap::Parser;

fn main() -> ExitCode {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args = Args::parse();
        let language = match args.language.as_deref() {
            None => None,
            Some(code) => match aprint_studio::Language::from_code_str(code) {
                Some(language) => Some(language),
                None => {
                    eprintln!(
                        "--language expected one of {}",
                        aprint_studio::Language::CODES.join(", ")
                    );
                    return ExitCode::from(1);
                }
            },
        };
        if let Some(path) = args.file.as_ref().filter(|path| is_instrument_bundle(path)) {
            if !path.is_file() {
                eprintln!("Could not open {}: not a file", path.display());
                return ExitCode::from(1);
            }
            let editor = match aprint_studio::InstrumentEditor::open(path) {
                Ok(editor) => editor,
                Err(err) => {
                    eprintln!("{err}");
                    return ExitCode::from(1);
                }
            };
            if let Err(err) = aprint_studio::run_instrument_editor(editor, language) {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            return ExitCode::SUCCESS;
        }
        if args.new_instrument || args.instrument.is_some() {
            let editor = if let Some(path) = &args.instrument {
                if !path.is_file() {
                    eprintln!("Could not open instrument {}: not a file", path.display());
                    return ExitCode::from(1);
                }
                match aprint_studio::InstrumentEditor::open(path) {
                    Ok(editor) => editor,
                    Err(err) => {
                        eprintln!("{err}");
                        return ExitCode::from(1);
                    }
                }
            } else {
                aprint_studio::InstrumentEditor::blank()
            };
            if let Err(err) = aprint_studio::run_instrument_editor(editor, language) {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            return ExitCode::SUCCESS;
        }
        if let Some(path) = &args.file {
            if !path.is_file() {
                eprintln!("Could not open {}: not a file", path.display());
                return ExitCode::from(1);
            }
        }
        if let Some(path) = &args.repository {
            if !path.is_dir() {
                eprintln!(
                    "Could not open repository {}: not a directory",
                    path.display()
                );
                return ExitCode::from(1);
            }
        }
        let mut host = aprint_host::Host::new();
        aprint_app::load_extensions(&mut host);
        if args.mcp_stdio {
            if let Err(err) = aprint_studio::serve_stdio(host, args.repository, args.file, language)
            {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            return ExitCode::SUCCESS;
        }
        let (client, inbox) = aprint_host::agent_channel();
        let local = match aprint_app::start_local_mcp(client.clone()) {
            Ok(local) => local,
            Err(err) => {
                eprintln!("Could not start internal MCP: {err}");
                return ExitCode::from(1);
            }
        };
        let server = if args.mcp {
            match aprint_app::start_mcp(client.clone(), args.mcp_port) {
                Ok(server) => {
                    eprintln!(
                        "MCP listening on http://127.0.0.1:{}/mcp",
                        server.addr.port()
                    );
                    Some(server)
                }
                Err(err) => {
                    eprintln!("Could not start MCP: {err}");
                    return ExitCode::from(1);
                }
            }
        } else {
            None
        };
        let started = aprint_studio::run_with_agent(
            host,
            args.repository,
            args.file,
            language,
            aprint_studio::AgentLink {
                inbox,
                client,
                local: Some(local),
                server,
                port: args.mcp_port,
            },
        );
        if let Err(err) = started {
            eprintln!("{err}");
            return ExitCode::from(1);
        }
        ExitCode::SUCCESS
    }
    #[cfg(target_arch = "wasm32")]
    ExitCode::SUCCESS
}

/// Desktop studio window.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Parser)]
#[command(name = "aprint-studio", about = "APrint Studio")]
struct Args {
    /// Folder of `.instrumentbundle` files to open at startup.
    #[arg(long, value_name = "DIR")]
    repository: Option<PathBuf>,

    /// Interface language: `en`, `fr`, `nl`, or `de`. Overrides the saved language.
    #[arg(long, value_name = "CODE", value_parser = language_code)]
    language: Option<String>,

    /// Open this bundle in the instrument editor, without the book window.
    #[arg(long, value_name = "BUNDLE")]
    instrument: Option<PathBuf>,

    /// Open a new instrument in the instrument editor, without the book window.
    #[arg(long)]
    new_instrument: bool,

    /// Start the MCP server on loopback for this session, whatever the preferences say.
    #[arg(long)]
    mcp: bool,

    /// Serve MCP on standard input and output, without a window.
    #[arg(long, conflicts_with_all = ["mcp", "instrument", "new_instrument"])]
    mcp_stdio: bool,

    /// MCP port, for `--mcp` and for the server started by the preferences.
    #[arg(long, default_value_t = aprint_host::AGENT_PORT)]
    mcp_port: u16,

    /// File to open at startup. A file manager passes this path on double-click.
    /// A `.book` opens in the studio. An `.instrumentbundle` opens in the instrument editor.
    #[arg(
        value_name = "FILE",
        conflicts_with_all = ["instrument", "new_instrument"]
    )]
    file: Option<PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
fn is_instrument_bundle(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("instrumentbundle"))
}

#[cfg(not(target_arch = "wasm32"))]
fn language_code(raw: &str) -> Result<String, String> {
    if aprint_studio::Language::from_code_str(raw).is_some() {
        Ok(raw.to_string())
    } else {
        Err(format!(
            "expected one of {}",
            aprint_studio::Language::CODES.join(", ")
        ))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn repository_flag_sets_the_path() {
        let args = Args::try_parse_from(["aprint-studio", "--repository", "data/repository"])
            .expect("parse");
        assert_eq!(
            args.repository.as_deref(),
            Some(std::path::Path::new("data/repository"))
        );
    }

    #[test]
    fn repository_flag_is_optional() {
        let args = Args::try_parse_from(["aprint-studio"]).expect("parse");
        assert!(args.repository.is_none());
        assert!(args.language.is_none());
        assert!(args.instrument.is_none());
        assert!(args.file.is_none());
        assert!(!args.new_instrument);
        assert!(!args.mcp);
        assert_eq!(args.mcp_port, aprint_host::AGENT_PORT);
    }

    #[test]
    fn mcp_flag_is_off_until_asked() {
        let args = Args::try_parse_from(["aprint-studio"]).expect("parse");
        assert!(!args.mcp);
        let args =
            Args::try_parse_from(["aprint-studio", "--mcp", "--mcp-port", "9091"]).expect("parse");
        assert!(args.mcp);
        assert_eq!(args.mcp_port, 9091);
    }

    #[test]
    fn file_argument_keeps_the_path() {
        let args = Args::try_parse_from(["aprint-studio", "tunes/plain.book"]).expect("parse");
        assert_eq!(
            args.file.as_deref(),
            Some(std::path::Path::new("tunes/plain.book"))
        );
    }

    #[test]
    fn file_argument_can_follow_repository_and_language() {
        let args = Args::try_parse_from([
            "aprint-studio",
            "--repository",
            "data/repository",
            "--language",
            "nl",
            "tunes/plain.book",
        ])
        .expect("parse");
        assert_eq!(
            args.file.as_deref(),
            Some(std::path::Path::new("tunes/plain.book"))
        );
        assert!(args.repository.is_some());
        assert_eq!(args.language.as_deref(), Some("nl"));
    }

    #[test]
    fn file_argument_rejects_an_instrument_flag() {
        let Err(err) =
            Args::try_parse_from(["aprint-studio", "--new-instrument", "tunes/plain.book"])
        else {
            panic!("expected the file path to conflict with --new-instrument");
        };
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn language_flag_accepts_each_saved_code() {
        for code in aprint_studio::Language::CODES {
            let args = Args::try_parse_from(["aprint-studio", "--language", code]).expect("parse");
            assert_eq!(args.language.as_deref(), Some(code));
        }
    }

    #[test]
    fn language_flag_rejects_an_unknown_code() {
        let Err(err) = Args::try_parse_from(["aprint-studio", "--language", "es"]) else {
            panic!("expected the language code to be rejected");
        };
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
        assert!(err.to_string().contains("en"), "{err}");
    }

    #[test]
    fn language_flag_can_be_combined_with_a_repository() {
        let args = Args::try_parse_from([
            "aprint-studio",
            "--repository",
            "data/repository",
            "--language",
            "fr",
        ])
        .expect("parse");
        assert_eq!(args.language.as_deref(), Some("fr"));
        assert!(args.repository.is_some());
    }

    #[test]
    fn instrument_flag_opens_the_editor_without_the_book_window() {
        let args = Args::try_parse_from([
            "aprint-studio",
            "--instrument",
            "data/repository/52_limonaire_fournier_-226381177.instrumentbundle",
        ])
        .expect("parse");
        assert_eq!(
            args.instrument.as_deref(),
            Some(std::path::Path::new(
                "data/repository/52_limonaire_fournier_-226381177.instrumentbundle"
            ))
        );
        assert!(!args.new_instrument);
    }

    #[test]
    fn new_instrument_flag_is_standalone() {
        let args = Args::try_parse_from(["aprint-studio", "--new-instrument"]).expect("parse");
        assert!(args.new_instrument);
        assert!(args.instrument.is_none());
    }
}
