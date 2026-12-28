import { useEffect, useState } from "react";
import { Undo2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useClipStore } from "../store/useClipStore";

/** "Deleted — Undo", with the seconds left before the item is gone for good. */
export function UndoBar() {
  const { t } = useTranslation();
  const trash = useClipStore((s) => s.trash);
  const undoDelete = useClipStore((s) => s.undoDelete);
  const fetchTrash = useClipStore((s) => s.fetchTrash);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (!trash) return;
    setNow(Date.now());
    const timer = window.setInterval(() => {
      const current = Date.now();
      setNow(current);
      // Ask again when the oldest deletion expires, so the count stays true.
      if (current >= trash.refreshAt) {
        window.clearInterval(timer);
        void fetchTrash();
      }
    }, 500);
    return () => window.clearInterval(timer);
  }, [trash, fetchTrash]);

  if (!trash) return null;
  const seconds = Math.max(0, Math.ceil((trash.deadline - now) / 1000));

  return (
    <div className="flex items-center justify-between gap-2 border-t border-zinc-200 dark:border-zinc-800/60 bg-zinc-100 dark:bg-zinc-900 px-4 py-1.5 text-xs">
      <span className="text-zinc-600 dark:text-zinc-300">
        {t("undo.deleted", { count: trash.count })} ({seconds})
      </span>
      <button
        onClick={() => void undoDelete()}
        className="flex items-center gap-1 rounded-lg px-2 py-0.5 font-semibold text-emerald-500 hover:bg-emerald-500/10"
      >
        <Undo2 className="h-3.5 w-3.5" />
        {t("undo.button")}
      </button>
    </div>
  );
}
