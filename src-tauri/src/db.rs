use crate::crypto::CryptoManager;
use crate::models::{AppSettings, ClipboardItem, ContentCategory};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
    crypto: CryptoManager,
}

impl Database {
    pub fn init(app_data_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&app_data_dir)
            .map_err(|e| format!("Failed to create app data dir: {}", e))?;

        let db_path = app_data_dir.join("zeroclip.db");
        let conn = Connection::open(db_path)
            .map_err(|e| format!("Failed to open SQLite DB: {}", e))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS clipboard_items (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 encrypted_content TEXT NOT NULL,
                 content_hash TEXT NOT NULL UNIQUE,
                 category TEXT NOT NULL,
                 is_pinned INTEGER NOT NULL DEFAULT 0,
                 metadata TEXT,
                 expires_at INTEGER,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_updated_at ON clipboard_items(updated_at DESC);
             CREATE INDEX IF NOT EXISTS idx_expires_at ON clipboard_items(expires_at);
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );",
        )
        .map_err(|e| format!("Failed to initialize tables: {}", e))?;

        let crypto = CryptoManager::init()?;

        Ok(Self {
            conn: Mutex::new(conn),
            crypto,
        })
    }

    pub fn upsert_item(
        &self,
        content: &str,
        content_hash: &str,
        category: &ContentCategory,
        metadata: Option<&str>,
        expires_at: Option<i64>,
        max_history: i64,
    ) -> Result<ClipboardItem, String> {
        let now = Utc::now().timestamp();
        let encrypted = self.crypto.encrypt(content)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO clipboard_items (encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?6)
             ON CONFLICT(content_hash) DO UPDATE SET
                 updated_at = excluded.updated_at,
                 expires_at = excluded.expires_at",
            params![
                encrypted,
                content_hash,
                category.as_str(),
                metadata,
                expires_at,
                now
            ],
        )
        .map_err(|e| format!("Upsert error: {}", e))?;

        // Enforce max_history for unpinned items
        conn.execute(
            "DELETE FROM clipboard_items WHERE is_pinned = 0 AND id NOT IN (
                SELECT id FROM clipboard_items WHERE is_pinned = 0 ORDER BY updated_at DESC LIMIT ?1
            )",
            params![max_history],
        )
        .ok();

        let id = conn.last_insert_rowid();
        Ok(ClipboardItem {
            id,
            content: content.to_string(),
            content_hash: content_hash.to_string(),
            category: category.clone(),
            is_pinned: false,
            metadata: metadata.map(|s| s.to_string()),
            expires_at,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn get_items(&self, limit: i64) -> Result<Vec<ClipboardItem>, String> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        // Clean up expired OTP/passwords first
        conn.execute(
            "DELETE FROM clipboard_items WHERE expires_at IS NOT NULL AND expires_at <= ?1",
            params![now],
        )
        .ok();

        let mut stmt = conn
            .prepare(
                "SELECT id, encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
                 FROM clipboard_items
                 ORDER BY is_pinned DESC, updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![limit], |row| {
                let encrypted: String = row.get(1)?;
                let content = self
                    .crypto
                    .decrypt(&encrypted)
                    .unwrap_or_else(|_| "[Decryption Error]".to_string());
                let cat_str: String = row.get(3)?;
                Ok(ClipboardItem {
                    id: row.get(0)?,
                    content,
                    content_hash: row.get(2)?,
                    category: ContentCategory::parse_category(&cat_str),
                    is_pinned: row.get::<_, i64>(4)? != 0,
                    metadata: row.get(5)?,
                    expires_at: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for r in rows {
            if let Ok(item) = r {
                items.push(item);
            }
        }
        Ok(items)
    }

    pub fn get_item_by_id(&self, id: i64) -> Result<ClipboardItem, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT id, encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
             FROM clipboard_items WHERE id = ?1",
            params![id],
            |row| {
                let encrypted: String = row.get(1)?;
                let content = self
                    .crypto
                    .decrypt(&encrypted)
                    .unwrap_or_else(|_| "[Decryption Error]".to_string());
                let cat_str: String = row.get(3)?;
                Ok(ClipboardItem {
                    id: row.get(0)?,
                    content,
                    content_hash: row.get(2)?,
                    category: ContentCategory::parse_category(&cat_str),
                    is_pinned: row.get::<_, i64>(4)? != 0,
                    metadata: row.get(5)?,
                    expires_at: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            },
        )
        .map_err(|e| format!("Item not found: {}", e))
    }

    pub fn update_item_in_place(
        &self,
        id: i64,
        new_content: &str,
        new_hash: &str,
    ) -> Result<ClipboardItem, String> {
        let now = Utc::now().timestamp();
        let encrypted = self.crypto.encrypt(new_content)?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE clipboard_items SET encrypted_content = ?1, content_hash = ?2, updated_at = ?3 WHERE id = ?4",
            params![encrypted, new_hash, now, id],
        )
        .map_err(|e| format!("Failed to update item in-place: {}", e))?;
        drop(conn);
        self.get_item_by_id(id)
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE clipboard_items SET is_pinned = CASE WHEN is_pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;

        let pinned: i64 = conn
            .query_row(
                "SELECT is_pinned FROM clipboard_items WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        Ok(pinned != 0)
    }

    pub fn delete_item(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_all(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM clipboard_items", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_settings(&self) -> AppSettings {
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return AppSettings::default(),
        };
        let res: Result<String, _> = conn.query_row(
            "SELECT value FROM settings WHERE key = 'app_settings'",
            [],
            |row| row.get(0),
        );
        match res {
            Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
            Err(_) => AppSettings::default(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}
