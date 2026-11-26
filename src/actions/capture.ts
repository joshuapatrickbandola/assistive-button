import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";

/** Shared by the screenshot actions; the backend does the work. */
export async function takeScreenshot(mode: "full" | "region"): Promise<void> {
  const { capture } = await loadSettings();
  await invoke("capture_screenshot", { mode, folder: capture.folder });
}
