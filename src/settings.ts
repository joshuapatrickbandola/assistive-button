/** App settings. Persisted to a local JSON file from Phase 6; edit the defaults here for now. */
export interface Settings {
  button: {
    /** Diameter in logical pixels. */
    size: number;
    /** Opacity when idle, 0 to 1. */
    idleOpacity: number;
    /** Gap from the screen edge after snapping, in logical pixels. */
    edgeInset: number;
    /** Pointer travel, in logical pixels, that turns a click into a drag. */
    dragThreshold: number;
    /** Slide half off the edge when idle. */
    autoTuck: boolean;
    autoTuckDelayMs: number;
  };
  menu: { layout: "radial" | "grid"; shortcut: string };
  theme: "system" | "light" | "dark";
}

export const defaultSettings: Settings = {
  button: {
    size: 48,
    idleOpacity: 0.3,
    edgeInset: 6,
    dragThreshold: 5,
    autoTuck: false,
    autoTuckDelayMs: 3000,
  },
  menu: { layout: "radial", shortcut: "Ctrl+Alt+Space" },
  theme: "system",
};

export async function loadSettings(): Promise<Settings> {
  return structuredClone(defaultSettings);
}
