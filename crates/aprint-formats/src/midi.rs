use std::collections::{HashMap, VecDeque};

use midly::num::{u15, u24, u28, u4, u7};
use midly::{
    Format as MidiFormat, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

use crate::{Book, Event, FormatError, Hole, Scale, TimeUs, TrackDef, TrackIndex};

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
}

/// A book built from a MIDI file, plus the notes that matched no track.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiImport {
    pub book: Book,
    pub unmatched: Vec<UnmatchedNote>,
}

/// Import a Standard MIDI File.
///
/// `semitones` is added to each note before a track is chosen. Channel 9 matches
/// percussion tracks; every other channel matches note tracks. The first matching
/// track wins. Notes with no track are returned in [`MidiImport::unmatched`].
pub fn import_midi(data: &[u8], scale: &Scale, semitones: i32) -> Result<MidiImport, FormatError> {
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

    let mut state = ImportState {
        scale,
        semitones,
        book: Book::new(scale.clone(), ""),
        open: HashMap::new(),
        unmatched: Vec::new(),
    };

    for event in &raw {
        let time = tick_to_us(event.tick, &changes, ppq)?;
        match event.kind {
            RawKind::Tempo(tempo) => {
                state.book.add_event(
                    TimeUs(time),
                    Event::Tempo {
                        crotchet: TimeUs(i64::try_from(tempo).unwrap_or(i64::MAX)),
                    },
                );
            }
            RawKind::Signature {
                numerator,
                denominator,
            } => {
                state.book.add_event(
                    TimeUs(time),
                    Event::Signature {
                        numerator,
                        denominator,
                    },
                );
            }
            RawKind::NoteOn { channel, key, vel } => {
                if vel == 0 {
                    state.close_note(channel, key, time)?;
                } else {
                    state
                        .open
                        .entry((channel, key))
                        .or_default()
                        .push_back(time);
                }
            }
            RawKind::NoteOff { channel, key } => state.close_note(channel, key, time)?,
        }
    }
    Ok(MidiImport {
        book: state.book,
        unmatched: state.unmatched,
    })
}

/// Write one MIDI track. Pulses per quarter are 1000 and the default tempo is
/// 1_000_000 µs per quarter, so one tick is 1000 µs until a book tempo event.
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
        let start = us_to_tick(hole.start.0, &points)?;
        let mut end = us_to_tick(hole.start.0 + hole.length.0, &points)?;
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
        TrackEventKind::Meta(MetaMessage::Lyric(_))
        | TrackEventKind::Meta(MetaMessage::Text(_)) => None,
        _ => None,
    }
}

struct ImportState<'a> {
    scale: &'a Scale,
    semitones: i32,
    book: Book,
    open: HashMap<(u8, u8), VecDeque<i64>>,
    unmatched: Vec<UnmatchedNote>,
}

impl ImportState<'_> {
    fn close_note(&mut self, channel: u8, key: u8, end: i64) -> Result<(), FormatError> {
        let Some(start) = self
            .open
            .get_mut(&(channel, key))
            .and_then(VecDeque::pop_front)
        else {
            return Ok(());
        };
        if end < start {
            return Ok(());
        }
        let length = end - start;
        let shifted = i32::from(key) + self.semitones;
        let Some(midi) = u8::try_from(shifted).ok().filter(|midi| *midi <= 127) else {
            self.unmatched.push(UnmatchedNote {
                midi: key,
                start: TimeUs(start),
                length: TimeUs(length),
            });
            return Ok(());
        };
        match find_track(self.scale, channel, midi)? {
            Some(track) => {
                self.book
                    .add_hole(Hole {
                        track,
                        start: TimeUs(start),
                        length: TimeUs(length),
                    })
                    .map_err(|err| FormatError::message(err.to_string()))?;
            }
            None => self.unmatched.push(UnmatchedNote {
                midi,
                start: TimeUs(start),
                length: TimeUs(length),
            }),
        }
        Ok(())
    }
}

fn find_track(scale: &Scale, channel: u8, midi: u8) -> Result<Option<TrackIndex>, FormatError> {
    for (index, def) in scale.tracks().iter().enumerate() {
        let matches = match def {
            TrackDef::Percussion {
                midi: track_midi, ..
            } => channel == 9 && *track_midi == midi,
            TrackDef::Note {
                midi: track_midi, ..
            } => channel != 9 && *track_midi == midi,
            _ => false,
        };
        if matches {
            let index = u16::try_from(index)
                .map_err(|_| FormatError::message("track index does not fit in u16"))?;
            return Ok(Some(TrackIndex(index)));
        }
    }
    Ok(None)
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
