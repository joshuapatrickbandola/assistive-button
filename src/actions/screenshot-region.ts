import { takeScreenshot } from "./capture";
import type { Action } from "./types";

export const screenshotRegion: Action = {
  id: "capture.screenshot-region",
  label: "Screenshot region",
  icon: '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><path d="M9 12h6M12 9v6"/>',
  group: "capture",
  run: () => takeScreenshot("region"),
  isAvailable: async () => true,
};
