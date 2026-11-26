# Assistive Button

A small floating quick-action button for the desktop, similar to iPhone's AssistiveTouch. Nearly invisible when idle; click it for a compact menu of quick actions. Built with Tauri v2 (Rust) and plain TypeScript + Vite.

Status: Phase 1 (floating button). See [docs/PROJECT_SPEC.md](docs/PROJECT_SPEC.md) for the plan and [docs/FEASIBILITY.md](docs/FEASIBILITY.md) for the Windows feasibility note.

## Prerequisites (Windows 11)

- Rust (stable, MSVC) via `winget install Rustlang.Rustup`
- Visual Studio 2022 Build Tools with the "Desktop development with C++" workload
- Node.js 20+ and npm
- WebView2 runtime (preinstalled on Windows 11)

## Run, build, configure

```
npm install
npm run tauri dev      # run in development
npm run tauri build    # produce the installer
cd src-tauri && cargo test --lib   # backend tests
```

There is no tray icon or Quit command until Phase 6. To quit, press `Ctrl+C` in the terminal running the app, or end `assistive-button.exe` in Task Manager.

Configuration lives in `src/settings.ts` (defaults) for now; a JSON settings file arrives in Phase 6. Secrets go in `.env` (see `.env.example`), never in git.

| `button` setting | Default | Meaning |
|---|---|---|
| `size` | 48 | Diameter in logical pixels |
| `idleOpacity` | 0.3 | Opacity when idle (full on hover) |
| `edgeInset` | 6 | Gap from the screen edge |
| `dragThreshold` | 5 | Pointer travel that turns a click into a drag |
| `autoTuck` | false | Slide half off the edge when idle |
| `autoTuckDelayMs` | 3000 | Idle time before tucking |

The last position is saved to `%APPDATA%\com.assistivebutton.app\button-position.json`. Delete it to reset.

## Project layout

- `src/` UI (TypeScript)
- `src/actions/` one file per action, registered in `src/actions/index.ts`
- `src/settings.ts` settings module
- `src-tauri/` Rust backend

## Changelog

### Phase 1
- Floating 48px circle: transparent, always on top, no taskbar entry, never takes focus.
- Clicks outside the circle pass through to the window behind.
- Drag with a 5px click threshold; snaps to the nearest edge and remembers its position.
- Re-docks when monitors, scaling or the taskbar change.
- Optional auto-tuck (off by default).

### Phase 0
- Tauri v2 scaffold, action registry skeleton, settings module, docs, MIT license.