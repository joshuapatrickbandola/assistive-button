import { startRecording } from "./capture";
import type { Action } from "./types";

/** Click the button again to stop. */
export const recordScreen: Action = {
  id: "capture.record-screen",
  label: "Record screen",
  icon: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3.5" fill="currentColor"/>',
  group: "capture",
  run: () => startRecording("full"),
  isAvailable: async () => true,
};
