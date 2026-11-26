/** App settings. Persisted to a local JSON file from Phase 6; edit the defaults here for now. */
export interface Settings {
  button: {
    /** Diameter in logical pixels. */
    size: number;
    /** Pointer travel, in logical pixels, that turns a click into a drag. */
    dragThreshold: number;
  };
  menu: { layout: "radial" | "grid"; shortcut: string };
  theme: "system" | "light" | "dark";
}

export const defaultSettings: Settings = {
  button: {
    size: 48,
    dragThreshold: 5,
  },
  menu: { layout: "radial", shortcut: "Ctrl+Alt+Space" },
  theme: "system",
};

export async function loadSettings(): Promise<Settings> {
  return structuredClone(defaultSettings);
}
