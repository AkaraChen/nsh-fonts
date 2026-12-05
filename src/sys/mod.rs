#[cfg(any(target_os = "android", test))]
pub(crate) mod android;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android", target_env = "ohos"))
))]
mod linux;
#[cfg(target_env = "ohos")]
mod ohos;
#[cfg(target_arch = "wasm32")]
mod wasm;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "android")]
pub(crate) use android::families;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) use apple::families;
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android", target_env = "ohos"))
))]
pub(crate) use linux::families;
#[cfg(target_env = "ohos")]
pub(crate) use ohos::families;
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm::families;
#[cfg(target_os = "windows")]
pub(crate) use windows::families;

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android",
    target_arch = "wasm32",
    target_env = "ohos",
    unix
)))]
pub(crate) fn families() -> Vec<String> {
    Vec::new()
}
