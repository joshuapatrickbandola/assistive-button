/** App settings. A Settings window arrives in Phase 6; edit the defaults here for now. */

/**
 * `auto` enables an edge unless the taskbar is on it. `absorb-only` never shows
 * a bump there, but the button can still stick to and be absorbed by that edge.
 */
export type EdgeMode = "auto" | "on" | "absorb-only" | "off";

export interface Settings {
  button: {
    /** Diameter in logical pixels. */
    size: number;
    /** What each screen edge may do. */
    edges: { left: EdgeMode; right: EdgeMode; top: EdgeMode; bottom: EdgeMode };
    /** How long the cursor rests on an edge before the bump appears. */
    hoverDelayMs: number;
    /** How far to drag the bump, in logical pixels, to pull the button out. */
    pullThreshold: number;
    /** How long an untouched button stays out. */
    absorbDelayMs: number;
    /** Pointer travel that turns a click on the button into a drag. */
    dragThreshold: number;
  };
  menu: { layout: "radial" | "grid"; shortcut: string };
  media: {
    /** While the button is out, ring it with the current track's progress. */
    progressRing: boolean;
  };
  /** Text from screen. A tag such as `en-US`; empty uses your Windows languages. */
  ocr: { language: string };
  /** What the color picker puts on the clipboard. */
  colorPicker: { copyAs: "hex" | "rgb" };
  /**
   * The last things you copied, to copy again. Off unless you turn it on. It is
   * kept in memory only, so quitting the app forgets it.
   */
  clipboardHistory: { enabled: boolean };
  /** The focus timer: work, then a break, then it stops. */
  timer: { focusMinutes: number; breakMinutes: number };
  /** The Launch list. Downloads and Screenshots are always on it. */
  launch: {
    /** More folders, as full paths. Write `\\` for each backslash, or use `/`. */
    folders: { label: string; path: string }[];
    /** Up to six apps, files or links, such as `https://example.com`. */
    favorites: { label: string; target: string }[];
  };
  capture: {
    /** Where captures are saved. Empty means Pictures\\AssistiveButton. */
    folder: string;
    recording: {
      /** Record what the computer is playing. */
      systemAudio: boolean;
      microphone: boolean;
      /** Frames per second, 5 to 60. */
      fps: number;
    };
  };
  theme: "system" | "light" | "dark";
}

export const defaultSettings: Settings = {
  button: {
    size: 48,
    edges: { left: "auto", right: "absorb-only", top: "auto", bottom: "auto" },
    hoverDelayMs: 400,
    pullThreshold: 40,
    absorbDelayMs: 3000,
    dragThreshold: 5,
  },
  menu: { layout: "radial", shortcut: "Ctrl+Alt+B" },
  media: { progressRing: false },
  ocr: { language: "" },
  colorPicker: { copyAs: "hex" },
  clipboardHistory: { enabled: false },
  timer: { focusMinutes: 25, breakMinutes: 5 },
  launch: {
    folders: [],
    favorites: [],
  },
  capture: {
    folder: "",
    recording: { systemAudio: true, microphone: false, fps: 30 },
  },
  theme: "system",
};

export async function loadSettings(): Promise<Settings> {
  return structuredClone(defaultSettings);
}
