//! Native Shell bindings (feature `nsh`).
//!
//! Exposes `import { Fonts } from "nsh-fonts"` to TSX as a static module
//! returning installed system font family names.

use nsh_core::prelude::*;

/// Crate version and platform availability metadata for `nsh-fonts`.
#[derive(Debug, Clone, PartialEq, Eq, JsObject)]
pub struct FontsInfo {
    /// This `nsh-fonts` crate version.
    pub version: String,
    /// Whether native system font family enumeration is supported on this platform.
    pub available: bool,
}

/// System font family enumeration for Native Shell apps.
#[module]
pub struct Fonts;

#[module]
impl Fonts {
    /// Returns `true` when native system font enumeration is supported on this platform (`false` on web/wasm and HarmonyOS).
    pub fn available() -> bool {
        crate::available()
    }

    /// Returns version and platform availability metadata for `nsh-fonts`.
    pub fn info() -> FontsInfo {
        FontsInfo {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            available: crate::available(),
        }
    }

    /// Returns the sorted, deduplicated list of installed system font family names, or an empty array when unavailable.
    pub fn families() -> Vec<String> {
        crate::families()
    }
}
