use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use keyring::Entry;
use rand::RngCore;
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

const KEYRING_SERVICE: &str = "com.kourosh242.zeroclip";
const KEYRING_USER: &str = "master_key";

pub struct CryptoManager {
    key: [u8; 32],
}

impl Drop for CryptoManager {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl CryptoManager {
    /// Loads the 256-bit master key from Windows Credential Manager,
    /// or generates a new CSPRNG key on first launch and stores it securely.
    pub fn init() -> Result<Self, String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| format!("Keyring entry error: {}", e))?;

        let key = match entry.get_password() {
            Ok(mut encoded) => {
                let mut decoded = BASE64
                    .decode(encoded.trim())
                    .map_err(|e| format!("Failed to decode master key: {}", e))?;
                encoded.zeroize();
                if decoded.len() != 32 {
                    decoded.zeroize();
                    return Err("Invalid master key length in keyring".to_string());
                }
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&decoded);
                decoded.zeroize();
                arr
            }
            Err(_) => {
                let mut new_key = [0u8; 32];
                OsRng.fill_bytes(&mut new_key);
                let mut encoded = BASE64.encode(new_key);
                entry
                    .set_password(&encoded)
                    .map_err(|e| format!("Failed to store master key in keyring: {}", e))?;
                encoded.zeroize();
                new_key
            }
        };

        Ok(Self { key })
    }

    /// Encrypts plaintext using AES-256-GCM with a random 96-bit nonce.
    /// Returns base64(nonce || ciphertext).
    pub fn encrypt(&self, plaintext: &str) -> Result<String, String> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|e| format!("Encryption error: {}", e))?;

        let mut combined = Vec::with_capacity(12 + ciphertext.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ciphertext);

        Ok(BASE64.encode(combined))
    }

    /// Decrypts base64(nonce || ciphertext) using AES-256-GCM.
    pub fn decrypt(&self, encoded: &str) -> Result<String, String> {
        let combined = BASE64
            .decode(encoded)
            .map_err(|e| format!("Base64 decode error: {}", e))?;

        if combined.len() < 13 {
            return Err("Ciphertext too short".to_string());
        }

        let (nonce_bytes, ciphertext) = combined.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| format!("Cipher init error: {}", e))?;

        let mut plaintext_bytes = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| format!("Decryption error: {}", e))?;

        let result = String::from_utf8(plaintext_bytes.clone())
            .map_err(|e| format!("UTF-8 decode error: {}", e))?;
        plaintext_bytes.zeroize();

        Ok(result)
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let result = hasher.finalize();
    result.iter().map(|b| format!("{:02x}", b)).collect()
}
