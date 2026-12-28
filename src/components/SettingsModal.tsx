import { useEffect, useState } from "react";
import { X, RefreshCw, Shield, Sliders, Info, Download, Github, User } from "lucide-react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useClipStore } from "../store/useClipStore";
import { errorMessage } from "../utils/errors";
import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import { AppSettings, UpdateCheckResult } from "../types";
import { shortcutFromEvent } from "../utils/lockdown";
import { useAppVersion } from "../utils/version";
import { BackupSection } from "./BackupSection";

export function SettingsModal() {
  const { t } = useTranslation();
  const version = useAppVersion();
  const settings = useClipStore((s) => s.settings);
  const saveSettings = useClipStore((s) => s.saveSettings);
  const setSettingsOpen = useClipStore((s) => s.setSettingsOpen);
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [excludedText, setExcludedText] = useState(settings.excluded_apps.join(", "));
  const [autostart, setAutostart] = useState(false);
  const [initialAutostart, setInitialAutostart] = useState<boolean | null>(null);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string>("");
  const [checking, setChecking] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<number>(0);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    listen<{ percent: number }>("update-download-progress", (e) => {
      setProgress(Math.round(e.payload.percent));
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Show the REAL autostart state (it used to start unchecked, so pressing Save
  // silently turned autostart off).
  useEffect(() => {
    isEnabled()
      .then((on) => {
        setAutostart(on);
        setInitialAutostart(on);
      })
      .catch(() => {});
  }, []);

  const handleShortcutKey = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    // Plain Tab / Esc keep their normal meaning, or the box traps the keyboard.
    if ((e.key === "Tab" || e.key === "Escape") && !e.ctrlKey && !e.altKey && !e.metaKey) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    const combo = shortcutFromEvent(e.nativeEvent);
    if (combo) setDraft((d) => ({ ...d, shortcut: combo }));
  };

  const openProjectLink = (target: "source" | "author") => {
    invoke("open_project_link", { target }).catch((err) => setUpdateError(errorMessage(err)));
  };

  const handleSave = async () => {
    const saved = await saveSettings({
      ...draft,
      excluded_apps: excludedText
        .split(/[,،;؛]/)
        .map((a) => a.trim())
        .filter((a) => a.length > 0),
    });
    // The toast says why; the dialog stays open with what was typed.
    if (!saved) return;
    // Only touch autostart when the user actually changed it.
    if (initialAutostart !== null && autostart !== initialAutostart) {
      try {
        if (autostart) {
          await enable();
        } else {
          await disable();
        }
      } catch (err) {
        // Do not close the dialog on a silent failure: the user would believe the
        // "start with Windows" switch was saved when it was not.
        setUpdateError(
          settings.language === "fa"
            ? `ذخیرهٔ اجرای خودکار ناموفق بود: ${errorMessage(err)}`
            : `Could not save "start with Windows": ${errorMessage(err)}`
        );
        return;
      }
    }
    setSettingsOpen(false);
  };

  const handleCheckUpdate = async () => {
    setChecking(true);
    setUpdateError("");
    setUpdateResult(null);
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates_smart");
      setUpdateResult(res);
    } catch (err) {
      setUpdateError(errorMessage(err));
    } finally {
      setChecking(false);
    }
  };

  const handleDownloadInstall = async () => {
    if (!updateResult?.asset_ready) return;
    setDownloading(true);
    setProgress(0);
    try {
      await invoke("download_and_install_update");
    } catch (err) {
      setUpdateError(errorMessage(err));
      setDownloading(false);
      // The pending update was consumed by the failed attempt. Ask the feed
      // again so a second click does not fail with "no update has been checked".
      try {
        const res = await invoke<UpdateCheckResult>("check_for_updates_smart");
        setUpdateResult(res);
      } catch {
        // Keep the original download error, which is the one that matters.
      }
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 dark:bg-black/70 backdrop-blur-sm p-4"
      onClick={() => setSettingsOpen(false)}
    >
      <div
        className="w-full max-w-lg rounded-2xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-[#09090B] p-5 shadow-2xl text-zinc-900 dark:text-zinc-100"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between border-b border-zinc-200 dark:border-zinc-800 pb-3">
          <h2 className="text-base font-bold text-emerald-600 dark:text-emerald-400">
            {t("settingsModal.title")}
          </h2>
          <button
            onClick={() => setSettingsOpen(false)}
            className="rounded-lg p-1 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800 hover:text-zinc-900 dark:hover:text-zinc-100"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-[360px] space-y-5 overflow-y-auto pr-1 text-xs">
          {/* General */}
          <section className="space-y-3">
            <div className="flex items-center gap-2 font-semibold text-zinc-700 dark:text-zinc-300">
              <Sliders className="h-3.5 w-3.5 text-emerald-500 dark:text-emerald-400" />
              <span>{t("settingsModal.general")}</span>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                  {t("settingsModal.language")}
                </label>
                <select
                  value={draft.language}
                  onChange={(e) =>
                    setDraft({ ...draft, language: e.target.value as "fa" | "en" })
                  }
                  className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 text-zinc-900 dark:text-zinc-100"
                >
                  <option value="fa">فارسی (Persian)</option>
                  <option value="en">English</option>
                </select>
              </div>

              <div>
                <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                  {t("settingsModal.theme")}
                </label>
                <select
                  value={draft.theme}
                  onChange={(e) =>
                    setDraft({ ...draft, theme: e.target.value as "dark" | "light" })
                  }
                  className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 text-zinc-900 dark:text-zinc-100"
                >
                  <option value="dark">{t("settingsModal.dark")}</option>
                  <option value="light">{t("settingsModal.light")}</option>
                </select>
              </div>
            </div>

            <div>
              <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                {t("settingsModal.shortcut")}
              </label>
              <input
                type="text"
                readOnly
                data-shortcut-capture="1"
                value={draft.shortcut}
                onKeyDown={handleShortcutKey}
                className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 font-mono text-zinc-900 dark:text-zinc-100"
              />
              <p className="mt-1 text-[10px] text-zinc-500">
                {t("settingsModal.shortcutHint")}
              </p>
            </div>

            <label className="flex items-center gap-2 text-zinc-700 dark:text-zinc-300 cursor-pointer">
              <input
                type="checkbox"
                checked={autostart}
                onChange={(e) => setAutostart(e.target.checked)}
                className="rounded border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 text-emerald-500"
              />
              <span>{t("settingsModal.autostart")}</span>
            </label>
          </section>

          {/* Security */}
          <section className="space-y-3 border-t border-zinc-200 dark:border-zinc-800 pt-3">
            <div className="flex items-center gap-2 font-semibold text-zinc-700 dark:text-zinc-300">
              <Shield className="h-3.5 w-3.5 text-cyan-500 dark:text-cyan-400" />
              <span>{t("settingsModal.security")}</span>
            </div>

            <label className="flex items-center gap-2 text-zinc-700 dark:text-zinc-300 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.auto_burn_enabled}
                onChange={(e) =>
                  setDraft({ ...draft, auto_burn_enabled: e.target.checked })
                }
                className="rounded border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 text-emerald-500"
              />
              <span>{t("settingsModal.autoBurn")}</span>
            </label>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                  {t("settingsModal.autoBurnSeconds")}
                </label>
                <input
                  type="number"
                  value={draft.auto_burn_seconds}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      auto_burn_seconds: Number(e.target.value),
                    })
                  }
                  className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 text-zinc-900 dark:text-zinc-100"
                />
              </div>
              <div>
                <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                  {t("settingsModal.maxHistory")}
                </label>
                <select
                  value={draft.max_history}
                  onChange={(e) =>
                    setDraft({ ...draft, max_history: Number(e.target.value) })
                  }
                  className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 text-zinc-900 dark:text-zinc-100"
                >
                  <option value={100}>100</option>
                  <option value={500}>500</option>
                  <option value={1000}>1000</option>
                  <option value={5000}>5000</option>
                  {/* An imported backup can raise the limit above the presets. */}
                  {![100, 500, 1000, 5000].includes(draft.max_history) && (
                    <option value={draft.max_history}>{draft.max_history}</option>
                  )}
                </select>
              </div>
            </div>

            <div>
              <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                {t("settingsModal.autoDeleteDays")}
              </label>
              <input
                type="number"
                min={0}
                value={draft.auto_delete_days}
                onChange={(e) =>
                  setDraft({ ...draft, auto_delete_days: Number(e.target.value) })
                }
                className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 text-zinc-900 dark:text-zinc-100"
              />
            </div>

            <div>
              <label className="mb-1 block text-zinc-500 dark:text-zinc-400">
                {t("settingsModal.excludedApps")}
              </label>
              <input
                type="text"
                dir="ltr"
                value={excludedText}
                onChange={(e) => setExcludedText(e.target.value)}
                className="w-full rounded-lg border border-zinc-300 dark:border-zinc-700 bg-zinc-100 dark:bg-zinc-900 px-2.5 py-1.5 font-mono text-zinc-900 dark:text-zinc-100"
              />
              <p className="mt-1 text-[10px] text-zinc-500">
                {t("settingsModal.excludedAppsHint")}
              </p>
            </div>
          </section>

          <BackupSection
            onImported={(maxHistory) =>
              // Saving the form afterwards must not shrink the raised limit.
              setDraft((d) => ({ ...d, max_history: maxHistory }))
            }
          />

          {/* About & Smart Updater */}
          <section className="space-y-3 border-t border-zinc-200 dark:border-zinc-800 pt-3">
            <div className="flex items-center gap-2 font-semibold text-zinc-700 dark:text-zinc-300">
              <Info className="h-3.5 w-3.5 text-emerald-500 dark:text-emerald-400" />
              <span>{t("settingsModal.about")}</span>
            </div>
            <div className="flex items-center justify-between rounded-xl border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-900/60 p-3">
              <div>
                <p className="font-semibold text-zinc-900 dark:text-zinc-200">
                  ZeroClip v{version}
                </p>
              </div>
              <button
                onClick={handleCheckUpdate}
                disabled={checking || downloading}
                className="flex items-center gap-1.5 rounded-lg bg-emerald-500/15 px-3 py-1.5 text-emerald-600 dark:text-emerald-400 hover:bg-emerald-500/25 disabled:opacity-50"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${checking ? "animate-spin" : ""}`}
                />
                <span>{t("settingsModal.checkUpdate")}</span>
              </button>
            </div>

            {updateError && (
              <p className="text-[11px] text-rose-500">{updateError}</p>
            )}

            {updateResult && !updateResult.has_update && (
              <p className="text-[11px] text-emerald-600 dark:text-emerald-400">
                {t("settingsModal.upToDate", { version })} ({updateResult.arch})
              </p>
            )}

            {updateResult && updateResult.has_update && (
              <div className="space-y-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3">
                <div className="flex items-center justify-between">
                  <span className="font-semibold text-emerald-600 dark:text-emerald-400">
                    {t("settingsModal.updateAvailable")} (v{updateResult.current_version} ➔ v{updateResult.latest_version})
                  </span>
                  <span className="rounded bg-zinc-200 dark:bg-zinc-800 px-2 py-0.5 font-mono text-[10px] text-zinc-700 dark:text-zinc-300">
                    {updateResult.arch}
                  </span>
                </div>
                <p className="text-[10px] text-zinc-500">
                  {t("settingsModal.verifyNote")}
                </p>
                {!updateResult.asset_ready && (
                  <p className="text-[11px] text-amber-500">
                    {t("settingsModal.updateNotReady")}
                  </p>
                )}
                {downloading ? (
                  <div className="space-y-1">
                    <div className="h-2 w-full overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
                      <div
                        className="h-full bg-emerald-500 transition-all"
                        style={{ width: `${progress}%` }}
                      />
                    </div>
                    <p className="text-right font-mono text-[10px] text-emerald-500">
                      {progress}%
                    </p>
                  </div>
                ) : (
                  updateResult.asset_ready && (
                    <button
                      onClick={handleDownloadInstall}
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-emerald-500 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
                    >
                      <Download className="h-3.5 w-3.5" />
                      <span>{t("settingsModal.downloadInstall")}</span>
                    </button>
                  )
                )}
              </div>
            )}

            <div className="overflow-hidden rounded-xl border border-zinc-200 dark:border-zinc-800">
              <button
                type="button"
                onClick={() => openProjectLink("source")}
                className="flex w-full items-center justify-between gap-2 p-3 text-start hover:bg-zinc-100 dark:hover:bg-zinc-800"
              >
                <span className="flex items-center gap-2 font-semibold">
                  <Github className="h-3.5 w-3.5 text-emerald-500" />
                  {t("settingsModal.sourceCode")}
                </span>
                <span dir="ltr" className="truncate text-[11px] text-zinc-500">
                  github.com/Kourosh242/ZeroClip
                </span>
              </button>
              <button
                type="button"
                onClick={() => openProjectLink("author")}
                className="flex w-full items-center justify-between gap-2 border-t border-zinc-200 dark:border-zinc-800 p-3 text-start hover:bg-zinc-100 dark:hover:bg-zinc-800"
              >
                <span className="flex items-center gap-2 font-semibold">
                  <User className="h-3.5 w-3.5 text-emerald-500" />
                  {t("settingsModal.author")}
                </span>
                <span dir="ltr" className="truncate text-[11px] text-zinc-500">
                  github.com/Kourosh242
                </span>
              </button>
            </div>
          </section>
        </div>

        <div className="mt-4 flex justify-end gap-2 border-t border-zinc-200 dark:border-zinc-800 pt-3">
          <button
            onClick={() => setSettingsOpen(false)}
            className="rounded-lg px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          >
            {t("settingsModal.close")}
          </button>
          <button
            onClick={handleSave}
            className="rounded-lg bg-emerald-500 px-4 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
          >
            {t("settingsModal.save")}
          </button>
        </div>
      </div>
    </div>
  );
}
