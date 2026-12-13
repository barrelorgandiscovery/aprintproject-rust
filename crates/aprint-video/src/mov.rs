//! QuickTime movie: one JPEG sample per frame, and stereo 16-bit PCM.

use crate::VideoError;

const FPS: u32 = crate::FPS;

pub(crate) fn pcm_s16le(interleaved: &[f32], frames: usize) -> Vec<u8> {
    let mut out = vec![0u8; frames.saturating_mul(4)];
    let have = interleaved.len() / 2;
    let count = have.min(frames);
    for index in 0..count {
        for channel in 0..2 {
            let sample = interleaved[index * 2 + channel].clamp(-1.0, 1.0);
            let scaled = (sample * f32::from(i16::MAX)) as i16;
            let bytes = scaled.to_le_bytes();
            let at = (index * 2 + channel) * 2;
            out[at] = bytes[0];
            out[at + 1] = bytes[1];
        }
    }
    out
}

pub(crate) fn mux(
    width: u32,
    height: u32,
    sample_rate: u32,
    jpegs: &[Vec<u8>],
    pcm: &[u8],
) -> Result<Vec<u8>, VideoError> {
    if jpegs.is_empty() {
        return Err(message("the movie has no frames"));
    }
    if sample_rate == 0 {
        return Err(message("the sample rate is zero"));
    }
    if !pcm.len().is_multiple_of(4) {
        return Err(message("audio is not whole stereo frames"));
    }
    let mut payload = Vec::new();
    let mut sizes = Vec::with_capacity(jpegs.len());
    let mut local = Vec::with_capacity(jpegs.len());
    for jpeg in jpegs {
        if jpeg.len() < 2 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
            return Err(message("a frame is not a JPEG"));
        }
        local.push(u32_len(payload.len())?);
        sizes.push(u32_len(jpeg.len())?);
        payload.extend_from_slice(jpeg);
    }
    let audio_at = u32_len(payload.len())?;
    payload.extend_from_slice(pcm);

    let ftyp = ftyp()?;
    let base = u32_len(ftyp.len())?.checked_add(8).ok_or_else(too_long)?;
    let mut video_offsets = Vec::with_capacity(local.len());
    for offset in local {
        video_offsets.push(base.checked_add(offset).ok_or_else(too_long)?);
    }
    let audio_offset = base.checked_add(audio_at).ok_or_else(too_long)?;
    let mdat = atom(b"mdat", &payload)?;
    let video_frames = u32_len(jpegs.len())?;
    let audio_frames = u32_len(pcm.len() / 4)?;
    if audio_frames == 0 {
        return Err(message("the movie has no audio frames"));
    }
    let video = video_trak(
        width,
        height,
        video_frames,
        audio_frames,
        &sizes,
        &video_offsets,
    )?;
    let audio = audio_trak(sample_rate, audio_frames, audio_offset)?;
    let header = mvhd(sample_rate, audio_frames)?;
    let moov = atom_parts(b"moov", &[&header, &video, &audio])?;
    let mut file = ftyp;
    file.extend(mdat);
    file.extend(moov);
    Ok(file)
}

fn video_trak(
    width: u32,
    height: u32,
    frames: u32,
    movie_duration: u32,
    sizes: &[u32],
    offsets: &[u32],
) -> Result<Vec<u8>, VideoError> {
    let tkhd = tkhd(1, movie_duration, 0, width, height)?;
    let mdhd = mdhd(FPS, frames)?;
    let handler = hdlr(b"mhlr", b"vide", "VideoHandler")?;
    let media_header = vmhd()?;
    let data = hdlr(b"dhlr", b"url ", "DataHandler")?;
    let dinf = dinf()?;
    let stsd = stsd(&jpeg_entry(width, height)?)?;
    let stts = stts(frames, 1)?;
    let stsc = stsc(1)?;
    let stsz = stsz_table(sizes)?;
    let stco = stco(offsets)?;
    let stbl = atom_parts(b"stbl", &[&stsd, &stts, &stsc, &stsz, &stco])?;
    let minf = atom_parts(b"minf", &[&media_header, &data, &dinf, &stbl])?;
    let mdia = atom_parts(b"mdia", &[&mdhd, &handler, &minf])?;
    atom_parts(b"trak", &[&tkhd, &mdia])
}

fn audio_trak(sample_rate: u32, frames: u32, offset: u32) -> Result<Vec<u8>, VideoError> {
    let tkhd = tkhd(2, frames, 0x0100, 0, 0)?;
    let mdhd = mdhd(sample_rate, frames)?;
    let handler = hdlr(b"mhlr", b"soun", "SoundHandler")?;
    let media_header = smhd()?;
    let data = hdlr(b"dhlr", b"url ", "DataHandler")?;
    let dinf = dinf()?;
    let stsd = stsd(&sowt_entry(sample_rate)?)?;
    let stts = stts(frames, 1)?;
    let stsc = stsc(frames)?;
    let stsz = stsz_fixed(4, frames)?;
    let stco = stco(&[offset])?;
    let stbl = atom_parts(b"stbl", &[&stsd, &stts, &stsc, &stsz, &stco])?;
    let minf = atom_parts(b"minf", &[&media_header, &data, &dinf, &stbl])?;
    let mdia = atom_parts(b"mdia", &[&mdhd, &handler, &minf])?;
    atom_parts(b"trak", &[&tkhd, &mdia])
}

fn ftyp() -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.cc(b"qt  ");
    body.u32(0x200);
    body.cc(b"qt  ");
    atom(b"ftyp", &body)
}

pub(crate) fn mvhd(timescale: u32, duration: u32) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(0);
    body.u32(0);
    body.u32(timescale);
    body.u32(duration);
    body.u32(0x0001_0000);
    body.u16(0x0100);
    body.u16(0);
    body.u32(0);
    body.u32(0);
    matrix(&mut body);
    for _ in 0..6 {
        body.u32(0);
    }
    body.u32(3);
    atom(b"mvhd", &body)
}

pub(crate) fn tkhd(
    track_id: u32,
    duration: u32,
    volume: u16,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0x0000_0007);
    body.u32(0);
    body.u32(0);
    body.u32(track_id);
    body.u32(0);
    body.u32(duration);
    body.u32(0);
    body.u32(0);
    body.u16(0);
    body.u16(0);
    body.u16(volume);
    body.u16(0);
    matrix(&mut body);
    body.u32(width.checked_shl(16).ok_or_else(too_long)?);
    body.u32(height.checked_shl(16).ok_or_else(too_long)?);
    atom(b"tkhd", &body)
}

pub(crate) fn mdhd(timescale: u32, duration: u32) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(0);
    body.u32(0);
    body.u32(timescale);
    body.u32(duration);
    body.u16(0x55C4);
    body.u16(0);
    atom(b"mdhd", &body)
}

fn hdlr(component: &[u8; 4], subtype: &[u8; 4], name: &str) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.cc(component);
    body.cc(subtype);
    body.u32(0);
    body.u32(0);
    body.u32(0);
    let bytes = name.as_bytes();
    let count = bytes.len().min(255);
    body.u8(u8::try_from(count).unwrap_or(255));
    body.extend_from_slice(&bytes[..count]);
    body.u8(0);
    atom(b"hdlr", &body)
}

pub(crate) fn vmhd() -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(1);
    body.u16(0);
    body.u16(0);
    body.u16(0);
    body.u16(0);
    atom(b"vmhd", &body)
}

pub(crate) fn smhd() -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u16(0);
    body.u16(0);
    atom(b"smhd", &body)
}

pub(crate) fn dinf() -> Result<Vec<u8>, VideoError> {
    let url = atom(b"url ", &1u32.to_be_bytes())?;
    let mut body = Vec::new();
    body.u32(0);
    body.u32(1);
    body.extend(url);
    let dref = atom(b"dref", &body)?;
    atom(b"dinf", &dref)
}

pub(crate) fn stsd(entry: &[u8]) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(1);
    body.extend_from_slice(entry);
    atom(b"stsd", &body)
}

fn jpeg_entry(width: u32, height: u32) -> Result<Vec<u8>, VideoError> {
    let width = u16::try_from(width).map_err(|_| message("picture width does not fit"))?;
    let height = u16::try_from(height).map_err(|_| message("picture height does not fit"))?;
    let mut body = Vec::new();
    body.cc(b"jpeg");
    body.extend_from_slice(&[0; 6]);
    body.u16(1);
    body.u16(0);
    body.u16(0);
    body.u32(0);
    body.u32(0);
    body.u32(0x200);
    body.u16(width);
    body.u16(height);
    body.u32(0x0048_0000);
    body.u32(0x0048_0000);
    body.u32(0);
    body.u16(1);
    body.extend_from_slice(&compressor_name());
    body.u16(24);
    body.u16(0xFFFF);
    sized(body)
}

fn sowt_entry(sample_rate: u32) -> Result<Vec<u8>, VideoError> {
    let rate = sample_rate
        .checked_shl(16)
        .ok_or_else(|| message("sample rate does not fit a QuickTime sound description"))?;
    let mut body = Vec::new();
    body.cc(b"sowt");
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
    sized(body)
}

fn compressor_name() -> [u8; 32] {
    let mut name = [0u8; 32];
    let text = b"Photo-JPEG";
    name[0] = u8::try_from(text.len()).unwrap_or(0);
    name[1..1 + text.len()].copy_from_slice(text);
    name
}

pub(crate) fn stts(count: u32, delta: u32) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(1);
    body.u32(count);
    body.u32(delta);
    atom(b"stts", &body)
}

pub(crate) fn stsc(samples_per_chunk: u32) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(1);
    body.u32(1);
    body.u32(samples_per_chunk);
    body.u32(1);
    atom(b"stsc", &body)
}

pub(crate) fn stsz_table(sizes: &[u32]) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(0);
    body.u32(u32_len(sizes.len())?);
    for size in sizes {
        body.u32(*size);
    }
    atom(b"stsz", &body)
}

fn stsz_fixed(sample_size: u32, count: u32) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(sample_size);
    body.u32(count);
    atom(b"stsz", &body)
}

pub(crate) fn stco(offsets: &[u32]) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    body.u32(0);
    body.u32(u32_len(offsets.len())?);
    for offset in offsets {
        body.u32(*offset);
    }
    atom(b"stco", &body)
}

fn matrix(body: &mut Vec<u8>) {
    for value in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        body.u32(value);
    }
}

fn sized(body: Vec<u8>) -> Result<Vec<u8>, VideoError> {
    let mut entry = Vec::new();
    entry.u32(u32_len(4 + body.len())?);
    entry.extend(body);
    Ok(entry)
}

pub(crate) fn atom(kind: &[u8; 4], body: &[u8]) -> Result<Vec<u8>, VideoError> {
    let size = u32_len(8usize.checked_add(body.len()).ok_or_else(too_long)?)?;
    let mut out = Vec::with_capacity(body.len() + 8);
    out.u32(size);
    out.cc(kind);
    out.extend_from_slice(body);
    Ok(out)
}

pub(crate) fn atom_parts(kind: &[u8; 4], parts: &[&[u8]]) -> Result<Vec<u8>, VideoError> {
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(part);
    }
    atom(kind, &body)
}

pub(crate) fn u32_len(len: usize) -> Result<u32, VideoError> {
    u32::try_from(len).map_err(|_| too_long())
}

fn too_long() -> VideoError {
    message("the movie is too long")
}

pub(crate) fn message(text: &str) -> VideoError {
    VideoError::Message(text.to_string())
}

pub(crate) trait Put {
    fn u8(&mut self, value: u8);
    fn u16(&mut self, value: u16);
    fn u32(&mut self, value: u32);
    fn cc(&mut self, value: &[u8; 4]);
}

impl Put for Vec<u8> {
    fn u8(&mut self, value: u8) {
        self.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.extend_from_slice(&value.to_be_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.extend_from_slice(&value.to_be_bytes());
    }

    fn cc(&mut self, value: &[u8; 4]) {
        self.extend_from_slice(value);
    }
}
