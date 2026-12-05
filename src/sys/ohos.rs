//! HarmonyOS / OpenHarmony (`target_env = "ohos"`) placeholder.
//!
//! OHOS reports `target_os = "linux"`, so this backend routes it away from
//! desktop fontconfig and returns an empty list until an OHOS native font
//! backend is implemented (`crate::available()` is `false` on OHOS).

pub(crate) fn families() -> Vec<String> {
    Vec::new()
}
