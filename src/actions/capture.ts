import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";

/** The backend does the work. */
export async function takeScreenshot(): Promise<void> {
  const { capture } = await loadSettings();
  await invoke("capture_screenshot", { folder: capture.folder });
}
