/** The settings that need more than a plain control. */
import { invoke } from "@tauri-apps/api/core";
import { reportProblem } from "../problems";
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

interface StartupStatus {
  available: boolean;
  registered: boolean;
  blocked: boolean;
}

/** What to say under the box for starting at sign-in. */
function startupNote(status: StartupStatus, wanted: boolean): string {
  if (!status.available) return "Only the built app can do this, not a development build.";
  if (wanted && status.blocked) {
    return "Windows has this turned off under Task Manager > Startup apps. Untick and tick this box to turn it on again.";
  }
  return "";
}

/**
 * Ticking the box is a clear request, so it also undoes having turned the app's
 * startup off in Windows.
 */
export function startAtSignIn(settings: Settings) {
  const box = document.querySelector<HTMLInputElement>("#startup")!;
  const message = document.querySelector<HTMLElement>("#startup-message")!;
  const show = async (command: string, args?: Record<string, unknown>) => {
    try {
      const status = await invoke<StartupStatus>(command, args);
      message.textContent = startupNote(status, settings.startup.launchAtLogin);
      message.classList.toggle("bad", status.available && status.blocked && box.checked);
    } catch (error) {
      message.textContent = `Could not change startup: ${String(error)}`;
      message.classList.add("bad");
    }
  };
  box.addEventListener("change", () => {
    void show("autostart_apply", { enabled: box.checked, explicit: true });
  });
  return show("autostart_status");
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
      reportProblem("The folder and file dialog", error);
      return null;
    });
    choose.disabled = false;
    if (path) use(path);
  });
  usual.addEventListener("click", () => use(""));
  draw();
}
