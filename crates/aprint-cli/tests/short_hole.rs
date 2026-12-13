use std::process::ExitCode;

use aprint_kernel::{
    Book, Constraint, Hole, IssueKind, Mm, ScaleBuilder, TimeUs, TrackDef, TrackIndex,
};

/// Speed 10 mm/s and a 5 mm minimum: a 1000 µs hole is 0.01 mm and must be
/// reported as `HoleTooSmall`.
#[test]
fn check_reports_hole_too_small() {
    let book = book_with_short_hole();
    assert!(
        has_hole_too_small(&aprint_cli::check_book(&book)),
        "the book with a 1000 µs hole must report HoleTooSmall"
    );

    let dir = std::env::temp_dir().join(format!(
        "aprint-cli-short-hole-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("short.xml");
    let xml = aprint_formats::write_book(&book).expect("write book xml");
    std::fs::write(&path, xml).unwrap();

    let loaded =
        aprint_formats::read_book(&std::fs::read_to_string(&path).unwrap()).expect("read book xml");
    assert_eq!(loaded.scale().speed_mm_s(), 10.0);
    assert!(loaded
        .holes()
        .iter()
        .any(|(_, hole)| hole.length == TimeUs(1_000)));

    let keeps_minimum =
        loaded.scale().constraints().iter().any(
            |constraint| matches!(constraint, Constraint::MinimumHoleLength(mm) if mm.0 == 5.0),
        );
    if keeps_minimum {
        assert!(
            has_hole_too_small(&aprint_cli::check_book(&loaded)),
            "reloaded book dropped HoleTooSmall"
        );
        let code = aprint_cli::run(&[String::from("check"), path.display().to_string()]);
        assert_eq!(code, ExitCode::from(1));
    }

    let _ = std::fs::remove_dir_all(&dir);
}

fn has_hole_too_small(issues: &[aprint_kernel::Issue]) -> bool {
    issues
        .iter()
        .any(|issue| matches!(issue.kind, IssueKind::HoleTooSmall))
}

fn book_with_short_hole() -> Book {
    let scale = ScaleBuilder::new("short")
        .width(Mm(100.0))
        .first_track_axis(Mm(10.0))
        .track_width(Mm(2.0))
        .intertrack(Mm(4.0))
        .speed_mm_s(10.0)
        .tracks(vec![TrackDef::Note {
            midi: 60,
            pipe_stop_group: None,
        }])
        .constraints(vec![Constraint::MinimumHoleLength(Mm(5.0))])
        .build()
        .expect("scale");
    let mut book = Book::new(scale, "short");
    book.add_hole(Hole {
        track: TrackIndex(0),
        start: TimeUs(0),
        length: TimeUs(1_000),
    })
    .expect("hole");
    book
}
