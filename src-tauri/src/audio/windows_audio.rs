//! Windows microphone mute via the Core Audio (WASAPI) endpoint volume API.
//! Mutes the *default communications capture device* — the mic games and voice
//! chat apps use — so the mute is truly system-wide.

use windows::core::Result;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

/// Acquire the default capture endpoint volume interface and run `f` on it.
fn with_endpoint<T>(f: impl FnOnce(&IAudioEndpointVolume) -> Result<T>) -> Result<T> {
    unsafe {
        // Safe to call repeatedly; returns S_FALSE if this thread already init'd COM.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eCapture, eCommunications)?;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        f(&endpoint)
    }
}

/// Returns true if the default mic is currently muted.
pub fn is_muted() -> bool {
    with_endpoint(|endpoint| unsafe { endpoint.GetMute().map(|b| b.as_bool()) }).unwrap_or(false)
}

/// Mute or unmute the default mic.
pub fn set_muted(muted: bool) {
    let result = with_endpoint(|endpoint| unsafe {
        endpoint.SetMute(BOOL::from(muted), std::ptr::null())
    });
    if let Err(e) = result {
        eprintln!("MicTap: failed to set mute state: {e}");
    }
}
