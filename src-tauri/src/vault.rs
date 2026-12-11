//! AES-256-GCM vault with an Argon2id-derived key, backing the Locked folder.

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{AeadCore, Aes256Gcm, Key, Nonce};
use argon2::Argon2;
use base64::Engine;
use rand::RngCore;
use std::sync::Mutex;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
/// Minimum passphrase length for a new vault. See `unlock` for the rationale.
pub const MIN_PASSPHRASE_CHARS: usize = 12;

pub struct Vault {
    key: Mutex<Option<[u8; 32]>>,
    salt: Mutex<Option<[u8; SALT_LEN]>>,
    /// Salt is persisted so locked clips survive a restart.
    salt_file: Mutex<Option<std::path::PathBuf>>,
}

impl Vault {
    pub fn new() -> Self {
        Vault {
            key: Mutex::new(None),
            salt: Mutex::new(None),
            salt_file: Mutex::new(None),
        }
    }

    /// Point the vault at its persistent salt location and load a salt if one exists.
    pub fn with_salt_file(dir: &std::path::Path) -> Self {
        let v = Vault::new();
        let path = dir.join("vault.salt");
        if let Ok(existing) = std::fs::read_to_string(&path) {
            let trimmed = existing.trim();
            if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
                if raw.len() == SALT_LEN {
                    let mut a = [0u8; SALT_LEN];
                    a.copy_from_slice(&raw);
                    if let Ok(mut s) = v.salt.lock() {
                        *s = Some(a);
                    }
                }
            }
        }
        if let Ok(mut f) = v.salt_file.lock() {
            *f = Some(path);
        }
        v
    }

    pub fn is_unlocked(&self) -> bool {
        self.key.lock().map(|k| k.is_some()).unwrap_or(false)
    }

    pub fn lock(&self) {
        if let Ok(mut k) = self.key.lock() {
            if let Some(bytes) = k.as_mut() {
                // Best-effort zeroisation of the in-memory key.
                for b in bytes.iter_mut() {
                    *b = 0;
                }
            }
            *k = None;
        }
    }

    /// Derive a key from `passphrase`. `salt_b64` is supplied when unlocking an
    /// existing vault, omitted when creating one.
    pub fn unlock(&self, passphrase: &str, salt_b64: Option<&str>) -> Result<String, String> {
        // Minimum length is 12 characters, not 4. The vault is exposed to offline
        // attack (the ciphertext and the salt both sit on disk), so a short
        // passphrase makes the AES-256/Argon2id construction irrelevant: a 4-character
        // space is crackable in minutes regardless of KDF cost. Count chars, not bytes,
        // and do not trim - the KDF hashes the passphrase exactly as given.
        let chars = passphrase.chars().count();
        let existing = self.salt_b64().is_some() || salt_b64.is_some();
        if !existing && chars < MIN_PASSPHRASE_CHARS {
            return Err(format!(
                "Passphrase must be at least {MIN_PASSPHRASE_CHARS} characters."
            ));
        }
        if existing && passphrase.is_empty() {
            return Err("Enter your vault passphrase.".into());
        }
        if !existing {
            let unique = passphrase.chars().collect::<std::collections::HashSet<_>>().len();
            if unique < 4 {
                return Err("Passphrase is too repetitive.".into());
            }
        }
        let b64 = base64::engine::general_purpose::STANDARD;

        let salt: [u8; SALT_LEN] = match salt_b64 {
            Some(s) => {
                let raw = b64.decode(s).map_err(|_| "Stored vault salt is corrupt.".to_string())?;
                if raw.len() != SALT_LEN {
                    return Err("Stored vault salt has the wrong length.".into());
                }
                let mut a = [0u8; SALT_LEN];
                a.copy_from_slice(&raw);
                a
            }
            None => {
                let mut a = [0u8; SALT_LEN];
                OsRng.fill_bytes(&mut a);
                a
            }
        };

        let mut key = [0u8; 32];
        Argon2::default()
            .hash_password_into(passphrase.as_bytes(), &salt, &mut key)
            .map_err(|e| format!("key derivation failed: {e}"))?;

        *self.key.lock().map_err(|_| "vault key lock poisoned")? = Some(key);
        // Scrub this stack copy so the key does not linger in a dead frame.
        key.fill(0);
        *self.salt.lock().map_err(|_| "vault salt lock poisoned")? = Some(salt);

        // Persist the salt so this passphrase still works after a restart.
        if let Ok(f) = self.salt_file.lock() {
            if let Some(path) = f.as_ref() {
                let _ = std::fs::write(path, b64.encode(salt));
            }
        }

        Ok(b64.encode(salt))
    }

    pub fn salt_b64(&self) -> Option<String> {
        self.salt
            .lock()
            .ok()
            .and_then(|s| s.map(|s| base64::engine::general_purpose::STANDARD.encode(s)))
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String, String> {
        let guard = self.key.lock().map_err(|_| "vault key lock poisoned")?;
        let key_bytes = guard.as_ref().ok_or("Vault is locked.")?;
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key_bytes));
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

        let ct = cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|_| "Encryption failed.".to_string())?;

        let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
        out.extend_from_slice(nonce.as_slice());
        out.extend_from_slice(&ct);
        Ok(base64::engine::general_purpose::STANDARD.encode(out))
    }

    pub fn decrypt(&self, payload_b64: &str) -> Result<String, String> {
        let guard = self.key.lock().map_err(|_| "vault key lock poisoned")?;
        let key_bytes = guard.as_ref().ok_or("Vault is locked.")?;

        let raw = base64::engine::general_purpose::STANDARD
            .decode(payload_b64)
            .map_err(|_| "Vault payload is corrupt.".to_string())?;
        if raw.len() <= NONCE_LEN {
            return Err("Vault payload is truncated.".into());
        }
        let (nonce_bytes, ct) = raw.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key_bytes));
        let nonce = Nonce::from_slice(nonce_bytes);

        let pt = cipher
            .decrypt(nonce, ct)
            .map_err(|_| "Wrong passphrase, or the data is damaged.".to_string())?;
        String::from_utf8(pt).map_err(|_| "Decrypted data is not valid UTF-8.".into())
    }
}
