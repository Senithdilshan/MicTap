//! macOS microphone mute.
//!
//! Rather than link against CoreAudio directly, we drive the system input
//! volume through `osascript`, which is present on every macOS install. Setting
//! the input volume to 0 silences the default mic system-wide; restoring it
//! brings the mic back to its previous level. This keeps the binary tiny and
//! avoids any native audio FFI.

use std::process::Command;
use std::sync::Mutex;

use super::MicDevice;

/// Remembers the last non-zero input volume so unmuting restores it.
static LAST_VOLUME: Mutex<i32> = Mutex::new(75);

/// macOS controls only the system default input via `osascript`, so the picker
/// shows just "System default" (returned as an empty list here).
pub fn list_microphones() -> Vec<MicDevice> {
    Vec::new()
}

fn run_osascript(script: &str) -> Option<String> {
    let output = Command::new("osascript").arg("-e").arg(script).output().ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        None
    }
}

/// Current system input volume, 0..100. Returns 0 if it can't be read.
fn current_input_volume() -> i32 {
    run_osascript("input volume of (get volume settings)")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0)
}

/// Returns true if the mic input volume is at zero. `mic_id` is ignored on macOS.
pub fn is_muted(_mic_id: &str) -> bool {
    current_input_volume() <= 0
}

/// Mute (input volume 0) or unmute (restore the remembered volume).
/// `mic_id` is ignored on macOS — only the system default input is controlled.
pub fn set_muted(muted: bool, _mic_id: &str) {
    if muted {
        let current = current_input_volume();
        if current > 0 {
            *LAST_VOLUME.lock().unwrap() = current;
        }
        let _ = run_osascript("set volume input volume 0");
    } else {
        let mut restore = *LAST_VOLUME.lock().unwrap();
        if restore <= 0 {
            restore = 75;
        }
        let _ = run_osascript(&format!("set volume input volume {restore}"));
    }
}
