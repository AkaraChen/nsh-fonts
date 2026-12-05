use objc2_core_foundation::{CFArray, CFString};
use objc2_core_text::CTFontManagerCopyAvailableFontFamilyNames;

pub(crate) fn families() -> Vec<String> {
    // SAFETY: `CTFontManagerCopyAvailableFontFamilyNames` takes no arguments and
    // returns an owned `CFArray` containing `CFString` font family names.
    let raw = unsafe { CTFontManagerCopyAvailableFontFamilyNames() };
    // SAFETY: CoreText guarantees every element in the returned array is a `CFString`.
    let names: &CFArray<CFString> = unsafe { raw.cast_unchecked() };
    names.iter().map(|family| family.to_string()).collect()
}
