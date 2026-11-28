# Project: Assistive Button: a floating quick-action button for my desktop

> **Fill these in before you start:**
> - **My OS:** `[Windows 11 / macOS / Linux distro]`
> - **Screen setup:** `[single monitor / multiple monitors]`
> - **Spotify account:** `[Free / Premium]`
> - **GitHub username:** `[your-username]`
> - **Repo name:** `[assistive-button]`
> - **Repo visibility:** `[private / public]`

## What I'm building

I want a small floating circle that stays on my desktop, a bit like iPhone's AssistiveTouch. When I click it, it opens a compact menu of quick actions (screen capture, screen recording, music controls, and more). When I'm not using it, it should be almost invisible and stay out of my way. It should launch automatically when my computer starts.

## How I want you to work

- **Build one phase at a time.** At the end of each phase, stop. Tell me what you built and how to test it, and wait for my go-ahead before starting the next phase.
- **Ask before you decide anything big.** That includes changing the tech stack, adding a heavy dependency, or anything that needs special OS permissions.
- **Keep it lightweight.** This runs all day in the background. Idle CPU should be near 0% and memory use should be low.
- **Use git and GitHub properly.** Follow the "Git & GitHub workflow" section below for the whole project.
- **Make actions modular.** Each action is a self-contained module registered in one central list, so adding, removing or reordering an action never touches the button or menu code.
- **Keep a README** with how to run, build and configure the app, plus a short changelog per phase.

## Git & GitHub workflow

### Repository setup (part of Phase 0)
1. Check that `git` and the GitHub CLI (`gh`) are installed, and that I'm logged in by running `gh auth status`. If I'm not logged in, tell me to run `gh auth login` myself. **Never ask for, type, or store my password or tokens.**
2. Check that `git config user.name` and `user.email` are set. If they aren't, ask me for the values.
3. Run `git init` with `main` as the default branch.
4. Before the first commit, add a proper `.gitignore` for Tauri, Rust and Node: `node_modules/`, `target/`, `dist/`, build output, `.env*`, OS junk files and local settings or recordings.
5. Add a `LICENSE` (ask me which one; suggest MIT) and a starter `README.md`.
6. Create the GitHub repo using the name and visibility at the top of this file, and push:
   `gh repo create <repo-name> --<visibility> --source=. --remote=origin --push`
7. **Confirm with me before creating the repo** by showing me the exact command first. Making a repo public can't really be taken back.

### Commit rules
- **Small, logical commits, not one per phase.** Each commit does one thing: one feature, one fix, one refactor, or one config change. A phase will usually take several commits.
  - Good: `feat(button): add edge snapping on drag release`, then `feat(button): persist position across restarts`
  - Bad: `phase 1 done` containing everything
- **Never mix unrelated changes in one commit.** For example, don't put a formatting cleanup and a new feature together. Use `git add -p` or stage specific files to split them.
- **Use the [Conventional Commits](https://www.conventionalcommits.org/) format:** `type(scope): short summary`. The summary is imperative and lowercase, with no period, and stays under ~72 characters.
  - Types: `feat`, `fix`, `refactor`, `style`, `docs`, `chore`, `build`, `perf`, `test`
  - Scopes: `button`, `menu`, `actions`, `capture`, `media`, `settings`, `tray`, `autostart`, `build`, `deps`
- Add a commit body (after a blank line) when the *why* isn't obvious from the summary.
- Every commit must leave the project in a state that **builds and runs**. No broken commits.
- Commit generated lockfiles (`Cargo.lock`, `package-lock.json`) together with the dependency change that caused them.
- **Never commit secrets** (Spotify client IDs/tokens, API keys) or large binaries (recordings, screenshots, bundled ffmpeg). Before every commit, run `git status` and check that nothing like that is staged. Use `.env` + `.env.example` for any configuration values.

### Branching and pushing
- Do each phase on its own branch: `phase-1-floating-button`, `phase-2-action-menu`, and so on.
- At the end of a phase, push the branch and open a pull request with `gh pr create`. The PR description should include:
  - what the phase added,
  - how to test it,
  - any known limitations.
- **Wait for me to test and approve**, then merge with `gh pr merge --merge --delete-branch`. Use a merge commit, not squash, so the individual commits stay in the history.
- After merging, tag the phase on `main`: `v0.1.0` for Phase 1, `v0.2.0` for Phase 2, and so on. Push the tags.
- After Phase 7, create a GitHub Release `v1.0.0` with `gh release create` and attach the built installer to it.
- **Never force-push to `main` or rewrite history that's already been pushed.** If something goes wrong, stop and tell me.

---

## Tech stack (suggested; confirm or push back in Phase 0)

- **Tauri v2** (Rust backend + web frontend in TypeScript, using Svelte or plain TS). It's much lighter than Electron, and it supports transparent, frameless, always-on-top windows, autostart, global shortcuts and a system tray through official plugins.
- If Tauri can't handle something cleanly on my OS, explain the tradeoff and propose an alternative before switching.

---

## Phase 0: Setup and feasibility check

1. Confirm my OS and check that the toolchain is installed (Rust, Node, Tauri prerequisites). Tell me exactly what's missing and how to install it.
2. Scaffold the Tauri v2 project with a clean folder structure:
   - `src/` for the UI
   - `src/actions/` with one file per action
   - `src-tauri/` for the backend
   - a config/settings module
3. Write a short **feasibility note** for my OS covering:
   - how screen capture and screen recording will work,
   - how media/Spotify control will work,
   - which features need OS permissions (for example, Screen Recording permission on macOS).

4. Set up the repo and publish it to GitHub (see "Git & GitHub workflow").

**Done when:** the empty app builds and runs, the repo is live on my GitHub with a clean first set of commits, and I've read and approved the feasibility note.

---

## Phase 1: The edge-bump button

*Redesigned on 2026-11-26. This replaces the original always-visible floating button (tagged `v0.1.0`).*

- **Idle:** nothing is visible, and nothing blocks clicks anywhere.
- **Bump:** resting the cursor on a screen edge for about 400ms grows a black bump that follows the cursor. The right edge never shows one. Not while a mouse button is held, within 40px of a corner, over a fullscreen app, on the taskbar edge (by default) or where monitors meet.
- **Pull out:** dragging the bump past about 40px pinches it off into the button. Releasing early snaps it back.
- **Stick:** when released, the button slides to the nearest edge (the right edge included) and rests flush against it. It never stays floating.
- **Absorb:** after 3 untouched seconds it is absorbed into the nearest edge. The timer restarts while it is hovered, dragged, showing a menu, or showing a live state (recording, focus timer, muted mic).
- **No saved position.** The app starts hidden. The global shortcut (Phase 2) pops the button out of the edge nearest the cursor and opens the menu.
- **Design:** a plain solid black circle of about 48px. Later status rings draw on top of it.
- **Multi-monitor, DPI and reduced motion** are supported. Idle CPU stays near 0%.

**Done when:** every screen edge behaves normally while idle, and the bump, pull-out and absorb all work.

---

## Phase 2: The action menu (shell only)

- **Clicking** the button expands a menu: either a **radial/fan menu** that opens toward the center of the screen (away from the edge it's docked on), or a compact grid panel. Build the radial version first. A grid fallback is fine if the radial menu gets crowded.
- The menu uses icon buttons with tooltips and a consistent minimal style (rounded, subtle blur or translucent background, light and dark themes following the OS theme).
- Close the menu on: clicking outside, pressing `Esc`, choosing an action, or clicking the button again.
- **Keyboard support:** arrow keys or Tab to move through actions, Enter to run one.
- **Global shortcut** (configurable; the default is `Ctrl+Alt+B` because `Ctrl+Alt+Space` was already taken on the target machine) to open the menu without the mouse.
- Build the **action registry**. Each action exports `{ id, label, icon, run(), isAvailable() }`. Add 2–3 placeholder actions to prove the system works.
- The window resizes or repositions to fit the open menu, and shrinks back when it closes.

**Done when:** the menu opens and closes smoothly from any edge, works by keyboard, and adding a new dummy action only means creating one file and registering it.

---

## Phase 3: Capture actions

1. **Screenshot (region):** select an area and copy it to the clipboard plus save it to `Pictures/AssistiveButton/` (folder configurable).
2. **Screenshot (full screen):** the monitor the button is on.
3. **Screen recording:** start and stop, with region or full screen and optional system audio and mic. While recording, **the button itself turns into a recording indicator** (red ring plus elapsed time), and clicking it stops the recording. Save as MP4.

Implementation guidance:
- **MVP first:** it's fine if v1 triggers the OS's built-in tools (Windows Snipping Tool/Game Bar, macOS `screencapture`). Tell me if that's the approach.
- **Then native:** move to in-app capture (for example Windows Graphics Capture, macOS ScreenCaptureKit, or an `ffmpeg` sidecar) if it can be done cleanly.
- The button must **hide itself** from screenshots and recordings.
- After a capture, show a small toast with "Open" / "Show in folder".

**Done when:** all three work reliably and the button never appears in its own captures.

---

## Phase 4: Music controls (Spotify and more)

- A **media sub-panel** in the menu showing: track title, artist, album art (if available), play/pause, previous, next, and a volume slider.
- **Approach, in this order:**
  1. Use the **OS media session** (Windows: Global System Media Transport Controls; macOS: Now Playing / media keys; Linux: MPRIS). This works with Spotify and any other player, needs no login, and doesn't require Premium. Do this first.
  2. *Optional, later:* Spotify Web API integration (OAuth PKCE) for extras like liking the current song or picking a playlist. Note that playback control through the Web API requires Spotify Premium. Ask me before building this.
- While music is playing, optionally show a tiny progress ring on the button while it is out (off by default). *Since the redesign there is no visible idle button.*
- The volume slider controls the Windows output volume.

**Done when:** I can see what's playing and control it from the button without switching to Spotify.

---

## Phase 5: More quick actions

Build these as separate action modules. In Phase 6 I'll be able to enable, disable and reorder them.

**Productivity**
- **Clipboard history:** the last ~20 copied text items and images, click to re-copy.
- **Quick note / scratchpad:** a tiny floating text box that autosaves to a local file.
- **Text from screen (OCR):** select a region and copy its text to the clipboard. Use the OS's built-in OCR where possible (Windows.Media.Ocr / macOS Vision).
- **Color picker:** pick any pixel on screen and copy its HEX/RGB.
- **Focus timer (Pomodoro):** 25/5 by default. The button shows a progress ring while it runs, with a notification when it ends.

**System**
- **Mic mute toggle:** with a clear visual state on the button while muted.
- **Volume and brightness sliders** (brightness only where supported).
- **Keep awake:** stops the computer from sleeping until toggled off.
- **Lock screen**, **show desktop**, **toggle dark/light mode**.
- **Open folder shortcuts:** Downloads, Screenshots, plus custom folders.

**Launcher**
- **Favorite apps / links:** up to ~6 user-defined shortcuts to apps, files or URLs.

**Done when:** every action works on my OS, and any action that isn't supported is hidden (via `isAvailable()`) instead of erroring.

---

## Phase 6: Settings, autostart and tray

- **Launch at startup:** use the Tauri autostart plugin, **on by default**, and toggleable. Start silently: no window flash and no focus stealing.
- **System tray / menu bar icon** with: Show/Hide button, Pause (hide for 1 hour), Settings, Quit.
- **Settings window** (simple and clean):
  - Button: size, enabled edges, hover delay, pull-out distance, absorb delay
  - Menu: radial vs. grid, global shortcut
  - Actions: enable/disable and drag to reorder
  - Capture: save folder, recording format/quality, audio sources
  - Theme: follow OS / light / dark
- **Hide automatically when a fullscreen app or game is running** (toggleable).
- Settings are stored in a local JSON file and applied live without a restart.

**Done when:** I reboot my computer, the app starts on its own (hidden until pulled out), and every setting persists.

---

## Phase 7: Polish and packaging

- Animation pass: everything smooth and subtle, with nothing over ~200ms.
- Performance check: report idle CPU and RAM usage and fix any polling loops (prefer event-driven over timers).
- Error handling: failed actions show a friendly toast instead of crashing the app.
- Build a proper **installer** for my OS (Windows `.msi`/`.exe`, macOS `.dmg`).
- Final README: features, shortcuts, permissions needed, how to add a new action.

- Publish the `v1.0.0` GitHub Release with the installer attached.

**Done when:** I can install it from the GitHub Release on a clean setup and everything works.

---

## Out of scope for now

Cloud sync, accounts, mobile companion app, AI features. I may add these later, so keep the architecture open to them, but don't build them.

**Start with Phase 0.**
