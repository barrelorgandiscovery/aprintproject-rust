//! Bar positions from tempo and time-signature events.
//!
//! This is the Java `SigsEvaluator`. A book with no events is 4/4, and a beat
//! is one second until a tempo says otherwise. The signature's numerator is
//! the number of beats in a bar. The denominator is not used.

use aprint_kernel::{Event, TimeUs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bar {
    pub time_us: i64,
    pub number: i64,
    pub measure_us: i64,
}

pub(crate) fn bars(events: &[(TimeUs, Event)]) -> Vec<Bar> {
    let mut beats_per_bar: i64 = 4;
    let mut beat_us: i64 = 1_000_000;
    let mut current = Bar {
        time_us: 0,
        number: 0,
        measure_us: beats_per_bar * beat_us,
    };
    let mut next_measure_us = current.measure_us;
    let mut last_modified: i64 = -1;
    let mut out = Vec::new();

    for (time, event) in events {
        let stamp = time.0;
        let affects = matches!(event, Event::Tempo { .. } | Event::Signature { .. });
        if affects
            && current.measure_us > 0
            && current.time_us.saturating_add(next_measure_us) <= stamp
        {
            if last_modified > 0 {
                current.measure_us = next_measure_us;
                last_modified = -1;
            }
            let measure = current.measure_us.max(1);
            let n = (stamp - current.time_us) / measure;
            out.push(current);
            next_measure_us = current.measure_us;
            current = Bar {
                time_us: current.time_us + n * measure,
                number: current.number + n,
                measure_us: current.measure_us,
            };
        }

        match event {
            Event::Tempo { crotchet } => {
                let noir = crotchet.0.max(1);
                if stamp == current.time_us {
                    current.measure_us = noir.saturating_mul(beats_per_bar);
                    next_measure_us = current.measure_us;
                    beat_us = noir;
                    last_modified = -1;
                } else {
                    let delta = stamp - current.time_us;
                    let mut left = next_measure_us - delta;
                    if left < 0 {
                        left = 0;
                    }
                    let scaled = (left as f64) * (noir as f64 / beat_us as f64);
                    left = if scaled.is_finite() { scaled as i64 } else { 0 };
                    next_measure_us = delta.saturating_add(left);
                    last_modified = stamp;
                    beat_us = noir;
                }
            }
            Event::Signature { numerator, .. } => {
                let numer = i64::from(*numerator).max(1);
                if stamp == current.time_us {
                    beats_per_bar = numer;
                    next_measure_us = beats_per_bar.saturating_mul(beat_us);
                    current.measure_us = next_measure_us;
                } else {
                    beats_per_bar = numer;
                    out.push(current);
                    current = Bar {
                        time_us: stamp,
                        number: current.number + 1,
                        measure_us: beats_per_bar.saturating_mul(beat_us),
                    };
                    next_measure_us = current.measure_us;
                }
            }
            Event::Marker { .. } => {}
        }
    }

    if last_modified > 0 {
        current.measure_us = next_measure_us;
    }
    out.push(current);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_with_no_events_is_four_four_at_one_second_a_beat() {
        let bars = bars(&[]);
        assert_eq!(
            bars,
            vec![Bar {
                time_us: 0,
                number: 0,
                measure_us: 4_000_000,
            }]
        );
    }

    #[test]
    fn a_tempo_at_the_origin_sets_the_bar_length() {
        let bars = bars(&[(
            TimeUs(0),
            Event::Tempo {
                crotchet: TimeUs(500_000),
            },
        )]);
        assert_eq!(bars[0].measure_us, 2_000_000);
        assert_eq!(bars[0].time_us, 0);
        assert_eq!(bars[0].number, 0);
    }

    #[test]
    fn a_three_four_signature_at_the_origin_uses_three_beats() {
        let bars = bars(&[(
            TimeUs(0),
            Event::Signature {
                numerator: 3,
                denominator: 4,
            },
        )]);
        assert_eq!(bars[0].measure_us, 3_000_000);
    }

    #[test]
    fn a_signature_on_a_later_bar_starts_a_new_run() {
        let bars = bars(&[(
            TimeUs(8_000_000),
            Event::Signature {
                numerator: 3,
                denominator: 4,
            },
        )]);
        assert_eq!(bars[0].time_us, 0);
        assert_eq!(bars[0].number, 0);
        assert_eq!(bars[0].measure_us, 4_000_000);
        assert_eq!(bars[1].time_us, 8_000_000);
        assert_eq!(bars[1].number, 2);
        assert_eq!(bars[1].measure_us, 3_000_000);
    }
}
