# nsh-fonts

Cross-platform system font family enumeration for [Native Shell](https://nsh.dev) apps in Rust and TSX.

`nsh-fonts` enumerates the installed system font families on each native platform, returning a sorted, deduplicated list of family names (`Vec<String>` / `string[]`).

## Installation

### Native Shell TSX app

```sh
nsh add github:AkaraChen/nsh-fonts
```

### Pure Rust crate (without NSH bindings)

```toml
[dependencies]
nsh-fonts = { git = "https://github.com/AkaraChen/nsh-fonts", default-features = false }
```

Keep default features enabled (`features = ["nsh"]`) to register the `#[native_module("nsh-fonts")]` module automatically for Native Shell apps.

## TSX Usage

```tsx
import { Fonts } from "nsh-fonts";

if (Fonts.available()) {
  const families = Fonts.families();
  console.log(`Found ${families.length} font families`, families.slice(0, 10));
}
```

### TSX API Summary

| Member | Description |
|---|---|
| `Fonts.available()` | Returns `true` when native system font enumeration is supported (`false` on web/`wasm32`). |
| `Fonts.info()` | Returns `{ version: string, available: boolean }` crate metadata. |
| `Fonts.families()` | Returns sorted, deduplicated system font family names (`string[]`), or `[]` when unavailable. |

## Rust Usage

```rust
use nsh_fonts::{available, families};

if available() {
    for family in families() {
        println!("{family}");
    }
}
```

## Platform Backends

| Platform | Backend | Notes |
|---|---|---|
| **macOS / iOS** | CoreText (`CTFontManagerCopyAvailableFontFamilyNames`) | Queries visible font family names directly from CoreText. |
| **Windows** | DirectWrite (`IDWriteFactory::GetSystemFontCollection`) | Resolves localized family names (user locale, falling back to `en-us` and index `0`). |
| **Linux / BSD** | Fontconfig (`FcFontList` with `FC_FAMILY`) | Dynamically loads `libfontconfig.so.1` via `yeslogic-fontconfig-sys` (`dlopen`), avoiding build-time `-dev` headers and never calling `FcFini()`. |
| **Android** | NDK `ASystemFontIterator` (API 29+) via `dlopen` + OpenType/TTC `name` table reader | Falls back to scanning `/system/fonts` on Android API < 29. |
| **Web (`wasm32`)** | Empty list (`available() == false`) | Browsers gate `window.queryLocalFonts()` behind user activation at the app layer. |
| **HarmonyOS / OpenHarmony (`target_env = "ohos"`)** | Native Drawing `OH_Drawing_FontParser` (API 12+) via `ohos-drawing-sys` | Lists system font names, preferring each descriptor's `fontFamily` when `GetFontByName` succeeds. Documented for phone and PC/2-in-1 only; returns `[]` on failure. Does **not** scan `/system/fonts` (third-party apps usually lack access). Does not use `nsh-platform-harmonyos` (that crate covers app directories, not fonts). |

## License

Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
