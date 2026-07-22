//! Windows microphone mute via the Core Audio (WASAPI) endpoint volume API.
//!
//! When no specific mic is chosen we mute BOTH the default device (`eConsole`,
//! used by recorders/games) and the default communications device
//! (`eCommunications`, used by voice apps). When the user picks a specific mic
//! in settings, we mute exactly that device by its id.

use windows::core::{Result, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::PropVariantToStringAlloc;

use super::MicDevice;

/// Append a line to a small log file so mute problems can be diagnosed on a
/// user's machine (release builds have no console). Path: %TEMP%\mictap.log
fn log(msg: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("mictap.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

fn endpoint_for_role(
    enumerator: &IMMDeviceEnumerator,
    role: ERole,
) -> Result<IAudioEndpointVolume> {
    unsafe {
        let device = enumerator.GetDefaultAudioEndpoint(eCapture, role)?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

fn endpoint_by_id(enumerator: &IMMDeviceEnumerator, id: &str) -> Result<IAudioEndpointVolume> {
    unsafe {
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let device = enumerator.GetDevice(PCWSTR(wide.as_ptr()))?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

/// Take ownership of a COM-allocated wide string and free it.
unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

unsafe fn friendly_name(device: &IMMDevice) -> String {
    let store = match device.OpenPropertyStore(STGM_READ) {
        Ok(s) => s,
        Err(_) => return String::new(),
    };
    let prop = match store.GetValue(&PKEY_Device_FriendlyName) {
        Ok(p) => p,
        Err(_) => return String::new(),
    };
    match PropVariantToStringAlloc(&prop) {
        Ok(pw) => pwstr_to_string(pw),
        Err(_) => String::new(),
    }
}

fn set_endpoint(endpoint: &IAudioEndpointVolume, muted: bool) -> Result<()> {
    unsafe { endpoint.SetMute(BOOL::from(muted), std::ptr::null()) }
}

/// List active input devices for the settings picker.
pub fn list_microphones() -> Vec<MicDevice> {
    let mut out = Vec::new();
    let enumerator = match enumerator() {
        Ok(e) => e,
        Err(_) => return out,
    };
    unsafe {
        let collection = match enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
            Ok(c) => c,
            Err(_) => return out,
        };
        let count = collection.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(device) = collection.Item(i) {
                let id = device.GetId().map(|p| pwstr_to_string(p)).unwrap_or_default();
                if id.is_empty() {
                    continue;
                }
                let mut name = friendly_name(&device);
                if name.is_empty() {
                    name = "Microphone".to_string();
                }
                out.push(MicDevice { id, name });
            }
        }
    }
    out
}

/// Mute or unmute either the chosen mic (if `mic_id` is set) or both default roles.
pub fn set_muted(muted: bool, mic_id: &str) {
    let enumerator = match enumerator() {
        Ok(e) => e,
        Err(e) => {
            log(&format!("set_muted({muted}): enumerator error: {e}"));
            return;
        }
    };

    if !mic_id.is_empty() {
        match endpoint_by_id(&enumerator, mic_id) {
            Ok(endpoint) => match set_endpoint(&endpoint, muted) {
                Ok(()) => log(&format!("set_muted({muted}) device=ok")),
                Err(e) => log(&format!("set_muted({muted}) device error: {e}")),
            },
            Err(e) => {
                log(&format!(
                    "set_muted({muted}) chosen device unavailable ({e}); using defaults"
                ));
                mute_defaults(&enumerator, muted);
            }
        }
    } else {
        mute_defaults(&enumerator, muted);
    }
}

fn mute_defaults(enumerator: &IMMDeviceEnumerator, muted: bool) {
    let mut status = String::new();
    for (name, role) in [("console", eConsole), ("comms", eCommunications)] {
        match endpoint_for_role(enumerator, role) {
            Ok(endpoint) => match set_endpoint(&endpoint, muted) {
                Ok(()) => status.push_str(&format!(" {name}=ok")),
                Err(e) => status.push_str(&format!(" {name}=err({e})")),
            },
            Err(e) => status.push_str(&format!(" {name}=none({e})")),
        }
    }
    log(&format!("set_muted({muted}) default:{status}"));
}

/// Returns true if the chosen (or default communications) mic is muted.
pub fn is_muted(mic_id: &str) -> bool {
    let enumerator = match enumerator() {
        Ok(e) => e,
        Err(_) => return false,
    };
    let endpoint = if mic_id.is_empty() {
        endpoint_for_role(&enumerator, eCommunications)
    } else {
        endpoint_by_id(&enumerator, mic_id)
    };
    match endpoint {
        Ok(endpoint) => unsafe { endpoint.GetMute().map(|b| b.as_bool()).unwrap_or(false) },
        Err(_) => false,
    }
}
