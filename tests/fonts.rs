#![allow(missing_docs)]

use nsh_fonts::{available, families};

#[test]
fn available_matches_target() {
    assert_eq!(
        available(),
        cfg!(all(
            not(target_arch = "wasm32"),
            not(target_env = "ohos"),
            any(target_os = "windows", unix)
        ))
    );
}

#[test]
fn families_are_sorted_unique_non_empty_strings() {
    let list = families();
    assert!(
        list.windows(2).all(|pair| pair[0] < pair[1]),
        "font families must be strictly sorted and deduplicated"
    );
    assert!(
        list.iter().all(|name| !name.trim().is_empty()),
        "font family names must be trimmed and non-empty"
    );
    assert_eq!(list, families(), "families() should be deterministic");

    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        assert!(!list.is_empty(), "expected non-empty font families on Apple platform");
        assert!(
            list.iter().any(|name| name == "Helvetica Neue"),
            "expected Helvetica Neue on Apple platform, got {:?}",
            &list[..list.len().min(20)]
        );
    }

    #[cfg(target_os = "windows")]
    {
        assert!(!list.is_empty(), "expected non-empty font families on Windows");
        assert!(
            list.iter().any(|name| name == "Segoe UI"),
            "expected Segoe UI on Windows, got {:?}",
            &list[..list.len().min(20)]
        );
    }

    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    {
        assert!(!list.is_empty(), "expected non-empty font families on Linux");
        assert!(
            list.iter().any(|name| name == "DejaVu Sans"),
            "expected DejaVu Sans on Linux, got {:?}",
            &list[..list.len().min(20)]
        );
    }

    #[cfg(target_os = "android")]
    {
        assert!(!list.is_empty(), "expected non-empty font families on Android");
        assert!(
            list.iter().any(|name| {
                name == "Roboto" || name.starts_with("Roboto") || name == "Droid Sans Mono" || name == "Noto Serif"
            }),
            "expected standard Android system font, got {:?}",
            &list[..list.len().min(20)]
        );
    }

    #[cfg(target_arch = "wasm32")]
    {
        assert!(!available());
        assert!(list.is_empty());
    }
}

#[cfg(feature = "nsh")]
mod nsh_tests {
    use nsh_core::element::description::{ExportKind, SetDescription};
    use nsh_fonts::{nsh::Fonts, registry};

    use super::*;

    #[test]
    fn registry_description_and_declarations() {
        let desc = SetDescription::of(&registry()).expect("registry has specifier");
        assert_eq!(desc.specifier, "nsh-fonts");
        assert!(
            desc.exports
                .iter()
                .any(|e| e.name == "Fonts" && e.kind == ExportKind::Module),
            "exports: {:?}",
            desc.exports
        );
        if nsh_core::element::DECLARATIONS {
            assert!(
                desc.undocumented.is_empty(),
                "undocumented exports: {:?}",
                desc.undocumented
            );
            for snippet in [
                "export interface FontsInfo",
                "export interface FontsModule",
                "export declare const Fonts: FontsModule;",
                "available(): boolean;",
                "info(): FontsInfo;",
                "families(): (string)[];",
            ] {
                assert!(
                    desc.declarations.contains(snippet),
                    "missing `{snippet}` in declarations:\n{}",
                    desc.declarations
                );
            }
        }
    }

    #[test]
    fn nsh_module_matches_rust_api() {
        assert_eq!(Fonts::available(), available());
        let info = Fonts::info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.available, available());
        assert_eq!(Fonts::families(), families());
    }
}
