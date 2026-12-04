import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { AppSettings, ClipboardItem, FilterCategory } from "../types";
import i18n from "../i18n";

interface ClipState {
  items: ClipboardItem[];
  searchQuery: string;
  activeFilter: FilterCategory;
  selectedIndex: number;
  incognito: boolean;
  settings: AppSettings;
  isSettingsOpen: boolean;
  isActionsOpen: boolean;
  toastMessage: string | null;

  setSearchQuery: (q: string) => void;
  setActiveFilter: (f: FilterCategory) => void;
  setSelectedIndex: (idx: number) => void;
  setSettingsOpen: (open: boolean) => void;
  setActionsOpen: (open: boolean) => void;
  showToast: (msg: string) => void;

  fetchItems: () => Promise<void>;
  fetchSettings: () => Promise<void>;
  saveSettings: (s: AppSettings) => Promise<void>;
  togglePin: (id: number) => Promise<void>;
  deleteItem: (id: number) => Promise<void>;
  panicWipe: () => Promise<void>;
  pasteItem: (content: string, autoPaste?: boolean) => Promise<void>;
  toggleIncognito: () => Promise<void>;
  transformItemInPlace: (id: number, action: string) => Promise<void>;
  hideWindow: () => Promise<void>;
}

const DEFAULT_SETTINGS: AppSettings = {
  language: "fa",
  theme: "dark",
  shortcut: "Alt+V",
  max_history: 500,
  auto_delete_days: 30,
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

export const useClipStore = create<ClipState>((set, get) => ({
  items: [],
  searchQuery: "",
  activeFilter: "all",
  selectedIndex: 0,
  incognito: false,
  settings: DEFAULT_SETTINGS,
  isSettingsOpen: false,
  isActionsOpen: false,
  toastMessage: null,

  setSearchQuery: (searchQuery) => set({ searchQuery, selectedIndex: 0 }),
  setActiveFilter: (activeFilter) => set({ activeFilter, selectedIndex: 0 }),
  setSelectedIndex: (selectedIndex) => set({ selectedIndex }),
  setSettingsOpen: (isSettingsOpen) => set({ isSettingsOpen }),
  setActionsOpen: (isActionsOpen) => set({ isActionsOpen }),
  showToast: (msg) => {
    set({ toastMessage: msg });
    setTimeout(() => {
      if (get().toastMessage === msg) {
        set({ toastMessage: null });
      }
    }, 2500);
  },

  fetchItems: async () => {
    try {
      const items = await invoke<ClipboardItem[]>("get_items", { limit: 200 });
      set({ items });
    } catch {}
  },

  fetchSettings: async () => {
    try {
      const settings = await invoke<AppSettings>("get_settings");
      const incognito = await invoke<boolean>("get_incognito");
      applyThemeAndDirection(settings);
      set({ settings, incognito });
    } catch {}
  },

  saveSettings: async (settings) => {
    const oldShortcut = get().settings.shortcut;
    try {
      await invoke("save_settings", { settings });
      if (oldShortcut !== settings.shortcut) {
        await invoke("update_shortcut", {
          oldShortcut,
          newShortcut: settings.shortcut,
        });
      }
    } catch {}
    applyThemeAndDirection(settings);
    set({ settings });
  },

  togglePin: async (id) => {
    try {
      await invoke("toggle_pin", { id });
      await get().fetchItems();
    } catch {}
  },

  deleteItem: async (id) => {
    try {
      await invoke("delete_item", { id });
      await get().fetchItems();
    } catch {}
  },

  panicWipe: async () => {
    try {
      await invoke("panic_wipe");
      set({ items: [], selectedIndex: 0 });
    } catch {}
  },

  pasteItem: async (content, autoPaste = true) => {
    try {
      await invoke("paste_item", { content, autoPaste });
    } catch {
      await navigator.clipboard?.writeText(content);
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

  transformItemInPlace: async (id, action) => {
    const updated = await invoke<ClipboardItem>("transform_clipboard_item", {
      id,
      action,
    });
    set((state) => ({
      items: state.items.map((it) => (it.id === id ? updated : it)),
    }));
    const msg =
      get().settings.language === "fa"
        ? "تغییرات اعمال و کپی شد! ✨"
        : "Transformed & copied to clipboard! ✨";
    get().showToast(msg);
  },

  hideWindow: async () => {
    try {
      await invoke("close_main_window");
    } catch {}
  },
}));
