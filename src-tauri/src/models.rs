use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContentCategory {
    Text,
    Code,
    Link,
    Color,
    BankCard,
    JsonJwt,
    Image,
    SensitiveOtp,
    Files,
}

impl ContentCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentCategory::Text => "text",
            ContentCategory::Code => "code",
            ContentCategory::Link => "link",
            ContentCategory::Color => "color",
            ContentCategory::BankCard => "bank_card",
            ContentCategory::JsonJwt => "json_jwt",
            ContentCategory::Image => "image",
            ContentCategory::SensitiveOtp => "sensitive_otp",
            ContentCategory::Files => "files",
        }
    }

    pub fn parse_category(s: &str) -> Self {
        match s {
            "code" => ContentCategory::Code,
            "link" => ContentCategory::Link,
            "color" => ContentCategory::Color,
            "bank_card" => ContentCategory::BankCard,
            "json_jwt" => ContentCategory::JsonJwt,
            "image" => ContentCategory::Image,
            "sensitive_otp" => ContentCategory::SensitiveOtp,
            "files" => ContentCategory::Files,
            _ => ContentCategory::Text,
        }
    }
}

/// True when `metadata` flags a text as derived from a secret. The flag lives
/// next to whatever else the metadata holds (card details, JSON kind, ...).
pub fn metadata_is_sensitive(metadata: Option<&str>) -> bool {
    metadata
        .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
        .is_some_and(|v| v.get("sensitive") == Some(&serde_json::Value::Bool(true)))
}

/// A JSON Web Token is a sign-in credential, although it is listed as JSON.
pub fn metadata_is_jwt(metadata: Option<&str>) -> bool {
    metadata
        .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
        .is_some_and(|v| v.get("kind").and_then(|k| k.as_str()) == Some("jwt"))
}

/// Adds the secret flag without losing what `metadata` already holds.
pub fn mark_sensitive(metadata: Option<&str>) -> String {
    let mut map = metadata
        .and_then(|m| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(m).ok())
        .unwrap_or_default();
    map.insert("sensitive".to_string(), serde_json::Value::Bool(true));
    serde_json::Value::Object(map).to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankInfo {
    pub bin: String,
    pub name_en: String,
    pub name_fa: String,
    pub color: String,
    pub formatted_card: String,
    pub raw_card: String,
    pub is_sheba: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: i64,
    pub content: String,
    pub content_hash: String,
    pub category: ContentCategory,
    /// The full text looks like a command that could harm the PC.
    #[serde(default)]
    pub is_dangerous: bool,
    pub is_pinned: bool,
    pub metadata: Option<String>,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Settings are stored as JSON in SQLite and read with `serde_json::from_str(..)
/// .unwrap_or_default()`. Without `#[serde(default)]` a single missing field (any
/// field added in a later version, or a partially written row) makes the whole
/// parse fail and silently resets *every* setting: language, shortcut, excluded
/// apps, history limits. With it, unknown/missing fields fall back one by one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub theme: String,
    pub shortcut: String,
    pub max_history: i64,
    pub auto_delete_days: i64,
    pub auto_burn_enabled: bool,
    pub auto_burn_seconds: i64,
    pub excluded_apps: Vec<String>,
    /// Screen-share mode: sensitive cards are blurred.
    pub privacy_blur: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "fa".to_string(),
            theme: "dark".to_string(),
            shortcut: "Alt+V".to_string(),
            max_history: 500,
            auto_delete_days: 0,
            auto_burn_enabled: true,
            auto_burn_seconds: 60,
            excluded_apps: vec![
                "KeePass.exe".to_string(),
                "1Password.exe".to_string(),
                "Bitwarden.exe".to_string(),
            ],
            privacy_blur: false,
        }
    }
}
