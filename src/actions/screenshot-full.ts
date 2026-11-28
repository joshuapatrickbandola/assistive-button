import { takeScreenshot } from "./capture";
import type { Action } from "./types";

/** The whole of the monitor the button is on. */
export const screenshotFull: Action = {
  id: "capture.screenshot-full",
  label: "Screenshot screen",
  icon: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
  group: "capture",
  run: () => takeScreenshot("full"),
  isAvailable: async () => true,
};
