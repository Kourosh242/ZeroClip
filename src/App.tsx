import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { MouseEvent as ReactMouseEvent, UIEvent } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { Ghost, AlertTriangle } from "lucide-react";
import { useClipStore } from "./store/useClipStore";
import { SpotlightHeader } from "./components/SpotlightHeader";
import { CategoryPills } from "./components/CategoryPills";
import { ClipboardCard } from "./components/ClipboardCard";
import { QuickActionsMenu } from "./components/QuickActionsMenu";
import { ContextMenu } from "./components/ContextMenu";
import { SettingsModal } from "./components/SettingsModal";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { ClipboardItem } from "./types";
import { classifyBrowserShortcut } from "./utils/lockdown";
import { useAppVersion } from "./utils/version";

const PAGE_SIZE = 50;

interface ContextMenuState {
  x: number;
  y: number;
  item: ClipboardItem;
}

export default function App() {
  const { t } = useTranslation();
  const version = useAppVersion();

  const items = useClipStore((s) => s.items);
  const loaded = useClipStore((s) => s.loaded);
  const searchQuery = useClipStore((s) => s.searchQuery);
  const activeFilter = useClipStore((s) => s.activeFilter);
  const selectedId = useClipStore((s) => s.selectedId);
  const incognito = useClipStore((s) => s.incognito);
  const isSettingsOpen = useClipStore((s) => s.isSettingsOpen);
  const isActionsOpen = useClipStore((s) => s.isActionsOpen);
  const confirmDialog = useClipStore((s) => s.confirmDialog);
  const setConfirmDialog = useClipStore((s) => s.setConfirmDialog);
  const toastMessage = useClipStore((s) => s.toastMessage);
  const shortcutError = useClipStore((s) => s.shortcutError);
  const shortcut = useClipStore((s) => s.settings.shortcut);

  const setSelectedId = useClipStore((s) => s.setSelectedId);
  const setActionsOpen = useClipStore((s) => s.setActionsOpen);
  const setSettingsOpen = useClipStore((s) => s.setSettingsOpen);
  const setWindowVisible = useClipStore((s) => s.setWindowVisible);
  const fetchItems = useClipStore((s) => s.fetchItems);
  const fetchSettings = useClipStore((s) => s.fetchSettings);
  const fetchShortcutStatus = useClipStore((s) => s.fetchShortcutStatus);
  const resetForHide = useClipStore((s) => s.resetForHide);
  const pasteItem = useClipStore((s) => s.pasteItem);
  const togglePin = useClipStore((s) => s.togglePin);
  const deleteItem = useClipStore((s) => s.deleteItem);
  const hideWindow = useClipStore((s) => s.hideWindow);

  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));

  // ---------------------------------------------------------------- lifecycle
  useEffect(() => {
    fetchSettings();
    fetchShortcutStatus();
    // If the window is already visible when React mounts, load the list right away.
    if (document.visibilityState === "visible") {
      setWindowVisible(true);
    }

    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const add = (p: Promise<() => void>) => {
      p.then((fn) => {
        if (disposed) fn();
        else unlisteners.push(fn);
      });
    };

    add(listen("clipboard-updated", () => fetchItems()));
    add(listen("incognito-changed", () => fetchSettings()));
    add(
      listen("window-shown", () => {
        setWindowVisible(true);
        setVisibleCount(PAGE_SIZE);
        fetchSettings();
        fetchShortcutStatus();
        fetchItems();
        setTimeout(() => {
          if (useClipStore.getState().confirmDialog) return;
          document.getElementById("zeroclip-search-input")?.focus();
        }, 30);
      })
    );
    add(
      listen("confirm-clear", () => {
        setContextMenu(null);
        setConfirmDialog("clear");
      })
    );
    add(
      listen("window-hidden", () => {
        // Release thumbnails / list state while ZeroClip sits in the tray.
        resetForHide();
        setVisibleCount(PAGE_SIZE);
        setContextMenu(null);
      })
    );

    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [
    fetchItems,
    fetchSettings,
    fetchShortcutStatus,
    resetForHide,
    setWindowVisible,
    setConfirmDialog,
  ]);

  // Server-side search/filter (debounced while typing). Also runs once when visible.
  useEffect(() => {
    const handle = setTimeout(() => fetchItems(), searchQuery ? 150 : 0);
    return () => clearTimeout(handle);
  }, [searchQuery, activeFilter, fetchItems]);

  // ------------------------------------------------------------- derived data
  const hasBurn = useMemo(() => items.some((i) => i.expires_at != null), [items]);

  useEffect(() => {
    if (!hasBurn) return;
    const id = setInterval(() => setNowSec(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(id);
  }, [hasBurn]);

  // Burned items disappear immediately instead of waiting for the next refresh.
  const visibleItems = useMemo(
    () =>
      items.filter(
        (i) => i.is_pinned || i.expires_at == null || i.expires_at > nowSec
      ),
    [items, nowSec]
  );

  const selectedIndex = useMemo(() => {
    const idx = visibleItems.findIndex((i) => i.id === selectedId);
    return idx >= 0 ? idx : 0;
  }, [visibleItems, selectedId]);
  const selectedItem = visibleItems[selectedIndex] ?? null;

  useEffect(() => {
    if (!selectedItem) return;
    document
      .getElementById(`clip-item-${selectedItem.id}`)
      ?.scrollIntoView({ block: "nearest" });
  }, [selectedItem?.id]);

  // ------------------------------------------------------ keyboard handling
  const live = useRef({ selectedItem, modalOpen: false });
  live.current = {
    selectedItem,
    modalOpen:
      isSettingsOpen || isActionsOpen || contextMenu !== null || confirmDialog !== null,
  };

  // Layer 1: capture phase, matched on the physical key (works with Persian layout).
  // Browser shortcuts (print, save page, view source, reload, devtools, zoom...) are
  // blocked; Ctrl+P pins the selected item and Ctrl+F focuses ZeroClip's own search.
  useEffect(() => {
    const onKeyCapture = (e: KeyboardEvent) => {
      if (
        e.target instanceof HTMLElement &&
        e.target.dataset.shortcutCapture === "1"
      ) {
        return;
      }
      const action = classifyBrowserShortcut(e);
      if (!action) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      if (action === "pin") {
        const { selectedItem: current, modalOpen } = live.current;
        if (current && !modalOpen) togglePin(current.id);
      } else if (action === "find") {
        document.getElementById("zeroclip-search-input")?.focus();
      }
    };
    window.addEventListener("keydown", onKeyCapture, { capture: true });
    return () =>
      window.removeEventListener("keydown", onKeyCapture, { capture: true });
  }, [togglePin]);

  // Layer 2: list navigation.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (confirmDialog) setConfirmDialog(null);
        else if (contextMenu) setContextMenu(null);
        else if (isSettingsOpen) setSettingsOpen(false);
        else if (isActionsOpen) setActionsOpen(false);
        else hideWindow();
        return;
      }
      // The list must not react while a dialog is on top of it.
      if (isSettingsOpen || isActionsOpen || contextMenu || confirmDialog) return;

      const searchValue =
        e.target instanceof HTMLInputElement ? e.target.value : "";

      if (e.key === "ArrowDown") {
        e.preventDefault();
        const next = Math.min(selectedIndex + 1, visibleItems.length - 1);
        if (next >= 0) {
          setVisibleCount((v) => Math.max(v, next + 10));
          setSelectedId(visibleItems[next].id);
        }
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        const prev = Math.max(0, selectedIndex - 1);
        if (visibleItems[prev]) setSelectedId(visibleItems[prev].id);
      } else if (e.key === "Enter" && selectedItem) {
        e.preventDefault();
        pasteItem(selectedItem.id, !e.shiftKey);
      } else if (e.key === "Tab" && selectedItem) {
        e.preventDefault();
        if (selectedItem.category !== "image" && selectedItem.category !== "files") {
          setActionsOpen(true);
        }
      } else if (e.key === "Delete" && selectedItem && searchValue.length === 0) {
        // While text is in the search box, Delete edits the text instead.
        e.preventDefault();
        const neighbour =
          visibleItems[selectedIndex + 1] ?? visibleItems[selectedIndex - 1];
        setSelectedId(neighbour ? neighbour.id : null);
        deleteItem(selectedItem.id);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    visibleItems,
    selectedIndex,
    selectedItem,
    isSettingsOpen,
    isActionsOpen,
    contextMenu,
    confirmDialog,
    setConfirmDialog,
    setSelectedId,
    setActionsOpen,
    setSettingsOpen,
    pasteItem,
    deleteItem,
    hideWindow,
  ]);

  // ------------------------------------------------------------ card handlers
  const handleSelect = useCallback((id: number) => setSelectedId(id), [setSelectedId]);
  const handlePaste = useCallback((id: number) => pasteItem(id, true), [pasteItem]);
  const handleOpenActions = useCallback(
    (id: number) => {
      setSelectedId(id);
      setActionsOpen(true);
    },
    [setSelectedId, setActionsOpen]
  );
  const handleContextMenu = useCallback(
    (e: ReactMouseEvent, item: ClipboardItem) => {
      e.preventDefault();
      setSelectedId(item.id);
      setContextMenu({ x: e.clientX, y: e.clientY, item });
    },
    [setSelectedId]
  );

  const handleScroll = (e: UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    if (el.scrollTop + el.clientHeight >= el.scrollHeight - 200) {
      setVisibleCount((v) => Math.min(v + PAGE_SIZE, Math.max(PAGE_SIZE, visibleItems.length)));
    }
  };

  const shown = visibleItems.slice(0, visibleCount);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-zinc-50/95 dark:bg-[#09090B]/95 shadow-2xl">
      <SpotlightHeader />
      <CategoryPills />

      {incognito && (
        <div className="flex items-center justify-center gap-2 bg-amber-500/15 py-1 text-[11px] font-medium text-amber-400">
          <Ghost className="h-3.5 w-3.5" />
          <span>{t("ghostActive")}</span>
        </div>
      )}

      {shortcutError && (
        <button
          onClick={() => setSettingsOpen(true)}
          className="flex items-center justify-center gap-2 bg-rose-500/15 py-1 text-[11px] font-medium text-rose-400 hover:bg-rose-500/25"
        >
          <AlertTriangle className="h-3.5 w-3.5" />
          <span>{t("toast.shortcutTaken", { shortcut })}</span>
        </button>
      )}

      <div
        className="flex-1 space-y-1 overflow-y-auto p-3"
        onScroll={handleScroll}
      >
        {!loaded ? null : visibleItems.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center text-center">
            <p className="text-sm font-medium text-zinc-400">{t("emptyState")}</p>
            <p className="mt-1 text-xs text-zinc-500">{t("emptyHint")}</p>
          </div>
        ) : (
          shown.map((item) => (
            <ClipboardCard
              key={item.id}
              item={item}
              isSelected={item.id === selectedItem?.id}
              nowSec={item.expires_at != null ? nowSec : 0}
              onSelect={handleSelect}
              onPaste={handlePaste}
              onOpenActions={handleOpenActions}
              onContextMenu={handleContextMenu}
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
          ZeroClip v{version}
        </span>
      </div>

      {toastMessage && (
        <div className="fixed bottom-12 left-1/2 -translate-x-1/2 z-50 max-w-[90%] truncate rounded-full bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-zinc-950 shadow-lg">
          {toastMessage}
        </div>
      )}

      {isActionsOpen && selectedItem && (
        <QuickActionsMenu
          item={selectedItem}
          onClose={() => setActionsOpen(false)}
        />
      )}

      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          item={contextMenu.item}
          onClose={() => setContextMenu(null)}
          onOpenActions={handleOpenActions}
        />
      )}

      {isSettingsOpen && <SettingsModal />}
      <ConfirmDialog />
    </div>
  );
}
