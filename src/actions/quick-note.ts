import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** A small floating note that saves itself. */
export const quickNote: Action = {
  id: "tools.quick-note",
  label: "Quick note",
  icon: '<path d="M5 4h14v11l-5 5H5Z"/><path d="M14 20v-5h5M8 9h8M8 13h4"/>',
  group: "tools",
  run: () => invoke("panel_open", { kind: "note" }),
  isAvailable: async () => true,
};
