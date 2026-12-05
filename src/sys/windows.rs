use windows::{
    Win32::{
        Globalization::GetUserDefaultLocaleName,
        Graphics::DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
            IDWriteLocalizedStrings,
        },
    },
    core::{BOOL, PCWSTR, w},
};

const LOCALE_NAME_MAX_LENGTH: usize = 85;

fn localized_family_name(names: &IDWriteLocalizedStrings, user_locale: Option<PCWSTR>) -> Option<String> {
    let mut index = 0u32;
    let mut exists = BOOL(0);

    if let Some(locale) = user_locale
        && unsafe { names.FindLocaleName(locale, &mut index, &mut exists) }.is_ok()
        && exists.as_bool()
    {
        return read_localized_string(names, index);
    }

    if unsafe { names.FindLocaleName(w!("en-us"), &mut index, &mut exists) }.is_ok() && exists.as_bool() {
        return read_localized_string(names, index);
    }

    if unsafe { names.GetCount() } > 0 {
        return read_localized_string(names, 0);
    }

    None
}

fn read_localized_string(names: &IDWriteLocalizedStrings, index: u32) -> Option<String> {
    let len = unsafe { names.GetStringLength(index) }.ok()? as usize;
    // DirectWrite requires space for the trailing NUL terminator.
    let mut buf = vec![0u16; len + 1];
    unsafe { names.GetString(index, &mut buf) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub(crate) fn families() -> Vec<String> {
    let Ok(factory) = (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }) else {
        return Vec::new();
    };

    let mut collection: Option<IDWriteFontCollection> = None;
    if unsafe { factory.GetSystemFontCollection(&mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(collection) = collection else {
        return Vec::new();
    };

    let mut locale_buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    let locale_len = unsafe { GetUserDefaultLocaleName(&mut locale_buf) };
    let user_locale = (locale_len > 0).then_some(PCWSTR(locale_buf.as_ptr()));

    let count = unsafe { collection.GetFontFamilyCount() };
    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let Ok(family) = (unsafe { collection.GetFontFamily(idx) }) else {
            continue;
        };
        let Ok(names) = (unsafe { family.GetFamilyNames() }) else {
            continue;
        };
        if let Some(name) = localized_family_name(&names, user_locale) {
            out.push(name);
        }
    }
    out
}
