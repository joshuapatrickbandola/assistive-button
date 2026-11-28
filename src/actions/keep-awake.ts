import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Stops the computer sleeping and the screen turning off until switched off. */
export const keepAwake: Action = {
  id: "system.keep-awake",
  label: "Keep awake",
  icon: '<path d="M5 9h11v5a5 5 0 0 1-5 5h-1a5 5 0 0 1-5-5Z"/><path d="M16 10h1.5a2.5 2.5 0 0 1 0 5H16M8 3v3M11.5 3v3"/>',
  group: "system",
  isActive: () => invoke("keep_awake_get"),
  run: async () => {
    await invoke("keep_awake_set", { awake: !(await invoke<boolean>("keep_awake_get")) });
  },
  isAvailable: async () => true,
};
