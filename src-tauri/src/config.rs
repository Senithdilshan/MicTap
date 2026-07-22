use serde::{Deserialize, Serialize};
use std::path::Path;

/// What the push-to-talk key does while it is held down.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PttMode {
    /// Hold to talk: mic is live only while the key is held.
    PushToTalk,
    /// Hold to mute (a "cough button"): mic is muted only while the key is held.
    PushToMute,
}

impl Default for PttMode {
    fn default() -> Self {
        PttMode::PushToTalk
    }
}

/// Persisted user settings. `#[serde(default)]` keeps old config files loadable
/// when new fields are added later.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Accelerator string for the mute/unmute toggle, e.g. "F1" or "Control+Shift+M".
    pub toggle_hotkey: String,
    /// Accelerator string for push-to-talk / push-to-mute. Empty = disabled.
    pub ptt_hotkey: String,
    pub ptt_mode: PttMode,
    /// Which microphone to mute. Empty = system default. (Windows only.)
    pub mic_id: String,
    /// Start with the mic muted when MicTap launches.
    pub start_muted: bool,
    /// Launch MicTap automatically when the user logs in.
    pub launch_at_startup: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            toggle_hotkey: "F1".to_string(),
            ptt_hotkey: String::new(),
            ptt_mode: PttMode::PushToTalk,
            mic_id: String::new(),
            start_muted: false,
            launch_at_startup: false,
        }
    }
}

/// Load config from disk, falling back to defaults on any error.
pub fn load(path: &Path) -> Config {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Persist config to disk, creating the parent directory if needed.
pub fn save(path: &Path, cfg: &Config) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, json)
}
