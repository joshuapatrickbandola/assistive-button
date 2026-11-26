import { invoke } from "@tauri-apps/api/core";
import { loadSettings } from "../settings";

/** Records the button's monitor until the button is clicked again. */
export async function startRecording(): Promise<void> {
  const { capture } = await loadSettings();
  await invoke("record_start", { folder: capture.folder, options: capture.recording });
}

/** Shared by the screenshot actions; the backend does the work. */
export async function takeScreenshot(mode: "full" | "region"): Promise<void> {
  const { capture } = await loadSettings();
  await invoke("capture_screenshot", { mode, folder: capture.folder });
}
