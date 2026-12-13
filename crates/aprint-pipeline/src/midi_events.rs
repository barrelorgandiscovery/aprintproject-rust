//! Note events from a Standard MIDI File, without choosing an instrument.

use std::collections::{HashMap, VecDeque};

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

/// One note, in the same microseconds a book uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteEvent {
    pub channel: u8,
    pub note: u8,
    pub start_us: i64,
    pub length_us: i64,
    pub velocity: u8,
}

const IMPORT_TEMPO: u64 = 500_000;

pub fn read_midi_notes(data: &[u8]) -> Result<Vec<NoteEvent>, String> {
    let smf = Smf::parse(data).map_err(|err| err.to_string())?;
    let ppq = match smf.header.timing {
        Timing::Metrical(ticks) => u64::from(ticks.as_int()),
        Timing::Timecode(_, _) => return Err("SMPTE MIDI timing is not supported".into()),
    };
    if ppq == 0 {
        return Err("midi pulses per quarter is 0".into());
    }

    let mut raw = Vec::new();
    let mut order = 0u64;
    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for event in track {
            tick = tick.saturating_add(u64::from(event.delta.as_int()));
            if let Some(kind) = owned(event) {
                raw.push(Raw {
                    tick,
                    order,
                    track: track_index,
                    kind,
                });
                order += 1;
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

    let mut open: HashMap<(u8, u8), VecDeque<(i64, u8)>> = HashMap::new();
    let mut notes = Vec::new();
    for event in &raw {
        let time = tick_to_us(event.tick, &changes, ppq)?;
        match event.kind {
            RawKind::NoteOn { channel, key, vel } if vel > 0 => {
                open.entry((channel, key))
                    .or_default()
                    .push_back((time, vel));
            }
            RawKind::NoteOn { channel, key, .. } | RawKind::NoteOff { channel, key } => {
                let Some((start, velocity)) =
                    open.get_mut(&(channel, key)).and_then(VecDeque::pop_front)
                else {
                    continue;
                };
                if time < start {
                    continue;
                }
                notes.push(NoteEvent {
                    channel,
                    note: key,
                    start_us: start,
                    length_us: time - start,
                    velocity,
                });
            }
            RawKind::Tempo(_) => {}
        }
    }
    Ok(notes)
}

struct Raw {
    tick: u64,
    order: u64,
    track: usize,
    kind: RawKind,
}

#[derive(Clone, Copy)]
enum RawKind {
    Tempo(u64),
    NoteOn { channel: u8, key: u8, vel: u8 },
    NoteOff { channel: u8, key: u8 },
}

fn owned(event: &TrackEvent<'_>) -> Option<RawKind> {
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
        _ => None,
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
