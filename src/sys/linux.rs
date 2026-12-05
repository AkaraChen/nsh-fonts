use std::ffi::CStr;

use fontconfig_sys::constants;

struct FcGuard<T, F: FnOnce(*mut T)> {
    ptr: *mut T,
    destroy: Option<F>,
}

impl<T, F: FnOnce(*mut T)> FcGuard<T, F> {
    fn new(ptr: *mut T, destroy: F) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self {
                ptr,
                destroy: Some(destroy),
            })
        }
    }
}

impl<T, F: FnOnce(*mut T)> Drop for FcGuard<T, F> {
    fn drop(&mut self) {
        if let Some(destroy) = self.destroy.take() {
            // SAFETY: `self.ptr` is non-null and owned exclusively by this guard.
            destroy(self.ptr);
        }
    }
}

pub(crate) fn families() -> Vec<String> {
    let Ok(fc) = fontconfig_sys::statics::LIB_RESULT.as_ref() else {
        return Vec::new();
    };

    // SAFETY: `FcInitLoadConfigAndFonts` returns an owned `FcConfig*` (or null),
    // cleaned up via `FcConfigDestroy`. We intentionally never call `FcFini()`
    // because host UI libraries (e.g., GTK/Pango) share process-global fontconfig state.
    let Some(config) = FcGuard::new(unsafe { (fc.FcInitLoadConfigAndFonts)() }, |p| unsafe {
        (fc.FcConfigDestroy)(p);
    }) else {
        return Vec::new();
    };

    let Some(pattern) = FcGuard::new(unsafe { (fc.FcPatternCreate)() }, |p| unsafe {
        (fc.FcPatternDestroy)(p);
    }) else {
        return Vec::new();
    };

    let Some(object_set) = FcGuard::new(unsafe { (fc.FcObjectSetCreate)() }, |p| unsafe {
        (fc.FcObjectSetDestroy)(p);
    }) else {
        return Vec::new();
    };

    if unsafe { (fc.FcObjectSetAdd)(object_set.ptr, constants::FC_FAMILY.as_ptr()) } == 0 {
        return Vec::new();
    }

    let Some(font_set) = FcGuard::new(
        unsafe { (fc.FcFontList)(config.ptr, pattern.ptr, object_set.ptr) },
        |p| unsafe {
            (fc.FcFontSetDestroy)(p);
        },
    ) else {
        return Vec::new();
    };

    // SAFETY: `font_set.ptr` is non-null and valid until `font_set` drops.
    let raw_set = unsafe { &*font_set.ptr };
    if raw_set.nfont <= 0 || raw_set.fonts.is_null() {
        return Vec::new();
    }

    // SAFETY: `raw_set.fonts` points to `raw_set.nfont` pattern pointers owned by `font_set`.
    let patterns = unsafe { std::slice::from_raw_parts(raw_set.fonts, raw_set.nfont as usize) };
    let mut out = Vec::with_capacity(patterns.len());
    for &pat in patterns {
        if pat.is_null() {
            continue;
        }
        let mut raw_name: *mut fontconfig_sys::FcChar8 = std::ptr::null_mut();
        let res = unsafe { (fc.FcPatternGetString)(pat, constants::FC_FAMILY.as_ptr(), 0, &mut raw_name) };
        if res == fontconfig_sys::FcResultMatch
            && !raw_name.is_null()
            // SAFETY: `FcPatternGetString` returns a NUL-terminated string owned by `pat`.
            && let Ok(name) = unsafe { CStr::from_ptr(raw_name.cast()) }.to_str()
        {
            out.push(name.to_owned());
        }
    }

    out
}
