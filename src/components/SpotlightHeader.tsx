import { Search, Ghost, Settings, Flame, Languages } from "lucide-react";
import { useTranslation } from "react-i18next";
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

  return (
    <div className="flex items-center gap-2 border-b border-zinc-200 dark:border-zinc-800/80 px-4 py-3">
      <Search className="h-4 w-4 shrink-0 text-emerald-500" />
      <input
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
              ? "bg-amber-500/20 text-amber-400"
              : "text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100"
          }`}
        >
          <Ghost className="h-4 w-4" />
        </button>
        <button
          onClick={toggleLanguage}
          title="FA / EN"
          className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
        >
          <Languages className="h-4 w-4" />
        </button>
        <button
          onClick={handlePanic}
          title={t("panicWipe")}
          className="rounded-lg p-1.5 text-zinc-400 hover:bg-rose-500/20 hover:text-rose-400 transition-colors"
        >
          <Flame className="h-4 w-4" />
        </button>
        <button
          onClick={() => setSettingsOpen(true)}
          title={t("settings")}
          className="rounded-lg p-1.5 text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
        >
          <Settings className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
}
