import { logPlaceholder } from "./placeholder-log";
import type { Action } from "./types";

/** Placeholder: a third entry, to show the fan layout. */
export const star: Action = {
  id: "placeholder.star",
  label: "Favourite",
  icon: '<path d="m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9Z"/>',
  run: () => logPlaceholder("Favourite chosen"),
  isAvailable: async () => true,
};
