//! Strip geometry, edge marks, training samples, and the column reader.
//!
//! The book canvas and the recognition tools share these types. A hole from the
//! reader is the same [`Hole`] the editor already draws, hit-tests, and undoes.
//! This module stores no pixels and opens no files.

use std::ops::Range;

use thiserror::Error;

use crate::book::{Book, BookError, Hole, HoleId};
use crate::command::Edit;
use crate::scale::Scale;
use crate::units::{Mm, TimeUs, TrackIndex};

/// Why a strip description was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImageryError {
    #[error("tile side must be positive")]
    EmptyTile,
    #[error("strip has no tiles")]
    EmptyStrip,
    #[error("travel handle has no length")]
    EmptyTravel,
    #[error("width handle has no length")]
    EmptyWidth,
    #[error("overlap must be a positive distance")]
    BadOverlap,
    #[error("frame step must be at least 1")]
    BadFrameStep,
    #[error("a handle is not a finite point")]
    BadHandle,
}

/// Which vertical band of a track is mapped onto the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    /// Half the perforation width each side of the axis. Training strokes use this.
    TrackWidth,
    /// Half the inter-track distance each side of the axis. The column reader uses this.
    Slot,
}

/// Square tiles along the strip. Tile `i` covers `[i · width, (i + 1) · width)` millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripGeometry {
    tile_px: u32,
    tile_count: u32,
}

impl StripGeometry {
    pub fn new(tile_px: u32, tile_count: u32) -> Result<Self, ImageryError> {
        if tile_px == 0 {
            return Err(ImageryError::EmptyTile);
        }
        if tile_count == 0 {
            return Err(ImageryError::EmptyStrip);
        }
        Ok(Self {
            tile_px,
            tile_count,
        })
    }

    pub fn tile_px(&self) -> u32 {
        self.tile_px
    }

    pub fn tile_count(&self) -> u32 {
        self.tile_count
    }

    /// `scale width / tile side`. One pixel along the strip, in millimetres.
    pub fn mm_per_px(&self, scale: &Scale) -> f64 {
        scale.width().0 / f64::from(self.tile_px)
    }

    /// Length of the whole strip. Each tile is one scale-width long.
    pub fn length_mm(&self, scale: &Scale) -> Mm {
        Mm(scale.width().0 * f64::from(self.tile_count))
    }

    /// Microseconds of one pixel, truncated the same way as [`Scale::mm_to_time`].
    pub fn us_per_px(&self, scale: &Scale) -> f64 {
        scale.mm_to_time(Mm(self.mm_per_px(scale))).0 as f64
    }

    /// Tiles that intersect `[origin, origin + span)`, clamped to the strip.
    pub fn tiles_covering(&self, origin: Mm, span: Mm, scale: &Scale) -> Range<u32> {
        let tile_mm = scale.width().0;
        if !(tile_mm.is_finite() && tile_mm > 0.0) || !origin.0.is_finite() || !span.0.is_finite() {
            return 0..0;
        }
        let end_mm = origin.0 + span.0.max(0.0);
        let start = (origin.0 / tile_mm).floor().max(0.0);
        let end = (end_mm / tile_mm).ceil().max(0.0);
        let start = (start as u32).min(self.tile_count);
        let end = (end as u32).min(self.tile_count);
        start..end.max(start)
    }

    /// Millimetre where tile `index` starts. `None` when `index` is past the strip.
    pub fn tile_origin_mm(&self, index: u32, scale: &Scale) -> Option<Mm> {
        if index >= self.tile_count {
            None
        } else {
            Some(Mm(scale.width().0 * f64::from(index)))
        }
    }

    pub fn x_px_to_mm(&self, x_px: f64, scale: &Scale) -> Mm {
        Mm(x_px * self.mm_per_px(scale))
    }

    pub fn mm_to_x_px(&self, mm: Mm, scale: &Scale) -> f64 {
        let per = self.mm_per_px(scale);
        if per == 0.0 {
            0.0
        } else {
            mm.0 / per
        }
    }
}

/// Fraction of the strip width occupied by one track, from the top of the picture.
///
/// Inverted view flips the fraction. The pair is ordered so the first value is the smaller.
pub fn track_band_percent(scale: &Scale, track: TrackIndex, kind: BandKind) -> Option<(f64, f64)> {
    if track.0 as usize >= scale.tracks().len() {
        return None;
    }
    let width = scale.width().0;
    if !(width.is_finite() && width > 0.0) {
        return None;
    }
    let axis = scale.track_axis(track).0;
    let half = match kind {
        BandKind::TrackWidth => scale.track_width().0 / 2.0,
        BandKind::Slot => scale.intertrack().0 / 2.0,
    };
    let mut start = (axis - half) / width;
    let mut end = (axis + half) / width;
    if scale.preferred_viewed_inverted() {
        start = 1.0 - start;
        end = 1.0 - end;
    }
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    Some((start, end))
}

/// Inclusive pixel rows of a band inside an image of `height_px`. Rows outside the image are dropped.
pub fn band_rows(
    start_percent: f64,
    end_percent: f64,
    height_px: u32,
) -> Option<RangeInclusiveU32> {
    if height_px == 0 || !start_percent.is_finite() || !end_percent.is_finite() {
        return None;
    }
    let height = i64::from(height_px);
    let y0 = (start_percent * height as f64) as i64;
    let y1 = (end_percent * height as f64) as i64;
    let y0 = y0.max(0);
    let y1 = y1.min(height - 1);
    if y1 < y0 {
        None
    } else {
        Some(RangeInclusiveU32 {
            start: y0 as u32,
            end: y1 as u32,
        })
    }
}

/// Inclusive range. The column reader averages every row in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeInclusiveU32 {
    pub start: u32,
    pub end: u32,
}

impl RangeInclusiveU32 {
    pub fn contains(self, row: u32) -> bool {
        row >= self.start && row <= self.end
    }
}

/// One point on a carton edge, in strip millimetres. `along` is time, `across` is the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgePoint {
    pub along: Mm,
    pub across: Mm,
}

/// The two long edges of a carton, used to straighten a picture onto the strip.
#[derive(Clone, Debug, PartialEq)]
pub struct StripEdges {
    top: Vec<EdgePoint>,
    bottom: Vec<EdgePoint>,
    reverse_reference: bool,
}

impl StripEdges {
    pub fn new(
        mut top: Vec<EdgePoint>,
        mut bottom: Vec<EdgePoint>,
        reverse_reference: bool,
    ) -> Self {
        sort_edge(&mut top);
        sort_edge(&mut bottom);
        Self {
            top,
            bottom,
            reverse_reference,
        }
    }

    pub fn reverse_reference(&self) -> bool {
        self.reverse_reference
    }

    pub fn top(&self) -> &[EdgePoint] {
        &self.top
    }

    pub fn bottom(&self) -> &[EdgePoint] {
        &self.bottom
    }

    /// Across-position of both edges at `along`. `None` when either edge has fewer than two points there.
    pub fn across_at(&self, along: Mm) -> Option<(Mm, Mm)> {
        Some((
            interpolate(&self.top, along)?,
            interpolate(&self.bottom, along)?,
        ))
    }
}

fn sort_edge(points: &mut [EdgePoint]) {
    points.sort_by(|a, b| a.along.0.total_cmp(&b.along.0));
}

fn interpolate(points: &[EdgePoint], along: Mm) -> Option<Mm> {
    if points.len() < 2 || !along.0.is_finite() {
        return None;
    }
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if along.0 >= a.along.0 && along.0 <= b.along.0 {
            let dx = b.along.0 - a.along.0;
            if dx == 0.0 {
                return Some(a.across);
            }
            let t = (along.0 - a.along.0) / dx;
            return Some(Mm(a.across.0 + t * (b.across.0 - a.across.0)));
        }
    }
    None
}

/// A training mark in the same millimetre space as a book hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sample {
    /// A stroke along one track. The editor draws and hit-tests this as a hole.
    Stroke(Hole),
    /// A rectangle in millimetres. `along` and `across` are the top-left corner.
    Rect {
        along: Mm,
        across: Mm,
        along_len: Mm,
        across_len: Mm,
    },
}

/// Paper samples and hole samples. The learned method needs one of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleSet {
    paper: Vec<Sample>,
    holes: Vec<Sample>,
}

impl SampleSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_paper(&mut self, sample: Sample) {
        self.paper.push(sample);
    }

    pub fn push_hole(&mut self, sample: Sample) {
        self.holes.push(sample);
    }

    pub fn paper(&self) -> &[Sample] {
        &self.paper
    }

    pub fn holes(&self) -> &[Sample] {
        &self.holes
    }

    pub fn clear(&mut self) {
        self.paper.clear();
        self.holes.clear();
    }

    /// True when both classes have at least one sample.
    pub fn can_train(&self) -> bool {
        !self.paper.is_empty() && !self.holes.is_empty()
    }

    /// Sum of stroke lengths in millimetres. Rectangles are not included.
    pub fn stroke_length_mm(&self, scale: &Scale, holes: bool) -> Mm {
        let samples = if holes { &self.holes } else { &self.paper };
        let total = samples
            .iter()
            .map(|sample| match sample {
                Sample::Stroke(hole) => scale.time_to_mm(hole.length).0,
                Sample::Rect { .. } => 0.0,
            })
            .sum();
        Mm(total)
    }

    /// Strokes of one class, in insertion order. The canvas paints these with the hole rectangle.
    pub fn strokes(&self, holes: bool) -> impl Iterator<Item = Hole> + '_ {
        let samples = if holes { &self.holes } else { &self.paper };
        samples.iter().filter_map(|sample| match sample {
            Sample::Stroke(hole) => Some(*hole),
            Sample::Rect { .. } => None,
        })
    }
}

/// Reads one column at a time and emits a hole when a track turns off.
///
/// State is kept across tiles, so a hole that crosses a tile boundary stays one hole.
/// Call [`ColumnReader::finish`] at the end of the strip, not at the end of a tile.
#[derive(Clone, Debug)]
pub struct ColumnReader {
    open_px: Vec<Option<i64>>,
    us_per_px: f64,
}

impl ColumnReader {
    pub fn new(track_count: usize, us_per_px: f64) -> Self {
        Self {
            open_px: vec![None; track_count],
            us_per_px,
        }
    }

    /// `means` is one grey average per track, in track order. A value above `decision` is a hole.
    ///
    /// `x_px` is the absolute column along the strip. Closing a run uses this column as the
    /// first paper column, so the hole ends on the previous column.
    pub fn push(&mut self, x_px: i64, means: &[f64], decision: f64) -> Vec<Hole> {
        let mut closed = Vec::new();
        for (track, open) in self.open_px.iter_mut().enumerate() {
            let on = means.get(track).copied().unwrap_or(0.0) > decision;
            match (*open, on) {
                (Some(start), false) => {
                    closed.push(hole_from_px(track, start, x_px, self.us_per_px));
                    *open = None;
                }
                (None, true) => *open = Some(x_px),
                _ => {}
            }
        }
        closed
    }

    /// Closes every track that is still open. `end_px` is the first column past the strip.
    pub fn finish(&mut self, end_px: i64) -> Vec<Hole> {
        let mut closed = Vec::new();
        for (track, open) in self.open_px.iter_mut().enumerate() {
            if let Some(start) = open.take() {
                closed.push(hole_from_px(track, start, end_px, self.us_per_px));
            }
        }
        closed
    }
}

fn hole_from_px(track: usize, start_px: i64, end_px: i64, us_per_px: f64) -> Hole {
    let start = (start_px as f64 * us_per_px) as i64;
    let length = ((end_px - start_px) as f64 * us_per_px) as i64;
    let track = u16::try_from(track).unwrap_or(u16::MAX);
    Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length))
}

/// Holes whose length is at least `min` millimetres. Equal to the minimum is kept.
pub fn keep_long_enough(scale: &Scale, holes: &[Hole], min: Mm) -> Vec<Hole> {
    holes
        .iter()
        .copied()
        .filter(|hole| scale.time_to_mm(hole.length).0 >= min.0)
        .collect()
}

/// One undo step that removes every current hole and adds `kept`. Events are not in the edit.
pub fn replace_all_holes(book: &Book, kept: &[Hole]) -> Result<Edit, BookError> {
    for hole in kept {
        book.ensure_track(hole.track)?;
    }
    let removed = book.holes();
    let mut next = removed
        .iter()
        .map(|(id, _)| id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let added = kept
        .iter()
        .map(|hole| {
            let id = HoleId(next);
            next = next.saturating_add(1);
            (id, *hole)
        })
        .collect();
    Ok(Edit::Batch {
        edits: vec![
            Edit::RemoveHoles { holes: removed },
            Edit::AddHoles { holes: added },
        ],
    })
}

/// One point on a source frame, in pixels. `y` grows downward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourcePx {
    pub x: f64,
    pub y: f64,
}

/// Overlap the old scanner spinner started from, in source pixels.
pub const DEFAULT_OVERLAP_PX: f64 = 52.0;

/// Frames kept from a film: sample 0, then every step-th sample.
pub const DEFAULT_FRAME_STEP: u32 = 5;

/// The capture window on one video frame.
///
/// The handles are source pixels. This type stores no pixels and opens no files.
/// The drawn window is the rectangle perpendicular to travel, with the width
/// handle's length as its height. Which side of travel that handle sits on
/// is the flip.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureWindow {
    origin: SourcePx,
    travel: SourcePx,
    width: SourcePx,
    overlap_px: f64,
    frame_step: u32,
}

impl CaptureWindow {
    pub fn try_new(
        origin: SourcePx,
        travel: SourcePx,
        width: SourcePx,
        overlap_px: f64,
        frame_step: u32,
    ) -> Result<Self, ImageryError> {
        let window = Self {
            origin,
            travel,
            width,
            overlap_px,
            frame_step,
        };
        window.check()?;
        Ok(window)
    }

    pub fn origin(&self) -> SourcePx {
        self.origin
    }

    pub fn travel(&self) -> SourcePx {
        self.travel
    }

    pub fn width(&self) -> SourcePx {
        self.width
    }

    pub fn overlap_px(&self) -> f64 {
        self.overlap_px
    }

    pub fn frame_step(&self) -> u32 {
        self.frame_step
    }

    pub fn set_handles(
        &mut self,
        origin: SourcePx,
        travel: SourcePx,
        width: SourcePx,
    ) -> Result<(), ImageryError> {
        *self = Self::try_new(origin, travel, width, self.overlap_px, self.frame_step)?;
        Ok(())
    }

    pub fn set_overlap_px(&mut self, overlap_px: f64) -> Result<(), ImageryError> {
        *self = Self::try_new(
            self.origin,
            self.travel,
            self.width,
            overlap_px,
            self.frame_step,
        )?;
        Ok(())
    }

    pub fn set_frame_step(&mut self, frame_step: u32) -> Result<(), ImageryError> {
        *self = Self::try_new(
            self.origin,
            self.travel,
            self.width,
            self.overlap_px,
            frame_step,
        )?;
        Ok(())
    }

    /// Length of the travel handle, in source pixels.
    pub fn travel_len(&self) -> f64 {
        length(self.travel_vec())
    }

    /// Length of the width handle, in source pixels.
    pub fn width_len(&self) -> f64 {
        length(self.width_vec())
    }

    /// Tile side. The width length, rounded to a whole pixel, at least 1.
    pub fn tile_side(&self) -> Result<u32, ImageryError> {
        let rounded = self.width_len().round();
        if !rounded.is_finite() || rounded < 1.0 {
            return Err(ImageryError::EmptyWidth);
        }
        u32::try_from(rounded as i64).map_err(|_| ImageryError::EmptyWidth)
    }

    /// True when the width handle sits on the side that turns the strip over.
    pub fn flipped(&self) -> bool {
        cross(self.width_vec(), self.travel_vec()) < 0.0
    }

    /// Moves the width handle to the other side of the travel vector.
    pub fn mirror_width(&mut self) {
        let along = self.travel_vec();
        let n = length(along);
        if n == 0.0 {
            return;
        }
        let unit = (along.0 / n, along.1 / n);
        let w = self.width_vec();
        let dot = w.0 * unit.0 + w.1 * unit.1;
        let proj = (dot * unit.0, dot * unit.1);
        let perp = (w.0 - proj.0, w.1 - proj.1);
        self.width = SourcePx {
            x: self.origin.x + proj.0 - perp.0,
            y: self.origin.y + proj.1 - perp.1,
        };
    }

    /// Corners of the capture rectangle, starting at the origin and walking
    /// along travel, then across the carton.
    pub fn rectangle(&self) -> [SourcePx; 4] {
        let along = self.travel_vec();
        let distance = self.width_vec();
        let positive = cross(distance, along) > 0.0;
        let mut across = (along.1, -along.0);
        let n = length(across);
        let height = length(distance);
        if n > 0.0 {
            across = (across.0 / n * height, across.1 / n * height);
        }
        if !positive {
            across = (-across.0, -across.1);
        }
        let o = self.origin;
        [
            o,
            SourcePx {
                x: o.x + along.0,
                y: o.y + along.1,
            },
            SourcePx {
                x: o.x + along.0 + across.0,
                y: o.y + along.1 + across.1,
            },
            SourcePx {
                x: o.x + across.0,
                y: o.y + across.1,
            },
        ]
    }

    /// Overlap in millimetres. One pixel is `scale width / tile side`.
    pub fn overlap_mm(&self, scale: &Scale) -> Result<Mm, ImageryError> {
        let side = self.tile_side()?;
        let geometry = StripGeometry::new(side, 1)?;
        Ok(Mm(self.overlap_px * geometry.mm_per_px(scale)))
    }

    /// Millimetres of one pixel on the strip this window would write.
    pub fn mm_per_px(&self, scale: &Scale) -> Result<f64, ImageryError> {
        let side = self.tile_side()?;
        Ok(StripGeometry::new(side, 1)?.mm_per_px(scale))
    }

    /// Output length, in source pixels, when `frames` stepped samples are stitched.
    pub fn strip_length_px(&self, frames: u32) -> f64 {
        if frames == 0 {
            0.0
        } else {
            f64::from(frames - 1) * self.overlap_px + self.travel_len()
        }
    }

    /// How many stepped samples a container of `sample_count` frames yields.
    pub fn usable_frames(&self, sample_count: u32) -> u32 {
        if sample_count == 0 || self.frame_step == 0 {
            0
        } else {
            (sample_count - 1) / self.frame_step + 1
        }
    }

    fn travel_vec(&self) -> (f64, f64) {
        (self.travel.x - self.origin.x, self.travel.y - self.origin.y)
    }

    fn width_vec(&self) -> (f64, f64) {
        (self.width.x - self.origin.x, self.width.y - self.origin.y)
    }

    fn check(&self) -> Result<(), ImageryError> {
        if !finite_point(self.origin) || !finite_point(self.travel) || !finite_point(self.width) {
            return Err(ImageryError::BadHandle);
        }
        if !(self.overlap_px.is_finite() && self.overlap_px > 0.0) {
            return Err(ImageryError::BadOverlap);
        }
        if self.frame_step == 0 {
            return Err(ImageryError::BadFrameStep);
        }
        if self.travel_len() == 0.0 {
            return Err(ImageryError::EmptyTravel);
        }
        if self.width_len() == 0.0 {
            return Err(ImageryError::EmptyWidth);
        }
        Ok(())
    }
}

fn finite_point(point: SourcePx) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn cross(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn length(vector: (f64, f64)) -> f64 {
    vector.0.hypot(vector.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::{ScaleBuilder, TrackDef};
    use crate::units::TrackIndex;
    use crate::Event;

    fn scale(inverted: bool) -> Scale {
        ScaleBuilder::new("test")
            .width(Mm(200.0))
            .first_track_axis(Mm(20.0))
            .track_width(Mm(4.0))
            .intertrack(Mm(10.0))
            .speed_mm_s(100.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: None,
                },
                TrackDef::Note {
                    midi: 62,
                    pipe_stop_group: None,
                },
            ])
            .preferred_viewed_inverted(inverted)
            .build()
            .expect("scale")
    }

    #[test]
    fn tiles_follow_the_visible_span() {
        let geometry = StripGeometry::new(100, 4).unwrap();
        let scale = scale(false);
        assert!((geometry.mm_per_px(&scale) - 2.0).abs() < 1e-9);
        assert_eq!(geometry.length_mm(&scale), Mm(800.0));
        assert_eq!(geometry.tiles_covering(Mm(150.0), Mm(300.0), &scale), 0..3);
        assert_eq!(geometry.tiles_covering(Mm(200.0), Mm(200.0), &scale), 1..2);
        assert_eq!(geometry.tile_origin_mm(2, &scale), Some(Mm(400.0)));
        assert_eq!(geometry.tile_origin_mm(4, &scale), None);
        assert!(geometry
            .tiles_covering(Mm(800.0), Mm(10.0), &scale)
            .is_empty());
    }

    #[test]
    fn inverted_view_flips_the_training_band() {
        let upright =
            track_band_percent(&scale(false), TrackIndex(0), BandKind::TrackWidth).unwrap();
        let flipped =
            track_band_percent(&scale(true), TrackIndex(0), BandKind::TrackWidth).unwrap();
        assert!((upright.0 - 0.09).abs() < 1e-9);
        assert!((upright.1 - 0.11).abs() < 1e-9);
        assert!((flipped.0 - (1.0 - 0.11)).abs() < 1e-9);
        assert!((flipped.1 - (1.0 - 0.09)).abs() < 1e-9);
        let rows = band_rows(upright.0, upright.1, 100).unwrap();
        assert_eq!(rows.start, 9);
        assert_eq!(rows.end, 11);
    }

    #[test]
    fn a_hole_that_crosses_a_tile_stays_one_hole() {
        let mut reader = ColumnReader::new(1, 1_000.0);
        assert!(reader.push(0, &[0.0], 50.0).is_empty());
        assert!(reader.push(1, &[200.0], 50.0).is_empty());
        assert!(reader.push(2, &[200.0], 50.0).is_empty());
        let closed = reader.push(3, &[0.0], 50.0);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].start, TimeUs(1_000));
        assert_eq!(closed[0].length, TimeUs(2_000));
        assert!(reader.finish(4).is_empty());
    }

    #[test]
    fn finish_closes_a_hole_still_open_at_the_end() {
        let mut reader = ColumnReader::new(1, 1_000.0);
        reader.push(5, &[255.0], 50.0);
        let closed = reader.finish(8);
        assert_eq!(closed[0].start, TimeUs(5_000));
        assert_eq!(closed[0].length, TimeUs(3_000));
    }

    #[test]
    fn minimum_length_and_replace_leave_events() {
        let scale = scale(false);
        let mut book = Book::new(scale.clone(), "carton");
        book.add_hole(Hole::new(TrackIndex(0), TimeUs(0), TimeUs(50_000)))
            .unwrap();
        let event = book.add_event(
            TimeUs(10),
            Event::Marker {
                name: "verse".into(),
            },
        );
        let short = Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000));
        let long = Hole::new(TrackIndex(1), TimeUs(0), TimeUs(100_000));
        let kept = keep_long_enough(&scale, &[short, long], Mm(3.0));
        assert_eq!(kept, vec![long]);
        let edit = replace_all_holes(&book, &kept).unwrap();
        edit.apply(&mut book).unwrap();
        assert_eq!(book.hole_count(), 1);
        assert_eq!(book.holes()[0].1, long);
        assert_eq!(book.events().len(), 1);
        assert_eq!(book.events()[0].0, event);
        edit.revert(&mut book).unwrap();
        assert_eq!(book.hole_count(), 1);
        assert_eq!(book.events().len(), 1);
    }

    #[test]
    fn edges_interpolate_and_samples_count_strokes() {
        let edges = StripEdges::new(
            vec![
                EdgePoint {
                    along: Mm(10.0),
                    across: Mm(0.0),
                },
                EdgePoint {
                    along: Mm(0.0),
                    across: Mm(2.0),
                },
            ],
            vec![
                EdgePoint {
                    along: Mm(0.0),
                    across: Mm(10.0),
                },
                EdgePoint {
                    along: Mm(10.0),
                    across: Mm(10.0),
                },
            ],
            false,
        );
        let (top, bottom) = edges.across_at(Mm(5.0)).unwrap();
        assert!((top.0 - 1.0).abs() < 1e-9);
        assert!((bottom.0 - 10.0).abs() < 1e-9);

        let scale = scale(false);
        let mut samples = SampleSet::new();
        assert!(!samples.can_train());
        samples.push_paper(Sample::Stroke(Hole::new(
            TrackIndex(0),
            TimeUs(0),
            TimeUs(1_000_000),
        )));
        samples.push_hole(Sample::Rect {
            along: Mm(0.0),
            across: Mm(0.0),
            along_len: Mm(4.0),
            across_len: Mm(2.0),
        });
        assert!(samples.can_train());
        assert_eq!(samples.stroke_length_mm(&scale, false), Mm(100.0));
        assert_eq!(samples.stroke_length_mm(&scale, true), Mm(0.0));
        assert_eq!(samples.strokes(false).count(), 1);
        assert_eq!(samples.strokes(true).count(), 0);
    }

    fn px(x: f64, y: f64) -> SourcePx {
        SourcePx { x, y }
    }

    fn window(width: SourcePx) -> CaptureWindow {
        CaptureWindow::try_new(px(0.0, 0.0), px(100.0, 0.0), width, 10.0, 5).unwrap()
    }

    #[test]
    fn rectangle_follows_travel_and_the_width_side() {
        let upright = window(px(0.0, 50.0));
        assert_eq!(
            upright.rectangle(),
            [px(0.0, 0.0), px(100.0, 0.0), px(100.0, 50.0), px(0.0, 50.0)]
        );
        assert!(upright.flipped());
        assert_eq!(upright.tile_side().unwrap(), 50);

        let other = window(px(0.0, -40.0));
        assert_eq!(other.rectangle()[3], px(0.0, -40.0));
        assert!(!other.flipped());
        assert_eq!(other.tile_side().unwrap(), 40);
    }

    #[test]
    fn width_off_the_perpendicular_still_sets_the_height() {
        let capture = window(px(3.0, 4.0));
        assert_eq!(capture.tile_side().unwrap(), 5);
        let corners = capture.rectangle();
        assert_eq!(corners[0], px(0.0, 0.0));
        assert_eq!(corners[1], px(100.0, 0.0));
        assert!((corners[3].y - 5.0).abs() < 1e-9);
        assert!(corners[3].x.abs() < 1e-9);
    }

    #[test]
    fn flip_mirrors_the_width_handle_across_travel() {
        let mut capture = window(px(0.0, 50.0));
        assert!(capture.flipped());
        capture.mirror_width();
        assert!(!capture.flipped());
        assert!((capture.width().y + 50.0).abs() < 1e-9);
        assert!(capture.width().x.abs() < 1e-9);
        capture.mirror_width();
        assert!(capture.flipped());
    }

    #[test]
    fn overlap_millimetres_use_the_scale_width() {
        let capture = window(px(0.0, 50.0));
        let scale = scale(false);
        assert!((capture.mm_per_px(&scale).unwrap() - 4.0).abs() < 1e-9);
        assert_eq!(capture.overlap_mm(&scale).unwrap(), Mm(40.0));
        let geometry = StripGeometry::new(capture.tile_side().unwrap(), 3).unwrap();
        assert!((geometry.mm_per_px(&scale) - capture.mm_per_px(&scale).unwrap()).abs() < 1e-12);
    }

    #[test]
    fn a_zero_travel_or_overlap_is_refused() {
        assert!(matches!(
            CaptureWindow::try_new(px(0.0, 0.0), px(0.0, 0.0), px(0.0, 10.0), 10.0, 1),
            Err(ImageryError::EmptyTravel)
        ));
        assert!(matches!(
            CaptureWindow::try_new(px(0.0, 0.0), px(10.0, 0.0), px(0.0, 10.0), 0.0, 1),
            Err(ImageryError::BadOverlap)
        ));
        assert!(matches!(
            CaptureWindow::try_new(px(0.0, 0.0), px(10.0, 0.0), px(0.0, 10.0), 10.0, 0),
            Err(ImageryError::BadFrameStep)
        ));
    }
}
