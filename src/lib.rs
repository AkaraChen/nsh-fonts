//! # nsh-fonts
//!
//! Cross-platform system font family enumeration for [Native Shell](https://nsh.dev)
//! apps in Rust and TSX.
//!
//! Returns the sorted, deduplicated list of installed font family names on each
//! native platform:
//!
//! - **macOS / iOS**: queries CoreText (`CTFontManagerCopyAvailableFontFamilyNames`).
//! - **Windows**: queries DirectWrite (`IDWriteFactory::GetSystemFontCollection`).
//! - **Linux / BSD**: queries Fontconfig (`FcFontList` with `FC_FAMILY`) via runtime `dlopen`.
//! - **Android**: queries NDK `ASystemFontIterator` (API 29+) resolved via `dlopen`
//!   and extracts family names from OpenType/TrueType `name` tables, falling back
//!   to `/system/fonts` on older Android versions.
//! - **Web (`wasm32`)**: returns an empty list and [`available()`] is `false`
//!   (browsers gate `window.queryLocalFonts()` behind user activation at the app layer).
//! - **HarmonyOS / OpenHarmony (`target_env = "ohos"`)**: placeholder returning
//!   an empty list with [`available()`] set to `false`.
//!
//! With the default `nsh` feature enabled, this crate registers the
//! `nsh-fonts` native module (`import { Fonts } from "nsh-fonts"`).
//! Disable default features (`default-features = false`) for pure Rust usage.

#![deny(missing_docs)]

mod sys;

#[cfg(feature = "nsh")]
pub mod nsh;

/// Registers the `nsh-fonts` module for Native Shell apps.
#[cfg(feature = "nsh")]
#[nsh_core::prelude::native_module("nsh-fonts")]
fn native(registry: &mut nsh_core::prelude::Registry) {
    registry.module::<nsh::Fonts>();
}

/// Returns `true` when native system font family enumeration is supported on
/// this platform (`false` on `wasm32` and HarmonyOS/OpenHarmony).
pub const fn available() -> bool {
    cfg!(all(
        not(target_arch = "wasm32"),
        not(target_env = "ohos"),
        any(target_os = "windows", unix)
    ))
}

/// Returns a sorted, deduplicated list of installed system font family names.
///
/// Returns an empty vector on unsupported targets (such as `wasm32`) or if the
/// platform font subsystem cannot be queried.
pub fn families() -> Vec<String> {
    normalize_families(sys::families())
}

pub(crate) fn normalize_families(raw: Vec<String>) -> Vec<String> {
    let mut cleaned: Vec<String> = raw
        .into_iter()
        .filter_map(|name| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.len() == name.len() {
                Some(name)
            } else {
                Some(trimmed.to_owned())
            }
        })
        .collect();
    cleaned.sort();
    cleaned.dedup();
    cleaned
}

#[cfg(test)]
mod tests {
    use super::normalize_families;

    #[test]
    fn normalize_families_trims_filters_sorts_and_dedups() {
        let input = vec![
            "  Inter ".to_owned(),
            "".to_owned(),
            "   ".to_owned(),
            "DejaVu Sans".to_owned(),
            "Inter".to_owned(),
            "Arial".to_owned(),
            "DejaVu Sans".to_owned(),
        ];
        assert_eq!(
            normalize_families(input),
            vec!["Arial".to_owned(), "DejaVu Sans".to_owned(), "Inter".to_owned()]
        );
    }

    #[test]
    fn normalize_families_handles_empty_input() {
        assert!(normalize_families(Vec::new()).is_empty());
        assert!(normalize_families(vec!["".to_owned(), "\t\n".to_owned()]).is_empty());
    }
}
