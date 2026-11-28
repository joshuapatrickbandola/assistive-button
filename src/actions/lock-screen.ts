import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

export const lockScreen: Action = {
  id: "system.lock",
  label: "Lock screen",
  icon: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  group: "system",
  run: () => invoke("lock_screen"),
  isAvailable: async () => true,
};
