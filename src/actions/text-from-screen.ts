import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";
import type { Action } from "./types";

/** Copies the text inside a region of the screen. */
export const textFromScreen: Action = {
  id: "tools.text-from-screen",
  label: "Text from screen",
  icon: '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><path d="M8 9h8M12 9v7"/>',
  group: "tools",
  run: async () => {
    const { ocr } = await loadSettings();
    await invoke("capture_tool", { tool: { kind: "text", language: ocr.language } });
  },
  // Hidden if Windows has no text recognition for the user's languages.
  isAvailable: () => invoke("ocr_available"),
};
