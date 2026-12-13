//! A gamme from a file or an instrument bundle, and where its holes sit on the carton.
//!
//! An inverted gamme keeps `preferredviewedinverted`. Track 0 is then the band
//! at the far edge of the picture, which is the same flip the column reader uses.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use aprint_formats::read_gamme;
use aprint_kernel::{band_rows, track_band_percent, BandKind, Hole, HoleId, Scale, TrackIndex};

use crate::hole_bounds;

/// A scale the window can offer, with the name shown in the list.
#[derive(Clone, Debug)]
pub struct StoredScale {
    pub label: String,
    pub scale: Scale,
}

/// Reads a `.gamme` or the `.scale` entry of an `.instrumentbundle`.
///
/// The file's inverted-view flag is kept. Callers flip it only when the person
/// asks, because a bundle often stores the gamme already inverted.
pub fn read_scale_path(path: &Path) -> Result<Scale> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".instrumentbundle") {
        read_bundle_scale(path)
    } else {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        read_gamme(&text).map_err(|err| anyhow!("{err}"))
    }
}

/// Gammes and instrument bundles in one folder, plus `scales/*.gamme`.
///
/// A file that cannot be read is skipped. The list is ordered by the label.
pub fn scales_in_folder(root: &Path) -> Vec<StoredScale> {
    let mut found = Vec::new();
    collect_scales(root, &mut found);
    let nested = root.join("scales");
    if nested.is_dir() {
        collect_scales(&nested, &mut found);
    }
    found.sort_by(|left, right| left.label.cmp(&right.label));
    found
}

/// Sets the inverted-view flag and leaves the rest of the gamme as it was.
pub fn set_view_inverted(scale: Scale, inverted: bool) -> Result<Scale> {
    if scale.preferred_viewed_inverted() == inverted {
        return Ok(scale);
    }
    scale
        .to_builder()
        .preferred_viewed_inverted(inverted)
        .build()
        .map_err(|err| anyhow!("{err}"))
}

/// Track whose perforation band contains this row. Later tracks win a tie.
///
/// The band is flipped when the gamme is inverted, so a click on the far edge
/// hits track 0 of an inverted scale.
pub fn track_at_row(scale: &Scale, row: u32, height: u32) -> Option<TrackIndex> {
    if height == 0 {
        return None;
    }
    let mut found = None;
    for index in 0..scale.tracks().len() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track = TrackIndex(index);
        let Some((start, end)) = track_band_percent(scale, track, BandKind::TrackWidth) else {
            continue;
        };
        let Some(rows) = band_rows(start, end, height) else {
            continue;
        };
        if row >= rows.start && row <= rows.end {
            found = Some(track);
        }
    }
    found
}

/// The topmost hole whose pixel box contains `(x, y)`.
pub fn hole_at_pixel(
    scale: &Scale,
    holes: &[(HoleId, Hole)],
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    us_per_px: f64,
) -> Option<HoleId> {
    holes.iter().rev().find_map(|(id, hole)| {
        let (x0, x1, y0, y1) = hole_bounds(hole, scale, width, height, us_per_px)?;
        (x >= x0 && x <= x1 && y >= y0 && y <= y1).then_some(*id)
    })
}

fn collect_scales(dir: &Path, found: &mut Vec<StoredScale>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy().to_ascii_lowercase();
        if !(name.ends_with(".gamme") || name.ends_with(".instrumentbundle")) {
            continue;
        }
        let Ok(scale) = read_scale_path(&path) else {
            continue;
        };
        let label = if name.ends_with(".instrumentbundle") {
            bundle_label(&path).unwrap_or_else(|| scale.name().to_string())
        } else {
            scale.name().to_string()
        };
        let label = if scale.preferred_viewed_inverted() {
            format!("{label} · inverted")
        } else {
            label
        };
        found.push(StoredScale { label, scale });
    }
}

fn read_bundle_scale(path: &Path) -> Result<Scale> {
    let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .with_context(|| format!("{} is not an instrument bundle", path.display()))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .with_context(|| format!("reading zip entry {index}"))?;
        let name = entry.name().to_ascii_lowercase();
        if !name.ends_with(".scale") {
            continue;
        }
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .with_context(|| format!("reading the gamme in {}", path.display()))?;
        return read_gamme(&text).map_err(|err| anyhow!("{err}"));
    }
    anyhow::bail!("{} has no gamme", path.display())
}

fn bundle_label(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    for index in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if !entry
            .name()
            .to_ascii_lowercase()
            .ends_with("instrument.properties")
        {
            continue;
        }
        let mut text = String::new();
        if entry.read_to_string(&mut text).is_err() {
            continue;
        }
        for line in text.lines() {
            let Some(value) = line.trim().strip_prefix("name=") else {
                continue;
            };
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_formats::write_gamme;
    use aprint_kernel::{Mm, ScaleBuilder, TimeUs, TrackDef};
    use std::io::Write;

    fn two_tracks(inverted: bool) -> Scale {
        ScaleBuilder::new("two")
            .width(Mm(100.0))
            .first_track_axis(Mm(20.0))
            .track_width(Mm(10.0))
            .intertrack(Mm(40.0))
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
            .unwrap()
    }

    #[test]
    fn an_inverted_gamme_puts_track_zero_on_the_far_edge() {
        let upright = two_tracks(false);
        let inverted = two_tracks(true);
        assert_eq!(track_at_row(&upright, 20, 100), Some(TrackIndex(0)));
        assert_eq!(track_at_row(&inverted, 20, 100), None);
        assert_eq!(track_at_row(&inverted, 80, 100), Some(TrackIndex(0)));
        assert_eq!(track_at_row(&inverted, 40, 100), Some(TrackIndex(1)));
    }

    #[test]
    fn a_bundle_keeps_the_inverted_flag_from_its_gamme() {
        let dir = std::env::temp_dir().join(format!(
            "aprint-scale-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let scale = two_tracks(true);
        let gamme = write_gamme(&scale).unwrap();
        let bundle = dir.join("organ.instrumentbundle");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&bundle).unwrap());
        writer
            .start_file(
                "instrument.properties",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(b"# comment\nname=Organ\n").unwrap();
        writer
            .start_file("organ.scale", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(gamme.as_bytes()).unwrap();
        writer.finish().unwrap();

        let loaded = read_scale_path(&bundle).unwrap();
        assert!(loaded.preferred_viewed_inverted());
        let listed = scales_in_folder(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].label, "Organ · inverted");
        assert!(listed[0].scale.preferred_viewed_inverted());
        let _ = std::fs::remove_dir_all(&dir);

        let hole = Hole::new(TrackIndex(0), TimeUs(0), TimeUs(1_000));
        let id = HoleId(1);
        let hit = hole_at_pixel(&loaded, &[(id, hole)], 0, 80, 100, 100, 1_000.0);
        assert_eq!(hit, Some(id));
        let miss = hole_at_pixel(&loaded, &[(id, hole)], 0, 20, 100, 100, 1_000.0);
        assert_eq!(miss, None);

        let book_path = dir.join("tune.book");
        crate::save_book(&book_path, &loaded, "tune", &[hole]).unwrap();
        let book = crate::load_book_file(&book_path).unwrap();
        assert!(book.scale().preferred_viewed_inverted());
        assert_eq!(book.holes().len(), 1);
        assert_eq!(book.holes()[0].1.track, TrackIndex(0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
