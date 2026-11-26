/** Pointer handling for the floating button. The window itself is moved by the backend. */
import { invoke } from "@tauri-apps/api/core";

export function setupButton(element: HTMLElement, onClick: () => void) {
  let pressed = false;
  let moveQueued = false;
  // Backend calls are chained so a late move can never run after the release.
  let chain: Promise<unknown> = Promise.resolve();
  const enqueue = (task: () => Promise<unknown>) => {
    chain = chain.then(task).catch((error) => console.error(error));
  };

  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    pressed = true;
    element.setPointerCapture(event.pointerId);
    const grab = { grabX: event.clientX, grabY: event.clientY };
    enqueue(() => invoke("drag_start", grab));
  });

  element.addEventListener("pointermove", () => {
    // At most one move waits at a time, however fast pointer events arrive.
    if (!pressed || moveQueued) return;
    moveQueued = true;
    enqueue(async () => {
      moveQueued = false;
      if (await invoke<boolean>("drag_move")) element.classList.add("dragging");
    });
  });

  const release = (cancelled: boolean) => {
    if (!pressed) return;
    pressed = false;
    enqueue(async () => {
      const clicked = await invoke<boolean>("drag_end");
      element.classList.remove("dragging");
      if (clicked && !cancelled) onClick();
    });
  };
  element.addEventListener("pointerup", () => release(false));
  element.addEventListener("pointercancel", () => release(true));
  element.addEventListener("lostpointercapture", () => release(true));
}
