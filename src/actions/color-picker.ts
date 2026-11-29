import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";
import type { Action } from "./types";

/** Picks any pixel on the screen and copies its colour. */
export const colorPicker: Action = {
  id: "tools.color-picker",
  label: "Color picker",
  icon: '<path d="m14 6 4 4M16 4a2.8 2.8 0 0 1 4 4l-2 2-4-4ZM14 8l-8.5 8.5L4 20l3.5-1.5L16 10"/>',
  group: "tools",
  run: async () => {
    const { colorPicker } = await loadSettings();
    await invoke("capture_tool", { tool: { kind: "color", format: colorPicker.copyAs } });
  },
  isAvailable: async () => true,
};
