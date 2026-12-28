import { Pin, Trash2, Wand2, Save, ClipboardPaste, Pencil, Globe } from "lucide-react";
import { useTranslation } from "react-i18next";
import { ClipboardItem } from "../types";
import { useClipStore } from "../store/useClipStore";
import { isWebLink } from "../utils/content";

interface Props {
  x: number;
  y: number;
  item: ClipboardItem;
  onClose: () => void;
  onOpenActions: (id: number) => void;
}

const MENU_WIDTH = 210;
const MENU_HEIGHT = 250;

/** ZeroClip's own right-click menu (the native browser menu is disabled). */
export function ContextMenu({ x, y, item, onClose, onOpenActions }: Props) {
  const { t } = useTranslation();
  const pasteItem = useClipStore((s) => s.pasteItem);
  const togglePin = useClipStore((s) => s.togglePin);
  const deleteItem = useClipStore((s) => s.deleteItem);
  const saveImage = useClipStore((s) => s.saveImage);
  const openEditor = useClipStore((s) => s.openEditor);
  const openLink = useClipStore((s) => s.openLink);

  const left = Math.max(4, Math.min(x, window.innerWidth - MENU_WIDTH - 4));
  const top = Math.max(4, Math.min(y, window.innerHeight - MENU_HEIGHT - 4));

  const isImage = item.category === "image";
  const isFiles = item.category === "files";

  const row =
    "flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-start text-xs text-zinc-800 dark:text-zinc-200 hover:bg-zinc-100 dark:hover:bg-zinc-800";

  return (
    <div
      className="fixed inset-0 z-40"
      onMouseDown={onClose}
      onContextMenu={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      <div
        className="absolute rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-1 shadow-2xl"
        style={{ left, top, width: MENU_WIDTH }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <button
          className={row}
          onClick={() => {
            onClose();
            pasteItem(item.id, true);
          }}
        >
          <ClipboardPaste className="h-3.5 w-3.5 text-emerald-500" />
          <span>{t("actions.paste")}</span>
        </button>
        {!isImage && !isFiles && (
          <button
            className={row}
            onClick={() => {
              onClose();
              openEditor(item.id);
            }}
          >
            <Pencil className="h-3.5 w-3.5 text-emerald-500" />
            <span>{t("actions.edit")}</span>
          </button>
        )}
        {item.category === "link" && isWebLink(item.content) && (
          <button
            className={row}
            onClick={() => {
              onClose();
              openLink(item.id);
            }}
          >
            <Globe className="h-3.5 w-3.5 text-blue-400" />
            <span>{t("actions.openLink")}</span>
          </button>
        )}
        <button
          className={row}
          onClick={() => {
            onClose();
            togglePin(item.id);
          }}
        >
          <Pin className="h-3.5 w-3.5 text-emerald-500" />
          <span>{item.is_pinned ? t("actions.unpin") : t("actions.pin")}</span>
        </button>
        {isImage && (
          <button
            className={row}
            onClick={() => {
              onClose();
              saveImage(item.id);
            }}
          >
            <Save className="h-3.5 w-3.5 text-purple-400" />
            <span>{t("actions.saveImage")}</span>
          </button>
        )}
        {!isImage && !isFiles && (
          <button
            className={row}
            onClick={() => {
              onClose();
              onOpenActions(item.id);
            }}
          >
            <Wand2 className="h-3.5 w-3.5 text-cyan-400" />
            <span>{t("actions.moreActions")}</span>
          </button>
        )}
        <button
          className={`${row} hover:text-rose-500`}
          onClick={() => {
            onClose();
            deleteItem(item.id);
          }}
        >
          <Trash2 className="h-3.5 w-3.5 text-rose-400" />
          <span>{t("actions.delete")}</span>
        </button>
      </div>
    </div>
  );
}
