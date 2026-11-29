# Feasibility note: Windows 11, single monitor

Tauri v2 fits everything in the plan on Windows. Tauri provides transparent, frameless, always-on-top, skip-taskbar windows, plus official autostart, global-shortcut and tray plugins. The webview is WebView2, already installed.

## Edge-bump button (Phase 1)
- One transparent, non-focusable, always-on-top overlay window, hidden while idle. Its window region (or full click-through during animations) keeps it from blocking other apps.
- The cursor is tracked with a `WH_MOUSE_LL` hook, so there is no polling and no window over the screen edges.
- Shapes are drawn by a small WebGL shader. No special permissions.
- Hiding the button from captures: `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` via the `windows` crate (Windows 10 2004+).

## Screen capture and recording (Phase 3)
- MVP: launch the OS tools. Screenshot via the `ms-screenclip:` URI (Snipping Tool region capture, copies to clipboard). Recording via Snipping Tool's recording mode or Game Bar (Win+Alt+R). This cannot show our own red-ring indicator, so it is only a stopgap.
- Native: Windows Graphics Capture (`windows` crate) for screenshots and frames, encoded to MP4 either with Media Foundation or an `ffmpeg` sidecar (a large binary, so I will ask before adding it). System audio via WASAPI loopback, mic via WASAPI capture.
- Permissions: none at the OS level on Windows 11 for screen capture. The mic needs Settings > Privacy > Microphone to allow desktop apps.

### Findings while building Phase 3
- Capture is built in (no Snipping Tool or ffmpeg): `windows-capture` for frames and MP4, `wasapi` for audio.
- `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` hides the transparent overlay from both Windows Graphics Capture and GDI.
- For recording: the library encodes HEVC by default, which not every PC can play, so H.264 must be requested.
- Windows delivers screen frames only when something changes. Frames must be sent to the encoder at a steady rate, or the picture runs ahead of the sound.
- Loopback audio delivers nothing during silence, and the encoder times audio by counting samples, so gaps must be filled with silence.
- With both fixes, sound and picture stayed within about 30ms over 16 seconds. The test recorder used about 63% of one core and up to 496 MB at 1080p.
- In the app, audio is placed by WASAPI's packet timestamps. In tests it trailed the picture by 12 to 82ms, apart from one reading of 129ms on the first sound a test played, with no drift.

## Media and Spotify (Phase 4)
- Windows Global System Media Transport Controls (GSMTC), via the `windows` crate (`Windows.Media.Control`). Works with Spotify and any player, no login, no Premium. It gives title, artist, album art, play/pause/next/previous, and change events (no polling).
- System volume through the Core Audio API (`IAudioEndpointVolume`).
- Spotify Web API (optional, later) needs OAuth PKCE and Premium for playback control. I will ask first.

### Findings while building Phase 4
- The media controls report changes through events, so nothing is polled. They have no volume, so the slider uses the output device's master volume (`IAudioEndpointVolume`).
- A separate panel window created on demand was ready in 115-250ms, fast enough not to keep one in memory.

## Other features (Phase 5-6)
- OCR: `Windows.Media.Ocr`. Color picker: GDI `GetPixel` or a capture overlay. Clipboard history: `AddClipboardFormatListener` (event-driven). Keep awake: `SetThreadExecutionState`. Lock: `LockWorkStation`. Dark/light toggle: registry values. Mic mute: Core Audio. Brightness: WMI, laptop or supported displays only, otherwise hidden via `isAvailable()`.
- Fullscreen detection: `SHQueryUserNotificationState`.
- Autostart: Tauri autostart plugin (registry Run key).

### Findings while building Phases 6 and 7
- Autostart does not use the Tauri plugin. The version checked (2.7.0) wrote the app's path without quotes, and would add the entry for all users if run as administrator, with no option to change either. The app writes its own quoted entry under the current user's `Run` key.
- Fullscreen apps are noticed through the notices an app bar receives, plus a hook on the front window changing. `SHQueryUserNotificationState` and the window's size and style then decide.
- Tauri's NSIS uninstaller already removes the startup entry named after the product.
- The built app needs no Visual C++ redistributable.
- Asking the web view for its low memory level while hidden moves memory out of RAM without reducing the private total.

## Permissions summary
Nothing requires admin rights. Only the microphone privacy toggle applies (recording audio, mic mute).

## Risks
- Games or protected content may block capture.
- Installer: the unsigned installer triggers a SmartScreen warning.