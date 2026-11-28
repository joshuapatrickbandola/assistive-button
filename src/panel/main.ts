/** The music panel: what is playing, playback controls and the output volume. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Snapshot } from "./types";

/** After the slider moves, older reports are ignored for this long. */
const SLIDER_SETTLE_MS = 400;

const element = <T extends Element = HTMLElement>(id: string) =>
  document.querySelector(`#${id}`) as unknown as T;

async function main() {
  const title = element("title");
  const artist = element("artist");
  const player = element("player");
  const cover = element<HTMLImageElement>("cover");
  const toggle = element<HTMLButtonElement>("toggle");
  const previous = element<HTMLButtonElement>("previous");
  const next = element<HTMLButtonElement>("next");
  const mute = element<HTMLButtonElement>("mute");
  const slider = element<HTMLInputElement>("volume");
  const level = element<HTMLOutputElement>("level");

  let artKey: string | null = null;
  let artUrl = "";
  let sliderHeld = false;
  // Never moved: the first report must always show, however soon it arrives.
  let sliderMovedAt = -Infinity;

  const showArt = async (key: string | null) => {
    if (key === artKey) return;
    artKey = key;
    cover.hidden = true;
    if (!key) return;
    const bytes = await invoke<ArrayBuffer>("media_art");
    // The track may have changed while the picture was on its way.
    if (key !== artKey || bytes.byteLength === 0) return;
    URL.revokeObjectURL(artUrl);
    artUrl = URL.createObjectURL(new Blob([bytes]));
    cover.src = artUrl;
  };
  cover.addEventListener("load", () => (cover.hidden = false));

  const showLevel = (percent: number) => {
    level.textContent = `${percent}%`;
  };

  const render = ({ track, volume }: Snapshot) => {
    // Titles come from other apps: only ever set as text.
    title.textContent = track ? track.title || "Unknown title" : "Nothing playing";
    artist.textContent = track ? track.artist : "Start something in your music app.";
    player.textContent = track ? track.player : "";
    title.title = title.textContent;
    artist.title = artist.textContent;
    void showArt(track?.art ?? null);

    toggle.disabled = !track?.canToggle;
    previous.disabled = !track?.canPrevious;
    next.disabled = !track?.canNext;
    const playing = track?.playing ?? false;
    element("play-icon").toggleAttribute("hidden", playing);
    element("pause-icon").toggleAttribute("hidden", !playing);
    toggle.setAttribute("aria-label", playing ? "Pause" : "Play");

    slider.disabled = mute.disabled = !volume;
    if (!volume) return;
    mute.setAttribute("aria-pressed", String(volume.muted));
    mute.setAttribute("aria-label", volume.muted ? "Unmute" : "Mute");
    // Not while the user is moving it, or the thumb would jump back.
    if (!sliderHeld && performance.now() - sliderMovedAt > SLIDER_SETTLE_MS) {
      const percent = Math.round(volume.level * 100);
      slider.value = String(percent);
      showLevel(percent);
    }
  };

  const command = (name: string) => void invoke("media_command", { command: name });
  toggle.addEventListener("click", () => command("toggle"));
  previous.addEventListener("click", () => command("previous"));
  next.addEventListener("click", () => command("next"));
  mute.addEventListener("click", () => {
    const muted = mute.getAttribute("aria-pressed") !== "true";
    void invoke("media_set_muted", { muted });
  });

  slider.addEventListener("input", () => {
    sliderMovedAt = performance.now();
    showLevel(slider.valueAsNumber);
    void invoke("media_set_volume", { level: slider.valueAsNumber / 100 });
  });
  slider.addEventListener("pointerdown", () => (sliderHeld = true));
  for (const type of ["pointerup", "pointercancel"]) {
    window.addEventListener(type, () => (sliderHeld = false));
  }

  const close = () => void invoke("media_panel_close");
  element("close").addEventListener("click", close);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  let reported = false;
  await listen<Snapshot>("media", ({ payload }) => {
    reported = true;
    const wasDisabled = toggle.disabled;
    render(payload);
    // The first report enables the controls; start the keyboard on play/pause.
    if (wasDisabled && !toggle.disabled && document.activeElement === document.body) {
      toggle.focus();
    }
  });
  const current = await invoke<Snapshot>("media_state");
  // Empty until the first read; avoids flashing "Nothing playing".
  if (!reported && (current.track || current.volume)) render(current);

  await invoke("popup_ready");
  if (!toggle.disabled) toggle.focus();
}

main();
