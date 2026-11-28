import { invoke } from "@tauri-apps/api/core";
import { defaultSettings } from "../settings";
import type { Action } from "./types";

export const openDownloads: Action = {
  id: "launch.downloads",
  label: "Downloads",
  icon: '<path d="M12 4v11M7 11l5 5 5-5M5 20h14"/>',
  group: "launch",
  run: () =>
    invoke("launch_folder", {
      folder: "downloads",
      captureFolder: defaultSettings.capture.folder,
    }),
  isAvailable: async () => true,
};
