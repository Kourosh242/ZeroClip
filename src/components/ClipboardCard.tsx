import { memo } from "react";
import type { MouseEvent as ReactMouseEvent } from "react";
import {
  CreditCard,
  Pin,
  Trash2,
  Wand2,
  Code2,
  Link2,
  KeyRound,
  Image as ImageIcon,
  FileText,
  Files,
  Save,
  Globe,
  TriangleAlert,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { BankInfo, ClipboardItem } from "../types";
import { detectTextDirection, getFontClass } from "../utils/direction";
import { useClipStore } from "../store/useClipStore";
import { isSensitiveContent, isWebLink } from "../utils/content";

interface Props {
  item: ClipboardItem;
  isSelected: boolean;
  /** Current time in seconds; only changes for items that have a burn timer. */
  nowSec: number;
  onSelect: (id: number) => void;
  onPaste: (id: number) => void;
  onOpenActions: (id: number) => void;
  onContextMenu: (e: ReactMouseEvent, item: ClipboardItem) => void;
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function ClipboardCardInner({
  item,
  isSelected,
  nowSec,
  onSelect,
  onPaste,
  onOpenActions,
  onContextMenu,
}: Props) {
  const { t, i18n } = useTranslation();
  const togglePin = useClipStore((s) => s.togglePin);
  const deleteItem = useClipStore((s) => s.deleteItem);
  const saveImage = useClipStore((s) => s.saveImage);
  const openLink = useClipStore((s) => s.openLink);
  const blurred = useClipStore((s) => s.settings.privacy_blur) && isSensitiveContent(item);

  const isImage = item.category === "image";
  const isFiles = item.category === "files";

  const dir = detectTextDirection(item.content, item.category);
  const fontClass = getFontClass(item.content, item.category);

  let bankInfo: BankInfo | null = null;
  if (item.category === "bank_card" && item.metadata) {
    try {
      bankInfo = JSON.parse(item.metadata) as BankInfo;
    } catch {}
  }

  let imageDims: { width: number; height: number } | null = null;
  if (isImage && item.metadata) {
    try {
      imageDims = JSON.parse(item.metadata);
    } catch {}
  }

  const remainingBurn =
    !item.is_pinned && item.expires_at != null
      ? Math.max(0, item.expires_at - nowSec)
      : null;

  const fileNames = isFiles
    ? item.content
        .split("\n")
        .map((p) => p.trim())
        .filter((p) => p.length > 0)
    : [];

  const renderIcon = () => {
    switch (item.category) {
      case "bank_card":
        return <CreditCard className="h-4 w-4 text-emerald-400" />;
      case "code":
      case "json_jwt":
        return <Code2 className="h-4 w-4 text-cyan-400" />;
      case "link":
        return <Link2 className="h-4 w-4 text-blue-400" />;
      case "sensitive_otp":
        return <KeyRound className="h-4 w-4 text-amber-400" />;
      case "image":
        return <ImageIcon className="h-4 w-4 text-purple-400" />;
      case "files":
        return <Files className="h-4 w-4 text-orange-400" />;
      case "color":
        return (
          <span
            className="h-4 w-4 rounded-full border border-white/20 shrink-0"
            style={{ backgroundColor: item.content.trim() }}
          />
        );
      default:
        return <FileText className="h-4 w-4 text-zinc-400" />;
    }
  };

  return (
    <div
      id={`clip-item-${item.id}`}
      onClick={() => onSelect(item.id)}
      onDoubleClick={(e) => {
        // A fast second click on pin / delete / save must not paste the item.
        if ((e.target as HTMLElement).closest("button")) return;
        onPaste(item.id);
      }}
      onContextMenu={(e) => onContextMenu(e, item)}
      className={`group flex items-start gap-3 rounded-xl px-3 py-2.5 cursor-pointer transition-colors ${
        isSelected
          ? "bg-emerald-500/10 ring-1 ring-emerald-500/40"
          : "hover:bg-zinc-200/60 dark:hover:bg-zinc-800/50"
      }`}
    >
      <div className="mt-0.5 shrink-0">{renderIcon()}</div>

      <div className="min-w-0 flex-1">
        {item.is_dangerous && (
          <span className="mb-1 inline-flex items-center gap-1 rounded bg-rose-500/15 px-2 py-0.5 text-[10px] font-semibold text-rose-500">
            <TriangleAlert className="h-3 w-3" />
            {t("dangerousBadge")}
          </span>
        )}
        {/* An image blurs only its content below, so that Save stays usable. */}
        <div className={blurred && !isImage ? "blur-md select-none pointer-events-none" : undefined}>
        {bankInfo ? (
          <div className="flex flex-col gap-1" dir="ltr">
            <div className="flex items-center gap-2">
              <span
                className="rounded px-2 py-0.5 text-[11px] font-semibold text-white"
                style={{ backgroundColor: bankInfo.color }}
              >
                {i18n.language === "fa" ? bankInfo.name_fa : bankInfo.name_en}
              </span>
              {bankInfo.is_sheba && (
                <span className="text-[10px] text-zinc-400">IBAN</span>
              )}
            </div>
            <p className="font-mono text-sm font-medium text-zinc-900 dark:text-zinc-100 tracking-wider">
              {bankInfo.formatted_card}
            </p>
          </div>
        ) : isImage ? (
          <div className="flex items-center gap-3">
            <div
              className={`flex items-center gap-3 ${blurred ? "blur-md select-none pointer-events-none" : ""}`}
            >
              <img
                src={item.content}
                alt="Clipboard"
                draggable={false}
                className="h-12 w-16 rounded-md object-cover border border-zinc-700"
              />
              {imageDims && (
                <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300">
                  {imageDims.width} × {imageDims.height}
                </span>
              )}
            </div>
            <button
              onClick={(e) => {
                e.stopPropagation();
                saveImage(item.id);
              }}
              className="flex items-center gap-1 rounded-md bg-purple-500/15 px-2 py-1 text-[11px] font-medium text-purple-400 hover:bg-purple-500/25 transition-colors"
            >
              <Save className="h-3 w-3" />
              <span>{t("actions.saveImage")}</span>
            </button>
          </div>
        ) : isFiles ? (
          <div className="flex flex-col gap-0.5" dir="ltr">
            {fileNames.slice(0, 3).map((p) => (
              <p
                key={p}
                className="truncate font-mono text-xs text-zinc-800 dark:text-zinc-200"
              >
                {baseName(p)}
              </p>
            ))}
            {fileNames.length > 3 && (
              <span className="text-[11px] text-zinc-400">
                +{fileNames.length - 3}
              </span>
            )}
            <span className="text-[10px] text-zinc-500">
              {t("filesCount", { count: fileNames.length })}
            </span>
          </div>
        ) : (
          <p
            dir={dir}
            className={`${fontClass} line-clamp-2 text-sm text-zinc-800 dark:text-zinc-200 break-words leading-relaxed`}
          >
            {item.content}
          </p>
        )}
        </div>
      </div>

      <div className="flex items-center gap-1 shrink-0">
        {remainingBurn !== null && (
          <span className="rounded-full bg-amber-500/15 px-2 py-0.5 font-mono text-[10px] text-amber-400">
            🔥 {remainingBurn}s
          </span>
        )}
        {!isImage && !isFiles && (
          <button
            title={t("actions.moreActions")}
            aria-label={t("actions.moreActions")}
            onClick={(e) => {
              e.stopPropagation();
              onOpenActions(item.id);
            }}
            className="rounded-md p-1 text-zinc-400 opacity-0 group-hover:opacity-100 hover:bg-zinc-700/50 hover:text-emerald-400 transition-all"
          >
            <Wand2 className="h-3.5 w-3.5" />
          </button>
        )}
        {item.category === "link" && isWebLink(item.content) && (
          <button
            title={t("actions.openLink")}
            aria-label={t("actions.openLink")}
            onClick={(e) => {
              e.stopPropagation();
              openLink(item.id);
            }}
            className="rounded-md p-1 text-zinc-400 opacity-0 group-hover:opacity-100 hover:bg-zinc-700/50 hover:text-blue-400 transition-all"
          >
            <Globe className="h-3.5 w-3.5" />
          </button>
        )}
        <button
          title={t(item.is_pinned ? "actions.unpin" : "actions.pin")}
          aria-label={t(item.is_pinned ? "actions.unpin" : "actions.pin")}
          onClick={(e) => {
            e.stopPropagation();
            togglePin(item.id);
          }}
          className={`rounded-md p-1 transition-all ${
            item.is_pinned
              ? "text-emerald-400 opacity-100"
              : "text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-zinc-200"
          }`}
        >
          <Pin className="h-3.5 w-3.5" />
        </button>
        <button
          title={t("actions.delete")}
          aria-label={t("actions.delete")}
          onClick={(e) => {
            e.stopPropagation();
            deleteItem(item.id);
          }}
          className="rounded-md p-1 text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-rose-400 transition-all"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

export const ClipboardCard = memo(ClipboardCardInner);
