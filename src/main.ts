import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { availableActions } from "./actions";
import { type LiveStatus, StatusIndicator } from "./indicators/status";
import { Director, type Scene } from "./liquid/director";
import { ActionMenu, type MenuRequest } from "./menu/menu";
import { RecordingIndicator } from "./recording/indicator";
import { ProgressRing } from "./media/ring";
import type { Snapshot } from "./panel/types";
import { loadSettings, prepareSettings, type Settings } from "./settings";

type BackendScene =
  | Scene
  | ({ kind: "menu-open" } & MenuRequest)
  | { kind: "menu-close" }
  | { kind: "recording-clock"; running: boolean }
  | { kind: "recording"; active: boolean; dx: number; dy: number };

/** Time for the menu to fade and focus to return before an action does its work. */
const ACTION_DELAY_MS = 150;

async function main() {
  /** The settings in force; replaced whenever they are saved. */
  let settings = await prepareSettings();
  const canvas = document.querySelector<HTMLCanvasElement>("#stage")!;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  const director = new Director(canvas, {
    size: settings.button.size,
    pullThreshold: settings.button.pullThreshold,
    reducedMotion: () => reducedMotion.matches,
    done: (id) => void invoke("stage_done", { id }),
  });

  const menu = new ActionMenu(document.querySelector<HTMLDivElement>("#menu")!, {
    setShapes: (shapes) => void invoke("stage_menu_shapes", { shapes }),
    dismiss: () => void invoke("stage_menu_close", { restore: true }),
    openList: (group) => {
      window.setTimeout(async () => {
        const rows = (await availableActions()).filter((a) => a.group === group.id).length;
        await invoke("panel_open", { kind: group.id, rows });
      }, ACTION_DELAY_MS);
    },
    run: (action) => {
      window.setTimeout(() => {
        // The button pulses to confirm the choice.
        director.show({ kind: "click" });
        action.run().catch((error) => console.error(`action ${action.id} failed`, error));
      }, ACTION_DELAY_MS);
    },
  });

  const recording = new RecordingIndicator(
    document.querySelector<HTMLDivElement>("#recording")!,
    settings.button.size,
  );

  const ring = new ProgressRing(
    document.querySelector<SVGSVGElement>("#progress")!,
    document.querySelector<SVGCircleElement>("#progress-arc")!,
    settings.button.size,
  );
  await listen<Snapshot>("media", ({ payload }) => ring.update(payload));

  const status = new StatusIndicator(
    document.querySelector<SVGSVGElement>("#status")!,
    settings.button.size,
  );
  // The timer and the recording each take the music ring's place.
  let recordingNow = false;
  let timing = false;
  const applyStatus = (live: LiveStatus) => {
    timing = live.timer !== null;
    ring.suppress(recordingNow || timing);
    status.update(live);
  };
  await listen<LiveStatus>("status", ({ payload }) => applyStatus(payload));
  applyStatus(await invoke<LiveStatus>("live_status"));

  await listen<BackendScene>("scene", ({ payload }) => {
    status.follow(payload);
    // The ring belongs to a button that is out, not to a bump or a goodbye.
    if (payload.kind === "free") ring.show(payload.dx, payload.dy);
    else if (["bump", "retract", "absorb", "clear"].includes(payload.kind)) ring.hide();
    else if (payload.kind === "recording-clock") {
      recordingNow = payload.running;
      ring.suppress(recordingNow || timing);
    }

    if (payload.kind === "menu-open") void menu.open(payload);
    else if (payload.kind === "menu-close") menu.close();
    else if (payload.kind === "recording-clock") {
      if (payload.running) recording.start();
      else recording.stop();
    } else if (payload.kind === "recording") {
      if (payload.active) recording.show(payload.dx, payload.dy);
      else recording.conceal();
    } else {
      if (payload.kind === "clear") {
        menu.close();
        recording.conceal();
      }
      director.show(payload);
    }
  });

  // The window's shape only lets presses on the bump or button reach the page.
  canvas.addEventListener("pointerdown", (event) => {
    if (event.button === 0) void invoke("stage_press");
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  const configureStage = () =>
    invoke("stage_init", {
      config: { ...settings.button, reduceMotion: reducedMotion.matches },
    });
  reducedMotion.addEventListener("change", () => void configureStage());

  /** Puts `settings` into force. At startup, and again after every save. */
  const apply = async () => {
    const { size, pullThreshold } = settings.button;
    // The drawing takes the new size first, so the backend's redraw uses it.
    director.resize(size, pullThreshold);
    recording.resize(size);
    status.resize(size);
    ring.resize(size);
    ring.enable(settings.media.progressRing);
    menu.setStyle({
      layout: settings.menu.layout,
      buttonRadius: size / 2,
      order: settings.actions.menuOrder,
    });
    await invoke("appearance_set", { theme: settings.theme }).catch((error) =>
      console.warn(error),
    );
    await configureStage();
    // Another app may own the shortcut; everything else works without it.
    await invoke("set_shortcut", { shortcut: settings.menu.shortcut }).catch((error) =>
      console.warn(error),
    );
    // A choice made in Windows to leave it off is left alone here.
    await invoke("autostart_apply", {
      enabled: settings.startup.launchAtLogin,
      explicit: false,
    }).catch((error) => console.warn(error));
    await invoke("clipboard_set_enabled", { enabled: settings.clipboardHistory.enabled }).catch(
      (error) => console.warn(error),
    );
  };

  // One at a time, so a quick second change cannot be overtaken by the first.
  let applying = apply();
  await listen("settings-changed", () => {
    applying = applying
      .then(async () => {
        const next: Settings = await loadSettings();
        settings = next;
        await apply();
      })
      .catch((error) => console.error("could not apply the settings", error));
  });
  await applying;
}

main();
