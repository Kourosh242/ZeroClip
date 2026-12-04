import { Search, Ghost, Settings, Flame, Languages, Minus, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useClipStore } from "../store/useClipStore";

export function SpotlightHeader() {
  const { t } = useTranslation();
  const {
    searchQuery,
    setSearchQuery,
    incognito,
    toggleIncognito,
    setSettingsOpen,
    panicWipe,
    settings,
    saveSettings,
    hideWindow,
  } = useClipStore();

  const handlePanic = () => {
    if (window.confirm(t("panicConfirm"))) {
      panicWipe();
    }
  };

  const toggleLanguage = () => {
    const nextLang = settings.language === "fa" ? "en" : "fa";
    saveSettings({ ...settings, language: nextLang });
  };

  const handleMinimize = async () => {
    try {
      await getCurrentWindow().minimize();
    } catch {}
  };

  return (
    <div
      data-tauri-drag-region
      className="flex items-center gap-2 border-b border-zinc-200 dark:border-zinc-800/80 px-4 py-3 select-none"
    >
      <Search className="h-4 w-4 shrink-0 text-emerald-500" />
      <input
        id="zeroclip-search-input"
        type="text"
        autoFocus
        value={searchQuery}
        onChange={(e) => setSearchQuery(e.target.value)}
        placeholder={t("searchPlaceholder")}
        className="w-full bg-transparent text-sm text-zinc-900 dark:text-zinc-100 placeholder-zinc-400 dark:placeholder-zinc-500 focus:outline-none"
      />
      <div className="flex items-center gap-1 shrink-0">
        <button
          onClick={toggleIncognito}
          title={t("ghostMode")}
          className={`rounded-lg p-1.5 transition-colors ${
            incognito
              ? "bg-amber-500/20 text-amber-500 dark:text-amber-400"
              : "text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100"
          }`}
        >
          <Ghost className="h-4 w-4" />
        </button>
        <button
          onClick={toggleLanguage}
          title="FA / EN"
          className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
        >
          <Languages className="h-4 w-4" />
        </button>
        <button
          onClick={handlePanic}
          title={t("panicWipe")}
          className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-rose-500/20 hover:text-rose-500 dark:hover:text-rose-400 transition-colors"
        >
          <Flame className="h-4 w-4" />
        </button>
        <button
          onClick={() => setSettingsOpen(true)}
          title={t("settings")}
          className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
        >
          <Settings className="h-4 w-4" />
        </button>

        <div className="mx-1 h-4 w-px bg-zinc-200 dark:bg-zinc-800" />

        {/* Window Controls (Always LTR order) */}
        <div dir="ltr" className="flex items-center gap-0.5">
          <button
            onClick={handleMinimize}
            title="Minimize"
            className="rounded-md p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={hideWindow}
            title={settings.language === "fa" ? "بستن پنجره (اجرا در پس‌زمینه)" : "Close to System Tray"}
            className="rounded-md p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-red-500 hover:text-white transition-colors"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}
