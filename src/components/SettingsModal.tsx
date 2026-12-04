import { useEffect, useState } from "react";
import { X, RefreshCw, Shield, Sliders, Info, Download } from "lucide-react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { enable, disable } from "@tauri-apps/plugin-autostart";
import { useClipStore } from "../store/useClipStore";
import { AppSettings } from "../types";

interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  arch: string;
  asset_name?: string | null;
  download_url?: string | null;
  release_notes?: string | null;
  html_url: string;
}

export function SettingsModal() {
  const { t } = useTranslation();
  const { settings, saveSettings, setSettingsOpen } = useClipStore();
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [autostart, setAutostart] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string>("");
  const [checking, setChecking] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<number>(0);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<number>("update-download-progress", (e) => {
      setProgress(e.payload);
    }).then((fn) => (unlisten = fn));
    return () => {
      unlisten?.();
    };
  }, []);

  const handleSave = async () => {
    await saveSettings(draft);
    try {
      if (autostart) {
        await enable();
      } else {
        await disable();
      }
    } catch {}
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
      setUpdateError(String(err));
    } finally {
      setChecking(false);
    }
  };

  const handleDownloadInstall = async () => {
    if (!updateResult?.download_url || !updateResult?.asset_name) return;
    setDownloading(true);
    setProgress(0);
    try {
      await invoke("download_and_install_update", {
        downloadUrl: updateResult.download_url,
        assetName: updateResult.asset_name,
      });
    } catch (err) {
      setUpdateError(String(err));
      setDownloading(false);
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
                      auto_burn_seconds: Number(e.target.value) || 60,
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
                </select>
              </div>
            </div>
          </section>

          {/* About & Smart Updater */}
          <section className="space-y-3 border-t border-zinc-200 dark:border-zinc-800 pt-3">
            <div className="flex items-center gap-2 font-semibold text-zinc-700 dark:text-zinc-300">
              <Info className="h-3.5 w-3.5 text-emerald-500 dark:text-emerald-400" />
              <span>{t("settingsModal.about")}</span>
            </div>
            <div className="flex items-center justify-between rounded-xl border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-900/60 p-3">
              <div>
                <p className="font-semibold text-zinc-900 dark:text-zinc-200">
                  ZeroClip v1.1.0
                </p>
                <p className="text-[11px] text-zinc-500 dark:text-zinc-400">
                  github.com/Kourosh242/ZeroClip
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
                {t("settingsModal.upToDate")} ({updateResult.arch})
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
                  updateResult.download_url && (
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
