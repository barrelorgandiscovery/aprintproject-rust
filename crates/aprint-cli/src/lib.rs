//! Command-line tool for checking, playing, and exporting books.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Context;
use aprint_host::Host;
use aprint_kernel::{Book, Instrument, Issue};
use clap::{Parser, Subcommand};

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum PaperArg {
    #[value(name = "a4")]
    A4,
    #[value(name = "a3")]
    A3,
    #[value(name = "letter")]
    Letter,
}

impl From<PaperArg> for aprint_print::Paper {
    fn from(paper: PaperArg) -> Self {
        match paper {
            PaperArg::A4 => Self::A4,
            PaperArg::A3 => Self::A3,
            PaperArg::Letter => Self::Letter,
        }
    }
}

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
    ///
    /// Stereo, 16-bit, 44,100 Hz, until the last hole. `--sf2` is a SoundFont 2
    /// file. Without it, notes are tones and percussion is the General MIDI drum kit.
    ExportWav {
        /// Book to read.
        file: PathBuf,
        /// WAV file to write.
        out: PathBuf,
        /// SoundFont 2 file. Without it, notes are tones and percussion is the General MIDI drum kit.
        #[arg(long, value_name = "PATH")]
        sf2: Option<PathBuf>,
    },
    /// Render a book to an Ogg Vorbis file.
    ///
    /// The same performance as `export-wav`, encoded as Vorbis at about 128 kbps.
    /// `--sf2` is a SoundFont 2 file. Without it, notes are tones and percussion
    /// is the General MIDI drum kit.
    ExportOgg {
        /// Book to read.
        file: PathBuf,
        /// Ogg file to write.
        out: PathBuf,
        /// SoundFont 2 file. Without it, notes are tones and percussion is the General MIDI drum kit.
        #[arg(long, value_name = "PATH")]
        sf2: Option<PathBuf>,
    },
    /// Render a scrolling movie of a book.
    ///
    /// A `.mp4` is AV1 video and Opus audio. A `.mov` is JPEG frames and 16-bit
    /// stereo PCM. Both run at 25 frames per second, from the start through the
    /// book length plus 3 seconds. The sound is the same as `export-wav`.
    /// Silence fills a shorter sound, and a longer sound holds the last frame.
    /// The picture defaults to 600 by 400 pixels. Each side is from 16 to 4096.
    /// An MP4 needs an even width and height. Holes and the playhead are always
    /// drawn. The time ruler, track lines, and markers start on.
    ExportMovie {
        /// Book to read.
        file: PathBuf,
        /// Movie file to write.
        out: PathBuf,
        /// SoundFont 2 file. Without it, notes are tones and percussion is the General MIDI drum kit.
        #[arg(long, value_name = "PATH")]
        sf2: Option<PathBuf>,
        /// Picture width in pixels, from 16 to 4096.
        #[arg(long, default_value_t = aprint_video::DEFAULT_WIDTH)]
        width: u32,
        /// Picture height in pixels, from 16 to 4096.
        #[arg(long, default_value_t = aprint_video::DEFAULT_HEIGHT)]
        height: u32,
        /// Leave the time ruler out.
        #[arg(long)]
        no_ruler: bool,
        /// Leave the track lines out.
        #[arg(long)]
        no_track_lines: bool,
        /// Leave the markers out.
        #[arg(long)]
        no_markers: bool,
        /// Draw pipe-stop colors.
        #[arg(long)]
        pipe_stops: bool,
        /// Draw a line at each time signature.
        #[arg(long)]
        barlines: bool,
        /// Draw tempo marks.
        #[arg(long)]
        tempo: bool,
        /// Draw register holes in their own colors.
        #[arg(long)]
        registration: bool,
        /// Outline holes the checker reports.
        #[arg(long)]
        errors: bool,
    },
    /// Write the printed book as a PDF.
    ///
    /// One page is one slice of the strip, at 100%: 1 mm on the page is 1 mm
    /// of carton, so the sheet can be punched. A carton wider than the page
    /// stops the command, which names a taller page that still fits at 100%.
    /// Time runs from right to left when the scale moves
    /// the book that way. Each page continues where the previous page
    /// stopped. The default page is A4 portrait.
    ExportPdf {
        /// Book to read.
        file: PathBuf,
        /// PDF file to write.
        out: PathBuf,
        /// Paper size: a4, a3, or letter.
        #[arg(long, value_enum, default_value = "a4")]
        paper: PaperArg,
        /// Turn the page so the long edge is the width.
        #[arg(long)]
        landscape: bool,
    },
    /// Write a scale drawing as a PDF.
    ///
    /// One page holds the scale at 100%: 1 mm on the page is 1 mm of the
    /// paper. A drawing larger than the page stops the command, which names a
    /// page that still fits at 100%. The default page is A4 portrait.
    ExportScalePdf {
        /// Scale file to read. A `.gamme`.
        file: PathBuf,
        /// PDF file to write.
        out: PathBuf,
        /// Paper size: a4, a3, or letter.
        #[arg(long, value_enum, default_value = "a4")]
        paper: PaperArg,
        /// Turn the page so the long edge is the width.
        #[arg(long)]
        landscape: bool,
    },
    /// Write a book as a standard MIDI file.
    ///
    /// One track of the holes. A SoundFont is not used.
    ExportMidi {
        /// Book to read.
        file: PathBuf,
        /// MIDI file to write.
        out: PathBuf,
    },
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
        Command::ExportOgg { file, out, sf2 } => cmd_export_ogg(&file, &out, sf2.as_deref()),
        Command::ExportMovie {
            file,
            out,
            sf2,
            width,
            height,
            no_ruler,
            no_track_lines,
            no_markers,
            pipe_stops,
            barlines,
            tempo,
            registration,
            errors,
        } => cmd_export_movie(
            &file,
            &out,
            sf2.as_deref(),
            aprint_video::MovieOptions {
                width,
                height,
                layers: aprint_video::MovieLayers {
                    ruler: !no_ruler,
                    track_lines: !no_track_lines,
                    pipe_stops,
                    markers: !no_markers,
                    barlines,
                    tempo,
                    registration,
                    errors,
                },
            },
        ),
        Command::ExportPdf {
            file,
            out,
            paper,
            landscape,
        } => cmd_export_pdf(&file, &out, paper, landscape),
        Command::ExportScalePdf {
            file,
            out,
            paper,
            landscape,
        } => cmd_export_scale_pdf(&file, &out, paper, landscape),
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

fn cmd_export_ogg(file: &Path, out: &Path, sf2: Option<&Path>) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let soundfont = read_optional_file(sf2)?;
    let bytes = aprint_playback::render_ogg(&book, soundfont.as_deref())
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    std::fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_export_movie(
    file: &Path,
    out: &Path,
    sf2: Option<&Path>,
    options: aprint_video::MovieOptions,
) -> anyhow::Result<ExitCode> {
    let extension = out
        .extension()
        .and_then(|ext| ext.to_str())
        .and_then(aprint_video::MovieFile::from_extension)
        .context("export-movie writes a .mov or a .mp4")?;
    let book = read_book(file)?;
    let soundfont = read_optional_file(sf2)?;
    let pcm = aprint_playback::render_pcm(&book, soundfont.as_deref())
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    let bytes = aprint_video::export_for(
        &book,
        &pcm,
        aprint_playback::SAMPLE_RATE,
        &options,
        extension,
    )
    .map_err(|err| anyhow::anyhow!("{err}"))?;
    std::fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_export_pdf(
    file: &Path,
    out: &Path,
    paper: PaperArg,
    landscape: bool,
) -> anyhow::Result<ExitCode> {
    let book = read_book(file)?;
    let options = aprint_print::PrintOptions {
        paper: paper.into(),
        orientation: if landscape {
            aprint_print::Orientation::Landscape
        } else {
            aprint_print::Orientation::Portrait
        },
        copy: aprint_print::PrintCopy::default(),
    };
    let bytes =
        aprint_print::export_pdf(&book, &options).map_err(|err| anyhow::anyhow!("{err}"))?;
    std::fs::write(out, bytes).with_context(|| format!("writing {}", out.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn cmd_export_scale_pdf(
    file: &Path,
    out: &Path,
    paper: PaperArg,
    landscape: bool,
) -> anyhow::Result<ExitCode> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let scale = aprint_formats::read_gamme(&text)
        .with_context(|| format!("reading scale {}", file.display()))?;
    let options = aprint_print::ScalePrintOptions {
        paper: paper.into(),
        orientation: if landscape {
            aprint_print::Orientation::Landscape
        } else {
            aprint_print::Orientation::Portrait
        },
        copy: aprint_print::ScalePrintCopy::default(),
    };
    let bytes =
        aprint_print::export_scale_pdf(&scale, &options).map_err(|err| anyhow::anyhow!("{err}"))?;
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
    let end = aprint_playback::performance_end(book).0;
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
    fn export_ogg_and_movie_write_files() {
        let scale = aprint_kernel::ScaleBuilder::new("cli")
            .width(aprint_kernel::Mm(30.0))
            .first_track_axis(aprint_kernel::Mm(8.0))
            .track_width(aprint_kernel::Mm(3.0))
            .intertrack(aprint_kernel::Mm(5.0))
            .speed_mm_s(40.0)
            .tracks(vec![aprint_kernel::TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale");
        let mut book = aprint_kernel::Book::new(scale, "cli");
        book.add_hole(aprint_kernel::Hole {
            track: aprint_kernel::TrackIndex(0),
            start: aprint_kernel::TimeUs(0),
            length: aprint_kernel::TimeUs(200_000),
        })
        .expect("hole");
        let dir = std::env::temp_dir().join(format!("aprint-cli-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let book_path = dir.join("tune.book");
        std::fs::write(&book_path, aprint_formats::write_book(&book).expect("xml"))
            .expect("write book");
        let ogg = dir.join("tune.ogg");
        let mov = dir.join("tune.mov");
        let pdf = dir.join("tune.pdf");
        let book_arg = book_path.display().to_string();
        assert_eq!(
            run(&[
                "export-ogg".into(),
                book_arg.clone(),
                ogg.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert_eq!(&std::fs::read(&ogg).expect("ogg")[..4], b"OggS");
        assert_eq!(
            run(&[
                "export-pdf".into(),
                book_arg.clone(),
                pdf.display().to_string(),
                "--paper".into(),
                "a4".into(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(std::fs::read(&pdf).expect("pdf").starts_with(b"%PDF"));
        let gamme = dir.join("scale.gamme");
        std::fs::write(
            &gamme,
            aprint_formats::write_gamme(book.scale()).expect("gamme"),
        )
        .expect("write gamme");
        let scale_pdf = dir.join("scale.pdf");
        assert_eq!(
            run(&[
                "export-scale-pdf".into(),
                gamme.display().to_string(),
                scale_pdf.display().to_string(),
            ]),
            ExitCode::SUCCESS
        );
        assert!(std::fs::read(&scale_pdf)
            .expect("scale pdf")
            .starts_with(b"%PDF"));
        assert_eq!(
            run(&[
                "export-movie".into(),
                book_arg,
                mov.display().to_string(),
                "--width".into(),
                "32".into(),
                "--height".into(),
                "24".into(),
                "--no-ruler".into(),
            ]),
            ExitCode::SUCCESS
        );
        let movie = std::fs::read(&mov).expect("mov");
        assert!(movie.windows(4).any(|window| window == b"qt  "));
        assert!(movie.windows(4).any(|window| window == b"jpeg"));
        let mp4 = dir.join("tune.mp4");
        assert_eq!(
            run(&[
                "export-movie".into(),
                book_path.display().to_string(),
                mp4.display().to_string(),
                "--width".into(),
                "32".into(),
                "--height".into(),
                "24".into(),
                "--no-ruler".into(),
            ]),
            ExitCode::SUCCESS
        );
        let compressed = std::fs::read(&mp4).expect("mp4");
        assert!(compressed.windows(4).any(|window| window == b"av01"));
        assert!(compressed.windows(4).any(|window| window == b"Opus"));
        assert_eq!(
            run(&[
                "export-movie".into(),
                book_path.display().to_string(),
                dir.join("tune.txt").display().to_string(),
            ]),
            ExitCode::from(1)
        );
        let _ = std::fs::remove_dir_all(&dir);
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
