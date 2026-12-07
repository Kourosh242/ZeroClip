import { useState } from "react";
import { Search, Ghost, Settings, Flame, Languages, X } from "lucide-react";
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
    hideWindow,
    showToast,
  } = useClipStore();

  const [confirmPanic, setConfirmPanic] = useState(false);

  const toggleLanguage = () => {
    const nextLang = settings.language === "fa" ? "en" : "fa";
    saveSettings({ ...settings, language: nextLang });
  };

  const handleConfirmPanic = async () => {
    setConfirmPanic(false);
    try {
      await panicWipe();
      showToast(
        settings.language === "fa"
          ? "تمام تاریخچه پاکسازی شد! 🔥"
          : "All history wiped! 🔥"
      );
    } catch (err) {
      // Never claim the history was wiped when the backend refused/failed.
      showToast(
        settings.language === "fa"
          ? `پاکسازی انجام نشد: ${String(err)}`
          : `Wipe failed: ${String(err)}`
      );
    }
  };

  return (
    <>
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
            onMouseDown={(e) => {
              e.preventDefault();
              e.stopPropagation();
            }}
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              toggleIncognito();
            }}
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
            onMouseDown={(e) => {
              e.preventDefault();
              e.stopPropagation();
            }}
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              toggleLanguage();
            }}
            title="FA / EN"
            className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
          >
            <Languages className="h-4 w-4" />
          </button>
          <button
            onMouseDown={(e) => {
              e.preventDefault();
              e.stopPropagation();
            }}
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setConfirmPanic(true);
            }}
            title={t("panicWipe")}
            className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-rose-500/20 hover:text-rose-500 dark:hover:text-rose-400 transition-colors"
          >
            <Flame className="h-4 w-4" />
          </button>
          <button
            onMouseDown={(e) => {
              e.preventDefault();
              e.stopPropagation();
            }}
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setSettingsOpen(true);
            }}
            title={t("settings")}
            className="rounded-lg p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-200 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100 transition-colors"
          >
            <Settings className="h-4 w-4" />
          </button>

          <div className="mx-1 h-4 w-px bg-zinc-200 dark:bg-zinc-800" />

          {/* Close Button (Always LTR) */}
          <div dir="ltr" className="flex items-center">
            <button
              onMouseDown={(e) => {
                e.preventDefault();
                e.stopPropagation();
              }}
              onClick={(e) => {
                e.preventDefault();
                e.stopPropagation();
                hideWindow();
              }}
              title={
                settings.language === "fa"
                  ? "بستن پنجره (اجرا در پس‌زمینه)"
                  : "Close to System Tray"
              }
              className="rounded-md p-1.5 text-zinc-500 dark:text-zinc-400 hover:bg-red-500 hover:text-white transition-colors"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* In-App Confirmation Modal for Panic Wipe (No native window.confirm) */}
      {confirmPanic && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 dark:bg-black/60 backdrop-blur-sm p-4"
          onClick={(e) => {
            e.stopPropagation();
            setConfirmPanic(false);
          }}
        >
          <div
            className="w-full max-w-sm rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-4 shadow-2xl text-zinc-900 dark:text-zinc-100"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2 text-rose-500 font-semibold text-sm mb-2">
              <Flame className="h-4 w-4" />
              <span>{t("panicWipe")}</span>
            </div>
            <p className="text-xs text-zinc-600 dark:text-zinc-400 leading-relaxed mb-4">
              {t("panicConfirm")}
            </p>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => setConfirmPanic(false)}
                className="rounded-lg px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800"
              >
                {t("settingsModal.close")}
              </button>
              <button
                onClick={handleConfirmPanic}
                className="rounded-lg bg-rose-500 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-600"
              >
                {t("panicWipe")}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
