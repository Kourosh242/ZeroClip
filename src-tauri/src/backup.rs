//! Password-protected backup file.
//!
//! Layout: `ZCBK1` | 16-byte salt | AES-256-GCM (12-byte nonce + ciphertext) of a
//! JSON payload. The key is derived from the password with Argon2id, so the file
//! does not depend on Windows Credential Manager and can be restored on a new PC.

use crate::crypto::CryptoManager;
use argon2::Argon2;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use zeroize::Zeroizing;

const MAGIC: &[u8] = b"ZCBK1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
const FORMAT_VERSION: u32 = 1;
pub const MIN_PASSWORD_CHARS: usize = 8;
/// Larger files are refused instead of being read into memory. A 32-bit build has
/// 2 GB of address space, and a backup is held about twice while it is built or read.
pub const MAX_FILE_BYTES: u64 = if cfg!(target_pointer_width = "32") {
    256 * 1024 * 1024
} else {
    512 * 1024 * 1024
};
/// More entries than this are refused, on export and on import.
pub const MAX_ITEMS: usize = 100_000;
pub const TOO_LARGE: &str =
    "The backup would be too large to restore. Try exporting pinned items only";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupItem {
    pub content: String,
    pub category: String,
    pub pinned: bool,
    pub metadata: Option<String>,
    pub created_at: i64,
    /// Base64 PNG, only for images.
    pub image_png: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Payload {
    version: u32,
    #[serde(deserialize_with = "bounded_items")]
    items: Vec<BackupItem>,
}

/// Stops at [`MAX_ITEMS`] while reading, before millions of tiny entries are
/// allocated.
fn bounded_items<'de, D>(deserializer: D) -> Result<Vec<BackupItem>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Bounded;
    impl<'de> serde::de::Visitor<'de> for Bounded {
        type Value = Vec<BackupItem>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of backup items")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some(item) = seq.next_element()? {
                if out.len() >= MAX_ITEMS {
                    return Err(serde::de::Error::custom("too many items"));
                }
                out.push(item);
            }
            Ok(out)
        }
    }
    deserializer.deserialize_seq(Bounded)
}

fn cipher(password: &str, salt: &[u8]) -> Result<CryptoManager, String> {
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| format!("Key derivation failed: {e}"))?;
    Ok(CryptoManager::from_key(*key))
}

pub fn check_password(password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(format!(
            "The password needs at least {MIN_PASSWORD_CHARS} characters"
        ));
    }
    Ok(())
}

/// Writes next to the target first and flushes to disk before renaming, so a
/// failure never damages an older backup.
pub fn write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let result = std::fs::File::create(&temp)
        .and_then(|mut file| {
            file.write_all(data)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// `items` are stored in the given order (oldest first).
pub fn seal(password: &str, items: Vec<BackupItem>) -> Result<Vec<u8>, String> {
    check_password(password)?;
    if items.len() > MAX_ITEMS {
        return Err(TOO_LARGE.to_string());
    }
    let payload = Payload {
        version: FORMAT_VERSION,
        items,
    };
    let mut salt = [0u8; SALT_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    let cipher = cipher(password, &salt)?;

    // One buffer: the JSON is written into the file image and encrypted there.
    // Wiped on every error path, while it may still hold plain text.
    let estimate: usize = payload
        .items
        .iter()
        .map(|i| i.content.len() + i.image_png.as_ref().map_or(0, String::len) + 160)
        .sum();
    let mut out = Zeroizing::new(Vec::with_capacity(estimate + estimate / 16 + 1024));
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    let header = out.len();
    out.resize(header + NONCE_LEN, 0);
    serde_json::to_writer(&mut *out, &payload).map_err(|e| e.to_string())?;
    drop(payload);
    // The tag comes on top.
    if (out.len() + TAG_LEN) as u64 > MAX_FILE_BYTES {
        return Err(TOO_LARGE.to_string());
    }
    cipher.encrypt_in_place(&mut out, header)?;
    Ok(std::mem::take(&mut *out))
}

/// Decrypts `file` in its own buffer, so a large backup is not held twice.
pub fn open(password: &str, mut file: Vec<u8>) -> Result<Vec<BackupItem>, String> {
    if !file.starts_with(MAGIC) {
        return Err("This is not a ZeroClip backup file".to_string());
    }
    let header = MAGIC.len() + SALT_LEN;
    if file.len() <= header {
        return Err("The backup file is damaged".to_string());
    }
    let cipher = cipher(password, &file[MAGIC.len()..header])?;
    let plain = cipher
        .decrypt_in_place(&mut file, header)
        .map_err(|_| "Wrong password, or the backup file is damaged".to_string())?;
    let parsed = serde_json::from_slice::<Payload>(&file[plain.clone()]);
    zeroize::Zeroize::zeroize(&mut file[plain]);
    let payload = parsed.map_err(|_| "The backup file is damaged".to_string())?;
    if payload.version != FORMAT_VERSION {
        return Err("This backup was made by a newer ZeroClip".to_string());
    }
    Ok(payload.items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> BackupItem {
        BackupItem {
            content: "سلام".to_string(),
            category: "text".to_string(),
            pinned: true,
            metadata: None,
            created_at: 1,
            image_png: None,
        }
    }

    #[test]
    fn round_trip_and_wrong_password() {
        let file = seal("correct horse", vec![item()]).unwrap();
        assert_eq!(
            open("correct horse", file.clone()).unwrap()[0].content,
            "سلام"
        );
        assert!(open("wrong password", file.clone()).is_err());
        assert!(open("correct horse", b"hello".to_vec()).is_err());
    }

    #[test]
    fn short_passwords_are_refused() {
        assert!(seal("1234567", vec![item()]).is_err());
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    #[test]
    fn too_many_entries_are_refused_while_reading() {
        let one = r#"{"content":"x","category":"text","pinned":false,"metadata":null,"created_at":1,"image_png":null}"#;
        let list = |n: usize| format!(r#"{{"version":1,"items":[{}]}}"#, vec![one; n].join(","));
        assert!(serde_json::from_str::<Payload>(&list(3)).is_ok());
        assert!(serde_json::from_str::<Payload>(&list(MAX_ITEMS + 1)).is_err());
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;

    /// The layout written by earlier builds: header, then `encrypt_bytes`.
    #[test]
    fn a_backup_in_the_old_layout_still_opens() {
        let json = br#"{"version":1,"items":[{"content":"old","category":"text","pinned":false,"metadata":null,"created_at":1,"image_png":null}]}"#;
        let salt = [7u8; SALT_LEN];
        let mut file = MAGIC.to_vec();
        file.extend_from_slice(&salt);
        file.extend(
            cipher("correct horse", &salt)
                .unwrap()
                .encrypt_bytes(json)
                .unwrap(),
        );
        assert_eq!(open("correct horse", file).unwrap()[0].content, "old");
    }
}
