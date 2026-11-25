# Assistive Button

A small floating quick-action button for the desktop, similar to iPhone's AssistiveTouch. Nearly invisible when idle; click it for a compact menu of quick actions. Built with Tauri v2 (Rust) and plain TypeScript + Vite.

Status: Phase 0 (scaffold). See [docs/PROJECT_SPEC.md](docs/PROJECT_SPEC.md) for the plan and [docs/FEASIBILITY.md](docs/FEASIBILITY.md) for the Windows feasibility note.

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
```

Configuration lives in `src/settings.ts` (defaults) for now; a JSON settings file arrives in Phase 6. Secrets go in `.env` (see `.env.example`), never in git.

## Project layout

- `src/` UI (TypeScript)
- `src/actions/` one file per action, registered in `src/actions/index.ts`
- `src/settings.ts` settings module
- `src-tauri/` Rust backend

## Changelog

### Phase 0
- Tauri v2 scaffold, action registry skeleton, settings module, docs, MIT license.