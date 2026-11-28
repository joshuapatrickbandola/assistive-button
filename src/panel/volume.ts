/** The output volume slider and mute button, as found in two panels. */
import { invoke } from "@tauri-apps/api/core";
import { slider } from "./slider";
import type { Snapshot } from "./types";

export function volumeControls(): (volume: Snapshot["volume"]) => void {
  const mute = document.querySelector<HTMLButtonElement>("#mute")!;
  const input = document.querySelector<HTMLInputElement>("#volume")!;
  const control = slider(input, document.querySelector<HTMLOutputElement>("#level")!, (percent) => {
    void invoke("media_set_volume", { level: percent / 100 });
  });
  mute.addEventListener("click", () => {
    const muted = mute.getAttribute("aria-pressed") !== "true";
    void invoke("media_set_muted", { muted });
  });

  return (volume) => {
    input.disabled = mute.disabled = !volume;
    if (!volume) return;
    mute.setAttribute("aria-pressed", String(volume.muted));
    mute.setAttribute("aria-label", volume.muted ? "Unmute" : "Mute");
    control.show(Math.round(volume.level * 100));
  };
}
