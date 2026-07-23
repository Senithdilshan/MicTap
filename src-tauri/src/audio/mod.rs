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
pub use windows_audio::{get_level, list_microphones, set_level, set_muted};

#[cfg(target_os = "macos")]
mod macos_audio;
#[cfg(target_os = "macos")]
pub use macos_audio::{get_level, list_microphones, set_level, set_muted};

// Fallback so the crate still compiles on other platforms (e.g. local Linux dev).
#[cfg(not(any(windows, target_os = "macos")))]
mod fallback {
    use super::MicDevice;
    pub fn set_muted(_muted: bool, _mic_id: &str) {}
    pub fn set_level(_level: i32, _mic_id: &str) {}
    pub fn get_level(_mic_id: &str) -> i32 {
        -1
    }
    pub fn list_microphones() -> Vec<MicDevice> {
        Vec::new()
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
pub use fallback::{get_level, list_microphones, set_level, set_muted};
