/** The settings window. Every change is saved at once, and so applied at once. */
import { invoke } from "@tauri-apps/api/core";
import { type EdgeMode, loadSettings, RANGES, type Settings } from "../settings";
import { pressed } from "./accelerator";
import { actionsSection } from "./actions-section";
import { launchSection } from "./launch-section";
import { captureFolder, languages, startAtSignIn } from "./options";
import { watchForErrors } from "../problems";

watchForErrors("settings");

const EDGE_CHOICES: [EdgeMode, string][] = [
  ["auto", "Automatic"],
  ["on", "On"],
  ["absorb-only", "Takes it back"],
  ["off", "Off"],
];

const find = <T extends Element>(selector: string) => document.querySelector<T>(selector)!;

type Value = string | number | boolean;

/** Reads or writes a setting named like `button.edges.left`. */
function holder(settings: Settings, name: string) {
  const path = name.split(".");
  const key = path.pop()!;
  const object = path.reduce<any>((inner, part) => inner[part], settings);
  return {
    get: (): Value => object[key],
    set: (value: Value) => (object[key] = value),
  };
}

function describe(value: number, unit: string): string {
  if (unit === "ms") return `${value} ms`;
  if (unit === "s") return `${value / 1000} s`;
  return `${value} ${unit}`;
}

async function main() {
  const settings = await loadSettings();
  const problem = find<HTMLParagraphElement>("#problem");

  let actions: ReturnType<typeof actionsSection> | undefined;
  /** Saves run one after another, so the last change is the one that stays. */
  let saving = Promise.resolve();
  const save = () => {
    actions?.refresh();
    const snapshot = structuredClone(settings);
    saving = saving.then(async () => {
      try {
        await invoke("settings_save", { settings: snapshot });
        problem.hidden = true;
      } catch (error) {
        problem.textContent = `Could not save: ${String(error)}`;
        problem.hidden = false;
        problem.scrollIntoView({ block: "nearest" });
      }
    });
  };

  for (const select of document.querySelectorAll<HTMLSelectElement>(".edges select")) {
    for (const [value, label] of EDGE_CHOICES) select.add(new Option(label, value));
  }
  // Filled before the controls take their values.
  await languages(find<HTMLSelectElement>("#language"), settings.ocr.language);

  const controls = document.querySelectorAll<HTMLInputElement | HTMLSelectElement>("[data-setting]");
  for (const control of controls) {
    const name = control.dataset.setting!;
    const setting = holder(settings, name);
    if (control instanceof HTMLInputElement && control.type === "checkbox") {
      control.checked = setting.get() === true;
      control.addEventListener("change", () => {
        setting.set(control.checked);
        save();
      });
    } else if (control instanceof HTMLInputElement && control.type === "number") {
      const [low, high] = RANGES[name];
      control.min = String(low);
      control.max = String(high);
      control.value = String(setting.get());
      control.addEventListener("change", () => {
        const typed = control.valueAsNumber;
        // Anything unusable goes back to what it was; the rest is kept in range.
        if (Number.isFinite(typed)) setting.set(Math.min(Math.max(typed, low), high));
        control.value = String(setting.get());
        save();
      });
    } else if (control instanceof HTMLInputElement && control.type === "radio") {
      control.checked = control.value === setting.get();
      control.addEventListener("change", () => {
        setting.set(control.value);
        save();
      });
    } else if (control instanceof HTMLInputElement) {
      const [low, high] = RANGES[name];
      control.min = String(low);
      control.max = String(high);
      control.value = String(setting.get());
      const output = find<HTMLOutputElement>(`output[for="${control.id}"]`);
      // The stored value is shown even where it falls between the slider's steps.
      const show = (value: number) => {
        output.textContent = describe(value, control.dataset.unit!);
        control.setAttribute("aria-valuetext", output.textContent);
      };
      show(Number(setting.get()));
      control.addEventListener("input", () => show(Number(control.value)));
      // Saved on release, not at every step of a drag.
      control.addEventListener("change", () => {
        setting.set(Number(control.value));
        save();
      });
    } else {
      control.value = String(setting.get());
      control.addEventListener("change", () => {
        setting.set(control.value);
        save();
      });
    }
  }

  captureFolder(settings, save);
  // After the plain controls, so the setting is already up to date when it runs.
  await startAtSignIn(settings);
  actions = actionsSection(find<HTMLElement>("#actions"), settings, save);
  actions.refresh();
  launchSection(
    find<HTMLElement>("#launch-folders"),
    find<HTMLElement>("#launch-favorites"),
    settings,
    save,
  );

  const shown = find<HTMLElement>("#shortcut");
  const record = find<HTMLButtonElement>("#record");
  const remove = find<HTMLButtonElement>("#remove");
  const message = find<HTMLParagraphElement>("#shortcut-message");
  let recording = false;

  const say = (text: string, bad = false) => {
    message.textContent = text;
    message.classList.toggle("bad", bad);
  };
  const draw = () => {
    shown.textContent = recording ? "Press the keys…" : settings.menu.shortcut || "None";
    record.textContent = recording ? "Cancel" : "Change";
    remove.disabled = recording || settings.menu.shortcut === "";
  };
  const stop = () => {
    recording = false;
    draw();
  };

  /** Takes the new shortcut into use first, so a taken one is never saved. */
  const use = async (value: string) => {
    stop();
    try {
      await invoke("set_shortcut", { shortcut: value });
    } catch {
      const kept = settings.menu.shortcut || "none";
      say(`${value} could not be used; another app may own it. The shortcut is still ${kept}.`, true);
      return;
    }
    settings.menu.shortcut = value;
    say("");
    draw();
    save();
  };

  record.addEventListener("click", () => {
    recording = !recording;
    const how = "Hold Ctrl, Alt or the Windows key and press another key. Esc cancels.";
    const taken = "If nothing happens, Windows or another app is using those keys.";
    say(recording ? `${how} ${taken}` : "");
    draw();
  });
  remove.addEventListener("click", () => void use(""));
  record.addEventListener("blur", () => {
    if (!recording) return;
    say("");
    stop();
  });
  window.addEventListener(
    "keydown",
    (event) => {
      if (!recording) return;
      // Nothing else may act on the keys while they are being recorded.
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      if (event.code === "Escape") {
        say("");
        stop();
        return;
      }
      const result = pressed(event);
      if (result.kind === "shortcut") void use(result.value);
      else if (result.kind === "needs-modifier") say("Add Ctrl, Alt or the Windows key.", true);
      else if (result.kind === "unsupported") say("That key cannot be used.", true);
    },
    true,
  );
  draw();

  const active = await invoke<string>("shortcut_current");
  if (settings.menu.shortcut && !active) {
    say(`${settings.menu.shortcut} is not working; another app may own it.`, true);
  }

  await invoke("popup_ready");
}

main();
