/** Reading single pixels of a frame. No DOM, so testable. */

export interface Frame {
  /** RGBA, top row first. */
  data: Uint8ClampedArray;
  width: number;
  height: number;
}

export function clampPoint(frame: Frame, x: number, y: number): [number, number] {
  const clamp = (value: number, size: number) =>
    Math.min(Math.max(Math.floor(value), 0), size - 1);
  return [clamp(x, frame.width), clamp(y, frame.height)];
}

/** The pixel's colour written both ways, for a point inside the frame. */
export function describePixel(frame: Frame, x: number, y: number): { hex: string; rgb: string } {
  const at = (y * frame.width + x) * 4;
  const [red, green, blue] = frame.data.subarray(at, at + 3);
  const two = (value: number) => value.toString(16).padStart(2, "0");
  return {
    hex: `#${two(red)}${two(green)}${two(blue)}`.toUpperCase(),
    rgb: `rgb(${red}, ${green}, ${blue})`,
  };
}
