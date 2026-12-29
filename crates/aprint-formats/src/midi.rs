use std::collections::{HashMap, VecDeque};

use midly::num::{u15, u24, u28, u4, u7};
use midly::{
    Format as MidiFormat, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

use crate::{bass_group_name, Book, Event, FormatError, Hole, Scale, TimeUs, TrackDef, TrackIndex};

const EXPORT_PPQ: i64 = 1000;
const EXPORT_TEMPO: i64 = 1_000_000;
/// MIDI files with no tempo meta event play at 120 BPM.
const IMPORT_TEMPO: u64 = 500_000;

/// A note that matched no track on the scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedNote {
    pub midi: u8,
    pub start: TimeUs,
    pub length: TimeUs,
    pub channel: u8,
    pub kind: MissKind,
}

/// How a leftover note can be placed after import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoverHow {
    /// Same pitch class, another octave.
    FoldOctave,
    /// Closest track of the same kind.
    Nearest,
}

/// A track that can take a leftover note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoverPlace {
    pub track: TrackIndex,
    pub midi: u8,
    pub how: RecoverHow,
}

/// A book built from a MIDI file, plus the notes that matched no track.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiImport {
    pub book: Book,
    pub unmatched: Vec<UnmatchedNote>,
}

/// One closed note from a Standard MIDI File. Times are microseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNote {
    pub channel: u8,
    pub key: u8,
    pub start: TimeUs,
    pub length: TimeUs,
}

/// Why a shifted note found no track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissKind {
    /// The transposition left the MIDI range 0 through 127.
    OutsideMidi,
    /// Channel 9, and no percussion track has that key.
    Percussion,
    /// Below the lowest note track, or above the highest.
    OutOfRange,
    /// Inside the instrument range, but that pitch is not on the scale.
    NotOnScale,
}

/// One pitch that found no track, with how many notes share it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedPitch {
    pub midi: u8,
    pub channel: u8,
    pub count: usize,
    pub kind: MissKind,
}

/// How the notes of a file sit on a scale after a transposition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFit {
    pub note_count: usize,
    pub matched: usize,
    pub unmatched: usize,
    pub holes: usize,
    pub bass_notes: usize,
    pub bass_on_bass: usize,
    pub lowest: Option<u8>,
    pub highest: Option<u8>,
    pub duration: TimeUs,
    pub pitches: Vec<UnmatchedPitch>,
    pub places: Vec<NotePlace>,
}

/// Where one MIDI note would land on the scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePlace {
    pub channel: u8,
    pub key: u8,
    pub start: TimeUs,
    pub length: TimeUs,
    pub midi: u8,
    pub tracks: Vec<TrackIndex>,
    pub miss: Option<MissKind>,
    pub bass: bool,
}

/// One pipe-stop group, with how many tracks play each pitch class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupCoverage {
    pub name: String,
    pub bass: bool,
    pub class_tracks: [u8; 12],
}

/// Pitch-class coverage of a scale, and the notes of a file after a shift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleCoverage {
    pub groups: Vec<GroupCoverage>,
    pub whole: [u8; 12],
    pub demand: [u16; 12],
}

/// A second group that can play the same pitch as another group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleTarget {
    pub group: String,
    pub shared: usize,
}

/// Matched notes for one transposition, with and without octave folding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeFit {
    pub semitones: i32,
    pub matched: usize,
    pub unmatched: usize,
    pub folded_matched: usize,
    pub bass_on_bass: usize,
    pub bass_notes: usize,
}

/// Choices applied when a MIDI file is placed on a scale.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiImportOptions {
    /// Added to each key before a track is chosen.
    pub semitones: i32,
    /// When a note track is missing, try the same pitch class in another octave.
    pub fold_octaves: bool,
    /// After a note is placed, also punch the same pitch on these groups.
    pub double_groups: Vec<String>,
}

/// Notes, tempo, and length of a MIDI file, without choosing a scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiScan {
    pub notes: Vec<MidiNote>,
    pub duration: TimeUs,
    pub lowest: Option<u8>,
    pub highest: Option<u8>,
    pub channels: Vec<u8>,
    pub percussion_notes: usize,
    /// Sharps (positive) or flats (negative), and whether the key is minor.
    pub key_signature: Option<(i8, bool)>,
}

/// Import a Standard MIDI File.
///
/// `semitones` is added to each note before a track is chosen. Channel 9 matches
/// percussion tracks; every other channel matches note tracks. The first matching
/// track wins. Notes with no track are returned in [`MidiImport::unmatched`].
pub fn import_midi(data: &[u8], scale: &Scale, semitones: i32) -> Result<MidiImport, FormatError> {
    import_midi_with(
        data,
        scale,
        MidiImportOptions {
            semitones,
            fold_octaves: false,
            double_groups: Vec::new(),
        },
    )
}

/// Import a Standard MIDI File with transposition and optional octave folding.
pub fn import_midi_with(
    data: &[u8],
    scale: &Scale,
    options: MidiImportOptions,
) -> Result<MidiImport, FormatError> {
    let collected = collect_midi(data)?;
    let mut book = Book::new(scale.clone(), "");
    for (time, tempo) in collected.tempos {
        book.add_event(
            TimeUs(time),
            Event::Tempo {
                crotchet: TimeUs(i64::try_from(tempo).unwrap_or(i64::MAX)),
            },
        );
    }
    for (time, numerator, denominator) in collected.signatures {
        book.add_event(
            TimeUs(time),
            Event::Signature {
                numerator,
                denominator,
            },
        );
    }
    let mut unmatched = Vec::new();
    let lookup = ScaleLookup::new(scale)?;
    for note in &collected.notes {
        match place_note(&lookup, note, &options) {
            Place::Tracks { tracks, .. } => {
                for track in tracks {
                    book.add_hole(punched_hole(scale, track, note.start, note.length))
                        .map_err(|err| FormatError::message(err.to_string()))?;
                }
            }
            Place::Miss { midi, kind } => unmatched.push(UnmatchedNote {
                midi,
                start: note.start,
                length: note.length,
                channel: note.channel,
                kind,
            }),
        }
    }
    Ok(MidiImport { book, unmatched })
}

/// The hole that makes `track` sound at `start`.
///
/// A book holds the holes that drive the organ. A percussion strikes after its
/// hole starts, by the delay its track defines, so the hole is punched that much
/// earlier. The standard length of the track, when it defines one, replaces
/// `length`. A hole never starts before the book. Other tracks keep both values.
pub fn punched_hole(scale: &Scale, track: TrackIndex, start: TimeUs, length: TimeUs) -> Hole {
    let mut hole = Hole {
        track,
        start,
        length,
    };
    if let Some(TrackDef::Percussion {
        delay,
        length: standard,
        ..
    }) = scale.tracks().get(usize::from(track.0))
    {
        if let Some(delay) = delay {
            hole.start = TimeUs(start.0.saturating_sub(scale.mm_to_time(*delay).0).max(0));
        }
        if let Some(standard) = standard.map(|mm| scale.mm_to_time(mm)) {
            if standard.0 > 0 {
                hole.length = standard;
            }
        }
    }
    hole
}

/// Closed notes of a MIDI file, in the order they end.
pub fn read_midi_notes(data: &[u8]) -> Result<Vec<MidiNote>, FormatError> {
    Ok(collect_midi(data)?.notes)
}

/// Note count, range, and length of a MIDI file.
pub fn scan_midi(data: &[u8]) -> Result<MidiScan, FormatError> {
    let collected = collect_midi(data)?;
    let mut channels: Vec<u8> = collected.notes.iter().map(|note| note.channel).collect();
    channels.sort_unstable();
    channels.dedup();
    let percussion_notes = collected
        .notes
        .iter()
        .filter(|note| note.channel == 9)
        .count();
    Ok(MidiScan {
        duration: collected.duration,
        lowest: collected.lowest,
        highest: collected.highest,
        notes: collected.notes,
        channels,
        percussion_notes,
        key_signature: collected.key_signature,
    })
}

/// Match `notes` to `scale` after `options`. The file itself is not read again.
pub fn fit_midi(notes: &[MidiNote], scale: &Scale, options: MidiImportOptions) -> MidiFit {
    let lookup = ScaleLookup::new(scale).unwrap_or_else(|_| ScaleLookup::empty());
    let bass = bass_flags(notes);
    fit_with_lookup(notes, &lookup, options, true, &bass)
}

fn fit_with_lookup(
    notes: &[MidiNote],
    lookup: &ScaleLookup,
    options: MidiImportOptions,
    keep_places: bool,
    bass: &[bool],
) -> MidiFit {
    let mut matched = 0usize;
    let mut holes = 0usize;
    let mut bass_notes = 0usize;
    let mut bass_on_bass = 0usize;
    let mut pitches: Vec<UnmatchedPitch> = Vec::new();
    let mut places = if keep_places {
        Vec::with_capacity(notes.len())
    } else {
        Vec::new()
    };
    let mut lowest = None;
    let mut highest = None;
    let mut duration = 0i64;
    for (note, is_bass) in notes.iter().zip(bass.iter()) {
        lowest = Some(lowest.map_or(note.key, |low: u8| low.min(note.key)));
        highest = Some(highest.map_or(note.key, |high: u8| high.max(note.key)));
        duration = duration.max(note.start.0.saturating_add(note.length.0));
        if *is_bass {
            bass_notes += 1;
        }
        match place_note(lookup, note, &options) {
            Place::Tracks { tracks, midi } => {
                matched += 1;
                holes += tracks.len();
                if *is_bass && lookup.tracks_on_bass(&tracks) {
                    bass_on_bass += 1;
                }
                if keep_places {
                    places.push(NotePlace {
                        channel: note.channel,
                        key: note.key,
                        start: note.start,
                        length: note.length,
                        midi,
                        tracks,
                        miss: None,
                        bass: *is_bass,
                    });
                }
            }
            Place::Miss { midi, kind } => {
                if keep_places {
                    if let Some(row) = pitches.iter_mut().find(|row| {
                        row.midi == midi && row.channel == note.channel && row.kind == kind
                    }) {
                        row.count += 1;
                    } else {
                        pitches.push(UnmatchedPitch {
                            midi,
                            channel: note.channel,
                            count: 1,
                            kind,
                        });
                    }
                    places.push(NotePlace {
                        channel: note.channel,
                        key: note.key,
                        start: note.start,
                        length: note.length,
                        midi,
                        tracks: Vec::new(),
                        miss: Some(kind),
                        bass: *is_bass,
                    });
                }
            }
        }
    }
    pitches.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then(a.midi.cmp(&b.midi))
            .then(a.channel.cmp(&b.channel))
    });
    let unmatched = notes.len().saturating_sub(matched);
    MidiFit {
        note_count: notes.len(),
        matched,
        unmatched,
        holes,
        bass_notes,
        bass_on_bass,
        lowest,
        highest,
        duration: TimeUs(duration),
        pitches,
        places,
    }
}

/// Score every transposition from `-span` through `span`, best match first.
///
/// Ties keep the smaller shift, then the lower signed shift.
pub fn rank_transpositions(notes: &[MidiNote], scale: &Scale, span: i32) -> Vec<TransposeFit> {
    let span = span.max(0);
    let mut ranked = Vec::new();
    let lookup = ScaleLookup::new(scale).unwrap_or_else(|_| ScaleLookup::empty());
    let bass = bass_flags(notes);
    for semitones in -span..=span {
        let plain = fit_with_lookup(
            notes,
            &lookup,
            MidiImportOptions {
                semitones,
                fold_octaves: false,
                double_groups: Vec::new(),
            },
            false,
            &bass,
        );
        let folded = fit_with_lookup(
            notes,
            &lookup,
            MidiImportOptions {
                semitones,
                fold_octaves: true,
                double_groups: Vec::new(),
            },
            false,
            &bass,
        );
        ranked.push(TransposeFit {
            semitones,
            matched: plain.matched,
            unmatched: plain.unmatched,
            folded_matched: folded.matched,
            bass_on_bass: plain.bass_on_bass,
            bass_notes: plain.bass_notes,
        });
    }
    ranked.sort_by(|a, b| {
        b.matched
            .cmp(&a.matched)
            .then(a.semitones.abs().cmp(&b.semitones.abs()))
            .then(a.semitones.cmp(&b.semitones))
    });
    ranked
}

/// A track that can take `midi` on `channel` when the exact pitch is missing.
///
/// Octave folding is tried first on a note channel. Otherwise the nearest track
/// of the same kind is used. `None` when the scale has no track of that kind,
/// or when the exact pitch already has a track.
pub fn recover_place(scale: &Scale, midi: u8, channel: u8) -> Option<RecoverPlace> {
    let lookup = ScaleLookup::new(scale).ok()?;
    if lookup.find(channel, midi).is_some() {
        return None;
    }
    if channel == 9 {
        return lookup.nearest_drum(midi);
    }
    if let Some(track) = lookup.fold(midi) {
        let placed = lookup.track_midi(track)?;
        return Some(RecoverPlace {
            track,
            midi: placed,
            how: RecoverHow::FoldOctave,
        });
    }
    lookup.nearest_note(midi)
}

/// Write one MIDI track. Pulses per quarter are 1000 and the default tempo is
/// 1_000_000 µs per quarter, so one tick is 1000 µs until a book tempo event.
/// A percussion is written when it strikes: its hole plus the delay of its track.
pub fn export_midi(book: &Book) -> Result<Vec<u8>, FormatError> {
    let scale = book.scale();
    let mut tempos = Vec::new();
    let mut signatures = Vec::new();
    for (_, time, event) in book.events() {
        match event {
            Event::Tempo { crotchet } => {
                if crotchet.0 <= 0 {
                    return Err(FormatError::message("tempo crotchet must be positive"));
                }
                tempos.push((time.0, crotchet.0));
            }
            Event::Signature {
                numerator,
                denominator,
            } => signatures.push((time.0, numerator, denominator)),
            Event::Marker { .. } => {}
        }
    }
    tempos.sort_by_key(|(time, _)| *time);
    let mut collapsed: Vec<(i64, i64)> = Vec::new();
    for (time, tempo) in tempos {
        if let Some(last) = collapsed.last_mut() {
            if last.0 == time {
                *last = (time, tempo);
                continue;
            }
        }
        collapsed.push((time, tempo));
    }
    let points = tempo_points(&collapsed)?;

    let mut out = Vec::new();
    for point in &points {
        out.push(OutEvent {
            tick: point.tick,
            rank: 0,
            kind: OutKind::Tempo(point.tempo),
        });
    }
    for (time, numerator, denominator) in signatures {
        if time < 0 {
            return Err(FormatError::message("signature time is negative"));
        }
        let den_log = den_log(denominator)?;
        out.push(OutEvent {
            tick: us_to_tick(time, &points)?,
            rank: 1,
            kind: OutKind::Signature { numerator, den_log },
        });
    }
    for (_, hole) in book.holes() {
        if hole.start.0 < 0 || hole.length.0 < 0 {
            return Err(FormatError::message("hole time is negative"));
        }
        let Some((channel, key)) = hole_midi(scale, hole.track.0)? else {
            continue;
        };
        let delay = match scale.tracks().get(usize::from(hole.track.0)) {
            Some(TrackDef::Percussion {
                delay: Some(delay), ..
            }) => scale.mm_to_time(*delay).0,
            _ => 0,
        };
        let sounding = hole.start.0.saturating_add(delay).max(0);
        let start = us_to_tick(sounding, &points)?;
        let mut end = us_to_tick(sounding.saturating_add(hole.length.0), &points)?;
        if end < start {
            end = start;
        }
        out.push(OutEvent {
            tick: start,
            rank: 3,
            kind: OutKind::On { channel, key },
        });
        out.push(OutEvent {
            tick: end,
            rank: 2,
            kind: OutKind::Off { channel, key },
        });
    }
    out.sort_by(|a, b| a.tick.cmp(&b.tick).then(a.rank.cmp(&b.rank)));

    let mut track = Vec::new();
    let mut previous = 0i64;
    for event in out {
        let delta = event.tick - previous;
        previous = event.tick;
        track.push(TrackEvent {
            delta: ticks_u28(delta)?,
            kind: event.kind.into_midly()?,
        });
    }
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });

    let smf = Smf {
        header: Header::new(
            MidiFormat::SingleTrack,
            Timing::Metrical(u15::new(EXPORT_PPQ as u16)),
        ),
        tracks: vec![track],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)?;
    Ok(bytes)
}

struct RawEvent {
    tick: u64,
    order: u64,
    track: usize,
    kind: RawKind,
}

#[derive(Clone, Copy)]
enum RawKind {
    Tempo(u64),
    Signature { numerator: u8, denominator: u8 },
    KeySignature { sharps: i8, minor: bool },
    NoteOn { channel: u8, key: u8, vel: u8 },
    NoteOff { channel: u8, key: u8 },
}

fn owned_event(event: &TrackEvent<'_>) -> Option<RawKind> {
    match event.kind {
        TrackEventKind::Midi { channel, message } => match message {
            MidiMessage::NoteOn { key, vel } => Some(RawKind::NoteOn {
                channel: channel.as_int(),
                key: key.as_int(),
                vel: vel.as_int(),
            }),
            MidiMessage::NoteOff { key, .. } => Some(RawKind::NoteOff {
                channel: channel.as_int(),
                key: key.as_int(),
            }),
            _ => None,
        },
        TrackEventKind::Meta(MetaMessage::Tempo(tempo)) => {
            Some(RawKind::Tempo(u64::from(tempo.as_int())))
        }
        TrackEventKind::Meta(MetaMessage::TimeSignature(numerator, den_log, _, _)) => {
            if den_log > 7 {
                return None;
            }
            Some(RawKind::Signature {
                numerator,
                denominator: 1u8 << den_log,
            })
        }
        TrackEventKind::Meta(MetaMessage::KeySignature(sharps, minor)) => {
            Some(RawKind::KeySignature { sharps, minor })
        }
        TrackEventKind::Meta(MetaMessage::Lyric(_))
        | TrackEventKind::Meta(MetaMessage::Text(_)) => None,
        _ => None,
    }
}

struct CollectedMidi {
    notes: Vec<MidiNote>,
    tempos: Vec<(i64, u64)>,
    signatures: Vec<(i64, u8, u8)>,
    duration: TimeUs,
    lowest: Option<u8>,
    highest: Option<u8>,
    key_signature: Option<(i8, bool)>,
}

enum Place {
    Tracks { tracks: Vec<TrackIndex>, midi: u8 },
    Miss { midi: u8, kind: MissKind },
}

fn collect_midi(data: &[u8]) -> Result<CollectedMidi, FormatError> {
    let smf = Smf::parse(data)?;
    let ppq = match smf.header.timing {
        Timing::Metrical(ticks) => u64::from(ticks.as_int()),
        Timing::Timecode(_, _) => {
            return Err(FormatError::message("SMPTE MIDI timing is not supported"));
        }
    };
    if ppq == 0 {
        return Err(FormatError::message("midi pulses per quarter is 0"));
    }

    let mut raw = Vec::new();
    let mut order = 0u64;
    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for event in track {
            tick = tick.saturating_add(u64::from(event.delta.as_int()));
            if let Some(kind) = owned_event(event) {
                raw.push(RawEvent {
                    tick,
                    order,
                    track: track_index,
                    kind,
                });
                order += 1;
            }
        }
    }
    raw.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then(a.order.cmp(&b.order))
            .then(a.track.cmp(&b.track))
    });

    let mut changes: Vec<(u64, u64)> = Vec::new();
    for event in &raw {
        if let RawKind::Tempo(tempo) = event.kind {
            if tempo == 0 {
                return Err(FormatError::message("midi tempo is 0"));
            }
            if let Some(last) = changes.last_mut() {
                if last.0 == event.tick {
                    last.1 = tempo;
                    continue;
                }
            }
            changes.push((event.tick, tempo));
        }
    }

    let mut sink = NoteSink::default();
    let mut tempos = Vec::new();
    let mut signatures = Vec::new();
    let mut key_signature = None;
    for event in &raw {
        let time = tick_to_us(event.tick, &changes, ppq)?;
        match event.kind {
            RawKind::Tempo(tempo) => tempos.push((time, tempo)),
            RawKind::Signature {
                numerator,
                denominator,
            } => signatures.push((time, numerator, denominator)),
            RawKind::KeySignature { sharps, minor } => {
                if key_signature.is_none() {
                    key_signature = Some((sharps, minor));
                }
            }
            RawKind::NoteOn { channel, key, vel } => {
                if vel == 0 {
                    sink.close(channel, key, time);
                } else {
                    sink.open(channel, key, time);
                }
            }
            RawKind::NoteOff { channel, key } => sink.close(channel, key, time),
        }
    }
    Ok(CollectedMidi {
        notes: sink.notes,
        tempos,
        signatures,
        duration: TimeUs(sink.duration),
        lowest: sink.lowest,
        highest: sink.highest,
        key_signature,
    })
}

#[derive(Default)]
struct NoteSink {
    open: HashMap<(u8, u8), VecDeque<i64>>,
    notes: Vec<MidiNote>,
    duration: i64,
    lowest: Option<u8>,
    highest: Option<u8>,
}

impl NoteSink {
    fn open(&mut self, channel: u8, key: u8, time: i64) {
        self.open.entry((channel, key)).or_default().push_back(time);
    }

    fn close(&mut self, channel: u8, key: u8, end: i64) {
        let Some(start) = self
            .open
            .get_mut(&(channel, key))
            .and_then(VecDeque::pop_front)
        else {
            return;
        };
        if end < start {
            return;
        }
        let length = end - start;
        self.duration = self.duration.max(end);
        self.lowest = Some(self.lowest.map_or(key, |low| low.min(key)));
        self.highest = Some(self.highest.map_or(key, |high| high.max(key)));
        self.notes.push(MidiNote {
            channel,
            key,
            start: TimeUs(start),
            length: TimeUs(length),
        });
    }
}

fn place_note(lookup: &ScaleLookup, note: &MidiNote, options: &MidiImportOptions) -> Place {
    let shifted = i32::from(note.key) + options.semitones;
    let Some(midi) = u8::try_from(shifted).ok().filter(|midi| *midi <= 127) else {
        return Place::Miss {
            midi: note.key,
            kind: MissKind::OutsideMidi,
        };
    };
    let mut tracks = Vec::new();
    if let Some(track) = lookup.find(note.channel, midi) {
        tracks.push(track);
    } else if options.fold_octaves && note.channel != 9 {
        if let Some(track) = lookup.fold(midi) {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Place::Miss {
            midi,
            kind: lookup.miss_kind(note.channel, midi),
        };
    }
    if note.channel != 9 {
        let placed = lookup.track_midi(tracks[0]).unwrap_or(midi);
        for group in &options.double_groups {
            if let Some(track) = lookup.group_track(group, placed) {
                if !tracks.contains(&track) {
                    tracks.push(track);
                }
            }
        }
    }
    Place::Tracks { tracks, midi }
}

struct ScaleLookup {
    notes: [Option<TrackIndex>; 128],
    drums: [Option<TrackIndex>; 128],
    groups: HashMap<String, [Option<TrackIndex>; 128]>,
    track_midi: Vec<Option<u8>>,
    track_group: Vec<Option<String>>,
    lowest: Option<u8>,
    highest: Option<u8>,
    bass_group: Option<String>,
}

impl ScaleLookup {
    fn empty() -> Self {
        Self {
            notes: [None; 128],
            drums: [None; 128],
            groups: HashMap::new(),
            track_midi: Vec::new(),
            track_group: Vec::new(),
            lowest: None,
            highest: None,
            bass_group: None,
        }
    }

    fn new(scale: &Scale) -> Result<Self, FormatError> {
        let mut lookup = Self::empty();
        lookup.bass_group = bass_group_name(scale);
        for (index, def) in scale.tracks().iter().enumerate() {
            let track = TrackIndex(
                u16::try_from(index)
                    .map_err(|_| FormatError::message("track index does not fit in u16"))?,
            );
            match def {
                TrackDef::Note {
                    midi,
                    pipe_stop_group,
                } => {
                    lookup.track_midi.push(Some(*midi));
                    lookup.track_group.push(pipe_stop_group.clone());
                    if lookup.notes[usize::from(*midi)].is_none() {
                        lookup.notes[usize::from(*midi)] = Some(track);
                    }
                    lookup.lowest = Some(lookup.lowest.map_or(*midi, |low| low.min(*midi)));
                    lookup.highest = Some(lookup.highest.map_or(*midi, |high| high.max(*midi)));
                    if let Some(group) = pipe_stop_group.as_deref().filter(|name| !name.is_empty())
                    {
                        let slots = lookup
                            .groups
                            .entry(group.to_string())
                            .or_insert([None; 128]);
                        if slots[usize::from(*midi)].is_none() {
                            slots[usize::from(*midi)] = Some(track);
                        }
                    }
                }
                TrackDef::Percussion { midi, .. } => {
                    lookup.track_midi.push(Some(*midi));
                    lookup.track_group.push(None);
                    if lookup.drums[usize::from(*midi)].is_none() {
                        lookup.drums[usize::from(*midi)] = Some(track);
                    }
                }
                _ => {
                    lookup.track_midi.push(None);
                    lookup.track_group.push(None);
                }
            }
        }
        Ok(lookup)
    }

    fn find(&self, channel: u8, midi: u8) -> Option<TrackIndex> {
        let slot = usize::from(midi);
        if channel == 9 {
            self.drums[slot]
        } else {
            self.notes[slot]
        }
    }

    fn fold(&self, midi: u8) -> Option<TrackIndex> {
        for octave in 1..=10 {
            for delta in [-12 * octave, 12 * octave] {
                let next = i32::from(midi) + delta;
                let Ok(key) = u8::try_from(next) else {
                    continue;
                };
                if key > 127 {
                    continue;
                }
                if let Some(track) = self.notes[usize::from(key)] {
                    return Some(track);
                }
            }
        }
        None
    }

    fn group_track(&self, group: &str, midi: u8) -> Option<TrackIndex> {
        self.groups
            .get(group)
            .and_then(|slots| slots[usize::from(midi)])
    }

    fn track_midi(&self, track: TrackIndex) -> Option<u8> {
        self.track_midi.get(usize::from(track.0)).copied().flatten()
    }

    fn miss_kind(&self, channel: u8, midi: u8) -> MissKind {
        if channel == 9 {
            return MissKind::Percussion;
        }
        match (self.lowest, self.highest) {
            (Some(low), Some(high)) if midi < low || midi > high => MissKind::OutOfRange,
            (Some(_), Some(_)) => MissKind::NotOnScale,
            _ => MissKind::OutOfRange,
        }
    }

    fn nearest_note(&self, midi: u8) -> Option<RecoverPlace> {
        nearest_slot(&self.notes, midi).map(|(track, placed)| RecoverPlace {
            track,
            midi: placed,
            how: RecoverHow::Nearest,
        })
    }

    fn nearest_drum(&self, midi: u8) -> Option<RecoverPlace> {
        nearest_slot(&self.drums, midi).map(|(track, placed)| RecoverPlace {
            track,
            midi: placed,
            how: RecoverHow::Nearest,
        })
    }

    fn tracks_on_bass(&self, tracks: &[TrackIndex]) -> bool {
        let Some(group) = self.bass_group.as_deref() else {
            return false;
        };
        tracks.iter().any(|track| {
            self.track_group
                .get(usize::from(track.0))
                .and_then(|name| name.as_deref())
                == Some(group)
        })
    }
}

fn nearest_slot(slots: &[Option<TrackIndex>; 128], midi: u8) -> Option<(TrackIndex, u8)> {
    let mut best: Option<(u8, TrackIndex, u8)> = None;
    for (key, track) in slots.iter().enumerate() {
        let Some(track) = *track else {
            continue;
        };
        let Ok(placed) = u8::try_from(key) else {
            continue;
        };
        let distance = midi.abs_diff(placed);
        let better = match best {
            None => true,
            Some((best_distance, _, best_placed)) => {
                distance < best_distance || (distance == best_distance && placed < best_placed)
            }
        };
        if better {
            best = Some((distance, track, placed));
        }
    }
    best.map(|(_, track, placed)| (track, placed))
}

/// Pitch-class coverage of `scale`, plus how many shifted notes ask for each class.
pub fn scale_coverage(notes: &[MidiNote], scale: &Scale, semitones: i32) -> ScaleCoverage {
    let bass = bass_group_name(scale);
    let mut groups: Vec<GroupCoverage> = Vec::new();
    let mut whole = [0u8; 12];
    for track in scale.tracks() {
        let TrackDef::Note {
            midi,
            pipe_stop_group,
        } = track
        else {
            continue;
        };
        let class = usize::from(*midi % 12);
        whole[class] = whole[class].saturating_add(1);
        let name = pipe_stop_group
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or("");
        if name.is_empty() {
            continue;
        }
        if let Some(row) = groups.iter_mut().find(|row| row.name == name) {
            row.class_tracks[class] = row.class_tracks[class].saturating_add(1);
        } else {
            let mut class_tracks = [0u8; 12];
            class_tracks[class] = 1;
            groups.push(GroupCoverage {
                name: name.to_string(),
                bass: bass.as_deref() == Some(name),
                class_tracks,
            });
        }
    }
    if groups.is_empty() && whole.iter().any(|count| *count > 0) {
        groups.push(GroupCoverage {
            name: scale.name().to_string(),
            bass: false,
            class_tracks: whole,
        });
    }
    let mut demand = [0u16; 12];
    for note in notes {
        if note.channel == 9 {
            continue;
        }
        let shifted = i32::from(note.key) + semitones;
        if let Ok(midi) = u8::try_from(shifted) {
            if midi <= 127 {
                let class = usize::from(midi % 12);
                demand[class] = demand[class].saturating_add(1);
            }
        }
    }
    ScaleCoverage {
        groups,
        whole,
        demand,
    }
}

/// Groups that share at least one pitch with another group.
pub fn double_targets(scale: &Scale) -> Vec<DoubleTarget> {
    let mut pitches: HashMap<u8, Vec<String>> = HashMap::new();
    for track in scale.tracks() {
        let TrackDef::Note {
            midi,
            pipe_stop_group,
        } = track
        else {
            continue;
        };
        let Some(group) = pipe_stop_group.as_deref().filter(|name| !name.is_empty()) else {
            continue;
        };
        pitches.entry(*midi).or_default().push(group.to_string());
    }
    let mut shared: HashMap<String, usize> = HashMap::new();
    for groups in pitches.values() {
        let mut unique = groups.clone();
        unique.sort();
        unique.dedup();
        if unique.len() < 2 {
            continue;
        }
        for group in unique {
            *shared.entry(group).or_insert(0) += 1;
        }
    }
    let mut rows: Vec<DoubleTarget> = shared
        .into_iter()
        .map(|(group, shared)| DoubleTarget { group, shared })
        .collect();
    rows.sort_by(|a, b| a.group.cmp(&b.group));
    rows
}

fn bass_flags(notes: &[MidiNote]) -> Vec<bool> {
    let mut flags = vec![false; notes.len()];
    let mut by_start: HashMap<i64, Vec<usize>> = HashMap::new();
    for (index, note) in notes.iter().enumerate() {
        if note.channel != 9 {
            by_start.entry(note.start.0).or_default().push(index);
        }
    }
    for indexes in by_start.values() {
        let Some(lowest) = indexes
            .iter()
            .copied()
            .min_by_key(|index| notes[*index].key)
        else {
            continue;
        };
        flags[lowest] = true;
    }
    flags
}

fn tick_to_us(tick: u64, changes: &[(u64, u64)], ppq: u64) -> Result<i64, FormatError> {
    let mut us = 0i64;
    let mut previous = 0u64;
    let mut tempo = IMPORT_TEMPO;
    for &(change_tick, new_tempo) in changes {
        if change_tick >= tick {
            break;
        }
        us = us
            .checked_add(mul_div(change_tick - previous, tempo, ppq)?)
            .ok_or_else(|| FormatError::message("midi time overflow"))?;
        tempo = new_tempo;
        previous = change_tick;
    }
    us = us
        .checked_add(mul_div(tick - previous, tempo, ppq)?)
        .ok_or_else(|| FormatError::message("midi time overflow"))?;
    Ok(us)
}

fn mul_div(delta_ticks: u64, tempo: u64, ppq: u64) -> Result<i64, FormatError> {
    let us = (delta_ticks as i128)
        .checked_mul(tempo as i128)
        .ok_or_else(|| FormatError::message("midi time overflow"))?
        / (ppq as i128);
    i64::try_from(us).map_err(|_| FormatError::message("midi time overflow"))
}

struct TempoPoint {
    us: i64,
    tick: i64,
    tempo: i64,
}

fn tempo_points(tempos: &[(i64, i64)]) -> Result<Vec<TempoPoint>, FormatError> {
    let mut points = Vec::new();
    let mut tempo = EXPORT_TEMPO;
    let mut rest = tempos;
    if let Some((0, initial)) = tempos.first().copied() {
        tempo = initial;
        rest = &tempos[1..];
    }
    points.push(TempoPoint {
        us: 0,
        tick: 0,
        tempo,
    });
    for &(time, new_tempo) in rest {
        if new_tempo <= 0 || new_tempo > 0xFF_FFFF {
            return Err(FormatError::message(format!(
                "tempo {new_tempo} does not fit in a MIDI tempo event"
            )));
        }
        let previous = points.last().expect("tempo map starts at 0");
        if time < previous.us {
            return Err(FormatError::message("tempo events are out of order"));
        }
        let tick = previous.tick + (time - previous.us) * EXPORT_PPQ / previous.tempo;
        points.push(TempoPoint {
            us: time,
            tick,
            tempo: new_tempo,
        });
    }
    if points[0].tempo <= 0 || points[0].tempo > 0xFF_FFFF {
        return Err(FormatError::message(
            "tempo does not fit in a MIDI tempo event",
        ));
    }
    Ok(points)
}

fn us_to_tick(time: i64, points: &[TempoPoint]) -> Result<i64, FormatError> {
    if time < 0 {
        return Err(FormatError::message("negative MIDI time"));
    }
    let mut index = 0;
    while index + 1 < points.len() && points[index + 1].us <= time {
        index += 1;
    }
    let point = &points[index];
    Ok(point.tick + (time - point.us) * EXPORT_PPQ / point.tempo)
}

fn hole_midi(scale: &Scale, track: u16) -> Result<Option<(u8, u8)>, FormatError> {
    let Some(def) = scale.tracks().get(usize::from(track)) else {
        return Err(FormatError::message(format!(
            "hole track {track} is outside the scale"
        )));
    };
    Ok(match def {
        TrackDef::Note { midi, .. } => Some((0, *midi)),
        TrackDef::Percussion { midi, .. } => Some((9, *midi)),
        _ => None,
    })
}

fn den_log(denominator: u8) -> Result<u8, FormatError> {
    if denominator > 0 && denominator.is_power_of_two() {
        Ok(denominator.trailing_zeros() as u8)
    } else {
        Err(FormatError::message(format!(
            "time signature denominator {denominator} is not a power of two"
        )))
    }
}

fn ticks_u28(tick: i64) -> Result<u28, FormatError> {
    if tick < 0 || tick > i64::from(u28::max_value().as_int()) {
        return Err(FormatError::message("midi tick is outside 28 bits"));
    }
    Ok(u28::new(tick as u32))
}

struct OutEvent {
    tick: i64,
    rank: u8,
    kind: OutKind,
}

enum OutKind {
    Tempo(i64),
    Signature { numerator: u8, den_log: u8 },
    On { channel: u8, key: u8 },
    Off { channel: u8, key: u8 },
}

impl OutKind {
    fn into_midly(self) -> Result<TrackEventKind<'static>, FormatError> {
        Ok(match self {
            OutKind::Tempo(tempo) => {
                if tempo <= 0 || tempo > 0xFF_FFFF {
                    return Err(FormatError::message(format!(
                        "tempo {tempo} does not fit in a MIDI tempo event"
                    )));
                }
                TrackEventKind::Meta(MetaMessage::Tempo(u24::new(tempo as u32)))
            }
            OutKind::Signature { numerator, den_log } => {
                TrackEventKind::Meta(MetaMessage::TimeSignature(numerator, den_log, 24, 8))
            }
            OutKind::On { channel, key } => TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::NoteOn {
                    key: u7::new(key),
                    vel: u7::new(64),
                },
            },
            OutKind::Off { channel, key } => TrackEventKind::Midi {
                channel: u4::new(channel),
                message: MidiMessage::NoteOff {
                    key: u7::new(key),
                    vel: u7::new(64),
                },
            },
        })
    }
}
