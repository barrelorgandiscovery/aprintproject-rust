//! A Standard MIDI File, including KAR karaoke text, without choosing an instrument.
//!
//! `.mid`, `.midi`, and `.kar` are the same container. KAR files store the words
//! as text or lyric meta events. Note times are microseconds, the unit a book uses.

use std::collections::{HashMap, VecDeque};

use midly::num::{u24, u28, u4, u7};
#[cfg(test)]
use midly::Header;
use midly::{Format, MetaMessage, MidiMessage, Smf, SmpteTime, Timing, TrackEvent, TrackEventKind};

/// One note, in the same microseconds a book uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteEvent {
    pub channel: u8,
    pub note: u8,
    pub start_us: i64,
    pub length_us: i64,
    pub velocity: u8,
    /// SMF track index, from 0. This is the track of the note-on.
    pub track: u16,
}

/// A text or lyric meta event, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LyricEvent {
    pub start_us: i64,
    pub text: String,
    pub kind: LyricKind,
    pub track: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LyricKind {
    Text,
    Lyric,
}

impl LyricKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Lyric => "lyric",
        }
    }
}

/// A tempo meta event. `crotchet_us` is microseconds per quarter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TempoEvent {
    pub start_us: i64,
    pub crotchet_us: i64,
}

/// A time-signature meta event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SignatureEvent {
    pub start_us: i64,
    pub numerator: u8,
    pub denominator: u8,
}

/// One MIDI file a script can read, retitle through its lyrics, and write.
#[derive(Clone, Debug)]
pub(crate) struct MidiFile {
    bytes: Vec<u8>,
    notes: Vec<NoteEvent>,
    lyrics: Vec<LyricEvent>,
    tempos: Vec<TempoEvent>,
    signatures: Vec<SignatureEvent>,
    title: String,
    karaoke: bool,
    format: u8,
    track_count: usize,
    /// `Some` replaces that lyric on write. `None` keeps the original bytes.
    replacements: Vec<Option<String>>,
}

const IMPORT_TEMPO: u64 = 500_000;

pub fn read_midi_notes(data: &[u8]) -> Result<Vec<NoteEvent>, String> {
    Ok(read_midi(data)?.notes)
}

pub(crate) fn read_midi(data: &[u8]) -> Result<MidiFile, String> {
    let smf = Smf::parse(data).map_err(|err| err.to_string())?;
    let ppq = match smf.header.timing {
        Timing::Metrical(ticks) => u64::from(ticks.as_int()),
        Timing::Timecode(_, _) => return Err("SMPTE MIDI timing is not supported".into()),
    };
    if ppq == 0 {
        return Err("midi pulses per quarter is 0".into());
    }

    let mut raw = Vec::new();
    let mut lyrics_at = Vec::new();
    let mut signatures_at = Vec::new();
    let mut order = 0u64;
    let mut karaoke = false;
    let mut title_from_tag: Option<String> = None;
    let mut title_from_track: Option<String> = None;

    for (track_index, track) in smf.tracks.iter().enumerate() {
        let track_index =
            u16::try_from(track_index).map_err(|_| "midi track does not fit".to_string())?;
        let mut tick = 0u64;
        for event in track {
            tick = tick.saturating_add(u64::from(event.delta.as_int()));
            match event.kind {
                TrackEventKind::Midi { channel, message } => match message {
                    MidiMessage::NoteOn { key, vel } => {
                        raw.push(Raw {
                            tick,
                            order,
                            track: track_index,
                            kind: RawKind::NoteOn {
                                channel: channel.as_int(),
                                key: key.as_int(),
                                vel: vel.as_int(),
                            },
                        });
                        order += 1;
                    }
                    MidiMessage::NoteOff { key, .. } => {
                        raw.push(Raw {
                            tick,
                            order,
                            track: track_index,
                            kind: RawKind::NoteOff {
                                channel: channel.as_int(),
                                key: key.as_int(),
                            },
                        });
                        order += 1;
                    }
                    _ => {}
                },
                TrackEventKind::Meta(MetaMessage::Tempo(tempo)) => {
                    raw.push(Raw {
                        tick,
                        order,
                        track: track_index,
                        kind: RawKind::Tempo(u64::from(tempo.as_int())),
                    });
                    order += 1;
                }
                TrackEventKind::Meta(MetaMessage::TimeSignature(numerator, den_log, _, _)) => {
                    if den_log <= 7 {
                        signatures_at.push((tick, numerator, 1u8 << den_log));
                    }
                }
                TrackEventKind::Meta(MetaMessage::Text(bytes)) => {
                    let text = decode(bytes);
                    if is_tag(&text, b'K') {
                        karaoke = true;
                    }
                    if title_from_tag.is_none() {
                        if let Some(rest) = tag_value(&text, b'T') {
                            if !rest.is_empty() {
                                title_from_tag = Some(rest.to_string());
                            }
                        }
                    }
                    lyrics_at.push(PendingLyric {
                        tick,
                        track: track_index,
                        kind: LyricKind::Text,
                        text,
                    });
                }
                TrackEventKind::Meta(MetaMessage::Lyric(bytes)) => {
                    karaoke = true;
                    lyrics_at.push(PendingLyric {
                        tick,
                        track: track_index,
                        kind: LyricKind::Lyric,
                        text: decode(bytes),
                    });
                }
                TrackEventKind::Meta(MetaMessage::TrackName(bytes))
                    if title_from_track.is_none() =>
                {
                    let name = decode(bytes);
                    if !name.is_empty() {
                        title_from_track = Some(name);
                    }
                }
                _ => {}
            }
        }
    }

    raw.sort_by(|left, right| {
        left.tick
            .cmp(&right.tick)
            .then(left.order.cmp(&right.order))
            .then(left.track.cmp(&right.track))
    });

    let mut changes: Vec<(u64, u64)> = Vec::new();
    for event in &raw {
        if let RawKind::Tempo(tempo) = event.kind {
            if tempo == 0 {
                return Err("midi tempo is 0".into());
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

    let mut open: SoundingNotes = HashMap::new();
    let mut notes = Vec::new();
    for event in &raw {
        let time = tick_to_us(event.tick, &changes, ppq)?;
        match event.kind {
            RawKind::NoteOn { channel, key, vel } if vel > 0 => {
                open.entry((channel, key)).or_default().push_back(Sounding {
                    start_us: time,
                    velocity: vel,
                    track: event.track,
                });
            }
            RawKind::NoteOn { channel, key, .. } | RawKind::NoteOff { channel, key } => {
                let Some(sounding) = open.get_mut(&(channel, key)).and_then(VecDeque::pop_front)
                else {
                    continue;
                };
                if time < sounding.start_us {
                    continue;
                }
                notes.push(NoteEvent {
                    channel,
                    note: key,
                    start_us: sounding.start_us,
                    length_us: time - sounding.start_us,
                    velocity: sounding.velocity,
                    track: sounding.track,
                });
            }
            RawKind::Tempo(_) => {}
        }
    }

    let mut tempos = Vec::new();
    for &(tick, tempo) in &changes {
        tempos.push(TempoEvent {
            start_us: tick_to_us(tick, &changes, ppq)?,
            crotchet_us: i64::try_from(tempo).map_err(|_| "midi tempo does not fit".to_string())?,
        });
    }
    let mut signatures = Vec::new();
    for (tick, numerator, denominator) in signatures_at {
        signatures.push(SignatureEvent {
            start_us: tick_to_us(tick, &changes, ppq)?,
            numerator,
            denominator,
        });
    }

    let lyric_count = lyrics_at.len();
    let mut lyrics = Vec::with_capacity(lyric_count);
    for lyric in lyrics_at {
        lyrics.push(LyricEvent {
            start_us: tick_to_us(lyric.tick, &changes, ppq)?,
            text: lyric.text,
            kind: lyric.kind,
            track: lyric.track,
        });
    }

    Ok(MidiFile {
        bytes: data.to_vec(),
        notes,
        lyrics,
        tempos,
        signatures,
        title: title_from_tag.or(title_from_track).unwrap_or_default(),
        karaoke,
        format: format_code(smf.header.format),
        track_count: smf.tracks.len(),
        replacements: vec![None; lyric_count],
    })
}

impl MidiFile {
    pub(crate) fn notes(&self) -> &[NoteEvent] {
        &self.notes
    }

    pub(crate) fn lyrics(&self) -> &[LyricEvent] {
        &self.lyrics
    }

    pub(crate) fn tempos(&self) -> &[TempoEvent] {
        &self.tempos
    }

    pub(crate) fn signatures(&self) -> &[SignatureEvent] {
        &self.signatures
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn karaoke(&self) -> bool {
        self.karaoke
    }

    pub(crate) fn format(&self) -> u8 {
        self.format
    }

    pub(crate) fn track_count(&self) -> usize {
        self.track_count
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// A new file with lyric texts replaced. The array is one string per lyric, in [`Self::lyrics`] order.
    pub(crate) fn with_lyrics(&self, texts: Vec<String>) -> Result<Self, String> {
        if texts.len() != self.lyrics.len() {
            return Err(format!(
                "lyric list has {} lines and the file has {}",
                texts.len(),
                self.lyrics.len()
            ));
        }
        let mut next = self.clone();
        for (index, text) in texts.into_iter().enumerate() {
            if text != next.lyrics[index].text {
                next.lyrics[index].text = text.clone();
                next.replacements[index] = Some(text);
            }
        }
        let tagged = next.lyrics.iter().find_map(|lyric| match lyric.kind {
            LyricKind::Text => tag_value(&lyric.text, b'T')
                .filter(|rest| !rest.is_empty())
                .map(str::to_owned),
            LyricKind::Lyric => None,
        });
        if let Some(rest) = tagged {
            next.title = rest;
        }
        next.karaoke = next.lyrics.iter().any(|lyric| match lyric.kind {
            LyricKind::Lyric => true,
            LyricKind::Text => is_tag(&lyric.text, b'K'),
        });
        Ok(next)
    }

    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>, String> {
        if self.replacements.iter().all(Option::is_none) {
            return Ok(self.bytes.clone());
        }
        rewrite(&self.bytes, &self.replacements)
    }
}

struct Sounding {
    start_us: i64,
    velocity: u8,
    track: u16,
}

type SoundingNotes = HashMap<(u8, u8), VecDeque<Sounding>>;

struct PendingLyric {
    tick: u64,
    track: u16,
    kind: LyricKind,
    text: String,
}

struct Raw {
    tick: u64,
    order: u64,
    track: u16,
    kind: RawKind,
}

#[derive(Clone, Copy)]
enum RawKind {
    Tempo(u64),
    NoteOn { channel: u8, key: u8, vel: u8 },
    NoteOff { channel: u8, key: u8 },
}

fn decode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn is_tag(text: &str, letter: u8) -> bool {
    let bytes = text.trim_start().as_bytes();
    bytes.len() >= 2 && bytes[0] == b'@' && bytes[1].eq_ignore_ascii_case(&letter)
}

fn tag_value(text: &str, letter: u8) -> Option<&str> {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'@' && bytes[1].eq_ignore_ascii_case(&letter) {
        Some(trimmed[2..].trim())
    } else {
        None
    }
}

fn format_code(format: Format) -> u8 {
    match format {
        Format::SingleTrack => 0,
        Format::Parallel => 1,
        Format::Sequential => 2,
    }
}

fn tick_to_us(tick: u64, changes: &[(u64, u64)], ppq: u64) -> Result<i64, String> {
    let mut us = 0i64;
    let mut previous = 0u64;
    let mut tempo = IMPORT_TEMPO;
    for &(change_tick, new_tempo) in changes {
        if change_tick >= tick {
            break;
        }
        us = us
            .checked_add(mul_div(change_tick - previous, tempo, ppq)?)
            .ok_or_else(|| "midi time overflow".to_string())?;
        tempo = new_tempo;
        previous = change_tick;
    }
    us = us
        .checked_add(mul_div(tick - previous, tempo, ppq)?)
        .ok_or_else(|| "midi time overflow".to_string())?;
    Ok(us)
}

fn mul_div(delta_ticks: u64, tempo: u64, ppq: u64) -> Result<i64, String> {
    let us = (delta_ticks as i128)
        .checked_mul(tempo as i128)
        .ok_or_else(|| "midi time overflow".to_string())?
        / (ppq as i128);
    i64::try_from(us).map_err(|_| "midi time overflow".to_string())
}

fn rewrite(bytes: &[u8], replacements: &[Option<String>]) -> Result<Vec<u8>, String> {
    let smf = Smf::parse(bytes).map_err(|err| err.to_string())?;
    let mut lyric_index = 0usize;
    let mut owned = Vec::with_capacity(smf.tracks.len());
    for track in &smf.tracks {
        let mut events = Vec::with_capacity(track.len());
        for event in track {
            events.push(OwnedEvent {
                delta: event.delta,
                kind: own_kind(&event.kind, &mut lyric_index, replacements)?,
            });
        }
        owned.push(events);
    }
    if lyric_index != replacements.len() {
        return Err("could not rewrite lyrics".into());
    }
    let tracks: Vec<Vec<TrackEvent<'_>>> = owned
        .iter()
        .map(|track| track.iter().map(OwnedEvent::to_midly).collect())
        .collect();
    let out = Smf {
        header: smf.header,
        tracks,
    };
    let mut written = Vec::new();
    out.write_std(&mut written).map_err(|err| err.to_string())?;
    Ok(written)
}

struct OwnedEvent {
    delta: u28,
    kind: OwnedKind,
}

enum OwnedKind {
    Midi { channel: u4, message: MidiMessage },
    SysEx(Vec<u8>),
    Escape(Vec<u8>),
    Meta(OwnedMeta),
}

enum OwnedMeta {
    TrackNumber(Option<u16>),
    Text(Vec<u8>),
    Copyright(Vec<u8>),
    TrackName(Vec<u8>),
    InstrumentName(Vec<u8>),
    Lyric(Vec<u8>),
    Marker(Vec<u8>),
    CuePoint(Vec<u8>),
    ProgramName(Vec<u8>),
    DeviceName(Vec<u8>),
    MidiChannel(u4),
    MidiPort(u7),
    EndOfTrack,
    Tempo(u24),
    SmpteOffset(SmpteTime),
    TimeSignature(u8, u8, u8, u8),
    KeySignature(i8, bool),
    SequencerSpecific(Vec<u8>),
    Unknown(u8, Vec<u8>),
}

impl OwnedEvent {
    fn to_midly(&self) -> TrackEvent<'_> {
        TrackEvent {
            delta: self.delta,
            kind: self.kind.to_midly(),
        }
    }
}

impl OwnedKind {
    fn to_midly(&self) -> TrackEventKind<'_> {
        match self {
            Self::Midi { channel, message } => TrackEventKind::Midi {
                channel: *channel,
                message: *message,
            },
            Self::SysEx(data) => TrackEventKind::SysEx(data),
            Self::Escape(data) => TrackEventKind::Escape(data),
            Self::Meta(meta) => TrackEventKind::Meta(meta.to_midly()),
        }
    }
}

impl OwnedMeta {
    fn to_midly(&self) -> MetaMessage<'_> {
        match self {
            Self::TrackNumber(value) => MetaMessage::TrackNumber(*value),
            Self::Text(data) => MetaMessage::Text(data),
            Self::Copyright(data) => MetaMessage::Copyright(data),
            Self::TrackName(data) => MetaMessage::TrackName(data),
            Self::InstrumentName(data) => MetaMessage::InstrumentName(data),
            Self::Lyric(data) => MetaMessage::Lyric(data),
            Self::Marker(data) => MetaMessage::Marker(data),
            Self::CuePoint(data) => MetaMessage::CuePoint(data),
            Self::ProgramName(data) => MetaMessage::ProgramName(data),
            Self::DeviceName(data) => MetaMessage::DeviceName(data),
            Self::MidiChannel(value) => MetaMessage::MidiChannel(*value),
            Self::MidiPort(value) => MetaMessage::MidiPort(*value),
            Self::EndOfTrack => MetaMessage::EndOfTrack,
            Self::Tempo(value) => MetaMessage::Tempo(*value),
            Self::SmpteOffset(value) => MetaMessage::SmpteOffset(*value),
            Self::TimeSignature(numerator, den_log, clocks, notes) => {
                MetaMessage::TimeSignature(*numerator, *den_log, *clocks, *notes)
            }
            Self::KeySignature(sharps, minor) => MetaMessage::KeySignature(*sharps, *minor),
            Self::SequencerSpecific(data) => MetaMessage::SequencerSpecific(data),
            Self::Unknown(kind, data) => MetaMessage::Unknown(*kind, data),
        }
    }
}

fn own_kind(
    kind: &TrackEventKind<'_>,
    lyric_index: &mut usize,
    replacements: &[Option<String>],
) -> Result<OwnedKind, String> {
    Ok(match kind {
        TrackEventKind::Midi { channel, message } => OwnedKind::Midi {
            channel: *channel,
            message: *message,
        },
        TrackEventKind::SysEx(data) => OwnedKind::SysEx(data.to_vec()),
        TrackEventKind::Escape(data) => OwnedKind::Escape(data.to_vec()),
        TrackEventKind::Meta(meta) => OwnedKind::Meta(own_meta(meta, lyric_index, replacements)?),
    })
}

fn own_meta(
    meta: &MetaMessage<'_>,
    lyric_index: &mut usize,
    replacements: &[Option<String>],
) -> Result<OwnedMeta, String> {
    Ok(match meta {
        MetaMessage::TrackNumber(value) => OwnedMeta::TrackNumber(*value),
        MetaMessage::Text(data) => OwnedMeta::Text(replaced(data, lyric_index, replacements)?),
        MetaMessage::Copyright(data) => OwnedMeta::Copyright(data.to_vec()),
        MetaMessage::TrackName(data) => OwnedMeta::TrackName(data.to_vec()),
        MetaMessage::InstrumentName(data) => OwnedMeta::InstrumentName(data.to_vec()),
        MetaMessage::Lyric(data) => OwnedMeta::Lyric(replaced(data, lyric_index, replacements)?),
        MetaMessage::Marker(data) => OwnedMeta::Marker(data.to_vec()),
        MetaMessage::CuePoint(data) => OwnedMeta::CuePoint(data.to_vec()),
        MetaMessage::ProgramName(data) => OwnedMeta::ProgramName(data.to_vec()),
        MetaMessage::DeviceName(data) => OwnedMeta::DeviceName(data.to_vec()),
        MetaMessage::MidiChannel(value) => OwnedMeta::MidiChannel(*value),
        MetaMessage::MidiPort(value) => OwnedMeta::MidiPort(*value),
        MetaMessage::EndOfTrack => OwnedMeta::EndOfTrack,
        MetaMessage::Tempo(value) => OwnedMeta::Tempo(*value),
        MetaMessage::SmpteOffset(value) => OwnedMeta::SmpteOffset(*value),
        MetaMessage::TimeSignature(numerator, den_log, clocks, notes) => {
            OwnedMeta::TimeSignature(*numerator, *den_log, *clocks, *notes)
        }
        MetaMessage::KeySignature(sharps, minor) => OwnedMeta::KeySignature(*sharps, *minor),
        MetaMessage::SequencerSpecific(data) => OwnedMeta::SequencerSpecific(data.to_vec()),
        MetaMessage::Unknown(kind, data) => OwnedMeta::Unknown(*kind, data.to_vec()),
    })
}

fn replaced(
    original: &[u8],
    lyric_index: &mut usize,
    replacements: &[Option<String>],
) -> Result<Vec<u8>, String> {
    let index = *lyric_index;
    *lyric_index += 1;
    match replacements.get(index) {
        Some(Some(text)) => Ok(text.as_bytes().to_vec()),
        Some(None) => Ok(original.to_vec()),
        None => Err("could not rewrite lyrics".into()),
    }
}

#[cfg(test)]
pub(crate) fn sample_kar() -> Vec<u8> {
    use midly::num::{u15, u7};
    let channel = u4::new(0);
    let track = vec![
        meta(0, MetaMessage::TrackName(b"Piano")),
        meta(0, MetaMessage::Tempo(u24::new(500_000))),
        meta(0, MetaMessage::TimeSignature(4, 2, 24, 8)),
        meta(0, MetaMessage::Text(b"@KMIDI KARAOKE FILE")),
        meta(0, MetaMessage::Text(b"@THello")),
        meta(0, MetaMessage::Text(b"Hel")),
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Midi {
                channel,
                message: MidiMessage::ProgramChange {
                    program: u7::new(12),
                },
            },
        },
        note_on(0, channel, 60),
        meta(240, MetaMessage::Lyric(b"lo")),
        note_off(240, channel, 60),
        note_on(0, channel, 61),
        note_off(480, channel, 61),
        meta(0, MetaMessage::EndOfTrack),
    ];
    let smf = Smf {
        header: Header::new(Format::Parallel, Timing::Metrical(u15::new(480))),
        tracks: vec![track, vec![meta(0, MetaMessage::EndOfTrack)]],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

#[cfg(test)]
fn meta(delta: u32, message: MetaMessage<'static>) -> TrackEvent<'static> {
    TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Meta(message),
    }
}

#[cfg(test)]
fn note_on(delta: u32, channel: u4, key: u8) -> TrackEvent<'static> {
    use midly::num::u7;
    TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel,
            message: MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(80),
            },
        },
    }
}

#[cfg(test)]
fn note_off(delta: u32, channel: u4, key: u8) -> TrackEvent<'static> {
    use midly::num::u7;
    TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel,
            message: MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(0),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kar_file_exposes_notes_words_and_the_title() {
        let bytes = sample_kar();
        let song = read_midi(&bytes).expect("read");
        assert_eq!(song.title(), "Hello");
        assert!(song.karaoke());
        assert_eq!(song.format(), 1);
        assert_eq!(song.track_count(), 2);
        assert_eq!(song.notes().len(), 2);
        assert_eq!(
            song.notes()[0],
            NoteEvent {
                channel: 0,
                note: 60,
                start_us: 0,
                length_us: 500_000,
                velocity: 80,
                track: 0,
            }
        );
        assert_eq!(song.notes()[1].note, 61);
        assert_eq!(song.notes()[1].start_us, 500_000);
        assert_eq!(song.notes()[1].length_us, 500_000);
        assert_eq!(song.lyrics().len(), 4);
        assert_eq!(song.lyrics()[0].text, "@KMIDI KARAOKE FILE");
        assert_eq!(song.lyrics()[0].kind, LyricKind::Text);
        assert_eq!(song.lyrics()[2].text, "Hel");
        assert_eq!(song.lyrics()[3].text, "lo");
        assert_eq!(song.lyrics()[3].kind, LyricKind::Lyric);
        assert_eq!(song.lyrics()[3].start_us, 250_000);
        assert_eq!(
            song.tempos(),
            &[TempoEvent {
                start_us: 0,
                crotchet_us: 500_000
            }]
        );
        assert_eq!(
            song.signatures(),
            &[SignatureEvent {
                start_us: 0,
                numerator: 4,
                denominator: 4,
            }]
        );
        assert_eq!(song.to_bytes().expect("bytes"), bytes);
    }

    #[test]
    fn replacing_one_lyric_keeps_the_notes_and_the_program() {
        let bytes = sample_kar();
        let song = read_midi(&bytes).expect("read");
        let same: Vec<String> = song
            .lyrics()
            .iter()
            .map(|lyric| lyric.text.clone())
            .collect();
        assert_eq!(
            song.with_lyrics(same)
                .expect("same")
                .to_bytes()
                .expect("bytes"),
            bytes
        );
        let err = song.with_lyrics(vec!["only".into()]).expect_err("count");
        assert!(err.contains("lyric list has 1"), "{err}");

        let mut texts: Vec<String> = song
            .lyrics()
            .iter()
            .map(|lyric| lyric.text.clone())
            .collect();
        texts[2] = "Bon".into();
        let edited = song.with_lyrics(texts).expect("edit");
        assert_eq!(edited.lyrics()[2].text, "Bon");
        assert_eq!(edited.title(), "Hello");
        let written = edited.to_bytes().expect("write");
        let again = read_midi(&written).expect("reread");
        assert_eq!(again.lyrics()[2].text, "Bon");
        assert_eq!(again.notes(), song.notes());
        let smf = Smf::parse(&written).expect("parse");
        assert!(smf.tracks[0].iter().any(|event| matches!(
            event.kind,
            TrackEventKind::Midi {
                message: MidiMessage::ProgramChange { program },
                ..
            } if program.as_int() == 12
        )));
    }

    #[test]
    fn an_unchanged_lossy_lyric_keeps_its_original_bytes() {
        use midly::num::u15;
        let track = vec![
            meta(0, MetaMessage::Text(&[0xE9])),
            meta(0, MetaMessage::EndOfTrack),
        ];
        let smf = Smf {
            header: Header::new(Format::SingleTrack, Timing::Metrical(u15::new(480))),
            tracks: vec![track],
        };
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).unwrap();
        let song = read_midi(&bytes).expect("read");
        assert_eq!(song.lyrics()[0].text, "\u{FFFD}");
        let shown = vec![song.lyrics()[0].text.clone()];
        assert_eq!(
            song.with_lyrics(shown)
                .expect("same")
                .to_bytes()
                .expect("bytes"),
            bytes
        );
    }
}
