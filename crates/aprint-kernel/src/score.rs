//! Piano-roll lanes for the score under the book.
//!
//! Each track of the scale is one lane. Note lanes keep the MIDI pitch so the
//! score can place the highest note at the top of its pipe-stop group.

use crate::midi::{midi_label, MidiCode};
use crate::scale::{Scale, TrackDef};
use crate::units::TrackIndex;

/// What a score lane plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScoreLaneKind {
    /// A register start or reset.
    Register,
    /// A percussion stroke.
    Percussion,
    /// A note of one pipe-stop group.
    Note {
        /// Group name, or empty when the track names none.
        group: String,
    },
    /// An empty track. The score leaves it out.
    Silent,
}

/// One row of the score, tied to a scale track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreLane {
    /// Track index on the scale.
    pub track: TrackIndex,
    /// Register, percussion, note, or silent.
    pub kind: ScoreLaneKind,
    /// MIDI note of a note or percussion track.
    pub midi: Option<MidiCode>,
    /// Label drawn on the score: `C5 (60)`, a drum code, or a register name.
    pub label: String,
}

/// Lanes of `scale`, registers first, then percussion, then note groups.
///
/// Inside a note group the highest pitch is first. Silent tracks are omitted.
pub fn score_lanes(scale: &Scale) -> Vec<ScoreLane> {
    let mut registers = Vec::new();
    let mut percussion = Vec::new();
    let mut notes: Vec<ScoreLane> = Vec::new();
    for (index, track) in scale.tracks().iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track_index = TrackIndex(index);
        match track {
            TrackDef::Silent => {}
            TrackDef::RegisterStart { group, stop, .. } => registers.push(ScoreLane {
                track: track_index,
                kind: ScoreLaneKind::Register,
                midi: None,
                label: format!("{group} {stop}"),
            }),
            TrackDef::RegisterReset { group, .. } => registers.push(ScoreLane {
                track: track_index,
                kind: ScoreLaneKind::Register,
                midi: None,
                label: format!("{group} reset"),
            }),
            TrackDef::Percussion { midi, .. } => percussion.push(ScoreLane {
                track: track_index,
                kind: ScoreLaneKind::Percussion,
                midi: Some(*midi),
                label: format!("{} ({midi})", midi_label(i32::from(*midi))),
            }),
            TrackDef::Note {
                midi,
                pipe_stop_group,
            } => notes.push(ScoreLane {
                track: track_index,
                kind: ScoreLaneKind::Note {
                    group: pipe_stop_group.clone().unwrap_or_default(),
                },
                midi: Some(*midi),
                label: format!("{} ({midi})", midi_label(i32::from(*midi))),
            }),
        }
    }
    notes.sort_by(|left, right| {
        let left_group = match &left.kind {
            ScoreLaneKind::Note { group } => group.as_str(),
            _ => "",
        };
        let right_group = match &right.kind {
            ScoreLaneKind::Note { group } => group.as_str(),
            _ => "",
        };
        let group_order = group_rank(scale, left_group).cmp(&group_rank(scale, right_group));
        group_order
            .then(right.midi.cmp(&left.midi))
            .then(left.track.cmp(&right.track))
    });
    registers
        .into_iter()
        .chain(percussion)
        .chain(notes)
        .collect()
}

fn group_rank(scale: &Scale, name: &str) -> usize {
    scale
        .pipe_stops()
        .iter()
        .position(|group| group.name == name)
        .unwrap_or(scale.pipe_stops().len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::ScaleBuilder;
    use crate::units::Mm;

    fn scale() -> Scale {
        ScaleBuilder::new("score")
            .width(Mm(200.0))
            .first_track_axis(Mm(8.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Percussion {
                    midi: 35,
                    delay: None,
                    length: None,
                },
                TrackDef::Note {
                    midi: 72,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Note {
                    midi: 48,
                    pipe_stop_group: Some("BASSE".into()),
                },
                TrackDef::RegisterStart {
                    group: "CHANT".into(),
                    stop: "FLUTE".into(),
                    length: None,
                    delay: None,
                },
            ])
            .pipe_stops(vec![
                crate::PipeStopGroup {
                    name: "CHANT".into(),
                    stops: vec![],
                },
                crate::PipeStopGroup {
                    name: "BASSE".into(),
                    stops: vec![],
                },
            ])
            .build()
            .expect("scale")
    }

    #[test]
    fn lanes_put_registers_then_drums_then_high_notes() {
        let lanes = score_lanes(&scale());
        assert_eq!(lanes.len(), 5);
        assert_eq!(lanes[0].kind, ScoreLaneKind::Register);
        assert_eq!(lanes[1].kind, ScoreLaneKind::Percussion);
        assert_eq!(lanes[2].midi, Some(72));
        assert_eq!(lanes[3].midi, Some(60));
        assert_eq!(
            lanes[4].kind,
            ScoreLaneKind::Note {
                group: "BASSE".into()
            }
        );
        assert_eq!(lanes[2].label, "C6 (72)");
    }
}
