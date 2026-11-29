/** The volume and brightness panel. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { slider } from "./slider";
import type { Snapshot } from "./types";
import { volumeControls } from "./volume";
import { reportProblem, watchForErrors } from "../problems";

watchForErrors("levels");

async function setUpBrightness() {
  const percent = await invoke<number | null>("brightness_get");
  if (percent === null) return;
  document.querySelector<HTMLElement>("#light")!.hidden = false;
  document.querySelector("#heading")!.textContent = "Volume and brightness";

  // Each change takes a moment, so only the newest value waits its turn.
  let wanted: number | null = null;
  let sending = false;
  // Said once for each opening of the panel, however long the slider is moved.
  let failed = false;
  const send = async () => {
    if (sending) return;
    sending = true;
    while (wanted !== null) {
      const next = wanted;
      wanted = null;
      await invoke("brightness_set", { percent: next }).catch((error) => {
        if (!failed) reportProblem("Brightness", error);
        failed = true;
      });
    }
    sending = false;
  };
  slider(
    document.querySelector<HTMLInputElement>("#brightness")!,
    document.querySelector<HTMLOutputElement>("#brightness-level")!,
    (value) => {
      wanted = value;
      void send();
    },
  ).show(percent);
}

async function main() {
  const showVolume = volumeControls();
  const volume = document.querySelector<HTMLInputElement>("#volume")!;
  let reported = false;
  const render = (snapshot: Snapshot) => {
    const wasDisabled = volume.disabled;
    showVolume(snapshot.volume);
    if (wasDisabled && !volume.disabled && document.activeElement === document.body) {
      volume.focus();
    }
  };

  const close = () => void invoke("panel_close");
  document.querySelector("#close")!.addEventListener("click", close);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  await listen<Snapshot>("media", ({ payload }) => {
    reported = true;
    render(payload);
  });
  const current = await invoke<Snapshot>("media_state");
  if (!reported && current.volume) render(current);
  await setUpBrightness();

  await invoke("popup_ready");
  if (!volume.disabled) volume.focus();
}

main();
