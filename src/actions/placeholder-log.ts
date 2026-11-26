import { invoke } from "@tauri-apps/api/core";

/** Placeholder actions have nothing to do yet, so they report to the terminal. */
export function logPlaceholder(message: string): Promise<void> {
  return invoke("action_log", { message });
}
