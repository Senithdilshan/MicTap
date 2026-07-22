//! Cross-platform microphone mute control for the system default input device.

#[cfg(windows)]
mod windows_audio;
#[cfg(windows)]
pub use windows_audio::{is_muted, set_muted};

#[cfg(target_os = "macos")]
mod macos_audio;
#[cfg(target_os = "macos")]
pub use macos_audio::{is_muted, set_muted};

// Fallback so the crate still compiles on other platforms (e.g. local Linux dev).
#[cfg(not(any(windows, target_os = "macos")))]
mod fallback {
    pub fn is_muted() -> bool {
        false
    }
    pub fn set_muted(_muted: bool) {}
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use fallback::{is_muted, set_muted};
