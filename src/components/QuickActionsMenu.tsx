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
  const { pasteItem, transformText } = useClipStore();

  let bankInfo: BankInfo | null = null;
  if (item.category === "bank_card" && item.metadata) {
    try {
      bankInfo = JSON.parse(item.metadata) as BankInfo;
    } catch {}
  }

  const runTransform = async (action: string) => {
    try {
      const result = await transformText(item.content, action);
      await pasteItem(result, true);
      onClose();
    } catch (err) {
      alert(String(err));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl border border-zinc-800 bg-[#09090B] p-4 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-3 flex items-center justify-between border-b border-zinc-800 pb-2">
          <div className="flex items-center gap-2 text-sm font-semibold text-emerald-400">
            <Wand2 className="h-4 w-4" />
            <span>{t("actions.title")}</span>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-80 space-y-1.5 overflow-y-auto pr-1">
          {bankInfo && (
            <>
              <button
                onClick={() => {
                  pasteItem(bankInfo!.raw_card, true);
                  onClose();
                }}
                className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-emerald-500/15 hover:text-emerald-300"
              >
                <CreditCard className="h-3.5 w-3.5 text-emerald-400" />
                <span>{t("actions.pasteRawCard")}</span>
              </button>
              <button
                onClick={() => {
                  pasteItem(bankInfo!.formatted_card, true);
                  onClose();
                }}
                className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-emerald-500/15 hover:text-emerald-300"
              >
                <CreditCard className="h-3.5 w-3.5 text-cyan-400" />
                <span>{t("actions.pasteFormattedCard")}</span>
              </button>
            </>
          )}

          <button
            onClick={() => runTransform("to_en_digits")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.toEnDigits")}</span>
          </button>
          <button
            onClick={() => runTransform("to_fa_digits")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.toFaDigits")}</span>
          </button>
          <button
            onClick={() => runTransform("fix_persian")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.fixPersian")}</span>
          </button>
          <button
            onClick={() => runTransform("fix_keyboard")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.fixKeyboard")}</span>
          </button>

          <div className="my-2 border-t border-zinc-800" />

          <button
            onClick={() => runTransform("json_prettify")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-cyan-400" />
            <span>{t("actions.jsonPrettify")}</span>
          </button>
          <button
            onClick={() => runTransform("json_minify")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-cyan-400" />
            <span>{t("actions.jsonMinify")}</span>
          </button>
          <button
            onClick={() => runTransform("jwt_decode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <Code2 className="h-3.5 w-3.5 text-amber-400" />
            <span>{t("actions.jwtDecode")}</span>
          </button>
          <button
            onClick={() => runTransform("base64_encode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.base64Encode")}</span>
          </button>
          <button
            onClick={() => runTransform("base64_decode")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.base64Decode")}</span>
          </button>
          <button
            onClick={() => runTransform("sha256")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.sha256")}</span>
          </button>
          <button
            onClick={() => runTransform("md5")}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-start text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <span>{t("actions.md5")}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
