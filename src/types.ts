export type ContentCategory =
  | "text"
  | "code"
  | "link"
  | "color"
  | "bank_card"
  | "json_jwt"
  | "image"
  | "sensitive_otp"
  | "files";

export interface BankInfo {
  bin: string;
  name_en: string;
  name_fa: string;
  color: string;
  formatted_card: string;
  raw_card: string;
  is_sheba: boolean;
}

export interface ClipboardItem {
  id: number;
  content: string;
  content_hash: string;
  category: ContentCategory;
  is_pinned: boolean;
  metadata?: string | null;
  expires_at?: number | null;
  is_dangerous?: boolean;
  created_at: number;
  updated_at: number;
}

export interface AppSettings {
  language: "fa" | "en";
  theme: "dark" | "light";
  shortcut: string;
  max_history: number;
  auto_delete_days: number;
  auto_burn_enabled: boolean;
  auto_burn_seconds: number;
  excluded_apps: string[];
  privacy_blur: boolean;
}

export type FilterCategory =
  | "all"
  | "pinned"
  | "text"
  | "bank_card"
  | "code"
  | "link"
  | "color"
  | "json_jwt"
  | "image"
  | "files";

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  asset_ready: boolean;
  arch: string;
  asset_name?: string | null;
  release_notes?: string | null;
  html_url: string;
}
