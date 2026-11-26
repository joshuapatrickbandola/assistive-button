# Assistive Button

A quick-action button for the desktop, similar to iPhone's AssistiveTouch. It stays hidden inside the screen edges until you pull it out. A menu of quick actions arrives in Phase 2. Built with Tauri v2 (Rust) and plain TypeScript + Vite.

Status: Phase 1 (edge-bump button). See [docs/PROJECT_SPEC.md](docs/PROJECT_SPEC.md) for the plan and [docs/FEASIBILITY.md](docs/FEASIBILITY.md) for the Windows feasibility note.

## Prerequisites (Windows 11)

- Rust (stable, MSVC) via `winget install Rustlang.Rustup`
- Visual Studio 2022 Build Tools with the "Desktop development with C++" workload
- Node.js 20+ and npm
- WebView2 runtime (preinstalled on Windows 11)

## Using the button

1. Rest the cursor against the left or top edge for a moment. A black bump grows out where the cursor is, and follows it along the edge.
2. Press on the bump and drag away from the edge. Past about 40px it pinches off into a button. Let go sooner and it snaps back.
3. Drag the button where you like. When you let go, it slides to the nearest edge and sticks there. Leave it alone for 3 seconds and that edge absorbs it.

No bump appears while a mouse button is held, within 40px of a corner, while a fullscreen app is in front, on the right edge or the taskbar edge (by default), or where two monitors meet. The right edge still takes the button when it sticks or is absorbed. With Windows "Animation effects" turned off, simple fades replace the liquid motion.

## Run, build, configure

```
npm install
npm run tauri dev      # run in development
npm run tauri build    # produce the installer
cd src-tauri && cargo test --lib   # backend tests
```

There is no tray icon or Quit command until Phase 6. To quit, press `Ctrl+C` in the terminal running the app, or end `assistive-button.exe` in Task Manager.

Configuration lives in `src/settings.ts` (defaults) for now; a Settings window arrives in Phase 6. Secrets go in `.env` (see `.env.example`), never in git.

| `button` setting | Default | Meaning |
|---|---|---|
| `size` | 48 | Diameter in logical pixels |
| `edges.left` / `right` / `top` / `bottom` | `"auto"`, except `right`: `"absorb-only"` | `"auto"` (off if the taskbar is there), `"on"`, `"absorb-only"` (no bump, but the button can stick and be absorbed there) or `"off"` |
| `hoverDelayMs` | 400 | How long the cursor rests on an edge before the bump appears |
| `pullThreshold` | 40 | Drag distance that detaches the button |
| `absorbDelayMs` | 3000 | How long an untouched button stays out |
| `dragThreshold` | 5 | Pointer travel that turns a click on the button into a drag |

The 3-second timer restarts while the button is hovered or dragged. Features that need the button to stay out (an open menu, a recording, a focus timer, muted mic) call the `stage_hold` command with a reason, and again with `active: false` when done.

## Permissions and privacy

No admin rights are needed. To find the screen edges, the app uses a low-level mouse hook (`WH_MOUSE_LL`). It only observes the pointer position and button presses; nothing is changed, stored or sent. Some security software is wary of such hooks.

## Project layout

- `src/` UI (TypeScript)
  - `src/liquid/` WebGL renderer, springs and animation of each scene
  - `src/actions/` one file per action, registered in `src/actions/index.ts`
  - `src/settings.ts` settings module
- `src-tauri/src/` Rust backend
  - `controller.rs` the button's behaviour, as a testable state machine
  - `edge.rs` edge, corner, taskbar and multi-monitor rules
  - `cursor.rs` mouse hook; `stage.rs` runs the controller and drives the window
  - `shape.rs` which parts of the window accept clicks

## Changelog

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