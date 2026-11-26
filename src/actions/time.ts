import { logPlaceholder } from "./placeholder-log";
import type { Action } from "./types";

/** Placeholder: an action that computes something when run. */
export const time: Action = {
  id: "placeholder.time",
  label: "Show time",
  icon: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/>',
  run: () => logPlaceholder(`The time is ${new Date().toLocaleTimeString()}`),
  isAvailable: async () => true,
};
