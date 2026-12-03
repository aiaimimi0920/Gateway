//! Immutable embedded Web UI bundle decoupled from the core Gateway Rust crate.

use std::borrow::Cow;

include!(concat!(env!("OUT_DIR"), "/gateway_embedded_ui.rs"));
include!(concat!(env!("OUT_DIR"), "/gateway_brotli.rs"));

/// Look up an embedded web console asset by normalized relative path.
pub fn get_asset(path: &str) -> Option<Cow<'static, [u8]>> {
    // RustEmbed's debug backend reads the filesystem, whose name matching on
    // Windows differs from the exact published manifest. Index the immutable snapshot once.
    #[cfg(debug_assertions)]
    if !published_paths().contains(path) {
        return None;
    }
    EmbeddedUi::get(path).map(|asset| asset.data)
}

#[cfg(debug_assertions)]
fn published_paths() -> &'static std::collections::HashSet<Cow<'static, str>> {
    static PATHS: std::sync::OnceLock<std::collections::HashSet<Cow<'static, str>>> =
        std::sync::OnceLock::new();
    PATHS.get_or_init(|| EmbeddedUi::iter().collect())
}

/// Return true when an exact embedded asset path exists in the bundle.
pub fn asset_exists(path: &str) -> bool {
    #[cfg(debug_assertions)]
    {
        published_paths().contains(path)
    }
    #[cfg(not(debug_assertions))]
    {
        EmbeddedUi::get(path).is_some()
    }
}
