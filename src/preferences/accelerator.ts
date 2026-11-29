/**
 * Turns a key press into a shortcut such as `Ctrl+Alt+B`. No DOM, so testable.
 */

export interface KeyPress {
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  /** The physical key, such as `KeyB`. */
  code: string;
}

export type Pressed =
  | { kind: "shortcut"; value: string }
  /** Only modifiers so far. */
  | { kind: "incomplete" }
  /** A key that would be taken over from typing. */
  | { kind: "needs-modifier" }
  | { kind: "unsupported" };

const MODIFIERS = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;
const FUNCTION_KEY = /^F([1-9]|1\d|2[0-4])$/;
/** Keys that keep their own name. */
const NAMED = new Set([
  ...["Space", "Enter", "Tab", "Backspace", "Delete", "Insert", "Home", "End"],
  ...["PageUp", "PageDown", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"],
  ...["Minus", "Equal", "Comma", "Period", "Slash", "Backslash", "Semicolon", "Quote"],
  ...["BracketLeft", "BracketRight", "Backquote"],
]);

function keyName(code: string): string | null {
  const letterOrDigit = /^(?:Key([A-Z])|Digit(\d))$/.exec(code);
  if (letterOrDigit) return letterOrDigit[1] ?? letterOrDigit[2];
  return FUNCTION_KEY.test(code) || /^Numpad\d$/.test(code) || NAMED.has(code) ? code : null;
}

export function pressed(press: KeyPress): Pressed {
  if (MODIFIERS.test(press.code)) return { kind: "incomplete" };
  const key = keyName(press.code);
  if (!key) return { kind: "unsupported" };
  // Shift alone only changes what is typed; function keys type nothing.
  if (!press.ctrlKey && !press.altKey && !press.metaKey && !FUNCTION_KEY.test(key)) {
    return { kind: "needs-modifier" };
  }
  const parts = [
    press.ctrlKey && "Ctrl",
    press.altKey && "Alt",
    press.shiftKey && "Shift",
    press.metaKey && "Super",
    key,
  ];
  return { kind: "shortcut", value: parts.filter(Boolean).join("+") };
}
