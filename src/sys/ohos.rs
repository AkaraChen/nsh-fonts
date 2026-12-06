//! HarmonyOS / OpenHarmony (`target_env = "ohos"`) system font families.
//!
//! Uses Native Drawing `OH_Drawing_FontParser` (API 12+) from `libnative_drawing.so`.
//! `OH_Drawing_FontParserGetSystemFontList` is documented as phone and PC/2-in-1 only;
//! on unsupported devices or API levels the call fails and this backend returns an
//! empty list. Third-party apps typically cannot read `/system/fonts`, so that path
//! is not used as a fallback.

use std::ffi::{CStr, c_char};

use ohos_drawing_sys::text_declaration::OH_Drawing_FontParser;
use ohos_drawing_sys::text_typography::{
    OH_Drawing_CreateFontParser, OH_Drawing_DestroyFontDescriptor, OH_Drawing_DestroyFontParser,
    OH_Drawing_DestroySystemFontList, OH_Drawing_FontDescriptor, OH_Drawing_FontParserGetFontByName,
    OH_Drawing_FontParserGetSystemFontList,
};

struct FontParserGuard {
    ptr: *mut OH_Drawing_FontParser,
}

impl Drop for FontParserGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was returned by `OH_Drawing_CreateFontParser`.
            unsafe { OH_Drawing_DestroyFontParser(self.ptr) };
        }
    }
}

struct SystemFontListGuard {
    ptr: *mut *mut c_char,
    num: usize,
}

impl Drop for SystemFontListGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr`/`self.num` were returned by `OH_Drawing_FontParserGetSystemFontList`.
            unsafe { OH_Drawing_DestroySystemFontList(self.ptr, self.num) };
        }
    }
}

struct FontDescriptorGuard {
    ptr: *mut OH_Drawing_FontDescriptor,
}

impl Drop for FontDescriptorGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was returned by `OH_Drawing_FontParserGetFontByName`.
            unsafe { OH_Drawing_DestroyFontDescriptor(self.ptr) };
        }
    }
}

/// Prefer `OH_Drawing_FontDescriptor::fontFamily` when `GetFontByName` succeeds so we
/// surface typographic family names. Fall back to the list entry when the descriptor
/// is missing or has no usable `fontFamily` (API docs call list entries "system font
/// names"; without a device we cannot prove they are always family names).
unsafe fn family_from_list_name(
    parser: *mut OH_Drawing_FontParser,
    name_ptr: *const c_char,
    list_name: &str,
) -> String {
    // SAFETY: `parser` is a live FontParser; `name_ptr` is a NUL-terminated list entry.
    let desc = unsafe { OH_Drawing_FontParserGetFontByName(parser, name_ptr) };
    let guard = FontDescriptorGuard { ptr: desc };
    if guard.ptr.is_null() {
        return list_name.to_owned();
    }

    // SAFETY: `guard.ptr` is non-null and points to a valid FontDescriptor for this call.
    let family_ptr = unsafe { (*guard.ptr).fontFamily };
    if family_ptr.is_null() {
        return list_name.to_owned();
    }

    // SAFETY: `fontFamily` is a NUL-terminated C string owned by the descriptor.
    match unsafe { CStr::from_ptr(family_ptr) }.to_str() {
        Ok(family) if !family.is_empty() => family.to_owned(),
        _ => list_name.to_owned(),
    }
}

pub(crate) fn families() -> Vec<String> {
    // SAFETY: CreateFontParser returns null on failure; Destroy* are paired via guards.
    let parser = unsafe { OH_Drawing_CreateFontParser() };
    if parser.is_null() {
        return Vec::new();
    }
    let parser_guard = FontParserGuard { ptr: parser };

    let mut num: usize = 0;
    // SAFETY: `parser_guard.ptr` is a live FontParser from CreateFontParser.
    let list = unsafe { OH_Drawing_FontParserGetSystemFontList(parser_guard.ptr, &mut num) };
    if list.is_null() {
        return Vec::new();
    }
    let list_guard = SystemFontListGuard { ptr: list, num };
    if num == 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(num);
    for i in 0..num {
        // SAFETY: `list_guard.ptr` holds `num` entries from GetSystemFontList.
        let name_ptr = unsafe { *list_guard.ptr.add(i) };
        if name_ptr.is_null() {
            continue;
        }
        // SAFETY: each non-null entry is a NUL-terminated C string owned by the list.
        let Ok(list_name) = unsafe { CStr::from_ptr(name_ptr) }.to_str() else {
            continue;
        };
        if list_name.is_empty() {
            continue;
        }

        // SAFETY: parser and name_ptr remain valid for the duration of this call.
        let family = unsafe { family_from_list_name(parser_guard.ptr, name_ptr, list_name) };
        out.push(family);
    }

    out
}
