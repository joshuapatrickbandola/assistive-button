/** The user's own folders and favourites on the Launch list. */
import { invoke } from "@tauri-apps/api/core";
import { moved } from "../actions/arrange";
import { MOST_FAVORITES } from "../actions/custom-shortcuts";
import { reportProblem } from "../problems";
import type { Settings } from "../settings";
import { nameFromPath } from "./paths";
import { handleButton, sortable } from "./sortable";

interface Entry {
  label: string;
  /** The folder's path, or the favourite's target. */
  value: string;
}

interface Kind {
  /** One of them, as in "Add folder". */
  noun: string;
  wanted: "folder" | "file";
  placeholder: string;
  most: number;
  read(): Entry[];
  write(entries: Entry[]): void;
}

function field(value: string, placeholder: string, name: string): HTMLInputElement {
  const input = document.createElement("input");
  input.type = "text";
  input.value = value;
  input.placeholder = placeholder;
  input.setAttribute("aria-label", name);
  input.spellcheck = false;
  return input;
}

function button(text: string, name: string, chosen: () => void): HTMLButtonElement {
  const element = document.createElement("button");
  element.type = "button";
  element.textContent = text;
  element.setAttribute("aria-label", name);
  element.addEventListener("click", chosen);
  return element;
}

function editor(container: HTMLElement, kind: Kind, save: () => void) {
  const list = document.createElement("ul");
  const add = button(`Add ${kind.noun}`, `Add ${kind.noun}`, () => {
    change([...kind.read(), { label: "", value: "" }]);
    list.querySelector<HTMLInputElement>("li:last-child input")?.focus();
  });
  container.append(list, add);

  const change = (entries: Entry[]) => {
    kind.write(entries);
    save();
    draw();
  };
  const update = (index: number, part: Partial<Entry>) => {
    kind.write(kind.read().map((entry, i) => (i === index ? { ...entry, ...part } : entry)));
    save();
  };

  const draw = () => {
    const entries = kind.read();
    list.replaceChildren(
      ...entries.map((entry, index) => {
        const which = `${kind.noun} ${index + 1}`;
        const label = field(entry.label, "Name", `Name of ${which}`);
        const value = field(entry.value, kind.placeholder, `Location of ${which}`);
        label.addEventListener("change", () => update(index, { label: label.value }));
        value.addEventListener("change", () => update(index, { value: value.value.trim() }));
        const browse = button("Browse…", `Browse for ${which}`, async () => {
          browse.disabled = true;
          const path = await invoke<string | null>("pick_path", { wanted: kind.wanted }).catch(
            (error) => {
              reportProblem("The folder and file dialog", error);
              return null;
            },
          );
          browse.disabled = false;
          if (!path) return;
          value.value = path;
          // A name is suggested only where none was typed.
          if (!label.value.trim()) label.value = nameFromPath(path);
          update(index, { value: path, label: label.value });
        });
        const remove = button("Remove", `Remove ${which}`, () => {
          change(kind.read().filter((_, i) => i !== index));
          add.focus();
        });
        const item = document.createElement("li");
        const row = document.createElement("div");
        row.className = "item launch-item";
        row.append(handleButton(which), label, value, browse, remove);
        item.append(row);
        return item;
      }),
    );
    add.disabled = entries.length >= kind.most;
  };

  sortable(list, (from, to) => {
    const hadFocus = list.contains(document.activeElement);
    change(moved(kind.read(), from, to));
    // The list was drawn afresh; the keyboard stays with the entry that moved.
    if (hadFocus) list.children[to]?.querySelector<HTMLElement>(".handle")?.focus();
  });
  draw();
}

export function launchSection(
  folders: HTMLElement,
  favorites: HTMLElement,
  settings: Settings,
  save: () => void,
) {
  editor(
    folders,
    {
      noun: "folder",
      wanted: "folder",
      placeholder: "Folder path",
      most: 20,
      read: () => settings.launch.folders.map((f) => ({ label: f.label, value: f.path })),
      write: (entries) =>
        (settings.launch.folders = entries.map((e) => ({ label: e.label, path: e.value }))),
    },
    save,
  );
  editor(
    favorites,
    {
      noun: "favorite",
      wanted: "file",
      placeholder: "App, file or https:// link",
      most: MOST_FAVORITES,
      read: () => settings.launch.favorites.map((f) => ({ label: f.label, value: f.target })),
      write: (entries) =>
        (settings.launch.favorites = entries.map((e) => ({ label: e.label, target: e.value }))),
    },
    save,
  );
}
