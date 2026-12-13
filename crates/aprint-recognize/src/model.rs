//! Pixel networks trained by backpropagation on painted labels.
//!
//! [`HoleModel`] is the fitted network the reader uses: one probability image.
//! [`HoleTrainer`] is one fit of that network. [`ModelChoice`] picks which
//! window and which features. Weights and the forward pass are `f32`.
//! Inference writes a 0–255 image the column reader already understands:
//! bright means hole.

use anyhow::{bail, Result};
use aprint_kernel::{band_rows, track_band_percent, BandKind, Hole, Scale};

/// Unlabelled.
pub const LABEL_NONE: u8 = 0;
/// Paper class. Drawn red in the trainer.
pub const LABEL_PAPER: u8 = 1;
/// Hole class. Drawn green in the trainer.
pub const LABEL_HOLE: u8 = 2;

/// How many labelled pixels of each class one fit may use.
#[derive(Clone, Debug)]
pub struct TrainConfig {
    pub max_per_class: usize,
    pub seed: u64,
}

impl Default for TrainConfig {
    fn default() -> Self {
        Self {
            max_per_class: 2_000,
            seed: 1,
        }
    }
}

/// A fitted network. The reader asks it for a probability image and nothing else.
pub trait HoleModel {
    /// Hole probability at one pixel, from 0 to 1.
    fn probability_at(&self, gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> f64;

    /// One byte per pixel, 255 when the network is sure the pixel is a hole.
    fn probability_image(&self, gray: &[u8], width: u32, height: u32) -> Result<Vec<u8>>;
}

/// One fit. `step` is a single epoch. `finish` hands the reader its model.
pub trait HoleTrainer {
    fn initial_loss(&self) -> f64;
    fn hole_samples(&self) -> usize;
    fn paper_samples(&self) -> usize;
    fn step(&mut self, learning_rate: f64) -> f64;
    fn finish(self: Box<Self>) -> Box<dyn HoleModel>;
}

/// Which window, and which features of that window, the next fit uses.
///
/// [`ModelChoice::Contrast5`] is the default. A carton hole is wider than one
/// pixel and only slightly lighter than the paper, so the useful signal is the
/// change across a 5 by 5 window, not the paper's shade.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModelChoice {
    /// Centre, 3 by 3 mean, and the change across three pixels.
    Contrast3,
    /// The nine grey samples around the pixel.
    Patch3,
    /// Centre, inner mean, window mean, and the change across five pixels.
    #[default]
    Contrast5,
    /// The twenty-five grey samples around the pixel.
    Patch5,
}

impl ModelChoice {
    pub const ALL: [ModelChoice; 4] =
        [Self::Contrast5, Self::Contrast3, Self::Patch5, Self::Patch3];

    /// Builds a trainer for this choice. The labels need both classes.
    pub fn prepare(
        self,
        gray: &[u8],
        width: u32,
        height: u32,
        labels: &[u8],
        config: &TrainConfig,
    ) -> Result<Box<dyn HoleTrainer>> {
        match self {
            Self::Contrast3 => Ok(Box::new(Fit::<5, 8>::prepare(
                gray, width, height, labels, config, contrast3,
            )?)),
            Self::Patch3 => Ok(Box::new(Fit::<9, 8>::prepare(
                gray, width, height, labels, config, patch3,
            )?)),
            Self::Contrast5 => Ok(Box::new(Fit::<6, 8>::prepare(
                gray, width, height, labels, config, contrast5,
            )?)),
            Self::Patch5 => Ok(Box::new(Fit::<25, 16>::prepare(
                gray, width, height, labels, config, patch5,
            )?)),
        }
    }
}

struct Net<const F: usize, const H: usize> {
    w1: Vec<f32>,
    b1: [f32; H],
    w2: [f32; H],
    b2: f32,
    mean: [f32; F],
    inv_scale: [f32; F],
    extract: fn(&[u8], u32, u32, u32, u32) -> [f32; F],
}

impl<const F: usize, const H: usize> Net<F, H> {
    fn new(seed: u64, extract: fn(&[u8], u32, u32, u32, u32) -> [f32; F]) -> Self {
        let mut rng = SplitMix::new(seed);
        let scale = (2.0 / F as f32).sqrt();
        let mut w1 = vec![0.0; H * F];
        for weight in &mut w1 {
            *weight = (rng.unit() as f32 * 2.0 - 1.0) * scale;
        }
        let mut w2 = [0.0; H];
        let out_scale = (2.0 / H as f32).sqrt();
        for weight in &mut w2 {
            *weight = (rng.unit() as f32 * 2.0 - 1.0) * out_scale;
        }
        Self {
            w1,
            b1: [0.0; H],
            w2,
            b2: 0.0,
            mean: [0.0; F],
            inv_scale: [1.0; F],
            extract,
        }
    }

    fn probability_f32(&self, gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> f32 {
        let features = self.normalize((self.extract)(gray, width, height, x, y));
        forward(self, &features).p
    }

    fn normalize(&self, raw: [f32; F]) -> [f32; F] {
        let mut out = raw;
        for index in 0..F {
            out[index] = (raw[index] - self.mean[index]) * self.inv_scale[index];
        }
        out
    }
}

impl<const F: usize, const H: usize> HoleModel for Net<F, H> {
    fn probability_at(&self, gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> f64 {
        f64::from(self.probability_f32(gray, width, height, x, y))
    }

    fn probability_image(&self, gray: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| anyhow::anyhow!("picture is too large"))?;
        if gray.len() != pixels {
            bail!("grey buffer does not match {width} by {height}");
        }
        let mut out = vec![0u8; pixels];
        for y in 0..height {
            for x in 0..width {
                let p = self.probability_f32(gray, width, height, x, y);
                out[(y * width + x) as usize] = (p * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
        Ok(out)
    }
}

struct Activations<const H: usize> {
    h: [f32; H],
    p: f32,
}

#[allow(clippy::needless_range_loop)]
fn forward<const F: usize, const H: usize>(model: &Net<F, H>, x: &[f32; F]) -> Activations<H> {
    let mut h = [0.0; H];
    for hidden in 0..H {
        let mut sum = model.b1[hidden];
        let row = hidden * F;
        for feature in 0..F {
            sum += model.w1[row + feature] * x[feature];
        }
        h[hidden] = sum.tanh();
    }
    let mut logit = model.b2;
    for hidden in 0..H {
        logit += model.w2[hidden] * h[hidden];
    }
    Activations {
        h,
        p: sigmoid(logit),
    }
}

fn sigmoid(z: f32) -> f32 {
    let z = z.clamp(-30.0, 30.0);
    if z >= 0.0 {
        let e = (-z).exp();
        1.0 / (1.0 + e)
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

/// Samples fixed for every epoch of one fit.
struct Fit<const F: usize, const H: usize> {
    model: Net<F, H>,
    samples: Vec<Sample<F>>,
    hole_samples: usize,
    paper_samples: usize,
    initial_loss: f32,
}

struct Sample<const F: usize> {
    x: [f32; F],
    y: f32,
}

impl<const F: usize, const H: usize> Fit<F, H> {
    fn prepare(
        gray: &[u8],
        width: u32,
        height: u32,
        labels: &[u8],
        config: &TrainConfig,
        extract: fn(&[u8], u32, u32, u32, u32) -> [f32; F],
    ) -> Result<Self> {
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| anyhow::anyhow!("picture is too large"))?;
        if gray.len() != pixels || labels.len() != pixels {
            bail!("labels do not match the picture");
        }
        let mut holes = Vec::new();
        let mut paper = Vec::new();
        for (index, label) in labels.iter().enumerate() {
            match *label {
                LABEL_HOLE => holes.push(index),
                LABEL_PAPER => paper.push(index),
                _ => {}
            }
        }
        if holes.is_empty() || paper.is_empty() {
            bail!("Paint at least one hole label and one paper label, then train again.");
        }
        let mut rng = SplitMix::new(config.seed);
        shuffle(&mut holes, &mut rng);
        shuffle(&mut paper, &mut rng);
        let keep = config
            .max_per_class
            .min(holes.len())
            .min(paper.len())
            .max(1);
        holes.truncate(keep);
        paper.truncate(keep);
        let mut samples = Vec::with_capacity(keep * 2);
        push_samples(&mut samples, gray, width, &holes, 1.0, extract);
        push_samples(&mut samples, gray, width, &paper, 0.0, extract);
        let mut model = Net::new(config.seed, extract);
        // A carton hole is only a few grey levels lighter than the paper.
        // Scale each feature to that labelled spread so the step can move.
        let (mean, inv_scale) = feature_scale(&samples);
        model.mean = mean;
        model.inv_scale = inv_scale;
        for sample in &mut samples {
            sample.x = model.normalize(sample.x);
        }
        let initial_loss = mean_loss(&model, &samples);
        Ok(Self {
            model,
            samples,
            hole_samples: keep,
            paper_samples: keep,
            initial_loss,
        })
    }
}

impl<const F: usize, const H: usize> HoleTrainer for Fit<F, H> {
    fn initial_loss(&self) -> f64 {
        f64::from(self.initial_loss)
    }

    fn hole_samples(&self) -> usize {
        self.hole_samples
    }

    fn paper_samples(&self) -> usize {
        self.paper_samples
    }

    /// One epoch of mean-gradient descent. Returns the mean loss after the step.
    #[allow(clippy::needless_range_loop)]
    fn step(&mut self, learning_rate: f64) -> f64 {
        let learning_rate = learning_rate as f32;
        let n = self.samples.len() as f32;
        if n == 0.0 || !learning_rate.is_finite() {
            return f64::from(self.initial_loss);
        }
        let mut gw1 = vec![0.0; H * F];
        let mut gb1 = [0.0; H];
        let mut gw2 = [0.0; H];
        let mut gb2 = 0.0;
        let mut loss = 0.0f32;
        for sample in &self.samples {
            let act = forward(&self.model, &sample.x);
            loss += bce(act.p, sample.y);
            let d_logit = act.p - sample.y;
            gb2 += d_logit;
            for hidden in 0..H {
                gw2[hidden] += d_logit * act.h[hidden];
                let d_h = d_logit * self.model.w2[hidden];
                let d_pre = d_h * (1.0 - act.h[hidden] * act.h[hidden]);
                gb1[hidden] += d_pre;
                let row = hidden * F;
                for feature in 0..F {
                    gw1[row + feature] += d_pre * sample.x[feature];
                }
            }
        }
        let scale = learning_rate / n;
        for hidden in 0..H {
            self.model.b1[hidden] -= scale * gb1[hidden];
            self.model.w2[hidden] -= scale * gw2[hidden];
            let row = hidden * F;
            for feature in 0..F {
                self.model.w1[row + feature] -= scale * gw1[row + feature];
            }
        }
        self.model.b2 -= scale * gb2;
        f64::from(loss / n)
    }

    fn finish(self: Box<Self>) -> Box<dyn HoleModel> {
        Box::new(self.model)
    }
}

fn push_samples<const F: usize>(
    samples: &mut Vec<Sample<F>>,
    gray: &[u8],
    width: u32,
    indexes: &[usize],
    y: f32,
    extract: fn(&[u8], u32, u32, u32, u32) -> [f32; F],
) {
    let height = if width == 0 {
        0
    } else {
        (gray.len() / width as usize) as u32
    };
    for index in indexes {
        let x = (*index as u32) % width;
        let row = (*index as u32) / width;
        samples.push(Sample {
            x: extract(gray, width, height, x, row),
            y,
        });
    }
}

/// Mean and inverse standard deviation of each feature.
fn feature_scale<const F: usize>(samples: &[Sample<F>]) -> ([f32; F], [f32; F]) {
    let mut mean = [0.0; F];
    let mut inv_scale = [1.0; F];
    if samples.is_empty() {
        return (mean, inv_scale);
    }
    let n = samples.len() as f32;
    for sample in samples {
        for (slot, value) in mean.iter_mut().zip(sample.x) {
            *slot += value;
        }
    }
    for slot in &mut mean {
        *slot /= n;
    }
    let mut variance = [0.0; F];
    for sample in samples {
        for feature in 0..F {
            let delta = sample.x[feature] - mean[feature];
            variance[feature] += delta * delta;
        }
    }
    for feature in 0..F {
        let std = (variance[feature] / n).sqrt();
        if std > 1.0e-4 {
            inv_scale[feature] = 1.0 / std;
        }
    }
    (mean, inv_scale)
}

fn mean_loss<const F: usize, const H: usize>(model: &Net<F, H>, samples: &[Sample<F>]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut loss = 0.0;
    for sample in samples {
        loss += bce(forward(model, &sample.x).p, sample.y);
    }
    loss / samples.len() as f32
}

fn bce(p: f32, y: f32) -> f32 {
    let p = p.clamp(1.0e-6, 1.0 - 1.0e-6);
    -(y * p.ln() + (1.0 - y) * (1.0 - p).ln())
}

/// Centre, the 3 by 3 mean, the change across that window, and centre minus mean.
fn contrast3(gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> [f32; 5] {
    let center = luma(gray, width, height, x as i32, y as i32);
    let mut sum = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            sum += luma(gray, width, height, x as i32 + dx, y as i32 + dy);
        }
    }
    let mean = sum / 9.0;
    let dx = luma(gray, width, height, x as i32 + 1, y as i32)
        - luma(gray, width, height, x as i32 - 1, y as i32);
    let dy = luma(gray, width, height, x as i32, y as i32 + 1)
        - luma(gray, width, height, x as i32, y as i32 - 1);
    [center, mean, dx, dy, center - mean]
}

/// The nine grey samples of a 3 by 3 window, centre last in the middle cell.
fn patch3(gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> [f32; 9] {
    patch(gray, width, height, x, y, 1)
}

/// Centre, the inner 3 by 3 mean, the 5 by 5 mean, the wide change, and contrast.
fn contrast5(gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> [f32; 6] {
    let center = luma(gray, width, height, x as i32, y as i32);
    let mut inner = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            inner += luma(gray, width, height, x as i32 + dx, y as i32 + dy);
        }
    }
    let mut outer = 0.0;
    for dy in -2..=2 {
        for dx in -2..=2 {
            outer += luma(gray, width, height, x as i32 + dx, y as i32 + dy);
        }
    }
    let inner = inner / 9.0;
    let outer = outer / 25.0;
    let dx = luma(gray, width, height, x as i32 + 2, y as i32)
        - luma(gray, width, height, x as i32 - 2, y as i32);
    let dy = luma(gray, width, height, x as i32, y as i32 + 2)
        - luma(gray, width, height, x as i32, y as i32 - 2);
    [center, inner, outer, dx, dy, center - outer]
}

/// The twenty-five grey samples of a 5 by 5 window.
fn patch5(gray: &[u8], width: u32, height: u32, x: u32, y: u32) -> [f32; 25] {
    patch(gray, width, height, x, y, 2)
}

fn patch<const N: usize>(
    gray: &[u8],
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    radius: i32,
) -> [f32; N] {
    let mut out = [0.0; N];
    let mut index = 0;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if index < N {
                out[index] = luma(gray, width, height, x as i32 + dx, y as i32 + dy);
            }
            index += 1;
        }
    }
    out
}

fn luma(gray: &[u8], width: u32, height: u32, x: i32, y: i32) -> f32 {
    if width == 0 || height == 0 {
        return 0.0;
    }
    let x = x.clamp(0, width as i32 - 1) as u32;
    let y = y.clamp(0, height as i32 - 1) as u32;
    f32::from(gray[(y * width + x) as usize]) / 255.0
}

/// Paper pixels and hole pixels.
pub fn label_counts(labels: &[u8]) -> (usize, usize) {
    let mut paper = 0;
    let mut holes = 0;
    for label in labels {
        match *label {
            LABEL_PAPER => paper += 1,
            LABEL_HOLE => holes += 1,
            _ => {}
        }
    }
    (paper, holes)
}

/// Paints a disk. `radius` 0 is the centre pixel.
pub fn paint_disk(
    labels: &mut [u8],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    radius: u32,
    class: u8,
) {
    if width == 0 || height == 0 {
        return;
    }
    let r = radius as i32;
    let r2 = r * r;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r2 {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                continue;
            }
            let index = (y as u32 * width + x as u32) as usize;
            if index < labels.len() {
                labels[index] = class;
            }
        }
    }
}

/// Disks along the segment, so a fast drag does not leave gaps.
#[allow(clippy::too_many_arguments)]
pub fn paint_line(
    labels: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: u32,
    class: u8,
) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    let mut x = x0;
    let mut y = y0;
    loop {
        paint_disk(labels, width, height, x, y, radius, class);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
}

/// Paints each truth hole across its track width. Returns pixels set to hole.
pub fn stamp_truth_holes(
    width: u32,
    height: u32,
    scale: &Scale,
    us_per_px: f64,
    holes: &[Hole],
    labels: &mut [u8],
) -> usize {
    if labels.len() != width as usize * height as usize {
        return 0;
    }
    let mut painted = 0;
    for hole in holes {
        let Some((x0, x1)) = columns_of(hole, us_per_px, width) else {
            continue;
        };
        let Some((y0, y1)) = track_rows(scale, hole.track, height) else {
            continue;
        };
        for y in y0..=y1 {
            for x in x0..=x1 {
                let index = (y * width + x) as usize;
                if labels[index] != LABEL_HOLE {
                    labels[index] = LABEL_HOLE;
                    painted += 1;
                }
            }
        }
    }
    painted
}

/// Marks unmarked pixels on each track-width band as paper. Holes already painted stay.
pub fn fill_unmarked_tracks(width: u32, height: u32, scale: &Scale, labels: &mut [u8]) -> usize {
    if labels.len() != width as usize * height as usize {
        return 0;
    }
    let mut painted = 0;
    for index in 0..scale.tracks().len() {
        let track = aprint_kernel::TrackIndex(u16::try_from(index).unwrap_or(u16::MAX));
        let Some((y0, y1)) = track_rows(scale, track, height) else {
            continue;
        };
        for y in y0..=y1 {
            for x in 0..width {
                let index = (y * width + x) as usize;
                if labels[index] == LABEL_NONE {
                    labels[index] = LABEL_PAPER;
                    painted += 1;
                }
            }
        }
    }
    painted
}

/// Inclusive pixel box of one hole: x0, x1, y0, y1.
pub fn hole_bounds(
    hole: &Hole,
    scale: &Scale,
    width: u32,
    height: u32,
    us_per_px: f64,
) -> Option<(u32, u32, u32, u32)> {
    let (x0, x1) = columns_of(hole, us_per_px, width)?;
    let (y0, y1) = track_rows(scale, hole.track, height)?;
    Some((x0, x1, y0, y1))
}

fn track_rows(scale: &Scale, track: aprint_kernel::TrackIndex, height: u32) -> Option<(u32, u32)> {
    let (start, end) = track_band_percent(scale, track, BandKind::TrackWidth)?;
    let rows = band_rows(start, end, height)?;
    Some((rows.start, rows.end))
}

fn columns_of(hole: &Hole, us_per_px: f64, width: u32) -> Option<(u32, u32)> {
    if !(us_per_px.is_finite() && us_per_px > 0.0) || width == 0 {
        return None;
    }
    let x0 = (hole.start.0 as f64 / us_per_px).floor();
    let stop = hole.start.0.saturating_add(hole.length.0);
    let x1 = (stop as f64 / us_per_px).ceil() - 1.0;
    if !x0.is_finite() || !x1.is_finite() || x1 < 0.0 {
        return None;
    }
    let x0 = x0.max(0.0) as u32;
    let x1 = (x1.min(f64::from(width - 1)) as u32).min(width - 1);
    if x1 < x0 || x0 >= width {
        return None;
    }
    Some((x0, x1))
}

fn shuffle(indexes: &mut [usize], rng: &mut SplitMix) {
    if indexes.len() < 2 {
        return;
    }
    for i in (1..indexes.len()).rev() {
        let j = rng.below(i + 1);
        indexes.swap(i, j);
    }
}

struct SplitMix {
    state: u64,
}

impl SplitMix {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() as usize) % n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dark_block() -> (Vec<u8>, Vec<u8>, u32, u32) {
        let width = 16u32;
        let height = 16u32;
        let mut gray = vec![220u8; (width * height) as usize];
        let mut labels = vec![LABEL_PAPER; gray.len()];
        for y in 4..12 {
            for x in 4..12 {
                let index = (y * width + x) as usize;
                gray[index] = 15;
                labels[index] = LABEL_HOLE;
            }
        }
        (gray, labels, width, height)
    }

    #[test]
    fn backprop_separates_a_dark_hole_from_paper() {
        let (gray, labels, width, height) = dark_block();
        let mut trainer = ModelChoice::Contrast3
            .prepare(
                &gray,
                width,
                height,
                &labels,
                &TrainConfig {
                    max_per_class: 4_000,
                    seed: 1,
                },
            )
            .unwrap();
        let start = trainer.initial_loss();
        let mut end = start;
        for _ in 0..80 {
            end = trainer.step(0.4);
        }
        assert!(
            end < start - 0.05,
            "loss should fall, {start:.4} -> {end:.4}"
        );
        let model = trainer.finish();
        let hole = model.probability_at(&gray, width, height, 8, 8);
        let paper = model.probability_at(&gray, width, height, 1, 1);
        assert!(
            hole > paper + 0.25,
            "hole probability {hole:.3} should exceed paper {paper:.3}"
        );
    }

    #[test]
    fn backprop_separates_a_low_contrast_hole() {
        let width = 16u32;
        let height = 16u32;
        let mut gray = vec![118u8; (width * height) as usize];
        let mut labels = vec![LABEL_PAPER; gray.len()];
        for y in 4..12 {
            for x in 4..12 {
                let index = (y * width + x) as usize;
                gray[index] = 145;
                labels[index] = LABEL_HOLE;
            }
        }
        let mut trainer = ModelChoice::default()
            .prepare(
                &gray,
                width,
                height,
                &labels,
                &TrainConfig {
                    max_per_class: 4_000,
                    seed: 1,
                },
            )
            .unwrap();
        assert_eq!(ModelChoice::default(), ModelChoice::Contrast5);
        let start = trainer.initial_loss();
        let mut end = start;
        for _ in 0..30 {
            end = trainer.step(0.4);
        }
        assert!(
            end < start - 0.2,
            "loss should fall on a small grey gap, {start:.4} -> {end:.4}"
        );
        let model = trainer.finish();
        let hole = model.probability_at(&gray, width, height, 8, 8);
        let paper = model.probability_at(&gray, width, height, 1, 1);
        assert!(
            hole > paper + 0.4,
            "hole probability {hole:.3} should exceed paper {paper:.3}"
        );
    }

    #[test]
    fn every_choice_learns_a_dark_hole() {
        let (gray, labels, width, height) = dark_block();
        let config = TrainConfig {
            max_per_class: 4_000,
            seed: 1,
        };
        for choice in ModelChoice::ALL {
            let mut trainer = choice
                .prepare(&gray, width, height, &labels, &config)
                .unwrap();
            let start = trainer.initial_loss();
            let mut end = start;
            for _ in 0..40 {
                end = trainer.step(0.4);
            }
            assert!(
                end < start,
                "{choice:?} loss should fall, {start:.4} -> {end:.4}"
            );
            let model = trainer.finish();
            let hole = model.probability_at(&gray, width, height, 8, 8);
            let paper = model.probability_at(&gray, width, height, 1, 1);
            assert!(
                hole > paper,
                "{choice:?} hole {hole:.3} should exceed paper {paper:.3}"
            );
        }
    }

    #[test]
    fn prepare_asks_for_both_classes() {
        let gray = vec![0u8; 4];
        let labels = vec![LABEL_HOLE; 4];
        let err =
            match ModelChoice::default().prepare(&gray, 2, 2, &labels, &TrainConfig::default()) {
                Err(err) => err,
                Ok(_) => panic!("a picture with only hole labels should not train"),
            };
        let text = format!("{err}");
        assert!(text.contains("hole"));
        assert!(text.contains("paper"));
    }

    #[test]
    fn stamp_and_fill_leave_holes_in_place() {
        let scale = aprint_kernel::ScaleBuilder::new("player")
            .width(aprint_kernel::Mm(10.0))
            .first_track_axis(aprint_kernel::Mm(5.0))
            .track_width(aprint_kernel::Mm(4.0))
            .intertrack(aprint_kernel::Mm(10.0))
            .speed_mm_s(100.0)
            .tracks(vec![aprint_kernel::TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .unwrap();
        let width = 6u32;
        let height = 10u32;
        let mut labels = vec![LABEL_NONE; (width * height) as usize];
        let hole = Hole::new(
            aprint_kernel::TrackIndex(0),
            aprint_kernel::TimeUs(20_000),
            aprint_kernel::TimeUs(20_000),
        );
        let painted = stamp_truth_holes(width, height, &scale, 10_000.0, &[hole], &mut labels);
        assert!(painted > 0);
        let (paper, holes) = label_counts(&labels);
        assert_eq!(paper, 0);
        assert!(holes > 0);
        fill_unmarked_tracks(width, height, &scale, &mut labels);
        let (paper, holes_after) = label_counts(&labels);
        assert!(paper > 0);
        assert_eq!(holes_after, holes);
    }
}
