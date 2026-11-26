import { logPlaceholder } from "./placeholder-log";
import type { Action } from "./types";

/** Placeholder: proves that the menu runs actions. */
export const hello: Action = {
  id: "placeholder.hello",
  label: "Say hello",
  icon: '<path d="M21 11.5a8.4 8.4 0 0 1-8.5 8.4 8.9 8.9 0 0 1-3.8-.9L3 21l1.9-5.2a8.2 8.2 0 0 1-1-4.3 8.4 8.4 0 0 1 8.6-8.4 8.4 8.4 0 0 1 8.5 8.4Z"/>',
  run: () => logPlaceholder("Hello from the menu"),
  isAvailable: async () => true,
};
