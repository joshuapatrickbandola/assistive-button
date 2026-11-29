/** Picks a region, or one pixel's colour, on the frozen frame of one monitor. */
import { invoke } from "@tauri-apps/api/core";
import { pickColor } from "./loupe";
import { reportProblem, watchForErrors } from "../problems";

watchForErrors("selector");

type Purpose = "screenshot" | "recording" | "color" | "text";

const HINTS: Record<Purpose, string> = {
  screenshot: "Drag to select a region. Press Esc to cancel.",
  recording: "Drag to select the area to record. Press Esc to cancel.",
  text: "Drag around the text to copy. Press Esc to cancel.",
  color: "Click a pixel to copy its colour. Arrow keys fine-tune, Enter picks, Esc cancels.",
};

/** Smaller selections are treated as a stray click. */
const MINIMUM = 4;

async function main() {
  const canvas = document.querySelector<HTMLCanvasElement>("#frame")!;
  const box = document.querySelector<HTMLDivElement>("#box")!;
  const size = document.querySelector<HTMLSpanElement>("#size")!;

  let finished = false;
  const finish = (selection: object | null) => {
    if (finished) return;
    finished = true;
    void invoke("selector_done", { selection });
  };
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") finish(null);
  });
  window.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    finish(null);
  });

  const purpose = await invoke<Purpose>("selector_purpose");
  document.querySelector("#hint")!.textContent = HINTS[purpose];
  const data = await invoke<ArrayBuffer>("selector_image");
  const [width, height] = new Uint32Array(data, 0, 2);
  canvas.width = width;
  canvas.height = height;
  const pixels = new Uint8ClampedArray(data, 8);
  canvas.getContext("2d")!.putImageData(new ImageData(pixels, width, height), 0, 0);

  if (purpose === "color") {
    pickColor({ data: pixels, width, height }, finish);
    await invoke("popup_ready");
    return;
  }

  let start: { x: number; y: number } | null = null;
  /** The selection in frame pixels, whatever the display scaling. */
  const selection = (event: PointerEvent) => {
    const scaleX = width / window.innerWidth;
    const scaleY = height / window.innerHeight;
    const clampX = (value: number) => Math.round(Math.min(Math.max(value * scaleX, 0), width));
    const clampY = (value: number) => Math.round(Math.min(Math.max(value * scaleY, 0), height));
    const [left, right] = [clampX(start!.x), clampX(event.clientX)].sort((a, b) => a - b);
    const [top, bottom] = [clampY(start!.y), clampY(event.clientY)].sort((a, b) => a - b);
    return { x: left, y: top, width: right - left, height: bottom - top };
  };
  const draw = (event: PointerEvent) => {
    const area = selection(event);
    const toCss = window.innerWidth / width;
    box.style.left = `${area.x * toCss}px`;
    box.style.top = `${area.y * toCss}px`;
    box.style.width = `${area.width * toCss}px`;
    box.style.height = `${area.height * toCss}px`;
    size.textContent = `${area.width} × ${area.height}`;
  };

  window.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    start = { x: event.clientX, y: event.clientY };
    document.body.setPointerCapture(event.pointerId);
    document.body.classList.add("selecting");
    box.hidden = false;
    draw(event);
  });
  window.addEventListener("pointermove", (event) => {
    if (start) draw(event);
  });
  window.addEventListener("pointerup", (event) => {
    if (!start || event.button !== 0) return;
    const area = selection(event);
    start = null;
    if (area.width >= MINIMUM && area.height >= MINIMUM) {
      finish(area);
    } else {
      document.body.classList.remove("selecting");
      box.hidden = true;
    }
  });

  // Shown only once the frame is drawn, so nothing flashes.
  await invoke("popup_ready");
}

main().catch((error) => {
  reportProblem("Choosing from the screen", error);
  void invoke("selector_done", { selection: null });
});
