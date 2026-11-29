/**
 * The menu: icon buttons around the button, or in a grid beside it, usable by
 * mouse or keyboard. Choosing a group shows its actions in place of the first set.
 */
import { availableActions } from "../actions";
import { type ActionGroup, groups } from "../actions/groups";
import type { Action } from "../actions/types";
import {
  type EdgeName,
  gridLabel,
  gridLayout,
  gridPanel,
  gridStep,
  ITEM_RADIUS,
  labelPosition,
  type Point,
  radialLayout,
} from "./layout";
import { buildMenu, type MenuEntry } from "./tree";

/** Mirrors the `menu-open` scene in `controller.rs`. */
export interface MenuRequest {
  edge: EdgeName;
  dx: number;
  dy: number;
  bounds: [left: number, top: number, right: number, bottom: number];
  keyboard: boolean;
}

/** A clickable area, in pixels from the window's centre. */
export interface MenuShape {
  x: number;
  y: number;
  width: number;
  height: number;
  round: boolean;
}

export interface MenuHost {
  /** Reports which areas should take clicks. */
  setShapes(shapes: MenuShape[]): void;
  /** Asks for the menu to close and the keyboard to go back. */
  dismiss(): void;
  run(action: Action): void;
  /** Shows a group whose actions need names, in a panel. */
  openList(group: ActionGroup): void;
}

const FADE_MS = 120;
/** The window clips to the reported areas; this spares each item's smoothed rim. */
const RIM = 1;
const BACK_ICON = '<path d="M19 12H5M11 6l-6 6 6 6"/>';

/** An action, and whether it is switched on if it is a switch. */
type Ready = Action & { active?: boolean };
type Entry = MenuEntry<Ready, ActionGroup>;

/** One button in a ring. */
interface Choice {
  label: string;
  icon: string;
  /** Set for switches only. */
  pressed?: boolean;
  choose(): void;
}

export interface MenuStyle {
  layout: "radial" | "grid";
  /** The button's radius, which the menu keeps clear of. */
  buttonRadius: number;
  /** The order of the first ring; see `actions.menuOrder` in the settings. */
  order: string[];
}

interface Item {
  choice: Choice;
  at: Point;
  element: HTMLButtonElement;
}

interface Open {
  root: HTMLDivElement;
  tooltip: HTMLDivElement;
  items: Item[];
  /** Index of the highlighted item, or -1. */
  active: number;
  request: MenuRequest;
  entries: Entry[];
  /** The group whose ring is showing, or `null` for the first ring. */
  group: string | null;
  /** The backing of a grid. */
  panel: { element: HTMLDivElement; box: ReturnType<typeof gridPanel> } | null;
}

export class ActionMenu {
  private current: Open | null = null;
  private style: MenuStyle = { layout: "radial", buttonRadius: 24, order: [] };
  /** Bumped by every open and close, so a slow availability check can be dropped. */
  private generation = 0;

  constructor(
    private container: HTMLElement,
    private host: MenuHost,
  ) {
    window.addEventListener("keydown", (event) => this.onKey(event));
  }

  /** Applies from the next time the menu is shown. */
  setStyle(style: MenuStyle) {
    this.style = style;
  }

  async open(request: MenuRequest) {
    this.remove();
    const generation = ++this.generation;
    const actions: Ready[] = await Promise.all(
      (await availableActions()).map(async (action) => ({
        ...action,
        active: await action.isActive?.().catch(() => false),
      })),
    );
    if (generation !== this.generation) return;
    const entries = buildMenu<Ready, ActionGroup>(actions, groups, this.style.order);
    if (entries.length === 0) {
      this.host.dismiss();
      return;
    }

    const root = document.createElement("div");
    root.className = "menu";
    root.setAttribute("role", "menu");
    root.tabIndex = -1;
    const tooltip = document.createElement("div");
    tooltip.className = "menu-tooltip";
    tooltip.hidden = true;
    this.container.append(root);
    const state = { root, tooltip, items: [], active: -1, request, entries };
    this.current = { ...state, group: null, panel: null };
    this.showRing(null, request.keyboard ? 0 : -1);
  }

  private choiceFor(action: Ready): Choice {
    const state = action.active === undefined ? "" : action.active ? ": on" : ": off";
    return {
      label: action.label + state,
      icon: action.icon,
      pressed: action.active,
      choose: () => {
        this.host.dismiss();
        this.host.run(action);
      },
    };
  }

  /** The buttons of a group's ring, or of the first ring for `null`. */
  private choices(open: Open, groupId: string | null, byKeyboard: boolean): Choice[] {
    if (groupId === null) {
      return open.entries.map((entry): Choice => {
        if (entry.kind === "action") return this.choiceFor(entry.action);
        const { group } = entry;
        return {
          label: group.label,
          icon: group.icon,
          choose: () => {
            if (group.style === "list") {
              this.host.dismiss();
              this.host.openList(group);
            } else {
              this.showRing(group.id, byKeyboard ? 0 : -1);
            }
          },
        };
      });
    }
    const entry = open.entries.find((e) => e.kind === "group" && e.group.id === groupId);
    const actions = entry?.kind === "group" ? entry.actions : [];
    return [
      ...actions.map((action) => this.choiceFor(action)),
      { label: "Back", icon: BACK_ICON, choose: () => this.back(byKeyboard) },
    ];
  }

  /** Returns to the first ring, with the group just left selected. */
  private back(byKeyboard: boolean) {
    const open = this.current;
    if (!open?.group) return;
    const index = open.entries.findIndex((e) => e.kind === "group" && e.group.id === open.group);
    this.showRing(null, byKeyboard ? index : -1);
  }

  /** Replaces the ring on screen, highlighting item `active` (-1 for none). */
  private showRing(groupId: string | null, active: number) {
    const open = this.current;
    if (!open) return;
    const { root, tooltip, request } = open;
    open.group = groupId;
    const title = groups.find((group) => group.id === groupId)?.label ?? "Quick actions";
    root.setAttribute("aria-label", title);

    // How the menu is being used decides what the next ring pre-selects.
    const choices = this.choices(open, groupId, active >= 0);
    const [left, top, right, bottom] = request.bounds;
    const bounds = { left, top, right, bottom };
    const grid = this.style.layout === "grid";
    const points = grid
      ? gridLayout(choices.length, request.edge, bounds, this.style.buttonRadius)
      : radialLayout(choices.length, request.edge, bounds);
    root.classList.toggle("menu-grid", grid);
    open.items = choices.map((choice, index): Item => {
      const at = points[index];
      const element = document.createElement("button");
      element.type = "button";
      element.className = "menu-item";
      element.setAttribute("role", choice.pressed === undefined ? "menuitem" : "menuitemcheckbox");
      if (choice.pressed !== undefined) {
        element.setAttribute("aria-checked", String(choice.pressed));
      }
      element.setAttribute("aria-label", choice.label);
      element.tabIndex = -1;
      // Icons come from the app's own modules, never from outside input.
      element.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${choice.icon}</svg>`;
      this.position(element, request, at.x - ITEM_RADIUS, at.y - ITEM_RADIUS);
      element.addEventListener("pointerenter", () => this.highlight(index));
      element.addEventListener("pointerleave", () => {
        if (this.current?.active === index) this.highlight(-1);
      });
      element.addEventListener("click", (event) => {
        // A click from the keyboard reports no pointer position.
        const byKeyboard = event.detail === 0;
        this.choose(index, byKeyboard);
      });
      return { choice, at, element };
    });
    open.panel = grid ? this.panelFor(request, points) : null;
    root.replaceChildren(
      ...(open.panel ? [open.panel.element] : []),
      ...open.items.map((item) => item.element),
      tooltip,
    );
    tooltip.hidden = true;
    open.active = -1;
    root.focus();
    if (active >= 0) this.highlight(active);
    else this.reportShapes();
  }

  private panelFor(request: MenuRequest, points: Point[]): NonNullable<Open["panel"]> {
    const box = gridPanel(points);
    const element = document.createElement("div");
    element.className = "menu-panel";
    element.style.width = `${box.width}px`;
    element.style.height = `${box.height}px`;
    this.position(element, request, box.x, box.y);
    return { element, box };
  }

  /** Fades the menu out. The backend decides when this happens. */
  close() {
    this.generation++;
    const open = this.current;
    this.current = null;
    if (!open) return;
    open.root.classList.add("closing");
    window.setTimeout(() => open.root.remove(), FADE_MS);
  }

  private remove() {
    this.current = null;
    this.container.replaceChildren();
  }

  /** Places an element relative to the button, which sits off the window's centre. */
  private position(element: HTMLElement, request: MenuRequest, x: number, y: number) {
    element.style.left = `calc(50% + ${request.dx + x}px)`;
    element.style.top = `calc(50% + ${request.dy + y}px)`;
  }

  private highlight(index: number) {
    const open = this.current;
    if (!open) return;
    open.active = index;
    open.items.forEach((item, i) => item.element.classList.toggle("active", i === index));
    const item = open.items[index];
    open.tooltip.hidden = !item;
    if (item) {
      item.element.focus();
      open.tooltip.textContent = item.choice.label;
      this.placeTooltip(open, index);
    }
    this.reportShapes();
  }

  /** Kept on screen and in the window, and never over the item it names. */
  private placeTooltip(open: Open, index: number) {
    const { request, tooltip, items } = open;
    const size = { width: tooltip.offsetWidth, height: tooltip.offsetHeight };
    const [left, top, right, bottom] = request.bounds;
    const half = window.innerWidth / 2;
    const area = {
      left: Math.max(left, -half - request.dx),
      top: Math.max(top, -half - request.dy),
      right: Math.min(right, half - request.dx),
      bottom: Math.min(bottom, half - request.dy),
    };
    const places = items.map((item) => item.at);
    const { x, y } = open.panel
      ? gridLabel(places, size, area)
      : labelPosition(places, index, size, area, this.style.buttonRadius);
    this.position(tooltip, request, x, y);
    tooltip.dataset.x = String(x);
    tooltip.dataset.y = String(y);
  }

  private reportShapes() {
    const open = this.current;
    if (!open) return;
    const { dx, dy } = open.request;
    const shapes: MenuShape[] = open.items.map(({ at }) => ({
      x: dx + at.x - ITEM_RADIUS - RIM,
      y: dy + at.y - ITEM_RADIUS - RIM,
      width: 2 * (ITEM_RADIUS + RIM),
      height: 2 * (ITEM_RADIUS + RIM),
      round: true,
    }));
    if (open.panel) {
      // The whole panel takes clicks, so one between items does not fall through.
      const { x, y, width, height } = open.panel.box;
      shapes.push({ x: dx + x, y: dy + y, width, height, round: false });
    }
    if (!open.tooltip.hidden) {
      shapes.push({
        x: dx + Number(open.tooltip.dataset.x),
        y: dy + Number(open.tooltip.dataset.y),
        width: open.tooltip.offsetWidth,
        height: open.tooltip.offsetHeight,
        round: false,
      });
    }
    this.host.setShapes(shapes);
  }

  private choose(index: number, byKeyboard: boolean) {
    const open = this.current;
    const item = open?.items[index];
    if (!open || !item) return;
    // Rebuilt so that a ring opened by mouse or keyboard behaves to match.
    const choice = this.choices(open, open.group, byKeyboard)[index];
    choice.choose();
  }

  private onKey(event: KeyboardEvent) {
    const open = this.current;
    if (!open) return;
    const count = open.items.length;
    const step = (by: number) => {
      // With nothing selected, forwards starts at the first and back at the last.
      const from = open.active < 0 ? (by > 0 ? -1 : 0) : open.active;
      this.highlight((from + by + count) % count);
    };
    if (open.panel && /^Arrow(Left|Right|Up|Down)$/.test(event.key)) {
      this.highlight(gridStep(open.active, event.key as Parameters<typeof gridStep>[1], count));
      event.preventDefault();
      return;
    }
    switch (event.key) {
      case "ArrowRight":
      case "ArrowDown":
        step(1);
        break;
      case "ArrowLeft":
      case "ArrowUp":
        step(-1);
        break;
      case "Tab":
        step(event.shiftKey ? -1 : 1);
        break;
      case "Home":
        this.highlight(0);
        break;
      case "End":
        this.highlight(count - 1);
        break;
      case "Enter":
      case " ":
        if (!event.repeat) this.choose(open.active, true);
        break;
      case "Escape":
        // One level at a time.
        if (open.group) this.back(true);
        else this.host.dismiss();
        break;
      case "Backspace":
        if (!open.group) return;
        this.back(true);
        break;
      default:
        return;
    }
    // Stops the browser also moving focus or clicking the focused button.
    event.preventDefault();
  }
}
