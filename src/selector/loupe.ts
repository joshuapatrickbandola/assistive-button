/** The magnifier for picking a colour, by pointer or arrow keys. */
import { clampPoint, describePixel, type Frame } from "./pixels";

/** Pixels shown across the magnifier, and how large each one is drawn. */
const SPAN = 11;
const ZOOM = 11;
/** Space between the pointer and the magnifier. */
const OFFSET = 20;

interface Pick {
  x: number;
  y: number;
  width: number;
  height: number;
}

export function pickColor(frame: Frame, finish: (pick: Pick) => void) {
  const loupe = document.querySelector<HTMLElement>("#loupe")!;
  const zoom = document.querySelector<HTMLCanvasElement>("#zoom")!.getContext("2d")!;
  const value = document.querySelector<HTMLElement>("#value")!;
  const source = document.querySelector<HTMLCanvasElement>("#frame")!;
  document.body.classList.add("picking");
  zoom.imageSmoothingEnabled = false;

  // The pixel under the pointer, in frame coordinates.
  let point: [number, number] = clampPoint(frame, frame.width / 2, frame.height / 2);

  const show = () => {
    const [x, y] = point;
    const half = (SPAN - 1) / 2;
    zoom.fillStyle = "black";
    zoom.fillRect(0, 0, SPAN * ZOOM, SPAN * ZOOM);
    zoom.drawImage(source, x - half, y - half, SPAN, SPAN, 0, 0, SPAN * ZOOM, SPAN * ZOOM);
    // A two-tone box shows on any colour.
    for (const [colour, grow] of [["black", 1], ["white", 0]] as const) {
      zoom.strokeStyle = colour;
      zoom.strokeRect(
        half * ZOOM - grow + 0.5,
        half * ZOOM - grow + 0.5,
        ZOOM + 2 * grow - 1,
        ZOOM + 2 * grow - 1,
      );
    }
    const { hex, rgb } = describePixel(frame, x, y);
    value.textContent = `${hex}  ${rgb}`;
    loupe.hidden = false;

    // Beside the pixel, on whichever side has room.
    const toCss = window.innerWidth / frame.width;
    const [cx, cy] = [x * toCss, y * toCss];
    const { offsetWidth: w, offsetHeight: h } = loupe;
    const left = cx + OFFSET + w <= window.innerWidth ? cx + OFFSET : cx - OFFSET - w;
    const top = cy + OFFSET + h <= window.innerHeight ? cy + OFFSET : cy - OFFSET - h;
    loupe.style.left = `${Math.max(left, 0)}px`;
    loupe.style.top = `${Math.max(top, 0)}px`;
  };

  const follow = (event: PointerEvent) => {
    const scale = frame.width / window.innerWidth;
    point = clampPoint(frame, event.clientX * scale, event.clientY * scale);
    show();
  };
  const choose = () => finish({ x: point[0], y: point[1], width: 1, height: 1 });

  window.addEventListener("pointermove", follow);
  // On release, so no stray release reaches the window underneath.
  window.addEventListener("pointerup", (event) => {
    if (event.button !== 0) return;
    follow(event);
    choose();
  });
  window.addEventListener("keydown", (event) => {
    const step = event.shiftKey ? 10 : 1;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const move = moves[event.key];
    if (move) {
      point = clampPoint(frame, point[0] + move[0], point[1] + move[1]);
      show();
    } else if (event.key === "Enter" || event.key === " ") {
      choose();
    } else {
      return;
    }
    event.preventDefault();
  });
}
