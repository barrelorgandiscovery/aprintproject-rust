//! Instrument bundles held in memory. The browser studio loads these from the page.

use std::collections::BTreeMap;
use std::path::Path;

use aprint_kernel::Scale;

use crate::{
    read_bundle_bytes, read_bundle_picture_bytes, read_bundle_samples_bytes, InstalledInstrument,
    InstrumentSample, RepoError,
};

/// Bundles kept as bytes. [`InstalledInstrument::bundle_path`] is the file name.
#[derive(Debug, Default)]
pub struct MemoryLibrary {
    bundles: BTreeMap<String, Vec<u8>>,
    instruments: Vec<InstalledInstrument>,
}

impl MemoryLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces one `.instrumentbundle`.
    pub fn insert_bundle(
        &mut self,
        file_name: &str,
        bytes: Vec<u8>,
    ) -> Result<InstalledInstrument, RepoError> {
        let installed = read_bundle_bytes(file_name, &bytes)?;
        self.bundles.insert(file_name.to_string(), bytes);
        if let Some(existing) = self
            .instruments
            .iter_mut()
            .find(|item| item.bundle_path.as_deref() == Some(Path::new(file_name)))
        {
            *existing = installed.clone();
        } else {
            self.instruments.push(installed.clone());
        }
        self.instruments.sort_by(|left, right| {
            left.instrument
                .name
                .cmp(&right.instrument.name)
                .then_with(|| bundle_key(left).cmp(&bundle_key(right)))
        });
        Ok(installed)
    }

    pub fn instruments(&self) -> &[InstalledInstrument] {
        &self.instruments
    }

    /// Scales stored on the loaded instruments, in instrument order.
    pub fn scales(&self) -> Vec<Scale> {
        self.instruments
            .iter()
            .map(|item| item.instrument.scale.clone())
            .collect()
    }

    /// Bundles have no separate `bank.sf2`. The studio builds a bank from samples.
    pub fn read_soundfont(
        &self,
        _instrument: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, RepoError> {
        Ok(None)
    }

    pub fn read_samples(
        &self,
        instrument: &InstalledInstrument,
    ) -> Result<Vec<InstrumentSample>, RepoError> {
        let Some((name, bytes)) = self.bundle_bytes(instrument) else {
            return Ok(Vec::new());
        };
        read_bundle_samples_bytes(bytes, name)
    }

    pub fn read_picture(
        &self,
        instrument: &InstalledInstrument,
    ) -> Result<Option<Vec<u8>>, RepoError> {
        let Some((name, bytes)) = self.bundle_bytes(instrument) else {
            return Ok(None);
        };
        read_bundle_picture_bytes(bytes, name)
    }

    fn bundle_bytes(&self, instrument: &InstalledInstrument) -> Option<(&str, &[u8])> {
        let name = instrument.bundle_path.as_ref()?.to_str()?;
        let (name, bytes) = self.bundles.get_key_value(name)?;
        Some((name.as_str(), bytes.as_slice()))
    }
}

fn bundle_key(item: &InstalledInstrument) -> String {
    item.bundle_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository_data_dir;
    use std::fs;

    #[test]
    fn memory_library_reads_a_shipped_bundle() {
        let path = repository_data_dir().join("ariston_24_touches_-233902281.instrumentbundle");
        let bytes = fs::read(&path).expect("ariston bundle");
        let mut library = MemoryLibrary::new();
        let installed = library
            .insert_bundle("ariston_24_touches_-233902281.instrumentbundle", bytes)
            .expect("insert");
        assert_eq!(installed.instrument.name, "Ariston 24 touches");
        assert_eq!(library.instruments().len(), 1);
        let samples = library.read_samples(&installed).expect("samples");
        assert_eq!(samples.len(), 1);
        assert!(samples[0].bytes.starts_with(b"RIFF"));
        assert_eq!(library.read_picture(&installed).expect("picture"), None);
        assert_eq!(library.read_soundfont(&installed).expect("font"), None);
    }
}
