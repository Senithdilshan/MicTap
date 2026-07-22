//! Cross-platform microphone mute control.

/// A selectable input device shown in the settings picker.
#[derive(Clone, serde::Serialize)]
pub struct MicDevice {
    pub id: String,
    pub name: String,
}

#[cfg(windows)]
mod windows_audio;
#[cfg(windows)]
pub use windows_audio::{is_muted, list_microphones, set_muted};

#[cfg(target_os = "macos")]
mod macos_audio;
#[cfg(target_os = "macos")]
pub use macos_audio::{is_muted, list_microphones, set_muted};

// Fallback so the crate still compiles on other platforms (e.g. local Linux dev).
#[cfg(not(any(windows, target_os = "macos")))]
mod fallback {
    use super::MicDevice;
    pub fn is_muted(_mic_id: &str) -> bool {
        false
    }
    pub fn set_muted(_muted: bool, _mic_id: &str) {}
    pub fn list_microphones() -> Vec<MicDevice> {
        Vec::new()
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use fallback::{is_muted, list_microphones, set_muted};
