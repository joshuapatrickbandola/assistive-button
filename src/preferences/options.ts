/** The settings that need more than a plain control. */
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "../settings";

interface Language {
  tag: string;
  name: string;
}

/** Adds the installed text recognition languages to the list. */
export async function languages(select: HTMLSelectElement, chosen: string) {
  const installed = await invoke<Language[]>("ocr_languages").catch(() => []);
  for (const { tag, name } of installed) select.add(new Option(name, tag));
  // A language set in the file but not installed is shown, not silently changed.
  if (chosen && !installed.some((language) => language.tag === chosen)) {
    select.add(new Option(`${chosen} (not in the list)`, chosen));
  }
}

/** Where captures are saved, chosen with the Windows folder dialog. */
export function captureFolder(settings: Settings, save: () => void) {
  const shown = document.querySelector<HTMLElement>("#folder")!;
  const choose = document.querySelector<HTMLButtonElement>("#folder-choose")!;
  const usual = document.querySelector<HTMLButtonElement>("#folder-default")!;
  const draw = () => {
    shown.textContent = settings.capture.folder || "Pictures\\AssistiveButton (default)";
    shown.title = settings.capture.folder;
    usual.disabled = settings.capture.folder === "";
  };
  const use = (folder: string) => {
    settings.capture.folder = folder;
    draw();
    save();
  };
  choose.addEventListener("click", async () => {
    choose.disabled = true;
    const path = await invoke<string | null>("pick_path", { wanted: "folder" }).catch((error) => {
      console.error(error);
      return null;
    });
    choose.disabled = false;
    if (path) use(path);
  });
  usual.addEventListener("click", () => use(""));
  draw();
}
