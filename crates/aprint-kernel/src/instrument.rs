//! Instrument description. The soundfont id is opaque; playback resolves the bytes.

use crate::scale::Scale;

/// A named instrument bound to a scale. This type does not open a soundfont.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instrument {
    pub name: String,
    pub scale: Scale,
    pub soundfont_id: Option<String>,
    pub description: Option<String>,
}
