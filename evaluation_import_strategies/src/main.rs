//! Evaluate MIDI import strategies on the 52 Limonaire Fournier scale.
//!
//! Each public MIDI file is placed with the same engine as File → Import MIDI:
//! transposition, optional octave folding, optional doubling. Similarity keeps
//! notes and rhythm of the source after those adjustments.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::PathBuf;

use aprint_formats::{
    bass_group_name, double_targets, fit_midi, import_midi_with, rank_transpositions, read_book,
    scale_coverage, scan_midi, write_book, MidiFit, MidiImportOptions, MidiNote, MissKind, NotePlace,
};
use aprint_kernel::{midi_label, Constraint, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};
use aprint_repository::read_bundle_bytes;

const STUDIO_SPAN: i32 = 24;
const SEARCH_SPAN: i32 = 24;
const NEAR_TIE: f64 = 0.004;

struct PieceMeta {
    file: &'static str,
    title: &'static str,
    family: &'static str,
}

const PIECES: &[PieceMeta] = &[
    PieceMeta {
        file: "bach-wtk1-prelude1-c-major.mid",
        title: "Bach, Prelude I BWV 846",
        family: "clavier, do majeur",
    },
    PieceMeta {
        file: "bach-invention-01-c-major.mid",
        title: "Bach, Invention 1 BWV 772",
        family: "clavier, deux voix",
    },
    PieceMeta {
        file: "bach-wtk1-prelude2-c-minor.mid",
        title: "Bach, Prelude II BWV 847",
        family: "clavier, do mineur",
    },
    PieceMeta {
        file: "bach-minuet-g-major.mid",
        title: "Bach, Menuet en sol BWV Anh. 114",
        family: "clavier, piece courte",
    },
    PieceMeta {
        file: "bach-ich-ruf-zu-dir-bwv639.mid",
        title: "Bach, Ich ruf zu dir BWV 639",
        family: "orgue, choral",
    },
    PieceMeta {
        file: "beethoven-fur-elise.mid",
        title: "Beethoven, Fur Elise WoO 59",
        family: "piano, la mineur",
    },
    PieceMeta {
        file: "beethoven-ode-to-joy.mid",
        title: "Beethoven, Ode to Joy",
        family: "choeur SATB",
    },
    PieceMeta {
        file: "mozart-alla-turca.mid",
        title: "Mozart, Alla Turca KV 331",
        family: "piano, la mineur",
    },
    PieceMeta {
        file: "mozart-eine-kleine-nachtmusik-1.mid",
        title: "Mozart, Eine kleine Nachtmusik I",
        family: "quatuor a cordes",
    },
    PieceMeta {
        file: "chopin-prelude-op28-7.mid",
        title: "Chopin, Prelude Op. 28 No. 7",
        family: "piano, piece courte",
    },
    PieceMeta {
        file: "chopin-nocturne-op9-2.mid",
        title: "Chopin, Nocturne Op. 9 No. 2",
        family: "piano, orne",
    },
    PieceMeta {
        file: "satie-gymnopedie-1.mid",
        title: "Satie, Gymnopedie No. 1",
        family: "piano, lent",
    },
    PieceMeta {
        file: "debussy-clair-de-lune.mid",
        title: "Debussy, Clair de lune",
        family: "piano, large et chromatique",
    },
    PieceMeta {
        file: "joplin-maple-leaf-rag.mid",
        title: "Joplin, Maple Leaf Rag",
        family: "piano, ragtime",
    },
    PieceMeta {
        file: "pachelbel-canon-d.mid",
        title: "Pachelbel, Canon in D",
        family: "cordes, canon",
    },
    PieceMeta {
        file: "traditional-greensleeves.mid",
        title: "Traditional, Greensleeves",
        family: "melodie accompagnee",
    },
    PieceMeta {
        file: "controle-52-limonaire-example.mid",
        title: "Controle, 52-limonaire-example",
        family: "temoin machine",
    },
];

#[derive(Clone)]
struct StrategyScore {
    name: String,
    semitones: i32,
    fold_octaves: bool,
    matched: usize,
    unmatched: usize,
    holes: usize,
    exact: usize,
    folded: usize,
    bass_notes: usize,
    bass_on_bass: usize,
    note_similarity: f64,
    contour_similarity: f64,
    rhythm_similarity: f64,
    combined: f64,
    onset_keep: f64,
    duration_keep: f64,
    miss_out_of_range: usize,
    miss_not_on_scale: usize,
    miss_percussion: usize,
    miss_outside_midi: usize,
}

struct PieceResult {
    file: String,
    title: String,
    family: String,
    notes: usize,
    percussion: usize,
    channels: usize,
    lowest: Option<u8>,
    highest: Option<u8>,
    duration_s: f64,
    key_signature: Option<(i8, bool)>,
    identity: StrategyScore,
    fold_identity: StrategyScore,
    studio_rank: StrategyScore,
    best_plain: StrategyScore,
    best_fold: StrategyScore,
    best: StrategyScore,
    studio_agrees: bool,
    transpose_gain: f64,
    fold_gain: f64,
    smallest_plain_99: Option<i32>,
    curve: Vec<(i32, f64, f64, usize, usize)>,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root = evaluation_root()?;
    let repo = root
        .parent()
        .ok_or_else(|| "evaluation folder has no parent".to_string())?;
    let bundle = repo.join("data/repository/52_limonaire_fournier_-226381177.instrumentbundle");
    let bytes = fs::read(&bundle).map_err(|err| format!("{}: {err}", bundle.display()))?;
    let installed = read_bundle_bytes(
        bundle
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("52_limonaire.instrumentbundle"),
        &bytes,
    )
    .map_err(|err| err.to_string())?;
    let instrument_name = installed.instrument.name.clone();
    let scale = installed.instrument.scale;
    let midi_dir = root.join("midi");
    let results_dir = root.join("results");
    fs::create_dir_all(&results_dir).map_err(|err| err.to_string())?;

    let mut pieces = Vec::new();
    for meta in PIECES {
        let path = midi_dir.join(meta.file);
        let data = fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        let scan = scan_midi(&data).map_err(|err| format!("{}: {err}", path.display()))?;
        pieces.push(evaluate_piece(meta, &scan.notes, scan.percussion_notes, scan.channels.len(), scan.key_signature, &scale));
        println!("evaluated {}", meta.file);
    }
    pieces.sort_by(|a, b| {
        b.best
            .combined
            .partial_cmp(&a.best.combined)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.best.semitones.abs().cmp(&b.best.semitones.abs()))
            .then(a.title.cmp(&b.title))
    });

    let json = render_json(&scale, &pieces);
    let markdown = render_markdown(&scale, &pieces);
    fs::write(results_dir.join("report.json"), json).map_err(|err| err.to_string())?;
    fs::write(results_dir.join("report.md"), markdown).map_err(|err| err.to_string())?;
    println!("wrote {}", results_dir.join("report.md").display());
    write_books(&root, &midi_dir, &scale, &instrument_name, &pieces)?;
    Ok(())
}

fn write_books(
    root: &PathBuf,
    midi_dir: &PathBuf,
    scale: &Scale,
    instrument_name: &str,
    pieces: &[PieceResult],
) -> Result<(), String> {
    let best_dir = root.join("books/best");
    let contour_dir = root.join("books/contour");
    fs::create_dir_all(&best_dir).map_err(|err| err.to_string())?;
    fs::create_dir_all(&contour_dir).map_err(|err| err.to_string())?;
    let mut index = String::from("# Cartons 52 Limonaire\n\n");
    index.push_str("Chaque MIDI du corpus est importe avec le moteur APrint.\n\n");
    index.push_str("- `best/` : meilleure similarite, repli compris.\n");
    index.push_str("- `contour/` : meilleure transposition sans repli, pour garder les intervalles.\n");
    index.push_str("- Au debut de chaque carton : TROMBONE, VIOLONS, CLARINETTE et FLUTE, puis la musique.\n\n");
    index.push_str("| Piece | Best | Contour |\n|---|---|---|\n");

    let mut ordered: Vec<&PieceResult> = pieces.iter().collect();
    ordered.sort_by(|a, b| a.file.cmp(&b.file));
    for piece in ordered {
        let midi_path = midi_dir.join(&piece.file);
        let data = fs::read(&midi_path).map_err(|err| format!("{}: {err}", midi_path.display()))?;
        let stem = piece.file.trim_end_matches(".mid");
        let best_name = format!("{stem}--{}.book", strategy_slug(&piece.best));
        let contour_name = format!("{stem}--{}.book", strategy_slug(&piece.best_plain));
        write_one_book(
            &best_dir.join(&best_name),
            &data,
            scale,
            instrument_name,
            piece,
            &piece.best,
            "best",
        )?;
        write_one_book(
            &contour_dir.join(&contour_name),
            &data,
            scale,
            instrument_name,
            piece,
            &piece.best_plain,
            "contour",
        )?;
        index.push_str(&format!(
            "| {} | `best/{best_name}` | `contour/{contour_name}` |\n",
            piece.title
        ));
        println!("wrote books for {}", piece.file);
    }
    fs::write(root.join("books/index.md"), index).map_err(|err| err.to_string())?;
    println!("wrote {}", root.join("books/index.md").display());
    Ok(())
}

fn write_one_book(
    path: &PathBuf,
    data: &[u8],
    scale: &Scale,
    instrument_name: &str,
    piece: &PieceResult,
    strategy: &StrategyScore,
    kind: &str,
) -> Result<(), String> {
    let imported = import_midi_with(
        data,
        scale,
        MidiImportOptions {
            semitones: strategy.semitones,
            fold_octaves: strategy.fold_octaves,
            double_groups: Vec::new(),
        },
    )
    .map_err(|err| format!("{}: {err}", piece.file))?;
    let mut book = imported.book;
    let registers = add_opening_registers(&mut book)?;
    book.set_title(format!("{} ({kind}, {})", piece.title, strategy_label(strategy)));
    {
        let meta = book.meta_mut();
        meta.instrument_name = instrument_name.to_string();
        meta.arranger = "evaluation_import_strategies".into();
        meta.description = format!(
            "Import MIDI {} ; transposition {} ; repli {} ; notes posees {} / {} ; similarite {:.1} % ; registres d'ouverture {}.",
            piece.file,
            signed(strategy.semitones),
            if strategy.fold_octaves { "oui" } else { "non" },
            strategy.matched,
            piece.notes,
            strategy.combined * 100.0,
            registers
        );
    }
    let xml = write_book(&book).map_err(|err| err.to_string())?;
    fs::write(path, xml.as_bytes()).map_err(|err| format!("{}: {err}", path.display()))?;
    let roundtrip = read_book(&xml).map_err(|err| format!("{}: {err}", path.display()))?;
    if roundtrip.holes().len() != book.holes().len() {
        return Err(format!("{}: hole count changed after write", path.display()));
    }
    Ok(())
}

/// Latch every register-start stop before the first note.
///
/// Playback hears a start only after its timestamp, so the music is moved
/// forward by the hole length plus the scale gap.
fn add_opening_registers(book: &mut aprint_formats::Book) -> Result<usize, String> {
    let scale = book.scale().clone();
    let hole_mm = scale
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumHoleLength(mm) if mm.0.is_finite() && mm.0 > 0.0 => Some(mm.0),
            _ => None,
        })
        .unwrap_or(5.0);
    let gap_mm = scale
        .constraints()
        .iter()
        .find_map(|constraint| match constraint {
            Constraint::MinimumInterHoleLength(mm) if mm.0.is_finite() && mm.0 > 0.0 => Some(mm.0),
            _ => None,
        })
        .unwrap_or(3.0);
    let length = scale.mm_to_time(Mm(hole_mm));
    let lead = scale.mm_to_time(Mm(hole_mm + gap_mm)).0.max(length.0 + 1);

    let holes = book.holes();
    for (id, hole) in holes {
        book.replace_hole(
            id,
            Hole {
                track: hole.track,
                start: TimeUs(hole.start.0.saturating_add(lead)),
                length: hole.length,
            },
        )
        .map_err(|err| err.to_string())?;
    }
    let events = book.events();
    for (id, time, _) in events {
        book.shift_event(id, TimeUs(time.0.saturating_add(lead)))
            .map_err(|err| err.to_string())?;
    }

    let mut added = 0usize;
    for (index, track) in scale.tracks().iter().enumerate() {
        if matches!(track, TrackDef::RegisterStart { .. }) {
            let track = TrackIndex(
                u16::try_from(index).map_err(|_| "register track index".to_string())?,
            );
            book.add_hole(Hole {
                track,
                start: TimeUs(0),
                length,
            })
            .map_err(|err| err.to_string())?;
            added += 1;
        }
    }
    Ok(added)
}

fn strategy_slug(score: &StrategyScore) -> String {
    let shift = if score.semitones > 0 {
        format!("p{}", score.semitones)
    } else if score.semitones < 0 {
        format!("m{}", score.semitones.abs())
    } else {
        "0".into()
    };
    if score.fold_octaves {
        format!("{shift}-fold")
    } else {
        shift
    }
}

fn evaluation_root() -> Result<PathBuf, String> {
    let mut dir = env::current_dir().map_err(|err| err.to_string())?;
    if dir.ends_with("evaluation_import_strategies") {
        return Ok(dir);
    }
    dir.push("evaluation_import_strategies");
    if dir.is_dir() {
        return Ok(dir);
    }
    Err("run from the repository root or from evaluation_import_strategies".into())
}

fn evaluate_piece(
    meta: &PieceMeta,
    notes: &[MidiNote],
    percussion: usize,
    channels: usize,
    key_signature: Option<(i8, bool)>,
    scale: &Scale,
) -> PieceResult {
    let identity = score_strategy(notes, scale, 0, false, "identity");
    let fold_identity = score_strategy(notes, scale, 0, true, "fold_identity");
    let ranked = rank_transpositions(notes, scale, STUDIO_SPAN);
    let studio_shift = ranked.first().map(|row| row.semitones).unwrap_or(0);
    let studio_rank = score_strategy(notes, scale, studio_shift, false, "studio_rank");

    let mut best_plain = identity.clone();
    let mut best_fold = fold_identity.clone();
    let mut curve = Vec::new();
    let mut smallest_plain_99: Option<i32> = None;
    for semitones in -SEARCH_SPAN..=SEARCH_SPAN {
        let plain = score_strategy(notes, scale, semitones, false, "plain");
        let folded = score_strategy(notes, scale, semitones, true, "fold");
        curve.push((
            semitones,
            plain.combined,
            folded.combined,
            plain.matched,
            folded.matched,
        ));
        if plain.combined >= 0.99 {
            smallest_plain_99 = Some(match smallest_plain_99 {
                Some(current) if current.abs() <= semitones.abs() => current,
                _ => semitones,
            });
        }
        if better(&plain, &best_plain) {
            best_plain = plain;
        }
        if better(&folded, &best_fold) {
            best_fold = folded;
        }
    }
    best_plain.name = "best_plain".into();
    best_fold.name = "best_fold".into();
    let mut best = if better(&best_fold, &best_plain) {
        best_fold.clone()
    } else {
        best_plain.clone()
    };
    best.name = "best".into();

    let lowest = notes.iter().map(|note| note.key).min();
    let highest = notes.iter().map(|note| note.key).max();
    let duration_s = notes
        .iter()
        .map(|note| note.start.0.saturating_add(note.length.0))
        .max()
        .unwrap_or(0) as f64
        / 1_000_000.0;

    PieceResult {
        file: meta.file.to_string(),
        title: meta.title.to_string(),
        family: meta.family.to_string(),
        notes: notes.len(),
        percussion,
        channels,
        lowest,
        highest,
        duration_s,
        key_signature,
        studio_agrees: studio_rank.semitones == best_plain.semitones,
        transpose_gain: best_plain.combined - identity.combined,
        fold_gain: best.combined - best_plain.combined,
        smallest_plain_99,
        identity,
        fold_identity,
        studio_rank,
        best_plain,
        best_fold,
        best,
        curve,
    }
}

fn better(candidate: &StrategyScore, current: &StrategyScore) -> bool {
    if candidate.combined > current.combined + NEAR_TIE {
        return true;
    }
    if current.combined > candidate.combined + NEAR_TIE {
        return false;
    }
    candidate.semitones.abs() < current.semitones.abs()
        || (candidate.semitones.abs() == current.semitones.abs()
            && ((!candidate.fold_octaves && current.fold_octaves)
                || (candidate.fold_octaves == current.fold_octaves
                    && (candidate.contour_similarity > current.contour_similarity + 1e-9
                        || ((candidate.contour_similarity - current.contour_similarity).abs()
                            <= 1e-9
                            && candidate.combined > current.combined + 1e-9)))))
}

fn score_strategy(
    notes: &[MidiNote],
    scale: &Scale,
    semitones: i32,
    fold_octaves: bool,
    name: &str,
) -> StrategyScore {
    let fit = fit_midi(
        notes,
        scale,
        MidiImportOptions {
            semitones,
            fold_octaves,
            double_groups: Vec::new(),
        },
    );
    similarity(notes, scale, &fit, semitones, fold_octaves, name)
}

fn similarity(
    notes: &[MidiNote],
    scale: &Scale,
    fit: &MidiFit,
    semitones: i32,
    fold_octaves: bool,
    name: &str,
) -> StrategyScore {
    let mut exact = 0usize;
    let mut folded = 0usize;
    let mut pitch_sum = 0.0;
    let mut miss_out_of_range = 0usize;
    let mut miss_not_on_scale = 0usize;
    let mut miss_percussion = 0usize;
    let mut miss_outside_midi = 0usize;
    let mut duration_all = 0i64;
    let mut duration_kept = 0i64;
    let mut onsets_all = BTreeMap::<i64, bool>::new();
    let mut sounding: Vec<Option<u8>> = Vec::with_capacity(fit.places.len());

    for place in &fit.places {
        duration_all += place.length.0.max(0);
        onsets_all.entry(place.start.0).or_insert(false);
        match place.miss {
            Some(MissKind::OutOfRange) => miss_out_of_range += 1,
            Some(MissKind::NotOnScale) => miss_not_on_scale += 1,
            Some(MissKind::Percussion) => miss_percussion += 1,
            Some(MissKind::OutsideMidi) => miss_outside_midi += 1,
            None => {}
        }
        if place.tracks.is_empty() {
            sounding.push(None);
            continue;
        }
        duration_kept += place.length.0.max(0);
        onsets_all.insert(place.start.0, true);
        let heard = track_midi(scale, place.tracks[0]);
        sounding.push(heard);
        let intended = i32::from(place.key) + semitones;
        if place.channel == 9 {
            exact += 1;
            pitch_sum += 1.0;
            continue;
        }
        match heard {
            Some(midi) if i32::from(midi) == intended => {
                exact += 1;
                pitch_sum += 1.0;
            }
            Some(midi) => {
                folded += 1;
                let octaves = (i32::from(midi) - intended).abs() / 12;
                pitch_sum += match octaves {
                    1 => 0.72,
                    2 => 0.52,
                    _ => 0.38,
                };
            }
            None => pitch_sum += 0.0,
        }
    }

    let n = fit.places.len().max(1) as f64;
    let note_similarity = pitch_sum / n;
    let onset_keep = if onsets_all.is_empty() {
        0.0
    } else {
        onsets_all.values().filter(|kept| **kept).count() as f64 / onsets_all.len() as f64
    };
    let duration_keep = if duration_all == 0 {
        0.0
    } else {
        duration_kept as f64 / duration_all as f64
    };
    let rhythm_similarity = 0.5 * onset_keep + 0.5 * duration_keep;
    let contour_similarity = melody_contour(notes, &fit.places, &sounding);
    let combined = 0.40 * note_similarity + 0.25 * contour_similarity + 0.35 * rhythm_similarity;

    StrategyScore {
        name: name.to_string(),
        semitones,
        fold_octaves,
        matched: fit.matched,
        unmatched: fit.unmatched,
        holes: fit.holes,
        exact,
        folded,
        bass_notes: fit.bass_notes,
        bass_on_bass: fit.bass_on_bass,
        note_similarity,
        contour_similarity,
        rhythm_similarity,
        combined,
        onset_keep,
        duration_keep,
        miss_out_of_range,
        miss_not_on_scale,
        miss_percussion,
        miss_outside_midi,
    }
}

fn melody_contour(notes: &[MidiNote], places: &[NotePlace], sounding: &[Option<u8>]) -> f64 {
    let mut by_start: HashMap<i64, (u8, Option<u8>)> = HashMap::new();
    for ((note, place), heard) in notes.iter().zip(places.iter()).zip(sounding.iter()) {
        if note.channel == 9 {
            continue;
        }
        let entry = by_start.entry(note.start.0).or_insert((note.key, *heard));
        if note.key >= entry.0 {
            *entry = (note.key, *heard);
        }
        let _ = place;
    }
    let mut melody: Vec<(i64, u8, Option<u8>)> = by_start
        .into_iter()
        .map(|(start, (key, heard))| (start, key, heard))
        .collect();
    melody.sort_by_key(|row| row.0);
    if melody.len() < 2 {
        return if melody.iter().all(|row| row.2.is_some()) {
            1.0
        } else {
            0.0
        };
    }
    let mut kept = 0usize;
    let mut steps = 0usize;
    for pair in melody.windows(2) {
        steps += 1;
        match (pair[0].2, pair[1].2) {
            (Some(a), Some(b)) => {
                let original = i32::from(pair[1].1) - i32::from(pair[0].1);
                let placed = i32::from(b) - i32::from(a);
                if original == placed {
                    kept += 1;
                }
            }
            _ => {}
        }
    }
    if steps == 0 {
        0.0
    } else {
        kept as f64 / steps as f64
    }
}

fn track_midi(scale: &Scale, track: TrackIndex) -> Option<u8> {
    match scale.tracks().get(usize::from(track.0)) {
        Some(TrackDef::Note { midi, .. } | TrackDef::Percussion { midi, .. }) => Some(*midi),
        _ => None,
    }
}

fn render_json(scale: &Scale, pieces: &[PieceResult]) -> String {
    let mut out = String::from("{\n");
    out.push_str("  \"instrument\": ");
    out.push_str(&json_str(scale.name()));
    out.push_str(",\n  \"pieces\": [\n");
    for (index, piece) in pieces.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str("    {\n");
        field_str(&mut out, 6, "file", &piece.file, true);
        field_str(&mut out, 6, "title", &piece.title, true);
        field_str(&mut out, 6, "family", &piece.family, true);
        field_num(&mut out, 6, "notes", piece.notes, true);
        field_num(&mut out, 6, "percussion", piece.percussion, true);
        field_num(&mut out, 6, "channels", piece.channels, true);
        field_f64(&mut out, 6, "duration_s", piece.duration_s, true);
        field_strategy(&mut out, 6, "identity", &piece.identity, true);
        field_strategy(&mut out, 6, "fold_identity", &piece.fold_identity, true);
        field_strategy(&mut out, 6, "studio_rank", &piece.studio_rank, true);
        field_strategy(&mut out, 6, "best_plain", &piece.best_plain, true);
        field_strategy(&mut out, 6, "best_fold", &piece.best_fold, true);
        field_strategy(&mut out, 6, "best", &piece.best, true);
        field_bool(&mut out, 6, "studio_agrees", piece.studio_agrees, true);
        field_f64(&mut out, 6, "transpose_gain", piece.transpose_gain, true);
        field_f64(&mut out, 6, "fold_gain", piece.fold_gain, true);
        match piece.smallest_plain_99 {
            Some(shift) => field_num(&mut out, 6, "smallest_plain_99", shift, false),
            None => {
                pad(&mut out, 6);
                out.push_str("\"smallest_plain_99\": null\n");
            }
        }
        out.push_str("    }");
    }
    out.push_str("\n  ]\n}\n");
    out
}

fn field_strategy(out: &mut String, indent: usize, key: &str, score: &StrategyScore, comma: bool) {
    pad(out, indent);
    out.push_str(&format!("\"{key}\": {{\n"));
    field_num(out, indent + 2, "semitones", score.semitones, true);
    field_bool(out, indent + 2, "fold_octaves", score.fold_octaves, true);
    field_num(out, indent + 2, "matched", score.matched, true);
    field_num(out, indent + 2, "unmatched", score.unmatched, true);
    field_num(out, indent + 2, "exact", score.exact, true);
    field_num(out, indent + 2, "folded", score.folded, true);
    field_f64(out, indent + 2, "note_similarity", score.note_similarity, true);
    field_f64(
        out,
        indent + 2,
        "contour_similarity",
        score.contour_similarity,
        true,
    );
    field_f64(
        out,
        indent + 2,
        "rhythm_similarity",
        score.rhythm_similarity,
        true,
    );
    field_f64(out, indent + 2, "combined", score.combined, true);
    field_num(out, indent + 2, "bass_on_bass", score.bass_on_bass, true);
    field_num(out, indent + 2, "bass_notes", score.bass_notes, false);
    pad(out, indent);
    out.push('}');
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn field_str(out: &mut String, indent: usize, key: &str, value: &str, comma: bool) {
    pad(out, indent);
    out.push_str(&format!("\"{key}\": {}", json_str(value)));
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn field_num(out: &mut String, indent: usize, key: &str, value: impl std::fmt::Display, comma: bool) {
    pad(out, indent);
    out.push_str(&format!("\"{key}\": {value}"));
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn field_f64(out: &mut String, indent: usize, key: &str, value: f64, comma: bool) {
    pad(out, indent);
    out.push_str(&format!("\"{key}\": {value:.4}"));
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn field_bool(out: &mut String, indent: usize, key: &str, value: bool, comma: bool) {
    pad(out, indent);
    out.push_str(&format!("\"{key}\": {value}"));
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn pad(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push(' ');
    }
}

fn json_str(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn render_markdown(scale: &Scale, pieces: &[PieceResult]) -> String {
    let coverage = scale_coverage(&[], scale, 0);
    let doubles = double_targets(scale);
    let bass = bass_group_name(scale).unwrap_or_else(|| "BASSE".into());
    let public: Vec<&PieceResult> = pieces
        .iter()
        .filter(|piece| piece.file != "controle-52-limonaire-example.mid")
        .collect();
    let n = public.len().max(1) as f64;
    let mean_identity = public.iter().map(|p| p.identity.combined).sum::<f64>() / n;
    let mean_best = public.iter().map(|p| p.best.combined).sum::<f64>() / n;
    let mean_plain = public.iter().map(|p| p.best_plain.combined).sum::<f64>() / n;
    let mean_fold = public.iter().map(|p| p.best_fold.combined).sum::<f64>() / n;
    let studio_agree = public.iter().filter(|p| p.studio_agrees).count();
    let fold_wins = public.iter().filter(|p| p.best.fold_octaves).count();
    let transpose_helps = public
        .iter()
        .filter(|p| p.best_plain.semitones != 0 && p.transpose_gain > 0.01)
        .count();
    let mut by_plain = public.clone();
    by_plain.sort_by(|a, b| {
        b.best_plain
            .combined
            .partial_cmp(&a.best_plain.combined)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.best_plain.semitones.abs().cmp(&b.best_plain.semitones.abs()))
            .then(a.title.cmp(&b.title))
    });

    let mut md = String::new();
    md.push_str("# Evaluation des strategies d'import MIDI — 52 Limonaire\n\n");
    md.push_str("Bilan des capacites de transposition et d'ajustement de l'import APrint, ");
    md.push_str("mesure sur des fichiers MIDI publics, par similarite generale des notes et des rythmes.\n\n");
    md.push_str("## Instrument\n\n");
    md.push_str(&format!(
        "- Gamme : **{}**, {} pistes de notes, etendue {}–{}.\n",
        scale.name(),
        coverage.whole.iter().map(|c| *c as usize).sum::<usize>(),
        midi_label(i32::from(lowest_note(scale).unwrap_or(0))),
        midi_label(i32::from(highest_note(scale).unwrap_or(0)))
    ));
    md.push_str("- Classes sur toute la gamme : ");
    md.push_str(&class_list(&coverage.whole));
    md.push_str(".\n");
    for group in &coverage.groups {
        md.push_str(&format!(
            "- Jeu **{}**{} : {}.\n",
            group.name,
            if group.bass { " (basse)" } else { "" },
            class_list(&group.class_tracks)
        ));
    }
    md.push_str(&format!("- Groupe de basse detecte : `{bass}`.\n"));
    if doubles.is_empty() {
        md.push_str("- Aucun jeu de doublure partage.\n");
    } else {
        md.push_str("- Doublures possibles : ");
        md.push_str(
            &doubles
                .iter()
                .map(|row| format!("{} ({} hauteurs communes)", row.group, row.shared))
                .collect::<Vec<_>>()
                .join(", "),
        );
        md.push_str(". La doublure ajoute des trous ; elle ne change pas la similarite des notes ni des rythmes.\n");
    }

    md.push_str("\n## Methode\n\n");
    md.push_str("Le moteur est celui de `aprint-formats` : `scan_midi`, `fit_midi`, `rank_transpositions`. ");
    md.push_str("Les temps MIDI sont conserves. Une note posee garde son debut et sa duree.\n\n");
    md.push_str("| Score | Definition |\n|---|---|\n");
    md.push_str("| Similarite des notes | 1 si la hauteur entendue est la hauteur transposee ; 0,72 / 0,52 / 0,38 si le repli d'octave deplace d'1, 2 ou 3 octaves ; 0 si la note est omise. |\n");
    md.push_str("| Contour | Part des pas de la voix superieure dont l'intervalle est conserve. |\n");
    md.push_str("| Rythme | Moyenne de la part des attaques conservees et de la part des durees conservees. |\n");
    md.push_str("| Similarite generale | `0,40 × notes + 0,25 × contour + 0,35 × rythme`. |\n\n");
    md.push_str("Strategies comparees : tenue directe, repli seul, classement studio (`rank_transpositions`, ±24, sans repli), meilleure transposition ±24 sans repli, meilleure avec repli, puis le meilleur des deux. A similarite presque egale (moins de 0,4 point), la plus petite transposition l'emporte, puis l'absence de repli.\n");
    md.push_str("\nLe rythme mesure ici la conservation des attaques et des durees. L'import ne quantifie pas : des qu'une note est posee, son temps est celui du MIDI. Un rythme a 100 % veut donc dire que toutes les notes ont trouve une piste, pas que l'arrangement a ete reecrit.\n");

    md.push_str("\n## Bilan\n\n");
    md.push_str(&format!(
        "- Corpus public : **{}** fichiers Mutopia, plus un temoin machine.\n",
        public.len()
    ));
    md.push_str(&format!(
        "- Similarite moyenne en tenue directe : **{:.1} %**.\n",
        mean_identity * 100.0
    ));
    md.push_str(&format!(
        "- Similarite moyenne apres meilleure transposition, sans repli : **{:.1} %**.\n",
        mean_plain * 100.0
    ));
    md.push_str(&format!(
        "- Similarite moyenne apres meilleure transposition, avec repli : **{:.1} %**.\n",
        mean_fold * 100.0
    ));
    md.push_str(&format!(
        "- Similarite moyenne de la meilleure strategie : **{:.1} %**.\n",
        mean_best * 100.0
    ));
    md.push_str(&format!(
        "- La transposition ameliore nettement {transpose_helps} fichier(s) sur {}.\n",
        public.len()
    ));
    md.push_str(&format!(
        "- Le repli d'octave est retenu dans la meilleure strategie pour {fold_wins} fichier(s) sur {}.\n",
        public.len()
    ));
    md.push_str(&format!(
        "- Le classement studio (nombre de notes posees) coincide avec la meilleure similarite sans repli dans {studio_agree} cas sur {}.\n",
        public.len()
    ));

    md.push_str("\n## Meilleures transcriptions, contour conserve\n\n");
    md.push_str("Classement sans repli d'octave : la transposition peut changer le ton, les intervalles restent ceux du fichier.\n\n");
    md.push_str("| Rang | Piece | Notes | Directe | Transposition | Similarite | Notes | Contour | Rythme | Plus petite ≥ 99 % |\n");
    md.push_str("|---:|---|---:|---:|---|---:|---:|---:|---:|---|\n");
    for (index, piece) in by_plain.iter().enumerate() {
        md.push_str(&format!(
            "| {} | {} | {} | {:.1} % | {} | {:.1} % | {:.1} % | {:.1} % | {:.1} % | {} |\n",
            index + 1,
            piece.title,
            piece.notes,
            piece.identity.combined * 100.0,
            signed(piece.best_plain.semitones),
            piece.best_plain.combined * 100.0,
            piece.best_plain.note_similarity * 100.0,
            piece.best_plain.contour_similarity * 100.0,
            piece.best_plain.rhythm_similarity * 100.0,
            piece
                .smallest_plain_99
                .map(signed)
                .unwrap_or_else(|| "—".into())
        ));
    }

    md.push_str("\n## Meilleures transcriptions, couverture maximale\n\n");
    md.push_str("Classement de la meilleure strategie, repli compris. Le rythme monte quand le repli pose des notes hors etendue ; le contour baisse si une octave saute au milieu d'une phrase.\n\n");
    md.push_str("| Rang | Piece | Notes | Directe | Meilleure strategie | Similarite | Notes | Contour | Rythme |\n");
    md.push_str("|---:|---|---:|---:|---|---:|---:|---:|---:|\n");
    for (index, piece) in pieces.iter().enumerate() {
        md.push_str(&format!(
            "| {} | {} | {} | {:.1} % | {} | {:.1} % | {:.1} % | {:.1} % | {:.1} % |\n",
            index + 1,
            piece.title,
            piece.notes,
            piece.identity.combined * 100.0,
            strategy_label(&piece.best),
            piece.best.combined * 100.0,
            piece.best.note_similarity * 100.0,
            piece.best.contour_similarity * 100.0,
            piece.best.rhythm_similarity * 100.0
        ));
    }

    md.push_str("\n## Detail par fichier\n\n");
    md.push_str("| Piece | Famille | Etendue | Armure | Directe | Repli seul | Studio | Transpo. | Transpo. + repli | Gain transpo. | Gain repli | Basse |\n");
    md.push_str("|---|---|---|---|---:|---:|---|---:|---:|---:|---:|---:|\n");
    for piece in pieces {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {:.1} % | {:.1} % | {} ({:.1} %) | {} ({:.1} %) | {} ({:.1} %) | {:+.1} | {:+.1} | {}/{} |\n",
            piece.title,
            piece.family,
            range_label(piece.lowest, piece.highest),
            key_label(piece.key_signature),
            piece.identity.combined * 100.0,
            piece.fold_identity.combined * 100.0,
            signed(piece.studio_rank.semitones),
            piece.studio_rank.combined * 100.0,
            strategy_label(&piece.best_plain),
            piece.best_plain.combined * 100.0,
            strategy_label(&piece.best_fold),
            piece.best_fold.combined * 100.0,
            piece.transpose_gain * 100.0,
            piece.fold_gain * 100.0,
            piece.best.bass_on_bass,
            piece.best.bass_notes
        ));
    }

    md.push_str("\n## Pertes restantes, meilleure strategie\n\n");
    md.push_str("| Piece | Posees | Omises | Exactes | Repliees | Trous | Attaques | Durees | Hors etendue | Hors gamme | Percussion |\n");
    md.push_str("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for piece in pieces {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {:.1} % | {:.1} % | {} | {} | {} |\n",
            piece.title,
            piece.best.matched,
            piece.best.unmatched,
            piece.best.exact,
            piece.best.folded,
            piece.best.holes,
            piece.best.onset_keep * 100.0,
            piece.best.duration_keep * 100.0,
            piece.best.miss_out_of_range,
            piece.best.miss_not_on_scale,
            piece.best.miss_percussion + piece.best.miss_outside_midi
        ));
    }

    md.push_str("\n## Courbes de transposition, similarite sans repli\n\n");
    md.push_str("Pour chaque fichier public, similarite generale selon le decalage, sans repli. Le pic indique le ton le plus tenable.\n\n");
    md.push_str("| Piece | Pic | −12 | −7 | −5 | −2 | 0 | +2 | +5 | +7 | +12 |\n");
    md.push_str("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for piece in public.iter() {
        md.push_str(&format!(
            "| {} | {} ({:.1} %) | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            piece.title,
            signed(piece.best_plain.semitones),
            piece.best_plain.combined * 100.0,
            curve_at(piece, -12),
            curve_at(piece, -7),
            curve_at(piece, -5),
            curve_at(piece, -2),
            curve_at(piece, 0),
            curve_at(piece, 2),
            curve_at(piece, 5),
            curve_at(piece, 7),
            curve_at(piece, 12)
        ));
    }

    md.push_str("\n## Lecture\n\n");
    if let Some(best) = public.first() {
        md.push_str(&format!(
            "La transcription publique la plus proche est **{}** ({:.1} %, {}). ",
            best.title,
            best.best.combined * 100.0,
            strategy_label(&best.best)
        ));
    }
    if let Some(worst) = public.last() {
        md.push_str(&format!(
            "La plus eloignee est **{}** ({:.1} %).\n\n",
            worst.title,
            worst.best.combined * 100.0
        ));
    }
    md.push_str("La 52 Limonaire porte les douze classes sur l'ensemble de la gamme. ");
    md.push_str("Les pertes viennent surtout de l'etendue (C4–F7 en numerotation APrint), ");
    md.push_str("des trous de la basse (pas de C#, D#, F#, G#), de l'absence de D#7 au chant, ");
    md.push_str("et du piano grave sous C4. Le repli recupere des notes hors etendue au prix du contour. ");
    md.push_str("Le classement studio maximise les notes posees ; il peut choisir un autre demi-ton que la similarite generale. ");
    md.push_str("La premiere piste de meme hauteur l'emporte, du chant vers la basse : une note grave du piano tombe souvent hors du jeu BASSE, meme quand elle est posee.\n");

    md.push_str("\n## Sources\n\n");
    md.push_str("- MIDI : Mutopia Project, domaine public ou CC BY-SA, voir `sources.json`.\n");
    md.push_str("- Temoin : `data/models/52-limonaire-example.mid`.\n");
    md.push_str("- Gamme : `data/repository/52_limonaire_fournier_-226381177.instrumentbundle`.\n");
    md.push_str("- Relancer : `cargo run --release` depuis `evaluation_import_strategies`.\n");
    md
}

fn strategy_label(score: &StrategyScore) -> String {
    if score.fold_octaves {
        format!("{}, repli", signed(score.semitones))
    } else {
        signed(score.semitones)
    }
}

fn signed(semitones: i32) -> String {
    if semitones > 0 {
        format!("+{semitones}")
    } else {
        semitones.to_string()
    }
}

fn range_label(lowest: Option<u8>, highest: Option<u8>) -> String {
    match (lowest, highest) {
        (Some(low), Some(high)) => format!("{}–{}", midi_label(i32::from(low)), midi_label(i32::from(high))),
        _ => "—".into(),
    }
}

fn key_label(signature: Option<(i8, bool)>) -> String {
    match signature {
        Some((alter, minor)) => format!(
            "{} {}, {}",
            alter.unsigned_abs(),
            if alter < 0 { "bemols" } else { "dieses" },
            if minor { "mineur" } else { "majeur" }
        ),
        None => "—".into(),
    }
}

fn curve_at(piece: &PieceResult, semitones: i32) -> String {
    piece
        .curve
        .iter()
        .find(|row| row.0 == semitones)
        .map(|row| format!("{:.1} %", row.1 * 100.0))
        .unwrap_or_else(|| "—".into())
}

fn class_list(counts: &[u8; 12]) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES
        .iter()
        .enumerate()
        .filter(|(index, _)| counts[*index] > 0)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join(" ")
}

fn lowest_note(scale: &Scale) -> Option<u8> {
    scale.tracks().iter().filter_map(|track| match track {
        TrackDef::Note { midi, .. } => Some(*midi),
        _ => None,
    }).min()
}

fn highest_note(scale: &Scale) -> Option<u8> {
    scale.tracks().iter().filter_map(|track| match track {
        TrackDef::Note { midi, .. } => Some(*midi),
        _ => None,
    }).max()
}

