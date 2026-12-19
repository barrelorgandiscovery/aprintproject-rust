//! Format and capabilities read from a scale.
//!
//! The `.gamme` file already stores the paper, the tracks, the pipe stops,
//! and the hole limits. [`Scale::profile`] counts those facts so a screen
//! can show them without walking the tracks itself.

use crate::midi::MidiCode;
use crate::scale::{Constraint, PipeStop, Scale, TrackDef};
use crate::units::Mm;
use std::collections::BTreeMap;

/// What one scale says about the carton and the instrument that plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleProfile {
    /// Tracks on the scale, including empty ones.
    pub track_count: usize,
    /// Note tracks.
    pub note_count: usize,
    /// Percussion tracks.
    pub percussion_count: usize,
    /// Register-start and register-reset tracks.
    pub register_count: usize,
    /// Empty tracks.
    pub silent_count: usize,
    /// Lowest MIDI note on a note track.
    pub lowest_note: Option<MidiCode>,
    /// Highest MIDI note on a note track.
    pub highest_note: Option<MidiCode>,
    /// Pipe-stop group names, in the scale's order.
    pub group_names: Vec<String>,
    /// Each pipe-stop group, with its note range and its stops.
    pub groups: Vec<GroupCapability>,
    /// Percussion notes, lowest first, with how many tracks play each one.
    pub percussion: Vec<PercussionVoice>,
    /// Register commands, in track order.
    pub register_commands: Vec<RegisterCommand>,
    /// Stops marked register-controlled.
    pub register_stop_count: usize,
    /// Minimum hole length, when the scale stores that limit.
    pub min_hole: Option<Mm>,
    /// Minimum gap between two holes on one track, when the scale stores that limit.
    pub min_gap: Option<Mm>,
}

/// One pipe-stop group: the notes it plays, and the stops it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupCapability {
    pub name: String,
    pub note_count: usize,
    pub lowest_note: Option<MidiCode>,
    pub highest_note: Option<MidiCode>,
    pub stops: Vec<PipeStop>,
}

/// One percussion note, and how many tracks play it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PercussionVoice {
    pub midi: MidiCode,
    pub track_count: usize,
}

/// One register track on the carton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterCommand {
    /// Latch one stop of a group.
    Start { group: String, stop: String },
    /// Release a group, or every group when `group` is `ALL`.
    Reset { group: String },
}

impl Scale {
    /// Counts the format and the capabilities stored on this scale.
    pub fn profile(&self) -> ScaleProfile {
        let mut note_count = 0;
        let mut percussion_count = 0;
        let mut register_count = 0;
        let mut silent_count = 0;
        let mut lowest_note = None;
        let mut highest_note = None;
        let mut group_notes: BTreeMap<String, (usize, MidiCode, MidiCode)> = BTreeMap::new();
        let mut percussion_voices: BTreeMap<MidiCode, usize> = BTreeMap::new();
        let mut register_commands = Vec::new();
        for track in self.tracks() {
            match track {
                TrackDef::Silent => silent_count += 1,
                TrackDef::Note {
                    midi,
                    pipe_stop_group,
                } => {
                    note_count += 1;
                    lowest_note = Some(lowest_note.map_or(*midi, |low: MidiCode| low.min(*midi)));
                    highest_note =
                        Some(highest_note.map_or(*midi, |high: MidiCode| high.max(*midi)));
                    if let Some(name) = pipe_stop_group.as_deref().filter(|name| !name.is_empty()) {
                        group_notes
                            .entry(name.to_string())
                            .and_modify(|(count, low, high)| {
                                *count += 1;
                                *low = (*low).min(*midi);
                                *high = (*high).max(*midi);
                            })
                            .or_insert((1, *midi, *midi));
                    }
                }
                TrackDef::Percussion { midi, .. } => {
                    percussion_count += 1;
                    *percussion_voices.entry(*midi).or_insert(0) += 1;
                }
                TrackDef::RegisterStart { group, stop, .. } => {
                    register_count += 1;
                    register_commands.push(RegisterCommand::Start {
                        group: group.clone(),
                        stop: stop.clone(),
                    });
                }
                TrackDef::RegisterReset { group, .. } => {
                    register_count += 1;
                    register_commands.push(RegisterCommand::Reset {
                        group: group.clone(),
                    });
                }
            }
        }
        let mut min_hole = None;
        let mut min_gap = None;
        for constraint in self.constraints() {
            match constraint {
                Constraint::MinimumHoleLength(mm) => min_hole = Some(*mm),
                Constraint::MinimumInterHoleLength(mm) => min_gap = Some(*mm),
            }
        }
        let group_names = self
            .pipe_stops()
            .iter()
            .map(|group| group.name.clone())
            .filter(|name| !name.is_empty())
            .collect();
        let register_stop_count = self
            .pipe_stops()
            .iter()
            .flat_map(|group| group.stops.iter())
            .filter(|stop| stop.register_controlled)
            .count();
        let groups = self
            .pipe_stops()
            .iter()
            .filter(|group| !group.name.is_empty())
            .map(|group| {
                let (note_count, lowest_note, highest_note) = group_notes
                    .get(&group.name)
                    .copied()
                    .map(|(count, low, high)| (count, Some(low), Some(high)))
                    .unwrap_or((0, None, None));
                GroupCapability {
                    name: group.name.clone(),
                    note_count,
                    lowest_note,
                    highest_note,
                    stops: group.stops.clone(),
                }
            })
            .collect();
        let percussion = percussion_voices
            .into_iter()
            .map(|(midi, track_count)| PercussionVoice { midi, track_count })
            .collect();
        ScaleProfile {
            track_count: self.tracks().len(),
            note_count,
            percussion_count,
            register_count,
            silent_count,
            lowest_note,
            highest_note,
            group_names,
            groups,
            percussion,
            register_commands,
            register_stop_count,
            min_hole,
            min_gap,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{PipeStop, PipeStopGroup, ScaleBuilder};

    fn organ() -> Scale {
        ScaleBuilder::new("52 limonaire")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.5))
            .track_width(Mm(3.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(70.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Silent,
                TrackDef::Percussion {
                    midi: 36,
                    delay: None,
                    length: None,
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                    length: None,
                    delay: None,
                },
                TrackDef::Note {
                    midi: 48,
                    pipe_stop_group: Some("BASSE".into()),
                },
                TrackDef::RegisterReset {
                    group: "ALL".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![
                PipeStopGroup {
                    name: "CHANT".into(),
                    stops: vec![
                        PipeStop {
                            name: "FLUTE".into(),
                            register_controlled: true,
                        },
                        PipeStop {
                            name: "TROMPETTE".into(),
                            register_controlled: false,
                        },
                    ],
                },
                PipeStopGroup {
                    name: "BASSE".into(),
                    stops: vec![PipeStop {
                        name: "BASSE".into(),
                        register_controlled: true,
                    }],
                },
            ])
            .constraint(Constraint::MinimumHoleLength(Mm(4.0)))
            .constraint(Constraint::MinimumInterHoleLength(Mm(2.0)))
            .build()
            .expect("scale")
    }

    #[test]
    fn profile_counts_the_format_and_the_capabilities() {
        let profile = organ().profile();
        assert_eq!(profile.track_count, 6);
        assert_eq!(profile.note_count, 2);
        assert_eq!(profile.percussion_count, 1);
        assert_eq!(profile.register_count, 2);
        assert_eq!(profile.silent_count, 1);
        assert_eq!(profile.lowest_note, Some(48));
        assert_eq!(profile.highest_note, Some(72));
        assert_eq!(profile.group_names, ["CHANT", "BASSE"]);
        assert_eq!(profile.groups.len(), 2);
        assert_eq!(profile.groups[0].name, "CHANT");
        assert_eq!(profile.groups[0].note_count, 1);
        assert_eq!(profile.groups[0].lowest_note, Some(72));
        assert_eq!(profile.groups[0].stops.len(), 2);
        assert!(profile.groups[0].stops[0].register_controlled);
        assert_eq!(profile.groups[1].name, "BASSE");
        assert_eq!(profile.groups[1].lowest_note, Some(48));
        assert_eq!(profile.percussion.len(), 1);
        assert_eq!(profile.percussion[0].midi, 36);
        assert_eq!(profile.percussion[0].track_count, 1);
        assert_eq!(
            profile.register_commands,
            [
                RegisterCommand::Start {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                },
                RegisterCommand::Reset {
                    group: "ALL".into(),
                },
            ]
        );
        assert_eq!(profile.register_stop_count, 2);
        assert_eq!(profile.min_hole, Some(Mm(4.0)));
        assert_eq!(profile.min_gap, Some(Mm(2.0)));
    }

    #[test]
    fn a_scale_with_no_notes_and_no_limits_says_so() {
        let scale = ScaleBuilder::new("empty notes")
            .width(Mm(40.0))
            .first_track_axis(Mm(4.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.0))
            .speed_mm_s(20.0)
            .tracks(vec![TrackDef::Silent])
            .build()
            .expect("scale");
        let profile = scale.profile();
        assert_eq!(profile.note_count, 0);
        assert_eq!(profile.lowest_note, None);
        assert_eq!(profile.highest_note, None);
        assert!(profile.group_names.is_empty());
        assert_eq!(profile.min_hole, None);
        assert_eq!(profile.min_gap, None);
    }
}
