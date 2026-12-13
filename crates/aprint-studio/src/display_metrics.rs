//! Rolling timings for the book canvas.
//!
//! `paint_us` is this frame's CPU time spent building book shapes.
//! `frame_us` is the previous frame's CPU time from the window integration,
//! including the update and the GPU submit, and excluding the vsync wait.
//! The history is a fixed ring so a frame does not allocate the sample buffer.
//! The HUD stays visible so a regression in that ring is on screen.

use std::fmt::Write;

/// Samples kept for percentiles. Two seconds at 60 Hz.
pub const SAMPLE_CAP: usize = 120;

/// CPU budget for building book shapes. Past this, the canvas is the cost.
pub const PAINT_BUDGET_US: u32 = 4_000;

/// CPU budget for a whole frame, excluding vsync. This is one 60 Hz frame.
pub const FRAME_BUDGET_US: u32 = 16_667;

/// Percentiles are not compared to a budget until the ring has this many paints.
pub const BUDGET_MIN_SAMPLES: usize = 20;

/// Name drawn on the HUD. The studio window is opened on this backend.
pub const RENDERER_LABEL: &str = "wgpu";

/// One measured canvas frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplaySample {
    pub holes_in_book: u32,
    pub holes_drawn: u32,
    pub shapes: u32,
    pub paint_us: u32,
    /// Previous frame CPU, when the integration has reported one.
    pub frame_us: Option<u32>,
}

/// Latest load plus the tail of the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplaySummary {
    pub window: usize,
    pub frame_samples: usize,
    pub fps: f64,
    pub paint_p50_us: u32,
    pub paint_p95_us: u32,
    pub frame_p95_us: Option<u32>,
    pub holes_in_book: u32,
    pub holes_drawn: u32,
    pub shapes: u32,
    pub paint_us: u32,
    pub over_paint_budget: bool,
    pub over_frame_budget: bool,
}

/// Fixed-capacity history and the one-line HUD text.
#[derive(Clone, Debug)]
pub struct DisplayMetrics {
    paint_us: [u32; SAMPLE_CAP],
    frame_us: [u32; SAMPLE_CAP],
    frame_known: [bool; SAMPLE_CAP],
    count: usize,
    cursor: usize,
    last: DisplaySample,
    over_budget: bool,
    line: String,
}

impl Default for DisplayMetrics {
    fn default() -> Self {
        Self {
            paint_us: [0; SAMPLE_CAP],
            frame_us: [0; SAMPLE_CAP],
            frame_known: [false; SAMPLE_CAP],
            count: 0,
            cursor: 0,
            last: DisplaySample::default(),
            over_budget: false,
            line: String::with_capacity(160),
        }
    }
}

impl DisplayMetrics {
    pub fn record(&mut self, sample: DisplaySample) {
        self.paint_us[self.cursor] = sample.paint_us;
        if let Some(us) = sample.frame_us.filter(|us| *us > 0) {
            self.frame_us[self.cursor] = us;
            self.frame_known[self.cursor] = true;
        } else {
            self.frame_us[self.cursor] = 0;
            self.frame_known[self.cursor] = false;
        }
        self.cursor += 1;
        if self.cursor == SAMPLE_CAP {
            self.cursor = 0;
        }
        self.count = self.count.saturating_add(1);
        self.last = sample;
        self.write_line();
    }

    pub fn summary(&self) -> DisplaySummary {
        let mut paint = [0u32; SAMPLE_CAP];
        let mut frames = [0u32; SAMPLE_CAP];
        let window = self.copy_paint(&mut paint);
        let frame_samples = self.copy_frames(&mut frames);
        let paint_p50_us = percentile(&mut paint[..window], 0.50);
        let paint_p95_us = percentile(&mut paint[..window], 0.95);
        let frame_p95_us =
            (frame_samples > 0).then(|| percentile(&mut frames[..frame_samples], 0.95));
        let fps = frames_per_second(&frames[..frame_samples]);
        let over_paint_budget = window >= BUDGET_MIN_SAMPLES && paint_p95_us > PAINT_BUDGET_US;
        let over_frame_budget = frame_samples >= BUDGET_MIN_SAMPLES
            && frame_p95_us.is_some_and(|us| us > FRAME_BUDGET_US);
        DisplaySummary {
            window,
            frame_samples,
            fps,
            paint_p50_us,
            paint_p95_us,
            frame_p95_us,
            holes_in_book: self.last.holes_in_book,
            holes_drawn: self.last.holes_drawn,
            shapes: self.last.shapes,
            paint_us: self.last.paint_us,
            over_paint_budget,
            over_frame_budget,
        }
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn over_budget(&self) -> bool {
        self.over_budget
    }

    fn window(&self) -> (usize, usize) {
        let n = self.count.min(SAMPLE_CAP);
        let start = if self.count < SAMPLE_CAP {
            0
        } else {
            self.cursor
        };
        (start, n)
    }

    fn copy_paint(&self, buf: &mut [u32; SAMPLE_CAP]) -> usize {
        let (start, n) = self.window();
        for (slot, dest) in buf.iter_mut().enumerate().take(n) {
            *dest = self.paint_us[(start + slot) % SAMPLE_CAP];
        }
        n
    }

    fn copy_frames(&self, buf: &mut [u32; SAMPLE_CAP]) -> usize {
        let (start, n) = self.window();
        let mut written = 0;
        for slot in 0..n {
            let index = (start + slot) % SAMPLE_CAP;
            if self.frame_known[index] {
                buf[written] = self.frame_us[index];
                written += 1;
            }
        }
        written
    }

    fn write_line(&mut self) {
        let summary = self.summary();
        self.over_budget = summary.over_paint_budget || summary.over_frame_budget;
        self.line.clear();
        let _ = write!(self.line, "{RENDERER_LABEL}  ");
        if summary.frame_samples == 0 {
            let _ = write!(self.line, "fps —");
        } else {
            let _ = write!(self.line, "{:.0} fps", summary.fps);
        }
        let _ = write!(self.line, "  paint ");
        write_ms(&mut self.line, summary.paint_us);
        let _ = write!(self.line, " ms (p50 ");
        write_ms(&mut self.line, summary.paint_p50_us);
        let _ = write!(self.line, " p95 ");
        write_ms(&mut self.line, summary.paint_p95_us);
        let _ = write!(self.line, ")  frame p95 ");
        if let Some(frame_p95) = summary.frame_p95_us {
            write_ms(&mut self.line, frame_p95);
            let _ = write!(self.line, " ms");
        } else {
            let _ = write!(self.line, "—");
        }
        let _ = write!(
            self.line,
            "  holes {}/{}  shapes {}",
            summary.holes_drawn, summary.holes_in_book, summary.shapes
        );
        if summary.over_paint_budget {
            let _ = write!(self.line, "  PAINT");
        }
        if summary.over_frame_budget {
            let _ = write!(self.line, "  FRAME");
        }
    }
}

/// `cpu_usage` from the window, in microseconds. Non-finite and non-positive values are dropped.
pub fn frame_us_from_cpu(seconds: Option<f32>) -> Option<u32> {
    let seconds = seconds.filter(|seconds| seconds.is_finite() && *seconds > 0.0)?;
    let us = (f64::from(seconds) * 1_000_000.0).round();
    if us <= 0.0 || us > f64::from(u32::MAX) {
        None
    } else {
        Some(us as u32)
    }
}

pub fn as_count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn frames_per_second(frame_us: &[u32]) -> f64 {
    if frame_us.is_empty() {
        return 0.0;
    }
    let sum: u64 = frame_us.iter().map(|us| u64::from(*us)).sum();
    let mean = sum as f64 / frame_us.len() as f64;
    if mean <= 0.0 {
        0.0
    } else {
        1_000_000.0 / mean
    }
}

/// Nearest-rank percentile. `quantile` is 0.50 or 0.95.
fn percentile(values: &mut [u32], quantile: f64) -> u32 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let rank = (quantile * values.len() as f64).ceil() as usize;
    let index = rank.saturating_sub(1).min(values.len() - 1);
    values[index]
}

fn write_ms(out: &mut String, us: u32) {
    let hundredths = (u64::from(us) + 5) / 10;
    let _ = write!(out, "{}.{:02}", hundredths / 100, hundredths % 100);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(paint_us: u32, frame_us: Option<u32>) -> DisplaySample {
        DisplaySample {
            holes_in_book: 10,
            holes_drawn: 4,
            shapes: 9,
            paint_us,
            frame_us,
        }
    }

    #[test]
    fn percentiles_and_fps_follow_the_ring() {
        let mut metrics = DisplayMetrics::default();
        assert_eq!(metrics.summary().window, 0);
        assert!(metrics.line().is_empty());
        for us in 1..=100 {
            metrics.record(sample(us, Some(16_667)));
        }
        let summary = metrics.summary();
        assert_eq!(summary.window, 100);
        assert_eq!(summary.paint_p50_us, 50);
        assert_eq!(summary.paint_p95_us, 95);
        assert_eq!(summary.holes_drawn, 4);
        assert_eq!(summary.holes_in_book, 10);
        assert!((summary.fps - 60.0).abs() < 0.05);
        assert!(!summary.over_paint_budget);
        assert!(!summary.over_frame_budget);
        let line = metrics.line();
        assert!(line.starts_with("wgpu"));
        assert!(line.contains("holes 4/10"));
        assert!(line.contains("shapes 9"));
        assert!(!line.contains("PAINT"));
        assert!(!line.contains("FRAME"));
    }

    #[test]
    fn a_full_ring_drops_the_older_samples() {
        let mut metrics = DisplayMetrics::default();
        for _ in 0..SAMPLE_CAP {
            metrics.record(sample(100, Some(10_000)));
        }
        for _ in 0..SAMPLE_CAP {
            let mut slow = sample(5_000, Some(20_000));
            slow.holes_drawn = 3;
            metrics.record(slow);
        }
        let summary = metrics.summary();
        assert_eq!(summary.window, SAMPLE_CAP);
        assert_eq!(summary.paint_p50_us, 5_000);
        assert_eq!(summary.paint_p95_us, 5_000);
        assert_eq!(summary.frame_p95_us, Some(20_000));
        assert_eq!(summary.holes_drawn, 3);
        assert!(summary.over_paint_budget);
        assert!(summary.over_frame_budget);
        assert!(metrics.over_budget());
        assert!(metrics.line().contains("PAINT"));
        assert!(metrics.line().contains("FRAME"));
    }

    #[test]
    fn missing_frame_time_does_not_invent_an_fps() {
        let mut metrics = DisplayMetrics::default();
        metrics.record(sample(800, None));
        metrics.record(sample(800, Some(0)));
        let summary = metrics.summary();
        assert_eq!(summary.frame_samples, 0);
        assert_eq!(summary.fps, 0.0);
        assert_eq!(summary.frame_p95_us, None);
        assert!(metrics.line().contains("fps —"));
        assert!(metrics.line().contains("frame p95 —"));
    }

    #[test]
    fn cpu_seconds_become_microseconds() {
        assert_eq!(frame_us_from_cpu(None), None);
        assert_eq!(frame_us_from_cpu(Some(f32::NAN)), None);
        assert_eq!(frame_us_from_cpu(Some(-1.0)), None);
        assert_eq!(frame_us_from_cpu(Some(0.0)), None);
        assert_eq!(frame_us_from_cpu(Some(0.02)), Some(20_000));
    }
}
