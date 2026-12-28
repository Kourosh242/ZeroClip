import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { Pencil } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useClipStore } from "../store/useClipStore";
import { detectTextDirection } from "../utils/direction";

/** Edit a text before pasting it. The original item is never changed. */
export function EditDialog() {
  const editing = useClipStore((s) => s.editing);
  return editing ? <Editor key={editing.id} initial={editing.text} /> : null;
}

function Editor({ initial }: { initial: string }) {
  const { t } = useTranslation();
  const closeEditor = useClipStore((s) => s.closeEditor);
  const saveEdit = useClipStore((s) => s.saveEdit);
  const [text, setText] = useState(initial);
  const [busy, setBusy] = useState(false);
  const empty = !text.trim();
  const areaRef = useRef<HTMLTextAreaElement>(null);

  // Focused in an effect, not with autoFocus: the menu that opened the editor
  // hands focus to the search box while it unmounts, and effects run after that.
  // On close the keyboard goes back to the search box.
  useEffect(() => {
    areaRef.current?.focus();
    return () => document.getElementById("zeroclip-search-input")?.focus();
  }, []);

  const save = async (paste: boolean) => {
    if (empty || busy) return;
    setBusy(true);
    await saveEdit(text, paste);
    setBusy(false);
  };

  const onKeyDown = (e: ReactKeyboardEvent) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      void save(true);
    }
  };

  return (
    <div className="fixed inset-0 z-40 flex items-center justify-center bg-black/50 dark:bg-black/60 backdrop-blur-sm p-4">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("edit.title")}
        onKeyDown={onKeyDown}
        className="flex w-full max-w-lg flex-col gap-3 rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-4 shadow-2xl text-zinc-900 dark:text-zinc-100"
      >
        <div className="flex items-center gap-2 text-sm font-semibold text-emerald-500">
          <Pencil className="h-4 w-4" />
          <span>{t("edit.title")}</span>
        </div>
        <textarea
          ref={areaRef}
          value={text}
          onChange={(e) => setText(e.target.value)}
          dir={detectTextDirection(initial, "text")}
          spellCheck={false}
          className="h-56 w-full resize-none rounded-lg border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-900 p-2 text-xs leading-relaxed focus:border-emerald-500 focus:outline-none"
        />
        <div className="flex items-center justify-between gap-2">
          <span className="text-[10px] text-zinc-500">{t("edit.hint")}</span>
          <div className="flex gap-2">
            <button
              onClick={closeEditor}
              className="rounded-lg px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800"
            >
              {t("cancel")}
            </button>
            <button
              onClick={() => void save(false)}
              disabled={empty || busy}
              className="rounded-lg border border-zinc-300 dark:border-zinc-700 px-3 py-1.5 text-xs hover:bg-zinc-100 dark:hover:bg-zinc-800 disabled:opacity-40"
            >
              {t("edit.save")}
            </button>
            <button
              onClick={() => void save(true)}
              disabled={empty || busy}
              className="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-600 disabled:opacity-40"
            >
              {t("edit.paste")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
