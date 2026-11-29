/** One action for each folder and favourite listed in the settings. */
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "../settings";
import type { Action } from "./types";

export const MOST_FAVORITES = 6;

const FOLDER_ICON = '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>';
const STAR_ICON =
  '<path d="m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9Z"/>';
const LINK_ICON =
  '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>';

function shortcut(id: string, label: string, target: string, icon: string): Action {
  return {
    id,
    label: label.trim() || target,
    icon,
    group: "launch",
    run: () => invoke("launch_open", { target }),
    // An entry without a target is left out rather than failing when chosen.
    isAvailable: async () => target.trim() !== "",
  };
}

export function customShortcuts(settings: Settings["launch"]): Action[] {
  const folders = settings.folders.map((folder, index) =>
    shortcut(`launch.folder.${index}`, folder.label, folder.path, FOLDER_ICON),
  );
  const favorites = settings.favorites.slice(0, MOST_FAVORITES).map((favorite, index) => {
    const isLink = /^https?:\/\//i.test(favorite.target.trim());
    const icon = isLink ? LINK_ICON : STAR_ICON;
    return shortcut(`launch.favorite.${index}`, favorite.label, favorite.target, icon);
  });
  return [...folders, ...favorites];
}
