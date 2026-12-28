import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { useClipStore } from "../store/useClipStore";
import { errorMessage } from "../utils/errors";

const MIN_PASSWORD = 8;

/** Password-protected export and import of the history. */
export function BackupSection({ onImported }: { onImported: (maxHistory: number) => void }) {
  const { t } = useTranslation();
  const showToast = useClipStore((s) => s.showToast);
  const fetchItems = useClipStore((s) => s.fetchItems);
  const fetchSettings = useClipStore((s) => s.fetchSettings);
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [pinnedOnly, setPinnedOnly] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const run = async (job: () => Promise<string | null>) => {
    setBusy(true);
    setMessage(null);
    try {
      const text = await job();
      // null: the file dialog was cancelled.
      if (text) {
        setMessage({ ok: true, text });
        setPassword("");
        setRepeat("");
        showToast(text);
      }
    } catch (err) {
      setMessage({ ok: false, text: `${t("toast.error")} ${errorMessage(err)}` });
    } finally {
      setBusy(false);
    }
  };

  const exportNow = () => {
    if (password.length < MIN_PASSWORD) {
      setMessage({ ok: false, text: t("backup.tooShort") });
      return;
    }
    if (password !== repeat) {
      setMessage({ ok: false, text: t("backup.mismatch") });
      return;
    }
    void run(async () => {
      const res = await invoke<{ path: string; count: number; left_out: number } | null>("export_backup", {
        password,
        pinnedOnly,
      });
      if (!res) return null;
      const saved = t("backup.exported", { count: res.count });
      return res.left_out > 0 ? `${saved}. ${t("backup.leftOut", { count: res.left_out })}` : saved;
    });
  };

  const importNow = () => {
    if (!password) {
      setMessage({ ok: false, text: t("backup.needPassword") });
      return;
    }
    void run(async () => {
      const res = await invoke<{ added: number; skipped: number; max_history: number } | null>(
        "import_backup",
        { password }
      );
      if (!res) return null;
      onImported(res.max_history);
      await fetchSettings();
      await fetchItems();
      return t("backup.imported", { added: res.added, skipped: res.skipped });
    });
  };

  const input =
    "w-full rounded-lg border border-zinc-200 dark:border-zinc-800 bg-zinc-50 dark:bg-zinc-900 px-2 py-1.5 text-xs focus:border-emerald-500 focus:outline-none";
  const button =
    "flex-1 rounded-lg border border-zinc-300 dark:border-zinc-700 px-3 py-1.5 text-xs font-medium hover:bg-zinc-100 dark:hover:bg-zinc-800 disabled:opacity-40";

  return (
    <div className="space-y-2 rounded-xl border border-zinc-200 dark:border-zinc-800 p-3">
      <div className="text-xs font-semibold">{t("backup.title")}</div>
      <p className="text-[11px] leading-relaxed text-zinc-500">{t("backup.help")}</p>
      <input
        type="password"
        value={password}
        onChange={(e) => setPassword(e.target.value)}
        placeholder={t("backup.password")}
        autoComplete="new-password"
        className={input}
      />
      <input
        type="password"
        value={repeat}
        onChange={(e) => setRepeat(e.target.value)}
        placeholder={t("backup.repeat")}
        autoComplete="new-password"
        className={input}
      />
      <label className="flex items-center gap-2 text-[11px] text-zinc-500">
        <input
          type="checkbox"
          checked={pinnedOnly}
          onChange={(e) => setPinnedOnly(e.target.checked)}
        />
        {t("backup.pinnedOnly")}
      </label>
      <div className="flex gap-2">
        <button type="button" onClick={exportNow} disabled={busy} className={button}>
          {t("backup.export")}
        </button>
        <button type="button" onClick={importNow} disabled={busy} className={button}>
          {t("backup.import")}
        </button>
      </div>
      {busy && <p className="text-[11px] text-zinc-500">{t("backup.working")}</p>}
      {message && (
        <p className={`text-[11px] ${message.ok ? "text-emerald-500" : "text-rose-500"}`}>
          {message.text}
        </p>
      )}
    </div>
  );
}
