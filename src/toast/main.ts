/** Says how a capture went, with ways to get to the file. */
import { invoke } from "@tauri-apps/api/core";
import { reportProblem, watchForErrors } from "../problems";

watchForErrors("toast");

interface Toast {
  title: string;
  detail: string;
  hasFile: boolean;
  seconds: number;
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
  const act = (reveal: boolean) =>
    void invoke("toast_action", { reveal }).catch((error) =>
      reportProblem(reveal ? "Show in folder" : "Open", error),
    );
  element("open").addEventListener("click", () => act(false));
  element("reveal").addEventListener("click", () => act(true));

  // Stays while the pointer is on it.
  let timer = window.setTimeout(close, toast.seconds * 1000);
  document.documentElement.addEventListener("mouseenter", () => window.clearTimeout(timer));
  document.documentElement.addEventListener("mouseleave", () => {
    timer = window.setTimeout(close, toast.seconds * 1000);
  });
  window.addEventListener("contextmenu", (event) => event.preventDefault());

  await invoke("popup_ready");
}

main();
