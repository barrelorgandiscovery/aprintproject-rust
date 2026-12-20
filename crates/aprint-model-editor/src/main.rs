use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = Args::parse();
    if let Some(code) = &args.language {
        if !matches!(code.as_str(), "en" | "fr" | "nl" | "de") {
            eprintln!("--language expected one of en, fr, nl, de");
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
    if let Some(path) = &args.model {
        if !path.is_file() {
            eprintln!("Could not open {}: not a file", path.display());
            return ExitCode::from(1);
        }
    }
    if let Err(err) =
        aprint_model_editor::run(args.repository, args.model, args.language.as_deref())
    {
        eprintln!("{err}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_flag_sets_the_path() {
        let args = Args::try_parse_from(["aprint-model-editor", "--repository", "data/repository"])
            .expect("parse");
        assert_eq!(
            args.repository.as_deref(),
            Some(std::path::Path::new("data/repository"))
        );
    }

    #[test]
    fn repository_flag_is_optional() {
        let args = Args::try_parse_from(["aprint-model-editor"]).expect("parse");
        assert!(args.repository.is_none());
        assert!(args.language.is_none());
        assert!(args.model.is_none());
    }

    #[test]
    fn model_argument_can_follow_repository_and_language() {
        let args = Args::try_parse_from([
            "aprint-model-editor",
            "--repository",
            "data/repository",
            "--language",
            "fr",
            "graph.model",
        ])
        .expect("parse");
        assert_eq!(
            args.model.as_deref(),
            Some(std::path::Path::new("graph.model"))
        );
        assert!(args.repository.is_some());
        assert_eq!(args.language.as_deref(), Some("fr"));
    }
}

/// Standalone model editor. It does not open a book window.
#[derive(Parser)]
#[command(name = "aprint-model-editor", about = "APrint model editor")]
struct Args {
    /// Folder of scales and instruments.
    #[arg(long, value_name = "DIR")]
    repository: Option<PathBuf>,

    /// Interface language: `en`, `fr`, `nl`, or `de`.
    #[arg(long, value_name = "CODE")]
    language: Option<String>,

    /// `.model` file to open.
    #[arg(value_name = "FILE")]
    model: Option<PathBuf>,
}
