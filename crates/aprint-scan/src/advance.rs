//! Measure how far the carton moved between two kept frames.
//!
//! Both frames are warped so travel is horizontal. The advance is the
//! horizontal translation of that pair, found by phase correlation and
//! checked on the overlapping rectangle.

use aprint_formats::BookTile;
use aprint_kernel::CaptureWindow;

use crate::{warp_frame, ScanError};

const UNCLEAR: &str = "the two frames do not share a clear advance";
/// Longest warped side used for the measure, in pixels.
const MEASURE_SIDE: f64 = 512.0;

/// How far the carton moved from `earlier` to `later`, in source pixels along travel.
///
/// Both frames are warped with `window`. The shift is the horizontal peak of
/// the phase correlation. A weak or sideways match is refused.
pub fn measure_advance(
    earlier: &BookTile,
    later: &BookTile,
    window: &CaptureWindow,
) -> Result<f64, ScanError> {
    let travel = window.travel_len();
    if !(travel.is_finite() && travel >= 4.0) {
        return Err(ScanError::Message(
            "the travel handle is too short to measure the advance".into(),
        ));
    }
    let side = f64::from(window.tile_side()?);
    let scale = (MEASURE_SIDE / travel.max(side)).clamp(0.2, 1.0);
    let first = warp_frame(earlier, window, scale)?;
    let second = warp_frame(later, window, scale)?;
    let width = first.width.min(second.width) as usize;
    let height = first.height.min(second.height) as usize;
    if width < 8 || height < 4 {
        return Err(ScanError::Message(
            "the warped frames are too small to measure the advance".into(),
        ));
    }
    let a = gray_image(&first, width, height);
    let b = gray_image(&second, width, height);
    let (dx, dy, peak, rival) = phase_shift(&a, &b, width, height)?;
    if !peak.is_finite() || peak < 0.08 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    if rival.is_finite() && rival > peak * 0.85 && peak < 0.35 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    if dy.abs() > (height as f64 * 0.04).max(2.5) {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let advance = dx / scale;
    if !(advance.is_finite() && advance >= 0.5 && advance < travel) {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let shift = dx.round() as isize;
    if shift <= 0 || shift as usize >= width - 3 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    let score = overlap_ncc(&a, &b, width, height, shift as usize);
    if !score.is_finite() || score < 0.45 {
        return Err(ScanError::Message(UNCLEAR.into()));
    }
    Ok(advance)
}

/// Nudges a first advance guess to the shift whose overlapping rectangle agrees best.
pub fn refine_advance(
    earlier: &BookTile,
    later: &BookTile,
    window: &CaptureWindow,
    guess: f64,
) -> Result<f64, ScanError> {
    let travel = window.travel_len();
    if !(guess.is_finite() && guess >= 0.5 && guess < travel) {
        return measure_advance(earlier, later, window);
    }
    let side = f64::from(window.tile_side()?);
    let scale = (MEASURE_SIDE / travel.max(side)).clamp(0.2, 1.0);
    let first = warp_frame(earlier, window, scale)?;
    let second = warp_frame(later, window, scale)?;
    let width = first.width.min(second.width) as usize;
    let height = first.height.min(second.height) as usize;
    if width < 8 || height < 4 {
        return Ok(guess);
    }
    let a = gray_image(&first, width, height);
    let b = gray_image(&second, width, height);
    let center = guess * scale;
    let mut best = center;
    let mut best_score = f64::NEG_INFINITY;
    let mut shift = (center - 4.0).max(1.0);
    let last = (center + 4.0).min(width as f64 - 3.0);
    while shift <= last {
        let score = overlap_ncc(&a, &b, width, height, shift.round() as usize);
        if score > best_score {
            best_score = score;
            best = shift;
        }
        shift += 0.5;
    }
    if !best_score.is_finite() {
        return Ok(guess);
    }
    Ok((best / scale).clamp(0.5, travel - 0.5))
}

/// Middle value, and the smallest and largest, of the advances that succeeded.
pub fn median_advance(values: &mut [f64]) -> Option<(f64, f64, f64)> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let median = values[values.len() / 2];
    Some((median, values[0], values[values.len() - 1]))
}

fn gray_image(tile: &BookTile, width: usize, height: usize) -> Vec<f32> {
    let mut gray = vec![0.0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let src = (y * tile.width as usize + x) * 4;
            let value = if tile.rgba[src + 3] == 0 {
                255.0
            } else {
                0.299 * f32::from(tile.rgba[src])
                    + 0.587 * f32::from(tile.rgba[src + 1])
                    + 0.114 * f32::from(tile.rgba[src + 2])
            };
            gray[y * width + x] = value;
        }
    }
    gray
}

fn phase_shift(
    earlier: &[f32],
    later: &[f32],
    width: usize,
    height: usize,
) -> Result<(f64, f64, f64, f64), ScanError> {
    let fft_w = width.next_power_of_two().max(8);
    let fft_h = height.next_power_of_two().max(8);
    let mut ar = vec![0.0f64; fft_w * fft_h];
    let mut ai = vec![0.0f64; fft_w * fft_h];
    let mut br = vec![0.0f64; fft_w * fft_h];
    let mut bi = vec![0.0f64; fft_w * fft_h];
    fill_window(&mut ar, earlier, width, height, fft_w);
    fill_window(&mut br, later, width, height, fft_w);
    fft_2d(&mut ar, &mut ai, fft_w, fft_h, false);
    fft_2d(&mut br, &mut bi, fft_w, fft_h, false);
    let mut cr = vec![0.0f64; fft_w * fft_h];
    let mut ci = vec![0.0f64; fft_w * fft_h];
    for i in 0..cr.len() {
        // earlier * conj(later): a peak at +x means later is earlier shifted left.
        let re = ar[i] * br[i] + ai[i] * bi[i];
        let im = ai[i] * br[i] - ar[i] * bi[i];
        let mag = (re * re + im * im).sqrt();
        if mag > 1e-12 {
            cr[i] = re / mag;
            ci[i] = im / mag;
        }
    }
    fft_2d(&mut cr, &mut ci, fft_w, fft_h, true);
    let (peak_x, peak_y, peak) = best_peak(&cr, fft_w, fft_h, width, height);
    let rival = rival_peak(&cr, fft_w, fft_h, width, height, peak_x, peak_y);
    let dx = subpixel(&cr, fft_w, fft_h, peak_x, peak_y, true);
    let dy = subpixel(&cr, fft_w, fft_h, peak_x, peak_y, false);
    let dx = wrap_shift(dx, fft_w);
    let dy = wrap_shift(dy, fft_h);
    Ok((dx, dy, peak, rival))
}

fn fill_window(dest: &mut [f64], src: &[f32], width: usize, height: usize, stride: usize) {
    let mut sum = 0.0;
    for value in src.iter().take(width * height) {
        sum += f64::from(*value);
    }
    let mean = sum / (width * height) as f64;
    for y in 0..height {
        let wy = hann(y, height);
        for x in 0..width {
            let wx = hann(x, width);
            dest[y * stride + x] = (f64::from(src[y * width + x]) - mean) * wx * wy;
        }
    }
}

fn hann(index: usize, len: usize) -> f64 {
    if len <= 1 {
        return 1.0;
    }
    0.5 * (1.0 - (2.0 * std::f64::consts::PI * index as f64 / (len - 1) as f64).cos())
}

fn best_peak(
    corr: &[f64],
    fft_w: usize,
    fft_h: usize,
    width: usize,
    height: usize,
) -> (usize, usize, f64) {
    let mut best = (0usize, 0usize, f64::NEG_INFINITY);
    for y in 0..fft_h {
        let dy = wrap_shift(y as f64, fft_h);
        if dy.abs() > (height as f64 * 0.2).max(4.0) {
            continue;
        }
        for x in 0..fft_w {
            let dx = wrap_shift(x as f64, fft_w);
            if dx < 0.5 || dx >= width as f64 - 2.0 {
                continue;
            }
            let value = corr[y * fft_w + x];
            if value > best.2 {
                best = (x, y, value);
            }
        }
    }
    best
}

fn rival_peak(
    corr: &[f64],
    fft_w: usize,
    fft_h: usize,
    width: usize,
    height: usize,
    peak_x: usize,
    peak_y: usize,
) -> f64 {
    let mut rival = f64::NEG_INFINITY;
    let peak_dx = wrap_shift(peak_x as f64, fft_w);
    for y in 0..fft_h {
        let dy = wrap_shift(y as f64, fft_h);
        if dy.abs() > (height as f64 * 0.2).max(4.0) {
            continue;
        }
        for x in 0..fft_w {
            let dx = wrap_shift(x as f64, fft_w);
            if dx < 0.5 || dx >= width as f64 - 2.0 {
                continue;
            }
            if (dx - peak_dx).abs() < 3.0 && y.abs_diff(peak_y) < 3 {
                continue;
            }
            rival = rival.max(corr[y * fft_w + x]);
        }
    }
    rival
}

fn subpixel(corr: &[f64], fft_w: usize, fft_h: usize, x: usize, y: usize, along_x: bool) -> f64 {
    let (before, center, after) = if along_x {
        let left = if x == 0 { fft_w - 1 } else { x - 1 };
        let right = if x + 1 == fft_w { 0 } else { x + 1 };
        (
            corr[y * fft_w + left],
            corr[y * fft_w + x],
            corr[y * fft_w + right],
        )
    } else {
        let up = if y == 0 { fft_h - 1 } else { y - 1 };
        let down = if y + 1 == fft_h { 0 } else { y + 1 };
        (
            corr[up * fft_w + x],
            corr[y * fft_w + x],
            corr[down * fft_w + x],
        )
    };
    let denom = before - 2.0 * center + after;
    let delta = if denom.abs() < 1e-12 {
        0.0
    } else {
        0.5 * (before - after) / denom
    };
    let base = if along_x { x as f64 } else { y as f64 };
    base + delta.clamp(-1.0, 1.0)
}

fn wrap_shift(value: f64, len: usize) -> f64 {
    let len = len as f64;
    if value > len * 0.5 {
        value - len
    } else {
        value
    }
}

fn overlap_ncc(earlier: &[f32], later: &[f32], width: usize, height: usize, shift: usize) -> f64 {
    let overlap = width - shift;
    if overlap < 4 {
        return f64::NEG_INFINITY;
    }
    let n = (overlap * height) as f64;
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;
    for y in 0..height {
        for x in 0..overlap {
            sum_a += f64::from(earlier[y * width + x + shift]);
            sum_b += f64::from(later[y * width + x]);
        }
    }
    let mean_a = sum_a / n;
    let mean_b = sum_b / n;
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for y in 0..height {
        for x in 0..overlap {
            let da = f64::from(earlier[y * width + x + shift]) - mean_a;
            let db = f64::from(later[y * width + x]) - mean_b;
            num += da * db;
            den_a += da * da;
            den_b += db * db;
        }
    }
    let den = (den_a * den_b).sqrt();
    if den <= 1e-6 {
        f64::NEG_INFINITY
    } else {
        num / den
    }
}

fn fft_2d(re: &mut [f64], im: &mut [f64], width: usize, height: usize, inverse: bool) {
    let mut row_re = vec![0.0; width];
    let mut row_im = vec![0.0; width];
    for y in 0..height {
        let start = y * width;
        row_re.copy_from_slice(&re[start..start + width]);
        row_im.copy_from_slice(&im[start..start + width]);
        fft_1d(&mut row_re, &mut row_im, inverse);
        re[start..start + width].copy_from_slice(&row_re);
        im[start..start + width].copy_from_slice(&row_im);
    }
    let mut col_re = vec![0.0; height];
    let mut col_im = vec![0.0; height];
    for x in 0..width {
        for y in 0..height {
            col_re[y] = re[y * width + x];
            col_im[y] = im[y * width + x];
        }
        fft_1d(&mut col_re, &mut col_im, inverse);
        for y in 0..height {
            re[y * width + x] = col_re[y];
            im[y * width + x] = col_im[y];
        }
    }
}

fn fft_1d(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = if inverse { 2.0 } else { -2.0 } * std::f64::consts::PI / len as f64;
        let (wlen_re, wlen_im) = (angle.cos(), angle.sin());
        let mut i = 0;
        while i < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for k in 0..len / 2 {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + len / 2] * w_re - im[i + k + len / 2] * w_im;
                let v_im = re[i + k + len / 2] * w_im + im[i + k + len / 2] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + len / 2] = u_re - v_re;
                im[i + k + len / 2] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        let scale = 1.0 / n as f64;
        for value in re.iter_mut() {
            *value *= scale;
        }
        for value in im.iter_mut() {
            *value *= scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::SourcePx;

    fn window(width: f64, height: f64, overlap: f64) -> CaptureWindow {
        CaptureWindow::try_new(
            SourcePx { x: 0.0, y: 0.0 },
            SourcePx { x: width, y: 0.0 },
            SourcePx { x: 0.0, y: height },
            overlap,
            1,
        )
        .unwrap()
    }

    fn paper_with_holes(width: u32, height: u32, shift: u32) -> (BookTile, BookTile) {
        let mut earlier = BookTile {
            width,
            height,
            rgba: [220, 214, 200, 255].repeat((width * height) as usize),
        };
        let holes = [(8, 6, 7, 5), (22, 16, 6, 6), (40, 9, 8, 4), (58, 20, 5, 7)];
        for (x, y, w, h) in holes {
            paint_rect(&mut earlier, x, y, w, h, [28, 26, 24, 255]);
        }
        let mut later = BookTile {
            width,
            height,
            rgba: [220, 214, 200, 255].repeat((width * height) as usize),
        };
        for y in 0..height {
            for x in 0..width {
                let src_x = x + shift;
                if src_x < width {
                    let src = (y as usize * width as usize + src_x as usize) * 4;
                    let dest = (y as usize * width as usize + x as usize) * 4;
                    later.rgba[dest..dest + 4].copy_from_slice(&earlier.rgba[src..src + 4]);
                }
            }
        }
        (earlier, later)
    }

    fn paint_rect(tile: &mut BookTile, x: u32, y: u32, w: u32, h: u32, rgba: [u8; 4]) {
        for py in y..(y + h).min(tile.height) {
            for px in x..(x + w).min(tile.width) {
                let i = (py as usize * tile.width as usize + px as usize) * 4;
                tile.rgba[i..i + 4].copy_from_slice(&rgba);
            }
        }
    }

    #[test]
    fn holes_on_paper_give_the_advance() {
        let (earlier, later) = paper_with_holes(80, 32, 11);
        let advance = measure_advance(&earlier, &later, &window(80.0, 32.0, 11.0)).unwrap();
        assert!((advance - 11.0).abs() < 1.0, "{advance}");
    }

    #[test]
    fn a_sideways_pair_is_refused() {
        let (earlier, _) = paper_with_holes(80, 32, 11);
        let mut later = earlier.clone();
        for y in 0..32u32 {
            for x in 0..80u32 {
                let src_y = y + 6;
                let dest = (y as usize * 80 + x as usize) * 4;
                if src_y < 32 {
                    let src = (src_y as usize * 80 + x as usize) * 4;
                    later.rgba[dest..dest + 4].copy_from_slice(&earlier.rgba[src..src + 4]);
                } else {
                    later.rgba[dest..dest + 4].copy_from_slice(&[220, 214, 200, 255]);
                }
            }
        }
        assert!(measure_advance(&earlier, &later, &window(80.0, 32.0, 11.0)).is_err());
    }

    #[test]
    fn refine_keeps_a_guess_near_the_advance() {
        let (earlier, later) = paper_with_holes(80, 32, 11);
        let refined = refine_advance(&earlier, &later, &window(80.0, 32.0, 11.0), 9.0).unwrap();
        assert!((refined - 11.0).abs() < 1.5, "{refined}");
    }

    #[test]
    fn median_advance_takes_the_middle_pair() {
        let mut values = [12.0, 9.0, 10.0, 11.0, 40.0];
        let (median, min, max) = median_advance(&mut values).unwrap();
        assert_eq!(median, 11.0);
        assert_eq!(min, 9.0);
        assert_eq!(max, 40.0);
    }
}
