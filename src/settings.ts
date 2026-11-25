/** App settings. Persisted to a local JSON file from Phase 6; defaults only for now. */
export interface Settings {
  button: { size: number; idleOpacity: number; autoTuck: boolean };
  menu: { layout: "radial" | "grid"; shortcut: string };
  theme: "system" | "light" | "dark";
}

export const defaultSettings: Settings = {
  button: { size: 48, idleOpacity: 0.3, autoTuck: false },
  menu: { layout: "radial", shortcut: "Ctrl+Alt+Space" },
  theme: "system",
};

export async function loadSettings(): Promise<Settings> {
  return structuredClone(defaultSettings);
}
