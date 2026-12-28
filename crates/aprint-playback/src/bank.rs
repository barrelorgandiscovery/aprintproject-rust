//! A SoundFont built from the WAV samples in an instrument bundle.
//!
//! `fluidsynth-rs` can load a bank, and its writer is not public. This writes
//! the small bank Play and play-at-time already pass to the synthesizer:
//! each melodic preset on its program, percussion on bank 128.

use crate::error::PlayError;
use std::io::Cursor;

/// One decoded-later WAV, mapped onto a MIDI key range.
pub struct WavZone<'a> {
    /// SoundFont program. Drums use bank 128 and this same program number.
    pub program: u16,
    pub key_lo: u8,
    pub key_hi: u8,
    pub root: u8,
    pub loop_start: i64,
    pub loop_end: i64,
    pub drum: bool,
    pub bytes: &'a [u8],
}

struct Mapped {
    program: u16,
    key_lo: u8,
    key_hi: u8,
    root: u8,
    sample_rate: u32,
    pcm: Vec<i16>,
    loop_start: u32,
    loop_end: u32,
    looped: bool,
    drum: bool,
}

/// Builds a SoundFont from the zones that decoded as WAV.
///
/// A zone whose bytes are not a WAV is skipped. The error is returned when
/// nothing playable remains.
pub fn soundbank(name: &str, zones: &[WavZone<'_>]) -> Result<Vec<u8>, PlayError> {
    let mut mapped = Vec::new();
    for zone in zones {
        let Some((sample_rate, pcm)) = decode_wav(zone.bytes) else {
            continue;
        };
        let (loop_start, loop_end, looped) = loop_points(zone.loop_start, zone.loop_end, pcm.len());
        mapped.push(Mapped {
            program: zone.program,
            key_lo: zone.key_lo.min(zone.key_hi).min(127),
            key_hi: zone.key_lo.max(zone.key_hi).min(127),
            root: zone.root.min(127),
            sample_rate,
            pcm,
            loop_start,
            loop_end,
            looped,
            drum: zone.drum,
        });
    }
    if mapped.is_empty() {
        return Err(PlayError::SoundFont("no playable samples".to_string()));
    }
    mapped.sort_by_key(|zone| (zone.drum, zone.program));
    Ok(encode(&sf_name(name), &mapped))
}

fn loop_points(start: i64, end: i64, length: usize) -> (u32, u32, bool) {
    let length = length as u32;
    if start >= 0 && end > start {
        let start = start as u32;
        let end = end as u32;
        if start < length && end <= length && end - start >= 2 {
            return (start, end, true);
        }
    }
    (0, length, false)
}

/// Sample rate and mono samples of a WAV.
pub(crate) fn decode_wav(bytes: &[u8]) -> Option<(u32, Vec<i16>)> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes)).ok()?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.sample_rate == 0 {
        return None;
    }
    let channels = spec.channels as usize;
    // Some bundle WAVs declare a longer data chunk than the file contains.
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map_while(Result::ok).collect(),
        hound::SampleFormat::Int => {
            let shift = spec.bits_per_sample.saturating_sub(1).min(31);
            let scale = (1i64 << shift) as f32;
            if scale == 0.0 {
                return None;
            }
            reader
                .samples::<i32>()
                .map_while(Result::ok)
                .map(|sample| sample as f32 / scale)
                .collect()
        }
    };
    if interleaved.len() < channels * 2 {
        return None;
    }
    let mut mono = Vec::with_capacity(interleaved.len() / channels);
    for frame in interleaved.chunks_exact(channels) {
        let sum: f32 = frame.iter().copied().sum();
        let value = (sum / channels as f32).clamp(-1.0, 1.0);
        mono.push((value * i16::MAX as f32) as i16);
    }
    if mono.len() < 2 {
        None
    } else {
        Some((spec.sample_rate, mono))
    }
}

fn encode(name: &str, zones: &[Mapped]) -> Vec<u8> {
    let mut pcm = Vec::new();
    let mut placed = Vec::new();
    for zone in zones {
        let start = pcm.len() as u32;
        pcm.extend_from_slice(&zone.pcm);
        let end = pcm.len() as u32;
        let loop_start = start + zone.loop_start;
        let loop_end = if zone.looped {
            start + zone.loop_end
        } else {
            end
        };
        placed.push((start, end, loop_start, loop_end));
    }
    pcm.resize(pcm.len() + 46, 0);
    let pcm_end = pcm.len() as u32;
    let mut sample_bytes = Vec::with_capacity(pcm.len() * 2);
    for sample in &pcm {
        sample_bytes.extend_from_slice(&sample.to_le_bytes());
    }

    let mut shdr = Vec::new();
    for (index, zone) in zones.iter().enumerate() {
        let (start, end, loop_start, loop_end) = placed[index];
        push_shdr(
            &mut shdr,
            Shdr {
                name: &format!("s{index}"),
                start,
                end,
                loop_start,
                loop_end,
                sample_rate: zone.sample_rate,
                pitch: zone.root,
            },
        );
    }
    push_shdr(
        &mut shdr,
        Shdr {
            name: "EOS",
            start: pcm_end,
            end: pcm_end,
            loop_start: 0,
            loop_end: 0,
            sample_rate: 0,
            pitch: 0,
        },
    );

    let mut igen = Vec::new();
    let mut ibag = Vec::new();
    for (index, zone) in zones.iter().enumerate() {
        push_bag(&mut ibag, (igen.len() / 4) as u16, 0);
        push_gen(
            &mut igen,
            43,
            u16::from(zone.key_lo) | (u16::from(zone.key_hi) << 8),
        );
        push_gen(&mut igen, 44, 127 << 8);
        push_gen(&mut igen, 54, if zone.looped { 1 } else { 0 });
        push_gen(&mut igen, 53, index as u16);
    }
    let instrument_end = (ibag.len() / 4) as u16;
    push_bag(&mut ibag, (igen.len() / 4) as u16, 0);
    push_gen(&mut igen, 0, 0);

    let mut groups = Vec::new();
    for (index, zone) in zones.iter().enumerate() {
        if groups
            .last()
            .is_none_or(|(drum, program, _)| *drum != zone.drum || *program != zone.program)
        {
            groups.push((zone.drum, zone.program, index));
        }
    }
    let mut inst = Vec::new();
    for (instrument, (_, _, start)) in groups.iter().enumerate() {
        push_inst(&mut inst, &format!("i{instrument}"), *start as u16);
    }
    push_inst(&mut inst, "EOI", instrument_end);

    let mut presets = Vec::new();
    for (instrument, (drum, program, _)) in groups.iter().enumerate() {
        let bank = if *drum { 128 } else { 0 };
        presets.push((bank, *program, instrument as u16));
    }
    let mut pgen = Vec::new();
    let mut pbag = Vec::new();
    let mut phdr = Vec::new();
    for (bag, (bank, program, instrument)) in presets.iter().enumerate() {
        push_phdr(&mut phdr, name, *program, *bank, bag as u16);
        push_bag(&mut pbag, (pgen.len() / 4) as u16, 0);
        push_gen(&mut pgen, 43, 127 << 8);
        push_gen(&mut pgen, 44, 127 << 8);
        push_gen(&mut pgen, 41, *instrument);
    }
    push_phdr(&mut phdr, "EOP", 0, 0, presets.len() as u16);
    push_bag(&mut pbag, (pgen.len() / 4) as u16, 0);
    push_gen(&mut pgen, 0, 0);

    let terminal_mod = vec![0u8; 10];
    let mut pdta = Vec::new();
    pdta.extend(chunk(b"phdr", &phdr));
    pdta.extend(chunk(b"pbag", &pbag));
    pdta.extend(chunk(b"pmod", &terminal_mod));
    pdta.extend(chunk(b"pgen", &pgen));
    pdta.extend(chunk(b"inst", &inst));
    pdta.extend(chunk(b"ibag", &ibag));
    pdta.extend(chunk(b"imod", &terminal_mod));
    pdta.extend(chunk(b"igen", &igen));
    pdta.extend(chunk(b"shdr", &shdr));

    let mut body = Vec::new();
    body.extend(info_list(name));
    body.extend(list(b"sdta", &chunk(b"smpl", &sample_bytes)));
    body.extend(list(b"pdta", &pdta));
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
    file.extend_from_slice(b"sfbk");
    file.extend(body);
    file
}

fn sf_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if out.len() + ch.len_utf8() > 20 {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "instrument".to_string()
    } else {
        out
    }
}

fn even_cstring(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    if bytes.len() % 2 == 1 {
        bytes.push(0);
    }
    bytes
}

fn info_list(name: &str) -> Vec<u8> {
    let mut ifil = Vec::new();
    ifil.extend_from_slice(&2u16.to_le_bytes());
    ifil.extend_from_slice(&1u16.to_le_bytes());
    let mut inner = Vec::new();
    inner.extend(chunk(b"ifil", &ifil));
    inner.extend(chunk(b"isng", &even_cstring("EMU8000")));
    inner.extend(chunk(b"INAM", &even_cstring(name)));
    list(b"INFO", &inner)
}

fn list(kind: &[u8; 4], inner: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(4 + inner.len());
    payload.extend_from_slice(kind);
    payload.extend_from_slice(inner);
    chunk(b"LIST", &payload)
}

fn chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len() + 1);
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
        out.push(0);
    }
    out
}

fn push_gen(out: &mut Vec<u8>, op: u16, amount: u16) {
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&amount.to_le_bytes());
}

fn push_bag(out: &mut Vec<u8>, gen: u16, modulator: u16) {
    out.extend_from_slice(&gen.to_le_bytes());
    out.extend_from_slice(&modulator.to_le_bytes());
}

fn push_name(out: &mut Vec<u8>, name: &str) {
    let mut bytes = [0u8; 20];
    let raw = name.as_bytes();
    let len = raw.len().min(20);
    bytes[..len].copy_from_slice(&raw[..len]);
    out.extend_from_slice(&bytes);
}

fn push_phdr(out: &mut Vec<u8>, name: &str, program: u16, bank: u16, bag: u16) {
    push_name(out, name);
    out.extend_from_slice(&program.to_le_bytes());
    out.extend_from_slice(&bank.to_le_bytes());
    out.extend_from_slice(&bag.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn push_inst(out: &mut Vec<u8>, name: &str, bag: u16) {
    push_name(out, name);
    out.extend_from_slice(&bag.to_le_bytes());
}

struct Shdr<'a> {
    name: &'a str,
    start: u32,
    end: u32,
    loop_start: u32,
    loop_end: u32,
    sample_rate: u32,
    pitch: u8,
}

fn push_shdr(out: &mut Vec<u8>, header: Shdr<'_>) {
    push_name(out, header.name);
    for value in [
        header.start,
        header.end,
        header.loop_start,
        header.loop_end,
        header.sample_rate,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.push(header.pitch);
    out.push(0);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluidsynth_rs::{Settings, Synth};

    fn tone_wav(rate: u32, frames: usize, hz: f32) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .expect("writer");
        for index in 0..frames {
            let t = index as f32 / rate as f32;
            let sample = (t * hz * std::f32::consts::TAU).sin();
            writer
                .write_sample((sample * 16000.0) as i16)
                .expect("sample");
        }
        writer.finalize().expect("finalize");
        cursor.into_inner()
    }

    #[test]
    fn built_bank_plays_the_mapped_key_and_the_drum() {
        let tone = tone_wav(44_100, 4_000, 440.0);
        let drum = tone_wav(44_100, 2_000, 120.0);
        let bank = soundbank(
            "Ariston 24 touches",
            &[
                WavZone {
                    program: 0,
                    key_lo: 60,
                    key_hi: 72,
                    root: 69,
                    loop_start: -1,
                    loop_end: -1,
                    drum: false,
                    bytes: &tone,
                },
                WavZone {
                    program: 0,
                    key_lo: 36,
                    key_hi: 36,
                    root: 36,
                    loop_start: 100,
                    loop_end: 1_800,
                    drum: true,
                    bytes: &drum,
                },
                WavZone {
                    program: 0,
                    key_lo: 40,
                    key_hi: 50,
                    root: 48,
                    loop_start: -1,
                    loop_end: -1,
                    drum: false,
                    bytes: b"not a wav",
                },
            ],
        )
        .expect("bank");

        let mut synth = Synth::new(Settings {
            sample_rate: 44_100.0,
            polyphony: 32,
            gain: 0.4,
            ..Settings::default()
        });
        synth.load_soundfont(&bank).expect("load");
        assert_eq!(synth.note_on(0, 80, 100).expect("outside"), 0);
        assert!(synth.note_on(0, 69, 100).expect("note") > 0);
        let mut heard = vec![0.0_f32; 8_192];
        synth.render(&mut heard);
        let peak = heard
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.01, "peak {peak}");

        assert!(synth.note_on(9, 36, 100).expect("drum") > 0);
    }

    #[test]
    fn ariston_bundle_plays_inside_its_key_range() {
        let root = aprint_repository::repository_data_dir();
        let library = aprint_repository::Library::read(&root).expect("repository");
        let instruments = library.instruments().expect("instruments");
        let ariston = instruments
            .iter()
            .find(|item| item.instrument.name == "Ariston 24 touches")
            .expect("ariston");
        let samples = library.read_samples(ariston).expect("samples");
        let zones: Vec<_> = samples
            .iter()
            .map(|sample| WavZone {
                program: 0,
                key_lo: sample.key_lo,
                key_hi: sample.key_hi,
                root: sample.root,
                loop_start: sample.loop_start,
                loop_end: sample.loop_end,
                drum: sample.drum,
                bytes: &sample.bytes,
            })
            .collect();
        let bank = soundbank(&ariston.instrument.name, &zones).expect("bank");
        let mut synth = Synth::new(Settings {
            sample_rate: 44_100.0,
            polyphony: 32,
            gain: 0.4,
            ..Settings::default()
        });
        synth.load_soundfont(&bank).expect("load");
        assert_eq!(synth.note_on(0, 20, 100).expect("below"), 0);
        assert!(synth.note_on(0, 72, 100).expect("root") > 0);
        let mut heard = vec![0.0_f32; 22_050];
        synth.render(&mut heard);
        let peak = heard
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 0.01, "peak {peak}");
    }

    #[test]
    fn a_percussion_code_missing_from_the_bank_is_a_general_midi_drum() {
        let tone = tone_wav(44_100, 4_000, 440.0);
        let drum = tone_wav(44_100, 2_000, 120.0);
        let bank = soundbank(
            "partial drums",
            &[
                WavZone {
                    program: 0,
                    key_lo: 60,
                    key_hi: 72,
                    root: 69,
                    loop_start: -1,
                    loop_end: -1,
                    drum: false,
                    bytes: &tone,
                },
                WavZone {
                    program: 0,
                    key_lo: 36,
                    key_hi: 36,
                    root: 36,
                    loop_start: -1,
                    loop_end: -1,
                    drum: true,
                    bytes: &drum,
                },
            ],
        )
        .expect("bank");

        let missing = percussion_book(42, 200_000);
        let missing_pcm =
            crate::render::render_interleaved(&missing, Some(&bank), aprint_kernel::TimeUs(0))
                .expect("missing");
        let missing_peak = missing_pcm
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(
            missing_peak > 0.01,
            "unmapped percussion should be the General MIDI drum, peak {missing_peak}"
        );

        let mapped = percussion_book(36, 200_000);
        let mapped_pcm =
            crate::render::render_interleaved(&mapped, Some(&bank), aprint_kernel::TimeUs(0))
                .expect("mapped");
        assert!(
            mapped_pcm.iter().any(|sample| sample.abs() > 0.01),
            "a recorded drum stays on the drum preset"
        );
        assert_ne!(missing_pcm, mapped_pcm);

        let mut engine = crate::audition::AuditionEngine::new(Some(&bank), 44_100).expect("engine");
        let chord = crate::audition::Chord::from_notes(&[crate::AuditionNote {
            percussion: true,
            channel: 9,
            midi: 42,
        }]);
        let mut heard = vec![0.0_f32; 4_096 * 2];
        engine.render(chord, &mut heard);
        assert!(
            heard.iter().any(|sample| sample.abs() > 0.01),
            "live play uses the General MIDI drum when that drum code has no sample"
        );
    }

    fn percussion_book(midi: u8, length_us: i64) -> aprint_kernel::Book {
        let scale = aprint_kernel::ScaleBuilder::new("drums")
            .width(aprint_kernel::Mm(100.0))
            .first_track_axis(aprint_kernel::Mm(5.0))
            .track_width(aprint_kernel::Mm(2.0))
            .intertrack(aprint_kernel::Mm(3.0))
            .speed_mm_s(40.0)
            .tracks(vec![aprint_kernel::TrackDef::Percussion {
                midi,
                delay: None,
                length: None,
            }])
            .build()
            .expect("scale");
        let mut book = aprint_kernel::Book::new(scale, "one drum");
        book.add_hole(aprint_kernel::Hole {
            track: aprint_kernel::TrackIndex(0),
            start: aprint_kernel::TimeUs(0),
            length: aprint_kernel::TimeUs(length_us),
        })
        .expect("hole");
        book
    }

    #[test]
    fn an_unreadable_zone_is_not_a_bank() {
        let zone = WavZone {
            program: 0,
            key_lo: 60,
            key_hi: 60,
            root: 60,
            loop_start: -1,
            loop_end: -1,
            drum: false,
            bytes: b"AIFF",
        };
        assert!(soundbank("empty", &[zone]).is_err());
    }
}
