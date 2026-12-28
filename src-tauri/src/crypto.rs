use aes_gcm::{
    aead::{Aead, AeadInPlace, KeyInit, OsRng},
    Aes256Gcm, Nonce, Tag,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use keyring::Entry;
use rand::RngCore;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

const KEYRING_SERVICE: &str = "com.kourosh242.zeroclip";
const KEYRING_USER: &str = "master_key";
const HASH_KEY_CONTEXT: &[u8] = b"zeroclip/content-hash/v1";

pub struct CryptoManager {
    key: [u8; 32],
    /// Sub-key used only for keyed content fingerprints (never for encryption).
    hash_key: [u8; 32],
}

impl Drop for CryptoManager {
    fn drop(&mut self) {
        self.key.zeroize();
        self.hash_key.zeroize();
    }
}

fn derive_hash_key(key: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(HASH_KEY_CONTEXT);
    hasher.update(key);
    hasher.finalize().into()
}

/// HMAC-SHA256 (RFC 2104) over the concatenation of `parts`.
#[allow(clippy::needless_range_loop)]
pub fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut k = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key);
        k[..32].copy_from_slice(&digest);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for idx in 0..BLOCK {
        ipad[idx] ^= k[idx];
        opad[idx] ^= k[idx];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    for p in parts {
        inner.update(p);
    }
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    k.zeroize();
    ipad.zeroize();
    opad.zeroize();
    outer.finalize().into()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

impl CryptoManager {
    /// Loads the 256-bit master key from Windows Credential Manager, or generates a new
    /// CSPRNG key **only** when the credential does not exist yet.
    ///
    /// Any other keyring failure (locked store, access denied, ...) is returned as an
    /// error and the stored key is left untouched, so a transient failure can never
    /// overwrite the key and make the whole history undecryptable.
    pub fn init() -> Result<Self, String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| format!("Keyring entry error: {}", e))?;

        let key = match entry.get_password() {
            Ok(encoded) => {
                let encoded = Zeroizing::new(encoded);
                let decoded = Zeroizing::new(
                    BASE64
                        .decode(encoded.trim())
                        .map_err(|e| format!("Failed to decode master key: {}", e))?,
                );
                if decoded.len() != 32 {
                    return Err("Invalid master key length in keyring".to_string());
                }
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&decoded);
                arr
            }
            Err(keyring::Error::NoEntry) => {
                let mut new_key = [0u8; 32];
                OsRng.fill_bytes(&mut new_key);
                let encoded = Zeroizing::new(BASE64.encode(new_key));
                entry
                    .set_password(&encoded)
                    .map_err(|e| format!("Failed to store master key in keyring: {}", e))?;
                new_key
            }
            Err(e) => {
                return Err(format!(
                    "Windows Credential Manager is not available ({}). Your history was not modified.",
                    e
                ));
            }
        };

        Ok(Self::from_key(key))
    }

    pub fn from_key(key: [u8; 32]) -> Self {
        let hash_key = derive_hash_key(&key);
        Self { key, hash_key }
    }

    /// Keyed fingerprint (HMAC-SHA256, hex) used for de-duplication. Unlike a plain
    /// SHA-256 it cannot be brute-forced from the database file alone.
    pub fn hmac_hex(&self, parts: &[&[u8]]) -> String {
        to_hex(&hmac_sha256(&self.hash_key, parts))
    }

    /// AES-256-GCM with a fresh random 96-bit nonce from the OS CSPRNG for every call.
    /// Returns `nonce || ciphertext || tag`.
    pub fn encrypt_bytes(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|_| "Encryption error".to_string())?;

        let mut combined = Vec::with_capacity(12 + ciphertext.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ciphertext);
        Ok(combined)
    }

    pub fn decrypt_bytes(&self, combined: &[u8]) -> Result<Vec<u8>, String> {
        if combined.len() < 13 {
            return Err("Ciphertext too short".to_string());
        }
        let (nonce_bytes, ciphertext) = combined.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;
        cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| "Decryption error".to_string())
    }

    /// [`CryptoManager::encrypt_bytes`] inside one buffer: `buf[offset..offset + 12]`
    /// is reserved for the nonce, the rest is the plain text. Appends the tag.
    pub fn encrypt_in_place(&self, buf: &mut Vec<u8>, offset: usize) -> Result<(), String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        buf[offset..offset + 12].copy_from_slice(&nonce_bytes);
        let tag = cipher
            .encrypt_in_place_detached(
                Nonce::from_slice(&nonce_bytes),
                &[],
                &mut buf[offset + 12..],
            )
            .map_err(|_| "Encryption error".to_string())?;
        buf.extend_from_slice(&tag);
        Ok(())
    }

    /// Opens `nonce || ciphertext || tag` starting at `offset`, in place. Returns
    /// where the plain text now is.
    pub fn decrypt_in_place(
        &self,
        buf: &mut [u8],
        offset: usize,
    ) -> Result<std::ops::Range<usize>, String> {
        if buf.len() < offset + 12 + 16 {
            return Err("Ciphertext too short".to_string());
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;
        let (start, end) = (offset + 12, buf.len() - 16);
        let nonce = *Nonce::from_slice(&buf[offset..start]);
        let tag = *Tag::from_slice(&buf[end..]);
        cipher
            .decrypt_in_place_detached(&nonce, &[], &mut buf[start..end], &tag)
            .map_err(|_| "Decryption error".to_string())?;
        Ok(start..end)
    }

    /// Returns base64(nonce || ciphertext).
    pub fn encrypt(&self, plaintext: &str) -> Result<String, String> {
        Ok(BASE64.encode(self.encrypt_bytes(plaintext.as_bytes())?))
    }

    pub fn decrypt(&self, encoded: &str) -> Result<String, String> {
        let combined = BASE64
            .decode(encoded)
            .map_err(|_| "Base64 decode error".to_string())?;
        let plaintext = self.decrypt_bytes(&combined)?;
        String::from_utf8(plaintext).map_err(|_| "UTF-8 decode error".to_string())
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    to_hex(&hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc4231_test_case_1() {
        let key = [0x0bu8; 20];
        let mac = hmac_sha256(&key, &[b"Hi There"]);
        assert_eq!(
            to_hex(&mac),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn hmac_parts_equal_concatenation() {
        let key = b"k";
        assert_eq!(
            hmac_sha256(key, &[b"ab", b"cd"]),
            hmac_sha256(key, &[b"abcd"])
        );
    }

    #[test]
    fn encrypt_roundtrip_and_fresh_nonce() {
        let c = CryptoManager::from_key([7u8; 32]);
        let a = c.encrypt("secret 123").unwrap();
        let b = c.encrypt("secret 123").unwrap();
        assert_ne!(a, b, "nonce must differ between encryptions");
        assert_eq!(c.decrypt(&a).unwrap(), "secret 123");
        assert_eq!(c.decrypt(&b).unwrap(), "secret 123");
    }

    #[test]
    fn tampered_or_garbage_ciphertext_is_an_error_not_a_panic() {
        let c = CryptoManager::from_key([7u8; 32]);
        let mut bytes = c.encrypt_bytes(b"hello").unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        assert!(c.decrypt_bytes(&bytes).is_err());
        assert!(c.decrypt("not base64 !!").is_err());
        assert!(c.decrypt("AAAA").is_err());
    }

    #[test]
    fn wrong_key_cannot_decrypt() {
        let a = CryptoManager::from_key([1u8; 32]);
        let b = CryptoManager::from_key([2u8; 32]);
        let enc = a.encrypt("x").unwrap();
        assert!(b.decrypt(&enc).is_err());
    }

    #[test]
    fn content_hash_is_keyed() {
        let a = CryptoManager::from_key([1u8; 32]);
        let b = CryptoManager::from_key([2u8; 32]);
        assert_ne!(a.hmac_hex(&[b"123456"]), b.hmac_hex(&[b"123456"]));
        assert_ne!(a.hmac_hex(&[b"123456"]), sha256_hex("123456"));
    }
}
