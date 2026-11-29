/**
 * What can be set, the defaults, and how a stored file is checked. It imports
 * nothing, so it can be tested without the app.
 */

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
    /** Keep out of the way while a fullscreen app or game is in front. */
    hideInFullscreen: boolean;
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
      /** Higher is sharper and makes larger files. */
      quality: "low" | "medium" | "high";
    };
  };
  theme: "system" | "light" | "dark";
  startup: {
    /** Start when you sign in to Windows. Only the built app can. */
    launchAtLogin: boolean;
  };
  /** Which actions the menu shows, and in what order. Ids are in `src/actions/`. */
  actions: {
    /** Left out of the menu. A switch that is on stays until it is turned off. */
    disabled: string[];
    /** Actions in the order they appear within their groups. Any not named follow. */
    order: string[];
    /** Groups, and actions outside groups, in the order of the first ring. */
    menuOrder: string[];
  };
}

export const defaultSettings: Settings = {
  button: {
    size: 48,
    edges: { left: "auto", right: "absorb-only", top: "auto", bottom: "auto" },
    hoverDelayMs: 400,
    pullThreshold: 40,
    absorbDelayMs: 3000,
    dragThreshold: 5,
    hideInFullscreen: true,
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
    recording: { systemAudio: true, microphone: false, fps: 30, quality: "medium" },
  },
  theme: "system",
  startup: { launchAtLogin: true },
  actions: { disabled: [], order: [], menuOrder: [] },
};

/** Allowed ranges. A number outside its range is brought to the nearest end. */
export const RANGES: Record<string, [number, number]> = {
  "button.size": [36, 72],
  "button.hoverDelayMs": [0, 5000],
  "button.pullThreshold": [10, 150],
  "button.absorbDelayMs": [500, 60000],
  "button.dragThreshold": [1, 30],
  "timer.focusMinutes": [0.1, 180],
  "timer.breakMinutes": [0.1, 180],
  "capture.recording.fps": [5, 60],
};

const EDGE_MODES: EdgeMode[] = ["auto", "on", "absorb-only", "off"];

/** Settings that are one of a few words. */
const CHOICES: Record<string, readonly string[]> = {
  "button.edges.left": EDGE_MODES,
  "button.edges.right": EDGE_MODES,
  "button.edges.top": EDGE_MODES,
  "button.edges.bottom": EDGE_MODES,
  "menu.layout": ["radial", "grid"],
  "colorPicker.copyAs": ["hex", "rgb"],
  "capture.recording.quality": ["low", "medium", "high"],
  theme: ["system", "light", "dark"],
};

/** Lists of entries with these text fields; other lists hold plain text. */
const LISTS: Record<string, readonly string[]> = {
  "launch.folders": ["label", "path"],
  "launch.favorites": ["label", "target"],
};

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

function checked(value: unknown, fallback: unknown, name: string, problems: string[]): unknown {
  if (isObject(fallback)) {
    if (value !== undefined && !isObject(value)) problems.push(name);
    const stored = isObject(value) ? value : {};
    // Only the known settings are kept.
    return Object.fromEntries(
      Object.entries(fallback).map(([key, inner]) => [
        key,
        checked(stored[key], inner, name ? `${name}.${key}` : key, problems),
      ]),
    );
  }
  // A setting that is not there simply has its default.
  if (value === undefined) return structuredClone(fallback);
  if (Array.isArray(fallback)) {
    const fields = LISTS[name];
    const entries = Array.isArray(value) ? value : [];
    const usable = entries.filter((entry) =>
      fields
        ? isObject(entry) && fields.every((field) => typeof entry[field] === "string")
        : typeof entry === "string",
    );
    if (!Array.isArray(value) || usable.length !== entries.length) problems.push(name);
    return structuredClone(usable);
  }
  if (typeof value !== typeof fallback || (typeof value === "number" && !Number.isFinite(value))) {
    problems.push(name);
    return fallback;
  }
  if (typeof value === "string" && CHOICES[name] && !CHOICES[name].includes(value)) {
    problems.push(name);
    return fallback;
  }
  if (typeof value === "number" && RANGES[name]) {
    const [low, high] = RANGES[name];
    const kept = Math.min(Math.max(value, low), high);
    if (kept !== value) problems.push(name);
    return kept;
  }
  return value;
}

/**
 * Complete, usable settings from whatever was stored. Anything missing or
 * unusable gets its default; `problems` names what was there but not usable.
 */
export function checkSettings(stored: unknown): { settings: Settings; problems: string[] } {
  const problems: string[] = [];
  const settings = checked(stored, defaultSettings, "", problems) as Settings;
  return { settings, problems };
}
