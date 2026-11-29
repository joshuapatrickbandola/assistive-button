import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";
import type { Action } from "./types";

/** Where screenshots and recordings are saved. */
export const openScreenshots: Action = {
  id: "launch.screenshots",
  label: "Screenshots",
  icon: '<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="9" cy="10" r="1.5"/><path d="m5 18 5-5 3 3 3-3 3 3"/>',
  group: "launch",
  run: async () => {
    const { capture } = await loadSettings();
    await invoke("launch_folder", { folder: "screenshots", captureFolder: capture.folder });
  },
  isAvailable: async () => true,
};
