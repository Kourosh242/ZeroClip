/**
 * Keeps WebView2 from behaving like a browser inside a native app.
 * Rust disables the same features at the WebView2 level; this is the second layer.
 * Shortcuts are matched on the PHYSICAL key (`e.code`), so they behave identically
 * with a Persian keyboard layout (where Ctrl+P produces `e.key === "ح"`).
 */

export type BrowserShortcut = "pin" | "find" | "edit" | "block" | null;

const CTRL_BLOCKED = new Set([
  "KeyS", "KeyU", "KeyG", "KeyR", "KeyO", "KeyJ", "KeyN", "KeyT", "KeyD", "KeyH",
  "Equal", "Minus", "Digit0", "NumpadAdd", "NumpadSubtract", "Numpad0",
]);
const FUNCTION_BLOCKED = new Set(["F1", "F3", "F5", "F7", "F11", "F12"]);
const CTRL_SHIFT_BLOCKED = new Set(["KeyI", "KeyJ", "KeyC", "KeyP", "KeyR", "KeyN"]);
const ALT_BLOCKED = new Set(["ArrowLeft", "ArrowRight", "Home"]);

export function classifyBrowserShortcut(e: KeyboardEvent): BrowserShortcut {
  const mod = e.ctrlKey || e.metaKey;

  if (mod && !e.altKey && !e.shiftKey && e.code === "KeyP") return "pin";
  if (mod && !e.altKey && !e.shiftKey && e.code === "KeyF") return "find";
  if (mod && !e.altKey && !e.shiftKey && e.code === "KeyE") return "edit";

  if (mod && e.shiftKey && CTRL_SHIFT_BLOCKED.has(e.code)) return "block";
  if (mod && !e.shiftKey && CTRL_BLOCKED.has(e.code)) return "block";
  if (FUNCTION_BLOCKED.has(e.code)) return "block";
  if (e.altKey && !mod && ALT_BLOCKED.has(e.code)) return "block";
  return null;
}

export function installBrowserLockdown(): void {
  const prevent = (e: Event) => e.preventDefault();
  // No native browser context menu ("Save as...", "Print...", "Inspect").
  window.addEventListener("contextmenu", prevent, { capture: true });
  // Dropping or dragging files/images must never navigate the WebView.
  window.addEventListener("dragover", prevent, { capture: true });
  window.addEventListener("drop", prevent, { capture: true });
  window.addEventListener("dragstart", prevent, { capture: true });
  // Ctrl + mouse wheel zoom.
  window.addEventListener(
    "wheel",
    (e: WheelEvent) => {
      if (e.ctrlKey) e.preventDefault();
    },
    { capture: true, passive: false }
  );
}

const MODIFIER_ONLY = new Set([
  "ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight",
]);

/** Builds a `tauri-plugin-global-shortcut` string (e.g. "Ctrl+Shift+V") from a key event, or null. */
export function shortcutFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_ONLY.has(e.code)) return null;
  let key: string | null = null;
  if (/^Key[A-Z]$/.test(e.code)) key = e.code.slice(3);
  else if (/^Digit[0-9]$/.test(e.code)) key = e.code.slice(5);
  else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) key = e.code;
  else if (e.code === "Space") key = "Space";
  if (!key) return null;

  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  // Never take over typing or editing keys system-wide (Shift+V, Ctrl+V, Alt+F4).
  // Mirrors `rules::is_safe_shortcut`, which is what the backend enforces.
  const altF4 = key === "F4" && parts.join("+") === "Alt";
  const safe =
    e.altKey || e.metaKey
      ? !altF4
      : e.ctrlKey && (e.shiftKey || /^F\d+$/.test(key) || key === "Space");
  if (!safe) return null;
  parts.push(key);
  return parts.join("+");
}
