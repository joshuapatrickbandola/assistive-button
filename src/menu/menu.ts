/** The radial menu: icon buttons around the button, usable by mouse or keyboard. */
import { availableActions } from "../actions";
import type { Action } from "../actions/types";
import { type EdgeName, ITEM_RADIUS, type Point, radialLayout } from "./layout";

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
}

const FADE_MS = 120;
/** The window clips to the reported areas; this spares each item's smoothed rim. */
const RIM = 1;
/** Space between an item and its tooltip. */
const TOOLTIP_GAP = 6;

interface Item {
  action: Action;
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
}

export class ActionMenu {
  private current: Open | null = null;
  /** Bumped by every open and close, so a slow availability check can be dropped. */
  private generation = 0;

  constructor(
    private container: HTMLElement,
    private host: MenuHost,
  ) {
    window.addEventListener("keydown", (event) => this.onKey(event));
  }

  async open(request: MenuRequest) {
    this.remove();
    const generation = ++this.generation;
    const actions = await availableActions();
    if (generation !== this.generation) return;
    if (actions.length === 0) {
      this.host.dismiss();
      return;
    }

    const [left, top, right, bottom] = request.bounds;
    const points = radialLayout(actions.length, request.edge, { left, top, right, bottom });

    const root = document.createElement("div");
    root.className = "menu";
    root.setAttribute("role", "menu");
    root.setAttribute("aria-label", "Quick actions");
    root.tabIndex = -1;

    const items = actions.map((action, index): Item => {
      const at = points[index];
      const element = document.createElement("button");
      element.type = "button";
      element.className = "menu-item";
      element.setAttribute("role", "menuitem");
      element.setAttribute("aria-label", action.label);
      element.tabIndex = -1;
      // Icons come from the app's own action modules, never from outside input.
      element.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${action.icon}</svg>`;
      this.position(element, request, at.x - ITEM_RADIUS, at.y - ITEM_RADIUS);
      element.addEventListener("pointerenter", () => this.highlight(index));
      element.addEventListener("pointerleave", () => {
        if (this.current?.active === index) this.highlight(-1);
      });
      element.addEventListener("click", () => this.choose(index));
      root.append(element);
      return { action, at, element };
    });

    const tooltip = document.createElement("div");
    tooltip.className = "menu-tooltip";
    tooltip.hidden = true;
    root.append(tooltip);
    this.container.append(root);
    this.current = { root, tooltip, items, active: -1, request };

    root.focus();
    if (request.keyboard) this.highlight(0);
    else this.reportShapes();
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
      open.tooltip.textContent = item.action.label;
      this.placeTooltip(open, item.at);
    }
    this.reportShapes();
  }

  /** Beyond the item, away from the button, and kept on screen and in the window. */
  private placeTooltip(open: Open, at: Point) {
    const { request, tooltip } = open;
    const width = tooltip.offsetWidth;
    const height = tooltip.offsetHeight;
    const length = Math.hypot(at.x, at.y) || 1;
    const direction = { x: at.x / length, y: at.y / length };
    // Far enough along this direction that the box clears the round item.
    const clearance =
      ITEM_RADIUS +
      TOOLTIP_GAP +
      Math.abs(direction.x) * (width / 2) +
      Math.abs(direction.y) * (height / 2);

    const [left, top, right, bottom] = request.bounds;
    const half = window.innerWidth / 2;
    const clamp = (value: number, low: number, high: number) =>
      Math.min(Math.max(value, low), high);
    const x = clamp(
      at.x + direction.x * clearance - width / 2,
      Math.max(left, -half - request.dx),
      Math.min(right, half - request.dx) - width,
    );
    const y = clamp(
      at.y + direction.y * clearance - height / 2,
      Math.max(top, -half - request.dy),
      Math.min(bottom, half - request.dy) - height,
    );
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

  private choose(index: number) {
    const item = this.current?.items[index];
    if (!item) return;
    this.host.dismiss();
    this.host.run(item.action);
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
        if (!event.repeat) this.choose(open.active);
        break;
      case "Escape":
        this.host.dismiss();
        break;
      default:
        return;
    }
    // Stops the browser also moving focus or clicking the focused button.
    event.preventDefault();
  }
}
