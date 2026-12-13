//! Play with the grey-threshold hole reader on a carton picture.
//!
//! The learned model is not loaded. Change the cutoff, the slot decision, the
//! polarity, and the minimum length, and the same picture is read again.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{anyhow, bail, Context, Result};
use aprint_kernel::{Hole, Scale};
use aprint_recognize::{
    density, density_line, hole_lines, load_book_file, load_scale, load_strip, preset_paths,
    read_holes, report, resolve_under, save_book, score_holes, track_lines, uniform_scale,
    us_per_px, ReadParams, Recognition, StripImage,
};
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "aprint-recognize",
    about = "Play with hole recognition on a carton image",
    after_help = "With a terminal, the program stays open so the knobs can be changed.\n\
A learned model file is not read yet; this player is the grey-threshold method.\n\n\
Examples:\n  \
aprint-recognize --preset numerisations\n  \
aprint-recognize carton.bookimage --gamme organ.gamme"
)]
struct Args {
    /// `.bookimage`, a folder of numbered tiles, or one JPEG or PNG.
    picture: Option<PathBuf>,
    /// Same path as the positional argument.
    #[arg(long)]
    image: Option<PathBuf>,
    /// Folder joined in front of a relative image, scale, or truth path.
    #[arg(long)]
    contributions: Option<PathBuf>,
    /// Scale file (`.gamme`). Without it, pass `--tracks`.
    #[arg(long)]
    gamme: Option<PathBuf>,
    /// Track count for a uniform scale, used when no `.gamme` is given.
    #[arg(long)]
    tracks: Option<u16>,
    /// Strip width in millimetres for the uniform scale.
    #[arg(long, default_value_t = 100.0)]
    width_mm: f64,
    /// Paper speed for the uniform scale, millimetres per second.
    #[arg(long, default_value_t = 100.0)]
    speed: f64,
    /// Grey cutoff from 0 to 255.
    #[arg(long, default_value_t = 127.0)]
    threshold: f64,
    /// Slot average, 0 to 255, above which the track is a hole.
    #[arg(long, default_value_t = 50.0)]
    decision: f64,
    /// `dark` holes on light paper, or `light` holes on dark paper.
    #[arg(long, default_value = "dark")]
    polarity: String,
    /// Drop holes shorter than this many millimetres.
    #[arg(long, default_value_t = 3.0)]
    min_mm: f64,
    /// Flip the scale's inverted-view flag on.
    #[arg(long)]
    invert: bool,
    /// Read only the first N tiles.
    #[arg(long)]
    tiles: Option<usize>,
    /// Book XML whose holes are the truth for the score.
    #[arg(long)]
    truth: Option<PathBuf>,
    /// Write the kept holes as a `.book` and exit when `--once` is set.
    #[arg(long)]
    save: Option<PathBuf>,
    /// Exit with status 1 when the F1 score is below this value.
    #[arg(long)]
    min_f1: Option<f64>,
    /// Print one result and exit.
    #[arg(long)]
    once: bool,
    /// Reserved for a saved model. This build plays the threshold method instead.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Open a known carton. `numerisations` is Les pantins from the 2021-04 set.
    #[arg(long)]
    preset: Option<String>,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("aprint-recognize: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let args = Args::parse();
    let launch = launch_paths(&args)?;
    if args.model.is_some() {
        eprintln!("aprint-recognize: a learned model is not loaded in this build. Playing the grey-threshold method.");
    }
    let image_path = resolve_under(launch.contributions.as_deref(), &launch.image);
    let strip = load_strip(&image_path, args.tiles)
        .with_context(|| format!("loading {}", image_path.display()))?;
    let truth_book = match &launch.truth {
        Some(path) => {
            let path = resolve_under(launch.contributions.as_deref(), path);
            Some(load_book_file(&path).with_context(|| format!("loading {}", path.display()))?)
        }
        None => None,
    };
    let scale = open_scale(&args, launch.contributions.as_deref(), truth_book.as_ref())?;
    let mut params = ReadParams {
        threshold: args.threshold,
        decision: args.decision,
        dark_holes: parse_polarity(&args.polarity)?,
        min_mm: args.min_mm,
    };
    if args.min_f1.is_some() && truth_book.is_none() {
        bail!("--min-f1 needs --truth");
    }
    let truth = truth_book.as_ref().map(|book| {
        book.holes()
            .into_iter()
            .map(|(_, hole)| hole)
            .collect::<Vec<_>>()
    });
    let mut recognition = read_holes(&strip, &scale, &params)?;
    print_view(&strip, &scale, &params, &recognition, truth.as_deref());

    if let Some(path) = &args.save {
        let written = write_holes(path, &scale, &image_path, &recognition.kept)?;
        println!(
            "saved {} holes to {}",
            recognition.kept.len(),
            written.display()
        );
    }

    let play = !args.once && io::stdin().is_terminal();
    if !play {
        return Ok(exit_code(
            args.min_f1,
            &scale,
            &recognition,
            truth.as_deref(),
        ));
    }

    println!();
    println!(
        "commands: threshold, decision, min, polarity, holes, tracks, save, score, help, quit"
    );
    let stdin = io::stdin();
    let mut line = String::new();
    loop {
        print!("recognize> ");
        io::stdout().flush()?;
        line.clear();
        if stdin.read_line(&mut line)? == 0 {
            println!();
            break;
        }
        match command(line.trim(), &mut params) {
            Action::Again => {
                recognition = read_holes(&strip, &scale, &params)?;
                print_view(&strip, &scale, &params, &recognition, truth.as_deref());
            }
            Action::Holes => println!("{}", hole_lines(&scale, &recognition.kept, 30)),
            Action::Tracks => println!("{}", track_lines(&scale, &recognition.kept)),
            Action::Save(path) => {
                match write_holes(Path::new(&path), &scale, &image_path, &recognition.kept) {
                    Ok(written) => println!("saved {}", written.display()),
                    Err(err) => eprintln!("{err:#}"),
                }
            }
            Action::Score => match truth.as_deref() {
                Some(truth) => {
                    let score = score_holes(&scale, &recognition.kept, truth);
                    println!("{}", report(&scale, &recognition, Some(&score)));
                }
                None => eprintln!("pass --truth some.book to score against known holes"),
            },
            Action::Help => println!(
                "threshold 0-255   decision 0-255   min millimetres\n\
                 polarity dark|light\n\
                 holes   tracks   save <file.book>   score   quit"
            ),
            Action::Quit => break,
            Action::Blank => {}
            Action::Unknown(message) => eprintln!("{message}"),
        }
    }
    Ok(exit_code(
        args.min_f1,
        &scale,
        &recognition,
        truth.as_deref(),
    ))
}

struct Launch {
    contributions: Option<PathBuf>,
    image: PathBuf,
    truth: Option<PathBuf>,
}

fn launch_paths(args: &Args) -> Result<Launch> {
    let mut contributions = args.contributions.clone();
    let mut image = match (&args.picture, &args.image) {
        (Some(path), None) | (None, Some(path)) => Some(path.clone()),
        (None, None) => None,
        (Some(_), Some(_)) => bail!("pass the picture path once"),
    };
    let mut truth = args.truth.clone();
    if let Some(name) = &args.preset {
        let preset = preset_paths(name)?;
        if contributions.is_none() {
            contributions = Some(preset.root);
        }
        if image.is_none() {
            image = Some(preset.image);
        }
        if truth.is_none() {
            truth = Some(preset.truth);
        }
    }
    let image =
        image.ok_or_else(|| anyhow!("pass a picture path, --image, or --preset numerisations"))?;
    Ok(Launch {
        contributions,
        image,
        truth,
    })
}

fn open_scale(
    args: &Args,
    contributions: Option<&Path>,
    truth: Option<&aprint_kernel::Book>,
) -> Result<Scale> {
    if let Some(path) = &args.gamme {
        let path = resolve_under(contributions, path);
        return load_scale(&path, args.invert);
    }
    if let Some(tracks) = args.tracks {
        return uniform_scale(tracks, args.width_mm, args.speed, args.invert);
    }
    if let Some(book) = truth {
        return apply_invert(book.scale().clone(), args.invert);
    }
    bail!("pass --gamme, --tracks, or --truth so the slots line up with the paper")
}

fn apply_invert(scale: Scale, invert: bool) -> Result<Scale> {
    if !invert {
        return Ok(scale);
    }
    scale
        .to_builder()
        .preferred_viewed_inverted(true)
        .build()
        .map_err(|err| anyhow!("{err}"))
}

fn print_view(
    strip: &StripImage,
    scale: &Scale,
    params: &ReadParams,
    recognition: &Recognition,
    truth: Option<&[Hole]>,
) {
    let score = truth.map(|truth| score_holes(scale, &recognition.kept, truth));
    println!(
        "{} tiles, {}×{} px, scale \"{}\", {} tracks",
        strip.tiles,
        strip.height,
        strip.width,
        scale.name(),
        scale.tracks().len()
    );
    println!(
        "threshold {:.0}  polarity {}  decision {:.0}  min {:.1} mm{}",
        params.threshold,
        params.polarity_name(),
        params.decision,
        params.min_mm,
        if scale.preferred_viewed_inverted() {
            "  inverted view"
        } else {
            ""
        }
    );
    println!("{}", report(scale, recognition, score.as_ref()));
    let counts = density(&recognition.kept, us_per_px(strip, scale), strip.width, 48);
    println!("{}", density_line(&counts));
}

fn write_holes(path: &Path, scale: &Scale, image: &Path, holes: &[Hole]) -> Result<PathBuf> {
    let path = if path.extension().is_some() {
        path.to_path_buf()
    } else {
        path.with_extension("book")
    };
    let title = image
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("recognized");
    save_book(&path, scale, title, holes)?;
    Ok(path)
}

fn exit_code(
    min_f1: Option<f64>,
    scale: &Scale,
    recognition: &Recognition,
    truth: Option<&[Hole]>,
) -> ExitCode {
    let Some(min_f1) = min_f1 else {
        return ExitCode::SUCCESS;
    };
    let Some(truth) = truth else {
        return ExitCode::from(2);
    };
    let score = score_holes(scale, &recognition.kept, truth);
    if score.f1 + f64::EPSILON < min_f1 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

enum Action {
    Again,
    Holes,
    Tracks,
    Save(String),
    Score,
    Help,
    Quit,
    Blank,
    Unknown(String),
}

fn command(line: &str, params: &mut ReadParams) -> Action {
    let line = line.trim();
    if line.is_empty() {
        return Action::Blank;
    }
    let mut parts = line.split_whitespace();
    let word = parts.next().unwrap_or("");
    let rest = parts.collect::<Vec<_>>().join(" ");
    match word {
        "threshold" | "t" => set_unit(&rest, 0.0, 255.0, "threshold", |value| {
            params.threshold = value;
        }),
        "decision" | "d" => set_unit(&rest, 0.0, 255.0, "decision", |value| {
            params.decision = value;
        }),
        "min" | "m" => set_unit(&rest, 0.0, 1_000.0, "min", |value| params.min_mm = value),
        "polarity" | "p" => match rest.as_str() {
            "dark" => {
                params.dark_holes = true;
                Action::Again
            }
            "light" => {
                params.dark_holes = false;
                Action::Again
            }
            "" => Action::Unknown("polarity dark or polarity light".into()),
            other => Action::Unknown(format!("unknown polarity {other}")),
        },
        "holes" => Action::Holes,
        "tracks" => Action::Tracks,
        "save" => {
            if rest.is_empty() {
                Action::Unknown("save <file.book>".into())
            } else {
                Action::Save(rest)
            }
        }
        "score" => Action::Score,
        "help" | "?" => Action::Help,
        "quit" | "q" | "exit" => Action::Quit,
        other => Action::Unknown(format!("unknown command {other}. Type help for the list.")),
    }
}

fn set_unit(text: &str, low: f64, high: f64, name: &str, apply: impl FnOnce(f64)) -> Action {
    if text.is_empty() {
        return Action::Unknown(format!("{name} <number>"));
    }
    match text.parse::<f64>() {
        Ok(value) if value.is_finite() && (low..=high).contains(&value) => {
            apply(value);
            Action::Again
        }
        Ok(_) => Action::Unknown(format!("{name} must be between {low} and {high}")),
        Err(_) => Action::Unknown(format!("{name} needs a number")),
    }
}

fn parse_polarity(text: &str) -> Result<bool> {
    match text {
        "dark" => Ok(true),
        "light" => Ok(false),
        other => bail!("polarity must be dark or light, not {other}"),
    }
}
