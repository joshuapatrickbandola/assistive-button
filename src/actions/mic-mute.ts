import { invoke } from "@tauri-apps/api/core";
import type { Action } from "./types";

/** Mutes the microphone for every app. The button stays out and shows it. */
export const micMute: Action = {
  id: "system.mic-mute",
  label: "Mute microphone",
  icon: '<path d="M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0ZM5 11a7 7 0 0 0 14 0M12 18v3M4 3l16 18"/>',
  group: "system",
  isActive: () => invoke("mic_muted_get"),
  run: async () => {
    await invoke("mic_set_muted", { muted: !(await invoke<boolean>("mic_muted_get")) });
  },
  // Hidden on a computer without a microphone.
  isAvailable: () => invoke("mic_available"),
};
