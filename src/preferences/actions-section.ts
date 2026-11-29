/** Which actions the menu shows, and in what order. */
import { actionList } from "../actions";
import { inOrder } from "../actions/arrange";
import { type ActionGroup, groups } from "../actions/groups";
import type { Action } from "../actions/types";
import { buildMenu, entryId } from "../menu/tree";
import type { Settings } from "../settings";
import { handleButton, sortable } from "./sortable";

/** Entries of the user's own, which are edited in the Launch section instead. */
const OWN_SHORTCUT = /^launch\.(folder|favorite)\./;

/** What the user should know about an action before relying on it. */
function note(action: Action, settings: Settings): string {
  return action.id === "tools.clipboard-history" && !settings.clipboardHistory.enabled
    ? "Also needs turning on under Tools"
    : "";
}

function icon(markup: string): SVGSVGElement {
  const element = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  element.setAttribute("viewBox", "0 0 24 24");
  element.setAttribute("aria-hidden", "true");
  // Icons come from the app's own modules, never from outside input.
  element.innerHTML = markup;
  return element;
}

function row(...parts: (Node | string)[]): HTMLDivElement {
  const element = document.createElement("div");
  element.className = "item";
  element.append(...parts);
  return element;
}

const ids = (list: Element) =>
  [...list.children].map((child) => (child as HTMLElement).dataset.id!);

export function actionsSection(list: HTMLElement, settings: Settings, save: () => void) {
  /** Reads the order of every action back from the page. */
  const saveActionOrder = () => {
    settings.actions.order = [...list.querySelectorAll<HTMLElement>("li[data-action]")].map(
      (entry) => entry.dataset.id!,
    );
    save();
  };

  /** A switch for one action, with its name. */
  const toggle = (action: Action) => {
    const label = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = !settings.actions.disabled.includes(action.id);
    box.addEventListener("change", () => {
      const others = settings.actions.disabled.filter((id) => id !== action.id);
      settings.actions.disabled = box.checked ? others : [...others, action.id];
      save();
    });
    const name = document.createElement("span");
    name.textContent = action.label;
    label.append(box, icon(action.icon), name);
    const extra = note(action, settings);
    if (extra) {
      const hint = document.createElement("small");
      hint.dataset.for = action.id;
      hint.textContent = extra;
      label.append(hint);
    }
    return label;
  };

  const draw = () => {
    const all = actionList(settings).filter((action) => !OWN_SHORTCUT.test(action.id));
    const arranged = inOrder(all, settings.actions.order, (action) => action.id);
    const entries = buildMenu<Action, ActionGroup>(arranged, groups, settings.actions.menuOrder);
    list.replaceChildren(
      ...entries.map((entry) => {
        const item = document.createElement("li");
        item.dataset.id = entryId(entry);
        if (entry.kind === "action") {
          item.dataset.action = "";
          item.append(row(handleButton(entry.action.label), toggle(entry.action)));
          return item;
        }
        const title = document.createElement("strong");
        title.textContent = entry.group.label;
        const members = document.createElement("ul");
        members.setAttribute("aria-label", `${entry.group.label} actions`);
        members.append(
          ...entry.actions.map((action) => {
            const member = document.createElement("li");
            member.dataset.id = action.id;
            member.dataset.action = "";
            member.append(row(handleButton(action.label), toggle(action)));
            return member;
          }),
        );
        sortable(members, saveActionOrder);
        item.append(row(handleButton(`the ${entry.group.label} group`), title), members);
        return item;
      }),
    );
  };

  sortable(list, () => {
    settings.actions.menuOrder = ids(list);
    save();
  });
  draw();
  return {
    /** For notes that depend on other settings. */
    refresh() {
      for (const hint of list.querySelectorAll<HTMLElement>("small[data-for]")) {
        hint.hidden = settings.clipboardHistory.enabled;
      }
    },
  };
}
