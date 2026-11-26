import { loadSettings } from "./settings";

async function main() {
  const settings = await loadSettings();
  document.documentElement.style.setProperty(
    "--idle-opacity",
    String(settings.button.idleOpacity),
  );
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

main();
