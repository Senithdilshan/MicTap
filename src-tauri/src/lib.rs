mod audio;
mod config;
mod mouse;

use std::str::FromStr;
use std::sync::Mutex;

use config::{Config, PttMode};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::{ManagerExt, MacosLauncher};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

const TRAY_ACTIVE: &[u8] = include_bytes!("../icons/tray-active.png");
const TRAY_MUTED: &[u8] = include_bytes!("../icons/tray-muted.png");

/// Live application state, guarded by a mutex behind Tauri's managed state.
struct Inner {
    config: Config,
    /// The user's chosen state (toggled by hotkey / tray / UI), ignoring PTT.
    base_muted: bool,
    /// True while the push-to-talk key is held down.
    ptt_active: bool,
    /// Guards against key auto-repeat firing the toggle multiple times.
    toggle_down: bool,
    toggle_shortcut: Option<Shortcut>,
    ptt_shortcut: Option<Shortcut>,
    config_path: std::path::PathBuf,
}

impl Inner {
    /// The mute state the audio device should actually be in right now.
    fn effective_muted(&self) -> bool {
        if self.ptt_active {
            match self.config.ptt_mode {
                PttMode::PushToTalk => false, // holding the key = talking = live
                PttMode::PushToMute => true,  // holding the key = muted
            }
        } else {
            self.base_muted
        }
    }
}

struct AppState(Mutex<Inner>);

#[derive(Clone, serde::Serialize)]
struct MicState {
    muted: bool,
    ptt_active: bool,
}

/// Apply the effective mute state to the device, update the tray, and notify the UI.
fn apply_and_broadcast(app: &AppHandle) {
    let (muted, ptt_active, mic_id) = {
        let state = app.state::<AppState>();
        let inner = state.0.lock().unwrap();
        (inner.effective_muted(), inner.ptt_active, inner.config.mic_id.clone())
    };
    audio::set_muted(muted, &mic_id);
    update_tray(app, muted);
    let _ = app.emit("mic-state", MicState { muted, ptt_active });
}

fn update_tray(app: &AppHandle, muted: bool) {
    if let Some(tray) = app.tray_by_id("main") {
        let bytes: &[u8] = if muted { TRAY_MUTED } else { TRAY_ACTIVE };
        if let Ok(img) = tauri::image::Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(img));
        }
        let tip = if muted { "MicTap — Muted" } else { "MicTap — Live" };
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// Flip the base mute state (from tray, UI, or the toggle hotkey).
fn toggle_mute(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        let mut inner = state.0.lock().unwrap();
        inner.base_muted = !inner.base_muted;
    }
    apply_and_broadcast(app);
}

// Shared hotkey actions, used by both the keyboard and mouse input paths.

fn toggle_pressed(app: &AppHandle) {
    let should = {
        let state = app.state::<AppState>();
        let mut inner = state.0.lock().unwrap();
        if inner.toggle_down {
            false // ignore key/button auto-repeat while held
        } else {
            inner.toggle_down = true;
            true
        }
    };
    if should {
        toggle_mute(app);
    }
}

fn toggle_released(app: &AppHandle) {
    app.state::<AppState>().0.lock().unwrap().toggle_down = false;
}

fn set_ptt(app: &AppHandle, active: bool) {
    app.state::<AppState>().0.lock().unwrap().ptt_active = active;
    apply_and_broadcast(app);
}

/// Called from the mouse listener thread. Reads the config to see whether this
/// button is the toggle or PTT binding, then runs the action on the main thread.
pub(crate) fn dispatch_mouse(app: &AppHandle, token: &str, pressed: bool) {
    let (is_toggle, is_ptt) = {
        let state = app.state::<AppState>();
        let inner = state.0.lock().unwrap();
        (inner.config.toggle_hotkey == token, inner.config.ptt_hotkey == token)
    };
    if !is_toggle && !is_ptt {
        return;
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if is_toggle {
            if pressed {
                toggle_pressed(&app2);
            } else {
                toggle_released(&app2);
            }
        } else {
            set_ptt(&app2, pressed);
        }
    });
}

fn show_settings(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn parse_shortcut(s: &str) -> Option<Shortcut> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    Shortcut::from_str(s).ok()
}

/// Re-parse the configured hotkeys and (re)register them with the OS.
fn reregister_shortcuts(app: &AppHandle) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let (toggle, ptt) = {
        let state = app.state::<AppState>();
        let mut inner = state.0.lock().unwrap();
        inner.toggle_shortcut = parse_shortcut(&inner.config.toggle_hotkey);
        inner.ptt_shortcut = parse_shortcut(&inner.config.ptt_hotkey);
        (inner.toggle_shortcut.clone(), inner.ptt_shortcut.clone())
    };

    if let Some(s) = toggle {
        let _ = gs.register(s);
    }
    if let Some(s) = ptt {
        // If PTT equals the toggle key this errors as already-registered; ignore.
        let _ = gs.register(s);
    }
}

fn handle_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    let state = app.state::<AppState>();
    let (is_toggle, is_ptt) = {
        let inner = state.0.lock().unwrap();
        (
            inner.toggle_shortcut.as_ref().is_some_and(|s| s == shortcut),
            inner.ptt_shortcut.as_ref().is_some_and(|s| s == shortcut),
        )
    };

    if is_toggle {
        match event.state() {
            ShortcutState::Pressed => toggle_pressed(app),
            ShortcutState::Released => toggle_released(app),
        }
    } else if is_ptt {
        set_ptt(app, matches!(event.state(), ShortcutState::Pressed));
    }
}

/// True if either binding is a mouse button (token starts with "Mouse").
fn has_mouse_binding(config: &Config) -> bool {
    config.toggle_hotkey.starts_with("Mouse") || config.ptt_hotkey.starts_with("Mouse")
}

/// Whether the low-level input hook should be running. It follows the user's
/// explicit "mouse hotkeys" switch, but a config that already has a mouse
/// binding counts as opted in (so upgrading from an older version keeps
/// working). Keyboard-only setups never install a hook at all.
fn wants_mouse_hook(config: &Config) -> bool {
    config.mouse_hotkeys || has_mouse_binding(config)
}

fn apply_autostart(app: &AppHandle, enabled: bool) {
    let manager = app.autolaunch();
    let _ = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
}

// ---------------- commands exposed to the settings window ----------------

#[tauri::command]
fn get_config(state: tauri::State<AppState>) -> Config {
    state.0.lock().unwrap().config.clone()
}

#[tauri::command]
fn get_state(state: tauri::State<AppState>) -> MicState {
    let inner = state.0.lock().unwrap();
    MicState {
        muted: inner.effective_muted(),
        ptt_active: inner.ptt_active,
    }
}

#[tauri::command]
fn set_config(app: AppHandle, state: tauri::State<AppState>, config: Config) {
    {
        let mut inner = state.0.lock().unwrap();
        inner.config = config.clone();
        let _ = config::save(&inner.config_path, &inner.config);
    }
    reregister_shortcuts(&app);
    apply_autostart(&app, config.launch_at_startup);
    audio::set_level(config.mic_level, &config.mic_id);
    apply_and_broadcast(&app);

    // The hook follows the switch: on the moment the user enables mouse hotkeys,
    // inert again the moment they turn it off.
    if wants_mouse_hook(&config) {
        mouse::start(app.clone());
    } else {
        mouse::stop();
    }
}

/// Read the live input level (0-100) of the chosen mic, or -1 if unavailable.
#[tauri::command]
fn get_mic_level(state: tauri::State<AppState>) -> i32 {
    let mic_id = state.0.lock().unwrap().config.mic_id.clone();
    audio::get_level(&mic_id)
}

/// True once the low-level input hook has been started in this session. The UI
/// uses it to note that turning mouse hotkeys back off needs a restart to fully
/// unload the hook.
#[tauri::command]
fn mouse_hook_running() -> bool {
    mouse::is_started()
}

#[tauri::command]
fn set_muted(app: AppHandle, state: tauri::State<AppState>, muted: bool) {
    state.0.lock().unwrap().base_muted = muted;
    apply_and_broadcast(&app);
}

/// The settings window calls this while recording a hotkey so the next mouse
/// button is reported back (via the "mouse-captured" event) instead of firing.
#[tauri::command]
fn list_mics() -> Vec<audio::MicDevice> {
    audio::list_microphones()
}

#[tauri::command]
fn begin_mouse_capture() {
    mouse::set_capturing(true);
}

#[tauri::command]
fn cancel_mouse_capture() {
    mouse::set_capturing(false);
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let toggle_item = MenuItemBuilder::with_id("toggle", "Toggle mute").build(app)?;
    let settings_item = MenuItemBuilder::with_id("settings", "Open settings").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit MicTap").build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&toggle_item)
        .separator()
        .item(&settings_item)
        .separator()
        .item(&quit_item)
        .build()?;

    let icon = tauri::image::Image::from_bytes(TRAY_ACTIVE)?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("MicTap")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => toggle_mute(app),
            "settings" => show_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(handle_shortcut)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            get_config,
            get_state,
            set_config,
            set_muted,
            list_mics,
            get_mic_level,
            mouse_hook_running,
            begin_mouse_capture,
            cancel_mouse_capture
        ])
        .on_window_event(|window, event| {
            // Closing the settings window hides it to the tray instead of quitting.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let config_path = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join("config.json");
            let config = config::load(&config_path);
            let base_muted = config.start_muted;
            let launch_at_startup = config.launch_at_startup;
            let needs_mouse_hook = wants_mouse_hook(&config);
            let (mic_level, mic_id) = (config.mic_level, config.mic_id.clone());

            app.manage(AppState(Mutex::new(Inner {
                config,
                base_muted,
                ptt_active: false,
                toggle_down: false,
                toggle_shortcut: None,
                ptt_shortcut: None,
                config_path,
            })));

            build_tray(app)?;

            let handle = app.handle().clone();
            reregister_shortcuts(&handle);
            apply_autostart(&handle, launch_at_startup);
            // Restore the configured input level before applying mute state.
            audio::set_level(mic_level, &mic_id);
            apply_and_broadcast(&handle);
            // Only install the global input hook if a mouse button is bound.
            if needs_mouse_hook {
                mouse::start(handle);
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building MicTap")
        .run(|_app, event| {
            if let RunEvent::ExitRequested { code, api, .. } = event {
                // Keep running in the tray when the window is closed (code = None).
                // Allow a real quit when we call app.exit(code) (code = Some).
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
