/** Pointer handling for the floating button. The window itself is moved by the backend. */
import { invoke } from "@tauri-apps/api/core";

export interface ButtonOptions {
  /** Delay before the idle button tucks into its edge, or null to never tuck. */
  autoTuckDelayMs: number | null;
  onClick: () => void;
}

export function setupButton(element: HTMLElement, options: ButtonOptions) {
  let pressed = false;
  let moveQueued = false;
  // Backend calls are chained so a late move can never run after the release.
  let chain: Promise<unknown> = Promise.resolve();
  const enqueue = (task: () => Promise<unknown>) => {
    chain = chain.then(task).catch((error) => console.error(error));
  };

  // A one-shot timer: nothing runs while the button is simply sitting there.
  let tuckTimer: number | undefined;
  const cancelTuck = () => window.clearTimeout(tuckTimer);
  const scheduleTuck = () => {
    cancelTuck();
    if (options.autoTuckDelayMs === null) return;
    // The backend refuses if the cursor is still over the button.
    tuckTimer = window.setTimeout(
      () => enqueue(() => invoke("set_tucked", { tucked: true })),
      options.autoTuckDelayMs,
    );
  };
  element.addEventListener("mouseenter", () => {
    cancelTuck();
    enqueue(() => invoke("set_tucked", { tucked: false }));
  });
  element.addEventListener("mouseleave", () => {
    if (!pressed) scheduleTuck();
  });

  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    pressed = true;
    cancelTuck();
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
      if (clicked && !cancelled) options.onClick();
      scheduleTuck();
    });
  };
  element.addEventListener("pointerup", () => release(false));
  element.addEventListener("pointercancel", () => release(true));
  element.addEventListener("lostpointercapture", () => release(true));

  return { scheduleTuck };
}
