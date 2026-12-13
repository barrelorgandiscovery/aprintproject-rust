//! Command-line tool for checking, playing, and exporting books.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Context;
use aprint_host::Host;
use aprint_kernel::{Book, Instrument, Issue};
use clap::{Parser, Subcommand};

/// Runs one `aprint` invocation.
///
/// `args` are the arguments after the program name, for example
/// `["check", "tune.book"]`.
pub fn run(args: &[String]) -> ExitCode {
    match dispatch(args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{err:#}");
            ExitCode::from(1)
        }
    }
}

/// Kernel checker. Reports `HoleTooSmall` when a hole is shorter than the
/// scale minimum.
pub fn check_book(book: &Book) -> Vec<Issue> {
    aprint_kernel::check(book)
}

#[derive(Parser)]
#[command(
    name = "aprint",
    version,
    about = "Check, play, and export APrint books",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read a book and print each checker issue.
    Check { file: PathBuf },
    /// Render a book to a WAV file.
    ExportWav {
        file: PathBuf,
        out: PathBuf,
        /// SoundFont used for rendering.
        #[arg(long, value_name = "PATH")]
        sf2: Option<PathBuf>,
    },
    /// Write a book as a standard MIDI file.
    ExportMidi { file: PathBuf, out: PathBuf },
    /// Play a book through the audio device.
    Play {
        file: PathBuf,
        /// SoundFont file. Overrides the library instrument's soundfont.
        #[arg(long, value_name = "PATH")]
        sf2: Option<PathBuf>,
        /// Personal folder of scales and instruments.
        #[arg(long, value_name = "DIR")]
        folder: Option<PathBuf>,
        /// Instrument name inside `--folder`.
        #[arg(long, value_name = "NAME")]
        instrument: Option<String>,
    },
    /// Print registered extension ids.
    Extensions,
}

fn dispatch(args: &[String]) -> anyhow::Result<ExitCode> {
    let argv = std::iter::once(String::from("aprint")).chain(args.iter().cloned());
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(err) => {
            let _ = err.print();
            return Ok(ExitCode::from(err.exit_code() as u8));
        }
    };
    match cli.command {
        Command::Check { file } => cmd_check(&file),
        Command::ExportWav { file, out, sf2 } => cmd_export_wav(&file, &out, sf2.as_deref()),
        Command::ExportMidi { file, out } => cmd_export_midi(&file, &out),
        Command::Play {
            file,
            sf2,
            folder,
            instrument,
        } => cmd_play(
            &file,
            sf2.as_deref(),
            folder.as_deref(),
            instrument.as_deref(),
        ),
        Command::Extensions => {
            println!("{}", extension_listing());
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn cmd_check(file: &Path) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let issues = check_book(&book);
    if issues.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", format_issues(&issues));
    Ok(ExitCode::from(1))
}

fn cmd_export_wav(file: &Path, out: &Path, sf2: Option<&Path>) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let soundfont = read_optional_file(sf2)?;
    let bytes = aprint_playback::render_wav(&book, soundfont.as_deref())
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    std::fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_export_midi(file: &Path, out: &Path) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let bytes = aprint_formats::export_midi(&book).map_err(|err| anyhow::anyhow!("{err}"))?;
    std::fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_play(
    file: &Path,
    sf2: Option<&Path>,
    folder: Option<&Path>,
    instrument: Option<&str>,
) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let mut host = Host::new();
    host.open_book(book, Some(file.to_path_buf()));
    let soundfont = resolve_soundfont(sf2, folder, instrument, &mut host)?;
    let book = host.active_book().expect("the book was just opened");
    play_loaded(book, soundfont.as_deref())
}

fn resolve_soundfont(
    sf2: Option<&Path>,
    folder: Option<&Path>,
    instrument: Option<&str>,
    host: &mut Host,
) -> anyhow::Result<Option<Vec<u8>>> {
    let library_bytes = match (folder, instrument) {
        (Some(folder), Some(name)) => {
            let (instrument, bytes) = load_folder_instrument(folder, name)?;
            host.set_instrument(Some(instrument));
            bytes
        }
        (None, None) => None,
        (Some(_), None) => anyhow::bail!("--instrument is required with --folder"),
        (None, Some(_)) => anyhow::bail!("--folder is required with --instrument"),
    };
    if let Some(path) = sf2 {
        return read_optional_file(Some(path));
    }
    Ok(library_bytes)
}

fn load_folder_instrument(
    folder: &Path,
    name: &str,
) -> anyhow::Result<(Instrument, Option<Vec<u8>>)> {
    let library = aprint_repository::Library::open(folder)
        .map_err(|err| anyhow::anyhow!("opening {}: {err}", folder.display()))?;
    let installed = library
        .instruments()
        .map_err(|err| anyhow::anyhow!("{err}"))?
        .into_iter()
        .find(|item| item.instrument.name == name)
        .ok_or_else(|| anyhow::anyhow!("no instrument named {name}"))?;
    let bytes = library
        .read_soundfont(&installed)
        .map_err(|err| anyhow::anyhow!("reading soundfont for {name}: {err}"))?;
    Ok((installed.instrument, bytes))
}

fn read_book(path: &Path) -> anyhow::Result<Book> {
    let xml =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    aprint_formats::read_book(&xml)
        .map_err(|err| anyhow::anyhow!("parsing {}: {err}", path.display()))
}

fn read_optional_file(path: Option<&Path>) -> anyhow::Result<Option<Vec<u8>>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(Some(bytes))
}

pub(crate) fn format_issues(issues: &[Issue]) -> String {
    issues.iter().map(issue_line).collect::<Vec<_>>().join("\n")
}

fn issue_line(issue: &Issue) -> String {
    let kind = match &issue.kind {
        aprint_kernel::IssueKind::HoleTooSmall => "HoleTooSmall",
        aprint_kernel::IssueKind::InterleaveTooShort => "InterleaveTooShort",
        aprint_kernel::IssueKind::OverlappingHole => "OverlappingHole",
    };
    let ids = issue
        .holes
        .iter()
        .map(|id| id.0.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    if ids.is_empty() {
        kind.to_string()
    } else {
        format!("{kind} {ids}")
    }
}

pub(crate) fn extension_listing() -> String {
    let host = Host::new();
    let ids = host.extension_ids();
    if ids.is_empty() {
        "(none)".to_string()
    } else {
        ids.join("\n")
    }
}

fn play_loaded(book: &Book, soundfont: Option<&[u8]>) -> anyhow::Result<ExitCode> {
    use aprint_playback::AudioPlayer;

    let mut player = AudioPlayer::new();
    if let Err(err) = player.play(book, soundfont, aprint_kernel::TimeUs(0)) {
        eprintln!("{err}");
        return Ok(ExitCode::from(1));
    }
    let end = book.length_us().0;
    let mut previous: Option<i64> = None;
    loop {
        let pos = player.position().0;
        println!("{pos}");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        if pos >= end || previous == Some(pos) {
            break;
        }
        previous = Some(pos);
        std::thread::sleep(Duration::from_secs(1));
    }
    player.stop();
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_command_prints_none_when_empty() {
        assert_eq!(extension_listing(), "(none)");
        let code = run(&[String::from("extensions")]);
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn issue_line_prints_kind_and_hole_ids() {
        let issue = aprint_kernel::Issue {
            kind: aprint_kernel::IssueKind::HoleTooSmall,
            holes: vec![aprint_kernel::HoleId(7), aprint_kernel::HoleId(8)],
        };
        assert_eq!(issue_line(&issue), "HoleTooSmall 7 8");
    }
}
