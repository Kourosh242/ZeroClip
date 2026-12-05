import { useEffect, useMemo } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { Ghost } from "lucide-react";
import { useClipStore } from "./store/useClipStore";
import { SpotlightHeader } from "./components/SpotlightHeader";
import { CategoryPills } from "./components/CategoryPills";
import { ClipboardCard } from "./components/ClipboardCard";
import { QuickActionsMenu } from "./components/QuickActionsMenu";
import { SettingsModal } from "./components/SettingsModal";
import { BankInfo } from "./types";

export default function App() {
  const { t } = useTranslation();
  const {
    items,
    searchQuery,
    activeFilter,
    selectedIndex,
    setSelectedIndex,
    incognito,
    isSettingsOpen,
    isActionsOpen,
    setActionsOpen,
    toastMessage,
    fetchItems,
    fetchSettings,
    pasteItem,
    togglePin,
    deleteItem,
    hideWindow,
  } = useClipStore();

  useEffect(() => {
    fetchSettings();
    fetchItems();

    let unlistenClip: (() => void) | undefined;
    let unlistenIncog: (() => void) | undefined;
    let unlistenShown: (() => void) | undefined;

    listen("clipboard-updated", () => {
      fetchItems();
    }).then((fn) => (unlistenClip = fn));

    listen<boolean>("incognito-changed", () => {
      fetchSettings();
    }).then((fn) => (unlistenIncog = fn));

    listen("window-shown", () => {
      setTimeout(() => {
        document.getElementById("zeroclip-search-input")?.focus();
      }, 30);
    }).then((fn) => (unlistenShown = fn));

    return () => {
      unlistenClip?.();
      unlistenIncog?.();
      unlistenShown?.();
    };
  }, [fetchItems, fetchSettings]);

  const filteredItems = useMemo(() => {
    return items.filter((item) => {
      if (activeFilter === "pinned" && !item.is_pinned) return false;
      if (
        activeFilter !== "all" &&
        activeFilter !== "pinned" &&
        item.category !== activeFilter
      ) {
        return false;
      }
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        return item.content.toLowerCase().includes(q);
      }
      return true;
    });
  }, [items, activeFilter, searchQuery]);

  const selectedItem = filteredItems[selectedIndex] ?? null;

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (isSettingsOpen || isActionsOpen) {
        if (e.key === "Escape") {
          setActionsOpen(false);
        }
        return;
      }

      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex(
          Math.min(selectedIndex + 1, Math.max(0, filteredItems.length - 1))
        );
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex(Math.max(0, selectedIndex - 1));
      } else if (e.key === "Enter" && selectedItem) {
        e.preventDefault();
        let textToPaste = selectedItem.content;
        if (selectedItem.category === "bank_card" && selectedItem.metadata) {
          try {
            const bank = JSON.parse(selectedItem.metadata) as BankInfo;
            textToPaste = bank.raw_card;
          } catch {}
        }
        pasteItem(textToPaste, !e.shiftKey);
      } else if (e.key === "Tab" && selectedItem) {
        e.preventDefault();
        setActionsOpen(true);
      } else if (e.key === "Delete" && selectedItem) {
        e.preventDefault();
        deleteItem(selectedItem.id);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "p" && selectedItem) {
        e.preventDefault();
        togglePin(selectedItem.id);
      } else if (e.key === "Escape") {
        e.preventDefault();
        hideWindow();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    filteredItems,
    selectedIndex,
    selectedItem,
    isSettingsOpen,
    isActionsOpen,
    setSelectedIndex,
    setActionsOpen,
    pasteItem,
    deleteItem,
    togglePin,
    hideWindow,
  ]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-zinc-50/95 dark:bg-[#09090B]/95 backdrop-blur-xl shadow-2xl">
      <SpotlightHeader />
      <CategoryPills />

      {incognito && (
        <div className="flex items-center justify-center gap-2 bg-amber-500/15 py-1 text-[11px] font-medium text-amber-400">
          <Ghost className="h-3.5 w-3.5" />
          <span>{t("ghostActive")}</span>
        </div>
      )}

      <div className="flex-1 space-y-1 overflow-y-auto p-3">
        {filteredItems.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center text-center">
            <p className="text-sm font-medium text-zinc-400">{t("emptyState")}</p>
            <p className="mt-1 text-xs text-zinc-500">{t("emptyHint")}</p>
          </div>
        ) : (
          filteredItems.map((item, idx) => (
            <ClipboardCard
              key={item.id}
              item={item}
              isSelected={idx === selectedIndex}
              onSelect={() => setSelectedIndex(idx)}
              onPaste={() => pasteItem(item.content, true)}
              onOpenActions={() => {
                setSelectedIndex(idx);
                setActionsOpen(true);
              }}
            />
          ))
        )}
      </div>

      {/* Footer Keyboard Hints */}
      <div className="flex items-center justify-between border-t border-zinc-200 dark:border-zinc-800/80 px-4 py-2 text-[11px] text-zinc-500">
        <div className="flex items-center gap-3">
          <span>↑↓ {t("shortcuts.navigate")}</span>
          <span>↵ {t("shortcuts.paste")}</span>
          <span>Tab {t("shortcuts.actions")}</span>
          <span>Esc {t("shortcuts.close")}</span>
        </div>
        <span className="font-mono text-[10px] text-emerald-500/80">
          ZeroClip v1.3.0
        </span>
      </div>

      {toastMessage && (
        <div className="fixed bottom-12 left-1/2 -translate-x-1/2 z-50 rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-zinc-950 shadow-lg">
          {toastMessage}
        </div>
      )}

      {isActionsOpen && selectedItem && (
        <QuickActionsMenu
          item={selectedItem}
          onClose={() => setActionsOpen(false)}
        />
      )}

      {isSettingsOpen && <SettingsModal />}
    </div>
  );
}
