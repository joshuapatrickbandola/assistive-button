import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Opens the panel with what is playing, playback controls and the volume. */
export const music: Action = {
  id: "media.panel",
  label: "Music",
  icon: '<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
  run: () => invoke("media_panel_open"),
  isAvailable: async () => true,
};
