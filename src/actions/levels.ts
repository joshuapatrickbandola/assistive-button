import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Sliders for the volume and, where the screen supports it, brightness. */
export const levels: Action = {
  id: "system.levels",
  label: "Volume and brightness",
  icon: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5"/>',
  group: "system",
  run: async () => {
    const rows = (await invoke<number | null>("brightness_get")) === null ? 1 : 2;
    await invoke("panel_open", { kind: "levels", rows });
  },
  isAvailable: async () => true,
};
