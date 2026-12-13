//! Editable instrument bundle: name, scale, samples, picture, and scripts.
//!
//! Reading and writing use the Java zip layout. A sample's file name carries
//! the pipe-stop key, the MIDI range, the hex-encoded sample name, the loop,
//! and the root note. Saving writes `.gamme` version 6 into the `.scale` entry.

use crate::bundle::{
    self, decode_text, entry_file_name, extension_is, java_properties, InstrumentSample,
};
use crate::RepoError;
use aprint_kernel::Scale;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Import or MIDI-export script stored in the bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptKind {
    Import,
    Export,
}

/// One Groovy script from the bundle. The file name is the hex of `name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentScript {
    pub name: String,
    pub kind: ScriptKind,
    pub content: String,
}

/// One `.instrumentbundle` opened for editing.
///
/// Samples with `mapped == false` stay in this document and are left out of
/// the next save, which is how a cleared range disappears from the file.
#[derive(Debug, Clone)]
pub struct InstrumentDocument {
    pub name: String,
    pub description: String,
    pub scale: Scale,
    pub samples: Vec<InstrumentSample>,
    pub picture: Option<Vec<u8>>,
    pub scripts: Vec<InstrumentScript>,
    /// Properties other than `name`, `description`, and `version`.
    pub extra_properties: BTreeMap<String, String>,
    /// Zip entries that are not the scale, the samples, the picture, or a script.
    pub extra_files: Vec<(String, Vec<u8>)>,
}

impl InstrumentDocument {
    /// A one-note scale and no samples, ready for Save as.
    pub fn blank() -> Self {
        Self {
            name: "New instrument".into(),
            description: String::new(),
            scale: Scale::default(),
            samples: Vec::new(),
            picture: None,
            scripts: Vec::new(),
            extra_properties: BTreeMap::new(),
            extra_files: Vec::new(),
        }
    }
}

/// Pipe-stop keys a sample can belong to, in scale order.
///
/// `DEFAULT`, then each group as `{group}-DEFAULT`, then each
/// register-controlled stop as `{group}-{stop}`.
pub fn sound_group_keys(scale: &Scale) -> Vec<String> {
    let mut keys = vec!["DEFAULT".to_string()];
    for group in scale.pipe_stops() {
        if group.name.is_empty() {
            continue;
        }
        keys.push(format!("{}-DEFAULT", group.name));
        for stop in &group.stops {
            if stop.register_controlled && !stop.name.is_empty() {
                keys.push(format!("{}-{}", group.name, stop.name));
            }
        }
    }
    keys
}

/// Reads every entry the editor can show or write back.
pub fn read_instrument_document(path: &Path) -> Result<InstrumentDocument, RepoError> {
    let file = File::open(path)
        .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| RepoError::Message(format!("reading bundle {}: {err}", path.display())))?;

    let mut properties = None;
    let mut scales = Vec::new();
    let mut samples = Vec::new();
    let mut picture = None;
    let mut scripts = Vec::new();
    let mut extra_files = Vec::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|err| {
            RepoError::Message(format!("reading bundle {}: {err}", path.display()))
        })?;
        if entry.is_dir() {
            continue;
        }
        let name = entry_file_name(entry.name()).to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|err| {
            RepoError::Message(format!("reading {name} in {}: {err}", path.display()))
        })?;
        classify_entry(
            &name,
            bytes,
            &mut properties,
            &mut scales,
            &mut samples,
            &mut picture,
            &mut scripts,
            &mut extra_files,
        );
    }

    scales.sort_by(|left, right| left.0.cmp(&right.0));
    let Some((_, scale_bytes)) = scales.into_iter().next() else {
        return Err(RepoError::Message(format!(
            "{} has no scale",
            path.display()
        )));
    };
    let scale = aprint_formats::read_gamme(&decode_text(&scale_bytes))
        .map_err(|err| RepoError::Message(format!("{}: {err}", path.display())))?;

    let mut props = properties
        .as_deref()
        .map(java_properties)
        .unwrap_or_default();
    let fallback = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "instrument".to_string());
    let name = props
        .remove("name")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback);
    let description = props
        .remove("description")
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    props.remove("version");

    Ok(InstrumentDocument {
        name,
        description,
        scale,
        samples,
        picture,
        scripts,
        extra_properties: props,
        extra_files,
    })
}

/// Writes `doc` as a `.instrumentbundle`. An existing file at `path` is replaced
/// only after the zip has been written.
pub fn write_instrument_document(path: &Path, doc: &InstrumentDocument) -> Result<(), RepoError> {
    if doc.name.trim().is_empty() {
        return Err(RepoError::Message(
            "the instrument name is empty".to_string(),
        ));
    }
    let scale_text = aprint_formats::write_gamme(&doc.scale)
        .map_err(|err| RepoError::Message(err.to_string()))?;
    let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty());
    if let Some(dir) = parent {
        fs::create_dir_all(dir)?;
    }
    let tmp_name = format!(
        ".{}.part",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "instrument.instrumentbundle".into())
    );
    let tmp_path = path.with_file_name(tmp_name);
    let write_result = (|| {
        let file = File::create(&tmp_path)?;
        let mut zip = ZipWriter::new(file);
        let mut used = HashSet::new();
        add_stored(
            &mut zip,
            &mut used,
            "instrument.properties",
            &encode_properties(doc),
        )?;
        add_stored(
            &mut zip,
            &mut used,
            &format!("{}.scale", physical_name(doc.scale.name())),
            scale_text.as_bytes(),
        )?;
        for sample in &doc.samples {
            if sample.drum || !sample.mapped {
                continue;
            }
            add_sample(&mut zip, &mut used, sample)?;
        }
        for sample in &doc.samples {
            if !sample.drum {
                continue;
            }
            add_sample(&mut zip, &mut used, sample)?;
        }
        if let Some(picture) = &doc.picture {
            add_stored(&mut zip, &mut used, "image.jpg", picture)?;
        }
        for script in &doc.scripts {
            let extension = match script.kind {
                ScriptKind::Import => "groovyimporterscripts",
                ScriptKind::Export => "groovyexporterscripts",
            };
            let name = unique_entry(&mut used, &format!("{}.{extension}", to_hex(&script.name)));
            add_bytes(&mut zip, &name, script.content.as_bytes())?;
        }
        for (name, bytes) in &doc.extra_files {
            if used.contains(name) {
                continue;
            }
            add_stored(&mut zip, &mut used, name, bytes)?;
        }
        zip.finish()
            .map_err(|err| RepoError::Message(format!("writing {}: {err}", path.display())))?;
        fs::rename(&tmp_path, path).map_err(|err| {
            RepoError::Message(format!(
                "replacing {} with the new bundle: {err}",
                path.display()
            ))
        })?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_result
}

fn classify_entry(
    name: &str,
    bytes: Vec<u8>,
    properties: &mut Option<Vec<u8>>,
    scales: &mut Vec<(String, Vec<u8>)>,
    samples: &mut Vec<InstrumentSample>,
    picture: &mut Option<Vec<u8>>,
    scripts: &mut Vec<InstrumentScript>,
    extra_files: &mut Vec<(String, Vec<u8>)>,
) {
    let lower = name.to_ascii_lowercase();
    if lower == "instrument.properties" {
        *properties = Some(bytes);
        return;
    }
    if extension_is(name, "scale") {
        scales.push((name.to_string(), bytes));
        return;
    }
    if lower == "image.jpg" {
        *picture = Some(bytes);
        return;
    }
    if lower.ends_with(".groovyimporterscripts") || lower.ends_with(".groovyexporterscripts") {
        let kind = if lower.ends_with(".groovyexporterscripts") {
            ScriptKind::Export
        } else {
            ScriptKind::Import
        };
        let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
        scripts.push(InstrumentScript {
            name: name_from_token(stem),
            kind,
            content: String::from_utf8_lossy(&bytes).into_owned(),
        });
        return;
    }
    if extension_is(name, "wav") || extension_is(name, "drumwav") {
        if let Some(parsed) = bundle::parse_sample_name(name) {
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
            return;
        }
    }
    extra_files.push((name.to_string(), bytes));
}

fn add_sample(
    zip: &mut ZipWriter<File>,
    used: &mut HashSet<String>,
    sample: &InstrumentSample,
) -> Result<(), RepoError> {
    if sample.group.contains(['/', '\\', '_']) && !sample.drum {
        return Err(RepoError::Message(format!(
            "sample group {} cannot be stored in a bundle file name",
            sample.group
        )));
    }
    let mut label = if sample.name.trim().is_empty() {
        "sample".to_string()
    } else {
        sample.name.clone()
    };
    let entry = loop {
        let candidate = sample_entry_name(sample, &label);
        if !used.contains(&candidate) {
            used.insert(candidate.clone());
            break candidate;
        }
        label = format!("{label}.");
    };
    add_bytes(zip, &entry, &sample.bytes)
}

fn sample_entry_name(sample: &InstrumentSample, name: &str) -> String {
    let token = to_hex(name);
    if sample.drum {
        format!(
            "{}_{}_{}_{}.drumwav",
            sample.root, token, sample.loop_start, sample.loop_end
        )
    } else {
        format!(
            "{}_{}_{}_{}_{}_{}_{}.wav",
            sample.group,
            sample.key_lo,
            sample.key_hi,
            token,
            sample.loop_start,
            sample.loop_end,
            sample.root
        )
    }
}

fn add_stored(
    zip: &mut ZipWriter<File>,
    used: &mut HashSet<String>,
    name: &str,
    bytes: &[u8],
) -> Result<(), RepoError> {
    let name = unique_entry(used, name);
    add_bytes(zip, &name, bytes)
}

fn unique_entry(used: &mut HashSet<String>, name: &str) -> String {
    if used.insert(name.to_string()) {
        return name.to_string();
    }
    let (stem, ext) = name
        .rsplit_once('.')
        .map(|(stem, ext)| (stem.to_string(), format!(".{ext}")))
        .unwrap_or_else(|| (name.to_string(), String::new()));
    let mut index = 2;
    loop {
        let candidate = format!("{stem}_{index}{ext}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

fn add_bytes(zip: &mut ZipWriter<File>, name: &str, bytes: &[u8]) -> Result<(), RepoError> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(name, options)
        .map_err(|err| RepoError::Message(format!("writing {name}: {err}")))?;
    zip.write_all(bytes)?;
    Ok(())
}

fn encode_properties(doc: &InstrumentDocument) -> Vec<u8> {
    let mut text = String::from("#instrument properties\n");
    push_property(&mut text, "name", doc.name.trim());
    if !doc.description.is_empty() {
        push_property(&mut text, "description", &doc.description);
    }
    push_property(&mut text, "version", "1");
    for (key, value) in &doc.extra_properties {
        if key == "name" || key == "description" || key == "version" || key.is_empty() {
            continue;
        }
        push_property(&mut text, key, value);
    }
    text.into_bytes()
}

fn push_property(out: &mut String, key: &str, value: &str) {
    out.push_str(&escape_property(key));
    out.push('=');
    out.push_str(&escape_property(value));
    out.push('\n');
}

fn escape_property(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '=' => out.push_str("\\="),
            ':' => out.push_str("\\:"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                let value = u32::from(c);
                if value <= 0xFFFF {
                    out.push_str(&format!("\\u{value:04X}"));
                } else {
                    let shifted = value - 0x1_0000;
                    let high = 0xD800 + ((shifted >> 10) & 0x3FF);
                    let low = 0xDC00 + (shifted & 0x3FF);
                    out.push_str(&format!("\\u{high:04X}\\u{low:04X}"));
                }
            }
        }
    }
    out
}

/// Java `StringTools.convertToPhysicalName` for the `.scale` entry.
pub(crate) fn physical_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() || matches!(lower, ' ' | '-' | '.') {
            out.push(lower);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("scale");
    }
    out
}

/// Java `StringTools.toHex`: high nibble, then low nibble, of each 16-bit unit.
pub(crate) fn to_hex(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::new();
    for ch in text.encode_utf16() {
        let high = ((ch >> 4) & 0x0F) as usize;
        let low = (ch & 0x0F) as usize;
        out.push(HEX[high] as char);
        out.push(HEX[low] as char);
    }
    out
}

pub(crate) fn name_from_token(token: &str) -> String {
    from_hex(token).unwrap_or_else(|| {
        if token.is_empty() {
            "sample".to_string()
        } else {
            token.to_string()
        }
    })
}

fn from_hex(token: &str) -> Option<String> {
    if token.is_empty() || !token.len().is_multiple_of(2) {
        return None;
    }
    let bytes = token.as_bytes();
    let mut units = Vec::with_capacity(token.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = hex_value(bytes[index])?;
        let low = hex_value(bytes[index + 1])?;
        units.push(u16::from(high) * 16 + u16::from(low));
        index += 2;
    }
    String::from_utf16(&units).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Group keys from the scale, plus any sample key the scale no longer names.
pub fn editor_sound_groups(scale: &Scale, samples: &[InstrumentSample]) -> Vec<String> {
    let mut keys = sound_group_keys(scale);
    for sample in samples {
        if sample.drum || sample.group.is_empty() {
            continue;
        }
        if !keys.iter().any(|key| key == &sample.group) {
            keys.push(sample.group.clone());
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_data_dir;
    use aprint_kernel::{Constraint, Mm, PipeStop, PipeStopGroup, ScaleBuilder, TrackDef};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "aprint-bundle-{name}-{}-{nanos}.instrumentbundle",
            std::process::id()
        ))
    }

    fn organ_scale() -> Scale {
        ScaleBuilder::new("Gamme par défaut")
            .width(Mm(120.0))
            .first_track_axis(Mm(6.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(60.0)
            .tracks(vec![
                TrackDef::Note {
                    midi: 60,
                    pipe_stop_group: Some("CHANT".into()),
                },
                TrackDef::Percussion {
                    midi: 36,
                    delay: Some(Mm(1.0)),
                    length: Some(Mm(4.0)),
                },
            ])
            .pipe_stops(vec![PipeStopGroup {
                name: "CHANT".into(),
                stops: vec![
                    PipeStop {
                        name: "FLUTE".into(),
                        register_controlled: true,
                    },
                    PipeStop {
                        name: "BOURDON".into(),
                        register_controlled: false,
                    },
                ],
            }])
            .constraint(Constraint::MinimumHoleLength(Mm(5.0)))
            .build()
            .expect("scale")
    }

    #[test]
    fn sound_groups_follow_the_scale_and_skip_uncontrolled_stops() {
        let keys = sound_group_keys(&organ_scale());
        assert_eq!(
            keys,
            vec![
                "DEFAULT".to_string(),
                "CHANT-DEFAULT".to_string(),
                "CHANT-FLUTE".to_string(),
            ]
        );
    }

    #[test]
    fn physical_name_matches_the_java_scale_entry() {
        assert_eq!(physical_name("Gamme par défaut"), "gamme par d_faut");
        assert_eq!(to_hex("DO"), "444F");
        assert_eq!(name_from_token("444F"), "DO");
    }

    #[test]
    fn save_and_load_keep_the_scale_the_samples_and_the_scripts() {
        let path = temp_path("round");
        let mut doc = InstrumentDocument::blank();
        doc.name = "Test 10:11:12".into();
        doc.description = "ligneé\nsuite".into();
        doc.scale = organ_scale();
        doc.picture = Some(vec![0xFF, 0xD8, 0xFF, 1, 2, 3]);
        doc.scripts.push(InstrumentScript {
            name: "Lecture MIDI".into(),
            kind: ScriptKind::Import,
            content: "vb\n".into(),
        });
        doc.samples.push(InstrumentSample {
            name: "Do".into(),
            group: "CHANT-FLUTE".into(),
            key_lo: 60,
            key_hi: 72,
            root: 65,
            loop_start: -1,
            loop_end: -1,
            drum: false,
            mapped: true,
            bytes: b"RIFF-flute".to_vec(),
        });
        doc.samples.push(InstrumentSample {
            name: "dropped".into(),
            group: "DEFAULT".into(),
            key_lo: 40,
            key_hi: 50,
            root: 40,
            loop_start: -1,
            loop_end: -1,
            drum: false,
            mapped: false,
            bytes: b"RIFF-hidden".to_vec(),
        });
        doc.samples.push(InstrumentSample {
            name: "Kik".into(),
            group: String::new(),
            key_lo: 36,
            key_hi: 36,
            root: 36,
            loop_start: 0,
            loop_end: 100,
            drum: true,
            mapped: true,
            bytes: b"RIFF-drum".to_vec(),
        });
        doc.extra_files.push(("notes.txt".into(), b"keep".to_vec()));

        write_instrument_document(&path, &doc).expect("write");
        let loaded = read_instrument_document(&path).expect("read");
        let _ = fs::remove_file(&path);

        assert_eq!(loaded.name, "Test 10:11:12");
        assert_eq!(loaded.description, "ligneé\nsuite");
        assert_eq!(loaded.scale, doc.scale);
        assert_eq!(
            loaded.picture.as_deref(),
            Some(&[0xFF, 0xD8, 0xFF, 1, 2, 3][..])
        );
        assert_eq!(loaded.scripts.len(), 1);
        assert_eq!(loaded.scripts[0].name, "Lecture MIDI");
        assert_eq!(loaded.scripts[0].kind, ScriptKind::Import);
        assert_eq!(loaded.scripts[0].content, "vb\n");
        assert_eq!(loaded.samples.len(), 2);
        let flute = loaded
            .samples
            .iter()
            .find(|sample| sample.name == "Do")
            .expect("flute");
        assert_eq!(flute.group, "CHANT-FLUTE");
        assert_eq!((flute.key_lo, flute.key_hi, flute.root), (60, 72, 65));
        assert_eq!((flute.loop_start, flute.loop_end), (-1, -1));
        assert_eq!(flute.bytes, b"RIFF-flute");
        let drum = loaded
            .samples
            .iter()
            .find(|sample| sample.drum)
            .expect("drum");
        assert_eq!(drum.name, "Kik");
        assert_eq!(drum.bytes, b"RIFF-drum");
        assert!(loaded
            .extra_files
            .iter()
            .any(|(name, bytes)| name == "notes.txt" && bytes == b"keep"));
    }

    #[test]
    fn shipped_bundles_open_with_their_names_and_scripts() {
        let root = repository_data_dir();
        let ariston =
            read_instrument_document(&root.join("ariston_24_touches_-233902281.instrumentbundle"))
                .expect("ariston");
        assert_eq!(ariston.name, "Ariston 24 touches");
        assert!(ariston.description.to_lowercase().contains("ariston"));
        assert_eq!(ariston.scale.name(), "Gamme par défaut");
        assert_eq!(ariston.samples.len(), 1);
        assert_eq!(ariston.samples[0].name, "Do Anche thibouville");
        assert!(ariston.picture.is_none());

        let jazz = read_instrument_document(
            &root.join("84_limonaire_jazzbandophone_-1301175995.instrumentbundle"),
        )
        .expect("jazz");
        assert!(jazz
            .scripts
            .iter()
            .any(|script| script.name == "Lecture Machine MIDI"
                && script.content.contains("MidiNote")));
        assert!(jazz
            .samples
            .iter()
            .any(|sample| sample.group == "CHANT-DEFAULT"));
    }
}
