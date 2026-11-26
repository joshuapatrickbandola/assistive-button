import { invoke } from "@tauri-apps/api/core";
import { setupButton } from "./button";
import { loadSettings } from "./settings";

async function main() {
  const settings = await loadSettings();
  const element = document.querySelector<HTMLDivElement>("#button")!;
  document.documentElement.style.setProperty(
    "--idle-opacity",
    String(settings.button.idleOpacity),
  );
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  const { autoTuck, autoTuckDelayMs } = settings.button;
  const button = setupButton(element, {
    autoTuckDelayMs: autoTuck ? autoTuckDelayMs : null,
    onClick: () => {
      // The action menu arrives in Phase 2. Until then, a pulse confirms the click.
      element.animate(
        [{ transform: "scale(1)" }, { transform: "scale(0.8)" }, { transform: "scale(1)" }],
        { duration: 180, easing: "ease-out" },
      );
    },
  });

  await invoke("button_init", { config: settings.button });
  button.scheduleTuck();
}

main();
