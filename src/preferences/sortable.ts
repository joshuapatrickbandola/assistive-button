/**
 * Reordering a list by dragging an item's handle, or with the arrow keys while
 * the handle has focus. Plain pointer events: the page's own drag and drop does
 * not work in this kind of window on Windows.
 */
import { slotFor } from "../actions/arrange";

/** How close to the window's end a drag starts to scroll, and how fast. */
const SCROLL_ZONE = 40;
const SCROLL_STEP = 12;

export function handleButton(name: string): HTMLButtonElement {
  const handle = document.createElement("button");
  handle.type = "button";
  handle.className = "handle";
  handle.setAttribute("aria-label", `Move ${name}. Press the up or down arrow key.`);
  handle.title = "Drag to reorder, or press Up or Down";
  handle.textContent = "⠿";
  return handle;
}

/** The entry of `list` itself that a handle belongs to, not of a list inside it. */
function entryOf(list: HTMLElement, target: EventTarget | null): HTMLElement | null {
  const handle = (target as HTMLElement | null)?.closest?.(".handle");
  const entry = handle?.closest("li");
  return entry && entry.parentElement === list ? entry : null;
}

const indexOf = (entry: Element) => [...entry.parentElement!.children].indexOf(entry);

/**
 * `reordered` is told where an entry came from and went to, after the page has
 * already moved it.
 */
export function sortable(list: HTMLElement, reordered: (from: number, to: number) => void) {
  list.addEventListener("keydown", (event) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    const entry = entryOf(list, event.target);
    if (!step || !entry) return;
    event.preventDefault();
    const others = [...list.children].filter((child) => child !== entry);
    const to = indexOf(entry) + step;
    if (to < 0 || to > others.length) return;
    const from = indexOf(entry);
    list.insertBefore(entry, others[to] ?? null);
    // Moving an element takes the focus from it.
    (event.target as HTMLElement).focus();
    reordered(from, to);
  });

  list.addEventListener("pointerdown", (event) => {
    const entry = entryOf(list, event.target);
    if (!entry || event.button !== 0) return;
    event.preventDefault();
    (event.target as HTMLElement).focus();
    const from = indexOf(entry);
    entry.classList.add("dragging");

    const place = (index: number) => {
      const others = [...list.children].filter((child) => child !== entry);
      list.insertBefore(entry, others[index] ?? null);
    };
    const move = ({ clientY }: PointerEvent) => {
      if (clientY < SCROLL_ZONE) window.scrollBy(0, -SCROLL_STEP);
      else if (clientY > window.innerHeight - SCROLL_ZONE) window.scrollBy(0, SCROLL_STEP);
      const middles = [...list.children]
        .filter((child) => child !== entry)
        .map((child) => {
          const box = child.getBoundingClientRect();
          return box.top + box.height / 2;
        });
      const to = slotFor(middles, clientY);
      if (to !== indexOf(entry)) place(to);
    };
    const finish = (keep: boolean) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", escape, true);
      entry.classList.remove("dragging");
      if (!keep) place(from);
      else if (indexOf(entry) !== from) reordered(from, indexOf(entry));
    };
    const drop = () => finish(true);
    const cancel = () => finish(false);
    const escape = (key: KeyboardEvent) => {
      if (key.key !== "Escape") return;
      key.preventDefault();
      finish(false);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", escape, true);
  });
}
