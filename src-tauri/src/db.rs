use crate::backup::{self, BackupItem};
use crate::crypto::CryptoManager;
use crate::classifier;
use crate::images;
use crate::models::{
    mark_sensitive, metadata_is_jwt, metadata_is_sensitive, AppSettings, ClipboardItem, ContentCategory,
};
use crate::persian::normalize_for_search;
use crate::rules;
use crate::textops;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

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

/// How long a deleted item can be brought back.
pub const UNDO_WINDOW: Duration = Duration::from_secs(30);

/// A deleted row, still encrypted. It lives in memory only, so closing the app or
/// the end of [`UNDO_WINDOW`] removes it for good.
struct Trashed {
    id: i64,
    content: String,
    hash: String,
    category: String,
    pinned: i64,
    metadata: Option<String>,
    expires_at: Option<i64>,
    created_at: i64,
    updated_at: i64,
    blob: Option<Vec<u8>>,
    deadline: Instant,
}

/// A backup entry that is already validated and encrypted.
struct ImportRow {
    content: String,
    hash: String,
    category: ContentCategory,
    metadata: Option<String>,
    blob: Option<Vec<u8>>,
    pinned: bool,
    sensitive: bool,
    created_at: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TrashStatus {
    pub count: usize,
    /// Time left for the most recently deleted item.
    pub seconds_left: u64,
    /// Milliseconds until `count` next goes down (the oldest deletion expires).
    pub next_expiry_ms: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportSummary {
    pub added: usize,
    /// Already in the history, or not importable.
    pub skipped: usize,
    pub max_history: i64,
}

pub struct Database {
    trash: Mutex<Vec<Trashed>>,
    conn: Mutex<Connection>,
    crypto: CryptoManager,
    settings: RwLock<AppSettings>,
    /// The oldest rows cannot be decrypted with the current master key.
    history_unreadable: bool,
    /// A copy of those rows was written before they were removed.
    unreadable_backed_up: bool,
}

/// Suffix of the copy taken when the history cannot be decrypted.
const BACKUP_SUFFIX: &str = ".unreadable.bak";

/// Metadata of a text that was derived from a secret.
pub const SENSITIVE_MARK: &str = r#"{"sensitive":true}"#;

/// A list row as stored: id, encrypted content, hash, category, pinned, metadata,
/// expiry, created, updated.
type StoredRow = (
    i64,
    String,
    String,
    String,
    i64,
    Option<String>,
    Option<i64>,
    i64,
    i64,
);

/// `updated_at` is stored in seconds. Two items used within the same second would
/// tie (and the newer row id would win), so the stamp is kept strictly increasing.
/// When the system clock was set back by more than 60 s, stamps that are now in
/// the future are pulled back to "now": otherwise a new copy would sort below them
/// and the history limit could delete it at once.
fn next_stamp(conn: &Connection) -> i64 {
    let now = Utc::now().timestamp();
    let newest: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(updated_at), 0) FROM clipboard_items",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if newest < now {
        now
    } else if newest - now < 60 {
        newest + 1
    } else {
        let _ = conn.execute(
            "UPDATE clipboard_items SET updated_at = ?1 WHERE updated_at > ?1",
            params![now],
        );
        now + 1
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
            trash: Mutex::new(Vec::new()),
            conn: Mutex::new(conn),
            crypto,
            settings: RwLock::new(AppSettings::default()),
            history_unreadable: false,
            unreadable_backed_up: false,
        };
        // Before any migration: an old schema drops rows it cannot decrypt.
        db.history_unreadable = db.detect_unreadable_history();
        if db.history_unreadable {
            db.unreadable_backed_up = db.backup_unreadable_history();
            // Rows this key cannot open are invisible and, when pinned, could
            // never be removed. With a copy on disk they can go, so the warning
            // is shown once instead of at every start.
            if db.unreadable_backed_up {
                db.drop_unreadable_rows();
            }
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

    /// The first copy, then numbered ones: `x.db.unreadable.2.bak`, ...
    fn backup_paths(conn: &Connection) -> Vec<PathBuf> {
        let Some(db) = conn.path().filter(|p| !p.is_empty()) else {
            return Vec::new();
        };
        let numbered = BACKUP_SUFFIX.trim_end_matches(".bak");
        std::iter::once(PathBuf::from(format!("{db}{BACKUP_SUFFIX}")))
            .chain((2..100).map(|n| PathBuf::from(format!("{db}{numbered}.{n}.bak"))))
            .collect()
    }

    /// Keeps a copy, so restoring the old key can still recover the history.
    /// Never overwrites an earlier copy. True only when the copy was written.
    fn backup_unreadable_history(&self) -> bool {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Some(path) = Self::backup_paths(&conn).into_iter().find(|p| !p.exists()) else {
            return false;
        };
        let written = conn
            .execute("VACUUM INTO ?1", params![path.to_string_lossy()])
            .is_ok();
        if !written {
            // A half written file must not pass for a backup.
            let _ = std::fs::remove_file(&path);
        }
        written
    }

    fn drop_unreadable_rows(&self) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let unreadable: Vec<i64> = {
            let Ok(mut stmt) = conn.prepare("SELECT id, encrypted_content FROM clipboard_items")
            else {
                return;
            };
            let Ok(rows) = stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            }) else {
                return;
            };
            rows.filter_map(|r| r.ok())
                .filter(|(_, enc)| self.crypto.decrypt(enc).is_err())
                .map(|(id, _)| id)
                .collect()
        };
        for id in unreadable {
            let _ = conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id]);
        }
    }

    pub fn history_unreadable(&self) -> bool {
        self.history_unreadable
    }

    pub fn unreadable_backed_up(&self) -> bool {
        self.unreadable_backed_up
    }

    /// Panic wipe must not leave a second copy of the history behind.
    pub fn remove_backup(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut result = Ok(());
        for path in Self::backup_paths(&conn) {
            if path.exists() {
                if let Err(e) = std::fs::remove_file(path) {
                    result = Err(format!("Cannot delete the history backup: {e}"));
                }
            }
        }
        result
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
        let settings = self.get_settings();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        // Copying the same text again must not strip what marks it as a secret.
        let mut metadata = metadata.map(str::to_string);
        let mut expires_at = expires_at;
        let existing: Option<(Option<String>, Option<i64>, String)> = conn
            .query_row(
                "SELECT metadata, expires_at, category FROM clipboard_items WHERE content_hash = ?1",
                params![hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok();
        if let Some((old_meta, old_expiry, old_category)) = existing {
            if metadata_is_sensitive(self.dec_meta(old_meta).as_deref()) {
                metadata = Some(mark_sensitive(metadata.as_deref()));
            }
            // A burn timer inherited from a secret restarts, as for a code copied
            // again. A code's own timer follows the current classification.
            let inherited = old_expiry.is_some()
                && old_category != ContentCategory::SensitiveOtp.as_str()
                && *category != ContentCategory::SensitiveOtp;
            if inherited && expires_at.is_none() && settings.auto_burn_enabled {
                expires_at = Some(now + settings.auto_burn_seconds);
            }
        }
        let enc_meta = self.enc_meta(metadata.as_deref())?;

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
        // The copy stays out of Windows' clipboard history, like its source.
        let from_secret = matches!(
            original.category,
            ContentCategory::SensitiveOtp | ContentCategory::BankCard
        ) || original.expires_at.is_some()
            || metadata_is_sensitive(original.metadata.as_deref())
            || metadata_is_jwt(original.metadata.as_deref());
        // An existing item is only moved to the top: its pin and expiry stay.
        if self.touch_hash(&hash) {
            if from_secret {
                let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
                self.flag_existing(&conn, &hash)?;
            }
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
        let marked = from_secret.then(|| mark_sensitive(metadata));
        let metadata = marked.as_deref().or(metadata);
        self.upsert_item(text, category, metadata, expires_at, settings.max_history)?;
        Ok((self.get_item_by_hash(&hash)?, false))
    }

    /// Adds the secret flag to a row that already holds this content.
    fn flag_existing(&self, conn: &Connection, hash: &str) -> Result<(), String> {
        let stored: Option<String> = conn
            .query_row(
                "SELECT metadata FROM clipboard_items WHERE content_hash = ?1",
                params![hash],
                |r| r.get(0),
            )
            .map_err(sqle)?;
        let marked = mark_sensitive(self.dec_meta(stored).as_deref());
        conn.execute(
            "UPDATE clipboard_items SET metadata = ?1 WHERE content_hash = ?2",
            params![self.crypto.encrypt(&marked)?, hash],
        )
        .map_err(sqle)?;
        Ok(())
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

    /// Removes the item from the database and keeps it in memory for
    /// [`UNDO_WINDOW`].
    pub fn delete_item(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let blob: Option<Vec<u8>> = conn
            .query_row(
                "SELECT data FROM image_blobs WHERE item_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .ok();
        let row = conn
            .query_row(
                "SELECT encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
                 FROM clipboard_items WHERE id = ?1",
                params![id],
                |r| {
                    Ok(Trashed {
                        id,
                        content: r.get(0)?,
                        hash: r.get(1)?,
                        category: r.get(2)?,
                        pinned: r.get(3)?,
                        metadata: r.get(4)?,
                        expires_at: r.get(5)?,
                        created_at: r.get(6)?,
                        updated_at: r.get(7)?,
                        blob: None,
                        deadline: Instant::now() + UNDO_WINDOW,
                    })
                },
            )
            .ok();
        conn.execute("DELETE FROM image_blobs WHERE item_id = ?1", params![id])
            .map_err(sqle)?;
        conn.execute("DELETE FROM clipboard_items WHERE id = ?1", params![id])
            .map_err(sqle)?;
        if let Some(mut row) = row {
            row.blob = blob;
            self.trash_lock().push(row);
        }
        self.reclaim_space_if_bloated(&conn);
        Ok(())
    }

    fn trash_lock(&self) -> std::sync::MutexGuard<'_, Vec<Trashed>> {
        self.trash.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Forgets deleted items whose undo time is over.
    pub fn purge_trash(&self) {
        let now = Instant::now();
        self.trash_lock().retain(|t| t.deadline > now);
    }

    pub fn empty_trash(&self) {
        self.trash_lock().clear();
    }

    pub fn trash_status(&self) -> TrashStatus {
        self.purge_trash();
        let trash = self.trash_lock();
        let seconds_left = trash.last().map_or(0, |t| {
            t.deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .div_ceil(1000) as u64
        });
        let next_expiry_ms = trash.iter().map(|t| t.deadline).min().map_or(0, |d| {
            d.saturating_duration_since(Instant::now()).as_millis() as u64
        });
        TrashStatus {
            count: trash.len(),
            seconds_left,
            next_expiry_ms,
        }
    }

    /// Puts the most recently deleted item back. Returns its id, or None when
    /// there is nothing left to restore.
    pub fn restore_deleted(&self) -> Result<Option<i64>, String> {
        self.purge_trash();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Some(t) = self.trash_lock().pop() else {
            return Ok(None);
        };
        let result = Self::restore_row(&mut conn, &t);
        if result.is_ok() {
            // Merged into a newer copy of the same text: that one is a secret too.
            let secret = t.expires_at.is_some()
                || metadata_is_sensitive(self.dec_meta(t.metadata.clone()).as_deref());
            if secret {
                self.flag_existing(&conn, &t.hash)?;
            }
        }
        if result.is_err() {
            // Keep it, so that undo can be tried again.
            self.trash_lock().push(t);
        }
        result.map(Some)
    }

    fn restore_row(conn: &mut Connection, t: &Trashed) -> Result<i64, String> {
        // The same content may have been copied again in the meantime.
        let existing: Result<i64, _> = conn.query_row(
            "SELECT id FROM clipboard_items WHERE content_hash = ?1",
            params![t.hash],
            |r| r.get(0),
        );
        if let Ok(id) = existing {
            if t.pinned != 0 {
                conn.execute(
                    "UPDATE clipboard_items SET is_pinned = 1 WHERE id = ?1",
                    params![id],
                )
                .map_err(sqle)?;
            }
            return Ok(id);
        }
        // Row and image together, or neither.
        let tx = conn.transaction().map_err(sqle)?;
        tx.execute(
            "INSERT INTO clipboard_items (id, encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![t.id, t.content, t.hash, t.category, t.pinned, t.metadata, t.expires_at, t.created_at, t.updated_at],
        )
        .map_err(sqle)?;
        if let Some(blob) = &t.blob {
            tx.execute(
                "INSERT OR REPLACE INTO image_blobs (item_id, data) VALUES (?1, ?2)",
                params![t.id, blob],
            )
            .map_err(sqle)?;
        }
        tx.commit().map_err(sqle)?;
        Ok(t.id)
    }

    // ---------------------------------------------------------------- backup

    /// How many codes and passwords `export_items` leaves out, so the user is told.
    pub fn count_never_exported(&self, pinned_only: bool) -> Result<i64, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT COUNT(*) FROM clipboard_items
             WHERE (?1 = 0 OR is_pinned = 1) AND (expires_at IS NOT NULL OR category = 'sensitive_otp')",
            params![pinned_only as i64],
            |r| r.get(0),
        )
        .map_err(sqle)
    }

    /// Items for a backup file, oldest first. One-time codes and anything with a
    /// burn timer are never written to a file.
    pub fn export_items(&self, pinned_only: bool) -> Result<Vec<BackupItem>, String> {
        self.purge_expired(0);
        let ids: Vec<i64> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn
                .prepare(
                    "SELECT id FROM clipboard_items
                     WHERE (?1 = 0 OR is_pinned = 1) AND expires_at IS NULL AND category != 'sensitive_otp'
                     ORDER BY updated_at, id",
                )
                .map_err(sqle)?;
            let rows = stmt
                .query_map(params![pinned_only as i64], |r| r.get(0))
                .map_err(sqle)?;
            rows.filter_map(|r| r.ok()).collect()
        };
        let mut out = Vec::new();
        let mut bytes = 0u64;
        for id in ids {
            // Unreadable rows are skipped, as in the list.
            let Ok(item) = self.get_item_by_id(id) else {
                continue;
            };
            let is_image = item.category == ContentCategory::Image;
            let image_png = if is_image {
                let Ok(png) = self.get_image_png(id) else {
                    continue;
                };
                Some(BASE64.encode(png))
            } else {
                None
            };
            bytes += image_png.as_ref().map_or(item.content.len(), String::len) as u64;
            if bytes > backup::MAX_FILE_BYTES || out.len() >= backup::MAX_ITEMS {
                return Err(backup::TOO_LARGE.to_string());
            }
            out.push(BackupItem {
                content: if is_image { String::new() } else { item.content },
                category: item.category.as_str().to_string(),
                pinned: item.is_pinned,
                metadata: item.metadata,
                created_at: item.created_at,
                image_png,
            });
        }
        Ok(out)
    }

    /// Merges a backup into the history. Existing items are never overwritten.
    ///
    /// All or nothing: the slow work (decoding, encrypting) happens first without
    /// the database lock, then every row and the new history limit are written in
    /// one transaction, so a copy made meanwhile cannot prune a half-done import.
    pub fn import_items(&self, items: Vec<BackupItem>) -> Result<ImportSummary, String> {
        let total = items.len();
        let mut prepared = Vec::with_capacity(total);
        for item in items {
            if let Some(row) = self.prepare_import(item)? {
                prepared.push(row);
            }
        }

        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(sqle)?;
        // One stamp for the whole file: the list is ordered by (updated_at, id),
        // so the file order (oldest first) is kept. Importing counts as a use, so
        // auto-delete does not remove old items at once.
        let stamp = next_stamp(&tx);
        let mut added = 0;
        for row in prepared {
            if self.insert_imported(&tx, row, stamp)? {
                added += 1;
            }
        }

        // Without this the next copy would prune what was just restored.
        let unpinned: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM clipboard_items WHERE is_pinned = 0",
                [],
                |r| r.get(0),
            )
            .map_err(sqle)?;
        let mut settings = self.get_settings();
        let raised = added > 0 && unpinned > settings.max_history;
        if raised {
            settings.max_history = unpinned;
            settings = sanitize_settings(settings);
            if unpinned > settings.max_history {
                // Dropping `tx` rolls everything back.
                return Err(format!(
                    "The history cannot hold that many items, nothing was imported: limit {}",
                    settings.max_history
                ));
            }
            Self::write_settings(&tx, &settings)?;
        }
        tx.commit().map_err(sqle)?;
        drop(conn);
        if raised {
            self.cache_settings(settings);
        }
        Ok(ImportSummary {
            added,
            skipped: total - added,
            max_history: self.get_settings().max_history,
        })
    }

    /// Validates and encrypts one backup entry. None when it is not importable.
    fn prepare_import(&self, item: BackupItem) -> Result<Option<ImportRow>, String> {
        let mut image = None;
        let mut sensitive = false;
        let (content, hash, category, metadata) = if let Some(b64) = &item.image_png {
            let Ok(png) = BASE64.decode(b64) else {
                return Ok(None);
            };
            // A small file can decode into gigabytes of pixels: check the header
            // first, with the same limit the clipboard monitor uses.
            if !images::fits_in_memory(&png) {
                return Ok(None);
            }
            let Ok((w, h, rgba)) = images::decode_png(&png) else {
                return Ok(None);
            };
            let hash = self.image_hash(w, h, &rgba);
            let Ok(processed) = images::process_rgba(w, h, rgba) else {
                return Ok(None);
            };
            let meta = serde_json::json!({ "width": w, "height": h }).to_string();
            image = Some(processed.png);
            (
                processed.thumb_data_uri,
                hash,
                ContentCategory::Image,
                Some(meta),
            )
        } else {
            if item.content.trim().is_empty() || item.content.len() > rules::MAX_TEXT_BYTES {
                return Ok(None);
            }
            let (category, mut metadata) = if item.category == "files" {
                // Pasting must never make Windows contact a server named by the file.
                let paths: Vec<&str> = item
                    .content
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                if !paths.iter().all(|p| rules::is_local_drive_path(p)) {
                    return Ok(None);
                }
                let meta = serde_json::json!({ "count": paths.len() }).to_string();
                (ContentCategory::Files, Some(meta))
            } else {
                match classifier::classify_text(&item.content) {
                    // An earlier version saved this key or password as ordinary
                    // text: restore it, marked, instead of silently dropping it.
                    (_, Some(meta)) if meta == classifier::SECRET_META => {
                        sensitive = true;
                        (ContentCategory::Text, Some(SENSITIVE_MARK.to_string()))
                    }
                    other => other,
                }
            };
            if category == ContentCategory::SensitiveOtp {
                return Ok(None);
            }
            // A text derived from a secret stays one after a restore.
            if metadata_is_sensitive(item.metadata.as_deref()) {
                sensitive = true;
                metadata = Some(mark_sensitive(metadata.as_deref()));
            }
            let hash = self.content_hash(&item.content);
            (item.content, hash, category, metadata)
        };

        Ok(Some(ImportRow {
            content: self.crypto.encrypt(&content)?,
            hash,
            category,
            metadata: self.enc_meta(metadata.as_deref())?,
            blob: match image {
                Some(png) => Some(self.crypto.encrypt_bytes(&png)?),
                None => None,
            },
            pinned: item.pinned,
            sensitive,
            created_at: item.created_at,
        }))
    }

    /// True when a new row was added.
    fn insert_imported(
        &self,
        conn: &Connection,
        row: ImportRow,
        stamp: i64,
    ) -> Result<bool, String> {
        let existing: Result<i64, _> = conn.query_row(
            "SELECT id FROM clipboard_items WHERE content_hash = ?1",
            params![row.hash],
            |r| r.get(0),
        );
        if let Ok(id) = existing {
            if row.pinned {
                conn.execute(
                    "UPDATE clipboard_items SET is_pinned = 1 WHERE id = ?1",
                    params![id],
                )
                .map_err(sqle)?;
            }
            if row.sensitive {
                self.flag_existing(conn, &row.hash)?;
            }
            return Ok(false);
        }
        conn.execute(
            "INSERT INTO clipboard_items (encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7)",
            params![row.content, row.hash, row.category.as_str(), row.pinned as i64, row.metadata, row.created_at, stamp],
        )
        .map_err(sqle)?;
        if let Some(blob) = row.blob {
            conn.execute(
                "INSERT OR REPLACE INTO image_blobs (item_id, data) VALUES (?1, ?2)",
                params![conn.last_insert_rowid(), blob],
            )
            .map_err(sqle)?;
        }
        Ok(true)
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
        // Clearing is final: nothing deleted earlier may come back afterwards.
        self.empty_trash();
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
        self.get_items_including(limit, query, filter, None)
    }

    /// Like [`Database::get_items`], but reads on past `limit` until `include` (the
    /// selected item) is in the list, if it matches at all. Only the rows that are
    /// returned (or searched) are read and decrypted.
    pub fn get_items_including(
        &self,
        limit: usize,
        query: Option<&str>,
        filter: Option<&str>,
        include: Option<i64>,
    ) -> Result<Vec<ClipboardItem>, String> {
        self.purge_expired(0);
        let q = query
            .map(|s| normalize_for_search(s.trim()))
            .filter(|s| !s.is_empty());

        let (pinned_only, category_filter) = match filter {
            None | Some("all") | Some("") => (false, None),
            Some("pinned") => (true, None),
            Some(other) => (false, Some(other)),
        };
        // Ids only: cheap, and fixes the order for the chunks read below.
        let ids: Vec<i64> = {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            let mut stmt = conn
                .prepare(
                    "SELECT id FROM clipboard_items
                     WHERE (?1 = 0 OR is_pinned = 1)
                       AND (?2 IS NULL OR category = ?2)
                       AND (?3 = 0 OR category != 'image')
                     ORDER BY is_pinned DESC, updated_at DESC, id DESC",
                )
                .map_err(sqle)?;
            let rows = stmt
                .query_map(
                    params![pinned_only as i64, category_filter, q.is_some() as i64],
                    |r| r.get(0),
                )
                .map_err(sqle)?;
            rows.filter_map(|r| r.ok()).collect()
        };
        let mut wanted = include.filter(|id| ids.contains(id));

        const CHUNK: usize = 100;
        let mut items: Vec<ClipboardItem> = Vec::new();
        'chunks: for chunk in ids.chunks(CHUNK) {
            // The lock is held only while the rows are read, never while they are
            // decrypted: the clipboard monitor needs it too.
            let raw: Vec<StoredRow> = {
                let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
                let mut stmt = conn
                    .prepare_cached(
                        "SELECT id, encrypted_content, content_hash, category, is_pinned, metadata, expires_at, created_at, updated_at
                         FROM clipboard_items WHERE id = ?1",
                    )
                    .map_err(sqle)?;
                chunk
                    .iter()
                    .filter_map(|id| {
                        stmt.query_row(params![id], |row| {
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
                        .ok()
                    })
                    .collect()
            };

            for (id, encrypted, hash, cat_str, pinned, meta, expires, created, updated) in raw {
                if items.len() >= limit && wanted.is_none() {
                    break 'chunks;
                }
                if wanted == Some(id) {
                    wanted = None;
                }
                let category = ContentCategory::parse_category(&cat_str);
                // Rows that cannot be decrypted are skipped (never shown or pasted as text).
                let content = match self.crypto.decrypt(&encrypted) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                if let Some(q) = &q {
                    if !normalize_for_search(&content).contains(q.as_str()) {
                        continue;
                    }
                }
                // Judged on the full text, before the preview is cut.
                let is_dangerous = category != ContentCategory::Image
                    && category != ContentCategory::Files
                    && textops::is_dangerous_preview(&content);
                let content = if category == ContentCategory::Image {
                    content
                } else {
                    truncate_preview(content)
                };
                items.push(ClipboardItem {
                    is_dangerous,
                    id,
                    content,
                    content_hash: hash,
                    category,
                    is_pinned: pinned != 0,
                    metadata: self.dec_meta(meta),
                    expires_at: expires,
                    created_at: created,
                    updated_at: updated,
                });
            }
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
        let category = ContentCategory::parse_category(&cat_str);
        let is_dangerous = category != ContentCategory::Image
            && category != ContentCategory::Files
            && textops::is_dangerous_command(&content);
        Ok(ClipboardItem {
            is_dangerous,
            id,
            content,
            content_hash: hash,
            category,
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
        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            Self::write_settings(&conn, &clean)?;
        }
        self.cache_settings(clean);
        Ok(())
    }

    fn write_settings(conn: &Connection, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(sqle)?;
        Ok(())
    }

    fn cache_settings(&self, settings: AppSettings) {
        match self.settings.write() {
            Ok(mut w) => *w = settings,
            Err(e) => *e.into_inner() = settings,
        }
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
    fn unreadable_rows_are_backed_up_once_and_then_removed() {
        let dir = std::env::temp_dir().join(format!("zeroclip-unread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zeroclip.db");
        let open = |key: u8| {
            Database::with_parts(Connection::open(&path).unwrap(), CryptoManager::from_key([key; 32]))
                .unwrap()
        };
        {
            let db = open(1);
            db.upsert_item("pinned", &ContentCategory::Text, None, None, 100).unwrap();
            let id = db.get_items(10, None, None).unwrap()[0].id;
            db.toggle_pin(id).unwrap();
        }
        {
            let db = open(2);
            assert!(db.history_unreadable() && db.unreadable_backed_up());
            db.upsert_item("new", &ContentCategory::Text, None, None, 100).unwrap();
        }
        {
            let db = open(2);
            assert!(!db.history_unreadable(), "the warning must not come back");
            assert_eq!(db.get_items(10, None, None).unwrap().len(), 1);
        }
        // A second lost key gets its own copy; a panic wipe removes all of them.
        let db = open(3);
        assert!(db.unreadable_backed_up());
        let second = dir.join("zeroclip.db.unreadable.2.bak");
        assert!(second.exists());
        db.remove_backup().unwrap();
        assert!(!second.exists() && !dir.join(format!("zeroclip.db{BACKUP_SUFFIX}")).exists());
        drop(db);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_password_in_an_old_backup_is_restored_marked_and_never_burns() {
        let db = test_db();
        let item = |content: &str| BackupItem {
            content: content.to_string(),
            category: "text".to_string(),
            pinned: false,
            metadata: None,
            created_at: 1,
            image_png: None,
        };
        db.import_items(vec![item("password: Ab12cd34"), item("482915")])
            .unwrap();
        let items = db.get_items(10, None, None).unwrap();
        assert_eq!(items.len(), 1, "a one-time code is still not imported");
        assert_eq!(items[0].category, ContentCategory::Text);
        assert_eq!(items[0].expires_at, None);
        assert!(metadata_is_sensitive(items[0].metadata.as_deref()));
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

    #[test]
    fn delete_can_be_undone_once() {
        let db = test_db();
        db.upsert_item("keep me", &ContentCategory::Text, None, None, 100)
            .unwrap();
        let id = db.get_items(10, None, None).unwrap()[0].id;
        db.delete_item(id).unwrap();
        assert!(db.get_items(10, None, None).unwrap().is_empty());
        assert_eq!(db.trash_status().count, 1);
        assert_eq!(db.restore_deleted().unwrap(), Some(id));
        assert_eq!(db.get_items(10, None, None).unwrap()[0].content, "keep me");
        assert_eq!(db.restore_deleted().unwrap(), None);
    }

    #[test]
    fn undo_time_runs_out_and_clearing_is_final() {
        let db = test_db();
        for text in ["one", "two"] {
            db.upsert_item(text, &ContentCategory::Text, None, None, 100)
                .unwrap();
        }
        let ids: Vec<i64> = db.get_items(10, None, None).unwrap().iter().map(|i| i.id).collect();
        db.delete_item(ids[0]).unwrap();
        db.trash_lock()[0].deadline = Instant::now();
        assert_eq!(db.restore_deleted().unwrap(), None);
        db.delete_item(ids[1]).unwrap();
        db.clear_unpinned().unwrap();
        assert_eq!(db.trash_status().count, 0);
    }

    #[test]
    fn backup_moves_history_to_another_key() {
        let source = test_db();
        source
            .upsert_item("pinned text", &ContentCategory::Text, None, None, 100)
            .unwrap();
        source
            .upsert_item("123456", &ContentCategory::SensitiveOtp, None, Some(Utc::now().timestamp() + 60), 100)
            .unwrap();
        source
            .upsert_item("https://example.com", &ContentCategory::Link, None, None, 100)
            .unwrap();
        let pinned = source.get_items(10, Some("pinned"), None).unwrap()[0].id;
        source.toggle_pin(pinned).unwrap();
        assert_eq!(source.export_items(true).unwrap().len(), 1);
        let all = source.export_items(false).unwrap();
        assert_eq!(all.len(), 2, "one-time codes are never exported");

        let conn = Connection::open_in_memory().unwrap();
        let target = Database::with_parts(conn, CryptoManager::from_key([1u8; 32])).unwrap();
        let first = target.import_items(all.clone()).unwrap();
        assert_eq!((first.added, first.skipped), (2, 0));
        let second = target.import_items(all).unwrap();
        assert_eq!((second.added, second.skipped), (0, 2));
        let items = target.get_items(10, None, None).unwrap();
        assert!(items.iter().any(|i| i.is_pinned && i.content == "pinned text"));
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    fn db() -> Database {
        let conn = Connection::open_in_memory().unwrap();
        Database::with_parts(conn, CryptoManager::from_key([9u8; 32])).unwrap()
    }

    fn item(content: &str, category: &str) -> BackupItem {
        BackupItem {
            content: content.into(),
            category: category.into(),
            pinned: false,
            metadata: None,
            created_at: 1,
            image_png: None,
        }
    }

    fn texts(prefix: &str, n: usize) -> Vec<BackupItem> {
        (0..n)
            .map(|i| item(&format!("{prefix} {i:03}"), "text"))
            .collect()
    }

    fn copy(db: &Database, text: &str) {
        let max = db.get_settings().max_history;
        db.upsert_item(text, &ContentCategory::Text, None, None, max)
            .unwrap();
    }

    fn all(db: &Database) -> Vec<String> {
        let items = db.get_items(1000, None, None).unwrap();
        items.into_iter().map(|i| i.content).collect()
    }

    fn set_max(db: &Database, max: i64) {
        let mut s = db.get_settings();
        s.max_history = max;
        db.save_settings(&s).unwrap();
    }

    #[test]
    fn a_large_import_keeps_the_file_order() {
        let db = db();
        db.import_items(texts("item", 200)).unwrap();
        let list = all(&db);
        assert_eq!(list.first().unwrap(), "item 199");
        assert_eq!(list.last().unwrap(), "item 000");
        copy(&db, "newer");
        assert_eq!(all(&db).first().unwrap(), "newer");
    }

    #[test]
    fn a_copy_after_an_import_prunes_nothing() {
        let db = db();
        set_max(&db, 50);
        for i in 0..50 {
            copy(&db, &format!("old {i}"));
        }
        db.import_items(texts("imp", 40)).unwrap();
        copy(&db, "one more");
        let list = all(&db);
        assert!(list.iter().filter(|c| c.starts_with("old")).count() >= 49);
        assert_eq!(list.iter().filter(|c| c.starts_with("imp")).count(), 40);
    }

    #[test]
    fn a_failed_import_changes_nothing() {
        let db = db();
        db.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER boom BEFORE INSERT ON clipboard_items
                 WHEN (SELECT COUNT(*) FROM clipboard_items) >= 5
                 BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
            )
            .unwrap();
        assert!(db.import_items(texts("x", 10)).is_err());
        assert!(all(&db).is_empty());
    }

    #[test]
    fn imported_file_lists_must_be_local() {
        let db = db();
        let r = db
            .import_items(vec![
                item(r"\\attacker.example\share\photo.jpg", "files"),
                item("C:\\ok.txt\n\\\\?\\UNC\\host\\x", "files"),
                item(r"D:\pictures\photo.jpg", "files"),
            ])
            .unwrap();
        assert_eq!((r.added, r.skipped), (1, 2));
        assert_eq!(all(&db), [r"D:\pictures\photo.jpg"]);
    }

    #[test]
    fn an_oversized_picture_is_not_imported() {
        let db = db();
        let mut png = Vec::new();
        image::GrayImage::new(6000, 6000)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut big = item("", "image");
        big.image_png = Some(BASE64.encode(&png));
        let r = db.import_items(vec![big]).unwrap();
        assert_eq!((r.added, r.skipped), (0, 1));
    }

    #[test]
    fn text_derived_from_a_card_stays_marked() {
        let db = db();
        db.upsert_item(
            "6037991234567890",
            &ContentCategory::BankCard,
            None,
            None,
            100,
        )
        .unwrap();
        let card = db.get_items(1, None, None).unwrap().remove(0);
        let (first, _) = db
            .add_transformed(&card, "NjAzNw==", &ContentCategory::Text, None)
            .unwrap();
        assert_eq!(first.metadata.as_deref(), Some(SENSITIVE_MARK));
        let (second, _) = db
            .add_transformed(&first, "again", &ContentCategory::Text, None)
            .unwrap();
        assert_eq!(second.metadata.as_deref(), Some(SENSITIVE_MARK));
    }

    #[test]
    fn a_failed_undo_can_be_retried() {
        let db = db();
        copy(&db, "keep me");
        let id = db.get_items(1, None, None).unwrap()[0].id;
        db.delete_item(id).unwrap();
        let run = |sql: &str| db.conn.lock().unwrap().execute_batch(sql).unwrap();
        run("CREATE TRIGGER boom BEFORE INSERT ON clipboard_items
             BEGIN SELECT RAISE(ABORT, 'disk full'); END;");
        assert!(db.restore_deleted().is_err());
        run("DROP TRIGGER boom;");
        assert_eq!(db.restore_deleted().unwrap(), Some(id));
        assert_eq!(all(&db), ["keep me"]);
    }

    #[test]
    fn an_import_the_history_cannot_hold_changes_nothing() {
        let db = db();
        copy(&db, "mine");
        let before = db.get_settings().max_history;
        assert!(db.import_items(texts("n", 20_000)).is_err());
        assert_eq!(all(&db), ["mine"]);
        assert_eq!(db.get_settings().max_history, before);
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;
    use crate::models::metadata_is_sensitive;

    fn db() -> Database {
        let conn = Connection::open_in_memory().unwrap();
        Database::with_parts(conn, CryptoManager::from_key([9u8; 32])).unwrap()
    }

    fn add(db: &Database, text: &str) {
        db.upsert_item(text, &ContentCategory::Text, None, None, 1000)
            .unwrap();
    }

    fn derived_secret(db: &Database) -> ClipboardItem {
        let burn = Utc::now().timestamp() + 30;
        db.upsert_item(
            "123456",
            &ContentCategory::SensitiveOtp,
            None,
            Some(burn),
            100,
        )
        .unwrap();
        let otp = db.get_items(10, None, None).unwrap().remove(0);
        db.add_transformed(&otp, "MTIzNDU2", &ContentCategory::Text, None)
            .unwrap()
            .0
    }

    #[test]
    fn copying_a_derived_secret_again_keeps_its_mark_and_timer() {
        let db = db();
        let derived = derived_secret(&db);
        add(&db, "MTIzNDU2");
        let again = db.get_item_by_id(derived.id).unwrap();
        assert!(metadata_is_sensitive(again.metadata.as_deref()));
        assert!(again.expires_at.is_some());
    }

    #[test]
    fn a_backup_restore_keeps_the_secret_mark() {
        let source = db();
        let mark = mark_sensitive(None);
        source
            .upsert_item("NjAzNw==", &ContentCategory::Text, Some(&mark), None, 100)
            .unwrap();
        let items = source.export_items(false).unwrap();
        let target = db();
        target.import_items(items.clone()).unwrap();
        let restored = target.get_items(10, None, None).unwrap().remove(0);
        assert!(metadata_is_sensitive(restored.metadata.as_deref()));
        // Also when the same text is already there without the mark.
        let other = db();
        add(&other, "NjAzNw==");
        other.import_items(items).unwrap();
        let merged = other.get_items(10, None, None).unwrap().remove(0);
        assert!(metadata_is_sensitive(merged.metadata.as_deref()));
    }

    #[test]
    fn a_clock_set_back_does_not_prune_the_new_copy() {
        let db = db();
        add(&db, "old one");
        add(&db, "old two");
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE clipboard_items SET updated_at = updated_at + 86400",
                [],
            )
            .unwrap();
        }
        db.upsert_item("new", &ContentCategory::Text, None, None, 2)
            .unwrap();
        let items = db.get_items(10, None, None).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content, "new");
    }

    #[test]
    fn the_list_is_paged_but_keeps_the_selected_item() {
        let db = db();
        for i in 0..250 {
            add(&db, &format!("item {i}"));
        }
        let page = db.get_items(50, None, None).unwrap();
        assert_eq!(page.len(), 50);
        assert_eq!(page[0].content, "item 249");
        let oldest = db.get_items(1000, None, None).unwrap().pop().unwrap();
        let with_selected = db
            .get_items_including(50, None, None, Some(oldest.id))
            .unwrap();
        assert_eq!(with_selected.len(), 250);
        // An id that no longer exists does not load everything.
        let missing = db.get_items_including(50, None, None, Some(-1)).unwrap();
        assert_eq!(missing.len(), 50);
        // Search and filters still look through the whole history.
        assert_eq!(db.get_items(50, Some("item 0"), None).unwrap().len(), 1);
        assert_eq!(db.get_items(50, None, Some("text")).unwrap().len(), 50);
        assert!(db.get_items(50, None, Some("pinned")).unwrap().is_empty());
    }

    #[test]
    fn the_trash_reports_when_its_count_changes_next() {
        let db = db();
        add(&db, "a");
        let id = db.get_items(1, None, None).unwrap()[0].id;
        db.delete_item(id).unwrap();
        let status = db.trash_status();
        assert_eq!(status.count, 1);
        assert!(status.next_expiry_ms > 0);
        assert!(status.next_expiry_ms <= status.seconds_left * 1000);
    }
}

#[cfg(test)]
mod release_tests {
    use super::*;
    use crate::crypto::CryptoManager;

    fn db() -> Database {
        Database::with_parts(
            Connection::open_in_memory().unwrap(),
            CryptoManager::from_key([9u8; 32]),
        )
        .unwrap()
    }

    fn add(db: &Database, text: &str, category: ContentCategory, metadata: Option<&str>) {
        db.upsert_item(text, &category, metadata, None, 100).unwrap();
    }

    #[test]
    fn undo_onto_a_newer_copy_keeps_the_secret_flag() {
        let db = db();
        add(&db, "derived", ContentCategory::Text, Some(SENSITIVE_MARK));
        let id = db.get_items(1, None, None).unwrap()[0].id;
        db.delete_item(id).unwrap();
        add(&db, "derived", ContentCategory::Text, None);
        db.restore_deleted().unwrap();
        let item = &db.get_items(1, None, None).unwrap()[0];
        assert!(metadata_is_sensitive(item.metadata.as_deref()));
    }

    #[test]
    fn left_out_secrets_are_counted() {
        let db = db();
        add(&db, "a-code", ContentCategory::SensitiveOtp, None);
        add(&db, "hello", ContentCategory::Text, None);
        assert_eq!(db.count_never_exported(false).unwrap(), 1);
        assert_eq!(db.count_never_exported(true).unwrap(), 0);
        assert_eq!(db.export_items(false).unwrap().len(), 1);
    }

    #[test]
    fn a_text_made_from_a_jwt_is_flagged() {
        let db = db();
        add(&db, "token", ContentCategory::JsonJwt, Some(r#"{"kind":"jwt"}"#));
        let original = db.get_items(1, None, None).unwrap()[0].clone();
        let (item, _) = db
            .add_transformed(&original, "claims", &ContentCategory::Text, None)
            .unwrap();
        assert!(metadata_is_sensitive(item.metadata.as_deref()));
    }
}
