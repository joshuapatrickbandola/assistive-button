# Feasibility note: Windows 11, single monitor

Tauri v2 fits everything in the plan on Windows. Tauri provides transparent, frameless, always-on-top, skip-taskbar windows, plus official autostart, global-shortcut and tray plugins. The webview is WebView2, already installed.

## Floating button (Phase 1)
- Transparent, undecorated, always-on-top window sized to the circle. Click-through outside the circle comes from sizing the window to the circle when collapsed (and `set_ignore_cursor_events` if needed).
- Monitor and DPI info comes from Tauri's monitor APIs; if a saved monitor is gone, fall back to the primary display. No special permissions.
- Hiding the button from captures: `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` via the `windows` crate (Windows 10 2004+).

## Screen capture and recording (Phase 3)
- MVP: launch the OS tools. Screenshot via the `ms-screenclip:` URI (Snipping Tool region capture, copies to clipboard). Recording via Snipping Tool's recording mode or Game Bar (Win+Alt+R). This cannot show our own red-ring indicator, so it is only a stopgap.
- Native: Windows Graphics Capture (`windows` crate) for screenshots and frames, encoded to MP4 either with Media Foundation or an `ffmpeg` sidecar (a large binary, so I will ask before adding it). System audio via WASAPI loopback, mic via WASAPI capture.
- Permissions: none at the OS level on Windows 11 for screen capture. The mic needs Settings > Privacy > Microphone to allow desktop apps.

## Media and Spotify (Phase 4)
- Windows Global System Media Transport Controls (GSMTC), via the `windows` crate (`Windows.Media.Control`). Works with Spotify and any player, no login, no Premium. It gives title, artist, album art, play/pause/next/previous, and change events (no polling).
- System volume through the Core Audio API (`IAudioEndpointVolume`).
- Spotify Web API (optional, later) needs OAuth PKCE and Premium for playback control. I will ask first.

## Other features (Phase 5-6)
- OCR: `Windows.Media.Ocr`. Color picker: GDI `GetPixel` or a capture overlay. Clipboard history: `AddClipboardFormatListener` (event-driven). Keep awake: `SetThreadExecutionState`. Lock: `LockWorkStation`. Dark/light toggle: registry values. Mic mute: Core Audio. Brightness: WMI, laptop or supported displays only, otherwise hidden via `isAvailable()`.
- Fullscreen detection: `SHQueryUserNotificationState`.
- Autostart: Tauri autostart plugin (registry Run key).

## Permissions summary
Nothing requires admin rights. Only the microphone privacy toggle applies (recording audio, mic mute).

## Risks
- Games or protected content may block capture.
- Installer: the unsigned installer triggers a SmartScreen warning.