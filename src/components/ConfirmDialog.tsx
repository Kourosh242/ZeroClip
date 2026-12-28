import { useEffect } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { Flame, Trash2, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useClipStore } from "../store/useClipStore";
import { errorMessage } from "../utils/errors";

/** Confirmation for the destructive actions (no native window.confirm). */
export function ConfirmDialog() {
  const { t } = useTranslation();
  const kind = useClipStore((s) => s.confirmDialog);
  const excerpt = useClipStore((s) => s.pendingPaste?.excerpt);
  const setConfirmDialog = useClipStore((s) => s.setConfirmDialog);
  const panicWipe = useClipStore((s) => s.panicWipe);
  const clearUnpinned = useClipStore((s) => s.clearUnpinned);
  const confirmDeletePinned = useClipStore((s) => s.confirmDeletePinned);
  const confirmPaste = useClipStore((s) => s.confirmPaste);
  const showToast = useClipStore((s) => s.showToast);

  // Give the keyboard back to the search box when the dialog closes.
  useEffect(() => {
    if (!kind) return;
    return () => document.getElementById("zeroclip-search-input")?.focus();
  }, [kind]);

  if (!kind) return null;
  const isPanic = kind === "panic";
  const Icon = isPanic ? Flame : kind === "dangerous" ? TriangleAlert : Trash2;
  const copy = {
    panic: { title: "panicWipe", text: "panicConfirm", done: "toast.wiped", run: panicWipe },
    clear: { title: "clearHistory", text: "clearConfirm", done: "toast.cleared", run: clearUnpinned },
    pinned: {
      title: "deletePinned",
      text: "deletePinnedConfirm",
      done: "toast.deleted",
      run: confirmDeletePinned,
    },
    dangerous: {
      title: "dangerousTitle",
      text: "dangerousConfirm",
      done: null,
      run: confirmPaste,
    },
  }[kind];
  const title = t(copy.title);

  const confirm = async () => {
    // Start first: closing the dialog forgets which pinned item was meant.
    const running = copy.run();
    setConfirmDialog(null);
    try {
      await running;
      if (copy.done) showToast(t(copy.done));
    } catch (err) {
      // Never claim something was deleted when the backend failed.
      showToast(`${t("toast.error")} ${errorMessage(err)}`);
    }
  };

  // Keep Tab inside the dialog.
  const trapTab = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "Tab") return;
    e.preventDefault();
    const buttons = Array.from(e.currentTarget.querySelectorAll("button"));
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    buttons[(i + 1) % buttons.length]?.focus();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 dark:bg-black/60 backdrop-blur-sm p-4"
      onClick={() => setConfirmDialog(null)}
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={title}
        className="w-full max-w-sm rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-4 shadow-2xl text-zinc-900 dark:text-zinc-100"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={trapTab}
      >
        <div className="flex items-center gap-2 text-rose-500 font-semibold text-sm mb-2">
          <Icon className="h-4 w-4" />
          <span>{title}</span>
        </div>
        <p className="text-xs text-zinc-600 dark:text-zinc-400 leading-relaxed mb-4">
          {t(copy.text)}
        </p>
        {kind === "dangerous" && excerpt && (
          <pre
            dir="ltr"
            className="-mt-2 mb-4 max-h-40 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-zinc-100 dark:bg-zinc-900 p-2 text-left font-mono text-[11px] leading-relaxed select-text"
          >
            {excerpt}
          </pre>
        )}
        <div className="flex justify-end gap-2">
          {/* Cancel has the focus, so a stray Enter never deletes anything. */}
          <button
            autoFocus
            onClick={() => setConfirmDialog(null)}
            className="rounded-lg px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500"
          >
            {t("cancel")}
          </button>
          <button
            onClick={confirm}
            className="rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-600 focus:outline-none focus-visible:ring-2 focus-visible:ring-rose-300"
          >
            {kind === "dangerous" ? t("dangerousProceed") : title}
          </button>
        </div>
      </div>
    </div>
  );
}
