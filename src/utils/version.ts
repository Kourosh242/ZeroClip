import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

/** Only used until the real version is read from the app (and in non-Tauri previews). */
export const FALLBACK_VERSION = "1.4.0";

export function useAppVersion(): string {
  const [version, setVersion] = useState(FALLBACK_VERSION);
  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => {});
  }, []);
  return version;
}
