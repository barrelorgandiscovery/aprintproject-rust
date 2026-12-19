//! `.instrumentbundle` files: a zip with `instrument.properties`, one `.scale`,
//! and the sample files named by the Java studio.

use crate::{InstalledInstrument, RepoError};
use aprint_kernel::Instrument;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

/// One WAV or drum sample stored in an `.instrumentbundle`.
///
/// The file name is the Java layout
/// `{group}_{first}_{last}_{hex}_{loopStart}_{loopEnd}_{root}.wav`,
/// or `{midi}_{hex}_{loopStart}_{loopEnd}.drumwav` for percussion.
#[derive(Debug, Clone)]
pub struct InstrumentSample {
    /// Display name. The bundle stores it as the Java hex token in the file name.
    pub name: String,
    pub group: String,
    pub key_lo: u8,
    pub key_hi: u8,
    pub root: u8,
    pub loop_start: i64,
    pub loop_end: i64,
    pub drum: bool,
    /// A cleared mapping stays in the editor and is omitted from the next save.
    pub mapped: bool,
    pub bytes: Vec<u8>,
}

/// JPEG stored as `image.jpg` in the bundle. `Ok(None)` when the bundle has no picture.
pub(crate) fn read_bundle_picture(path: &Path) -> Result<Option<Vec<u8>>, RepoError> {
    let file = File::open(path)
        .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))?;
    read_bundle_picture_from(file, &path.display().to_string())
}

/// JPEG stored as `image.jpg` in bundle bytes. `Ok(None)` when the bundle has no picture.
pub fn read_bundle_picture_bytes(bytes: &[u8], label: &str) -> Result<Option<Vec<u8>>, RepoError> {
    read_bundle_picture_from(Cursor::new(bytes), label)
}

fn read_bundle_picture_from<R: Read + Seek>(
    reader: R,
    label: &str,
) -> Result<Option<Vec<u8>>, RepoError> {
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry_file_name(entry.name()).to_string();
        if !name.eq_ignore_ascii_case("image.jpg") {
            continue;
        }
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|err| RepoError::Message(format!("reading {name} in {label}: {err}")))?;
        return Ok(Some(bytes));
    }
    Ok(None)
}

pub(crate) fn read_bundle_samples(path: &Path) -> Result<Vec<InstrumentSample>, RepoError> {
    let file = File::open(path)
        .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))?;
    read_bundle_samples_from(file, &path.display().to_string())
}

/// WAV and drum samples inside bundle bytes.
pub fn read_bundle_samples_bytes(
    bytes: &[u8],
    label: &str,
) -> Result<Vec<InstrumentSample>, RepoError> {
    read_bundle_samples_from(Cursor::new(bytes), label)
}

fn read_bundle_samples_from<R: Read + Seek>(
    reader: R,
    label: &str,
) -> Result<Vec<InstrumentSample>, RepoError> {
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;
    let mut samples = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry_file_name(entry.name()).to_string();
        let Some(parsed) = parse_sample_name(&name) else {
            continue;
        };
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|err| RepoError::Message(format!("reading {name} in {label}: {err}")))?;
        samples.push(InstrumentSample {
            name: parsed.name,
            group: parsed.group,
            key_lo: parsed.key_lo,
            key_hi: parsed.key_hi,
            root: parsed.root,
            loop_start: parsed.loop_start,
            loop_end: parsed.loop_end,
            drum: parsed.drum,
            mapped: true,
            bytes,
        });
    }
    Ok(samples)
}

pub(crate) struct ParsedSample {
    pub(crate) name: String,
    pub(crate) group: String,
    pub(crate) key_lo: u8,
    pub(crate) key_hi: u8,
    pub(crate) root: u8,
    pub(crate) loop_start: i64,
    pub(crate) loop_end: i64,
    pub(crate) drum: bool,
}

pub(crate) fn parse_sample_name(file_name: &str) -> Option<ParsedSample> {
    let file_name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let lower = file_name.to_ascii_lowercase();
    let (stem, drum) = if let Some(stripped) = lower.strip_suffix(".drumwav") {
        (&file_name[..stripped.len()], true)
    } else {
        let stripped = lower.strip_suffix(".wav")?;
        (&file_name[..stripped.len()], false)
    };
    let parts: Vec<&str> = stem.split('_').collect();
    if drum {
        if parts.len() < 4 {
            return None;
        }
        let midi = parts[0].parse::<u8>().ok()?;
        let loop_start = parts[parts.len() - 2].parse::<i64>().ok()?;
        let loop_end = parts[parts.len() - 1].parse::<i64>().ok()?;
        let token = parts[1..parts.len() - 2].join("_");
        return Some(ParsedSample {
            name: crate::document::name_from_token(&token),
            group: String::new(),
            key_lo: midi,
            key_hi: midi,
            root: midi,
            loop_start,
            loop_end,
            drum: true,
        });
    }
    if parts.len() < 7 {
        return None;
    }
    let root = parts[parts.len() - 1].parse::<u8>().ok()?;
    let loop_end = parts[parts.len() - 2].parse::<i64>().ok()?;
    let loop_start = parts[parts.len() - 3].parse::<i64>().ok()?;
    let token = parts[3..parts.len() - 3].join("_");
    let last = parts[2].parse::<u8>().ok()?;
    let first = parts[1].parse::<u8>().ok()?;
    let (key_lo, key_hi) = if first <= last {
        (first, last)
    } else {
        (last, first)
    };
    Some(ParsedSample {
        name: crate::document::name_from_token(&token),
        group: parts[0].to_string(),
        key_lo,
        key_hi,
        root,
        loop_start,
        loop_end,
        drum: false,
    })
}

pub(crate) fn is_instrument_bundle(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("instrumentbundle"))
}

pub(crate) fn collect_bundles(
    root: &Path,
    found: &mut Vec<InstalledInstrument>,
) -> Result<(), RepoError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_file() && is_instrument_bundle(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    for path in paths {
        found.push(read_bundle(&path)?);
    }
    Ok(())
}

fn read_bundle(path: &Path) -> Result<InstalledInstrument, RepoError> {
    let file = File::open(path)
        .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))?;
    let fallback = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "instrument".to_string());
    read_bundle_from(
        file,
        &path.display().to_string(),
        fallback,
        Some(PathBuf::from(path)),
    )
}

/// Reads one `.instrumentbundle` from bytes. `file_name` is stored as the bundle path.
pub fn read_bundle_bytes(file_name: &str, bytes: &[u8]) -> Result<InstalledInstrument, RepoError> {
    let fallback = Path::new(file_name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "instrument".to_string());
    read_bundle_from(
        Cursor::new(bytes),
        file_name,
        fallback,
        Some(PathBuf::from(file_name)),
    )
}

fn read_bundle_from<R: Read + Seek>(
    reader: R,
    label: &str,
    fallback: String,
    bundle_path: Option<PathBuf>,
) -> Result<InstalledInstrument, RepoError> {
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;

    let mut properties = None;
    let mut scales = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| RepoError::Message(format!("reading bundle {label}: {err}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry_file_name(entry.name()).to_string();
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|err| RepoError::Message(format!("reading {name} in {label}: {err}")))?;
        if name.eq_ignore_ascii_case("instrument.properties") {
            properties = Some(bytes);
        } else if extension_is(&name, "scale") {
            scales.push((name, bytes));
        }
    }

    scales.sort_by(|left, right| left.0.cmp(&right.0));
    let Some((_, scale_bytes)) = scales.first() else {
        return Err(RepoError::Message(format!("{label} has no scale")));
    };
    let scale_text = decode_text(scale_bytes);
    let scale = aprint_formats::read_gamme(&scale_text)
        .map_err(|err| RepoError::Message(format!("{label}: {err}")))?;

    let props = properties
        .as_deref()
        .map(java_properties)
        .unwrap_or_default();
    let name = props
        .get("name")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback);
    let description = props
        .get("description")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    Ok(InstalledInstrument {
        instrument: Instrument {
            name,
            scale,
            soundfont_id: None,
            description,
        },
        soundfont_path: None,
        bundle_path,
    })
}

pub(crate) fn entry_file_name(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

pub(crate) fn extension_is(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8(bytes.to_vec())
        .unwrap_or_else(|_| bytes.iter().copied().map(char::from).collect())
}

/// Java `Properties.load`: Latin-1, with `\uXXXX` and line continuation.
pub(crate) fn java_properties(bytes: &[u8]) -> BTreeMap<String, String> {
    let text: String = bytes.iter().copied().map(char::from).collect();
    let mut map = BTreeMap::new();
    for line in logical_lines(&text) {
        let line = line.trim_start_matches([' ', '\t', '\u{c}']);
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let (key, value) = split_property(line);
        let key = unescape(key);
        if key.is_empty() {
            continue;
        }
        map.insert(key, unescape(value));
    }
    map
}

fn logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut buf = String::new();
    let mut continued = false;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if continued {
            buf.push_str(raw.trim_start_matches([' ', '\t', '\u{c}']));
        } else if !buf.is_empty() {
            lines.push(std::mem::take(&mut buf));
            buf = raw.to_string();
        } else {
            buf = raw.to_string();
        }
        if ends_with_continuation(&buf) {
            buf.pop();
            continued = true;
        } else {
            continued = false;
        }
    }
    if !buf.is_empty() {
        lines.push(buf);
    }
    lines
}

fn ends_with_continuation(line: &str) -> bool {
    let mut count = 0;
    for ch in line.chars().rev() {
        if ch == '\\' {
            count += 1;
        } else {
            break;
        }
    }
    count % 2 == 1
}

fn split_property(line: &str) -> (&str, &str) {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut index = 0;
    let mut escaped = false;
    while index < chars.len() {
        let (byte, ch) = chars[index];
        if escaped {
            escaped = false;
            index += 1;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            index += 1;
            continue;
        }
        if ch == '=' || ch == ':' || ch == ' ' || ch == '\t' || ch == '\u{c}' {
            let mut next = index;
            if ch == ' ' || ch == '\t' || ch == '\u{c}' {
                while next < chars.len() && matches!(chars[next].1, ' ' | '\t' | '\u{c}') {
                    next += 1;
                }
            }
            if next < chars.len() && (chars[next].1 == '=' || chars[next].1 == ':') {
                next += 1;
            }
            while next < chars.len() && matches!(chars[next].1, ' ' | '\t' | '\u{c}') {
                next += 1;
            }
            let value_at = chars.get(next).map(|(at, _)| *at).unwrap_or(line.len());
            return (&line[..byte], &line[value_at..]);
        }
        index += 1;
    }
    (line, "")
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => {
                        out.push('u');
                        out.push_str(&hex);
                    }
                }
            }
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_names_carry_the_range_the_root_and_the_loop() {
        let note = parse_sample_name("CHANT-DEFAULT_66_93_444F_5225_11914_72.wav").expect("note");
        assert_eq!(note.name, "DO");
        assert_eq!(note.group, "CHANT-DEFAULT");
        assert_eq!((note.key_lo, note.key_hi, note.root), (66, 93, 72));
        assert_eq!((note.loop_start, note.loop_end), (5225, 11914));
        assert!(!note.drum);
        let drum = parse_sample_name("36_4B696B_0_100.drumwav").expect("drum");
        assert!(drum.drum);
        assert_eq!(drum.name, "Kik");
        assert_eq!(drum.root, 36);
        assert!(parse_sample_name("instrument.properties").is_none());
    }

    #[test]
    fn properties_decode_unicode_and_continuation() {
        let text = "# comment\nname=Test 10\\:11\\:12\ndescription=ligne\\u00E9 \\\n suite\\nfin\n";
        let map = java_properties(text.as_bytes());
        assert_eq!(map.get("name").map(String::as_str), Some("Test 10:11:12"));
        assert_eq!(
            map.get("description").map(String::as_str),
            Some("ligneé suite\nfin")
        );
    }
}
