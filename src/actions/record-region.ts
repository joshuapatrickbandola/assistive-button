import { startRecording } from "./capture";
import type { Action } from "./types";

/** Click the button again to stop. */
export const recordRegion: Action = {
  id: "capture.record-region",
  label: "Record region",
  icon: '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3.5" fill="currentColor"/>',
  group: "capture",
  run: () => startRecording("region"),
  isAvailable: async () => true,
};
