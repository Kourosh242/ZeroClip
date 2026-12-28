import React, { useEffect, useRef } from "react";
import { X, Wand2, Code2, CreditCard, Pencil, Type, ListFilter } from "lucide-react";
import { useTranslation } from "react-i18next";
import { BankInfo, ClipboardItem } from "../types";
import { useClipStore } from "../store/useClipStore";
import { errorMessage } from "../utils/errors";

interface Props {
  item: ClipboardItem;
  onClose: () => void;
}

export function QuickActionsMenu({ item, onClose }: Props) {
  const { t } = useTranslation();
  const pasteItem = useClipStore((s) => s.pasteItem);
  const transformItem = useClipStore((s) => s.transformItem);
  const showToast = useClipStore((s) => s.showToast);
  const openEditor = useClipStore((s) => s.openEditor);
  const canTransform = item.category !== "image" && item.category !== "files";

  let bankInfo: BankInfo | null = null;
  if (item.category === "bank_card" && item.metadata) {
    try {
      bankInfo = JSON.parse(item.metadata) as BankInfo;
    } catch {}
  }

  const listRef = useRef<HTMLDivElement>(null);
  const busy = useRef(false);

  // Focus moves into the menu (so typing cannot change the list behind it) and
  // goes back to the search box when the menu closes.
  useEffect(() => {
    listRef.current?.querySelector("button")?.focus();
    return () => document.getElementById("zeroclip-search-input")?.focus();
  }, []);

  const handleMenuKeys = (e: React.KeyboardEvent) => {
    const step =
      e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey)
        ? 1
        : e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey)
          ? -1
          : 0;
    if (!step) return;
    e.preventDefault();
    const buttons = Array.from(listRef.current?.querySelectorAll("button") ?? []);
    if (!buttons.length) return;
    const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = current < 0 ? 0 : (current + step + buttons.length) % buttons.length;
    buttons[next].focus();
  };

  const runTransform = async (e: React.MouseEvent, action: string) => {
    e.preventDefault();
    e.stopPropagation();
    if (busy.current) return;
    busy.current = true;
    try {
      await transformItem(item.id, action);
      onClose();
    } catch (err) {
      showToast(`${t("toast.error")} ${errorMessage(err)}`);
    } finally {
      busy.current = false;
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 dark:bg-black/60 backdrop-blur-sm p-4"
      onClick={(e) => {
        e.stopPropagation();
        onClose();
      }}
    >
      <div
        className="w-full max-w-md rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-4 shadow-2xl text-zinc-900 dark:text-zinc-100"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleMenuKeys}
      >
        <div className="mb-3 flex items-center justify-between border-b border-zinc-200 dark:border-zinc-800 pb-2">
          <div className="flex items-center gap-2 text-sm font-semibold text-emerald-600 dark:text-emerald-400">
            <Wand2 className="h-4 w-4" />
            <span>{t("actions.title")}</span>
          </div>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onClose();
            }}
            className="rounded-lg p-1 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div
          ref={listRef}
          className="max-h-80 space-y-1.5 overflow-y-auto pr-1 [&_button:focus]:bg-emerald-500/15 [&_button:focus]:outline-none"
        >
          {bankInfo && (
            <>
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  pasteItem(item.id, true, "raw_card");
                  onClose();
                }}
                className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-emerald-500/15 hover:text-emerald-600 dark:hover:text-emerald-300"
              >
                <CreditCard className="h-3.5 w-3.5 text-emerald-500 dark:text-emerald-400" />
                <span>{t("actions.pasteRawCard")}</span>
              </button>
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  pasteItem(item.id, true, "formatted_card");
                  onClose();
                }}
                className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-emerald-500/15 hover:text-emerald-600 dark:hover:text-emerald-300"
              >
                <CreditCard className="h-3.5 w-3.5 text-cyan-500 dark:text-cyan-400" />
                <span>{t("actions.pasteFormattedCard")}</span>
              </button>
            </>
          )}

          {!canTransform && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                pasteItem(item.id, true);
                onClose();
              }}
              className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
            >
              <span>{t("actions.paste")}</span>
            </button>
          )}

          {canTransform && (
            <>
          <button
            onClick={(e) => {
              e.stopPropagation();
              void openEditor(item.id);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <Pencil className="h-3.5 w-3.5 text-emerald-500" />
            <span>{t("actions.edit")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "number_to_words")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <Type className="h-3.5 w-3.5 text-emerald-500" />
            <span>{t("actions.numberToWords")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "cleanup_text")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <ListFilter className="h-3.5 w-3.5 text-emerald-500" />
            <span>{t("actions.cleanupText")}</span>
          </button>
          <div className="my-2 border-t border-zinc-200 dark:border-zinc-800" />
          <button
            onClick={(e) => runTransform(e, "digits_to_en")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.toEnDigits")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "digits_to_fa")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.toFaDigits")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "persian_clean")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.fixPersian")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "fix_keyboard_layout")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.fixKeyboard")}</span>
          </button>

          <div className="my-2 border-t border-zinc-200 dark:border-zinc-800" />

          <button
            onClick={(e) => runTransform(e, "json_prettify")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-cyan-500 dark:text-cyan-400" />
            <span>{t("actions.jsonPrettify")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "json_minify")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-cyan-500 dark:text-cyan-400" />
            <span>{t("actions.jsonMinify")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "jwt_decode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-amber-500 dark:text-amber-400" />
            <span>{t("actions.jwtDecode")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "base64_encode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.base64Encode")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "base64_decode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.base64Decode")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "sha256")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.sha256")}</span>
          </button>
          <button
            onClick={(e) => runTransform(e, "md5")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            <span>{t("actions.md5")}</span>
          </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
