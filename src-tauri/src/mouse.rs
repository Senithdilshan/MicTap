//! Global mouse-button hotkeys.
//!
//! The `global-shortcut` plugin only handles the keyboard, so mouse buttons are
//! captured here with a low-level system hook (`rdev`) running on its own
//! thread. To avoid guessing platform-specific button codes for side buttons
//! (Mouse4/Mouse5), the settings window enters a short "capture" mode and we
//! record the *exact* token the hook reports — the same token is then matched at
//! runtime, so it always lines up regardless of how the OS numbers the button.

use std::sync::atomic::{AtomicBool, Ordering};

use rdev::{listen, Button, Event, EventType};
use tauri::{AppHandle, Emitter};

static CAPTURING: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

/// When true, the next non-left mouse button is reported to the UI instead of
/// being treated as a hotkey.
pub fn set_capturing(on: bool) {
    CAPTURING.store(on, Ordering::SeqCst);
}

/// Stable string token for a mouse button. Left is reserved for normal clicking.
pub fn button_token(btn: &Button) -> String {
    match btn {
        Button::Left => "MouseLeft".to_string(),
        Button::Right => "MouseRight".to_string(),
        Button::Middle => "MouseMiddle".to_string(),
        Button::Unknown(n) => format!("MouseX{n}"),
    }
}

/// Spawn the background listener. Only ever starts the low-level hook once, and
/// only when the caller has decided a mouse binding actually exists — so a
/// keyboard-only setup never installs a global input hook (anti-cheat friendly).
pub fn start(app: AppHandle) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let handler = move |event: Event| match event.event_type {
            EventType::ButtonPress(btn) => {
                if matches!(btn, Button::Left) {
                    return; // never hijack the left button
                }
                let token = button_token(&btn);
                if CAPTURING.swap(false, Ordering::SeqCst) {
                    let _ = app.emit("mouse-captured", token);
                } else {
                    crate::dispatch_mouse(&app, &token, true);
                }
            }
            EventType::ButtonRelease(btn) => {
                if matches!(btn, Button::Left) {
                    return;
                }
                crate::dispatch_mouse(&app, &button_token(&btn), false);
            }
            _ => {}
        };

        if let Err(e) = listen(handler) {
            eprintln!("MicTap: mouse listener could not start: {e:?}");
        }
    });
}
