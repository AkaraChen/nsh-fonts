#[cfg(target_os = "android")]
use std::collections::HashSet;
#[cfg(target_os = "android")]
use std::ffi::{CStr, c_char, c_void};
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
#[cfg(target_os = "android")]
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
#[cfg(target_os = "android")]
use std::path::PathBuf;
#[cfg(target_os = "android")]
use std::sync::OnceLock;

const MAX_TTC_FONTS: u32 = 1024;
const MAX_NAME_TABLE_BYTES: usize = 2 * 1024 * 1024;

#[cfg(target_os = "android")]
#[repr(C)]
struct ASystemFontIterator {
    _unused: [u8; 0],
}

#[cfg(target_os = "android")]
#[repr(C)]
struct AFont {
    _unused: [u8; 0],
}

#[cfg(target_os = "android")]
struct NdkFontApi {
    iterator_open: unsafe extern "C" fn() -> *mut ASystemFontIterator,
    iterator_next: unsafe extern "C" fn(*mut ASystemFontIterator) -> *mut AFont,
    iterator_close: unsafe extern "C" fn(*mut ASystemFontIterator),
    font_get_file_path: unsafe extern "C" fn(*const AFont) -> *const c_char,
    font_get_collection_index: unsafe extern "C" fn(*const AFont) -> usize,
    font_close: unsafe extern "C" fn(*mut AFont),
}

#[cfg(target_os = "android")]
struct IteratorGuard<'a> {
    ptr: *mut ASystemFontIterator,
    close: unsafe extern "C" fn(*mut ASystemFontIterator),
    _marker: std::marker::PhantomData<&'a NdkFontApi>,
}

#[cfg(target_os = "android")]
impl Drop for IteratorGuard<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was returned by `ASystemFontIterator_open`.
            unsafe { (self.close)(self.ptr) };
        }
    }
}

#[cfg(target_os = "android")]
struct FontGuard {
    ptr: *mut AFont,
    close: unsafe extern "C" fn(*mut AFont),
}

#[cfg(target_os = "android")]
impl Drop for FontGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was returned by `ASystemFontIterator_next`.
            unsafe { (self.close)(self.ptr) };
        }
    }
}

#[cfg(target_os = "android")]
unsafe fn dlsym_nonnull(handle: *mut c_void, symbol: &CStr) -> Option<*mut c_void> {
    // SAFETY: `handle` is an open `dlopen` handle and `symbol` is NUL-terminated.
    let ptr = unsafe { libc::dlsym(handle, symbol.as_ptr()) };
    (!ptr.is_null()).then_some(ptr)
}

#[cfg(target_os = "android")]
fn resolve_ndk_font_api() -> Option<NdkFontApi> {
    // `ASystemFontIterator` and `AFont` require Android API 29+. Resolving them
    // dynamically lets the binary load cleanly on API 26-28 and fall back to
    // `/system/fonts` scanning.
    // SAFETY: `libandroid.so` is a NUL-terminated C string literal.
    let handle = unsafe { libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return None;
    }

    let resolved = unsafe {
        let Some(open) = dlsym_nonnull(handle, c"ASystemFontIterator_open") else {
            libc::dlclose(handle);
            return None;
        };
        let Some(next) = dlsym_nonnull(handle, c"ASystemFontIterator_next") else {
            libc::dlclose(handle);
            return None;
        };
        let Some(close_iter) = dlsym_nonnull(handle, c"ASystemFontIterator_close") else {
            libc::dlclose(handle);
            return None;
        };
        let Some(get_path) = dlsym_nonnull(handle, c"AFont_getFontFilePath") else {
            libc::dlclose(handle);
            return None;
        };
        let Some(get_index) = dlsym_nonnull(handle, c"AFont_getCollectionIndex") else {
            libc::dlclose(handle);
            return None;
        };
        let Some(close_font) = dlsym_nonnull(handle, c"AFont_close") else {
            libc::dlclose(handle);
            return None;
        };
        NdkFontApi {
            iterator_open: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *mut ASystemFontIterator>(open),
            iterator_next: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(*mut ASystemFontIterator) -> *mut AFont,
            >(next),
            iterator_close: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut ASystemFontIterator)>(
                close_iter,
            ),
            font_get_file_path: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const AFont) -> *const c_char>(
                get_path,
            ),
            font_get_collection_index: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const AFont) -> usize>(
                get_index,
            ),
            font_close: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut AFont)>(close_font),
        }
    };

    // Keep `handle` open for the process lifetime so resolved function pointers remain valid.
    Some(resolved)
}

#[cfg(target_os = "android")]
fn ndk_font_api() -> Option<&'static NdkFontApi> {
    static NDK_FONT_API: OnceLock<Option<NdkFontApi>> = OnceLock::new();
    NDK_FONT_API.get_or_init(resolve_ndk_font_api).as_ref()
}

#[cfg(target_os = "android")]
pub(crate) fn families() -> Vec<String> {
    if let Some(api) = ndk_font_api() {
        // SAFETY: `ASystemFontIterator_open` takes no arguments and returns null on failure.
        let iter_ptr = unsafe { (api.iterator_open)() };
        if !iter_ptr.is_null() {
            let _iter_guard = IteratorGuard {
                ptr: iter_ptr,
                close: api.iterator_close,
                _marker: std::marker::PhantomData,
            };
            let mut seen_faces: HashSet<(PathBuf, u32)> = HashSet::new();
            let mut out = Vec::new();

            loop {
                // SAFETY: `iter_ptr` is valid until `_iter_guard` drops.
                let font_ptr = unsafe { (api.iterator_next)(iter_ptr) };
                if font_ptr.is_null() {
                    break;
                }
                let _font_guard = FontGuard {
                    ptr: font_ptr,
                    close: api.font_close,
                };
                // SAFETY: `font_ptr` is valid until `_font_guard` drops.
                let raw_path = unsafe { (api.font_get_file_path)(font_ptr) };
                if raw_path.is_null() {
                    continue;
                }
                // SAFETY: `AFont_getFontFilePath` returns a NUL-terminated path valid until `AFont_close`.
                let path = PathBuf::from(std::ffi::OsStr::from_bytes(
                    unsafe { CStr::from_ptr(raw_path) }.to_bytes(),
                ));
                // SAFETY: `font_ptr` is valid until `_font_guard` drops.
                let index = u32::try_from(unsafe { (api.font_get_collection_index)(font_ptr) }).unwrap_or(0);
                if seen_faces.insert((path.clone(), index))
                    && let Some(family) = read_font_family_name(&path, index)
                {
                    out.push(family);
                }
            }

            if !out.is_empty() {
                return out;
            }
        }
    }

    scan_fonts_dir(Path::new("/system/fonts"))
}

pub(crate) fn scan_fonts_dir(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc") {
            out.extend(read_all_font_families_from_file(&path));
        }
    }
    out
}

pub(crate) fn read_font_family_name(path: &Path, collection_index: u32) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    read_font_family_from_reader(&mut reader, collection_index)
}

pub(crate) fn read_all_font_families_from_file(path: &Path) -> Vec<String> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let mut reader = BufReader::new(file);
    let mut magic = [0u8; 4];
    if reader.read_exact(&mut magic).is_err() {
        return Vec::new();
    }

    let face_count = if &magic == b"ttcf" {
        let mut header = [0u8; 8];
        if reader.read_exact(&mut header).is_err() {
            return Vec::new();
        }
        let num_fonts = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
        num_fonts.min(MAX_TTC_FONTS)
    } else if is_sfnt_magic(magic) {
        1
    } else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for index in 0..face_count {
        if reader.seek(SeekFrom::Start(0)).is_err() {
            break;
        }
        if let Some(name) = read_font_family_from_reader(&mut reader, index) {
            out.push(name);
        }
    }
    out
}

fn is_sfnt_magic(magic: [u8; 4]) -> bool {
    matches!(&magic, &[0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"typ1")
}

pub(crate) fn read_font_family_from_reader<R: Read + Seek>(reader: &mut R, collection_index: u32) -> Option<String> {
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic).ok()?;

    let sfnt_offset: u64 = if &magic == b"ttcf" {
        let mut ttc_rest = [0u8; 8];
        reader.read_exact(&mut ttc_rest).ok()?;
        let num_fonts = u32::from_be_bytes([ttc_rest[4], ttc_rest[5], ttc_rest[6], ttc_rest[7]]);
        if num_fonts > MAX_TTC_FONTS || collection_index >= num_fonts {
            return None;
        }
        let entry_offset = 12u64.checked_add(u64::from(collection_index).checked_mul(4)?)?;
        reader.seek(SeekFrom::Start(entry_offset)).ok()?;
        let mut offset_bytes = [0u8; 4];
        reader.read_exact(&mut offset_bytes).ok()?;
        u64::from(u32::from_be_bytes(offset_bytes))
    } else if is_sfnt_magic(magic) {
        if collection_index != 0 {
            return None;
        }
        0
    } else {
        return None;
    };

    reader.seek(SeekFrom::Start(sfnt_offset)).ok()?;
    let mut sfnt_header = [0u8; 12];
    reader.read_exact(&mut sfnt_header).ok()?;
    let sfnt_tag: [u8; 4] = sfnt_header[0..4].try_into().ok()?;
    if !is_sfnt_magic(sfnt_tag) {
        return None;
    }
    let num_tables = u16::from_be_bytes([sfnt_header[4], sfnt_header[5]]);

    let mut name_table_range: Option<(u32, u32)> = None;
    let mut record = [0u8; 16];
    for _ in 0..num_tables {
        reader.read_exact(&mut record).ok()?;
        if &record[0..4] == b"name" {
            // OpenType table record offsets are always relative to byte 0 of the file, even in TTCs.
            let offset = u32::from_be_bytes([record[8], record[9], record[10], record[11]]);
            let length = u32::from_be_bytes([record[12], record[13], record[14], record[15]]);
            name_table_range = Some((offset, length));
            break;
        }
    }

    let (offset, length) = name_table_range?;
    let length_usize = usize::try_from(length).ok()?;
    if !(6..=MAX_NAME_TABLE_BYTES).contains(&length_usize) {
        return None;
    }

    reader.seek(SeekFrom::Start(u64::from(offset))).ok()?;
    let mut name_data = vec![0u8; length_usize];
    reader.read_exact(&mut name_data).ok()?;
    parse_name_table(&name_data)
}

fn name_record_rank(platform_id: u16, encoding_id: u16, language_id: u16, name_id: u16) -> Option<u8> {
    let tier = match name_id {
        16 => 0u8,
        1 => 10u8,
        _ => return None,
    };
    let encoding_rank = match (platform_id, encoding_id, language_id) {
        (3, 1 | 10, 0x0409) => 0u8,
        (0, _, 0) => 1u8,
        (3, 1 | 10, _) => 2u8,
        (0, _, _) => 3u8,
        (3, 0, _) => 4u8,
        (1, 0, 0) => 5u8,
        (1, 0, _) => 6u8,
        _ => return None,
    };
    Some(tier + encoding_rank)
}

fn decode_utf16_be(bytes: &[u8]) -> Option<String> {
    let (chunks, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let units = chunks.iter().copied().map(u16::from_be_bytes);
    char::decode_utf16(units).collect::<Result<String, _>>().ok()
}

fn decode_mac_roman(bytes: &[u8]) -> String {
    #[rustfmt::skip]
    const HIGH: [char; 128] = [
        '\u{00C4}', '\u{00C5}', '\u{00C7}', '\u{00C9}', '\u{00D1}', '\u{00D6}', '\u{00DC}', '\u{00E1}',
        '\u{00E0}', '\u{00E2}', '\u{00E4}', '\u{00E3}', '\u{00E5}', '\u{00E7}', '\u{00E9}', '\u{00E8}',
        '\u{00EA}', '\u{00EB}', '\u{00ED}', '\u{00EC}', '\u{00EE}', '\u{00EF}', '\u{00F1}', '\u{00F3}',
        '\u{00F2}', '\u{00F4}', '\u{00F6}', '\u{00F5}', '\u{00FA}', '\u{00F9}', '\u{00FB}', '\u{00FC}',
        '\u{2020}', '\u{00B0}', '\u{00A2}', '\u{00A3}', '\u{00A7}', '\u{2022}', '\u{00B6}', '\u{00DF}',
        '\u{00AE}', '\u{00A9}', '\u{2122}', '\u{00B4}', '\u{00A8}', '\u{2260}', '\u{00C6}', '\u{00D8}',
        '\u{221E}', '\u{00B1}', '\u{2264}', '\u{2265}', '\u{00A5}', '\u{00B5}', '\u{2202}', '\u{2211}',
        '\u{220F}', '\u{03C0}', '\u{222B}', '\u{00AA}', '\u{00BA}', '\u{03A9}', '\u{00E6}', '\u{00F8}',
        '\u{00BF}', '\u{00A1}', '\u{00AC}', '\u{221A}', '\u{0192}', '\u{2248}', '\u{2206}', '\u{00AB}',
        '\u{00BB}', '\u{2026}', '\u{00A0}', '\u{00C0}', '\u{00C3}', '\u{00D5}', '\u{0152}', '\u{0153}',
        '\u{2013}', '\u{2014}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00F7}', '\u{25CA}',
        '\u{00FF}', '\u{0178}', '\u{2044}', '\u{20AC}', '\u{2039}', '\u{203A}', '\u{FB01}', '\u{FB02}',
        '\u{2021}', '\u{00B7}', '\u{201A}', '\u{201E}', '\u{2030}', '\u{00C2}', '\u{00CA}', '\u{00C1}',
        '\u{00CB}', '\u{00C8}', '\u{00CD}', '\u{00CE}', '\u{00CF}', '\u{00CC}', '\u{00D3}', '\u{00D4}',
        '\u{F8FF}', '\u{00D2}', '\u{00DA}', '\u{00DB}', '\u{00D9}', '\u{0131}', '\u{02C6}', '\u{02DC}',
        '\u{00AF}', '\u{02D8}', '\u{02D9}', '\u{02DA}', '\u{00B8}', '\u{02DD}', '\u{02DB}', '\u{02C7}',
    ];
    bytes
        .iter()
        .map(|&b| {
            if b < 0x80 {
                char::from(b)
            } else {
                HIGH[(b - 0x80) as usize]
            }
        })
        .collect()
}

pub(crate) fn parse_name_table(data: &[u8]) -> Option<String> {
    if data.len() < 6 {
        return None;
    }
    let count = usize::from(u16::from_be_bytes([data[2], data[3]]));
    let string_offset = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let records_end = 6usize.checked_add(count.checked_mul(12)?)?;
    if records_end > data.len() || string_offset > data.len() {
        return None;
    }

    let mut best: Option<(u8, String)> = None;
    for i in 0..count {
        let base = 6 + i * 12;
        let platform_id = u16::from_be_bytes([data[base], data[base + 1]]);
        let encoding_id = u16::from_be_bytes([data[base + 2], data[base + 3]]);
        let language_id = u16::from_be_bytes([data[base + 4], data[base + 5]]);
        let name_id = u16::from_be_bytes([data[base + 6], data[base + 7]]);
        let length = usize::from(u16::from_be_bytes([data[base + 8], data[base + 9]]));
        let offset = usize::from(u16::from_be_bytes([data[base + 10], data[base + 11]]));

        let Some(rank) = name_record_rank(platform_id, encoding_id, language_id, name_id) else {
            continue;
        };
        if best.as_ref().is_some_and(|(best_rank, _)| rank >= *best_rank) {
            continue;
        }

        let Some(start) = string_offset.checked_add(offset) else {
            continue;
        };
        let Some(end) = start.checked_add(length) else {
            continue;
        };
        if end > data.len() {
            continue;
        }
        let raw = &data[start..end];
        let decoded = match platform_id {
            0 | 3 => decode_utf16_be(raw),
            1 => Some(decode_mac_roman(raw)),
            _ => None,
        };
        if let Some(s) = decoded {
            let trimmed = s.trim_matches('\0').trim();
            if !trimmed.is_empty() {
                best = Some((rank, trimmed.to_owned()));
            }
        }
    }

    best.map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn utf16_be_bytes(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for unit in s.encode_utf16() {
            out.extend_from_slice(&unit.to_be_bytes());
        }
        out
    }

    type NameRecordSpec = (u16, u16, u16, u16, Vec<u8>);

    fn build_name_table(records: &[NameRecordSpec]) -> Vec<u8> {
        let count = u16::try_from(records.len()).expect("too many test records");
        let string_offset = 6u16 + count * 12;
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes()); // format 0
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&string_offset.to_be_bytes());

        let mut string_storage = Vec::new();
        for (platform_id, encoding_id, language_id, name_id, bytes) in records {
            let offset = u16::try_from(string_storage.len()).expect("string storage too large");
            let length = u16::try_from(bytes.len()).expect("string too long");
            out.extend_from_slice(&platform_id.to_be_bytes());
            out.extend_from_slice(&encoding_id.to_be_bytes());
            out.extend_from_slice(&language_id.to_be_bytes());
            out.extend_from_slice(&name_id.to_be_bytes());
            out.extend_from_slice(&length.to_be_bytes());
            out.extend_from_slice(&offset.to_be_bytes());
            string_storage.extend_from_slice(bytes);
        }
        out.extend_from_slice(&string_storage);
        out
    }

    fn build_sfnt_with_name_table(name_table: &[u8], file_offset_of_name: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]); // TrueType sfnt version
        out.extend_from_slice(&1u16.to_be_bytes()); // numTables
        out.extend_from_slice(&16u16.to_be_bytes()); // searchRange
        out.extend_from_slice(&0u16.to_be_bytes()); // entrySelector
        out.extend_from_slice(&0u16.to_be_bytes()); // rangeShift
        out.extend_from_slice(b"name");
        out.extend_from_slice(&0u32.to_be_bytes()); // checksum
        out.extend_from_slice(&file_offset_of_name.to_be_bytes());
        out.extend_from_slice(&u32::try_from(name_table.len()).unwrap().to_be_bytes());
        if file_offset_of_name == 28 {
            out.extend_from_slice(name_table);
        }
        out
    }

    fn build_single_sfnt(records: &[NameRecordSpec]) -> Vec<u8> {
        let name_table = build_name_table(records);
        build_sfnt_with_name_table(&name_table, 28)
    }

    fn build_ttc(faces: &[Vec<NameRecordSpec>]) -> Vec<u8> {
        let num_fonts = u32::try_from(faces.len()).unwrap();
        let header_size = 12 + faces.len() * 4;
        let face_header_size = 12 + 16; // 1 table record

        let mut face_offsets = Vec::with_capacity(faces.len());
        let mut name_tables = Vec::with_capacity(faces.len());
        let mut name_offsets = Vec::with_capacity(faces.len());

        let mut cursor = header_size;
        for records in faces {
            face_offsets.push(u32::try_from(cursor).unwrap());
            let name_table = build_name_table(records);
            let name_offset = u32::try_from(cursor + face_header_size).unwrap();
            cursor += face_header_size + name_table.len();
            name_tables.push(name_table);
            name_offsets.push(name_offset);
        }

        let mut out = Vec::with_capacity(cursor);
        out.extend_from_slice(b"ttcf");
        out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        out.extend_from_slice(&num_fonts.to_be_bytes());
        for off in &face_offsets {
            out.extend_from_slice(&off.to_be_bytes());
        }
        for (name_table, name_offset) in name_tables.iter().zip(name_offsets.iter()) {
            out.extend_from_slice(&build_sfnt_with_name_table(name_table, *name_offset));
            out.extend_from_slice(name_table);
        }
        out
    }

    #[test]
    fn prefers_typographic_family_and_english_us_windows_record() {
        let sfnt = build_single_sfnt(&[
            (3, 1, 0x0804, 1, utf16_be_bytes("Noto Sans Legacy CN")),
            (3, 1, 0x0409, 1, utf16_be_bytes("Noto Sans Thin")),
            (3, 1, 0x0804, 16, utf16_be_bytes("思源黑体")),
            (3, 1, 0x0409, 16, utf16_be_bytes("Noto Sans")),
        ]);
        let mut cursor = Cursor::new(sfnt);
        assert_eq!(
            read_font_family_from_reader(&mut cursor, 0).as_deref(),
            Some("Noto Sans")
        );
    }

    #[test]
    fn falls_back_to_name_id_1_and_mac_roman() {
        let sfnt = build_single_sfnt(&[(1, 0, 0, 1, b"Roboto".to_vec())]);
        let mut cursor = Cursor::new(sfnt);
        assert_eq!(read_font_family_from_reader(&mut cursor, 0).as_deref(), Some("Roboto"));
    }

    #[test]
    fn reads_distinct_families_from_ttc_collection() {
        let ttc = build_ttc(&[
            vec![(3, 1, 0x0409, 16, utf16_be_bytes("Noto Sans CJK SC"))],
            vec![(3, 1, 0x0409, 1, utf16_be_bytes("Noto Sans CJK JP"))],
        ]);
        let mut cursor0 = Cursor::new(&ttc);
        assert_eq!(
            read_font_family_from_reader(&mut cursor0, 0).as_deref(),
            Some("Noto Sans CJK SC")
        );
        let mut cursor1 = Cursor::new(&ttc);
        assert_eq!(
            read_font_family_from_reader(&mut cursor1, 1).as_deref(),
            Some("Noto Sans CJK JP")
        );
        let mut cursor_oob = Cursor::new(&ttc);
        assert_eq!(read_font_family_from_reader(&mut cursor_oob, 2), None);
    }

    #[test]
    fn rejects_malformed_or_non_font_data() {
        assert_eq!(read_font_family_from_reader(&mut Cursor::new(b""), 0), None);
        assert_eq!(
            read_font_family_from_reader(&mut Cursor::new(b"not a font at all"), 0),
            None
        );
        assert_eq!(parse_name_table(&[0, 0, 0, 1]), None);
    }

    #[test]
    fn scan_fonts_dir_reads_ttf_and_ttc_and_ignores_other_files() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("nsh-fonts-android-test-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        fs::write(
            dir.join("Roboto-Regular.ttf"),
            build_single_sfnt(&[(3, 1, 0x0409, 1, utf16_be_bytes("Roboto"))]),
        )
        .unwrap();
        fs::write(
            dir.join("NotoCJK.ttc"),
            build_ttc(&[
                vec![(3, 1, 0x0409, 16, utf16_be_bytes("Noto Sans CJK SC"))],
                vec![(3, 1, 0x0409, 16, utf16_be_bytes("Noto Sans CJK TC"))],
            ]),
        )
        .unwrap();
        fs::write(dir.join("fonts.xml"), b"<familyset/>").unwrap();

        let mut families = scan_fonts_dir(&dir);
        families.sort();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(families, vec!["Noto Sans CJK SC", "Noto Sans CJK TC", "Roboto"]);
    }

    #[test]
    fn smoke_reads_host_dejavu_sans_if_installed() {
        let dejavu = Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if dejavu.exists() {
            assert_eq!(read_font_family_name(dejavu, 0).as_deref(), Some("DejaVu Sans"));
        }
    }
}
