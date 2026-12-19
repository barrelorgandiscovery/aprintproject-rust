//! Suggest the capture handles from the carton motion between two frames.

use aprint_formats::BookTile;
use aprint_kernel::SourcePx;

use crate::ScanError;

const UNCLEAR: &str = "the carton motion is not clear enough to place the handles";
const MAX_SIDE: u32 = 240;

/// Handles and advance read from the moving carton.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SuggestedWindow {
    pub origin: SourcePx,
    pub travel: SourcePx,
    pub width: SourcePx,
    pub overlap_px: f64,
}

/// Places origin, travel, and width from the motion of `earlier` to `later`.
pub fn suggest_window(earlier: &BookTile, later: &BookTile) -> Result<SuggestedWindow, ScanError> {
    if earlier.width < 16 || earlier.height < 16 || later.width < 16 || later.height < 16 {
        return Err(ScanError::Message(
            "the frames are too small to find the carton".into(),
        ));
    }
    let width = earlier.width.min(later.width);
    let height = earlier.height.min(later.height);
    let (gray_a, scale) = shrink_gray(earlier, width, height);
    let (gray_b, _) = shrink_gray(later, width, height);
    let sw = ((f64::from(width) * scale).round() as u32).max(8);
    let sh = ((f64::from(height) * scale).round() as u32).max(8);
    let motion = block_motion(&gray_a, &gray_b, sw as usize, sh as usize)?;
    let (along0, along1, across0, across1) = moving_span(&motion)?;
    let ux = motion.dx / motion.speed;
    let uy = motion.dy / motion.speed;
    let px = -uy;
    let py = ux;
    let inset_along = ((along1 - along0) * 0.06).max(2.0);
    let inset_across = ((across1 - across0) * 0.04).max(1.0);
    let along_start = along0 + inset_along;
    let along_end = along1 - inset_along;
    let across_start = across0 + inset_across;
    let across_end = across1 - inset_across;
    let visible = (along_end - along_start).max(8.0);
    let overlap = (motion.speed / scale).max(1.0);
    let travel_len = (visible * 0.72).max(overlap * 1.35).min(visible);
    let width_len = (across_end - across_start).max(8.0);
    if travel_len < 4.0 || width_len < 4.0 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let origin = point(along_start, across_start, ux, uy, px, py, scale);
    let travel = point(
        along_start + travel_len,
        across_start,
        ux,
        uy,
        px,
        py,
        scale,
    );
    let width = point(along_start, across_start + width_len, ux, uy, px, py, scale);
    Ok(SuggestedWindow {
        origin: clamp_point(origin, width_src(earlier), height_src(earlier)),
        travel: clamp_point(travel, width_src(earlier), height_src(earlier)),
        width: clamp_point(width, width_src(earlier), height_src(earlier)),
        overlap_px: overlap.min(travel_len * 0.85),
    })
}

struct Motion {
    dx: f64,
    dy: f64,
    speed: f64,
    blocks: Vec<(f64, f64)>,
}

fn shrink_gray(tile: &BookTile, width: u32, height: u32) -> (Vec<f32>, f64) {
    let scale = (f64::from(MAX_SIDE) / f64::from(width.max(height))).min(1.0);
    let sw = ((f64::from(width) * scale).round() as u32).max(8);
    let sh = ((f64::from(height) * scale).round() as u32).max(8);
    let mut gray = vec![0.0f32; sw as usize * sh as usize];
    for y in 0..sh {
        let sy = ((f64::from(y) + 0.5) / scale).floor() as u32;
        let sy = sy.min(height - 1);
        for x in 0..sw {
            let sx = ((f64::from(x) + 0.5) / scale).floor() as u32;
            let sx = sx.min(width - 1);
            let src = (sy as usize * tile.width as usize + sx as usize) * 4;
            gray[y as usize * sw as usize + x as usize] = if tile.rgba[src + 3] == 0 {
                255.0
            } else {
                0.299 * f32::from(tile.rgba[src])
                    + 0.587 * f32::from(tile.rgba[src + 1])
                    + 0.114 * f32::from(tile.rgba[src + 2])
            };
        }
    }
    (gray, scale)
}

struct GrayPair<'a> {
    earlier: &'a [f32],
    later: &'a [f32],
    width: usize,
    height: usize,
}

struct BlockAt {
    x: usize,
    y: usize,
    size: usize,
}

fn block_motion(a: &[f32], b: &[f32], width: usize, height: usize) -> Result<Motion, ScanError> {
    let pair = GrayPair {
        earlier: a,
        later: b,
        width,
        height,
    };
    let block = 12usize;
    let step = 8usize;
    let radius = 28i32;
    let mut moving = Vec::new();
    let mut y = 0;
    while y + block <= height {
        let mut x = 0;
        while x + block <= width {
            let at = BlockAt { x, y, size: block };
            if let Some((dx, dy)) = match_block(&pair, at, radius) {
                moving.push((
                    x as f64 + block as f64 * 0.5,
                    y as f64 + block as f64 * 0.5,
                    dx,
                    dy,
                ));
            }
            x += step;
        }
        y += step;
    }
    if moving.len() < 8 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let (dx, dy) = modal_shift(&moving);
    let speed = dx.hypot(dy);
    if speed < 1.4 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let blocks = moving
        .into_iter()
        .filter(|item| (item.2 - dx).hypot(item.3 - dy) <= 2.4)
        .map(|item| (item.0, item.1))
        .collect::<Vec<_>>();
    if blocks.len() < 8 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    Ok(Motion {
        dx,
        dy,
        speed,
        blocks,
    })
}

fn match_block(pair: &GrayPair<'_>, at: BlockAt, radius: i32) -> Option<(f64, f64)> {
    let zero = sad(pair, &at, 0, 0)?;
    let mut best = (0i32, 0i32, zero);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx == 0 && dy == 0 {
                continue;
            }
            let Some(score) = sad(pair, &at, dx, dy) else {
                continue;
            };
            if score < best.2 {
                best = (dx, dy, score);
            }
        }
    }
    let motion = (best.0 as f64).hypot(best.1 as f64);
    let pixels = (at.size * at.size) as f64;
    if motion < 1.4 || best.2 as f64 > zero as f64 * 0.45 || f64::from(best.2) / pixels > 10.0 {
        return None;
    }
    Some((best.0 as f64, best.1 as f64))
}

fn modal_shift(moving: &[(f64, f64, f64, f64)]) -> (f64, f64) {
    let mut bins = std::collections::HashMap::<(i32, i32), usize>::new();
    for item in moving {
        let key = (item.2.round() as i32, item.3.round() as i32);
        *bins.entry(key).or_insert(0) += 1;
    }
    let ((dx, dy), _) = bins
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .unwrap_or(((0, 0), 0));
    (f64::from(dx), f64::from(dy))
}

fn sad(pair: &GrayPair<'_>, at: &BlockAt, dx: i32, dy: i32) -> Option<u32> {
    let mut sum = 0u32;
    for y in 0..at.size {
        let ay = at.y + y;
        let by = ay as i32 + dy;
        if by < 0 || by >= pair.height as i32 {
            return None;
        }
        for x in 0..at.size {
            let ax = at.x + x;
            let bx = ax as i32 + dx;
            if bx < 0 || bx >= pair.width as i32 {
                return None;
            }
            let va = pair.earlier[ay * pair.width + ax];
            let vb = pair.later[by as usize * pair.width + bx as usize];
            sum += (va - vb).abs() as u32;
        }
    }
    Some(sum)
}

fn moving_span(motion: &Motion) -> Result<(f64, f64, f64, f64), ScanError> {
    let ux = motion.dx / motion.speed;
    let uy = motion.dy / motion.speed;
    let px = -uy;
    let py = ux;
    let mut along: Vec<f64> = motion.blocks.iter().map(|(x, y)| x * ux + y * uy).collect();
    let mut across: Vec<f64> = motion.blocks.iter().map(|(x, y)| x * px + y * py).collect();
    along.sort_by(|a, b| a.total_cmp(b));
    across.sort_by(|a, b| a.total_cmp(b));
    let along0 = percentile(&along, 0.08);
    let along1 = percentile(&along, 0.92);
    let across0 = percentile(&across, 0.08);
    let across1 = percentile(&across, 0.92);
    if along1 - along0 < 10.0 || across1 - across0 < 8.0 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    Ok((along0, along1, across0, across1))
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let at = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

fn point(along: f64, across: f64, ux: f64, uy: f64, px: f64, py: f64, scale: f64) -> SourcePx {
    SourcePx {
        x: (along * ux + across * px) / scale,
        y: (along * uy + across * py) / scale,
    }
}

fn clamp_point(point: SourcePx, width: f64, height: f64) -> SourcePx {
    SourcePx {
        x: point.x.clamp(0.0, (width - 1.0).max(0.0)),
        y: point.y.clamp(0.0, (height - 1.0).max(0.0)),
    }
}

fn width_src(tile: &BookTile) -> f64 {
    f64::from(tile.width)
}

fn height_src(tile: &BookTile) -> f64 {
    f64::from(tile.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32, shift: i32) -> BookTile {
        let mut tile = BookTile {
            width,
            height,
            rgba: [36, 40, 44, 255].repeat((width * height) as usize),
        };
        for y in 22..78u32 {
            for x in 28..132u32 {
                let sx = x as i32 - shift;
                if sx < 0 || sx >= width as i32 {
                    continue;
                }
                let tone = ((sx * 17 + y as i32 * 13) % 90 + 140) as u8;
                let i = (y as usize * width as usize + x as usize) * 4;
                tile.rgba[i] = tone;
                tile.rgba[i + 1] = tone.saturating_sub(8);
                tile.rgba[i + 2] = tone.saturating_sub(16);
                tile.rgba[i + 3] = 255;
            }
        }
        tile
    }

    #[test]
    fn a_sliding_carton_places_the_handles() {
        let earlier = frame(160, 100, 0);
        let later = frame(160, 100, 10);
        let found = suggest_window(&earlier, &later).expect("carton motion");
        assert!((found.overlap_px - 10.0).abs() < 3.0, "{found:?}");
        assert!(found.travel.x > found.origin.x + 20.0, "{found:?}");
        assert!((found.travel.y - found.origin.y).abs() < 8.0, "{found:?}");
        assert!(found.width.y > found.origin.y + 20.0, "{found:?}");
        assert!(found.origin.x > 10.0 && found.origin.x < 50.0, "{found:?}");
        assert!(found.origin.y > 8.0 && found.origin.y < 40.0, "{found:?}");
    }

    #[test]
    fn a_still_pair_is_refused() {
        let frame = frame(160, 100, 0);
        assert!(suggest_window(&frame, &frame).is_err());
    }
}
