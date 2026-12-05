//! WebAssembly (`wasm32`) backend.
//!
//! Browsers gate local font enumeration behind the user-prompted
//! `window.queryLocalFonts()` API, which is left to the application layer;
//! `nsh-fonts` intentionally returns an empty list on `wasm32`.

pub(crate) fn families() -> Vec<String> {
    Vec::new()
}
