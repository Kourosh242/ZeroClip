import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { AppSettings, ClipboardItem, FilterCategory } from "../types";
import i18n from "../i18n";
import { errText, errorMessage } from "../utils/errors";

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
  confirmDialog: "panic" | "clear" | "pinned" | "dangerous" | null;
  /** Pinned item waiting for its delete confirmation. */
  pendingDeleteId: number | null;
  /** Paste of a dangerous command waiting for confirmation. */
  pendingPaste: {
    id: number;
    autoPaste: boolean;
    variant?: string;
    /** The parts of the text that triggered the warning. */
    excerpt?: string;
  } | null;
  /** Text open in the editor. */
  editing: { id: number; text: string } | null;
  /** Deleted items that can still be restored; `deadline` is for the newest one,
   * `refreshAt` is when the oldest expires and `count` goes down. */
  trash: { count: number; deadline: number; refreshAt: number } | null;
  /** How many items the list asks for; grows as the user scrolls or arrows down. */
  pageLimit: number;
  loadError: string | null;
  /** The stored history could not be decrypted with the current key, and
   * whether a backup of it was written. */
  historyUnreadable: "backed-up" | "no-backup" | null;
  /** The filter and query that `items` belongs to (see `listKey`). */
  shownKey: string | null;
  /** Enter was pressed before the list caught up with the search box. */
  pendingEnter: { autoPaste: boolean } | null;
  toastMessage: string | null;
  shortcutError: string | null;
  /** False while the window is hidden: nothing is fetched, no list is kept in memory. */
  windowVisible: boolean;
  /** True once the list for the current visibility/filter has been loaded. */
  loaded: boolean;

  setSearchQuery: (q: string) => void;
  setActiveFilter: (f: FilterCategory) => void;
  setSelectedId: (id: number | null) => void;
  /** Pastes the first item of the list for what is typed now, once it is loaded. */
  pasteWhenLoaded: (autoPaste: boolean) => void;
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
  loadMore: () => Promise<void>;
  /** False when nothing was saved. */
  saveSettings: (s: AppSettings) => Promise<boolean>;
  togglePin: (id: number) => Promise<void>;
  deleteItem: (id: number) => Promise<void>;
  panicWipe: () => Promise<void>;
  clearUnpinned: () => Promise<void>;
  pasteItem: (
    id: number,
    autoPaste?: boolean,
    variant?: string,
    confirmed?: boolean
  ) => Promise<void>;
  confirmPaste: () => Promise<void>;
  fetchTrash: () => Promise<void>;
  undoDelete: () => Promise<void>;
  openEditor: (id: number) => Promise<void>;
  closeEditor: () => void;
  saveEdit: (text: string, paste: boolean) => Promise<void>;
  openLink: (id: number) => Promise<void>;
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
  privacy_blur: false,
};

function applyThemeAndDirection(settings: AppSettings) {
  i18n.changeLanguage(settings.language);
  document.documentElement.dir = settings.language === "fa" ? "rtl" : "ltr";
  const isDark = settings.theme === "dark";
  document.documentElement.classList.toggle("dark", isDark);
  document.documentElement.style.colorScheme = isDark ? "dark" : "light";
}

// The list is read in pages: only what can be seen is decrypted and sent over.
const PAGE_SIZE = 50;

/** The same bounds the back end applies. A decimal or huge number would make it
 * reject the whole settings object. */
function sanitizeSettings(s: AppSettings): AppSettings {
  const whole = (v: number, min: number, max: number) =>
    Math.min(max, Math.max(min, Math.trunc(v) || 0));
  return {
    ...s,
    max_history: whole(s.max_history, 50, 20000),
    auto_delete_days: whole(s.auto_delete_days, 0, 3650),
    auto_burn_seconds: whole(s.auto_burn_seconds, 5, 3600),
  };
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;

// Ignore out-of-order responses (fast typing / quick filter changes).
let fetchSeq = 0;

const listKey = (filter: FilterCategory, query: string) => `${filter}\n${query.trim()}`;

/** True while `items` still belongs to an earlier search or filter. */
export const isListStale = (s: {
  shownKey: string | null;
  activeFilter: FilterCategory;
  searchQuery: string;
}) => s.shownKey !== listKey(s.activeFilter, s.searchQuery);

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
  pendingPaste: null,
  editing: null,
  trash: null,
  pageLimit: PAGE_SIZE,
  loadError: null,
  historyUnreadable: null,
  shownKey: null,
  pendingEnter: null,
  toastMessage: null,
  shortcutError: null,
  windowVisible: false,
  loaded: false,

  setSearchQuery: (searchQuery) =>
    set({ searchQuery, selectedId: null, pageLimit: PAGE_SIZE, pendingEnter: null }),
  setActiveFilter: (activeFilter) =>
    set({ activeFilter, selectedId: null, pageLimit: PAGE_SIZE, pendingEnter: null }),
  pasteWhenLoaded: (autoPaste) => {
    set({ pendingEnter: { autoPaste } });
    void get().fetchItems();
  },
  setSelectedId: (selectedId) => set({ selectedId }),
  setWindowVisible: (windowVisible) => set({ windowVisible }),
  setSettingsOpen: (isSettingsOpen) => set({ isSettingsOpen }),
  openActions: (actionsItem) => set({ actionsItem, selectedId: actionsItem.id }),
  closeActions: () => set({ actionsItem: null }),
  setConfirmDialog: (confirmDialog) =>
    set(
      confirmDialog
        ? { confirmDialog, isSettingsOpen: false, actionsItem: null }
        : { confirmDialog, pendingDeleteId: null, pendingPaste: null }
    ),
  showToast: (msg) => {
    // One timer: an older message's timer must not close a newer one.
    clearTimeout(toastTimer);
    set({ toastMessage: msg });
    toastTimer = setTimeout(() => set({ toastMessage: null }), 2500);
  },

  // Called when the window is hidden: drop every heavy piece of UI state (thumbnails,
  // search text) so the WebView can release memory while ZeroClip sits in the tray.
  resetForHide: () => {
    fetchSeq++;
    set({
      windowVisible: false,
      loaded: false,
      items: [],
      shownKey: null,
      pendingEnter: null,
      searchQuery: "",
      activeFilter: "all",
      selectedId: null,
      pageLimit: PAGE_SIZE,
      isSettingsOpen: false,
      actionsItem: null,
      confirmDialog: null,
      pendingDeleteId: null,
      pendingPaste: null,
      editing: null,
      trash: null,
      loadError: null,
      toastMessage: null,
    });
  },

  fetchItems: async () => {
    if (!get().windowVisible) return;
    const my = ++fetchSeq;
    const { searchQuery, activeFilter, pageLimit, selectedId } = get();
    try {
      const items = await invoke<ClipboardItem[]>("get_items", {
        limit: pageLimit,
        query: searchQuery.trim() || null,
        filter: activeFilter === "all" ? null : activeFilter,
        // The selection stays in the list even if it sorted past this page.
        includeId: selectedId,
      });
      if (my !== fetchSeq) return;
      const shownKey = listKey(activeFilter, searchQuery);
      set({ items, loaded: true, loadError: null, shownKey });
      const { pendingEnter, confirmDialog, isSettingsOpen, actionsItem, editing } = get();
      if (!pendingEnter || isListStale(get())) return;
      set({ pendingEnter: null });
      if (confirmDialog || isSettingsOpen || actionsItem || editing) return;
      const now = Date.now() / 1000;
      const first = items.find((i) => i.is_pinned || i.expires_at == null || i.expires_at > now);
      if (first) await get().pasteItem(first.id, pendingEnter.autoPaste);
    } catch (err) {
      if (my === fetchSeq)
        set({
          items: [],
          loaded: true,
          loadError: errorMessage(err),
          shownKey: listKey(activeFilter, searchQuery),
          pendingEnter: null,
        });
    }
  },

  loadMore: async () => {
    const { items, pageLimit } = get();
    // Fewer than asked for: everything is loaded, or the next page is on its way.
    if (items.length < pageLimit) return;
    set({ pageLimit: items.length + PAGE_SIZE });
    await get().fetchItems();
  },

  fetchHistoryStatus: async () => {
    try {
      const backedUp = await invoke<boolean | null>("get_history_unreadable");
      set({
        historyUnreadable: backedUp === null ? null : backedUp ? "backed-up" : "no-backup",
      });
    } catch {}
  },

  dismissHistoryWarning: () => set({ historyUnreadable: null }),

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
    let next = sanitizeSettings(incoming);
    let changedShortcut = false;
    if (oldShortcut === next.shortcut && get().shortcutError) {
      // It could not be registered before; the app that held it may be gone now.
      try {
        await invoke("update_shortcut", { oldShortcut, newShortcut: oldShortcut });
        set({ shortcutError: null });
      } catch {
        // Still taken: the warning stays as it is.
      }
    } else if (oldShortcut !== next.shortcut) {
      try {
        await invoke("update_shortcut", { oldShortcut, newShortcut: next.shortcut });
        changedShortcut = true;
        set({ shortcutError: null });
      } catch {
        // Keep the working shortcut and tell the user; other settings are still saved.
        next = { ...next, shortcut: oldShortcut };
        get().showToast(i18n.t("toast.shortcutFailed"));
      }
    }
    try {
      await invoke("save_settings", { settings: next });
    } catch (err) {
      // Nothing was stored: the old shortcut comes back and the UI keeps the old values.
      if (changedShortcut) {
        await invoke("update_shortcut", {
          oldShortcut: next.shortcut,
          newShortcut: oldShortcut,
        }).catch(() => {});
      }
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
      return false;
    }
    applyThemeAndDirection(next);
    set({ settings: next });
    return true;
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
      await get().fetchTrash();
      await get().fetchItems();
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
  },

  confirmDeletePinned: async () => {
    const id = get().pendingDeleteId;
    if (id === null) return;
    await invoke("delete_item", { id });
    set({ selectedId: null, pendingDeleteId: null });
    await get().fetchTrash();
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
      await get().fetchTrash();
      await get().fetchItems();
    }
  },

  clearUnpinned: async () => {
    await invoke("clear_unpinned");
    set({ selectedId: null });
    await get().fetchTrash();
    await get().fetchItems();
  },

  pasteItem: async (id, autoPaste = true, variant, confirmed = false) => {
    try {
      await invoke("paste_item_by_id", {
        id,
        autoPaste,
        variant: variant ?? null,
        confirmed,
      });
    } catch (err) {
      if (errText(err) === "dangerous-command") {
        set({
          confirmDialog: "dangerous",
          pendingPaste: { id, autoPaste, variant },
          isSettingsOpen: false,
          actionsItem: null,
          editing: null,
        });
        try {
          const excerpt = await invoke<string>("get_danger_excerpt", { id });
          const pending = get().pendingPaste;
          if (pending?.id === id) set({ pendingPaste: { ...pending, excerpt } });
        } catch {}
        return;
      }
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
  },

  confirmPaste: async () => {
    const p = get().pendingPaste;
    if (!p) return;
    await get().pasteItem(p.id, p.autoPaste, p.variant, true);
  },

  fetchTrash: async () => {
    try {
      const s = await invoke<{ count: number; seconds_left: number; next_expiry_ms: number }>(
        "get_trash_status"
      );
      const now = Date.now();
      set({
        trash:
          s.count > 0
            ? {
                count: s.count,
                deadline: now + s.seconds_left * 1000,
                // A little late, so the back end has already dropped the entry.
                refreshAt: now + s.next_expiry_ms + 100,
              }
            : null,
      });
    } catch {}
  },

  undoDelete: async () => {
    try {
      const id = await invoke<number | null>("undo_delete");
      if (id !== null) {
        set({ selectedId: id });
        await get().fetchItems();
        get().showToast(i18n.t("toast.restored"));
      }
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
    await get().fetchTrash();
  },

  openEditor: async (id) => {
    try {
      const text = await invoke<string>("get_item_text", { id });
      set({ editing: { id, text }, actionsItem: null, selectedId: id });
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
  },

  closeEditor: () => set({ editing: null }),

  saveEdit: async (text, paste) => {
    const editing = get().editing;
    if (!editing) return;
    try {
      const id = await invoke<number>("save_edited_item", { id: editing.id, text });
      set({ editing: null, selectedId: id });
      await get().fetchItems();
      if (paste) await get().pasteItem(id, true);
      else get().showToast(i18n.t("toast.edited"));
    } catch (err) {
      // The editor stays open, so nothing typed is lost.
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
  },

  openLink: async (id) => {
    try {
      await invoke("open_link", { id });
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
    }
  },

  saveImage: async (id) => {
    try {
      const path = await invoke<string>("save_image_by_id", { id });
      get().showToast(`${i18n.t("toast.imageSaved")} ${path}`);
    } catch (err) {
      get().showToast(`${i18n.t("toast.error")} ${errorMessage(err)}`);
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
    const res = await invoke<{
      item: ClipboardItem;
      duplicate: boolean;
      copied: boolean;
    }>(
      "transform_clipboard_item",
      { id, action }
    );
    set({ selectedId: res.item.id });
    await get().fetchItems();
    get().showToast(
      i18n.t(
        !res.copied
          ? "toast.transformedNotCopied"
          : res.duplicate
            ? "toast.transformedDuplicate"
            : "toast.transformed"
      )
    );
  },

  hideWindow: async () => {
    try {
      await invoke("close_main_window");
    } catch {}
  },
}));
