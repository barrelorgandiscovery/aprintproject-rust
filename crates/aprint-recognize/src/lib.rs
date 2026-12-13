//! Carton hole recognition for the standalone trainer.
//!
//! [`read_holes`] is the grey-threshold player used by the terminal.
//! [`HoleTrainer`] fits a pixel network by backpropagation on painted labels,
//! and [`read_mask`] turns that probability image into holes with the same
//! column reader. The fit stays in memory.

#![forbid(unsafe_code)]

mod bookedit;
mod catalog;
mod model;

pub use bookedit::{
    hole_at_pixel, read_scale_path, scales_in_folder, set_view_inverted, track_at_row, StoredScale,
};
pub use catalog::{carton_index, test_cartons, TestCarton};

pub use model::{
    fill_unmarked_tracks, hole_bounds, label_counts, paint_disk, paint_line, stamp_truth_holes,
    HoleModel, HoleTrainer, ModelChoice, TrainConfig, LABEL_HOLE, LABEL_NONE, LABEL_PAPER,
};

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use aprint_formats::{read_book, read_gamme, write_book};
use aprint_kernel::{
    band_rows, keep_long_enough, track_band_percent, BandKind, Book, ColumnReader, Hole, Mm, Scale,
    ScaleBuilder, StripGeometry, TimeUs, TrackDef, TrackIndex,
};

/// Knobs the player changes without reloading the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadParams {
    /// Grey cutoff, 0 to 255.
    pub threshold: f64,
    /// A slot is a hole while its average label is strictly above this, 0 to 255.
    pub decision: f64,
    /// Dark holes on light paper. Light holes invert that test.
    pub dark_holes: bool,
    /// Holes shorter than this are dropped. Equal to this length is kept.
    pub min_mm: f64,
}

impl Default for ReadParams {
    fn default() -> Self {
        Self {
            threshold: 127.0,
            decision: 50.0,
            dark_holes: true,
            min_mm: 3.0,
        }
    }
}

impl ReadParams {
    pub fn polarity_name(&self) -> &'static str {
        if self.dark_holes {
            "dark"
        } else {
            "light"
        }
    }
}

/// One grey strip, tiles already joined along the carton.
#[derive(Clone, Debug)]
pub struct StripImage {
    pub width: u32,
    pub height: u32,
    pub gray: Vec<u8>,
    pub tiles: usize,
    /// Width of each joined tile, in the same order as the picture.
    pub tile_widths: Vec<u32>,
}

/// Holes before and after the minimum-length filter.
#[derive(Clone, Debug)]
pub struct Recognition {
    pub found: Vec<Hole>,
    pub kept: Vec<Hole>,
}

/// Overlap of predicted holes with a truth book. A match needs the same track and IoU at least 0.5.
#[derive(Clone, Debug)]
pub struct Score {
    pub predicted: usize,
    pub truth: usize,
    pub matched: usize,
    pub precision: f64,
    pub recall: f64,
    pub f1: f64,
    pub median_abs_mm: Option<f64>,
}

pub fn load_strip(path: &Path, tile_limit: Option<usize>) -> Result<StripImage> {
    if path.is_dir() {
        return load_directory(path, tile_limit);
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".bookimage") {
        load_bookimage(path, tile_limit)
    } else {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let image = decode_gray(&bytes).with_context(|| format!("decoding {}", path.display()))?;
        Ok(image)
    }
}

pub fn load_scale(path: &Path, invert: bool) -> Result<Scale> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading scale {}", path.display()))?;
    let scale = read_gamme(&text).map_err(|err| anyhow!("{err}"))?;
    if !invert {
        return Ok(scale);
    }
    scale
        .to_builder()
        .preferred_viewed_inverted(true)
        .build()
        .map_err(|err| anyhow!("{err}"))
}

/// A scale spread evenly across `width_mm`, for a picture that has no `.gamme` yet.
pub fn uniform_scale(tracks: u16, width_mm: f64, speed_mm_s: f64, invert: bool) -> Result<Scale> {
    if tracks == 0 {
        bail!("track count must be at least 1");
    }
    let inter = width_mm / f64::from(tracks);
    let defs = (0..tracks)
        .map(|index| TrackDef::Note {
            midi: (60 + index).min(127) as u8,
            pipe_stop_group: None,
        })
        .collect();
    ScaleBuilder::new("player")
        .width(Mm(width_mm))
        .first_track_axis(Mm(inter / 2.0))
        .track_width(Mm((inter * 0.45).max(0.1)))
        .intertrack(Mm(inter))
        .speed_mm_s(speed_mm_s)
        .tracks(defs)
        .preferred_viewed_inverted(invert)
        .build()
        .map_err(|err| anyhow!("{err}"))
}

pub fn read_holes(strip: &StripImage, scale: &Scale, params: &ReadParams) -> Result<Recognition> {
    check_strip(strip)?;
    let bands = track_bands(scale, strip.height);
    Ok(read_columns(
        strip.width,
        scale,
        us_per_px(strip, scale),
        &bands,
        params.decision,
        params.min_mm,
        |x, y0, y1| slot_mean(strip, x, y0, y1, params),
    ))
}

/// Reads a 0–255 image where a high value is the hole class.
///
/// This is the output of [`HoleModel::probability_image`]. The slot average
/// uses the same decision level as the threshold reader.
pub fn read_mask(
    strip: &StripImage,
    scale: &Scale,
    mask: &[u8],
    decision: f64,
    min_mm: f64,
) -> Result<Recognition> {
    check_strip(strip)?;
    if mask.len() != strip.gray.len() {
        bail!("the probability image does not match the picture");
    }
    let bands = track_bands(scale, strip.height);
    let width = strip.width as usize;
    Ok(read_columns(
        strip.width,
        scale,
        us_per_px(strip, scale),
        &bands,
        decision,
        min_mm,
        |x, y0, y1| mask_mean(mask, width, x, y0, y1),
    ))
}

/// Turns the strip end for end. Column 0 becomes the last column of the file.
///
/// A carton scanned from the finish back to the start keeps its beginning on
/// the left after this. Doing it again restores the file order.
pub fn reverse_along_time(strip: &mut StripImage) {
    reverse_pixels(&mut strip.gray, strip.width);
    strip.tile_widths.reverse();
}

/// Reverses each row of a picture that shares the strip's width.
pub fn reverse_pixels(pixels: &mut [u8], width: u32) {
    let width = width as usize;
    if width == 0 || pixels.len() < width {
        return;
    }
    let rows = pixels.len() / width;
    for row in 0..rows {
        let start = row * width;
        pixels[start..start + width].reverse();
    }
}

/// The same paper after [`reverse_along_time`]. `span_us` is the time of the whole strip.
pub fn reflect_time(hole: Hole, span_us: i64) -> Hole {
    let end = hole.start.0.saturating_add(hole.length.0);
    let start = span_us.saturating_sub(end).max(0);
    let length = hole.length.0.min(span_us.saturating_sub(start)).max(0);
    Hole::new(hole.track, TimeUs(start), TimeUs(length))
}

/// Truth holes clipped to the time the loaded strip covers.
pub fn holes_on_strip(holes: &[Hole], us_per_px: f64, width_px: u32) -> Vec<Hole> {
    if !(us_per_px.is_finite() && us_per_px > 0.0) || width_px == 0 {
        return Vec::new();
    }
    let span_end = (f64::from(width_px) * us_per_px) as i64;
    let mut out = Vec::new();
    for hole in holes {
        let start = hole.start.0;
        let stop = start.saturating_add(hole.length.0);
        let left = start.max(0);
        let right = stop.min(span_end);
        if right <= left {
            continue;
        }
        out.push(Hole::new(hole.track, TimeUs(left), TimeUs(right - left)));
    }
    out
}

/// Contributions folder: `$APRINT_CONTRIBUTIONS`, otherwise `~/aprint_contributions` when that directory exists.
pub fn contributions_root() -> PathBuf {
    if let Some(path) = std::env::var_os("APRINT_CONTRIBUTIONS") {
        return PathBuf::from(path);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let folder = PathBuf::from(home).join("aprint_contributions");
        if folder.is_dir() {
            return folder;
        }
    }
    PathBuf::from("aprint_contributions")
}

/// Picture and truth book for a named preset. Paths under `root` are relative.
pub struct PresetPaths {
    pub root: PathBuf,
    pub image: PathBuf,
    pub truth: PathBuf,
}

/// `numerisations` and `2021-04_numerisations` open Les pantins.
pub fn preset_paths(name: &str) -> Result<PresetPaths> {
    match name {
        "numerisations" | "2021-04_numerisations" => Ok(PresetPaths {
            root: contributions_root(),
            image: PathBuf::from("plf/2021-04_numerisations/Les pantins/lespantins.bookimage"),
            truth: PathBuf::from("plf/2021-04_numerisations/Les pantins/lespantins.book"),
        }),
        other => bail!("unknown preset {other}. The set is numerisations."),
    }
}

/// Joins `path` onto `root` when `path` is relative and that file exists.
pub fn resolve_under(root: Option<&Path>, path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    if let Some(root) = root {
        let joined = root.join(path);
        if joined.exists() {
            return joined;
        }
    }
    path.to_path_buf()
}

pub fn score_holes(scale: &Scale, predicted: &[Hole], truth: &[Hole]) -> Score {
    let mut used = vec![false; predicted.len()];
    let mut matched = 0;
    let mut length_err = Vec::new();
    for truth_hole in truth {
        let mut best: Option<(usize, f64)> = None;
        for (index, hole) in predicted.iter().enumerate() {
            if used[index] || hole.track != truth_hole.track {
                continue;
            }
            let overlap = time_iou(*hole, *truth_hole);
            if overlap < 0.5 {
                continue;
            }
            if best.is_none_or(|(_, score)| overlap > score) {
                best = Some((index, overlap));
            }
        }
        if let Some((index, _)) = best {
            used[index] = true;
            matched += 1;
            let pred_mm = scale.time_to_mm(predicted[index].length).0;
            let truth_mm = scale.time_to_mm(truth_hole.length).0;
            length_err.push((pred_mm - truth_mm).abs());
        }
    }
    let precision = ratio(matched, predicted.len());
    let recall = ratio(matched, truth.len());
    let f1 = if precision + recall == 0.0 {
        0.0
    } else {
        2.0 * precision * recall / (precision + recall)
    };
    length_err.sort_by(|a, b| a.total_cmp(b));
    let median_abs_mm = median(&length_err);
    Score {
        predicted: predicted.len(),
        truth: truth.len(),
        matched,
        precision,
        recall,
        f1,
        median_abs_mm,
    }
}

pub fn load_book_file(path: &Path) -> Result<Book> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    read_book(&text).map_err(|err| anyhow!("{err}"))
}

pub fn load_truth(path: &Path) -> Result<Vec<Hole>> {
    Ok(load_book_file(path)?
        .holes()
        .into_iter()
        .map(|(_, hole)| hole)
        .collect())
}

pub fn save_book(path: &Path, scale: &Scale, title: &str, holes: &[Hole]) -> Result<()> {
    let mut book = Book::new(scale.clone(), title);
    for hole in holes {
        book.add_hole(*hole)?;
    }
    let xml = write_book(&book).map_err(|err| anyhow!("{err}"))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, xml).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn report(scale: &Scale, recognition: &Recognition, score: Option<&Score>) -> String {
    let lengths: Vec<f64> = recognition
        .kept
        .iter()
        .map(|hole| scale.time_to_mm(hole.length).0)
        .collect();
    let mut ordered = lengths.clone();
    ordered.sort_by(|a, b| a.total_cmp(b));
    let shortest = ordered.first().copied();
    let longest = ordered.last().copied();
    let median_mm = median(&ordered);
    let mut tracks = vec![0usize; scale.tracks().len()];
    for hole in &recognition.kept {
        if let Some(count) = tracks.get_mut(hole.track.0 as usize) {
            *count += 1;
        }
    }
    let used = tracks.iter().filter(|count| **count > 0).count();
    let mut text = format!(
        "{} holes, {} kept at ≥ the minimum, on {} of {} tracks",
        recognition.found.len(),
        recognition.kept.len(),
        used,
        scale.tracks().len()
    );
    if let (Some(short), Some(long), Some(mid)) = (shortest, longest, median_mm) {
        text.push_str(&format!(
            "\nlength mm  shortest {short:.2}  median {mid:.2}  longest {long:.2}"
        ));
    }
    if let Some(score) = score {
        let median = score
            .median_abs_mm
            .map(|mm| format!("{mm:.2} mm"))
            .unwrap_or_else(|| "—".into());
        text.push_str(&format!(
            "\nscore  matched {}/{} truth  precision {:.2}  recall {:.2}  f1 {:.2}  median |Δlength| {median}",
            score.matched, score.truth, score.precision, score.recall, score.f1
        ));
    }
    text
}

pub fn hole_lines(scale: &Scale, holes: &[Hole], limit: usize) -> String {
    let mut lines = Vec::new();
    for hole in holes.iter().take(limit) {
        let start = scale.time_to_mm(hole.start).0;
        let length = scale.time_to_mm(hole.length).0;
        lines.push(format!(
            "track {:>3}  start {start:>8.2} mm  length {length:>6.2} mm",
            hole.track.0 + 1
        ));
    }
    if holes.len() > limit {
        lines.push(format!("… {} more", holes.len() - limit));
    }
    if lines.is_empty() {
        lines.push("no holes".into());
    }
    lines.join("\n")
}

pub fn track_lines(scale: &Scale, holes: &[Hole]) -> String {
    let mut tracks = vec![0usize; scale.tracks().len()];
    for hole in holes {
        if let Some(count) = tracks.get_mut(hole.track.0 as usize) {
            *count += 1;
        }
    }
    tracks
        .iter()
        .enumerate()
        .map(|(index, count)| format!("track {:>3}  {count} holes", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Counts of kept holes across `buckets` equal slices of the strip.
pub fn density(holes: &[Hole], us_per_px: f64, width_px: u32, buckets: usize) -> Vec<usize> {
    let mut counts = vec![0usize; buckets.max(1)];
    if us_per_px <= 0.0 || width_px == 0 {
        return counts;
    }
    let buckets = counts.len();
    for hole in holes {
        let x = (hole.start.0 as f64 / us_per_px).floor();
        if !x.is_finite() || x < 0.0 {
            continue;
        }
        let index = ((x as u32).min(width_px - 1) as usize * buckets) / width_px as usize;
        counts[index.min(buckets - 1)] += 1;
    }
    counts
}

pub fn density_line(counts: &[usize]) -> String {
    let peak = counts.iter().copied().max().unwrap_or(0);
    if peak == 0 {
        return ".".repeat(counts.len());
    }
    counts
        .iter()
        .map(|count| {
            let step = (*count * 4) / peak;
            match step {
                0 if *count == 0 => '.',
                0 => '·',
                1 => '-',
                2 => '+',
                3 => '#',
                _ => '@',
            }
        })
        .collect()
}

fn check_strip(strip: &StripImage) -> Result<()> {
    if strip.width == 0 || strip.height == 0 {
        bail!("the picture is empty");
    }
    let pixels = (strip.width as usize)
        .checked_mul(strip.height as usize)
        .ok_or_else(|| anyhow!("picture is too large"))?;
    if strip.gray.len() != pixels {
        bail!(
            "grey buffer is {} bytes for a {} by {} picture",
            strip.gray.len(),
            strip.width,
            strip.height
        );
    }
    Ok(())
}

fn track_bands(scale: &Scale, height: u32) -> Vec<Option<(u32, u32)>> {
    (0..scale.tracks().len())
        .map(|index| {
            let track = TrackIndex(u16::try_from(index).unwrap_or(u16::MAX));
            let (start, end) = track_band_percent(scale, track, BandKind::Slot)?;
            let rows = band_rows(start, end, height)?;
            Some((rows.start, rows.end))
        })
        .collect()
}

fn read_columns(
    width: u32,
    scale: &Scale,
    us_per_px: f64,
    bands: &[Option<(u32, u32)>],
    decision: f64,
    min_mm: f64,
    mut mean_of: impl FnMut(u32, u32, u32) -> f64,
) -> Recognition {
    let mut means = vec![0.0; bands.len()];
    let mut reader = ColumnReader::new(bands.len(), us_per_px);
    let mut found = Vec::new();
    for x in 0..width {
        for (track, band) in bands.iter().enumerate() {
            means[track] = match band {
                Some((start, end)) => mean_of(x, *start, *end),
                None => 0.0,
            };
        }
        found.extend(reader.push(i64::from(x), &means, decision));
    }
    found.extend(reader.finish(i64::from(width)));
    let kept = keep_long_enough(scale, &found, Mm(min_mm));
    Recognition { found, kept }
}

fn mask_mean(mask: &[u8], width: usize, x: u32, y0: u32, y1: u32) -> f64 {
    let mut sum = 0.0;
    let mut count = 0.0;
    let x = x as usize;
    for y in y0..=y1 {
        sum += f64::from(mask[y as usize * width + x]);
        count += 1.0;
    }
    if count == 0.0 {
        0.0
    } else {
        sum / count
    }
}

fn slot_mean(strip: &StripImage, x: u32, y0: u32, y1: u32, params: &ReadParams) -> f64 {
    let mut sum = 0.0;
    let mut count = 0.0;
    let width = strip.width as usize;
    let x = x as usize;
    for y in y0..=y1 {
        let luma = f64::from(strip.gray[y as usize * width + x]);
        let hole = if params.dark_holes {
            luma < params.threshold
        } else {
            luma >= params.threshold
        };
        if hole {
            sum += 255.0;
        }
        count += 1.0;
    }
    if count == 0.0 {
        0.0
    } else {
        sum / count
    }
}

fn time_iou(a: Hole, b: Hole) -> f64 {
    let a0 = a.start.0;
    let a1 = a0.saturating_add(a.length.0);
    let b0 = b.start.0;
    let b1 = b0.saturating_add(b.length.0);
    let left = a0.max(b0);
    let right = a1.min(b1);
    let overlap = if right >= left {
        (right - left) as f64
    } else {
        0.0
    };
    let union = (a1.max(b1) - a0.min(b0)) as f64;
    if union <= 0.0 {
        0.0
    } else {
        overlap / union
    }
}

fn ratio(hit: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        hit as f64 / total as f64
    }
}

fn median(sorted: &[f64]) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        Some(sorted[mid])
    } else {
        Some((sorted[mid - 1] + sorted[mid]) / 2.0)
    }
}

fn load_bookimage(path: &Path, tile_limit: Option<usize>) -> Result<StripImage> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not a zip book image", path.display()))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let name = archive
            .by_index(index)
            .with_context(|| format!("reading zip entry {index}"))?
            .name()
            .to_string();
        if let Some(tile) = tile_index(&name) {
            names.push((tile, name));
        }
    }
    names.sort_by_key(|(tile, _)| *tile);
    if names.is_empty() {
        bail!("{} has no image_NNNN.jpg tiles", path.display());
    }
    if let Some(limit) = tile_limit {
        names.truncate(limit);
    }
    let mut tiles = Vec::with_capacity(names.len());
    for (_, name) in &names {
        let mut entry = archive
            .by_name(name)
            .with_context(|| format!("missing {name}"))?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        tiles.push(decode_gray(&bytes).with_context(|| format!("decoding {name}"))?);
    }
    join_tiles(tiles)
}

fn load_directory(path: &Path, tile_limit: Option<usize>) -> Result<StripImage> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(path).with_context(|| format!("reading {}", path.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if tile_index(&name).is_some() {
            names.push(entry.path());
        }
    }
    names.sort_by(|a, b| {
        let ia = tile_index(&a.file_name().unwrap_or_default().to_string_lossy());
        let ib = tile_index(&b.file_name().unwrap_or_default().to_string_lossy());
        ia.cmp(&ib)
    });
    if let Some(limit) = tile_limit {
        names.truncate(limit);
    }
    if names.is_empty() {
        bail!("{} has no numbered image tiles", path.display());
    }
    let mut tiles = Vec::with_capacity(names.len());
    for path in &names {
        let bytes = std::fs::read(path)?;
        tiles.push(decode_gray(&bytes).with_context(|| format!("decoding {}", path.display()))?);
    }
    join_tiles(tiles)
}

fn join_tiles(tiles: Vec<StripImage>) -> Result<StripImage> {
    let height = tiles[0].height;
    if tiles
        .iter()
        .any(|tile| tile.height != height || tile.width == 0)
    {
        bail!("tiles must share one height");
    }
    let width: u32 = tiles.iter().map(|tile| tile.width).sum();
    let mut gray = vec![0u8; width as usize * height as usize];
    let mut origin = 0usize;
    for tile in &tiles {
        for y in 0..height as usize {
            let dest = y * width as usize + origin;
            let src = y * tile.width as usize;
            gray[dest..dest + tile.width as usize]
                .copy_from_slice(&tile.gray[src..src + tile.width as usize]);
        }
        origin += tile.width as usize;
    }
    let tile_widths = tiles.iter().map(|tile| tile.width).collect();
    Ok(StripImage {
        width,
        height,
        gray,
        tiles: tiles.len(),
        tile_widths,
    })
}

fn decode_gray(bytes: &[u8]) -> Result<StripImage> {
    let image = image::load_from_memory(bytes)?.to_luma8();
    let width = image.width();
    let height = image.height();
    Ok(StripImage {
        width,
        height,
        gray: image.into_raw(),
        tiles: 1,
        tile_widths: vec![width],
    })
}

fn tile_index(name: &str) -> Option<u32> {
    let file = Path::new(name).file_name()?.to_str()?;
    let lower = file.to_ascii_lowercase();
    if !(lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png")) {
        return None;
    }
    let stem = file.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(file);
    let digits = stem.strip_prefix("image_").unwrap_or(stem);
    if digits.chars().any(|ch| !ch.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

pub fn us_per_px(strip: &StripImage, scale: &Scale) -> f64 {
    StripGeometry::new(strip.height.max(1), 1)
        .map(|geometry| geometry.us_per_px(scale))
        .unwrap_or(0.0)
}

/// A hole start used by tests that build a truth list.
pub fn hole(track: u16, start: i64, length: i64) -> Hole {
    Hole::new(TrackIndex(track), TimeUs(start), TimeUs(length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    fn one_track() -> Scale {
        ScaleBuilder::new("player")
            .width(Mm(10.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(4.0))
            .intertrack(Mm(10.0))
            .speed_mm_s(100.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .unwrap()
    }

    fn strip_with_dark_run() -> StripImage {
        let width = 6u32;
        let height = 10u32;
        let mut gray = vec![255u8; (width * height) as usize];
        for x in 2..4 {
            for y in 0..height {
                gray[(y * width + x) as usize] = 0;
            }
        }
        StripImage {
            width,
            height,
            gray,
            tiles: 1,
            tile_widths: vec![width],
        }
    }

    #[test]
    fn dark_run_becomes_one_hole_and_the_minimum_can_drop_it() {
        let scale = one_track();
        let strip = strip_with_dark_run();
        let mut params = ReadParams {
            threshold: 128.0,
            decision: 50.0,
            dark_holes: true,
            min_mm: 0.0,
        };
        let found = read_holes(&strip, &scale, &params).unwrap();
        assert_eq!(found.kept.len(), 1);
        assert_eq!(found.kept[0].start, TimeUs(20_000));
        assert_eq!(found.kept[0].length, TimeUs(20_000));

        params.min_mm = 3.0;
        let dropped = read_holes(&strip, &scale, &params).unwrap();
        assert_eq!(dropped.found.len(), 1);
        assert!(dropped.kept.is_empty());
    }

    #[test]
    fn light_polarity_ignores_a_dark_run() {
        let scale = one_track();
        let strip = strip_with_dark_run();
        let params = ReadParams {
            dark_holes: false,
            min_mm: 0.0,
            ..ReadParams::default()
        };
        let found = read_holes(&strip, &scale, &params).unwrap();
        assert!(found.kept.iter().all(|hole| hole.start.0 != 20_000));
    }

    #[test]
    fn a_bright_mask_reads_the_same_run_as_a_dark_threshold() {
        let scale = one_track();
        let strip = strip_with_dark_run();
        let mut mask = vec![0u8; strip.gray.len()];
        for x in 2..4 {
            for y in 0..strip.height {
                mask[(y * strip.width + x) as usize] = 255;
            }
        }
        let found = read_mask(&strip, &scale, &mask, 50.0, 0.0).unwrap();
        assert_eq!(found.kept.len(), 1);
        assert_eq!(found.kept[0].start, TimeUs(20_000));
        assert_eq!(found.kept[0].length, TimeUs(20_000));
    }

    #[test]
    fn reverse_along_time_moves_the_start_to_the_other_end() {
        let scale = one_track();
        let mut strip = strip_with_dark_run();
        strip.gray[0] = 0;
        strip.gray[1] = 0;
        for y in 0..strip.height {
            strip.gray[(y * strip.width) as usize] = 0;
            strip.gray[(y * strip.width + 1) as usize] = 0;
            strip.gray[(y * strip.width + 2) as usize] = 255;
            strip.gray[(y * strip.width + 3) as usize] = 255;
        }
        strip.tile_widths = vec![2, 4];
        let params = ReadParams {
            threshold: 128.0,
            decision: 50.0,
            dark_holes: true,
            min_mm: 0.0,
        };
        let before = read_holes(&strip, &scale, &params).unwrap();
        assert_eq!(before.kept[0].start, TimeUs(0));

        reverse_along_time(&mut strip);
        assert_eq!(strip.tile_widths, vec![4, 2]);
        assert_eq!(strip.gray[0], 255);
        let after = read_holes(&strip, &scale, &params).unwrap();
        assert_eq!(after.kept.len(), 1);
        assert!(after.kept[0].start.0 > before.kept[0].start.0);

        let span = (f64::from(strip.width) * us_per_px(&strip, &scale)).round() as i64;
        let back = reflect_time(before.kept[0], span);
        assert_eq!(back.start, after.kept[0].start);
        assert_eq!(back.length, after.kept[0].length);

        reverse_along_time(&mut strip);
        assert_eq!(strip.tile_widths, vec![2, 4]);
        assert_eq!(strip.gray[0], 0);
    }

    #[test]
    fn holes_on_strip_clips_to_the_loaded_span() {
        let holes = vec![hole(0, 0, 1_000), hole(0, 5_000, 100)];
        let kept = holes_on_strip(&holes, 10.0, 100);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].length, TimeUs(1_000));
    }

    #[test]
    fn score_matches_an_overlapping_hole_on_the_same_track() {
        let scale = one_track();
        let predicted = vec![hole(0, 0, 100)];
        let truth = vec![hole(0, 10, 100), hole(1, 0, 100)];
        let score = score_holes(&scale, &predicted, &truth);
        assert_eq!(score.matched, 1);
        assert_eq!(score.truth, 2);
        assert!(score.recall < 1.0);
        assert!((score.precision - 1.0).abs() < 1e-9);
    }

    #[test]
    fn bookimage_joins_tiles_in_index_order() {
        let dir = std::env::temp_dir().join(format!("aprint-recognize-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("strip.bookimage");
        let bytes = jpeg_tile(2, 2, 10);
        let later = jpeg_tile(2, 2, 200);
        {
            let file = File::create(&path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("image_0001.jpg", options).unwrap();
            use std::io::Write;
            zip.write_all(&later).unwrap();
            zip.start_file("image_0000.jpg", options).unwrap();
            zip.write_all(&bytes).unwrap();
            zip.finish().unwrap();
        }
        let strip = load_strip(&path, None).unwrap();
        assert_eq!(strip.tiles, 2);
        assert_eq!(strip.width, 4);
        assert_eq!(strip.height, 2);
        assert!(strip.gray[0] < 40);
        assert!(strip.gray[2] > 150);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn jpeg_tile(width: u32, height: u32, luma: u8) -> Vec<u8> {
        let gray = vec![luma; (width * height) as usize];
        let mut bytes = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 100);
        encoder
            .write_image(&gray, width, height, image::ExtendedColorType::L8)
            .unwrap();
        bytes
    }
}
