/** Clipboard history: the last things copied, newest first. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { watchForErrors } from "../problems";

watchForErrors("clipboard");

type Row =
  | { kind: "text"; id: number; preview: string }
  | { kind: "image"; id: number; width: number; height: number };

const close = () => void invoke("panel_close", { restore: true });

const list = document.querySelector<HTMLUListElement>("#list")!;
const empty = document.querySelector<HTMLParagraphElement>("#empty")!;
const problem = document.querySelector<HTMLParagraphElement>("#problem")!;
const clear = document.querySelector<HTMLButtonElement>("#clear")!;

const buttons = () => [...list.querySelectorAll("button")];

async function copy(id: number) {
  try {
    await invoke("clipboard_copy", { id });
    // Back to the app that was being used, ready to paste.
    close();
  } catch (error) {
    problem.textContent = `Could not copy: ${String(error)}`;
    problem.hidden = false;
  }
}

async function thumbnail(id: number, image: HTMLImageElement) {
  const bytes = await invoke<ArrayBuffer>("clipboard_thumbnail", { id });
  const url = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
  image.addEventListener("load", () => URL.revokeObjectURL(url), { once: true });
  image.src = url;
}

function build(row: Row): HTMLLIElement {
  const button = document.createElement("button");
  button.type = "button";
  button.dataset.id = String(row.id);
  // What was copied can be anything, so it is only ever set as text.
  const label = document.createElement("span");
  if (row.kind === "text") {
    label.textContent = row.preview;
    button.title = row.preview;
  } else {
    label.textContent = `${row.width} × ${row.height}`;
    button.className = "picture";
    button.setAttribute("aria-label", `Picture, ${label.textContent}`);
    const image = document.createElement("img");
    image.alt = "";
    // A picture that has since left the history just stays blank.
    thumbnail(row.id, image).catch(() => {});
    button.append(image);
  }
  button.append(label);
  button.addEventListener("click", () => void copy(row.id));
  const item = document.createElement("li");
  item.append(button);
  return item;
}

/** Only the answer to the latest request is shown. */
let latest = 0;

async function show() {
  const request = ++latest;
  const rows = await invoke<Row[]>("clipboard_items");
  if (request !== latest) return;
  const focused = (document.activeElement as HTMLElement | null)?.dataset.id;
  list.replaceChildren(...rows.map(build));
  empty.hidden = rows.length > 0;
  clear.disabled = rows.length === 0;
  buttons()
    .find((button) => button.dataset.id === focused)
    ?.focus();
}

async function main() {
  document.querySelector("#close")!.addEventListener("click", close);
  clear.addEventListener("click", () => void invoke("clipboard_clear"));
  window.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") return close();
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const rows = buttons();
    if (!step || rows.length === 0) return;
    const at = rows.indexOf(document.activeElement as HTMLButtonElement);
    const next = at < 0 ? (step > 0 ? 0 : rows.length - 1) : at + step;
    rows[(next + rows.length) % rows.length].focus();
    event.preventDefault();
  });

  await listen("clipboard-changed", () => void show());
  await show();
  await invoke("popup_ready");
  buttons()[0]?.focus();
}

main();
