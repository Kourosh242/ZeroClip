import React from "react";
import { X, Wand2, Code2, CreditCard } from "lucide-react";
import { useTranslation } from "react-i18next";
import { BankInfo, ClipboardItem } from "../types";
import { useClipStore } from "../store/useClipStore";

interface Props {
  item: ClipboardItem;
  onClose: () => void;
}

export function QuickActionsMenu({ item, onClose }: Props) {
  const { t } = useTranslation();
  const pasteItem = useClipStore((s) => s.pasteItem);
  const transformItemInPlace = useClipStore((s) => s.transformItemInPlace);
  const showToast = useClipStore((s) => s.showToast);
  const canTransform = item.category !== "image" && item.category !== "files";

  let bankInfo: BankInfo | null = null;
  if (item.category === "bank_card" && item.metadata) {
    try {
      bankInfo = JSON.parse(item.metadata) as BankInfo;
    } catch {}
  }

  const runTransform = async (e: React.MouseEvent, action: string) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await transformItemInPlace(item.id, action);
      onClose();
    } catch (err) {
      showToast(`${t("toast.error")} ${typeof err === "string" ? err : String(err)}`);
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

        <div className="max-h-80 space-y-1.5 overflow-y-auto pr-1">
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
