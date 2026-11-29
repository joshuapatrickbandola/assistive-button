/** The quick note. Every change goes to the backend, which does the saving. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { watchForErrors } from "../problems";

watchForErrors("note");

async function main() {
  const text = document.querySelector<HTMLTextAreaElement>("#text")!;
  const state = document.querySelector<HTMLElement>("#state")!;
  const say = (message: string, failed = false) => {
    state.textContent = message;
    state.title = message;
    state.classList.toggle("failed", failed);
  };

  const close = () => void invoke("panel_close");
  document.querySelector("#close")!.addEventListener("click", close);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") close();
  });

  await listen<{ error: string | null }>("note-saved", ({ payload }) => {
    if (payload.error) say(`Not saved: ${payload.error}`, true);
    else say("Saved");
  });

  text.addEventListener("input", () => {
    say("");
    // Sent at once: the panel may be closed before any delay here would end.
    invoke("note_update", { text: text.value }).catch((error) => say(String(error), true));
  });

  try {
    text.value = await invoke<string>("note_load");
    text.disabled = false;
  } catch (error) {
    // Stays read-only, so an unreadable note is never overwritten.
    say(`Could not open the note: ${String(error)}`, true);
  }

  await invoke("popup_ready");
  text.focus();
  text.setSelectionRange(text.value.length, text.value.length);
}

main();
