/** The Launch list: folders, apps, files and links. */
import { invoke } from "@tauri-apps/api/core";
import { availableActions } from "../actions";
import type { Action } from "../actions/types";
import { describeError, logProblem, watchForErrors } from "../problems";

watchForErrors("launch");

const close = (restore: boolean) => void invoke("panel_close", { restore });

async function open(action: Action, button: HTMLButtonElement) {
  try {
    await action.run();
    // What was opened takes the keyboard, so it is not handed back.
    close(false);
  } catch (error) {
    // Shown on its row, so no notice is needed.
    logProblem(`${action.label} could not be opened: ${describeError(error)}`);
    const reason = `Could not open ${action.label}: ${String(error)}`;
    button.classList.add("failed");
    button.title = reason;
    button.querySelector("span")!.textContent = reason;
    button.scrollIntoView({ block: "nearest" });
  }
}

async function main() {
  const list = document.querySelector<HTMLUListElement>("#list")!;
  const actions = (await availableActions()).filter((action) => action.group === "launch");
  const rows = actions.map((action) => {
    const button = document.createElement("button");
    button.type = "button";
    // Icons come from the app's own modules; names are only ever set as text.
    button.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true">${action.icon}</svg><span></span>`;
    button.querySelector("span")!.textContent = action.label;
    button.title = action.label;
    button.addEventListener("click", () => void open(action, button));
    const item = document.createElement("li");
    item.append(button);
    list.append(item);
    return button;
  });

  document.querySelector("#close")!.addEventListener("click", () => close(true));
  window.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape") return close(true);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || rows.length === 0) return;
    const at = rows.indexOf(document.activeElement as HTMLButtonElement);
    const next = at < 0 ? (step > 0 ? 0 : rows.length - 1) : at + step;
    rows[(next + rows.length) % rows.length].focus();
    event.preventDefault();
  });

  await invoke("popup_ready");
  rows[0]?.focus();
}

main();
