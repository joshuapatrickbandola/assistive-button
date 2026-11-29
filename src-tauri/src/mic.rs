//! Muting the microphone. The button shows it for as long as the mute lasts.
//!
//! Only a mute made here is shown. While it lasts, a thread listens for changes,
//! so the indicator also clears when something else unmutes the microphone or
//! Windows switches to one that is not muted. Nothing runs the rest of the time.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread;

use tauri::{AppHandle, Manager};

use crate::live;
use crate::report::log_error;

#[derive(Debug, PartialEq)]
enum Message {
    /// A watched microphone's volume or mute changed.
    Changed,
    /// Windows now uses a different default microphone.
    DeviceChanged,
}

#[derive(Default)]
pub struct Mic(Mutex<Option<Sender<Message>>>);

impl Mic {
    fn lock(&self) -> MutexGuard<'_, Option<Sender<Message>>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// COM calls get a thread of their own, set up for them.
fn on_com_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    thread::spawn(move || {
        wasapi::initialize_mta()
            .ok()
            .map_err(|error| error.to_string())?;
        work()
    })
    .join()
    .map_err(|_| "the microphone request failed".to_owned())?
}

#[tauri::command]
pub async fn mic_available() -> bool {
    on_com_thread(|| devices::muted().map_err(|error| error.to_string()))
        .is_ok_and(|state| state.is_some())
}

/// Whether the default microphone is muted, by this app or anything else.
#[tauri::command]
pub async fn mic_muted_get() -> Result<bool, String> {
    on_com_thread(|| {
        let state = devices::muted().map_err(|error| error.to_string())?;
        state.ok_or_else(|| "there is no microphone".to_owned())
    })
}

#[tauri::command]
pub async fn mic_set_muted(app: AppHandle, muted: bool) -> Result<(), String> {
    on_com_thread(move || devices::set_muted(muted).map_err(|error| error.to_string()))?;
    let mic = app.state::<Mic>();
    let mut watcher = mic.lock();
    match (&*watcher, muted) {
        // Already watching: let it look again, which also ends it after unmuting.
        (Some(sender), _) => {
            let _ = sender.send(Message::Changed);
        }
        (None, true) => {
            let (sender, receiver) = mpsc::channel();
            *watcher = Some(sender.clone());
            live::set_mic_muted(&app, true);
            let app = app.clone();
            thread::spawn(move || watch(app, sender, receiver));
        }
        (None, false) => {}
    }
    Ok(())
}

/// Runs while the mute made here is still in force.
fn watch(app: AppHandle, sender: Sender<Message>, receiver: Receiver<Message>) {
    let replaced = match devices::until_unmuted(sender, &receiver) {
        Ok(replaced) => replaced,
        Err(error) => {
            log_error!("could not watch the microphone: {error}");
            false
        }
    };
    app.state::<Mic>().lock().take();
    live::set_mic_muted(&app, false);
    if replaced {
        // Worth saying: the user believes they are muted.
        crate::capture::notify(
            &app,
            "Microphone is not muted",
            "Windows switched to a different microphone.",
        );
    }
}

#[cfg(windows)]
mod devices {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender};

    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::Endpoints::{
        IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
    };
    use windows::Win32::Media::Audio::{
        AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator,
        IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture,
        eCommunications, eConsole,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::{PCWSTR, Result};
    use windows_core::implement;

    use super::Message;

    fn enumerator() -> Result<IMMDeviceEnumerator> {
        // SAFETY: creates a documented system COM object; COM is initialised by
        // the caller's thread.
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    /// The default microphones. Calls and recording can use different ones.
    fn defaults(enumerator: &IMMDeviceEnumerator) -> Vec<IAudioEndpointVolume> {
        [eConsole, eCommunications]
            .into_iter()
            .filter_map(|role| {
                // SAFETY: calls on live interfaces. A role without a device fails.
                unsafe {
                    let device = enumerator.GetDefaultAudioEndpoint(eCapture, role).ok()?;
                    device.Activate(CLSCTX_ALL, None).ok()
                }
            })
            .collect()
    }

    /// Muted only if every default microphone is; `None` if there is none.
    fn all_muted(volumes: &[IAudioEndpointVolume]) -> Result<Option<bool>> {
        let mut muted = !volumes.is_empty();
        for volume in volumes {
            // SAFETY: a plain getter on a live interface.
            muted &= unsafe { volume.GetMute()? }.as_bool();
        }
        Ok((!volumes.is_empty()).then_some(muted))
    }

    pub fn muted() -> Result<Option<bool>> {
        all_muted(&defaults(&enumerator()?))
    }

    pub fn set_muted(muted: bool) -> std::result::Result<(), String> {
        let volumes = defaults(&enumerator().map_err(|error| error.to_string())?);
        if volumes.is_empty() {
            return Err("there is no microphone".into());
        }
        for volume in volumes {
            // SAFETY: a null event context is allowed.
            unsafe { volume.SetMute(muted, std::ptr::null()) }
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    #[implement(IAudioEndpointVolumeCallback)]
    struct VolumeChanged(Mutex<Sender<Message>>);

    impl IAudioEndpointVolumeCallback_Impl for VolumeChanged_Impl {
        fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
            send(&self.0, Message::Changed);
            Ok(())
        }
    }

    /// Callbacks must return at once and must not call back into the audio
    /// system, so they only pass a message on.
    #[implement(IMMNotificationClient)]
    struct DefaultChanged(Mutex<Sender<Message>>);

    impl IMMNotificationClient_Impl for DefaultChanged_Impl {
        fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
            Ok(())
        }
        fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
            Ok(())
        }
        fn OnDefaultDeviceChanged(&self, flow: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
            if flow == eCapture {
                send(&self.0, Message::DeviceChanged);
            }
            Ok(())
        }
        fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
            Ok(())
        }
    }

    fn send(sender: &Mutex<Sender<Message>>, message: Message) {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(message);
        }
    }

    /// Blocks until the default microphone is no longer muted. Returns true if
    /// that is because Windows switched microphones.
    pub fn until_unmuted(sender: Sender<Message>, receiver: &Receiver<Message>) -> Result<bool> {
        let enumerator = enumerator()?;
        let on_default: IMMNotificationClient = DefaultChanged(Mutex::new(sender.clone())).into();
        let on_volume: IAudioEndpointVolumeCallback = VolumeChanged(Mutex::new(sender)).into();
        // SAFETY: both callbacks stay alive until unregistered below.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&on_default)? };

        let mut switched = false;
        let result = loop {
            let volumes = defaults(&enumerator);
            for volume in &volumes {
                // SAFETY: as above.
                let _ = unsafe { volume.RegisterControlChangeNotify(&on_volume) };
            }
            let state = all_muted(&volumes);
            let message = match state {
                Ok(Some(true)) => receiver.recv().ok(),
                Ok(_) => None,
                Err(error) => {
                    unregister(&volumes, &on_volume);
                    break Err(error);
                }
            };
            unregister(&volumes, &on_volume);
            match message {
                Some(Message::DeviceChanged) => switched = true,
                // A change to the same microphone: someone unmuting it is not a switch.
                Some(Message::Changed) => switched = false,
                None => break Ok(switched),
            }
        };
        // SAFETY: unregisters the callback registered above.
        unsafe {
            let _ = enumerator.UnregisterEndpointNotificationCallback(&on_default);
        }
        result
    }

    fn unregister(volumes: &[IAudioEndpointVolume], callback: &IAudioEndpointVolumeCallback) {
        for volume in volumes {
            // SAFETY: unregisters what was registered on the same interface.
            let _ = unsafe { volume.UnregisterControlChangeNotify(callback) };
        }
    }
}

#[cfg(not(windows))]
mod devices {
    use std::sync::mpsc::{Receiver, Sender};

    use super::Message;

    pub fn muted() -> Result<Option<bool>, String> {
        Ok(None)
    }
    pub fn set_muted(_muted: bool) -> Result<(), String> {
        Err("only supported on Windows".into())
    }
    pub fn until_unmuted(_: Sender<Message>, _: &Receiver<Message>) -> Result<bool, String> {
        Ok(false)
    }
}
