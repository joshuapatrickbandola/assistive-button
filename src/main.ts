import { loadSettings } from "./settings";

async function main() {
  const settings = await loadSettings();
  const app = document.querySelector<HTMLDivElement>("#app")!;
  app.textContent = `Assistive Button (Phase 0) - button size ${settings.button.size}px`;
}

main();
