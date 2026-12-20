use std::collections::BTreeMap;

use crate::{
    add_merged, add_octaves, check, cut_span, ligature_notes, merge_overlaps, midi_code,
    midi_label, pick_notes, scale_hole_times, score_lanes, shift_holes_from, transpose_semitones,
    ArrangeError, Book, Constraint, Event, Hole, HoleId, IssueKind, MidiCode, Mm, Scale,
    ScaleBuilder, ScaleError, ScoreLaneKind, TimeUs, TrackDef, TrackIndex,
};

fn note(midi: MidiCode) -> TrackDef {
    TrackDef::Note {
        midi,
        pipe_stop_group: None,
    }
}

fn scale(speed: f64, tracks: Vec<TrackDef>, constraints: Vec<Constraint>) -> Scale {
    ScaleBuilder::new("test")
        .width(Mm(200.0))
        .first_track_axis(Mm(8.0))
        .track_width(Mm(2.0))
        .intertrack(Mm(3.5))
        .speed_mm_s(speed)
        .tracks(tracks)
        .constraints(constraints)
        .build()
        .expect("scale")
}

fn hole(track: u16, start: i64, length: i64) -> Hole {
    Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length))
}

#[test]
fn add_remove_order_and_queries() {
    let scale = scale(100.0, vec![note(60), note(62)], vec![]);
    let mut book = Book::new(scale, "queries");

    let late = book.add_hole(hole(0, 1_000, 10)).unwrap();
    let early = book.add_hole(hole(0, 0, 100)).unwrap();
    let spanning = book.add_hole(hole(0, 2_900_000, 200_000)).unwrap();
    let other = book.add_hole(hole(1, 0, 500)).unwrap();

    assert_eq!(
        book.holes_on_track(TrackIndex(0))
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        vec![early, late, spanning]
    );

    let range = book.holes_intersecting(TrackIndex(0), TimeUs(50), TimeUs(1_000));
    assert_eq!(range, vec![early, late]);

    assert_eq!(
        book.holes_intersecting(TrackIndex(0), TimeUs(100), TimeUs(0)),
        vec![early]
    );
    assert!(book
        .holes_intersecting(TrackIndex(0), TimeUs(101), TimeUs(0))
        .is_empty());

    assert_eq!(
        book.holes_intersecting(TrackIndex(0), TimeUs(3_050_000), TimeUs(10)),
        vec![spanning]
    );
    assert_eq!(
        book.holes_intersecting(TrackIndex(0), TimeUs(3_100_000), TimeUs(0)),
        vec![spanning]
    );
    assert!(book
        .holes_intersecting(TrackIndex(0), TimeUs(3_100_001), TimeUs(0))
        .is_empty());
    assert!(book
        .holes_intersecting(TrackIndex(1), TimeUs(3_050_000), TimeUs(10))
        .is_empty());

    let removed = book.remove_hole(late).unwrap();
    assert_eq!(removed, hole(0, 1_000, 10));
    assert!(book.hole(late).is_none());
    assert!(book
        .holes_intersecting(TrackIndex(0), TimeUs(1_000), TimeUs(0))
        .is_empty());
    assert!(book.hole(other).is_some());
    assert!(book.add_hole(hole(9, 0, 1)).is_err());
    assert_eq!(book.length_us(), TimeUs(3_100_000));
    book.add_event(TimeUs(9_000_000), Event::Marker { name: "end".into() });
    assert_eq!(book.length_us(), TimeUs(3_100_000));
}

#[test]
fn shift_event_moves_it_to_the_new_time() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "events");
    let id = book.add_event(
        TimeUs(10),
        Event::Marker {
            name: "verse".into(),
        },
    );
    book.shift_event(id, TimeUs(80)).unwrap();
    assert_eq!(
        book.events(),
        vec![(
            id,
            TimeUs(80),
            Event::Marker {
                name: "verse".into()
            }
        )]
    );
}

#[test]
fn book_equality_ignores_ids_and_clone_keeps_them() {
    let scale = scale(100.0, vec![note(60)], vec![]);
    let mut book = Book::new(scale.clone(), "song");
    book.meta_mut().author = "Ada".into();
    let first = hole(0, 0, 10);
    let second = hole(0, 40, 10);
    let id_second = book.add_hole(second).unwrap();
    let id_first = book.add_hole(first).unwrap();
    book.add_event(
        TimeUs(5),
        Event::Tempo {
            crotchet: TimeUs(500_000),
        },
    );

    let cloned = book.clone();
    assert_eq!(book, cloned);
    assert_eq!(cloned.hole(id_first).copied(), Some(first));
    assert_eq!(cloned.hole(id_second).copied(), Some(second));

    let mut other = Book::new(scale, "song");
    other.meta_mut().author = "Ada".into();
    other.add_hole(first).unwrap();
    other.add_hole(second).unwrap();
    other.add_event(
        TimeUs(5),
        Event::Tempo {
            crotchet: TimeUs(500_000),
        },
    );
    assert_eq!(book, other);
    assert_ne!(book.holes()[0].0, other.holes()[0].0);
}

#[test]
fn checker_flags_short_holes_only_below_the_minimum() {
    let scale = scale(
        100.0,
        vec![note(60)],
        vec![Constraint::MinimumHoleLength(Mm(4.0))],
    );
    let exact = scale.mm_to_time(Mm(4.0));
    assert_eq!(scale.time_to_mm(exact), Mm(4.0));

    let mut ok = Book::new(scale.clone(), "ok");
    ok.add_hole(Hole::new(TrackIndex(0), TimeUs(0), exact))
        .unwrap();
    assert!(check(&ok).is_empty());

    let mut short = Book::new(scale, "short");
    short
        .add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(exact.0 - 1)))
        .unwrap();
    let issues = check(&short);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].kind, IssueKind::HoleTooSmall);
}

#[test]
fn checker_gap_uses_one_percent_shortening_and_a_wide_gap_passes() {
    let scale = scale(
        100.0,
        vec![note(60)],
        vec![Constraint::MinimumInterHoleLength(Mm(10.0))],
    );
    let window = scale.mm_to_time(Mm(10.0 - 10.0 * 0.01));
    let end = 1_000_000_i64;

    let mut too_close = Book::new(scale.clone(), "close");
    let first = too_close.add_hole(hole(0, 0, end)).unwrap();
    let second = too_close.add_hole(hole(0, end + 1, 10_000)).unwrap();
    let issues = check(&too_close);
    assert!(issues
        .iter()
        .all(|issue| issue.kind != IssueKind::OverlappingHole));
    assert!(issues.iter().any(|issue| {
        issue.kind == IssueKind::InterleaveTooShort
            && issue.holes.contains(&first)
            && issue.holes.contains(&second)
    }));

    let mut within_tolerance = Book::new(scale.clone(), "tolerance");
    let pass_at = end + 1 + window.0 + 1;
    assert!(scale.time_to_mm(TimeUs(pass_at - end)).0 < 10.0);
    within_tolerance.add_hole(hole(0, 0, end)).unwrap();
    within_tolerance.add_hole(hole(0, pass_at, 10_000)).unwrap();
    assert!(check(&within_tolerance).is_empty());

    let mut wide = Book::new(scale, "wide");
    wide.add_hole(hole(0, 0, end)).unwrap();
    wide.add_hole(hole(0, end + 500_000, 10_000)).unwrap();
    assert!(check(&wide).is_empty());
}

#[test]
fn checker_overlap_includes_an_endpoint_touch() {
    let scale = scale(100.0, vec![note(60), note(62)], vec![]);
    let mut book = Book::new(scale, "overlap");
    let left = book.add_hole(hole(0, 0, 1_000)).unwrap();
    let touching = book.add_hole(hole(0, 1_000, 500)).unwrap();
    let issues = check(&book);
    let overlaps: Vec<_> = issues
        .iter()
        .filter(|issue| issue.kind == IssueKind::OverlappingHole)
        .collect();
    assert_eq!(overlaps.len(), 2);
    assert!(overlaps.iter().any(|issue| issue.holes == vec![left]));
    assert!(overlaps.iter().any(|issue| issue.holes == vec![touching]));

    book.remove_hole(touching).unwrap();
    book.add_hole(hole(0, 1_001, 500)).unwrap();
    assert!(check(&book)
        .iter()
        .all(|issue| issue.kind != IssueKind::OverlappingHole));

    book.add_hole(hole(1, 0, 1_000)).unwrap();
    assert!(check(&book)
        .iter()
        .all(|issue| issue.kind != IssueKind::OverlappingHole));
}

#[test]
fn time_conversion_with_speed_other_than_one() {
    let scale = scale(3.0, vec![note(60), note(62), note(64), note(65)], vec![]);
    assert_eq!(scale.time_to_mm(TimeUs(2_000_000)), Mm(6.0));
    assert_eq!(scale.mm_to_time(Mm(1.0)), TimeUs(333_333));
    assert_eq!(scale.track_axis(TrackIndex(0)), Mm(8.0));
    assert_eq!(scale.track_axis(TrackIndex(3)), Mm(8.0 + 3.0 * 3.5));
}

#[test]
fn transpose_moves_a_note_and_reports_a_hole_with_no_target() {
    let scale = scale(
        100.0,
        vec![
            note(60),
            note(62),
            note(64),
            TrackDef::Percussion {
                midi: 42,
                delay: None,
                length: None,
            },
        ],
        vec![],
    );
    let mut book = Book::new(scale, "transpose");
    let moved = book.add_hole(hole(0, 0, 100)).unwrap();
    let stuck = book.add_hole(hole(2, 0, 100)).unwrap();
    let drum = book.add_hole(hole(3, 0, 50)).unwrap();

    let missed = transpose_semitones(&mut book, 2);

    assert_eq!(missed, vec![stuck]);
    assert_eq!(book.hole(moved).unwrap().track, TrackIndex(1));
    assert_eq!(book.hole(stuck).unwrap().track, TrackIndex(2));
    assert_eq!(book.hole(drum).unwrap().track, TrackIndex(3));
    assert!(!missed.contains(&drum));
}

#[test]
fn merge_overlaps_joins_two_holes_and_revert_restores_them() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "merge");
    let id1 = book.add_hole(hole(0, 0, 100)).unwrap();
    let id2 = book.add_hole(hole(0, 50, 100)).unwrap();
    let before = book.clone();

    let edit = merge_overlaps(&mut book).unwrap();
    assert_eq!(book.holes().len(), 1);
    assert_eq!(book.holes()[0].1, hole(0, 0, 150));

    edit.revert(&mut book).unwrap();
    assert_eq!(book, before);
    assert_eq!(book.hole(id1).copied(), Some(hole(0, 0, 100)));
    assert_eq!(book.hole(id2).copied(), Some(hole(0, 50, 100)));

    edit.apply(&mut book).unwrap();
    assert_eq!(book.holes().len(), 1);
    assert_eq!(book.holes()[0].1, hole(0, 0, 150));
}

#[test]
fn scale_builder_rejects_empty_name_non_positive_values_and_no_tracks() {
    assert!(matches!(
        ScaleBuilder::new("").build(),
        Err(ScaleError::EmptyName)
    ));
    assert!(matches!(
        ScaleBuilder::new("named")
            .width(Mm(0.0))
            .first_track_axis(Mm(1.0))
            .track_width(Mm(1.0))
            .intertrack(Mm(2.0))
            .speed_mm_s(1.0)
            .tracks(vec![TrackDef::Silent])
            .build(),
        Err(ScaleError::NonPositive { field: "width" })
    ));

    let mut properties = BTreeMap::new();
    properties.insert("key".into(), "value".into());
    let scale = ScaleBuilder::new("full")
        .width(Mm(10.0))
        .first_track_axis(Mm(1.0))
        .track_width(Mm(1.0))
        .intertrack(Mm(2.0))
        .speed_mm_s(1.0)
        .tracks(vec![TrackDef::Silent])
        .informations("notes")
        .contact(Some("a@b.c".into()))
        .state(Some("done".into()))
        .preferred_viewed_inverted(true)
        .book_moving_right_to_left(false)
        .properties(properties.clone())
        .rendering(Some("plain".into()))
        .build()
        .unwrap();
    assert_eq!(scale.name(), "full");
    assert_eq!(scale.informations(), "notes");
    assert_eq!(scale.contact(), Some("a@b.c"));
    assert_eq!(scale.state(), Some("done"));
    assert!(scale.preferred_viewed_inverted());
    assert!(!scale.book_moving_right_to_left());
    assert_eq!(scale.properties(), &properties);
    assert_eq!(scale.rendering(), Some("plain"));
    assert_eq!(Scale::default().tracks().len(), 1);

    assert!(matches!(
        ScaleBuilder::new("named")
            .width(Mm(10.0))
            .first_track_axis(Mm(1.0))
            .track_width(Mm(1.0))
            .intertrack(Mm(2.0))
            .speed_mm_s(1.0)
            .build(),
        Err(ScaleError::EmptyTracks)
    ));
    assert!(matches!(
        ScaleBuilder::new("named")
            .width(Mm(10.0))
            .first_track_axis(Mm(1.0))
            .track_width(Mm(1.0))
            .intertrack(Mm(2.0))
            .speed_mm_s(0.0)
            .tracks(vec![TrackDef::Silent])
            .build(),
        Err(ScaleError::NonPositive { field: "speed" })
    ));
}

#[test]
fn midi_sixty_is_c5() {
    assert_eq!(midi_label(60), "C5");
    assert_eq!(midi_code("C5").unwrap(), 60);
    assert_eq!(midi_code("c#5").unwrap(), 61);
    assert!(midi_code("").is_err());
    assert!(midi_code("H4").is_err());
    for code in 0..128 {
        assert_eq!(midi_code(&midi_label(code)).unwrap(), code);
    }
}

#[test]
fn edit_add_uses_the_recorded_id() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "edit");
    let edit = crate::Edit::AddHoles {
        holes: vec![(HoleId(7), hole(0, 0, 10))],
    };
    edit.apply(&mut book).unwrap();
    assert_eq!(book.hole(HoleId(7)).copied(), Some(hole(0, 0, 10)));
    edit.revert(&mut book).unwrap();
    assert!(book.holes().is_empty());
}

#[test]
fn add_merged_joins_an_overlapping_hole() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "paint");
    book.add_hole(hole(0, 0, 100)).unwrap();
    let before = book.clone();
    let edit = add_merged(&mut book, hole(0, 80, 50)).unwrap();
    assert_eq!(book.holes().len(), 1);
    assert_eq!(book.holes()[0].1, hole(0, 0, 130));
    edit.revert(&mut book).unwrap();
    assert_eq!(book, before);
}

#[test]
fn cut_span_splits_a_hole_and_revert_restores_it() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "cut");
    let id = book.add_hole(hole(0, 0, 100)).unwrap();
    let before = book.clone();
    let edit = cut_span(&mut book, TrackIndex(0), TimeUs(40), TimeUs(20)).unwrap();
    let holes = book.holes();
    assert_eq!(holes.len(), 2);
    assert_eq!(book.hole(id).copied(), Some(hole(0, 0, 40)));
    assert!(holes.iter().any(|(_, hole)| *hole == hole_at(0, 60, 40)));
    edit.revert(&mut book).unwrap();
    assert_eq!(book, before);
}

#[test]
fn shift_and_scale_move_hole_times() {
    let mut book = Book::new(scale(100.0, vec![note(60)], vec![]), "time");
    book.add_hole(hole(0, 0, 10)).unwrap();
    book.add_hole(hole(0, 100, 10)).unwrap();
    shift_holes_from(&mut book, TimeUs(50), 25).unwrap();
    assert_eq!(book.holes()[1].1.start, TimeUs(125));
    assert_eq!(book.holes()[0].1.start, TimeUs(0));
    scale_hole_times(&mut book, 2.0).unwrap();
    assert_eq!(book.holes()[0].1, hole(0, 0, 20));
    assert_eq!(book.holes()[1].1, hole(0, 250, 20));
}

fn hole_at(track: u16, start: i64, length: i64) -> Hole {
    hole(track, start, length)
}

fn grouped(midi: MidiCode, group: &str) -> TrackDef {
    TrackDef::Note {
        midi,
        pipe_stop_group: Some(group.into()),
    }
}

#[test]
fn score_lanes_follow_the_scale() {
    let scale = scale(
        60.0,
        vec![
            TrackDef::Percussion {
                midi: 35,
                delay: None,
                length: None,
            },
            grouped(72, "CHANT"),
            grouped(60, "CHANT"),
        ],
        vec![],
    );
    let lanes = score_lanes(&scale);
    assert_eq!(lanes[0].kind, ScoreLaneKind::Percussion);
    assert_eq!(lanes[1].midi, Some(72));
    assert_eq!(lanes[2].midi, Some(60));
}

#[test]
fn octave_pick_and_ligature_are_undoable() {
    let scale = scale(
        100.0,
        vec![grouped(60, "CHANT"), grouped(72, "CHANT")],
        vec![
            Constraint::MinimumHoleLength(Mm(5.0)),
            Constraint::MinimumInterHoleLength(Mm(3.0)),
        ],
    );
    let mut book = Book::new(scale, "arrange");
    let low = book.add_hole(hole(0, 0, 2_000_000)).unwrap();
    let later = book.add_hole(hole(0, 2_020_000, 1_000_000)).unwrap();
    let before = book.clone();

    let octaves = add_octaves(&mut book, &[low], 12).unwrap();
    assert!(octaves.missing.is_empty());
    assert_eq!(book.hole_count(), 3);
    octaves.edit.revert(&mut book).unwrap();
    assert_eq!(book, before);

    let picked = pick_notes(&mut book, &[low], 5.0).unwrap();
    assert_eq!(book.hole(low).unwrap().length, TimeUs(50_000));
    picked.revert(&mut book).unwrap();
    assert_eq!(book, before);

    let too_short = pick_notes(&mut book, &[low], 4.0).unwrap_err();
    assert!(matches!(too_short, ArrangeError::PickTooShort { .. }));

    let ligature = ligature_notes(&mut book, &[low, later], 3.0).unwrap();
    assert_eq!(book.hole_count(), 1);
    ligature.revert(&mut book).unwrap();
    assert_eq!(book, before);
}
