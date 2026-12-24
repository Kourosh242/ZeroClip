use crate::crypto::CryptoManager;
use crate::classifier;
use crate::images;
use crate::models::{AppSettings, ClipboardItem, ContentCategory};
use crate::persian::normalize_for_search;
use crate::rules;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

/// Text longer than this is truncated in list responses (the full text is only read
/// by Rust when it is pasted / transformed).
pub const PREVIEW_MAX_CHARS: usize = 2000;
const SCHEMA_VERSION: i64 = 3;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS clipboard_items (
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
    CREATE INDEX IF NOT EXISTS idx_pin_updated ON clipboard_items(is_pinned DESC, updated_at DESC);
    CREATE TABLE IF NOT EXISTS image_blobs (
        item_id INTEGER PRIMARY KEY REFERENCES clipboard_items(id) ON DELETE CASCADE,
        data BLOB NOT NULL
    );
    CREATE TABLE IF NOT EXISTS settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );";

pub struct Database {
    conn: Mutex<Connection>,
    crypto: CryptoManager,
    settings: RwLock<AppSettings>,
    /// The oldest rows cannot be decrypted with the current master key.
    history_unreadable: bool,
}

/// Suffix of the copy taken when the history cannot be decrypted.
const BACKUP_SUFFIX: &str = ".unreadable.bak";

/// `updated_at` is stored in seconds. Two items used within the same second would
/// tie (and the newer row id would win), so the stamp is kept strictly increasing.
/// The 60 s window stops a wrong system clock from sticking forever.
fn next_stamp(conn: &Connection) -> i64 {
    let now = Utc::now().timestamp();
    let newest: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(updated_at), 0) FROM clipboard_items",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if newest >= now && newest - now < 60 {
        newest + 1
    } else {
        now
    }
}

/// Moves the VACUUM result from the WAL into the database file, which then shrinks.
fn vacuum(conn: &Connection) {
    let _ = conn.execute_batch("VACUUM;");
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
}

pub fn truncate_preview(s: String) -> String {
    if s.chars().count() <= PREVIEW_MAX_CHARS {
        s
    } else {
        s.chars().take(PREVIEW_MAX_CHARS).collect()
    }
}

fn sqle(e: rusqlite::Error) -> String {
    e.to_string()
}

impl Database {
    pub fn init(app_data_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&app_data_dir)
            .map_err(|e| format!("Failed to create app data dir: {}", e))?;

        let db_path = app_data_dir.join("zeroclip.db");
        let conn = Connection::open(db_path)
            .map_err(|e| format!("Failed to open SQLite DB: {}", e))?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")
            .map_err(|e| format!("Failed to configure SQLite: {}", e))?;

        let crypto = CryptoManager::init()?;
        Self::with_parts(conn, crypto)
    }

    pub fn with_parts(conn: Connection, crypto: CryptoManager) -> Result<Self, String> {
        // secure_delete: freed pages are zeroed, so deleted rows do not linger in the file.
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;")
            .map_err(|e| format!("Failed to configure SQLite: {}", e))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("Failed to initialize tables: {}", e))?;

        let mut db = Self {
            conn: Mutex::new(conn),
            crypto,
            settings: RwLock::new(AppSettings::default()),
            history_unreadable: false,
        };
        // Before any migration: an old schema drops rows it cannot decrypt.
        db.history_unreadable = db.detect_unreadable_history();
        if db.history_unreadable {
            db.backup_unreadable_history();
        }
        let migrated = db.migrate()?;
        let mut loaded = db.load_settings_from_db();
        if let Ok(mut w) = db.settings.write() {
            *w = loaded.clone();
        }
        if migrated && loaded.auto_delete_days != 0 {
            // `auto_delete_days` was never enforced before v1.4.0. Do not suddenly delete
            // old history on upgrade: the user opts in from Settings.
            loaded.auto_delete_days = 0;
            let _ = db.save_settings(&loaded);
        }
        Ok(db)
    }

    // --------------------------------------------------------------- lost key

    /// True when there are rows and none of the oldest five can be decrypted,
    /// which means the key in Credential Manager is not the one that wrote them.
    fn detect_unreadable_history(&self) -> bool {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) =
            conn.prepare("SELECT encrypted_content FROM clipboard_items ORDER BY id LIMIT 5")
        else {
            return false;
        };
        let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
            return false;
        };
        let sample: Vec<String> = rows.filter_map(|r| r.ok()).collect();
        !sample.is_empty() && sample.iter().all(|enc| self.crypto.decrypt(enc).is_err())
    }

    fn backup_path(conn: &Connection) -> Option<PathBuf> {
        conn.path()
            .filter(|p| !p.is_empty())
            .map(|p| PathBuf::from(format!("{p}{BACKUP_SUFFIX}")))
    }

    /// Keeps a copy, so restoring the old key can still recover the history after
    /// the unreadable rows have been pruned. Never overwrites an earlier copy.
    fn backup_unreadable_history(&self) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Some(path) = Self::backup_path(&conn) else {
            return;
        };
        if path.exists() {
            return;
        }
        let _ = conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()]);
    }

    pub fn history_unreadable(&self) -> bool {
        self.history_unreadable
    }

    /// Panic wipe must not leave a second copy of the history behind.
    pub fn remove_backup(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        match Self::backup_path(&conn) {
            Some(path) if path.exists() => std::fs::remove_file(path)
                .map_err(|e| format!("Cannot delete the history backup: {e}")),
            _ => Ok(()),
        }
    }

    // ---------------------------------------------------------------- hashing

    pub fn content_hash(&self, text: &str) -> String {
        self.crypto.hmac_hex(&[b"txt", text.as_bytes()])
    }

    pub fn image_hash(&self, width: u32, height: u32, rgba: &[u8]) -> String {
        self.crypto
            .hmac_hex(&[b"img", &width.to_le_bytes(), &height.to_le_bytes(), rgba])
    }

    fn enc_meta(&self, meta: Option<&str>) -> Result<Option<String>, String> {
        match meta {
            Some(m) => Ok(Some(self.crypto.encrypt(m)?)),
            None => Ok(None),
        }
    }

    fn dec_meta(&self, stored: Option<String>) -> Option<String> {
        stored.and_then(|v| match self.crypto.decrypt(&v) {
            Ok(p) => Some(p),
            // Unmigrated legacy plaintext JSON (v1.3.0) is tolerated; anything else is dropped.
            Err(_) if v.trim_start().starts_with('{') => Some(v),
            Err(_) => None,
        })
    }

    // -------------------------------------------------------------- migration

    /// Returns true when the database was older than v2 (the caller then makes
    /// auto-delete opt-in). Later steps must not report true.
    fn migrate(&self) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let ver: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(sqle)?;
        if ver >= SCHEMA_VERSION {
            return Ok(false);
        }
        if ver < 2 {
            self.migrate_to_v2(&conn)?;
        }
        self.migrate_to_v3(&conn)?;
        Ok(ver < 2)
    }

    /// Before 1.6.0 any text whose digits added up to a card number was stored as
    /// a bank card, and pasting it dropped the rest of the text. Re-classify those.
    fn migrate_to_v3(&self, conn: &Connection) -> Result<(), String> {
        let tx = conn.unchecked_transaction().map_err(sqle)?;
        let rows: Vec<(i64, String)> = {
            let mut stmt = tx
                .prepare("SELECT id, encrypted_content FROM clipboard_items WHERE category = 'bank_card'")
                .map_err(sqle)?;
            let mapped = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(sqle)?;
            mapped.filter_map(|r| r.ok()).collect()
        };
        for (id, encrypted) in rows {
            // Undecryptable rows are left alone.
            let Ok(plain) = self.crypto.decrypt(&encrypted) else {
                continue;
            };
            if classifier::detect_bank_card(&plain).is_some() {
                continue;
            }
            let (category, metadata) = classifier::classify_text(&plain);
            tx.execute(
                "UPDATE clipboard_items SET category = ?1, metadata = ?2 WHERE id = ?3",
                params![category.as_str(), self.enc_meta(metadata.as_deref())?, id],
            )
            .map_err(sqle)?;
        }
        tx.execute_batch(&format!("PRAGMA user_version = {};", SCHEMA_VERSION))
            .map_err(sqle)?;
        tx.commit().map_err(sqle)
    }

    fn migrate_to_v2(&self, conn: &Connection) -> Result<(), String> {
        let ids: Vec<i64> = {
            let mut stmt = conn
                .prepare("SELECT id FROM clipboard_items")
                .map_err(sqle)?;
            let rows = stmt.query_map([], |r| r.get::<_, i64>(0)).map_err(sqle)?;
            let collected: Vec<i64> = rows.filter_map(|r| r.ok()).collect();
            collected
        };

        // The version marker must be part of the same transaction as the row
        // changes. It used to be written *after* `COMMIT`, and the result of both
        // statements was ignored: quitting in between meant the next start ran the
        // migration again on already-migrated rows - image rows (which no longer
        // start with `data:image/png;base64,`) were deleted and metadata was
        // encrypted a second time. Writing the marker last, inside the
        // transaction, makes the migration all-or-nothing.
        let _ = conn.execute_batch("BEGIN IMMEDIATE");
        for id in &ids {
            let row: Result<(String, String, Option<String>), rusqlite::Error> = conn.query_row(
                "SELECT encrypted_content, category, metadata FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            );
            let (enc, cat, meta) = match row {
                Ok(v) => v,
                Err(_) => continue,
            };
            // Rows that cannot be decrypted with the current key can never be recovered.
            let plain = match self.crypto.decrypt(&enc) {
                Ok(p) => p,
                Err(_) => {
                    let _ = conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id]);
                    continue;
                }
            };

            let ok = if cat == "image" {
                self.migrate_image_row(conn, *id, &plain)
            } else {
                let new_hash = self.content_hash(&plain);
                let new_meta = match meta {
                    Some(m) => self.crypto.encrypt(&m).ok(),
                    None => None,
                };
                conn.execute(
                    "UPDATE clipboard_items SET content_hash = ?1, metadata = ?2 WHERE id = ?3",
                    params![new_hash, new_meta, id],
                )
                .is_ok()
            };
            if !ok {
                let _ = conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id]);
            }
        }
        // `PRAGMA user_version` is transactional in SQLite: it is rolled back with
        // the surrounding transaction.
        let marked = conn
            .execute_batch("PRAGMA user_version = 2;")
            .is_ok();
        let committed = marked && conn.execute_batch("COMMIT").is_ok();
        if !committed {
            let _ = conn.execute_batch("ROLLBACK");
            return Err("Migration failed and was rolled back".to_string());
        }
        if !ids.is_empty() {
            // Purge legacy plaintext metadata / hashes from free pages and the WAL.
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            let _ = conn.execute_batch("VACUUM;");
        }
        Ok(())
    }

    /// Converts a v1.3.0 `data:image/png;base64,...` row into thumbnail + encrypted blob.
    fn migrate_image_row(&self, conn: &Connection, id: i64, plain: &str) -> bool {
        let b64 = match plain.strip_prefix("data:image/png;base64,") {
            Some(b) => b,
            None => return false,
        };
        let png = match BASE64.decode(b64) {
            Ok(b) => b,
            Err(_) => return false,
        };
        let (w, h, mut rgba) = match images::decode_png(&png) {
            Ok(v) => v,
            Err(_) => return false,
        };
        images::fix_zero_alpha(&mut rgba);
        let hash = self.image_hash(w, h, &rgba);
        let processed = match images::process_rgba(w, h, rgba) {
            Ok(p) => p,
            Err(_) => return false,
        };
        let meta = serde_json::json!({ "width": w, "height": h }).to_string();
        let enc_thumb = match self.crypto.encrypt(&processed.thumb_data_uri) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let enc_meta = match self.crypto.encrypt(&meta) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let blob = match self.crypto.encrypt_bytes(&processed.png) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let updated = conn
            .execute(
                "UPDATE clipboard_items SET encrypted_content = ?1, content_hash = ?2, metadata = ?3 WHERE id = ?4",
                params![enc_thumb, hash, enc_meta, id],
            )
            .is_ok();
        updated
            && conn
                .execute(
                    "INSERT OR REPLACE INTO image_blobs (item_id, data) VALUES (?1, ?2)",
                    params![id, blob],
                )
                .is_ok()
    }

    // ----------------------------------------------------------------- writes

    fn prune(conn: &Connection, max_history: i64) {
        // Both statements touch the same set of rows (unpinned, older than the limit).
        // Pinned rows and the blobs of pinned images are never removed.
        conn.execute(
            "DELETE FROM image_blobs WHERE item_id IN (
                SELECT id FROM clipboard_items WHERE is_pinned = 0 AND id NOT IN (
                    SELECT id FROM clipboard_items WHERE is_pinned = 0 ORDER BY updated_at DESC, id DESC LIMIT ?1
                )
            )",
            params![max_history.max(1)],
        )
        .ok();
        conn.execute(
            "DELETE FROM clipboard_items WHERE is_pinned = 0 AND id NOT IN (
                SELECT id FROM clipboard_items WHERE is_pinned = 0 ORDER BY updated_at DESC, id DESC LIMIT ?1
            )",
            params![max_history.max(1)],
        )
        .ok();
    }

    pub fn upsert_item(
        &self,
        content: &str,
        category: &ContentCategory,
        metadata: Option<&str>,
        expires_at: Option<i64>,
        max_history: i64,
    ) -> Result<(), String> {
        let now = Utc::now().timestamp();
        let hash = self.content_hash(content);
        let encrypted = self.crypto.encrypt(content)?;
        let enc_meta = self.enc_meta(metadata)?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let stamp = next_stamp(&conn);
        // The same text can arrive in another form (a copied file list, then its
        // path as text): the latest form decides how it is pasted.
        conn.execute(
            "INSERT INTO clipboard_items (encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7)
             ON CONFLICT(content_hash) DO UPDATE SET
                 category = excluded.category,
                 metadata = excluded.metadata,
                 updated_at = excluded.updated_at,
                 expires_at = CASE WHEN is_pinned = 1 THEN expires_at ELSE excluded.expires_at END",
            params![encrypted, hash, category.as_str(), enc_meta, expires_at, now, stamp],
        )
        .map_err(|e| format!("Upsert error: {}", e))?;
        Self::prune(&conn, max_history);
        Ok(())
    }

    /// If an item with this hash already exists, bump it to the top and return true.
    pub fn touch_hash(&self, hash: &str) -> bool {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = next_stamp(&conn);
        conn.execute(
            "UPDATE clipboard_items SET updated_at = ?1 WHERE content_hash = ?2",
            params![stamp, hash],
        )
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    pub fn insert_image(
        &self,
        hash: &str,
        thumb_data_uri: &str,
        meta_json: &str,
        png: &[u8],
        max_history: i64,
    ) -> Result<(), String> {
        let now = Utc::now().timestamp();
        let enc_thumb = self.crypto.encrypt(thumb_data_uri)?;
        let enc_meta = self.crypto.encrypt(meta_json)?;
        let blob = self.crypto.encrypt_bytes(png)?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        let stamp = next_stamp(&conn);
        conn.execute(
            "INSERT INTO clipboard_items (encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at)
             VALUES (?1, ?2, 'image', 0, ?3, NULL, ?4, ?5)
             ON CONFLICT(content_hash) DO UPDATE SET updated_at = excluded.updated_at",
            params![enc_thumb, hash, enc_meta, now, stamp],
        )
        .map_err(|e| format!("Upsert error: {}", e))?;
        let id: i64 = conn
            .query_row(
                "SELECT id FROM clipboard_items WHERE content_hash = ?1",
                params![hash],
                |r| r.get(0),
            )
            .map_err(sqle)?;
        conn.execute(
            "INSERT OR REPLACE INTO image_blobs (item_id, data) VALUES (?1, ?2)",
            params![id, blob],
        )
        .map_err(sqle)?;
        Self::prune(&conn, max_history);
        Ok(())
    }

    /// Stores the result of a text action as a new item; the original is never
    /// rewritten. Returns `(item, true)` when that text was already in the history.
    pub fn add_transformed(
        &self,
        original: &ClipboardItem,
        text: &str,
        category: &ContentCategory,
        metadata: Option<&str>,
    ) -> Result<(ClipboardItem, bool), String> {
        let hash = self.content_hash(text);
        // An existing item is only moved to the top: its pin and expiry stay.
        if self.touch_hash(&hash) {
            return Ok((self.get_item_by_hash(&hash)?, true));
        }
        let settings = self.get_settings();
        // A secret must not escape auto-burn by being converted.
        let expires_at = if *category == ContentCategory::SensitiveOtp && settings.auto_burn_enabled
        {
            Some(Utc::now().timestamp() + settings.auto_burn_seconds)
        } else if original.is_pinned {
            // A pinned secret keeps its timer value only as a marker; the copy
            // made from it gets a fresh timer instead of an already expired one.
            original
                .expires_at
                .map(|_| Utc::now().timestamp() + settings.auto_burn_seconds)
        } else {
            original.expires_at
        };
        self.upsert_item(text, category, metadata, expires_at, settings.max_history)?;
        Ok((self.get_item_by_hash(&hash)?, false))
    }

    fn get_item_by_hash(&self, hash: &str) -> Result<ClipboardItem, String> {
        let id: i64 = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            conn.query_row(
                "SELECT id FROM clipboard_items WHERE content_hash = ?1",
                params![hash],
                |r| r.get(0),
            )
            .map_err(|e| format!("Item not found: {}", e))?
        };
        self.get_item_by_id(id)
    }

    /// Moves an item that was just used to the top, so it is not pruned as "old".
    pub fn touch(&self, id: i64) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = next_stamp(&conn);
        let _ = conn.execute(
            "UPDATE clipboard_items SET updated_at = ?1 WHERE id = ?2",
            params![stamp, id],
        );
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, String> {
        let settings = self.get_settings();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let (was_pinned, category, expires_at): (i64, String, Option<i64>) = conn
            .query_row(
                "SELECT is_pinned, category, expires_at FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| format!("Item not found: {e}"))?;

        if was_pinned == 0 {
            // `expires_at` stays: pinned rows are never purged, and the value
            // records that this item must burn again once it is unpinned.
            conn.execute(
                "UPDATE clipboard_items SET is_pinned = 1 WHERE id = ?1",
                params![id],
            )
            .map_err(sqle)?;
            return Ok(true);
        }

        let is_secret =
            expires_at.is_some() || category == ContentCategory::SensitiveOtp.as_str();
        let new_expiry = (is_secret && settings.auto_burn_enabled)
            .then(|| Utc::now().timestamp() + settings.auto_burn_seconds);
        // Unpinning counts as a use, so the history limit and auto-delete do not
        // remove the item at once because it was copied long ago.
        let stamp = next_stamp(&conn);
        conn.execute(
            "UPDATE clipboard_items SET is_pinned = 0, expires_at = ?1, updated_at = ?2 WHERE id = ?3",
            params![new_expiry, stamp, id],
        )
        .map_err(sqle)?;
        Ok(false)
    }

    pub fn delete_item(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM image_blobs WHERE item_id = ?1", params![id])
            .map_err(sqle)?;
        conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])
            .map_err(sqle)?;
        self.reclaim_space_if_bloated(&conn);
        Ok(())
    }

    /// Frees the pages a `DELETE` left behind, but only when the file is much
    /// larger than the data it holds.
    ///
    /// SQLite does not return freed pages to the filesystem (measured on a WAL
    /// database: `218368` -> `424368` bytes after deleting the only row), so a
    /// history that churns would grow without bound. `VACUUM` rewrites the whole
    /// file, so it must not run on every delete: only when free pages dominate.
    fn reclaim_space_if_bloated(&self, conn: &rusqlite::Connection) {
        let freed: i64 = conn
            .query_row("SELECT freelist_count FROM pragma_freelist_count", [], |r| r.get(0))
            .unwrap_or(0);
        let total: i64 = conn
            .query_row("SELECT page_count FROM pragma_page_count", [], |r| r.get(0))
            .unwrap_or(0);
        // ~1 MiB at the default page size; below that the win is not worth a rewrite.
        if freed > 256 && freed * 4 > total {
            vacuum(conn);
        }
    }

    /// "Clear history" and panic wipe: everything except pinned items.
    pub fn clear_unpinned(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute_batch(
            "DELETE FROM image_blobs WHERE item_id IN (SELECT id FROM clipboard_items WHERE is_pinned = 0);
             DELETE FROM clipboard_items WHERE is_pinned = 0;",
        )
        .map_err(sqle)?;
        vacuum(&conn);
        Ok(())
    }

    /// Removes expired (auto-burn) items and, if configured, items older than
    /// `auto_delete_days`. Pinned items are never removed. Returns the number of rows removed.
    pub fn purge_expired(&self, auto_delete_days: i64) -> usize {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut removed = conn
            .execute(
                "DELETE FROM clipboard_items WHERE is_pinned = 0 AND expires_at IS NOT NULL AND expires_at <= ?1",
                params![now],
            )
            .unwrap_or(0);
        if auto_delete_days > 0 {
            let cutoff = now - auto_delete_days.saturating_mul(86_400);
            removed += conn
                .execute(
                    "DELETE FROM clipboard_items WHERE is_pinned = 0 AND updated_at < ?1",
                    params![cutoff],
                )
                .unwrap_or(0);
        }
        removed
    }

    // ------------------------------------------------------------------ reads

    /// `filter`: None / "all", "pinned", or a category name. `query`: case-insensitive
    /// text search over the *full* decrypted content (images are never searched).
    pub fn get_items(
        &self,
        limit: usize,
        query: Option<&str>,
        filter: Option<&str>,
    ) -> Result<Vec<ClipboardItem>, String> {
        self.purge_expired(0);
        let q = query
            .map(|s| normalize_for_search(s.trim()))
            .filter(|s| !s.is_empty());
        // Read all candidate rows in one short pass, then decrypt *without* holding
        // the SQLite lock: the clipboard monitor needs that lock every 250 ms, and a
        // search used to hold it for the whole decrypt-by-decrypt walk of the
        // history (worse on CPUs without AES-NI).
        //
        // Images carry a thumbnail data URI in `encrypted_content`; they can never
        // match a text search, so when a query is present they are skipped by the
        // category column before any decryption happens.
        let search = q.clone();
        let raw: Vec<(i64, String, String, String, i64, Option<String>, Option<i64>, i64, i64)> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn
                .prepare(
                    "SELECT id, encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
                     FROM clipboard_items
                     ORDER BY is_pinned DESC, updated_at DESC, id DESC",
                )
                .map_err(sqle)?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ))
            })
            .map_err(sqle)?;
            rows.filter_map(|r| r.ok()).collect()
        };

        let mut items: Vec<ClipboardItem> = Vec::new();
        for (id, encrypted, hash, cat_str, pinned, meta, expires, created, updated) in raw {
            if items.len() >= limit {
                break;
            }
            let category = ContentCategory::parse_category(&cat_str);
            let is_pinned = pinned != 0;
            match filter {
                None | Some("all") | Some("") => {}
                Some("pinned") => {
                    if !is_pinned {
                        continue;
                    }
                }
                Some(other) => {
                    if category.as_str() != other {
                        continue;
                    }
                }
            }
            if search.is_some() && category == ContentCategory::Image {
                // An image's stored content is a thumbnail data URI, never searchable.
                continue;
            }
            // Rows that cannot be decrypted are skipped (never shown or pasted as text).
            let content = match self.crypto.decrypt(&encrypted) {
                Ok(c) => c,
                Err(_) => continue,
            };
            if let Some(q) = &search {
                if !normalize_for_search(&content).contains(q.as_str()) {
                    continue;
                }
            }
            let content = if category == ContentCategory::Image {
                content
            } else {
                truncate_preview(content)
            };
            items.push(ClipboardItem {
                id,
                content,
                content_hash: hash,
                category,
                is_pinned,
                metadata: self.dec_meta(meta),
                expires_at: expires,
                created_at: created,
                updated_at: updated,
            });
        }
        Ok(items)
    }

    /// Full (untruncated) item. For images `content` is the thumbnail data URI.
    pub fn get_item_by_id(&self, id: i64) -> Result<ClipboardItem, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let (encrypted, hash, cat_str, pinned, meta, expires, created, updated): (
            String,
            String,
            String,
            i64,
            Option<String>,
            Option<i64>,
            i64,
            i64,
        ) = conn
            .query_row(
                "SELECT encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
                 FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                    ))
                },
            )
            .map_err(|e| format!("Item not found: {}", e))?;
        let content = self.crypto.decrypt(&encrypted)?;
        Ok(ClipboardItem {
            id,
            content,
            content_hash: hash,
            category: ContentCategory::parse_category(&cat_str),
            is_pinned: pinned != 0,
            metadata: self.dec_meta(meta),
            expires_at: expires,
            created_at: created,
            updated_at: updated,
        })
    }

    /// Decrypted full-resolution PNG bytes of an image item.
    pub fn get_image_png(&self, id: i64) -> Result<Vec<u8>, String> {
        let blob: Vec<u8> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            conn.query_row(
                "SELECT data FROM image_blobs WHERE item_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(|e| format!("Image data not found: {}", e))?
        };
        self.crypto.decrypt_bytes(&blob)
    }

    // --------------------------------------------------------------- settings

    fn load_settings_from_db(&self) -> AppSettings {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let res: Result<String, _> = conn.query_row(
            "SELECT value FROM settings WHERE key = 'app_settings'",
            [],
            |row| row.get(0),
        );
        match res {
            Ok(json) => sanitize_settings(serde_json::from_str(&json).unwrap_or_default()),
            Err(_) => AppSettings::default(),
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        match self.settings.read() {
            Ok(s) => s.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let clean = sanitize_settings(settings.clone());
        let json = serde_json::to_string(&clean).map_err(|e| e.to_string())?;
        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            conn.execute(
                "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![json],
            )
            .map_err(sqle)?;
        }
        match self.settings.write() {
            Ok(mut w) => *w = clean,
            Err(e) => *e.into_inner() = clean,
        }
        Ok(())
    }
}

pub fn sanitize_settings(mut s: AppSettings) -> AppSettings {
    s.max_history = s.max_history.clamp(50, 20_000);
    s.auto_burn_seconds = s.auto_burn_seconds.clamp(5, 3_600);
    s.auto_delete_days = s.auto_delete_days.clamp(0, 3_650);
    // A Persian keyboard types "،", which used to glue two names into one entry.
    s.excluded_apps = s
        .excluded_apps
        .iter()
        .flat_map(|a| a.split([',', '،', ';', '؛', '\n']))
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect();
    if !rules::is_safe_shortcut(&s.shortcut) {
        s.shortcut = "Alt+V".to_string();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> Database {
        let conn = Connection::open_in_memory().unwrap();
        Database::with_parts(conn, CryptoManager::from_key([9u8; 32])).unwrap()
    }

    #[test]
    fn upsert_dedupes_and_search_is_case_insensitive() {
        let db = test_db();
        for _ in 0..2 {
            db.upsert_item("Hello World", &ContentCategory::Text, None, None, 100)
                .unwrap();
        }
        let all = db.get_items(50, None, None).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(db.get_items(50, Some("hello"), None).unwrap().len(), 1);
        assert_eq!(db.get_items(50, Some("nope"), None).unwrap().len(), 0);
    }

    #[test]
    fn metadata_is_stored_encrypted_not_as_plain_json() {
        let db = test_db();
        let meta = r#"{"raw_card":"6037991234567890"}"#;
        db.upsert_item("6037 9912 3456 7890", &ContentCategory::BankCard, Some(meta), None, 100)
            .unwrap();
        {
            let conn = db.conn.lock().unwrap();
            let stored: String = conn
                .query_row("SELECT metadata FROM clipboard_items", [], |r| r.get(0))
                .unwrap();
            assert!(!stored.contains("6037991234567890"));
            assert!(!stored.starts_with('{'));
        }
        let items = db.get_items(10, None, None).unwrap();
        assert_eq!(items[0].metadata.as_deref(), Some(meta));
    }

    #[test]
    fn pinned_items_survive_expiry() {
        let db = test_db();
        let past = Utc::now().timestamp() - 10;
        db.upsert_item("123456", &ContentCategory::SensitiveOtp, None, Some(past), 100)
            .unwrap();
        db.upsert_item("keep", &ContentCategory::SensitiveOtp, None, Some(past), 100)
            .unwrap();
        let id_keep: i64 = {
            let conn = db.conn.lock().unwrap();
            conn.query_row(
                "SELECT id FROM clipboard_items ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert!(db.toggle_pin(id_keep).unwrap());
        assert_eq!(db.purge_expired(0), 1);
        let left = db.get_items(10, None, None).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].content, "keep");
    }

    #[test]
    fn long_text_is_truncated_only_in_list_not_in_full_item() {
        let db = test_db();
        let long = "x".repeat(PREVIEW_MAX_CHARS + 500);
        db.upsert_item(&long, &ContentCategory::Text, None, None, 100).unwrap();
        let listed = db.get_items(10, None, None).unwrap();
        assert_eq!(listed[0].content.chars().count(), PREVIEW_MAX_CHARS);
        let full = db.get_item_by_id(listed[0].id).unwrap();
        assert_eq!(full.content, long);
    }

    #[test]
    fn transforming_keeps_the_original_and_reports_duplicates() {
        let db = test_db();
        db.upsert_item("a", &ContentCategory::Text, None, None, 100).unwrap();
        db.upsert_item("b", &ContentCategory::Text, None, None, 100).unwrap();
        let a = db.get_items(10, Some("a"), None).unwrap().remove(0);
        db.toggle_pin(a.id).unwrap();
        let a = db.get_item_by_id(a.id).unwrap();

        let (new, dup) = db.add_transformed(&a, "A-HASH", &ContentCategory::Text, None).unwrap();
        assert!(!dup && new.id != a.id);
        assert_eq!(db.get_item_by_id(a.id).unwrap().content, "a");

        let (_, dup) = db.add_transformed(&a, "b", &ContentCategory::Text, None).unwrap();
        assert!(dup);
        assert_eq!(db.get_items(10, None, None).unwrap().len(), 3);
    }

    #[test]
    fn a_converted_secret_still_expires() {
        let db = test_db();
        let soon = Utc::now().timestamp() + 30;
        db.upsert_item("۴۸۲۹۱۵", &ContentCategory::SensitiveOtp, None, Some(soon), 100).unwrap();
        let otp = db.get_items(10, None, None).unwrap().remove(0);
        let (new, _) = db.add_transformed(&otp, "NDgyOTE1", &ContentCategory::Text, None).unwrap();
        assert_eq!(new.expires_at, Some(soon));
    }

    #[test]
    fn clear_history_keeps_pinned_items() {
        let db = test_db();
        db.upsert_item("keep", &ContentCategory::Text, None, None, 100).unwrap();
        let id = db.get_items(10, None, None).unwrap()[0].id;
        db.toggle_pin(id).unwrap();
        db.upsert_item("drop", &ContentCategory::Text, None, None, 100).unwrap();
        db.clear_unpinned().unwrap();
        let left = db.get_items(10, None, None).unwrap();
        assert_eq!((left.len(), left[0].content.as_str()), (1, "keep"));
    }

    #[test]
    fn upgrade_from_v2_repairs_false_bank_cards_only() {
        let db = test_db();
        let meta = r#"{"raw_card":"2026122344000003"}"#;
        db.upsert_item("date 20261223 ref 44000003", &ContentCategory::BankCard, Some(meta), None, 100).unwrap();
        db.upsert_item("6037991234567893", &ContentCategory::BankCard, Some(meta), None, 100).unwrap();
        db.conn.lock().unwrap().execute_batch("PRAGMA user_version = 2;").unwrap();

        assert!(!db.migrate().unwrap(), "a v2 database must keep auto_delete_days");
        assert_eq!(db.get_items(10, None, Some("bank_card")).unwrap().len(), 1);
        let text = db.get_items(10, None, Some("text")).unwrap();
        assert_eq!(text[0].content, "date 20261223 ref 44000003");
        assert!(text[0].metadata.is_none());
    }

    #[test]
    fn image_blob_roundtrip_and_cascade_delete() {
        let db = test_db();
        let raw = vec![200u8; 8 * 8 * 4];
        let hash = db.image_hash(8, 8, &raw);
        let p = images::process_rgba(8, 8, raw).unwrap();
        db.insert_image(&hash, &p.thumb_data_uri, r#"{"width":8,"height":8}"#, &p.png, 100)
            .unwrap();
        let item = db.get_items(10, None, Some("image")).unwrap().remove(0);
        assert!(item.content.starts_with("data:image/jpeg;base64,"));
        assert_eq!(db.get_image_png(item.id).unwrap(), p.png);
        assert!(db.touch_hash(&hash));
        db.delete_item(item.id).unwrap();
        assert!(db.get_image_png(item.id).is_err());
    }

    #[test]
    fn pruned_unpinned_images_lose_their_blob_but_pinned_ones_stay() {
        let db = test_db();
        let raw = vec![7u8; 4 * 4 * 4];
        let hash = db.image_hash(4, 4, &raw);
        let p = images::process_rgba(4, 4, raw).unwrap();
        db.insert_image(&hash, &p.thumb_data_uri, r#"{"width":4,"height":4}"#, &p.png, 1)
            .unwrap();
        let keep = db.get_items(10, None, Some("image")).unwrap().remove(0);
        db.toggle_pin(keep.id).unwrap();

        // Two more inserts with max_history = 1 must not evict the pinned image.
        for text in ["x", "y"] {
            db.upsert_item(text, &ContentCategory::Text, None, None, 1)
                .unwrap();
        }
        let items = db.get_items(10, None, None).unwrap();
        assert_eq!(items.len(), 2, "pinned image + newest text item");
        assert!(items.iter().any(|i| i.id == keep.id && i.is_pinned));
        assert_eq!(db.get_image_png(keep.id).unwrap(), p.png);
    }

    #[test]
    fn an_unpinned_secret_burns_again() {
        let db = test_db();
        let soon = Utc::now().timestamp() + 30;
        db.upsert_item("482915", &ContentCategory::SensitiveOtp, None, Some(soon), 100).unwrap();
        let id = db.get_items(10, None, None).unwrap()[0].id;
        assert!(db.toggle_pin(id).unwrap());
        assert!(!db.toggle_pin(id).unwrap());
        assert!(db.get_item_by_id(id).unwrap().expires_at.is_some());
    }

    #[test]
    fn an_old_item_survives_being_unpinned() {
        let db = test_db();
        db.upsert_item("old", &ContentCategory::Text, None, None, 100).unwrap();
        let id = db.get_items(10, None, None).unwrap()[0].id;
        db.toggle_pin(id).unwrap();
        db.upsert_item("newer", &ContentCategory::Text, None, None, 100).unwrap();
        db.toggle_pin(id).unwrap();
        assert_eq!(db.get_items(10, None, None).unwrap()[0].id, id);
    }

    #[test]
    fn copying_again_moves_to_top_and_takes_the_new_form() {
        let db = test_db();
        db.upsert_item("C:\\a.txt", &ContentCategory::Files, None, None, 100).unwrap();
        db.upsert_item("b", &ContentCategory::Text, None, None, 100).unwrap();
        db.upsert_item("C:\\a.txt", &ContentCategory::Text, None, None, 100).unwrap();
        let top = db.get_items(10, None, None).unwrap().remove(0);
        assert_eq!(top.content, "C:\\a.txt");
        assert_eq!(top.category, ContentCategory::Text);
    }

    #[test]
    fn a_lost_key_is_reported_and_backed_up() {
        let dir = std::env::temp_dir().join(format!("zeroclip-lostkey-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("zeroclip.db");
        let open = |key: u8| {
            Database::with_parts(Connection::open(&file).unwrap(), CryptoManager::from_key([key; 32]))
                .unwrap()
        };
        open(1).upsert_item("x", &ContentCategory::Text, None, None, 100).unwrap();
        assert!(!open(1).history_unreadable());
        let db = open(2);
        assert!(db.history_unreadable());
        let backup = dir.join(format!("zeroclip.db{BACKUP_SUFFIX}"));
        assert!(backup.exists());
        db.remove_backup().unwrap();
        assert!(!backup.exists());
        drop(db);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn settings_are_sanitized() {
        let db = test_db();
        let mut s = AppSettings::default();
        s.auto_burn_seconds = 0;
        s.max_history = 1;
        db.save_settings(&s).unwrap();
        let got = db.get_settings();
        assert_eq!(got.auto_burn_seconds, 5);
        assert_eq!(got.max_history, 50);
    }
}
