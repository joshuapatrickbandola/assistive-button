import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Minimises everything, or brings it back, like Win+D. */
export const showDesktop: Action = {
  id: "system.show-desktop",
  label: "Show desktop",
  icon: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4M7 13h10"/>',
  group: "system",
  run: () => invoke("show_desktop"),
  isAvailable: async () => true,
};
