//! Repository folder.
//!
//! Layout:
//! - `*.instrumentbundle` files in the folder (one zip per instrument)
//! - `scales/*.gamme` and `*.gamme` files directly in the folder
//! - `instruments/<name>/scale.gamme` plus an optional `bank.sf2`
//! - `scripts/*.lua` for book scripts the book window runs
//! - `tools/*.lua` for Lua canvas tools the book window loads
//! - `transformations/` for scale-to-scale processes
//!
//! [`repository_data_dir`] is the project folder of bundles copied from an
//! existing studio, used by tests.

mod bundle;
mod document;
mod error;
mod memory;

use aprint_kernel::{Instrument, Scale};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub use bundle::{
    read_bundle_bytes, read_bundle_picture_bytes, read_bundle_samples_bytes, InstrumentSample,
};
pub use document::{
    editor_sound_groups, read_instrument_document, sound_group_keys, write_instrument_document,
    InstrumentDocument, InstrumentScript, ScriptKind,
};
pub use error::RepoError;
pub use memory::MemoryLibrary;

const DEMO_GAMME: &str = include_str!("../assets/demo.gamme");

/// An instrument read from the repository.
///
/// `bundle_path` is set when the instrument came from a `.instrumentbundle`.
/// `soundfont_path` is set when a directory instrument has `bank.sf2`.
#[derive(Debug, Clone)]
pub struct InstalledInstrument {
    pub instrument: Instrument,
    pub soundfont_path: Option<PathBuf>,
    pub bundle_path: Option<PathBuf>,
}

/// `data/repository` in this project: a flat folder of existing `.instrumentbundle` files.
pub fn repository_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/repository")
}

/// The personal folder.
pub struct Library {
    root: PathBuf,
}

impl Library {
    /// Opens `root`, creating it when it is missing.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, RepoError> {
        let root = root.into();
        if root.exists() && !root.is_dir() {
            return Err(RepoError::Message(format!(
                "{} is not a directory",
                root.display()
            )));
        }
        fs::create_dir_all(&root)?;
        if !contains_instrument_bundle(&root)? {
            for name in ["scales", "instruments", "scripts", "transformations"] {
                fs::create_dir_all(root.join(name))?;
            }
        }
        Ok(Self { root })
    }

    /// Opens an existing folder and does not create directories.
    pub fn read(root: impl Into<PathBuf>) -> Result<Self, RepoError> {
        let root = root.into();
        if !root.is_dir() {
            return Err(RepoError::Message(format!(
                "{} is not a directory",
                root.display()
            )));
        }
        Ok(Self { root })
    }

    /// Files stored as scripts or transformations, in path order.
    pub fn processes(&self) -> Result<Vec<PathBuf>, RepoError> {
        let mut found = Vec::new();
        for name in ["scripts", "transformations"] {
            collect_files(&self.root.join(name), &mut found)?;
        }
        found.sort();
        Ok(found)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Scales from `scales/*.gamme` and from `*.gamme` files in the folder root.
    ///
    /// A path that shows up twice (for example a symlink) is listed once.
    /// Instrument scales are not included.
    pub fn scales(&self) -> Result<Vec<Scale>, RepoError> {
        let mut paths = Vec::new();
        collect_gamme_files(&self.root, &mut paths)?;
        let scales_dir = self.root.join("scales");
        if scales_dir.is_dir() {
            collect_gamme_files(&scales_dir, &mut paths)?;
        }
        let mut seen = HashSet::new();
        let mut unique = Vec::new();
        for path in paths {
            let key = path.canonicalize().unwrap_or_else(|_| path.clone());
            if seen.insert(key) {
                unique.push(path);
            }
        }
        unique.sort();
        let mut scales = Vec::with_capacity(unique.len());
        for path in unique {
            scales.push(read_scale_file(&path)?);
        }
        Ok(scales)
    }

    /// Instruments from `*.instrumentbundle` in the folder and from
    /// `instruments/<directory>/`.
    ///
    /// A bundle's name and description come from `instrument.properties`.
    /// Its scale is the `.scale` entry. A directory instrument's name is the
    /// directory name, and `soundfont_id` is that name when `bank.sf2` is present.
    pub fn instruments(&self) -> Result<Vec<InstalledInstrument>, RepoError> {
        let mut found = Vec::new();
        collect_directory_instruments(&self.root, &mut found)?;
        bundle::collect_bundles(&self.root, &mut found)?;
        found.sort_by(|left, right| {
            left.instrument
                .name
                .cmp(&right.instrument.name)
                .then_with(|| instrument_sort_key(left).cmp(&instrument_sort_key(right)))
        });
        Ok(found)
    }

    /// Reads `bank.sf2` for an instrument. `Ok(None)` when the instrument has no font.
    pub fn read_soundfont(
        &self,
        instrument: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, RepoError> {
        let Some(path) = instrument.soundfont_path.as_ref() else {
            return Ok(None);
        };
        let root = self.root.canonicalize()?;
        let full = path.canonicalize().map_err(|err| {
            RepoError::Message(format!("reading soundfont {}: {err}", path.display()))
        })?;
        if !full.starts_with(&root) {
            return Err(RepoError::Message(format!(
                "soundfont {} is outside the library",
                path.display()
            )));
        }
        Ok(Some(fs::read(&full)?))
    }

    /// WAV and drum samples inside the instrument's `.instrumentbundle`.
    ///
    /// A directory instrument, or a bundle with no samples, yields an empty list.
    /// The book’s preferred instrument is this bundle’s `name`, stored as
    /// `DesignedInstrumentName`.
    pub fn read_samples(
        &self,
        instrument: &InstalledInstrument,
    ) -> Result<Vec<InstrumentSample>, RepoError> {
        let Some(path) = instrument.bundle_path.as_ref() else {
            return Ok(Vec::new());
        };
        let root = self.root.canonicalize()?;
        let full = path.canonicalize().map_err(|err| {
            RepoError::Message(format!("reading bundle {}: {err}", path.display()))
        })?;
        if !full.starts_with(&root) {
            return Err(RepoError::Message(format!(
                "bundle {} is outside the library",
                path.display()
            )));
        }
        bundle::read_bundle_samples(&full)
    }

    /// JPEG stored as `image.jpg` in the instrument's `.instrumentbundle`.
    ///
    /// A directory instrument, or a bundle with no picture, yields `Ok(None)`.
    pub fn read_picture(
        &self,
        instrument: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, RepoError> {
        let Some(path) = instrument.bundle_path.as_ref() else {
            return Ok(None);
        };
        let root = self.root.canonicalize()?;
        let full = path.canonicalize().map_err(|err| {
            RepoError::Message(format!("reading bundle {}: {err}", path.display()))
        })?;
        if !full.starts_with(&root) {
            return Err(RepoError::Message(format!(
                "bundle {} is outside the library",
                path.display()
            )));
        }
        bundle::read_bundle_picture(&full)
    }

    /// Writes `scales/<name>.gamme` with [`aprint_formats::write_gamme`].
    pub fn write_scale(&self, scale: &Scale) -> Result<PathBuf, RepoError> {
        let text = aprint_formats::write_gamme(scale)
            .map_err(|err| RepoError::Message(err.to_string()))?;
        let dir = self.root.join("scales");
        fs::create_dir_all(&dir)?;
        let path = dir.join(scale_file_name(scale.name())?);
        fs::write(&path, text)?;
        Ok(path)
    }

    /// Stems of `scripts/*.lua`, in path order.
    pub fn book_scripts(&self) -> Result<Vec<String>, RepoError> {
        let dir = self.root.join("scripts");
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_file() && is_lua(&path) {
                if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
        names.sort();
        Ok(names)
    }

    /// Reads `scripts/<stem>.lua`.
    pub fn read_book_script(&self, stem: &str) -> Result<String, RepoError> {
        let path = self.script_path(stem)?;
        fs::read_to_string(&path)
            .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))
    }

    /// Writes `scripts/<stem>.lua`, creating the folder.
    pub fn write_book_script(&self, stem: &str, source: &str) -> Result<PathBuf, RepoError> {
        let path = self.script_path(stem)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, source)?;
        Ok(path)
    }

    /// Removes `scripts/<stem>.lua`.
    pub fn delete_book_script(&self, stem: &str) -> Result<(), RepoError> {
        let path = self.script_path(stem)?;
        fs::remove_file(&path)
            .map_err(|err| RepoError::Message(format!("removing {}: {err}", path.display())))
    }

    /// Moves `scripts/<from>.lua` to `scripts/<to>.lua`.
    ///
    /// When `overwrite` is false and the new name is already a script, the
    /// file stays where it is.
    pub fn rename_book_script(
        &self,
        from: &str,
        to: &str,
        overwrite: bool,
    ) -> Result<PathBuf, RepoError> {
        let from_path = self.script_path(from)?;
        let to_path = self.script_path(to)?;
        if from_path == to_path {
            return Ok(to_path);
        }
        if !from_path.is_file() {
            return Err(RepoError::Message(format!(
                "reading {}: no such script",
                from_path.display()
            )));
        }
        if to_path.exists() {
            if !overwrite {
                return Err(RepoError::Message(format!(
                    "{} already exists",
                    to_path.display()
                )));
            }
            fs::remove_file(&to_path).map_err(|err| {
                RepoError::Message(format!("removing {}: {err}", to_path.display()))
            })?;
        }
        fs::rename(&from_path, &to_path).map_err(|err| {
            RepoError::Message(format!(
                "renaming {} to {}: {err}",
                from_path.display(),
                to_path.display()
            ))
        })?;
        Ok(to_path)
    }

    fn script_path(&self, stem: &str) -> Result<PathBuf, RepoError> {
        let stem = script_stem(stem)?;
        Ok(self.root.join("scripts").join(format!("{stem}.lua")))
    }

    /// Stems of `tools/*.lua`, in path order.
    pub fn book_tools(&self) -> Result<Vec<String>, RepoError> {
        lua_stems(&self.root.join("tools"))
    }

    /// Reads `tools/<stem>.lua`.
    pub fn read_book_tool(&self, stem: &str) -> Result<String, RepoError> {
        let path = self.tool_path(stem)?;
        fs::read_to_string(&path)
            .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))
    }

    /// Writes `tools/<stem>.lua`, creating the folder.
    pub fn write_book_tool(&self, stem: &str, source: &str) -> Result<PathBuf, RepoError> {
        let path = self.tool_path(stem)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, source)?;
        Ok(path)
    }

    /// Removes `tools/<stem>.lua`.
    pub fn delete_book_tool(&self, stem: &str) -> Result<(), RepoError> {
        let path = self.tool_path(stem)?;
        fs::remove_file(&path)
            .map_err(|err| RepoError::Message(format!("removing {}: {err}", path.display())))
    }

    /// Moves `tools/<from>.lua` to `tools/<to>.lua`.
    ///
    /// When `overwrite` is false and the new name is already a tool, the
    /// file stays where it is.
    pub fn rename_book_tool(
        &self,
        from: &str,
        to: &str,
        overwrite: bool,
    ) -> Result<PathBuf, RepoError> {
        let from_path = self.tool_path(from)?;
        let to_path = self.tool_path(to)?;
        if from_path == to_path {
            return Ok(to_path);
        }
        if !from_path.is_file() {
            return Err(RepoError::Message(format!(
                "reading {}: no such tool",
                from_path.display()
            )));
        }
        if to_path.exists() {
            if !overwrite {
                return Err(RepoError::Message(format!(
                    "{} already exists",
                    to_path.display()
                )));
            }
            fs::remove_file(&to_path).map_err(|err| {
                RepoError::Message(format!("removing {}: {err}", to_path.display()))
            })?;
        }
        fs::rename(&from_path, &to_path).map_err(|err| {
            RepoError::Message(format!(
                "renaming {} to {}: {err}",
                from_path.display(),
                to_path.display()
            ))
        })?;
        Ok(to_path)
    }

    fn tool_path(&self, stem: &str) -> Result<PathBuf, RepoError> {
        let stem = script_stem(stem)?;
        Ok(self.root.join("tools").join(format!("{stem}.lua")))
    }

    /// Copies the shipped demo scale to `scales/demo.gamme`.
    pub fn restore_shipped(&self) -> Result<(), RepoError> {
        let dir = self.root.join("scales");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("demo.gamme"), DEMO_GAMME)?;
        Ok(())
    }
}

/// Keeps items whose name contains `query`.
///
/// The match is case-insensitive. An empty query returns every item.
pub fn filter_by_name<'a, T>(
    items: &'a [T],
    name_of: impl Fn(&T) -> &str,
    query: &str,
) -> Vec<&'a T> {
    let query = query.trim();
    if query.is_empty() {
        return items.iter().collect();
    }
    let query = query.to_lowercase();
    items
        .iter()
        .filter(|item| name_of(item).to_lowercase().contains(&query))
        .collect()
}

fn contains_instrument_bundle(dir: &Path) -> Result<bool, RepoError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && bundle::is_instrument_bundle(&path) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collect_directory_instruments(
    root: &Path,
    found: &mut Vec<InstalledInstrument>,
) -> Result<(), RepoError> {
    let dir = root.join("instruments");
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        return Err(RepoError::Message(format!(
            "{} is not a directory",
            dir.display()
        )));
    }
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let scale_path = entry.path().join("scale.gamme");
        if !scale_path.is_file() {
            continue;
        }
        let scale = read_scale_file(&scale_path)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let soundfont = entry.path().join("bank.sf2");
        let has_font = soundfont.is_file();
        found.push(InstalledInstrument {
            instrument: Instrument {
                name: name.clone(),
                scale,
                soundfont_id: has_font.then_some(name),
                description: None,
            },
            soundfont_path: has_font.then_some(soundfont),
            bundle_path: None,
        });
    }
    Ok(())
}

fn instrument_sort_key(item: &InstalledInstrument) -> String {
    item.bundle_path
        .as_ref()
        .or(item.soundfont_path.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_default()
}

fn collect_gamme_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), RepoError> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && is_gamme(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), RepoError> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn is_lua(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lua"))
}

fn lua_stems(dir: &Path) -> Result<Vec<String>, RepoError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && is_lua(&path) {
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    Ok(names)
}

fn script_stem(stem: &str) -> Result<&str, RepoError> {
    let stem = stem.trim();
    let allowed = stem
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-');
    if stem.is_empty() || stem == "." || stem == ".." || !allowed {
        return Err(RepoError::Message(format!("invalid script name: {stem}")));
    }
    Ok(stem)
}

fn is_gamme(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gamme"))
}

fn read_scale_file(path: &Path) -> Result<Scale, RepoError> {
    let text = fs::read_to_string(path)
        .map_err(|err| RepoError::Message(format!("reading {}: {err}", path.display())))?;
    aprint_formats::read_gamme(&text).map_err(|err| RepoError::Message(err.to_string()))
}

fn scale_file_name(name: &str) -> Result<String, RepoError> {
    let name = name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(RepoError::Message(format!("invalid scale name: {name}")));
    }
    Ok(format!("{name}.gamme"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aprint_kernel::{Mm, ScaleBuilder, TrackDef};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("aprint-repository-{}-{nanos}", std::process::id()))
    }

    fn sample_scale(name: &str) -> Scale {
        ScaleBuilder::new(name)
            .width(Mm(100.0))
            .first_track_axis(Mm(5.0))
            .track_width(Mm(2.0))
            .intertrack(Mm(3.5))
            .speed_mm_s(55.0)
            .tracks(vec![TrackDef::Note {
                midi: 60,
                pipe_stop_group: None,
            }])
            .build()
            .expect("scale")
    }

    struct TempDir(PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn write_read_filter_restore_and_instruments() {
        let temp = TempDir(temp_root());
        let library = Library::open(&temp.0).expect("open");
        assert_eq!(library.root(), temp.0.as_path());

        let written = library
            .write_scale(&sample_scale("Flute Demo"))
            .expect("write");
        assert_eq!(
            written,
            library.root().join("scales").join("Flute Demo.gamme")
        );

        let other = aprint_formats::write_gamme(&sample_scale("Other")).expect("other");
        fs::write(library.root().join("Other.gamme"), other).expect("root gamme");
        std::os::unix::fs::symlink(&written, library.root().join("alias.gamme")).expect("symlink");

        let organ_dir = library.root().join("instruments").join("Organ");
        fs::create_dir_all(&organ_dir).expect("organ dir");
        let organ_scale = aprint_formats::write_gamme(&sample_scale("inside")).expect("organ");
        fs::write(organ_dir.join("scale.gamme"), organ_scale).expect("organ scale");
        fs::write(organ_dir.join("bank.sf2"), b"SF2-bytes").expect("sf2");

        let silent_dir = library.root().join("instruments").join("NoFont");
        fs::create_dir_all(&silent_dir).expect("nofont dir");
        let silent_scale = aprint_formats::write_gamme(&sample_scale("nofont-scale")).expect("nf");
        fs::write(silent_dir.join("scale.gamme"), silent_scale).expect("nf scale");
        fs::create_dir_all(library.root().join("instruments").join("empty")).expect("empty");

        let scales = library.scales().expect("scales");
        let names: Vec<&str> = scales.iter().map(|scale| scale.name()).collect();
        assert_eq!(
            names.iter().filter(|name| **name == "Flute Demo").count(),
            1
        );
        assert!(names.contains(&"Other"));
        assert!(!names.contains(&"inside"));

        let flutes = filter_by_name(&scales, Scale::name, "FLUTE");
        assert_eq!(flutes.len(), 1);
        assert_eq!(flutes[0].name(), "Flute Demo");
        assert!(filter_by_name(&scales, Scale::name, "missing").is_empty());
        assert_eq!(
            filter_by_name(&scales, Scale::name, "  ").len(),
            scales.len()
        );

        let instruments = library.instruments().expect("instruments");
        assert_eq!(instruments.len(), 2);
        let organ = filter_by_name(&instruments, |item| &item.instrument.name, "org");
        assert_eq!(organ.len(), 1);
        assert_eq!(organ[0].instrument.name, "Organ");
        assert_eq!(organ[0].instrument.soundfont_id.as_deref(), Some("Organ"));
        assert_eq!(organ[0].instrument.description, None);
        assert_eq!(organ[0].bundle_path, None);
        let bytes = library
            .read_soundfont(organ[0])
            .expect("sf2")
            .expect("bytes");
        assert_eq!(bytes, b"SF2-bytes");

        let no_font = instruments
            .iter()
            .find(|item| item.instrument.name == "NoFont")
            .expect("nofont");
        assert_eq!(no_font.instrument.soundfont_id, None);
        assert_eq!(library.read_soundfont(no_font).expect("none"), None);

        fs::write(library.root().join("scripts").join("import.txt"), b"script").expect("script");
        let processes = library.processes().expect("processes");
        assert!(processes.iter().any(|path| path.ends_with("import.txt")));

        library.restore_shipped().expect("restore");
        let demo_path = library.root().join("scales").join("demo.gamme");
        assert_eq!(fs::read_to_string(&demo_path).expect("demo"), DEMO_GAMME);
        let restored = library.scales().expect("scales again");
        assert!(restored.iter().any(|scale| scale.name() == "demo"));

        let file = temp.0.join("not-a-dir");
        fs::write(&file, b"x").expect("file");
        assert!(Library::open(&file).is_err());
        assert!(Library::read(&file).is_err());
    }

    #[test]
    fn repository_data_instruments_load() {
        let root = repository_data_dir();
        let library = Library::read(&root).expect("data repository");
        assert!(!root.join("scales").exists());
        assert!(!root.join("instruments").exists());

        let instruments = library.instruments().expect("instruments");
        let names: Vec<&str> = instruments
            .iter()
            .map(|item| item.instrument.name.as_str())
            .collect();
        let bundle_count = fs::read_dir(&root)
            .expect("repository folder")
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("instrumentbundle"))
            })
            .count();
        assert_eq!(instruments.len(), bundle_count);
        for expected in [
            "27 / 29 Cautin ChantePro",
            "27 / 29 Flutes Jerome",
            "27 Erman Flutes",
            "35 Limonaire",
            "42 Type Odin",
            "52 Limonaire Fournier",
            "52 Touches FROR (Gamme Limonaire)",
            "Raffin 27 - 29",
        ] {
            assert!(
                names.contains(&expected),
                "missing shipped instrument {expected}"
            );
        }

        let limonaire = instruments
            .iter()
            .find(|item| item.instrument.name == "35 Limonaire")
            .expect("35 Limonaire");
        assert_eq!(limonaire.instrument.scale.name(), "35 Limonaire");
        assert_eq!(limonaire.instrument.scale.tracks().len(), 34);
        assert!(limonaire.instrument.scale.preferred_viewed_inverted());
        assert!(limonaire.bundle_path.as_ref().expect("bundle").is_file());
        assert_eq!(
            library.read_picture(limonaire).expect("limonaire picture"),
            None
        );
        assert!(bundle_has_wav(
            limonaire.bundle_path.as_ref().expect("limonaire bundle")
        ));

        let fournier = instruments
            .iter()
            .find(|item| item.instrument.name == "52 Limonaire Fournier")
            .expect("52 Limonaire Fournier");
        let picture = library
            .read_picture(fournier)
            .expect("fournier picture")
            .expect("fournier has a picture");
        assert!(picture.starts_with(&[0xFF, 0xD8]));
        let groups: Vec<&str> = fournier
            .instrument
            .scale
            .pipe_stops()
            .iter()
            .map(|group| group.name.as_str())
            .collect();
        assert_eq!(groups, vec!["BASSE", "ACCOMPAGNEMENT", "CHANT"]);
        assert!(bundle_has_wav(
            fournier.bundle_path.as_ref().expect("fournier bundle")
        ));

        let raffin = instruments
            .iter()
            .find(|item| item.instrument.name == "Raffin 27 - 29")
            .expect("raffin");
        assert_eq!(raffin.instrument.scale.name(), "Raffin 27/29 t");
        assert_eq!(raffin.instrument.soundfont_id, None);
        let description = raffin.instrument.description.as_deref().expect("desc");
        assert!(description.to_lowercase().contains("raffin"));
        let bundle = raffin.bundle_path.as_ref().expect("bundle");
        assert!(bundle.is_file());
        assert!(bundle_has_wav(bundle));
        assert_eq!(library.read_picture(raffin).expect("raffin picture"), None);
        let samples = library.read_samples(raffin).expect("samples");
        assert_eq!(samples.len(), 10);
        assert!(samples.iter().any(|sample| sample.name == "Do basse"
            && sample.group == "DEFAULT"
            && (sample.key_lo, sample.key_hi) == (48, 52)
            && sample.root == 48
            && sample.mapped
            && !sample.drum
            && sample.bytes.starts_with(b"RIFF")));

        let erman = instruments
            .iter()
            .find(|item| item.instrument.name == "27 Erman Flutes")
            .expect("erman");
        assert_eq!(erman.instrument.scale.name(), "27 Erman");
        assert_eq!(erman.instrument.scale.tracks().len(), 27);
        let picture = library
            .read_picture(erman)
            .expect("erman picture")
            .expect("erman has a picture");
        assert!(picture.starts_with(&[0xFF, 0xD8]));

        let filtered = filter_by_name(&instruments, |item| &item.instrument.name, "cautin");
        assert_eq!(filtered.len(), 1);
        assert!(filtered[0].instrument.scale.tracks().len() > 1);
    }

    #[test]
    fn book_scripts_round_trip_beside_the_bundles() {
        let root = temp_root();
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("organ.instrumentbundle"), b"not-a-zip").expect("bundle");
        let library = Library::read(&root).expect("read");
        assert!(library.book_scripts().expect("none").is_empty());
        library
            .write_book_script("Shift holes", "function run() end\n")
            .expect("write");
        assert_eq!(
            library.book_scripts().expect("list"),
            vec!["Shift holes".to_string()]
        );
        assert_eq!(
            library
                .read_book_script("Shift holes")
                .expect("read script"),
            "function run() end\n"
        );
        assert!(library.write_book_script("../escape", "x").is_err());
        library
            .rename_book_script("Shift holes", "Shift later", false)
            .expect("rename");
        assert_eq!(
            library.book_scripts().expect("renamed"),
            vec!["Shift later".to_string()]
        );
        assert_eq!(
            library
                .read_book_script("Shift later")
                .expect("read renamed"),
            "function run() end\n"
        );
        library
            .write_book_script("Keep", "function run() end\n")
            .expect("second");
        assert!(library
            .rename_book_script("Shift later", "Keep", false)
            .is_err());
        library
            .rename_book_script("Shift later", "Keep", true)
            .expect("overwrite");
        assert_eq!(
            library.book_scripts().expect("overwritten"),
            vec!["Keep".to_string()]
        );
        library.delete_book_script("Keep").expect("delete");
        assert!(library.book_scripts().expect("gone").is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn book_tools_round_trip_beside_the_bundles() {
        let root = temp_root();
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("organ.instrumentbundle"), b"not-a-zip").expect("bundle");
        let library = Library::read(&root).expect("read");
        assert!(library.book_tools().expect("none").is_empty());
        library
            .write_book_tool("Punch", "function title() return \"Punch\" end\n")
            .expect("write");
        assert_eq!(
            library.book_tools().expect("list"),
            vec!["Punch".to_string()]
        );
        assert_eq!(
            library.read_book_tool("Punch").expect("read tool"),
            "function title() return \"Punch\" end\n"
        );
        assert!(library.write_book_tool("../escape", "x").is_err());
        library
            .rename_book_tool("Punch", "Punch die", false)
            .expect("rename");
        assert_eq!(
            library.book_tools().expect("renamed"),
            vec!["Punch die".to_string()]
        );
        library.delete_book_tool("Punch die").expect("delete");
        assert!(library.book_tools().expect("gone").is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    fn bundle_has_wav(path: &Path) -> bool {
        let file = fs::File::open(path).expect("open bundle");
        let mut archive = zip::ZipArchive::new(file).expect("zip");
        (0..archive.len()).any(|index| {
            archive
                .by_index(index)
                .expect("entry")
                .name()
                .to_ascii_lowercase()
                .ends_with(".wav")
        })
    }
}
