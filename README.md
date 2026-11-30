# Assistive Button

A quick-action button for the desktop, similar to iPhone's AssistiveTouch. It stays hidden inside the screen edges until you pull it out. Clicking it opens a radial menu of quick actions, including screenshots, screen recording and music controls. Built with Tauri v2 (Rust) and plain TypeScript + Vite.

Status: version 1.0.1 built, in testing. See [docs/PROJECT_SPEC.md](docs/PROJECT_SPEC.md) for the plan and [docs/FEASIBILITY.md](docs/FEASIBILITY.md) for the Windows feasibility note. [docs/TEST_CHECKLIST.md](docs/TEST_CHECKLIST.md) lists what has yet to be tried by hand.

## Features

- **Out of sight until wanted:** nothing is on screen until you rest the pointer on an edge or press the shortcut.
- **Screen capture:** screenshots and MP4 recordings of the screen or a region, with the computer's sound and optionally the microphone.
- **Tools:** text from screen, a color picker, a quick note, a focus timer and an optional clipboard history.
- **System:** volume and brightness, microphone mute, keep awake, dark mode, show desktop and lock screen.
- **Launch:** your own folders, apps, files and links.
- **Music:** what is playing, playback controls and the volume, for any player Windows knows about.
- **Yours to arrange:** a settings window, a radial or grid menu, light and dark themes, and actions you can turn off or reorder.
- **Out of the way:** a tray icon to pause or quit, hiding while a fullscreen app is in front, and starting when you sign in.

It runs on Windows 11. It has been used on one 1920x1080 screen at 100% scale; several monitors and other scales are handled in the code but have not been tried.

## Install

Download `Assistive.Button_1.0.1_x64-setup.exe` from the repository's **Releases** page, or [build it](#building-from-source), and run it. It installs for your account only, into `%LOCALAPPDATA%\Assistive Button`, without administrator rights, and adds a Start menu shortcut. It needs the WebView2 runtime, which Windows 11 includes; if it is missing, the installer downloads it from Microsoft.

- **The installer is not signed**, so Windows may say it "protected your PC". Choose **More info**, then **Run anyway**, but only for a file you got from this project. Some security software may also flag it, since the app watches the mouse to notice the screen edges.
- **Quit the app first** (tray icon > **Quit**) before installing, updating or uninstalling. The installer offers to close an installed copy, but it ends it at once, so a running recording would be unplayable. It does not notice a copy run from somewhere else, such as one you built; the new one would then close as soon as it opened, since only one can run.
- **Updating:** run the newer installer. Your settings, quick note and startup choice are kept. If it asks whether to uninstall first, either answer keeps them, as long as you do not tick the box to delete the app's data.
- **Uninstalling:** use Windows Settings > Apps > Installed apps. This removes the app, its shortcuts and its startup entry. Your settings and quick note stay in `%APPDATA%\com.assistivebutton.app`. Screenshots and recordings are not deleted.
- **Leave "Delete the application data" unticked unless you mean it.** It **permanently deletes your settings, your quick note** and the log. They do not go to the Recycle Bin.

## Using the button

1. Rest the cursor against the left or top edge for a moment. A black bump grows out where the cursor is, and follows it along the edge.
2. Press on the bump and drag away from the edge. Past about 40px it pinches off into a button. Let go sooner and it snaps back.
3. Drag the button where you like. When you let go, it slides to the nearest edge and sticks there. Leave it alone for 3 seconds and that edge absorbs it.

No bump appears while a mouse button is held, within 40px of a corner, while a [fullscreen app](#fullscreen-apps-and-games) is in front, on the right edge or the taskbar edge (by default), or where two monitors meet. The right edge still takes the button when it sticks or is absorbed. With Windows "Animation effects" turned off, simple fades replace the liquid motion.

The 3-second timer restarts while the button is hovered or dragged, and does not run while the menu is open.

## Keyboard shortcuts

| Where | Keys | Does |
|---|---|---|
| Anywhere | `Ctrl+Alt+B` (can be changed in [Settings](#settings)) | Opens or closes the menu, bringing the button out if needed. During a recording it stops the recording; with a panel open it closes the panel |
| Menu | Arrow keys, `Tab`, `Shift+Tab`; `Home`, `End` | Move between actions |
| Menu | `Enter` or `Space` | Runs the selected action |
| Menu | `Esc`; `Backspace` in a group | Goes back a level; `Esc` on the first level closes the menu |
| Choosing a region | `Esc` | Cancels |
| Color picker | Arrow keys, with `Shift` for 10 pixels | Moves one pixel |
| Color picker | `Enter` or `Space` | Copies the color |
| Launch list and clipboard history | `Up`, `Down`, `Enter` | Move and choose |
| Any panel | `Esc` | Closes it |
| Settings, on a drag handle | `Up`, `Down` | Moves that item |
| Settings, while recording a shortcut | `Esc` | Cancels |

## The tray icon

The app has an icon in the notification area (a black circle; Windows may keep it behind the `^` button). Click it for:

| Item | Does |
|---|---|
| **Show button** / **Hide button** | Brings the button out near the pointer, or puts it away. A shown button is absorbed again if left alone. A button you hide stays hidden even while the microphone is muted or a timer runs, until you bring it back or another such state begins |
| **Pause for 1 hour** / **Resume** | No button, edge bumps or shortcut until the hour is up or you resume. A focus timer keeps running and still shows its notices; a muted microphone stays muted |
| **Settings** | Opens the [settings window](#settings) |
| **Quit** | Closes the app. A running recording is saved first, which it waits up to 20 seconds for |

While the screen is being recorded, Hide and Pause are unavailable, so the recording stays in sight. Hovering the icon says whether the app is paused or recording.

Only one copy of the app runs. Opening it again ends a pause and shows the button.

## The menu

Click the button, or press `Ctrl+Alt+B` anywhere. If the button is hidden, the shortcut pops it out of the edge nearest the cursor. The items fan out away from the edges. With the layout set to **Grid**, they sit in rows on a small panel beside the button instead.

It can be used entirely from the [keyboard](#keyboard-shortcuts).

The menu also closes when you choose an action, click the button again, drag it, click elsewhere or switch apps. The button stays out while the menu is open. The app takes keyboard focus only while the menu is open, and gives it back when you close it from the keyboard or the menu. The menu follows the [theme](#settings) you choose, which by default is the Windows one.

## Menu groups

| Item | Holds |
|---|---|
| **Capture** | Region and full-screen screenshots and recordings |
| **Tools** | Text from screen, color picker, quick note, focus timer, clipboard history (when turned on) |
| **System** | Volume and brightness, mute microphone, keep awake, dark mode, show desktop, lock screen |
| **Launch** | A list of folders and your favorites |
| **Music** | The music panel |

You can turn actions off and change the order of groups and of the actions within them in [Settings](#settings). An action cannot be moved to another group.

Choosing a group fans its actions out in place of the first ring. **Back**, `Esc` or `Backspace` returns, and `Esc` again closes the menu. A group with nothing available is hidden.

### Text from screen

Drag around some text on the frozen screen and it is copied. It uses the text recognition built into Windows, which works offline; nothing leaves your computer. It reads your Windows languages. To read in one particular installed language, choose it under **Text from screen** in [Settings](#settings). Recognition can make mistakes, so check what you paste. If nothing is found, the clipboard is left as it was. The popup shows the start of the copied text.

### Color picker

The screen freezes, undimmed, with a magnifier beside the pointer showing the pixel's color. Click to copy it. Arrow keys move one pixel (10 with `Shift`), `Enter` or `Space` picks and `Esc` cancels. Choose HEX (`#12C896`) or RGB under **Tools** in [Settings](#settings); the popup shows both. Both screen tools work on the button's monitor.

### Quick note

A small floating note beside the button that saves as you type. Unlike the other panels it stays open when you click elsewhere. Close it with `Esc`, its close button, or the Assistive Button. While it is open the button stays out and clicking it closes the note, so close the note to use the menu.

The note is **unencrypted** plain text in `%APPDATA%\com.assistivebutton.app\quick-note.txt`. Do not keep passwords in it. If the file cannot be read, the panel says so and leaves it untouched. Closing the panel saves it; if the app is killed within half a second of typing, those last characters can be lost.

### Focus timer

**Tools > Focus timer** starts 25 minutes of focus, followed by a 5-minute break. Choose it again to stop. While it runs, the button stays out with a ring that empties (orange for focus, green for the break) and the minutes left, or seconds in the last minute. When each part ends, the Windows notification sound plays and a notice appears. It is the app's own popup, not a Windows notification.

Choose the lengths under **Tools** in [Settings](#settings) (0.1 to 180 minutes). A change applies the next time you start the timer. Quitting the app ends it.

### Clipboard history

**Off by default.** Turn it on under **Tools** in [Settings](#settings); turning it off again clears it. **Tools > Clipboard history** then lists the last 20 things you copied, newest first. Choose one to copy it again; the list closes and your app gets the keyboard back, ready to paste. **Clear all** empties the list and leaves the clipboard as it is.

- **It is kept in memory only.** The history is never written to a file, and quitting the app forgets it. (Windows itself can move any app's memory to its page or hibernation file.)
- It starts empty: only what is copied while the app is running and the setting is on is listed. That includes the screenshots, colors and text this app copies.
- **Apps can keep a copy out of it.** Anything marked with `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` set to 0, or `Clipboard Viewer Ignore` is never read. Many password managers add these marks, but **not every app does, so a password or other secret can still appear in the list.** Use Clear all, or leave the feature off, if that matters.
- It keeps text and pictures, not files. Text is kept without formatting, and when a copy holds both text and a picture, only the text is kept.
- Text over 200 KB is skipped. So are pictures over 16 megapixels, or over 10 MB once compressed. All pictures together are limited to 40 MB; the oldest make way.
- Arrow keys move through the list, `Enter` copies and `Esc` closes. It also closes when you click elsewhere.

This is separate from the Windows clipboard history (`Win+V`) and does not change it.

### System

- **Volume and brightness** opens a panel with the Windows output volume and, on screens that support it (usually only built-in ones), brightness from 5% to 100%. The brightness slider does not follow changes made elsewhere while the panel is open.
- **Mute microphone** mutes the default microphones for every app. While muted, the button stays out and shows a crossed-out microphone; its menu still works. The indicator covers mutes made here: if you mute some other way, nothing appears. It clears if another app or Windows unmutes. If Windows switches to a microphone that is not muted, it clears and a notice tells you.
  **Quitting the app does not unmute.** It does not see a hardware mute button or an app's own mute unless they change the Windows setting.
- **Keep awake** stops the computer sleeping and the screen turning off until you switch it off or quit the app. It uses more battery.
- **Dark mode** switches the Windows setting for both apps and the taskbar.
- **Show desktop** minimizes everything; choose it again to bring the windows back.
- **Lock screen** locks Windows.

Switches are highlighted while on. None of these needs administrator rights.

While the screen is being recorded, the recording ring replaces the timer and microphone indicators. A notice that appears during a recording will be in the video.

### Launch

The list has **Downloads** and **Screenshots**, then your own folders and up to six favorites. Add them under **Launch** in [Settings](#settings): type a name and a location, or choose **Browse…**. A favorite can be an app, a file or a link such as `https://example.com`. Drag to reorder them; Downloads and Screenshots can be turned off under **Actions**.

Use full paths (environment variables such as `%USERPROFILE%` are not expanded). Items open as if double-clicked, with no arguments, so only add things you trust. A browsed shortcut (`.lnk`) is saved as the file it points to, so any arguments in the shortcut are lost. An item without a location is left out, and if one cannot be opened, the list says why.

## Screenshots

- **Screenshot screen** captures the monitor the button is on.
- **Screenshot region** freezes and dims that monitor. Drag a box, or press `Esc` (or right-click, or switch apps) to cancel.

Each one is saved as a PNG in `Pictures\AssistiveButton` and copied to the clipboard. A popup offers **Open** and **Show in folder**. To save somewhere else, choose a folder under **Capture** in [Settings](#settings).

The button never appears in these captures. It is excluded only while the app is taking one, so screen sharing and other screenshot tools still see it. The mouse pointer is left out.

## Screen recording

- **Record screen** records the monitor the button is on. **Record region** lets you pick an area first, the same way as a region screenshot.
- While recording, the button stays out with a red ring and the elapsed time, and the menu is unavailable. **Click the button, or press the shortcut, to stop.** You can still drag it.
- Recordings are MP4 files (H.264 and AAC) in the same folder as screenshots. The mouse pointer is included; the button is not. A region's sides are rounded down to even numbers, and are at least 64px.
- While it records, the button is also hidden from screen sharing and other capture tools.

Choose these under **Capture** in [Settings](#settings). Recordings are always MP4.

| Setting | Default | Meaning |
|---|---|---|
| `systemAudio` | true | Record what the computer is playing (the default output device) |
| `microphone` | false | Record the default microphone, mixed into the same track. Windows must allow desktop apps to use it (Settings > Privacy & security > Microphone) |
| `fps` | 30 | Frames per second, 5 to 60. 15 uses noticeably less CPU and makes smaller files |
| `quality` | `"medium"` | `"low"`, `"medium"` or `"high"`: more quality means larger files. Medium is about 8 Mbit/s at 1080p and 30 frames a second, low a little over half that, high about 1.7 times it |

If an audio device cannot be opened, the video is still recorded and the popup says what is missing.

**Quit** in the tray menu saves the recording first. If the app is instead ended from Task Manager, or crashes, while recording, the file cannot be played.

Cost while recording a 1920x1080 screen, measured on the development machine across all the app's processes when recording was built (Phase 3):

| | 30fps | 15fps |
|---|---|---|
| CPU, as a share of one core | 46–75% | 27–41% |
| Private memory (about 165 MB before) | 435–465 MB | 400–415 MB |
| File size, 39s of a mostly still screen | 37.5 MB | 19 MB |

Afterwards memory settled at about 210 MB, and stayed there over four recordings.

## Music

**Music** in the menu opens a panel beside the button with the track, artist, cover art, the player's name, previous, play/pause, next, and the volume.

- It uses the Windows media controls, so it works with Spotify and other players that appear in the Windows volume flyout. No sign-in or Premium is needed. With several players, it follows the one Windows treats as current.
- Controls a player does not support are disabled. With no player it says "Nothing playing", and the volume still works.
- **The volume slider is the Windows output volume**, so it affects every app. Turning it up also unmutes.
- Keyboard: `Tab` moves between controls, `Space` or `Enter` presses them, arrow keys move the volume, and `Esc` closes the panel. It opens with play/pause selected.
- It also closes on its close button, a click elsewhere, switching apps, or clicking or dragging the button (or pressing the shortcut). The button stays out while it is open.

Optionally, the button can show the current track's progress as a thin blue ring while it is out: turn it on under **Tools** in [Settings](#settings) (off by default). Playing music does not keep the button out, and the recording ring takes priority.

The panel is its own window, created when opened. When it was built (Phase 4), on the development machine its page was ready 115-250ms after being requested. It added about 30-50 MB of private memory while open; after closing, the app settled near 200 MB (about 165 MB before first use) and did not grow over repeated openings. Windows is only watched for changes while the panel is open, or while the button is out with the ring turned on.

## Settings

Choose **Settings** in the [tray menu](#the-tray-icon). Changes are saved and applied as you make them, without a restart.

| Section | In the window |
|---|---|
| General | Start when you sign in, and hide for fullscreen apps |
| Button | Size, how long the cursor rests on an edge, pull-out distance, how soon it is absorbed, and what each screen edge does |
| Menu | Radial or grid layout, and the global shortcut |
| Actions | Which actions the menu shows, and the order of groups and actions. Drag a handle, or focus it and press `Up` or `Down` |
| Capture | Save folder, frame rate, recording quality, and whether to record the computer's sound and the microphone |
| Tools | Clipboard history, the music progress ring, focus and break lengths, what the color picker copies, and the text recognition language |
| Launch | Your folders and favorites |
| Appearance | Same as Windows, light or dark, for the menu, panels, popups and this window |

A button that is resting on screen takes a new size at once. To change the shortcut, choose **Change** and press the keys. It needs `Ctrl`, `Alt` or the Windows key, except function keys. If nothing happens when you press them, Windows or another app is using those keys. If a new shortcut cannot be registered, the old one stays; if the saved one is taken when the app starts, the window says it is not working.

A switch that is on, such as a muted microphone or a running focus timer, stays in the menu even if you turn that action off, until you switch it off. If every action is off, clicking the button opens no menu; turn some back on from the tray's **Settings**. Capture settings apply from the next capture. Sound comes from the Windows default devices.

### The settings file

Everything is kept in `%APPDATA%\com.assistivebutton.app\settings.json`, created with the defaults on first run. Only `button.dragThreshold` has no control in the window. If you edit the file, **quit and reopen the app** afterwards. It is read only at startup, so saving from the window replaces edits made while the app is running. Write `/` or doubled backslashes in paths. The defaults, allowed ranges and meaning of every setting are in `src/settings-schema.ts`.

- A value that cannot be used is replaced by a safe one while the app runs, and a notice names it. The file is left as you wrote it until you change something in the window.
- A damaged file (not valid JSON) is kept as `settings.damaged-1.json` (then `-2`, and so on), and the app starts with the defaults.
- A file that cannot be read at all is never written over.

| `button` setting | Default | Meaning |
|---|---|---|
| `size` | 48 | Diameter in logical pixels, 36 to 72 |
| `edges.left` / `right` / `top` / `bottom` | `"auto"`, except `right`: `"absorb-only"` | `"auto"` (off if the taskbar is there), `"on"`, `"absorb-only"` (shown as "Takes it back": no bump, but the button can stick and be absorbed there) or `"off"` |
| `hoverDelayMs` | 400 | How long the cursor rests on an edge before the bump appears |
| `pullThreshold` | 40 | Drag distance that detaches the button |
| `absorbDelayMs` | 3000 | How long an untouched button stays out |
| `dragThreshold` | 5 | Pointer travel that turns a click on the button into a drag (file only) |
| `hideInFullscreen` | true | Keep out of the way of fullscreen apps |

Starting at sign-in is `startup.launchAtLogin` (default `true`). The shortcut is `menu.shortcut` (default `Ctrl+Alt+B`; empty for none), the layout `menu.layout` (`"radial"` or `"grid"`) and the theme `theme` (`"system"`, `"light"` or `"dark"`).

## Starting with Windows

The app starts when you sign in, hidden until you pull the button out. This is **on by default**; untick **Start when I sign in to Windows** under **General** in [Settings](#settings) to stop it.

- Only the built app does this. A development build never adds or removes the startup entry.
- It points at the copy of the app that ran last. An installed copy sets it to the installed program, replacing one that pointed elsewhere. If you also build the app yourself, running that built copy points startup at it, until the installed copy runs again.
- If you turn it off in **Task Manager > Startup apps** (or Windows Settings > Apps > Startup), it stays off. Settings says so; untick and tick the box to turn it on again.
- It is one entry, `Assistive Button`, under your own account's `Run` registry key, with the path in quotes. No administrator rights are used and no other user is affected.
- **Quit it from the tray before `npm run tauri dev`.** Only one copy can run, so the development copy would otherwise exit at once.

## Fullscreen apps and games

While a fullscreen app, game, video or presentation is in front, no edge bump appears, and a button that is out disappears. It comes back afterwards if something still needs it there: a recording, a running focus timer or a muted microphone.

- **The shortcut still works**, since pressing it is deliberate. The button comes out with its menu and leaves again once you are done, whatever the microphone or timer are doing. Some games keep shortcuts to themselves or draw over other windows.
- **A recording carries on while the button is hidden**, and its clock keeps counting. Press the shortcut to stop it. Notices such as the focus timer ending still appear.
- **Show button** in the tray menu still works.
- To have the button and bumps stay over fullscreen apps, untick **Hide while a fullscreen app or game is in front** under **General** in Settings.

Windows tells the app when to look, through the same notice the taskbar uses and when the front window changes, so nothing is checked on a timer. A window counts as fullscreen if it has no title bar and covers its whole monitor, or if Windows reports a fullscreen game or presentation.

## Permissions and privacy

The app sends nothing over the network itself; links in your Launch list open in your browser. [Clipboard history](#clipboard-history) is off unless you turn it on, and the [quick note](#quick-note) is saved unencrypted. To find the screen edges, the app uses a low-level mouse hook (`WH_MOUSE_LL`). It only observes the pointer position and button presses; nothing is changed, stored or sent. Some security software is wary of such hooks. To notice fullscreen apps it asks Windows for the notices the taskbar receives, and to be told when the front window changes; it looks only at that window's size, style and class. [Starting with Windows](#starting-with-windows) is on by default and adds a startup entry for your account.

**What it needs from Windows**

- **No administrator rights**, to install or to use.
- **Microphone access,** only to record the microphone: Settings > Privacy & security > Microphone must allow desktop apps. Recording the microphone is off in the app by default.
- **WebView2**, which Windows 11 includes. No Visual C++ redistributable is needed.

**What it changes**

- Its own folders, `%APPDATA%\com.assistivebutton.app` (settings, quick note, log) and `%LOCALAPPDATA%\com.assistivebutton.app` (the web view's data).
- Its startup entry, while starting at sign-in is on.
- Screenshots and recordings, in `Pictures\AssistiveButton` or the folder you choose.
- The clipboard, when you take a screenshot, pick a color, read text from the screen or choose an item from the clipboard history.
- Windows settings only when you ask: dark mode, volume, brightness and microphone mute. Keep awake lasts only while the app runs.

## When something goes wrong

If an action or a panel fails, a notice says what did not work and why. A Launch item that cannot be opened says so in the list instead.

Problems are also written to `app.log` in `%APPDATA%\com.assistivebutton.app`. When it reaches about 128 KB it becomes `app.old.log`, replacing any earlier one, so the two stay small. Nothing is sent anywhere.

- The log holds the app's own messages and the system's error text, which can include **file and folder paths**, such as a Launch item's location. Look through it before sharing it.
- It is not given clipboard contents or the quick note.
- After a crash, the next start shows a notice. The log records where in the code it happened, but leaves out any message put together while running, since that could quote the text being worked on. A crash that kills the process outright, such as one inside Windows or a driver, leaves no trace.

## What it costs to run

Measured on the development PC (one 1920x1080 screen), with the button hidden, adding up all of the app's processes, most of which belong to the Windows web view:

| | |
|---|---|
| CPU with the mouse still | 0.16% of one core in the latest 60-second run. Earlier builds measured 0.03% to 0.57% between runs |
| Private memory | About 176 MB |
| Of which held in RAM | About 10 to 25 MB, after at least 10 seconds hidden |

While the button is hidden, the app asks its web view to use less memory. This moves most of its memory out of RAM; it does not free it, so the private total stays the same. Before this, about 65 to 105 MB stayed in RAM. In tests the button then appeared typically 58 ms after the shortcut instead of 31 ms (five tries, each after 15 seconds hidden). After hours hidden, or when the PC is short of memory, the first appearance may be slower; that has not been measured. [Screen recording](#screen-recording) costs far more while it runs.

Nothing is checked on a timer while the app is idle: Windows tells it when something happens.

These figures were taken before the final change of name, version number and icon.

## Building from source

You need, on Windows 11:

- Rust (stable, MSVC) via `winget install Rustlang.Rustup`
- Visual Studio 2022 Build Tools with the "Desktop development with C++" workload
- Node.js 22.18+ and npm
- WebView2 runtime (preinstalled on Windows 11)

Then:

```
npm install
npm run tauri dev      # run in development
npm run tauri build    # produce the installer, in src-tauri/target/release/bundle/nsis
npm run tauri build -- --no-bundle   # build the app only
npm test               # interface logic tests (Node 22.18 or newer)
npm run tauri icon src-tauri/icons/icon.svg   # remake the icons after changing the drawing
cd src-tauri && cargo test --lib   # backend tests
```

To quit, use **Quit** in the [tray menu](#the-tray-icon). A development copy, a built copy and the installed one count as the same app, so quit one before starting another. Building the installer downloads the NSIS tool from Tauri's GitHub releases the first time. The icon tool also makes mobile icons, which this project does not keep.

Secrets go in `.env` (see `.env.example`), never in git.

## Adding an action

1. Create a file in `src/actions/` that exports an `Action`:

```ts
import type { Action } from "./types";

export const example: Action = {
  id: "example",
  label: "Example",
  group: "system", // an id from groups.ts; leave out for the first ring
  icon: '<circle cx="12" cy="12" r="8"/>', // inner markup of a 24x24 stroked SVG
  run: async () => console.log("ran"),
  isAvailable: async () => true, // false hides it
};
```

2. Add it to the list in `actionList` in `src/actions/index.ts`. Within a group, the list's order is the menu's order. Groups, and their order, are in `src/actions/groups.ts`. A switch can also provide `isActive()`. It then also appears under **Actions** in Settings, where its `id` is what is stored, so keep the id stable.

A ring holds up to seven buttons, counting Back, so a ring group holds up to six actions. Where there is little room, such as near a corner, items alternate between two distances. A group with `style: "list"` opens as a list instead.

An action that needs the button to stay out while it works can call the `stage_hold` command with a reason, and again with `active: false` when done. The backend does the same for a recording, the focus timer and a muted microphone.

## Project layout

- `src/` UI (TypeScript)
  - `src/liquid/` WebGL renderer, springs and animation of each scene
  - `src/actions/` one file per action, registered in `src/actions/index.ts`
  - `src/menu/` the menu and its radial and grid layouts (tests in `tests/`)
  - `src/preferences/` the settings window
  - `src/selector/`, `src/toast/` the screen selector (with the color magnifier) and the popup
  - `src/recording/` the indicator drawn on the button
  - `src/panel/` the music, launch, volume and brightness, quick note and clipboard history panels; `src/media/` the progress ring
  - `src/indicators/` the timer and microphone indicators
  - `src/settings-schema.ts` every setting, its default and its checks; `src/settings.ts` loads them
- `src-tauri/src/` Rust backend
  - `controller.rs` the button's behaviour, as a testable state machine
  - `edge.rs` edge, corner, taskbar and multi-monitor rules
  - `cursor.rs` mouse hook; `stage.rs` runs the controller and drives the window
  - `shape.rs` which parts of the window accept clicks
  - `capture/` screenshots, recording (`record.rs`, `audio.rs`, `mixer.rs`), `ocr.rs` and `color.rs`
  - `note.rs` saving the quick note
  - `clipboard/` the clipboard history, off by default
  - `media/` media controls and volume
  - `panel.rs`, `popup.rs` the panel and other short-lived windows
  - `power.rs`, `brightness.rs`, `mic.rs`, `launch.rs` the system and launch actions
  - `timer.rs` the focus timer; `live.rs` states that keep the button out
  - `memory.rs` asking the web view to use less while hidden; `report.rs` the log, crash and failure notices; `tray.rs` the tray icon and Quit; `autostart.rs` starting at sign-in; `frame.rs` keeping the button's window without a frame; `fullscreen.rs` noticing fullscreen apps; `preferences.rs` the settings window and theme; `picker.rs` the folder and file dialog; `store.rs` the settings file

## Changelog

### 1.0.1
- Fixed: a pale window frame, sometimes with a title bar and close button, could flash around the button while it was clicked, dragged or absorbed.

### 1.0.0 (Phase 7: polish and release)
- A setup program for Windows, version 1.0.0, under the name Assistive Button.
- The app's own icon.
- Animations take about 200ms at most. The one exception is the button merging into an edge, which keeps its 460ms because 200ms felt abrupt.
- Much less memory is held in RAM while the button is hidden.
- A notice when an action or panel fails, in plain words.
- A small local log of errors, and a notice after a crash.
- Fixed: a screenshot of a region kept the button out for good if its selector could not open.

### Phase 6: settings, autostart and tray
- Settings are saved in a JSON file and applied without a restart.
- A settings window for the button, the menu, the shortcut and the theme.
- A grid menu layout, and light or dark themes.
- Actions can be turned off and dragged into order.
- Capture, tool and Launch settings in the window, with a folder picker and recording quality levels.
- Fixed: a new shortcut that was already taken left no shortcut at all.
- A tray icon with Show/Hide, Pause for 1 hour and Quit. Quit saves a running recording first.
- Only one copy of the app can run.
- Starts when you sign in (on by default, built app only).
- Gets out of the way of fullscreen apps and games, while the shortcut keeps working and recordings carry on.

### Phase 5: quick actions
- The menu is grouped: Capture, Tools, System, Launch and Music.
- Keep awake, dark mode, show desktop and lock screen.
- A Launch list with folders and up to six favorites.
- Volume and brightness sliders, microphone mute and a focus timer.
- Text from screen, a color picker and a floating quick note.
- Clipboard history, off by default and kept in memory only.
- Fixed: a menu label could cover the button it named and block clicking it. Labels now sit beside their buttons and never take clicks. This needs a larger overlay window, about 9 MB more memory.
- Fixed: failure notices showed buttons for opening a file.

### Phase 4: music controls
- A music panel with the current track, cover art, playback controls and the Windows volume.
- An optional progress ring on the button (off by default).

### Phase 3: screen capture
- Full-screen and region screenshots, saved, copied and announced in a popup.
- Full-screen and region recording to MP4, with system audio and an optional microphone.
- The button shows the recording and stops it, and never appears in captures.
- These replace the placeholder actions.

### Phase 2: action menu
- Radial menu on click or `Ctrl+Alt+B`, with tooltips, keyboard support and light and dark themes.
- Action registry with three placeholder actions.

### Phase 1 redesign: edge bump
- Nothing is on screen while idle. Resting on an edge shows a bump, and dragging it out produces the button.
- A released button sticks to the nearest edge.
- The right edge shows no bump, and the bump appears after 400ms.
- An untouched button is absorbed into the nearest edge.
- Plain solid black design with liquid animations, and fades for reduced motion.
- Removed: saved position, edge snapping, idle opacity and auto-tuck.

### Phase 1
- Floating 48px circle: transparent, always on top, no taskbar entry, never takes focus.
- Clicks outside the circle pass through to the window behind.
- Drag with a 5px click threshold; snaps to the nearest edge and remembers its position.
- Re-docks when monitors, scaling or the taskbar change.
- Optional auto-tuck (off by default).

### Phase 0
- Tauri v2 scaffold, action registry skeleton, settings module, docs, MIT license.
