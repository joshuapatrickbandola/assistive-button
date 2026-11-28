/** A range input that stays usable while reports of its value keep arriving. */

/** After the user moves it, older reports are ignored for this long. */
const SETTLE_MS = 400;

export interface Slider {
  /** Shows a reported value, unless the user is busy with the slider. */
  show(percent: number): void;
}

export function slider(
  input: HTMLInputElement,
  output: HTMLOutputElement,
  changed: (percent: number) => void,
): Slider {
  let held = false;
  // Never moved: the first report must always show, however soon it arrives.
  let movedAt = -Infinity;
  const label = (percent: number) => {
    output.textContent = `${percent}%`;
  };

  input.addEventListener("input", () => {
    movedAt = performance.now();
    label(input.valueAsNumber);
    changed(input.valueAsNumber);
  });
  input.addEventListener("pointerdown", () => (held = true));
  for (const type of ["pointerup", "pointercancel"]) {
    window.addEventListener(type, () => (held = false));
  }

  return {
    show(percent) {
      // Otherwise the thumb would jump back under the pointer.
      if (held || performance.now() - movedAt <= SETTLE_MS) return;
      input.value = String(percent);
      label(percent);
    },
  };
}
