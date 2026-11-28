//! The Windows output volume: the default playback device's master level.

use serde::Serialize;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::Result;
use windows_core::implement;

use super::session::Notify;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Level {
    /// 0 to 1, as the Windows volume slider shows it.
    pub level: f32,
    pub muted: bool,
}

#[implement(IAudioEndpointVolumeCallback)]
struct Changed(Notify);

impl IAudioEndpointVolumeCallback_Impl for Changed_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        (self.0)();
        Ok(())
    }
}

struct Device {
    id: String,
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: unregisters the callback registered when this was created.
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.callback);
        }
    }
}

pub struct Volume {
    enumerator: IMMDeviceEnumerator,
    device: Option<Device>,
    notify: Notify,
}

impl Volume {
    /// The calling thread must have COM initialised.
    pub fn new(notify: Notify) -> Result<Self> {
        // SAFETY: creates a documented system COM object.
        let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        Ok(Self {
            enumerator,
            device: None,
            notify,
        })
    }

    /// The default device right now, which the user may have switched.
    fn device(&mut self) -> Result<&IAudioEndpointVolume> {
        // SAFETY: calls on live COM objects; the id string is freed after copying.
        let (endpoint, id) = unsafe {
            let endpoint = self
                .enumerator
                .GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let raw = endpoint.GetId()?;
            let id = raw.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as *const _));
            (endpoint, id)
        };
        if self.device.as_ref().is_none_or(|device| device.id != id) {
            self.device = None;
            let callback: IAudioEndpointVolumeCallback = Changed(self.notify.clone()).into();
            // SAFETY: as above; the callback is kept for as long as it is registered.
            let volume: IAudioEndpointVolume = unsafe { endpoint.Activate(CLSCTX_ALL, None)? };
            unsafe { volume.RegisterControlChangeNotify(&callback)? };
            self.device = Some(Device {
                id,
                volume,
                callback,
            });
        }
        match &self.device {
            Some(device) => Ok(&device.volume),
            None => unreachable!("a device was just stored"),
        }
    }

    pub fn read(&mut self) -> Result<Level> {
        let volume = self.device()?;
        // SAFETY: plain getters on a live interface.
        unsafe {
            Ok(Level {
                level: volume.GetMasterVolumeLevelScalar()?,
                muted: volume.GetMute()?.as_bool(),
            })
        }
    }

    /// Sets the level; turning it up also unmutes, as the Windows slider does.
    pub fn set_level(&mut self, level: f32) -> Result<()> {
        let volume = self.device()?;
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            return Ok(());
        };
        // SAFETY: a null event context is allowed.
        unsafe {
            volume.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
            if level > 0.0 {
                volume.SetMute(false, std::ptr::null())?;
            }
        }
        Ok(())
    }

    pub fn set_muted(&mut self, muted: bool) -> Result<()> {
        // SAFETY: a null event context is allowed.
        unsafe { self.device()?.SetMute(muted, std::ptr::null()) }
    }
}
