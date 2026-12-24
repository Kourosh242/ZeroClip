import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { AppSettings, ClipboardItem, FilterCategory } from "../types";
import i18n from "../i18n";

interface ClipState {
  items: ClipboardItem[];
  searchQuery: string;
  activeFilter: FilterCategory;
  selectedId: number | null;
  incognito: boolean;
  settings: AppSettings;
  isSettingsOpen: boolean;
  /** Item the quick-actions menu works on: a snapshot, so new copies cannot swap it. */
  actionsItem: ClipboardItem | null;
  /** Which destructive action is waiting for confirmation. */
  confirmDialog: "panic" | "clear" | "pinned" | null;
  /** Pinned item waiting for its delete confirmation. */
  pendingDeleteId: number | null;
  loadError: string | null;
  /** The stored history cannot be decrypted with the current key. */
  historyUnreadable: boolean;
  toastMessage: string | null;
  shortcutError: string | null;
  /** False while the window is hidden: nothing is fetched, no list is kept in memory. */
  windowVisible: boolean;
  /** True once the list for the current visibility/filter has been loaded. */
  loaded: boolean;

  setSearchQuery: (q: string) => void;
  setActiveFilter: (f: FilterCategory) => void;
  setSelectedId: (id: number | null) => void;
  setWindowVisible: (visible: boolean) => void;
  setSettingsOpen: (open: boolean) => void;
  openActions: (item: ClipboardItem) => void;
  closeActions: () => void;
  setConfirmDialog: (kind: "panic" | "clear" | null) => void;
  confirmDeletePinned: () => Promise<void>;
  fetchHistoryStatus: () => Promise<void>;
  dismissHistoryWarning: () => void;
  showToast: (msg: string) => void;
  resetForHide: () => void;

  fetchItems: () => Promise<void>;
  fetchSettings: () => Promise<void>;
  fetchShortcutStatus: () => Promise<void>;
  saveSettings: (s: AppSettings) => Promise<void>;
  togglePin: (id: number) => Promise<void>;
  deleteItem: (id: number) => Promise<void>;
  panicWipe: () => Promise<void>;
  clearUnpinned: () => Promise<void>;
  pasteItem: (id: number, autoPaste?: boolean, variant?: string) => Promise<void>;
  saveImage: (id: number) => Promise<void>;
  toggleIncognito: () => Promise<void>;
  transformItem: (id: number, action: string) => Promise<void>;
  hideWindow: () => Promise<void>;
}

const DEFAULT_SETTINGS: AppSettings = {
  language: "fa",
  theme: "dark",
  shortcut: "Alt+V",
  max_history: 500,
  auto_delete_days: 0,
  auto_burn_enabled: true,
  auto_burn_seconds: 60,
  excluded_apps: ["KeePass.exe", "1Password.exe", "Bitwarden.exe"],
};

function applyThemeAndDirection(settings: AppSettings) {
  i18n.changeLanguage(settings.language);
  document.documentElement.dir = settings.language === "fa" ? "rtl" : "ltr";
  const isDark = settings.theme === "dark";
  document.documentElement.classList.toggle("dark", isDark);
  document.documentElement.style.colorScheme = isDark ? "dark" : "light";
}

function errText(err: unknown): string {
  return typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
}

// Everything the history can hold (pinned items come on top of `max_history`).
// The list itself renders in pages of 50.
const LIST_LIMIT = 20000;

// Ignore out-of-order responses (fast typing / quick filter changes).
let fetchSeq = 0;

export const useClipStore = create<ClipState>((set, get) => ({
  items: [],
  searchQuery: "",
  activeFilter: "all",
  selectedId: null,
  incognito: false,
  settings: DEFAULT_SETTINGS,
  isSettingsOpen: false,
  actionsItem: null,
  confirmDialog: null,
  pendingDeleteId: null,
  loadError: null,
  historyUnreadable: false,
  toastMessage: null,
  shortcutError: null,
  windowVisible: false,
  loaded: false,

  setSearchQuery: (searchQuery) => set({ searchQuery, selectedId: null }),
  setActiveFilter: (activeFilter) => set({ activeFilter, selectedId: null }),
  setSelectedId: (selectedId) => set({ selectedId }),
  setWindowVisible: (windowVisible) => set({ windowVisible }),
  setSettingsOpen: (isSettingsOpen) => set({ isSettingsOpen }),
  openActions: (actionsItem) => set({ actionsItem, selectedId: actionsItem.id }),
  closeActions: () => set({ actionsItem: null }),
  setConfirmDialog: (confirmDialog) =>
    set(
      confirmDialog
        ? { confirmDialog, isSettingsOpen: false, actionsItem: null }
        : { confirmDialog, pendingDeleteId: null }
    ),
  showToast: (msg) => {
    set({ toastMessage: msg });
    setTimeout(() => {
      if (get().toastMessage === msg) {
        set({ toastMessage: null });
      }
    }, 2500);
  },

  // Called when the window is hidden: drop every heavy piece of UI state (thumbnails,
  // search text) so the WebView can release memory while ZeroClip sits in the tray.
  resetForHide: () => {
    fetchSeq++;
    set({
      windowVisible: false,
      loaded: false,
      items: [],
      searchQuery: "",
      activeFilter: "all",
      selectedId: null,
      isSettingsOpen: false,
      actionsItem: null,
      confirmDialog: null,
      pendingDeleteId: null,
      loadError: null,
      toastMessage: null,
    });
  },

  fetchItems: async () => {
    if (!get().windowVisible) return;
    const my = ++fetchSeq;
    const { searchQuery, activeFilter } = get();
    try {
      const items = await invoke<ClipboardItem[]>("get_items", {
        limit: LIST_LIMIT,
        query: searchQuery.trim() || null,
        filter: activeFilter === "all" ? null : activeFilter,
      });
      if (my === fetchSeq) set({ items, loaded: true, loadError: null });
    } catch (err) {
      if (my === fetchSeq) set({ items: [], loaded: true, loadError: errText(err) });
    }
  },

  fetchHistoryStatus: async () => {
    try {
      set({ historyUnreadable: await invoke<boolean>("get_history_unreadable") });
    } catch {}
  },

  dismissHistoryWarning: () => set({ historyUnreadable: false }),

  fetchSettings: async () => {
    try {
      const settings = await invoke<AppSettings>("get_settings");
      const incognito = await invoke<boolean>("get_incognito");
      applyThemeAndDirection(settings);
      set({ settings, incognito });
    } catch {}
  },

  fetchShortcutStatus: async () => {
    try {
      const err = await invoke<string | null>("get_shortcut_status");
      set({ shortcutError: err ?? null });
    } catch {}
  },

  saveSettings: async (incoming) => {
    const oldShortcut = get().settings.shortcut;
    let next = incoming;
    if (oldShortcut !== incoming.shortcut) {
      try {
        await invoke("update_shortcut", {
          oldShortcut,
          newShortcut: incoming.shortcut,
        });
        set({ shortcutError: null });
      } catch {
        // Keep the working shortcut and tell the user; other settings are still saved.
        next = { ...incoming, shortcut: oldShortcut };
        get().showToast(i18n.t("toast.shortcutFailed"));
      }
    }
    try {
      await invoke("save_settings", { settings: next });
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errText(err)}`);
    }
    applyThemeAndDirection(next);
    set({ settings: next });
  },

  togglePin: async (id) => {
    try {
      const pinned = await invoke<boolean>("toggle_pin", { id });
      get().showToast(i18n.t(pinned ? "toast.pinned" : "toast.unpinned"));
      // Keep the same item selected after the list re-sorts.
      set({ selectedId: id });
      await get().fetchItems();
    } catch {}
  },

  deleteItem: async (id) => {
    // A pinned item is never removed by a single key press or click.
    if (get().items.find((i) => i.id === id)?.is_pinned) {
      set({
        confirmDialog: "pinned",
        pendingDeleteId: id,
        isSettingsOpen: false,
        actionsItem: null,
      });
      return;
    }
    try {
      await invoke("delete_item", { id });
      await get().fetchItems();
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errText(err)}`);
    }
  },

  confirmDeletePinned: async () => {
    const id = get().pendingDeleteId;
    if (id === null) return;
    await invoke("delete_item", { id });
    set({ selectedId: null, pendingDeleteId: null });
    await get().fetchItems();
  },

  panicWipe: async () => {
    // A security action must never report success when it failed. The error is
    // re-thrown so the caller can show it; the success toast is only shown after
    // the backend confirmed the wipe.
    try {
      await invoke("panic_wipe");
    } finally {
      // Even a partial failure may have removed rows: show what is really left.
      set({ selectedId: null });
      await get().fetchItems();
    }
  },

  clearUnpinned: async () => {
    await invoke("clear_unpinned");
    set({ selectedId: null });
    await get().fetchItems();
  },

  pasteItem: async (id, autoPaste = true, variant) => {
    try {
      await invoke("paste_item_by_id", { id, autoPaste, variant: variant ?? null });
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errText(err)}`);
    }
  },

  saveImage: async (id) => {
    try {
      const path = await invoke<string>("save_image_by_id", { id });
      get().showToast(`${i18n.t("toast.imageSaved")} ${path}`);
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errText(err)}`);
    }
  },

  toggleIncognito: async () => {
    try {
      const incognito = await invoke<boolean>("toggle_incognito");
      set({ incognito });
    } catch {
      set((s) => ({ incognito: !s.incognito }));
    }
  },

  transformItem: async (id, action) => {
    // The command returns `{ item, duplicate }`. The result is a *new* item (the
    // original stays); `duplicate` means that text was already in the history.
    const res = await invoke<{ item: ClipboardItem; duplicate: boolean }>(
      "transform_clipboard_item",
      { id, action }
    );
    set({ selectedId: res.item.id });
    await get().fetchItems();
    get().showToast(
      i18n.t(res.duplicate ? "toast.transformedDuplicate" : "toast.transformed")
    );
  },

  hideWindow: async () => {
    try {
      await invoke("close_main_window");
    } catch {}
  },
}));
