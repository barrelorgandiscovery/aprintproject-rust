//! MP4 demux and H.264 frames.
//!
//! [`Video::open`] reads the sample index and does not decode a picture.
//! [`Video::decode`] decodes the samples from the previous keyframe through the
//! one that was asked for. The wasm build parses the same container and does
//! not call a decoder.

#![forbid(unsafe_code)]

use std::fs::File;
use std::path::Path;

use mp4::{MediaType, Mp4Reader};
use thiserror::Error;

/// Why a film could not be opened or decoded.
#[derive(Debug, Error)]
pub enum FramesError {
    #[error("{0}")]
    Message(String),
    /// The container is not H.264. The string is the codec name.
    #[error("{0}")]
    Unsupported(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Mp4(#[from] mp4::Error),
    #[cfg(not(target_arch = "wasm32"))]
    #[error(transparent)]
    Codec(#[from] openh264::Error),
}

impl FramesError {
    /// Codec name when the file is a video this crate will not decode.
    pub fn unsupported_codec(&self) -> Option<&str> {
        match self {
            Self::Unsupported(codec) => Some(codec),
            _ => None,
        }
    }
}

/// One decoded picture. `rgba` is packed, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub index: u32,
    pub time_s: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A video track. The sample count comes from the container index.
pub struct Video {
    reader: Mp4Reader<File>,
    track_id: u32,
    sample_count: u32,
    width: u32,
    height: u32,
    timescale: u32,
    codec: String,
    sps: Vec<u8>,
    pps: Vec<u8>,
    /// Zero-based sync samples, from the container index. Empty means every sample is a keyframe.
    sync: Vec<u32>,
    #[cfg(not(target_arch = "wasm32"))]
    decoder: Option<openh264::decoder::Decoder>,
    /// Next zero-based sample the decoder is ready to consume.
    #[cfg(not(target_arch = "wasm32"))]
    next_index: u32,
    /// The last picture converted to pixels. Asking for it again does not decode.
    #[cfg(not(target_arch = "wasm32"))]
    cached: Option<Frame>,
}

impl Video {
    /// Reads the container index. No sample is decoded.
    pub fn open(path: &Path) -> Result<Self, FramesError> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let reader = Mp4Reader::read_header(file, size)?;
        let track = reader
            .tracks()
            .values()
            .find(|track| track.track_type().ok() == Some(mp4::TrackType::Video))
            .ok_or_else(|| FramesError::Message("the file has no video track".into()))?;
        let codec = track.media_type()?.to_string();
        if track.media_type()? != MediaType::H264 {
            return Err(FramesError::Unsupported(codec));
        }
        let sps = track.sequence_parameter_set()?.to_vec();
        let pps = track.picture_parameter_set()?.to_vec();
        let sync = track
            .trak
            .mdia
            .minf
            .stbl
            .stss
            .as_ref()
            .map(|stss| stss.entries.iter().map(|id| id.saturating_sub(1)).collect())
            .unwrap_or_default();
        let track_id = track.track_id();
        let sample_count = track.sample_count();
        let width = u32::from(track.width());
        let height = u32::from(track.height());
        let timescale = track.timescale();
        Ok(Self {
            reader,
            track_id,
            sample_count,
            width,
            height,
            timescale,
            codec,
            sps,
            pps,
            sync,
            #[cfg(not(target_arch = "wasm32"))]
            decoder: None,
            #[cfg(not(target_arch = "wasm32"))]
            next_index: 0,
            #[cfg(not(target_arch = "wasm32"))]
            cached: None,
        })
    }

    pub fn sample_count(&self) -> u32 {
        self.sample_count
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn codec(&self) -> &str {
        &self.codec
    }

    /// Decodes sample `index` (zero-based). Samples after it stay encoded.
    pub fn decode(&mut self, index: u32) -> Result<Frame, FramesError> {
        self.decode_if(index, || false)?
            .ok_or_else(|| FramesError::Message(format!("frame {index} did not decode")))
    }

    /// Like [`Video::decode`], and returns [`None`] when `stale` becomes true
    /// before the requested sample. Pictures between the keyframe and that
    /// sample are decoded for the codec and are not converted to pixels.
    pub fn decode_if(
        &mut self,
        index: u32,
        mut stale: impl FnMut() -> bool,
    ) -> Result<Option<Frame>, FramesError> {
        if index >= self.sample_count {
            return Err(FramesError::Message(format!(
                "frame {index} is past the end of the video"
            )));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = index;
            let _ = stale;
            Err(FramesError::Message(
                "H.264 pixels are decoded by the browser".into(),
            ))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.decode_native(index, &mut stale)
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn decode_native(
        &mut self,
        index: u32,
        stale: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Frame>, FramesError> {
        if self
            .cached
            .as_ref()
            .is_some_and(|frame| frame.index == index)
        {
            return Ok(self.cached.clone());
        }
        if stale() {
            return Ok(None);
        }
        let start = self.keyframe_before(index);
        let sequential = self.decoder.is_some() && index >= self.next_index;
        let from_here = index.saturating_sub(self.next_index);
        let from_key = index.saturating_sub(start);
        if !sequential || from_key < from_here {
            self.decoder = Some(openh264::decoder::Decoder::new()?);
            self.next_index = start;
        }
        let mut frame = None;
        while self.next_index <= index {
            if stale() {
                return Ok(None);
            }
            let sample_index = self.next_index;
            let (time_s, annex) = self.annex_sample(sample_index)?;
            self.next_index += 1;
            if let Some(picture) = self.decode_annex(&annex, sample_index == index)? {
                frame = Some(Frame {
                    index: sample_index,
                    time_s,
                    width: picture.0,
                    height: picture.1,
                    rgba: picture.2,
                });
            }
        }
        let frame =
            frame.ok_or_else(|| FramesError::Message(format!("frame {index} did not decode")))?;
        self.cached = Some(frame.clone());
        Ok(Some(frame))
    }

    /// Last sync sample at or before `index`, from the container index. No sample bytes are read.
    #[cfg(not(target_arch = "wasm32"))]
    fn keyframe_before(&self, index: u32) -> u32 {
        if self.sync.is_empty() {
            return index;
        }
        match self.sync.binary_search(&index) {
            Ok(pos) => self.sync[pos],
            Err(0) => 0,
            Err(pos) => self.sync[pos - 1],
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn annex_sample(&mut self, index: u32) -> Result<(f64, Vec<u8>), FramesError> {
        let sample = self
            .reader
            .read_sample(self.track_id, index + 1)?
            .ok_or_else(|| FramesError::Message(format!("frame {index} is missing")))?;
        let time_s = if self.timescale == 0 {
            0.0
        } else {
            sample.start_time as f64 / f64::from(self.timescale)
        };
        Ok((
            time_s,
            to_annex_b(&self.sps, &self.pps, sample.bytes.as_ref()),
        ))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn decode_annex(
        &mut self,
        bytes: &[u8],
        keep: bool,
    ) -> Result<Option<(u32, u32, Vec<u8>)>, FramesError> {
        let decoder = self
            .decoder
            .as_mut()
            .ok_or_else(|| FramesError::Message("the decoder is not open".into()))?;
        let mut picture = None;
        for packet in openh264::nal_units(bytes) {
            if let Some(yuv) = decoder.decode(packet)? {
                if !keep {
                    continue;
                }
                use openh264::formats::YUVSource;
                let (width, height) = yuv.dimensions();
                let mut rgba = vec![0u8; width * height * 4];
                yuv.write_rgba8(&mut rgba);
                picture = Some((width as u32, height as u32, rgba));
            }
        }
        Ok(picture)
    }
}

fn to_annex_b(sps: &[u8], pps: &[u8], avcc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(sps.len() + pps.len() + avcc.len() + 16);
    push_nal(&mut out, sps);
    push_nal(&mut out, pps);
    let mut rest = avcc;
    while rest.len() >= 4 {
        let len = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        rest = &rest[4..];
        if len == 0 || rest.len() < len {
            break;
        }
        push_nal(&mut out, &rest[..len]);
        rest = &rest[len..];
    }
    out
}

fn push_nal(out: &mut Vec<u8>, nal: &[u8]) {
    if nal.is_empty() {
        return;
    }
    out.extend_from_slice(&[0, 0, 0, 1]);
    out.extend_from_slice(nal);
}

/// Builds an H.264 MP4 so the reader can be tested without a committed film.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn encode_mp4(frames: &[(u32, u32, Vec<u8>)]) -> Result<Vec<u8>, FramesError> {
    use std::io::{Cursor, Write};

    use mp4::{AvcConfig, MediaConfig, Mp4Config, Mp4Sample, Mp4Writer, TrackConfig, TrackType};
    use openh264::encoder::Encoder;
    use openh264::formats::YUVBuffer;

    let (width, height, _) = frames
        .first()
        .ok_or_else(|| FramesError::Message("encode needs a frame".into()))?;
    let mut encoder = Encoder::new()?;
    let mut nal_sets = Vec::new();
    for (_, _, rgb) in frames {
        let yuv = YUVBuffer::from_rgb8_source(openh264::formats::RgbSliceU8::new(
            rgb,
            (*width as usize, *height as usize),
        ));
        let bitstream = encoder.encode(&yuv)?;
        nal_sets.push(nal_payloads(&bitstream.to_vec()));
    }
    let mut sps = Vec::new();
    let mut pps = Vec::new();
    for nals in &nal_sets {
        for nal in nals {
            let kind = nal.first().copied().unwrap_or(0) & 0x1f;
            if kind == 7 && sps.is_empty() {
                sps.clone_from(nal);
            }
            if kind == 8 && pps.is_empty() {
                pps.clone_from(nal);
            }
        }
    }
    if sps.is_empty() || pps.is_empty() {
        return Err(FramesError::Message(
            "the encoder did not write a sequence header".into(),
        ));
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let config = Mp4Config {
            major_brand: "isom".parse()?,
            minor_version: 0,
            compatible_brands: vec!["isom".parse()?, "avc1".parse()?],
            timescale: 1000,
        };
        let mut writer = Mp4Writer::write_start(&mut cursor, &config)?;
        writer.add_track(&TrackConfig {
            track_type: TrackType::Video,
            timescale: 1000,
            language: "und".into(),
            media_conf: MediaConfig::AvcConfig(AvcConfig {
                width: *width as u16,
                height: *height as u16,
                seq_param_set: sps,
                pic_param_set: pps,
            }),
        })?;
        for (index, nals) in nal_sets.iter().enumerate() {
            let mut bytes = Vec::new();
            for nal in nals {
                let kind = nal.first().copied().unwrap_or(0) & 0x1f;
                if kind == 7 || kind == 8 {
                    continue;
                }
                let len = u32::try_from(nal.len()).unwrap_or(0).to_be_bytes();
                bytes.extend_from_slice(&len);
                bytes.extend_from_slice(nal);
            }
            writer.write_sample(
                1,
                &Mp4Sample {
                    start_time: index as u64 * 40,
                    duration: 40,
                    rendering_offset: 0,
                    is_sync: true,
                    bytes: mp4::Bytes::from(bytes),
                },
            )?;
        }
        writer.write_end()?;
    }
    cursor.flush()?;
    Ok(cursor.into_inner())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn nal_payloads(bytes: &[u8]) -> Vec<Vec<u8>> {
    openh264::nal_units(bytes)
        .map(|packet| {
            if packet.starts_with(&[0, 0, 0, 1]) {
                packet[4..].to_vec()
            } else if packet.starts_with(&[0, 0, 1]) {
                packet[3..].to_vec()
            } else {
                packet.to_vec()
            }
        })
        .filter(|nal| !nal.is_empty())
        .collect()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
        rgb.repeat((width * height) as usize)
    }

    #[test]
    fn open_counts_samples_before_any_picture_is_decoded() {
        let bytes = encode_mp4(&[
            (32, 32, solid(32, 32, [220, 10, 10])),
            (32, 32, solid(32, 32, [10, 10, 220])),
        ])
        .unwrap();
        let path = std::env::temp_dir().join(format!("aprint-frames-{}.mp4", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let mut video = Video::open(&path).unwrap();
        assert_eq!(video.sample_count(), 2);
        assert_eq!(video.codec(), "h264");
        assert!(video.decoder.is_none());
        let first = video.decode(0).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(first.index, 0);
        assert_eq!(first.width, 32);
        assert_eq!(first.height, 32);
        let mid = 16usize * 32 + 16;
        let red = first.rgba[mid * 4];
        let blue = first.rgba[mid * 4 + 2];
        assert!(red > 150, "red {red} blue {blue}");
        assert!(blue < 80, "red {red} blue {blue}");
        let again = video.decode(0).unwrap();
        assert_eq!(again.rgba, first.rgba);
        let second = video.decode(1).unwrap();
        assert_eq!(second.index, 1);
        let back = video.decode(0).unwrap();
        assert_eq!(back.rgba, first.rgba);
    }

    #[test]
    #[ignore]
    fn les_pantins_keeps_a_frame_without_decoding_it_again() {
        let path = std::path::PathBuf::from(
            "/home/use/aprint_contributions/plf/2021-04_numerisations/Les pantins/lespantins.mp4",
        );
        let mut video = Video::open(&path).unwrap();
        let started = std::time::Instant::now();
        let first = video.decode(0).unwrap();
        let opened = started.elapsed();
        let started = std::time::Instant::now();
        let again = video.decode(0).unwrap();
        let repeated = started.elapsed();
        assert_eq!(again.rgba, first.rgba);
        assert!(
            repeated < opened / 4,
            "repeat {repeated:?} was not cheaper than the first decode {opened:?}"
        );
        let started = std::time::Instant::now();
        let later = video.decode(30).unwrap();
        let jumped = started.elapsed();
        assert_eq!(later.index, 30);
        assert_eq!(later.width, 1920);
        eprintln!("frame 0 {opened:?}, same frame {repeated:?}, frame 30 {jumped:?}");
    }
}
