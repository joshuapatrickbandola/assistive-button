import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Switches Windows and apps between dark and light. */
export const darkMode: Action = {
  id: "system.dark-mode",
  label: "Dark mode",
  icon: '<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5Z"/>',
  group: "system",
  isActive: () => invoke("dark_mode_get"),
  run: async () => {
    await invoke("dark_mode_set", { dark: !(await invoke<boolean>("dark_mode_get")) });
  },
  // Hidden if the setting cannot be read.
  isAvailable: () =>
    invoke("dark_mode_get").then(
      () => true,
      () => false,
    ),
};
