import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** The last things copied, to copy again. Only there when turned on. */
export const clipboardHistory: Action = {
  id: "tools.clipboard-history",
  label: "Clipboard history",
  icon: '<path d="M9 4h6v3H9ZM9 5.5H6.5A1.5 1.5 0 0 0 5 7v12a1.5 1.5 0 0 0 1.5 1.5h11A1.5 1.5 0 0 0 19 19V7a1.5 1.5 0 0 0-1.500-1.500H15"/><path d="M8.500 11.500h7M8.500 15.500h5"/>',
  group: "tools",
  run: () => invoke("panel_open", { kind: "clipboard" }),
  isAvailable: () => invoke<boolean>("clipboard_enabled"),
};
