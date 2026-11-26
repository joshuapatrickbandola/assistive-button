/** Says how a capture went, with ways to get to the file. */
import { invoke } from "@tauri-apps/api/core";

const LIFETIME_MS = 6000;

interface Toast {
  title: string;
  detail: string;
  hasFile: boolean;
}

async function main() {
  const element = (id: string) => document.querySelector<HTMLElement>(`#${id}`)!;
  const toast = await invoke<Toast>("toast_content");
  element("title").textContent = toast.title;
  element("detail").textContent = toast.detail;
  element("detail").title = toast.detail;
  element("actions").hidden = !toast.hasFile;

  const close = () => void invoke("toast_close");
  element("close").addEventListener("click", close);
  element("open").addEventListener("click", () => void invoke("toast_action", { reveal: false }));
  element("reveal").addEventListener("click", () => void invoke("toast_action", { reveal: true }));

  // Stays while the pointer is on it.
  let timer = window.setTimeout(close, LIFETIME_MS);
  document.documentElement.addEventListener("mouseenter", () => window.clearTimeout(timer));
  document.documentElement.addEventListener("mouseleave", () => {
    timer = window.setTimeout(close, LIFETIME_MS);
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  await invoke("popup_ready");
}

main();
