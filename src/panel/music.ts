/** The music panel: what is playing, playback controls and the output volume. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Snapshot } from "./types";
import { volumeControls } from "./volume";
import { watchForErrors } from "../problems";

watchForErrors("music");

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
  const showVolume = volumeControls();

  let artKey: string | null = null;
  let artUrl = "";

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
    showVolume(volume);
  };

  const command = (name: string) => void invoke("media_command", { command: name });
  toggle.addEventListener("click", () => command("toggle"));
  previous.addEventListener("click", () => command("previous"));
  next.addEventListener("click", () => command("next"));

  const close = () => void invoke("panel_close");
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
