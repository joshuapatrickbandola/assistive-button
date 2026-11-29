import { loadSettings, type Settings } from "../settings";
import { inOrder } from "./arrange";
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
export function actionList(settings: Settings): Action[] {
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

/**
 * The actions the menu should offer right now, in the user's order. One that
 * cannot be used, or that fails the check, is left out. So is one turned off in
 * the settings, unless it is a switch that is on and still needs turning off.
 */
export async function availableActions(): Promise<Action[]> {
  const settings = await loadSettings();
  const { disabled, order } = settings.actions;
  const all = inOrder(actionList(settings), order, (action) => action.id);
  const checks = await Promise.all(
    all.map(async (action) => {
      if (disabled.includes(action.id)) {
        return (await action.isActive?.().catch(() => false)) ?? false;
      }
      return action.isAvailable().catch(() => false);
    }),
  );
  return all.filter((_, index) => checks[index]);
}
