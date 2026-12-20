//! Recognition trainer window.
//!
//! `aprint-recognize-gui --preset numerisations` opens Les pantins.

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(not(target_arch = "wasm32"))]
use clap::Parser;

fn main() -> ExitCode {
    #[cfg(target_arch = "wasm32")]
    {
        ExitCode::SUCCESS
    }
    #[cfg(not(target_arch = "wasm32"))]
    native()
}

#[cfg(not(target_arch = "wasm32"))]
fn native() -> ExitCode {
    let args = Args::parse();
    if args.tiles == Some(0) {
        eprintln!("aprint-recognize-gui: --tiles must be at least 1");
        return ExitCode::from(2);
    }
    let language = match args.language.as_deref() {
        None => None,
        Some(code) => match aprint_studio::Language::from_code_str(code) {
            Some(language) => Some(language),
            None => {
                eprintln!(
                    "--language expected one of {}",
                    aprint_studio::Language::CODES.join(", ")
                );
                return ExitCode::from(2);
            }
        },
    };
    let test_cartons = args.test_cartons || args.preset.is_some();
    let launch = aprint_studio::RecognitionLaunch {
        picture: args.picture,
        image: args.image,
        contributions: args.contributions,
        gamme: args.gamme,
        tracks: args.tracks,
        width_mm: args.width_mm,
        speed: args.speed,
        invert: args.invert,
        tiles: args.tiles,
        truth: args.truth,
        preset: args.preset,
        repository: args.repository,
        test_cartons,
    };
    if let Err(err) = aprint_studio::run_recognition(launch, language) {
        eprintln!("aprint-recognize-gui: {err}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Parser)]
#[command(
    name = "aprint-recognize-gui",
    about = "Paint hole and paper labels, train a pixel model, and score the holes",
    after_help = "Examples:\n  \
aprint-recognize-gui\n  \
aprint-recognize-gui carton.bookimage --gamme organ.gamme\n  \
aprint-recognize-gui --preset numerisations\n  \
aprint-recognize-gui --preset numerisations --tiles 4"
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
    /// Scale file (`.gamme`). Without it, the truth book supplies the scale.
    #[arg(long)]
    gamme: Option<PathBuf>,
    /// Track count for a uniform scale, used when no `.gamme` and no truth book are given.
    #[arg(long)]
    tracks: Option<u16>,
    /// Strip width in millimetres for the uniform scale.
    #[arg(long, default_value_t = 100.0)]
    width_mm: f64,
    /// Paper speed for the uniform scale, millimetres per second.
    #[arg(long, default_value_t = 100.0)]
    speed: f64,
    /// Flip the scale's inverted-view flag on.
    #[arg(long)]
    invert: bool,
    /// Load only the first N tiles. Omit it to load the whole book image.
    #[arg(long)]
    tiles: Option<usize>,
    /// Book XML whose holes are the truth for the score.
    #[arg(long)]
    truth: Option<PathBuf>,
    /// Open a known carton. `numerisations` is Les pantins from the 2021-04 set.
    #[arg(long)]
    preset: Option<String>,
    /// Folder of `.instrumentbundle` and `.gamme` files. The scale list is filled from it.
    #[arg(long)]
    repository: Option<PathBuf>,
    /// Show the 2021-04 carton list and Score all cartons. Off unless a test asks for it.
    #[arg(long)]
    test_cartons: bool,
    /// Interface language: en, fr, nl, or de. Saved for the next launch.
    #[arg(long)]
    language: Option<String>,
}
