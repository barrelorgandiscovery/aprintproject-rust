//! Registration, as the Java book computes it before rendering.
//!
//! A register-start hole latches its pipe stop on. The hole ending does not
//! turn the stop off. A register-reset hole turns off the stops in its group
//! that are not held down at that moment. While a reset hole is held, a start
//! hole that ends clears that whole group. The new registration is heard only
//! after its start, so a note that begins on the same microsecond still uses
//! the previous stops.
//!
//! Every note also plays `DEFAULT` and its group's `{group}-DEFAULT`. An open
//! stop adds `{group}-{stop}`. Those names are the SoundFont programs, in the
//! order the Java sound bank assigns them. Program 9 and above skip MIDI
//! channel 9, which stays the drum channel.

use std::collections::{BTreeMap, BTreeSet};

use aprint_kernel::{Book, Mm, Scale, TrackDef};

/// MIDI channel for a SoundFont program. Channel 9 is reserved for drums.
pub(crate) fn channel_for(program: u16) -> u8 {
    let program = u8::try_from(program).unwrap_or(127);
    if program >= 9 {
        program.saturating_add(1)
    } else {
        program
    }
}

/// Program numbers for one scale, including names that have no samples yet.
#[derive(Clone, Debug)]
pub struct PresetMap {
    programs: BTreeMap<String, u16>,
    drum_program: u16,
}

impl PresetMap {
    pub fn from_scale(scale: &Scale) -> Self {
        let mut programs = BTreeMap::new();
        let mut next = 0u16;
        programs.insert("DEFAULT".to_string(), next);
        next = next.saturating_add(1);
        for group in scale.pipe_stops() {
            programs.insert(format!("{}-DEFAULT", group.name), next);
            next = next.saturating_add(1);
            for stop in &group.stops {
                if stop.register_controlled {
                    programs.insert(format!("{}-{}", group.name, stop.name), next);
                    next = next.saturating_add(1);
                }
            }
        }
        Self {
            programs,
            drum_program: next,
        }
    }

    pub fn program(&self, key: &str) -> Option<u16> {
        self.programs.get(key).copied()
    }

    pub fn drum_program(&self) -> u16 {
        self.drum_program
    }
}

#[derive(Clone, Debug)]
struct Section {
    start: i64,
    stops: BTreeSet<(String, String)>,
}

/// Latched stops for one book.
#[derive(Clone, Debug)]
pub(crate) struct Registration {
    sections: Vec<Section>,
    map: PresetMap,
}

impl Registration {
    pub(crate) fn parse(book: &Book) -> Self {
        let scale = book.scale();
        let mut events = Vec::new();
        for (_id, hole) in book.holes() {
            let Some(def) = scale.tracks().get(hole.track.0 as usize) else {
                continue;
            };
            let (delay, kind) = match def {
                TrackDef::RegisterStart {
                    group, stop, delay, ..
                } => (
                    *delay,
                    EventKind::Start {
                        group: group.clone(),
                        stop: stop.clone(),
                    },
                ),
                TrackDef::RegisterReset { group, delay, .. } => (
                    *delay,
                    EventKind::Reset {
                        group: group.clone(),
                    },
                ),
                _ => continue,
            };
            let start = hole.start.0.saturating_add(delay_us(scale, delay));
            let end = start.saturating_add(hole.length.0);
            events.push(Event {
                time: start,
                begin: true,
                kind: kind.clone(),
                track: hole.track.0,
            });
            events.push(Event {
                time: end,
                begin: false,
                kind,
                track: hole.track.0,
            });
        }
        events.sort_by(|left, right| {
            left.time
                .cmp(&right.time)
                .then_with(|| left.kind.reset().cmp(&right.kind.reset()))
                .then_with(|| right.begin.cmp(&left.begin))
                .then_with(|| left.track.cmp(&right.track))
        });

        let mut latched: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut held_starts: BTreeSet<(String, String)> = BTreeSet::new();
        let mut held_resets: BTreeSet<String> = BTreeSet::new();
        let mut global_reset = false;
        let mut sections = Vec::new();
        let mut index = 0;
        while index < events.len() {
            let time = events[index].time;
            while index < events.len() && events[index].time == time {
                apply(
                    scale,
                    &mut latched,
                    &mut held_starts,
                    &mut held_resets,
                    &mut global_reset,
                    &events[index],
                );
                index += 1;
            }
            let stops = flatten(&latched);
            if sections
                .last()
                .is_some_and(|section: &Section| section.start == time)
            {
                sections.last_mut().expect("section").stops = stops;
            } else if sections
                .last()
                .is_none_or(|section: &Section| section.stops != stops)
            {
                sections.push(Section { start: time, stops });
            }
        }
        Self {
            sections,
            map: PresetMap::from_scale(scale),
        }
    }

    /// Channels for a note that starts at `at`. `DEFAULT` is always included.
    pub(crate) fn channels_at(&self, at: i64, group: Option<&str>) -> Vec<u8> {
        let mut channels = vec![channel_for(0)];
        let Some(group) = group else {
            return channels;
        };
        if let Some(program) = self.map.program(&format!("{group}-DEFAULT")) {
            push_channel(&mut channels, program);
        }
        let prefix = format!("{group}-");
        for (stop_group, stop) in self.stops_before(at) {
            let key = format!("{stop_group}-{stop}");
            if key.starts_with(&prefix) {
                if let Some(program) = self.map.program(&key) {
                    push_channel(&mut channels, program);
                }
            }
        }
        channels
    }

    pub(crate) fn stops_before(&self, at: i64) -> &BTreeSet<(String, String)> {
        static EMPTY: BTreeSet<(String, String)> = BTreeSet::new();
        self.sections
            .iter()
            .rev()
            .find(|section| section.start < at)
            .map(|section| &section.stops)
            .unwrap_or(&EMPTY)
    }
}

fn push_channel(channels: &mut Vec<u8>, program: u16) {
    let channel = channel_for(program);
    if !channels.contains(&channel) {
        channels.push(channel);
    }
}

fn flatten(latched: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<(String, String)> {
    latched
        .iter()
        .flat_map(|(group, stops)| stops.iter().map(move |stop| (group.clone(), stop.clone())))
        .collect()
}

pub(crate) fn delay_us(scale: &Scale, delay: Option<Mm>) -> i64 {
    delay.map(|mm| scale.mm_to_time(mm).0).unwrap_or(0)
}

#[derive(Clone, Debug)]
enum EventKind {
    Start { group: String, stop: String },
    Reset { group: String },
}

impl EventKind {
    fn reset(&self) -> bool {
        matches!(self, EventKind::Reset { .. })
    }
}

struct Event {
    time: i64,
    begin: bool,
    kind: EventKind,
    track: u16,
}

fn apply(
    scale: &Scale,
    latched: &mut BTreeMap<String, BTreeSet<String>>,
    held_starts: &mut BTreeSet<(String, String)>,
    held_resets: &mut BTreeSet<String>,
    global_reset: &mut bool,
    event: &Event,
) {
    match &event.kind {
        EventKind::Start { group, stop } => {
            if event.begin {
                if stop_exists(scale, group, stop) {
                    latched
                        .entry(group.clone())
                        .or_default()
                        .insert(stop.clone());
                }
                held_starts.insert((group.clone(), stop.clone()));
            } else {
                if *global_reset || held_resets.contains(group) {
                    latched.remove(group);
                }
                held_starts.remove(&(group.clone(), stop.clone()));
            }
        }
        EventKind::Reset { group } => {
            if event.begin {
                let groups = reset_groups(scale, group);
                for name in groups {
                    let Some(stops) = controlled_stops(scale, &name) else {
                        continue;
                    };
                    let open = latched.entry(name.clone()).or_default();
                    for stop in stops {
                        if !held_starts.contains(&(name.clone(), stop.clone())) {
                            open.remove(&stop);
                        }
                    }
                    if open.is_empty() {
                        latched.remove(&name);
                    }
                }
                if is_all(group) {
                    *global_reset = true;
                } else {
                    held_resets.insert(group.clone());
                }
            } else if is_all(group) {
                *global_reset = false;
            } else {
                held_resets.remove(group);
            }
        }
    }
}

fn is_all(group: &str) -> bool {
    group.is_empty() || group.eq_ignore_ascii_case("ALL")
}

fn reset_groups(scale: &Scale, group: &str) -> Vec<String> {
    if is_all(group) {
        scale
            .pipe_stops()
            .iter()
            .map(|group| group.name.clone())
            .collect()
    } else {
        vec![group.to_string()]
    }
}

fn controlled_stops(scale: &Scale, group: &str) -> Option<Vec<String>> {
    scale
        .pipe_stops()
        .iter()
        .find(|candidate| candidate.name == group)
        .map(|group| {
            group
                .stops
                .iter()
                .filter(|stop| stop.register_controlled)
                .map(|stop| stop.name.clone())
                .collect()
        })
}

fn stop_exists(scale: &Scale, group: &str, stop: &str) -> bool {
    scale
        .pipe_stops()
        .iter()
        .find(|candidate| candidate.name == group)
        .is_some_and(|group| group.stops.iter().any(|candidate| candidate.name == stop))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{
        Hole, PipeStop, PipeStopGroup, ScaleBuilder, TimeUs, TrackDef, TrackIndex,
    };

    fn organ() -> Scale {
        ScaleBuilder::new("organ")
            .width(Mm(40.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(10.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "CLARINETTE".into(),
                    length: None,
                    delay: None,
                },
                TrackDef::RegisterReset {
                    group: "CHANT".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![PipeStop {
                    name: "CLARINETTE".into(),
                    register_controlled: true,
                }],
            }])
            .build()
            .expect("scale")
    }

    fn book_with(holes: Vec<(u16, i64, i64)>) -> Book {
        let mut book = Book::new(organ(), "tune");
        for (track, start, length) in holes {
            book.add_hole(Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length)))
                .expect("hole");
        }
        book
    }

    #[test]
    fn a_start_hole_latches_and_a_reset_releases() {
        let book = book_with(vec![(1, 1_000, 1_000), (2, 3_000, 100)]);
        let registration = Registration::parse(&book);
        let before = registration.channels_at(1_000, Some("CHANT"));
        assert_eq!(before, vec![channel_for(0), channel_for(1)]);
        let latched = registration.channels_at(2_500, Some("CHANT"));
        assert_eq!(
            latched,
            vec![channel_for(0), channel_for(1), channel_for(2)]
        );
        let released = registration.channels_at(3_001, Some("CHANT"));
        assert_eq!(released, vec![channel_for(0), channel_for(1)]);
    }

    #[test]
    fn ending_a_start_while_reset_is_held_clears_the_group() {
        let book = book_with(vec![(1, 0, 5_000), (2, 1_000, 5_000)]);
        let registration = Registration::parse(&book);
        assert_eq!(
            registration.channels_at(2_000, Some("CHANT")).len(),
            3,
            "the start hole is still held, so the reset leaves the stop on"
        );
        assert_eq!(
            registration.channels_at(5_001, Some("CHANT")),
            vec![channel_for(0), channel_for(1)]
        );
    }

    #[test]
    fn a_note_without_a_group_plays_only_default() {
        let book = book_with(vec![(1, 0, 1_000)]);
        let registration = Registration::parse(&book);
        assert_eq!(registration.channels_at(500, None), vec![channel_for(0)]);
    }
}
