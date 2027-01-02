//! Runs every script and graph of `corpus/scripting.md`.
//!
//! The assistant copies them, so a script that fails here would fail for the
//! person too.

use std::sync::atomic::AtomicBool;

use aprint_assistant::scripting_notes;
use aprint_kernel::{Book, Hole, Mm, Scale, TimeUs, TrackDef, TrackIndex};
use aprint_pipeline::{
    check, check_book_script, check_book_tool, compile_script, graph_from_json, run,
    run_book_script, share, BookEffect, HostHandle, Line, ParamValue, ScriptParam, SessionBinding,
};
use serde_json::{json, Value};

/// 50 mm per second, so 1 mm is 20 000 µs. Two bass tracks, three melody
/// tracks an octave apart at both ends, and one register track.
fn scale() -> Scale {
    let note = |midi, group: &str| TrackDef::Note {
        midi,
        pipe_stop_group: Some(group.into()),
    };
    Scale::builder("notes")
        .width(Mm(100.0))
        .first_track_axis(Mm(5.0))
        .track_width(Mm(2.0))
        .intertrack(Mm(3.0))
        .speed_mm_s(50.0)
        .tracks(vec![
            note(48, "BASSE"),
            note(52, "BASSE"),
            note(60, "CHANT"),
            note(64, "CHANT"),
            note(72, "CHANT"),
            TrackDef::RegisterReset {
                group: "CHANT".into(),
                length: None,
                delay: None,
            },
        ])
        .build()
        .expect("scale")
}

/// One chord on every note track, a repeat of the first melody note 10 ms after
/// it ends, and a register hole.
fn book() -> Book {
    let mut book = Book::new(scale(), "notes");
    for track in 0..5 {
        add(&mut book, track, 0, 500_000);
    }
    add(&mut book, 2, 510_000, 500_000);
    add(&mut book, 5, 0, 20_000);
    book
}

fn add(book: &mut Book, track: u16, start: i64, length: i64) {
    book.add_hole(Hole {
        track: TrackIndex(track),
        start: TimeUs(start),
        length: TimeUs(length),
    })
    .expect("hole");
}

fn host() -> HostHandle {
    let mut binding = SessionBinding::default();
    binding.sync(
        vec![scale()],
        vec![("Test organ".into(), scale())],
        Some(book()),
    );
    share(binding)
}

/// Fenced blocks of `language`, with the heading each one follows.
fn blocks(language: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut heading = String::new();
    let mut block: Option<String> = None;
    for line in scripting_notes().lines() {
        if let Some(text) = block.as_mut() {
            if line == "```" {
                found.push((heading.clone(), block.take().unwrap_or_default()));
            } else {
                text.push_str(line);
                text.push('\n');
            }
        } else if line == format!("```{language}") {
            block = Some(String::new());
        } else if let Some(title) = line.strip_prefix("## ") {
            heading = title.to_string();
        }
    }
    found
}

fn script(heading: &str) -> String {
    blocks("lua")
        .into_iter()
        .find(|(title, _)| title.contains(heading))
        .map(|(_, source)| source)
        .unwrap_or_else(|| panic!("no script under {heading}"))
}

fn defaults(source: &str) -> Vec<ScriptParam> {
    check_book_script(source).expect("script").parameters
}

/// Holes after the script, as `(track, start, length)` in order.
fn result(source: &str, parameters: &[ScriptParam]) -> Vec<(u16, i64, i64)> {
    let run = run_book_script(source, &book(), &[], None, parameters, &host()).expect("run");
    let BookEffect::ReplaceHoles(holes) = run.effect else {
        panic!("the script returns no holes");
    };
    let mut rows: Vec<_> = holes
        .iter()
        .map(|hole| (hole.track.0, hole.start.0, hole.length.0))
        .collect();
    rows.sort_unstable();
    rows
}

fn shift(us: i64) -> ScriptParam {
    let mut param = defaults(&script("Write a book script")).remove(0);
    param.value = ParamValue::Integer(us);
    param
}

#[test]
fn every_script_loads_and_runs() {
    let scripts = blocks("lua");
    assert!(scripts.len() >= 7, "{}", scripts.len());
    for (heading, source) in scripts {
        if source.contains("function ports()") {
            compile_script(&source, &host()).unwrap_or_else(|err| panic!("{heading}: {err}"));
        } else if source.contains("function mouse_released") {
            check_book_tool(&source).unwrap_or_else(|err| panic!("{heading}: {err}"));
        } else {
            assert!(!result(&source, &defaults(&source)).is_empty(), "{heading}");
        }
    }
}

#[test]
fn thinning_keeps_the_top_the_bass_and_the_registers() {
    let source = script("thin out");
    assert_eq!(
        result(&source, &defaults(&source)),
        vec![
            (0, 0, 500_000),
            (2, 510_000, 500_000),
            (4, 0, 500_000),
            (5, 0, 20_000)
        ]
    );
}

#[test]
fn detaching_leaves_the_gap_and_the_register_hole() {
    let source = script("detach repeated");
    let rows = result(&source, &defaults(&source));
    assert!(rows.contains(&(2, 0, 450_000)), "{rows:?}");
    assert!(rows.contains(&(2, 510_000, 500_000)), "{rows:?}");
    assert!(rows.contains(&(5, 0, 20_000)), "{rows:?}");
}

#[test]
fn softening_moves_the_start_and_keeps_the_end() {
    let source = script("soften the attacks");
    let rows = result(&source, &defaults(&source));
    assert!(rows.contains(&(0, 0, 500_000)), "{rows:?}");
    assert!(rows.contains(&(4, 80_000, 420_000)), "{rows:?}");
}

#[test]
fn doubling_uses_only_the_tracks_of_the_scale() {
    let source = script("double or move");
    let rows = result(&source, &defaults(&source));
    // 48 and 60 have their octave, already played at 0 and new at 510 000.
    let mut expected = result(&script("Write a book script"), &[shift(0)]);
    expected.push((4, 510_000, 500_000));
    expected.sort_unstable();
    assert_eq!(rows, expected);
}

#[test]
fn the_graph_opens_a_book_from_the_open_one() {
    let (_, text) = blocks("json").into_iter().next().expect("graph");
    let mut model: Value = serde_json::from_str(&text).expect("json");
    let open = model["boxes"]
        .as_array_mut()
        .and_then(|boxes| boxes.iter_mut().find(|row| row["kind"] == "open_book"))
        .expect("open_book");
    open["instrument"] = json!("Test organ");

    let host = host();
    let graph = graph_from_json(&model["boxes"], &model["links"], &host).expect("graph");
    assert!(check(&graph, &host).is_empty());
    let report = run(&graph, &host, &AtomicBool::new(false));
    assert!(
        !report
            .lines
            .iter()
            .any(|line| matches!(line, Line::Failed { .. })),
        "{:?}",
        report.lines
    );
    let opened = host.with(|host| host.take_opened());
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].1, "Test organ");
    assert_eq!(opened[0].0.hole_count(), book().hole_count());
}
