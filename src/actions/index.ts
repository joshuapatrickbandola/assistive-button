import { loadSettings, type Settings } from "../settings";
import { clipboardHistory } from "./clipboard-history";
import { colorPicker } from "./color-picker";
import { customShortcuts } from "./custom-shortcuts";
import { darkMode } from "./dark-mode";
import { focusTimer } from "./focus-timer";
import { keepAwake } from "./keep-awake";
import { levels } from "./levels";
import { lockScreen } from "./lock-screen";
import { micMute } from "./mic-mute";
import { music } from "./music";
import { openDownloads } from "./open-downloads";
import { openScreenshots } from "./open-screenshots";
import { quickNote } from "./quick-note";
import { recordRegion } from "./record-region";
import { recordScreen } from "./record-screen";
import { screenshotFull } from "./screenshot-full";
import { screenshotRegion } from "./screenshot-region";
import { showDesktop } from "./show-desktop";
import { textFromScreen } from "./text-from-screen";
import type { Action } from "./types";

/**
 * The single central list of actions. Add, remove or reorder actions here only.
 * The menu shows each group (see `groups.ts`) in turn, then ungrouped actions.
 */
function actionList(settings: Settings): Action[] {
  return [
    screenshotRegion,
    screenshotFull,
    recordRegion,
    recordScreen,
    textFromScreen,
    colorPicker,
    quickNote,
    focusTimer,
    clipboardHistory,
    levels,
    micMute,
    keepAwake,
    darkMode,
    showDesktop,
    lockScreen,
    openDownloads,
    openScreenshots,
    ...customShortcuts(settings.launch),
    music,
  ];
}

/** The actions that can be used right now. One that fails the check is left out. */
export async function availableActions(): Promise<Action[]> {
  const all = actionList(await loadSettings());
  const checks = await Promise.all(all.map((action) => action.isAvailable().catch(() => false)));
  return all.filter((_, index) => checks[index]);
}
