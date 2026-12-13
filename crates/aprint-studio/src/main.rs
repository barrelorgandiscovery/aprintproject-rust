#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(not(target_arch = "wasm32"))]
use clap::Parser;

fn main() -> ExitCode {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args = Args::parse();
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
            if let Err(err) = aprint_studio::run_instrument_editor(editor) {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
            return ExitCode::SUCCESS;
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
        if let Err(err) = aprint_studio::run(host, args.repository) {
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

    /// Open this bundle in the instrument editor, without the book window.
    #[arg(long, value_name = "BUNDLE")]
    instrument: Option<PathBuf>,

    /// Open a new instrument in the instrument editor, without the book window.
    #[arg(long)]
    new_instrument: bool,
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
        assert!(args.instrument.is_none());
        assert!(!args.new_instrument);
    }

    #[test]
    fn instrument_flag_opens_the_editor_without_the_book_window() {
        let args = Args::try_parse_from([
            "aprint-studio",
            "--instrument",
            "data/repository/ariston_24_touches_-233902281.instrumentbundle",
        ])
        .expect("parse");
        assert_eq!(
            args.instrument.as_deref(),
            Some(std::path::Path::new(
                "data/repository/ariston_24_touches_-233902281.instrumentbundle"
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
