import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";
import type { Action } from "./types";

/** Starts or stops the focus timer. The button stays out and shows it. */
export const focusTimer: Action = {
  id: "tools.focus-timer",
  label: "Focus timer",
  icon: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2M9 2h6"/>',
  group: "tools",
  isActive: () => invoke("timer_active"),
  run: async () => invoke("timer_toggle", { lengths: (await loadSettings()).timer }),
  isAvailable: async () => true,
};
