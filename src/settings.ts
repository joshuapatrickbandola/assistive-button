/**
 * The settings in use. They are stored in a JSON file in the app's data folder;
 * see `settings-schema.ts` for what it may hold.
 */
import { invoke } from "@tauri-apps/api/core";
import { reportProblem } from "./problems";
import { checkSettings, type Settings } from "./settings-schema";

export * from "./settings-schema";

/** What is stored, or `null` before there is a file. */
const stored = () => invoke<unknown>("settings_load");

/** The settings as they are now, so a change applies the next time it is used. */
export async function loadSettings(): Promise<Settings> {
  const { settings } = checkSettings((await stored()) ?? {});
  return settings;
}

/**
 * For startup, from the main window only: creates the file if there is none, so
 * there is something to edit, and reports values that could not be used. A file
 * that exists is never rewritten here.
 */
export async function prepareSettings(): Promise<Settings> {
  const found = await stored();
  const { settings, problems } = checkSettings(found ?? {});
  if (found === null) {
    await invoke("settings_save", { settings }).catch((error) =>
      reportProblem("Saving the settings", error),
    );
  } else if (problems.length > 0) {
    await invoke("settings_report", { problems }).catch((error) =>
      reportProblem("Checking the settings", error),
    );
  }
  return settings;
}
