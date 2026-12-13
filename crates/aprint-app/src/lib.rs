//! Compile-time extension loading for APrint.
//!
//! This crate is the only one that names extension crates. Loading is a Cargo
//! feature, not a search of the filesystem: no `dlopen`, no Wasm, and no jars.
//! Each extension is an optional dependency and its own feature. Every feature
//! that exists is listed in `default`, so a normal build links all of them and
//! `--no-default-features` leaves the registry empty.
//!
//! No extension crate exists yet, so `default` stays empty and
//! [`load_extensions`] registers nothing. When a crate is added, list its
//! feature in `default` in the same change and replace the `cfg` placeholder
//! below with `host.register_extension(...)`.

/// Compile-time extension loading. No dlopen, no wasm, no jars.
///
/// With no extension crates yet, this registers nothing.
/// When a crate is added, its feature is listed in `default` and a cfg block
/// calls `register_extension`.
#[allow(unexpected_cfgs)]
pub fn load_extensions(host: &mut aprint_host::Host) {
    #[cfg(feature = "script")]
    let _ = host; // placeholder replaced when the crate exists
    #[cfg(not(feature = "script"))]
    let _ = host;
}

#[cfg(test)]
mod tests {
    use super::load_extensions;

    #[test]
    fn load_extensions_on_new_host_leaves_extension_ids_empty() {
        let mut host = aprint_host::Host::new();
        load_extensions(&mut host);
        assert!(host.extension_ids().is_empty());
    }
}
