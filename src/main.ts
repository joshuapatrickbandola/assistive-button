import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Director, type Scene } from "./liquid/director";
import { loadSettings } from "./settings";

async function main() {
  const settings = await loadSettings();
  const canvas = document.querySelector<HTMLCanvasElement>("#stage")!;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  const director = new Director(canvas, {
    size: settings.button.size,
    pullThreshold: settings.button.pullThreshold,
    reducedMotion: () => reducedMotion.matches,
    done: (id) => void invoke("stage_done", { id }),
  });
  // A click on the button will open the action menu in Phase 2.
  await listen<Scene>("scene", (event) => director.show(event.payload));

  // The window's shape only lets presses on the bump or button reach the page.
  canvas.addEventListener("pointerdown", (event) => {
    if (event.button === 0) void invoke("stage_press");
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  const configure = () =>
    invoke("stage_init", {
      config: { ...settings.button, reduceMotion: reducedMotion.matches },
    });
  reducedMotion.addEventListener("change", () => void configure());
  await configure();
}

main();
