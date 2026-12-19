//! Turn captured frames into a normalized `.bookimage`.
//!
//! The geometry is [`CaptureWindow`]. This crate writes pixels and does not
//! open a window.

#![forbid(unsafe_code)]

mod advance;
mod suggest;

use std::fs;
use std::path::{Path, PathBuf};

use aprint_formats::BookTile;
use aprint_kernel::{CaptureWindow, ImageryError, SourcePx};
use thiserror::Error;

/// A tile taller than this asks before the strip is written.
pub const TILE_SIDE_ASK: u32 = 800;

/// Why a stitch or a saved window was refused.
#[derive(Debug, Error)]
pub enum ScanError {
    #[error(transparent)]
    Imagery(#[from] ImageryError),
    #[error(transparent)]
    Format(#[from] aprint_formats::FormatError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Message(String),
}

/// The handles, the film, and the instrument, stored beside a `.bookimage`.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureMapping {
    pub window: CaptureWindow,
    pub video: PathBuf,
    pub instrument: String,
}

/// `{file}.bookimage` stores its window in `{file}.bookimage.capture`.
pub fn mapping_path(bookimage: &Path) -> PathBuf {
    let mut name = bookimage
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| "bookimage".into());
    name.push(".capture");
    bookimage.with_file_name(name)
}

pub fn write_mapping(path: &Path, mapping: &CaptureMapping) -> Result<(), ScanError> {
    let window = &mapping.window;
    let text = format!(
        "version 1\norigin_x {ox}\norigin_y {oy}\ntravel_x {tx}\ntravel_y {ty}\nwidth_x {wx}\nwidth_y {wy}\noverlap_px {overlap}\nframe_step {step}\nflipped {flipped}\nvideo {video}\ninstrument {instrument}\n",
        ox = window.origin().x,
        oy = window.origin().y,
        tx = window.travel().x,
        ty = window.travel().y,
        wx = window.width().x,
        wy = window.width().y,
        overlap = window.overlap_px(),
        step = window.frame_step(),
        flipped = u8::from(window.flipped()),
        video = mapping.video.display(),
        instrument = mapping.instrument,
    );
    fs::write(path, text)?;
    Ok(())
}

pub fn read_mapping(path: &Path) -> Result<CaptureMapping, ScanError> {
    let text = fs::read_to_string(path)?;
    let mut origin_x = None;
    let mut origin_y = None;
    let mut travel_x = None;
    let mut travel_y = None;
    let mut width_x = None;
    let mut width_y = None;
    let mut overlap = None;
    let mut step = None;
    let mut flipped = None;
    let mut video = None;
    let mut instrument = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        match key {
            "origin_x" => origin_x = value.parse().ok(),
            "origin_y" => origin_y = value.parse().ok(),
            "travel_x" => travel_x = value.parse().ok(),
            "travel_y" => travel_y = value.parse().ok(),
            "width_x" => width_x = value.parse().ok(),
            "width_y" => width_y = value.parse().ok(),
            "overlap_px" => overlap = value.parse().ok(),
            "frame_step" => step = value.parse().ok(),
            "flipped" => flipped = value.parse::<u8>().ok(),
            "video" => video = Some(PathBuf::from(value)),
            "instrument" => instrument = Some(value.to_string()),
            _ => {}
        }
    }
    let window = CaptureWindow::try_new(
        SourcePx {
            x: origin_x.ok_or_else(|| ScanError::Message("mapping has no origin".into()))?,
            y: origin_y.ok_or_else(|| ScanError::Message("mapping has no origin".into()))?,
        },
        SourcePx {
            x: travel_x.ok_or_else(|| ScanError::Message("mapping has no travel".into()))?,
            y: travel_y.ok_or_else(|| ScanError::Message("mapping has no travel".into()))?,
        },
        SourcePx {
            x: width_x.ok_or_else(|| ScanError::Message("mapping has no width".into()))?,
            y: width_y.ok_or_else(|| ScanError::Message("mapping has no width".into()))?,
        },
        overlap.ok_or_else(|| ScanError::Message("mapping has no overlap".into()))?,
        step.ok_or_else(|| ScanError::Message("mapping has no frame step".into()))?,
    )?;
    let mut window = window;
    if flipped == Some(u8::from(!window.flipped())) {
        window.mirror_width();
    }
    Ok(CaptureMapping {
        window,
        video: video.ok_or_else(|| ScanError::Message("mapping has no video".into()))?,
        instrument: instrument
            .ok_or_else(|| ScanError::Message("mapping has no instrument".into()))?,
    })
}

/// Scale that makes the tile side `target` pixels. One factor for both axes.
pub fn pixel_scale_to(window: &CaptureWindow, target: u32) -> Result<f64, ScanError> {
    let side = window.tile_side()?;
    if target == 0 {
        return Err(ScanError::Message("tile side must be at least 1".into()));
    }
    Ok(f64::from(target) / f64::from(side))
}

/// Output size of one warped frame, in pixels.
pub fn slice_size(window: &CaptureWindow, pixel_scale: f64) -> Result<(u32, u32), ScanError> {
    let scale = positive_scale(pixel_scale)?;
    let width = (window.travel_len() * scale).round().max(1.0);
    let height = (f64::from(window.tile_side()?) * scale).round().max(1.0);
    Ok((width as u32, height as u32))
}

/// Rotates one frame so travel is horizontal and the width side is downward.
pub fn warp_frame(
    frame: &BookTile,
    window: &CaptureWindow,
    pixel_scale: f64,
) -> Result<BookTile, ScanError> {
    let (width, height) = slice_size(window, pixel_scale)?;
    let corners = window.rectangle();
    let along = (corners[1].x - corners[0].x, corners[1].y - corners[0].y);
    let across = (corners[3].x - corners[0].x, corners[3].y - corners[0].y);
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let u = (f64::from(x) + 0.5) / f64::from(width);
            let v = (f64::from(y) + 0.5) / f64::from(height);
            let sx = corners[0].x + u * along.0 + v * across.0;
            let sy = corners[0].y + u * along.1 + v * across.1;
            let ix = sx.floor() as i64;
            let iy = sy.floor() as i64;
            if let Some(pixel) = sample(frame, ix, iy) {
                let dest = (y as usize * width as usize + x as usize) * 4;
                rgba[dest..dest + 4].copy_from_slice(&pixel);
            }
        }
    }
    Ok(BookTile {
        width,
        height,
        rgba,
    })
}

/// Stitches stepped frames into square tiles. Overlap is the mean of the colours.
///
/// `pixel_scale` is 1 to keep the width handle's pixel length. A smaller factor
/// scales travel and overlap together.
pub fn stitch_frames(
    frames: &[BookTile],
    window: &CaptureWindow,
    pixel_scale: f64,
) -> Result<Vec<BookTile>, ScanError> {
    if frames.is_empty() {
        return Err(ScanError::Message("there is no frame to stitch".into()));
    }
    let indexed: Vec<(u32, &BookTile)> = frames
        .iter()
        .enumerate()
        .map(|(i, f)| (i as u32, f))
        .collect();
    stitch_indexed(&indexed, window, pixel_scale)
}

/// Same stitch, with the stepped frame index of each picture.
pub fn stitch_indexed(
    frames: &[(u32, &BookTile)],
    window: &CaptureWindow,
    pixel_scale: f64,
) -> Result<Vec<BookTile>, ScanError> {
    if frames.is_empty() {
        return Err(ScanError::Message("there is no frame to stitch".into()));
    }
    let scale = positive_scale(pixel_scale)?;
    let (slice_w, side) = slice_size(window, scale)?;
    let last = frames.iter().map(|(index, _)| *index).max().unwrap_or(0);
    let length = f64::from(last) * window.overlap_px() * scale + f64::from(slice_w);
    let tiles = (length / f64::from(side)).ceil().max(1.0) as u32;
    let mut warped = Vec::with_capacity(frames.len());
    for (index, frame) in frames {
        warped.push((*index, warp_frame(frame, window, scale)?));
    }
    let mut out = Vec::with_capacity(tiles as usize);
    for tile in 0..tiles {
        let x0 = f64::from(tile) * f64::from(side);
        out.push(average_span(&warped, window, scale, x0, side, side)?);
    }
    Ok(out)
}

pub use advance::{measure_advance, median_advance, refine_advance};
pub use suggest::{suggest_window, SuggestedWindow};

/// Averages the frames that cover `[x0, x0 + width)` into one picture of that width.
pub fn stitch_span(
    frames: &[(u32, &BookTile)],
    window: &CaptureWindow,
    pixel_scale: f64,
    x0: f64,
    width: u32,
) -> Result<BookTile, ScanError> {
    let scale = positive_scale(pixel_scale)?;
    let (_, side) = slice_size(window, scale)?;
    let mut warped = Vec::with_capacity(frames.len());
    for (index, frame) in frames {
        warped.push((*index, warp_frame(frame, window, scale)?));
    }
    average_span(&warped, window, scale, x0, width, side)
}

/// Builds one span as frames arrive, so a preview can be shown before the last frame.
pub struct SpanBuilder {
    window: CaptureWindow,
    scale: f64,
    x0: f64,
    width: u32,
    height: u32,
    sum: Vec<[u32; 3]>,
    count: Vec<u32>,
}

impl SpanBuilder {
    pub fn new(
        window: &CaptureWindow,
        pixel_scale: f64,
        x0: f64,
        width: u32,
    ) -> Result<Self, ScanError> {
        let scale = positive_scale(pixel_scale)?;
        let (_, height) = slice_size(window, scale)?;
        if width == 0 || height == 0 {
            return Err(ScanError::Message("the preview span is empty".into()));
        }
        let pixels = width as usize * height as usize;
        Ok(Self {
            window: window.clone(),
            scale,
            x0,
            width,
            height,
            sum: vec![[0; 3]; pixels],
            count: vec![0; pixels],
        })
    }

    /// Warps `frame` and lays it on the span at the advance of `index`.
    pub fn push(&mut self, index: u32, frame: &BookTile) -> Result<(), ScanError> {
        let slice = warp_frame(frame, &self.window, self.scale)?;
        let origin = f64::from(index) * self.window.overlap_px() * self.scale;
        accumulate_slice(
            &mut self.sum,
            &mut self.count,
            self.width,
            self.height,
            self.x0,
            origin,
            &slice,
        );
        Ok(())
    }

    /// The average of the frames pushed so far. Uncovered pixels stay white.
    pub fn picture(&self) -> BookTile {
        paint_average(&self.sum, &self.count, self.width, self.height)
    }
}

fn average_span(
    warped: &[(u32, BookTile)],
    window: &CaptureWindow,
    scale: f64,
    x0: f64,
    width: u32,
    height: u32,
) -> Result<BookTile, ScanError> {
    if width == 0 || height == 0 {
        return Err(ScanError::Message("the preview span is empty".into()));
    }
    let pixels = width as usize * height as usize;
    let mut sum = vec![[0u32; 3]; pixels];
    let mut count = vec![0u32; pixels];
    let overlap = window.overlap_px() * scale;
    for (index, slice) in warped {
        let origin = f64::from(*index) * overlap;
        accumulate_slice(&mut sum, &mut count, width, height, x0, origin, slice);
    }
    Ok(paint_average(&sum, &count, width, height))
}

fn accumulate_slice(
    sum: &mut [[u32; 3]],
    count: &mut [u32],
    width: u32,
    height: u32,
    x0: f64,
    origin: f64,
    slice: &BookTile,
) {
    for y in 0..slice.height.min(height) {
        for x in 0..slice.width {
            let pos = (origin + f64::from(x) - x0).round();
            if !pos.is_finite() || pos < 0.0 || pos >= f64::from(width) {
                continue;
            }
            let column = pos as usize;
            let dest = y as usize * width as usize + column;
            let src = (y as usize * slice.width as usize + x as usize) * 4;
            if slice.rgba[src + 3] == 0 {
                continue;
            }
            sum[dest][0] += u32::from(slice.rgba[src]);
            sum[dest][1] += u32::from(slice.rgba[src + 1]);
            sum[dest][2] += u32::from(slice.rgba[src + 2]);
            count[dest] += 1;
        }
    }
}

fn paint_average(sum: &[[u32; 3]], count: &[u32], width: u32, height: u32) -> BookTile {
    let pixels = width as usize * height as usize;
    let mut rgba = vec![255u8; pixels * 4];
    for (index, hits) in count.iter().copied().enumerate() {
        if hits == 0 {
            continue;
        }
        let dest = index * 4;
        rgba[dest] = (sum[index][0] / hits) as u8;
        rgba[dest + 1] = (sum[index][1] / hits) as u8;
        rgba[dest + 2] = (sum[index][2] / hits) as u8;
        rgba[dest + 3] = 255;
    }
    BookTile {
        width,
        height,
        rgba,
    }
}

fn sample(frame: &BookTile, x: i64, y: i64) -> Option<[u8; 4]> {
    if x < 0 || y < 0 {
        return None;
    }
    let x = x as u32;
    let y = y as u32;
    if x >= frame.width || y >= frame.height {
        return None;
    }
    let index = (y as usize * frame.width as usize + x as usize) * 4;
    let pixel = &frame.rgba[index..index + 4];
    if pixel[3] == 0 {
        return None;
    }
    Some([pixel[0], pixel[1], pixel[2], pixel[3]])
}

/// Builds tiles as frames arrive, and releases a tile once later frames cannot touch it.
pub struct StripBuilder {
    window: CaptureWindow,
    scale: f64,
    side: u32,
    overlap: f64,
    frame_count: u32,
    next_tile: u32,
    tile_count: u32,
    active: Vec<TileCover>,
}

struct TileCover {
    index: u32,
    sum: Vec<[u32; 3]>,
    count: Vec<u32>,
}

impl StripBuilder {
    pub fn new(
        window: &CaptureWindow,
        pixel_scale: f64,
        frame_count: u32,
    ) -> Result<Self, ScanError> {
        if frame_count == 0 {
            return Err(ScanError::Message("there is no frame to stitch".into()));
        }
        let scale = positive_scale(pixel_scale)?;
        let (slice_w, side) = slice_size(window, scale)?;
        let length = f64::from(frame_count - 1) * window.overlap_px() * scale + f64::from(slice_w);
        let tile_count = (length / f64::from(side)).ceil().max(1.0) as u32;
        Ok(Self {
            window: window.clone(),
            scale,
            side,
            overlap: window.overlap_px() * scale,
            frame_count,
            next_tile: 0,
            tile_count,
            active: Vec::new(),
        })
    }

    pub fn tile_side(&self) -> u32 {
        self.side
    }

    pub fn tile_count(&self) -> u32 {
        self.tile_count
    }

    /// Adds stepped frame `index`. Returns tiles that will receive no further pixels.
    pub fn push(&mut self, index: u32, frame: &BookTile) -> Result<Vec<BookTile>, ScanError> {
        let warped = warp_frame(frame, &self.window, self.scale)?;
        let origin = f64::from(index) * self.overlap;
        for y in 0..warped.height.min(self.side) {
            for x in 0..warped.width {
                let pos = (origin + f64::from(x)).round();
                if !pos.is_finite() || pos < 0.0 {
                    continue;
                }
                let pos = pos as u64;
                let tile = (pos / u64::from(self.side)) as u32;
                let column = (pos % u64::from(self.side)) as usize;
                if tile >= self.tile_count {
                    continue;
                }
                let src = (y as usize * warped.width as usize + x as usize) * 4;
                if warped.rgba[src + 3] == 0 {
                    continue;
                }
                let dest = y as usize * self.side as usize + column;
                let cover = self.cover(tile);
                cover.sum[dest][0] += u32::from(warped.rgba[src]);
                cover.sum[dest][1] += u32::from(warped.rgba[src + 1]);
                cover.sum[dest][2] += u32::from(warped.rgba[src + 2]);
                cover.count[dest] += 1;
            }
        }
        Ok(self.take_finished(index))
    }

    pub fn finish(&mut self) -> Result<Vec<BookTile>, ScanError> {
        if self.frame_count == 0 {
            return Ok(Vec::new());
        }
        self.push_gap(self.frame_count - 1, true)
    }

    fn take_finished(&mut self, index: u32) -> Vec<BookTile> {
        self.push_gap(index, index + 1 >= self.frame_count)
            .unwrap_or_default()
    }

    fn push_gap(&mut self, index: u32, last: bool) -> Result<Vec<BookTile>, ScanError> {
        let next_start = if last {
            f64::INFINITY
        } else {
            f64::from(index + 1) * self.overlap
        };
        let mut done = Vec::new();
        while self.next_tile < self.tile_count {
            let end = f64::from(self.next_tile + 1) * f64::from(self.side);
            if !last && next_start + 1e-3 < end {
                break;
            }
            done.push(self.finish_tile(self.next_tile));
            self.next_tile += 1;
        }
        Ok(done)
    }

    fn cover(&mut self, index: u32) -> &mut TileCover {
        if let Some(pos) = self.active.iter().position(|cover| cover.index == index) {
            return &mut self.active[pos];
        }
        let pixels = self.side as usize * self.side as usize;
        self.active.push(TileCover {
            index,
            sum: vec![[0; 3]; pixels],
            count: vec![0; pixels],
        });
        self.active
            .last_mut()
            .expect("tile cover was just inserted")
    }

    fn finish_tile(&mut self, index: u32) -> BookTile {
        let pixels = self.side as usize * self.side as usize;
        let mut rgba = vec![255u8; pixels * 4];
        if let Some(pos) = self.active.iter().position(|cover| cover.index == index) {
            let cover = self.active.remove(pos);
            for (pixel, hits) in cover.count.iter().copied().enumerate() {
                if hits == 0 {
                    continue;
                }
                let dest = pixel * 4;
                rgba[dest] = (cover.sum[pixel][0] / hits) as u8;
                rgba[dest + 1] = (cover.sum[pixel][1] / hits) as u8;
                rgba[dest + 2] = (cover.sum[pixel][2] / hits) as u8;
            }
        }
        BookTile {
            width: self.side,
            height: self.side,
            rgba,
        }
    }
}

fn positive_scale(pixel_scale: f64) -> Result<f64, ScanError> {
    if pixel_scale.is_finite() && pixel_scale > 0.0 {
        Ok(pixel_scale)
    } else {
        Err(ScanError::Message(
            "the pixel scale must be positive".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_formats::{bookimage_tile_count, read_bookimage_tile, write_bookimage};
    use aprint_kernel::SourcePx;

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> BookTile {
        BookTile {
            width,
            height,
            rgba: rgba.repeat((width * height) as usize),
        }
    }

    fn window() -> CaptureWindow {
        CaptureWindow::try_new(
            SourcePx { x: 0.0, y: 0.0 },
            SourcePx { x: 10.0, y: 0.0 },
            SourcePx { x: 0.0, y: 10.0 },
            10.0,
            1,
        )
        .unwrap()
    }

    fn channel(tile: &BookTile, x: u32, y: u32) -> [u8; 3] {
        let index = (y as usize * tile.width as usize + x as usize) * 4;
        [tile.rgba[index], tile.rgba[index + 1], tile.rgba[index + 2]]
    }

    #[test]
    fn three_tiles_round_trip_the_middle_colour() {
        let frames = [
            solid(12, 12, [220, 10, 10, 255]),
            solid(12, 12, [10, 220, 10, 255]),
            solid(12, 12, [10, 10, 220, 255]),
        ];
        let tiles = stitch_frames(&frames, &window(), 1.0).unwrap();
        assert_eq!(tiles.len(), 3);
        assert_eq!(tiles[1].width, 10);
        assert_eq!(tiles[1].height, 10);
        let green = channel(&tiles[1], 5, 5);
        assert!(green[1] > 180, "{green:?}");
        assert!(green[0] < 40, "{green:?}");

        let mut builder = StripBuilder::new(&window(), 1.0, frames.len() as u32).unwrap();
        let mut built = Vec::new();
        for (index, frame) in frames.iter().enumerate() {
            built.extend(builder.push(index as u32, frame).unwrap());
        }
        built.extend(builder.finish().unwrap());
        assert_eq!(built.len(), 3);
        let built_green = channel(&built[1], 5, 5);
        assert!(built_green[1] > 180, "{built_green:?}");

        let path = std::env::temp_dir().join(format!(
            "aprint-scan-{}-strip.bookimage",
            std::process::id()
        ));
        write_bookimage(&path, &tiles).unwrap();
        assert_eq!(bookimage_tile_count(&path).unwrap(), 3);
        let read = read_bookimage_tile(&path, 1).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(read.width, 10);
        let stored = channel(&read, 5, 5);
        assert!(stored[1] > 150, "{stored:?}");
        assert!(stored[0] < 80, "{stored:?}");
    }

    #[test]
    fn overlap_averages_the_two_colours() {
        let frames = [
            solid(12, 12, [200, 0, 0, 255]),
            solid(12, 12, [0, 0, 200, 255]),
        ];
        let mut capture = window();
        capture.set_overlap_px(5.0).unwrap();
        let tiles = stitch_frames(&frames, &capture, 1.0).unwrap();
        let mixed = channel(&tiles[0], 7, 5);
        assert!(mixed[0] > 60 && mixed[2] > 60, "{mixed:?}");
    }

    #[test]
    fn measure_advance_finds_the_shift_between_two_crops() {
        let mut earlier = BookTile {
            width: 40,
            height: 16,
            rgba: vec![0; 40 * 16 * 4],
        };
        let mut later = earlier.clone();
        for y in 0..16u32 {
            for x in 0..40u32 {
                let paint = |tile: &mut BookTile, x: u32, value: u8| {
                    let i = (y as usize * 40 + x as usize) * 4;
                    tile.rgba[i] = value;
                    tile.rgba[i + 1] = value;
                    tile.rgba[i + 2] = value;
                    tile.rgba[i + 3] = 255;
                };
                let tone = |at: u32| ((at * 37 + y * 13) % 200 + 20) as u8;
                paint(&mut earlier, x, tone(x));
                paint(&mut later, x, tone(x + 9));
            }
        }
        let window = CaptureWindow::try_new(
            SourcePx { x: 0.0, y: 0.0 },
            SourcePx { x: 40.0, y: 0.0 },
            SourcePx { x: 0.0, y: 16.0 },
            9.0,
            1,
        )
        .unwrap();
        let advance = measure_advance(&earlier, &later, &window).unwrap();
        assert!((advance - 9.0).abs() < 1.5, "{advance}");
    }

    #[test]
    fn a_span_builder_matches_the_stitch_as_frames_arrive() {
        let frames = [
            solid(12, 12, [200, 0, 0, 255]),
            solid(12, 12, [0, 0, 200, 255]),
        ];
        let mut capture = window();
        capture.set_overlap_px(5.0).unwrap();
        let width = 20;
        let mut builder = SpanBuilder::new(&capture, 1.0, 0.0, width).unwrap();
        builder.push(0, &frames[0]).unwrap();
        let first = builder.picture();
        assert_eq!(channel(&first, 2, 5), [200, 0, 0]);
        assert_eq!(channel(&first, 16, 5), [255, 255, 255]);
        builder.push(1, &frames[1]).unwrap();
        let refs = [(0, &frames[0]), (1, &frames[1])];
        let full = stitch_span(&refs, &capture, 1.0, 0.0, width).unwrap();
        assert_eq!(builder.picture().rgba, full.rgba);
        let mixed = channel(&builder.picture(), 7, 5);
        assert!(mixed[0] > 60 && mixed[2] > 60, "{mixed:?}");
    }

    #[test]
    fn mapping_round_trip_keeps_the_flip() {
        let capture = window();
        let mapping = CaptureMapping {
            window: capture,
            video: PathBuf::from("/films/carton.mp4"),
            instrument: "49 Limonaire".into(),
        };
        let path =
            std::env::temp_dir().join(format!("aprint-scan-{}-window.capture", std::process::id()));
        write_mapping(&path, &mapping).unwrap();
        let read = read_mapping(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(read, mapping);
        assert_eq!(
            mapping_path(Path::new("/films/carton.bookimage")),
            PathBuf::from("/films/carton.bookimage.capture")
        );
    }
}
