//! ISO MP4: AV1 frames from `rav1e`, Opus packets from `opus-pure`.

use std::collections::HashSet;

use aprint_kernel::{Book, HoleId};
use opus_pure::{Application, OpusEncoder, OpusHead, MAX_PACKET_BYTES};
use rav1e::prelude::*;

use crate::mov::{self, Put};
use crate::paint::{self, Rgb};
use crate::{
    check_options, duration_us, error_ids, frame_count, samples_for, MovieOptions, VideoError, FPS,
    TAIL_US,
};

const OPUS_RATE: u32 = 48_000;
const OPUS_FRAME: usize = 960;
const OPUS_BITRATE: i32 = 128_000;
/// rav1e speed 0 is slowest. 8 keeps a long book from taking the evening.
const AV1_SPEED: u8 = 8;
const AV1_QUANTIZER: usize = 60;

struct Picture {
    data: Vec<u8>,
    key: bool,
}

pub(crate) fn write(
    book: &Book,
    interleaved_stereo: &[f32],
    sample_rate: u32,
    options: &MovieOptions,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<Vec<u8>, VideoError> {
    check_options(options, sample_rate)?;
    if !options.width.is_multiple_of(2) || !options.height.is_multiple_of(2) {
        return Err(mov::message(
            "an MP4 picture needs an even width and height",
        ));
    }
    let pcm_frames = interleaved_stereo.len() / 2;
    let duration = duration_us(book, pcm_frames, sample_rate);
    let frames = frame_count(duration);
    let errors = if options.layers.errors {
        error_ids(book)
    } else {
        HashSet::new()
    };
    let pictured = book.length_us().0.saturating_add(TAIL_US).max(0);
    let source_frames = samples_for(frames, sample_rate)?;
    let opus_frames = opus_sample_count(frames)?;
    let pcm = padded_stereo(interleaved_stereo, source_frames);
    let pcm = resample_stereo(&pcm, source_frames, opus_frames);
    let (opus, pre_skip) = encode_opus(&pcm, progress)?;
    crate::report(progress, 0.05)?;
    let (video, sequence) = encode_av1(book, options, frames, pictured, &errors, progress)?;
    if video.len() != usize::try_from(frames).unwrap_or(usize::MAX) {
        return Err(mov::message(
            "the encoder did not return one packet per frame",
        ));
    }
    let bytes = mux(
        options.width,
        options.height,
        frames,
        pre_skip,
        &sequence,
        &video,
        &opus,
    )?;
    crate::report(progress, 1.0)?;
    Ok(bytes)
}

fn opus_sample_count(video_frames: u32) -> Result<usize, VideoError> {
    let samples = u64::from(video_frames) * u64::from(OPUS_RATE) / u64::from(FPS);
    let samples = usize::try_from(samples).map_err(|_| mov::message("the movie is too long"))?;
    if !samples.is_multiple_of(OPUS_FRAME) {
        return Err(mov::message(
            "the soundtrack does not fill whole Opus frames",
        ));
    }
    Ok(samples)
}

fn padded_stereo(interleaved: &[f32], frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames.saturating_mul(2)];
    let have = (interleaved.len() / 2).min(frames);
    out[..have * 2].copy_from_slice(&interleaved[..have * 2]);
    out
}

fn resample_stereo(input: &[f32], in_frames: usize, out_frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(out_frames.saturating_mul(2));
    if out_frames == 0 {
        return out;
    }
    if in_frames == 0 {
        out.resize(out_frames * 2, 0.0);
        return out;
    }
    for index in 0..out_frames {
        let pos = (index as f64) * (in_frames as f64) / (out_frames as f64);
        let i0 = (pos.floor() as usize).min(in_frames - 1);
        let i1 = (i0 + 1).min(in_frames - 1);
        let frac = (pos - i0 as f64) as f32;
        for channel in 0..2 {
            let a = input.get(i0 * 2 + channel).copied().unwrap_or(0.0);
            let b = input.get(i1 * 2 + channel).copied().unwrap_or(0.0);
            out.push(a + (b - a) * frac);
        }
    }
    out
}

fn encode_opus(
    pcm: &[f32],
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(Vec<Vec<u8>>, u16), VideoError> {
    let mut encoder = OpusEncoder::new(
        i32::try_from(OPUS_RATE).unwrap_or(48_000),
        2,
        Application::Audio,
    )
    .map_err(|err| mov::message(&err.to_string()))?;
    encoder.bitrate_bps = OPUS_BITRATE;
    let pre_skip = OpusHead::for_encoder(&encoder, OPUS_RATE).pre_skip;
    let mut packet = vec![0u8; MAX_PACKET_BYTES];
    let mut packets = Vec::new();
    for (index, chunk) in pcm.as_chunks::<{ OPUS_FRAME * 2 }>().0.iter().enumerate() {
        if index.is_multiple_of(32) {
            crate::report(progress, 0.04)?;
        }
        let written = encoder
            .encode(chunk, OPUS_FRAME, &mut packet)
            .map_err(|err| mov::message(&err.to_string()))?;
        if written == 0 {
            return Err(mov::message("Opus wrote an empty packet"));
        }
        packets.push(packet[..written].to_vec());
    }
    if packets.is_empty() {
        return Err(mov::message("the movie has no audio frames"));
    }
    Ok((packets, pre_skip))
}

fn encode_av1(
    book: &Book,
    options: &MovieOptions,
    frames: u32,
    pictured: i64,
    errors: &HashSet<HoleId>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Result<(Vec<Picture>, Vec<u8>), VideoError> {
    let mut enc = EncoderConfig::with_speed_preset(AV1_SPEED);
    enc.width = usize::try_from(options.width).unwrap_or(0);
    enc.height = usize::try_from(options.height).unwrap_or(0);
    enc.time_base = Rational::new(1, u64::from(FPS));
    enc.low_latency = true;
    enc.quantizer = AV1_QUANTIZER;
    enc.bitrate = 0;
    enc.pixel_range = PixelRange::Full;
    enc.chroma_sampling = ChromaSampling::Cs420;
    enc.chroma_sample_position = ChromaSamplePosition::Unknown;
    enc.color_description = Some(ColorDescription {
        color_primaries: ColorPrimaries::BT709,
        transfer_characteristics: TransferCharacteristics::BT709,
        matrix_coefficients: MatrixCoefficients::BT709,
    });
    // Level 31 matches the fixed field `rav1e` writes into the av1C record.
    enc.level_idx = Some(31);
    enc.set_key_frame_interval(u64::from(FPS), u64::from(FPS) * 2);
    enc.enable_timing_info = false;

    let cfg = Config::new().with_encoder_config(enc);
    let mut ctx: Context<u8> = cfg
        .new_context()
        .map_err(|err| mov::message(&err.to_string()))?;
    let mut header = ctx.container_sequence_header();
    let mut pictures = Vec::with_capacity(usize::try_from(frames).unwrap_or(0));
    for index in 0..frames {
        let started = f64::from(index) / f64::from(frames.max(1));
        crate::report(progress, (0.05 + started * 0.93) as f32)?;
        let time = (i64::from(index) * 1_000_000 / i64::from(FPS)).min(pictured);
        let rgb = paint::render_frame(book, time, options, errors)?;
        let mut frame = ctx.new_frame();
        fill_yuv(&mut frame, &rgb);
        ctx.send_frame(frame)
            .map_err(|err| mov::message(&err.to_string()))?;
        take_packets(&mut ctx, &mut pictures, false)?;
    }
    ctx.flush();
    take_packets(&mut ctx, &mut pictures, true)?;
    let sequence = pictures
        .iter()
        .find_map(|picture| sequence_obu(&picture.data))
        .ok_or_else(|| mov::message("the encoder did not write a sequence header"))?;
    header.extend_from_slice(&sequence);
    Ok((pictures, header))
}

fn take_packets(
    ctx: &mut Context<u8>,
    pictures: &mut Vec<Picture>,
    flushing: bool,
) -> Result<(), VideoError> {
    let mut waiting = 0u32;
    loop {
        match ctx.receive_packet() {
            Ok(packet) => {
                waiting = 0;
                pictures.push(Picture {
                    key: packet.frame_type.all_intra(),
                    data: packet.data,
                });
            }
            Err(EncoderStatus::NeedMoreData) if !flushing => return Ok(()),
            Err(EncoderStatus::LimitReached) => return Ok(()),
            Err(EncoderStatus::Encoded) | Err(EncoderStatus::NeedMoreData) => {
                waiting += 1;
                if waiting > 8 {
                    return if flushing {
                        Err(mov::message("the encoder did not finish the movie"))
                    } else {
                        Ok(())
                    };
                }
            }
            Err(err) => return Err(mov::message(&err.to_string())),
        }
    }
}

fn fill_yuv(frame: &mut Frame<u8>, rgb: &Rgb) {
    let width = usize::try_from(rgb.width).unwrap_or(0);
    let height = usize::try_from(rgb.height).unwrap_or(0);
    write_luma(&mut frame.planes[0], &rgb.rgb, width, height);
    write_chroma(&mut frame.planes[1], &rgb.rgb, width, height, Chroma::U);
    write_chroma(&mut frame.planes[2], &rgb.rgb, width, height, Chroma::V);
    for plane in &mut frame.planes {
        plane.pad(width, height);
    }
}

fn write_luma(plane: &mut Plane<u8>, rgb: &[u8], width: usize, height: usize) {
    let stride = plane.cfg.stride;
    let x0 = plane.cfg.xorigin;
    let y0 = plane.cfg.yorigin;
    for row in 0..height {
        for col in 0..width {
            let index = (row * width + col) * 3;
            let (y, _, _) = yuv(rgb[index], rgb[index + 1], rgb[index + 2]);
            plane.data[(y0 + row) * stride + x0 + col] = y;
        }
    }
}

#[derive(Clone, Copy)]
enum Chroma {
    U,
    V,
}

fn write_chroma(plane: &mut Plane<u8>, rgb: &[u8], width: usize, height: usize, channel: Chroma) {
    let stride = plane.cfg.stride;
    let x0 = plane.cfg.xorigin;
    let y0 = plane.cfg.yorigin;
    for row in 0..height / 2 {
        for col in 0..width / 2 {
            let mut sum = 0u16;
            for dy in 0..2 {
                for dx in 0..2 {
                    let x = col * 2 + dx;
                    let y = row * 2 + dy;
                    let index = (y * width + x) * 3;
                    let (_, u, v) = yuv(rgb[index], rgb[index + 1], rgb[index + 2]);
                    sum += u16::from(match channel {
                        Chroma::U => u,
                        Chroma::V => v,
                    });
                }
            }
            plane.data[(y0 + row) * stride + x0 + col] = u8::try_from(sum / 4).unwrap_or(0);
        }
    }
}

fn yuv(red: u8, green: u8, blue: u8) -> (u8, u8, u8) {
    let r = f32::from(red);
    let g = f32::from(green);
    let b = f32::from(blue);
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let u = (b - y) / 1.8556 + 128.0;
    let v = (r - y) / 1.5748 + 128.0;
    (byte(y), byte(u), byte(v))
}

fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn sequence_obu(packet: &[u8]) -> Option<Vec<u8>> {
    let mut index = 0;
    while index < packet.len() {
        let header = packet[index];
        if header & 0x80 != 0 {
            return None;
        }
        let obu_type = (header >> 3) & 0x0f;
        let extension = usize::from((header >> 2) & 1);
        let has_size = (header >> 1) & 1 == 1;
        if !has_size {
            return None;
        }
        let (size, leb_len) = leb128(&packet[index + 1 + extension..])?;
        let start = index;
        index = index + 1 + extension + leb_len + size;
        if index > packet.len() {
            return None;
        }
        if obu_type == 1 {
            return Some(packet[start..index].to_vec());
        }
    }
    None
}

fn leb128(data: &[u8]) -> Option<(usize, usize)> {
    let mut value = 0usize;
    for i in 0..8 {
        let byte = *data.get(i)?;
        value |= usize::from(byte & 0x7f) << (i * 7);
        if byte & 0x80 == 0 {
            return Some((value, i + 1));
        }
    }
    None
}

fn mux(
    width: u32,
    height: u32,
    frames: u32,
    pre_skip: u16,
    av1c_body: &[u8],
    video: &[Picture],
    opus: &[Vec<u8>],
) -> Result<Vec<u8>, VideoError> {
    let mut payload = Vec::new();
    let mut video_sizes = Vec::with_capacity(video.len());
    for picture in video {
        video_sizes.push(mov::u32_len(picture.data.len())?);
        payload.extend_from_slice(&picture.data);
    }
    let audio_at = mov::u32_len(payload.len())?;
    let mut audio_sizes = Vec::with_capacity(opus.len());
    for packet in opus {
        audio_sizes.push(mov::u32_len(packet.len())?);
        payload.extend_from_slice(packet);
    }
    let ftyp = ftyp()?;
    let base = mov::u32_len(ftyp.len())?
        .checked_add(8)
        .ok_or_else(|| mov::message("the movie is too long"))?;
    let audio_offset = base
        .checked_add(audio_at)
        .ok_or_else(|| mov::message("the movie is too long"))?;
    let mdat = mov::atom(b"mdat", &payload)?;
    let video_frames = mov::u32_len(video.len())?;
    let audio_packets = mov::u32_len(opus.len())?;
    let audio_samples = audio_packets
        .checked_mul(u32::try_from(OPUS_FRAME).unwrap_or(0))
        .ok_or_else(|| mov::message("the movie is too long"))?;
    let sync = video
        .iter()
        .enumerate()
        .filter(|(_, picture)| picture.key)
        .map(|(index, _)| mov::u32_len(index + 1))
        .collect::<Result<Vec<_>, _>>()?;
    if sync.is_empty() {
        return Err(mov::message("the movie has no key frame"));
    }
    let video_trak = video_trak(
        width,
        height,
        frames,
        video_frames,
        av1c_body,
        &video_sizes,
        base,
        &sync,
    )?;
    let audio_trak = audio_trak(
        frames,
        audio_packets,
        audio_samples,
        pre_skip,
        &audio_sizes,
        audio_offset,
    )?;
    let header = mov::mvhd(FPS, frames)?;
    let moov = mov::atom_parts(b"moov", &[&header, &video_trak, &audio_trak])?;
    let mut file = ftyp;
    file.extend(mdat);
    file.extend(moov);
    Ok(file)
}

// The picture size, the two durations, and the sample table are one trak.
#[allow(clippy::too_many_arguments)]
fn video_trak(
    width: u32,
    height: u32,
    movie_duration: u32,
    frames: u32,
    av1c_body: &[u8],
    sizes: &[u32],
    offset: u32,
    sync: &[u32],
) -> Result<Vec<u8>, VideoError> {
    let tkhd = mov::tkhd(1, movie_duration, 0, width, height)?;
    let mdhd = mov::mdhd(FPS, frames)?;
    let handler = iso_hdlr(b"vide", "VideoHandler")?;
    let vmhd = mov::vmhd()?;
    let data = iso_hdlr(b"url ", "DataHandler")?;
    let dinf = mov::dinf()?;
    let stsd = mov::stsd(&av01_entry(width, height, av1c_body)?)?;
    let stts = mov::stts(frames, 1)?;
    let stss = stss(sync)?;
    let stsc = mov::stsc(frames)?;
    let stsz = mov::stsz_table(sizes)?;
    let stco = mov::stco(&[offset])?;
    let stbl = mov::atom_parts(b"stbl", &[&stsd, &stts, &stss, &stsc, &stsz, &stco])?;
    let minf = mov::atom_parts(b"minf", &[&vmhd, &data, &dinf, &stbl])?;
    let mdia = mov::atom_parts(b"mdia", &[&mdhd, &handler, &minf])?;
    mov::atom_parts(b"trak", &[&tkhd, &mdia])
}

fn audio_trak(
    movie_duration: u32,
    packets: u32,
    samples: u32,
    pre_skip: u16,
    sizes: &[u32],
    offset: u32,
) -> Result<Vec<u8>, VideoError> {
    let tkhd = mov::tkhd(2, movie_duration, 0x0100, 0, 0)?;
    let mdhd = mov::mdhd(OPUS_RATE, samples)?;
    let handler = iso_hdlr(b"soun", "SoundHandler")?;
    let smhd = mov::smhd()?;
    let data = iso_hdlr(b"url ", "DataHandler")?;
    let dinf = mov::dinf()?;
    let stsd = mov::stsd(&opus_entry(pre_skip)?)?;
    let stts = mov::stts(packets, u32::try_from(OPUS_FRAME).unwrap_or(0))?;
    let stsc = mov::stsc(packets)?;
    let stsz = mov::stsz_table(sizes)?;
    let stco = mov::stco(&[offset])?;
    let stbl = mov::atom_parts(b"stbl", &[&stsd, &stts, &stsc, &stsz, &stco])?;
    let minf = mov::atom_parts(b"minf", &[&smhd, &data, &dinf, &stbl])?;
    let mdia = mov::atom_parts(b"mdia", &[&mdhd, &handler, &minf])?;
    mov::atom_parts(b"trak", &[&tkhd, &mdia])
}

fn ftyp() -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.cc(b"isom");
    body.u32(0);
    body.cc(b"isom");
    body.cc(b"iso2");
    body.cc(b"mp41");
    body.cc(b"av01");
    mov::atom(b"ftyp", &body)
}

fn iso_hdlr(kind: &[u8; 4], name: &str) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(0);
    body.cc(kind);
    body.u32(0);
    body.u32(0);
    body.u32(0);
    body.extend_from_slice(name.as_bytes());
    body.u8(0);
    mov::atom(b"hdlr", &body)
}

fn av01_entry(width: u32, height: u32, av1c_body: &[u8]) -> Result<Vec<u8>, VideoError> {
    let width = u16::try_from(width).map_err(|_| mov::message("picture width does not fit"))?;
    let height = u16::try_from(height).map_err(|_| mov::message("picture height does not fit"))?;
    let mut body = Vec::new();
    body.cc(b"av01");
    body.extend_from_slice(&[0; 6]);
    body.u16(1);
    body.u16(0);
    body.u16(0);
    body.u32(0);
    body.u32(0);
    body.u32(0);
    body.u16(width);
    body.u16(height);
    body.u32(0x0048_0000);
    body.u32(0x0048_0000);
    body.u32(0);
    body.u16(1);
    body.extend_from_slice(&compressor_name(b"AV1"));
    body.u16(24);
    body.u16(0xFFFF);
    body.extend(mov::atom(b"av1C", av1c_body)?);
    body.extend(colr()?);
    sized(body)
}

fn opus_entry(pre_skip: u16) -> Result<Vec<u8>, VideoError> {
    let rate = OPUS_RATE
        .checked_shl(16)
        .ok_or_else(|| mov::message("sample rate does not fit"))?;
    let mut body = Vec::new();
    body.cc(b"Opus");
    body.extend_from_slice(&[0; 6]);
    body.u16(1);
    body.u16(0);
    body.u16(0);
    body.u32(0);
    body.u16(2);
    body.u16(16);
    body.u16(0);
    body.u16(0);
    body.u32(rate);
    body.extend(dops(pre_skip)?);
    sized(body)
}

fn dops(pre_skip: u16) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    // ISO BMFF dOps version is 0. The Ogg OpusHead version is 1, and players reject that here.
    body.u8(0);
    body.u8(2);
    body.u16(pre_skip);
    body.u32(OPUS_RATE);
    body.u16(0);
    body.u8(0);
    mov::atom(b"dOps", &body)
}

fn colr() -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.cc(b"nclx");
    body.u16(1);
    body.u16(1);
    body.u16(1);
    body.u8(0x80);
    mov::atom(b"colr", &body)
}

fn compressor_name(text: &[u8]) -> [u8; 32] {
    let mut name = [0u8; 32];
    let count = text.len().min(31);
    name[0] = u8::try_from(count).unwrap_or(0);
    name[1..1 + count].copy_from_slice(&text[..count]);
    name
}

fn stss(sync: &[u32]) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(mov::u32_len(sync.len())?);
    for sample in sync {
        body.u32(*sample);
    }
    mov::atom(b"stss", &body)
}

fn sized(body: Vec<u8>) -> Result<Vec<u8>, VideoError> {
    let mut entry = Vec::new();
    entry.u32(mov::u32_len(4 + body.len())?);
    entry.extend(body);
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::resample_stereo;

    #[test]
    fn a_constant_signal_survives_resampling() {
        let input = vec![0.25f32; 1_764 * 2];
        let out = resample_stereo(&input, 1_764, 1_920);
        assert_eq!(out.len(), 1_920 * 2);
        assert!(out.iter().all(|sample| (sample - 0.25).abs() < 1e-4));
    }

    #[test]
    fn silence_stays_silence() {
        let out = resample_stereo(&[0.0; 8], 4, 6);
        assert!(out.iter().all(|sample| *sample == 0.0));
    }
}
