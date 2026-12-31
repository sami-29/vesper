use std::collections::HashMap;
use std::sync::Mutex;

use vesper_core::companion::generate_secret_token;

use crate::StorageError;

/// Abstraction over OS-backed secret storage for Vault encryption keys (ADR 0013).
pub trait VaultKeyStore: Send + Sync {
    fn load_or_create_key(&self, slot: &str) -> Result<String, StorageError>;
    fn delete_key(&self, slot: &str) -> Result<(), StorageError>;
}

/// OS secure keychain integration (Windows Credential Manager, macOS Keychain, Linux Secret Service).
#[derive(Debug, Clone)]
pub struct OsKeychain {
    service: String,
}

impl Default for OsKeychain {
    fn default() -> Self {
        Self {
            service: "vesper-vault".to_string(),
        }
    }
}

impl OsKeychain {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

impl VaultKeyStore for OsKeychain {
    fn load_or_create_key(&self, slot: &str) -> Result<String, StorageError> {
        let entry = keyring::Entry::new(&self.service, slot)
            .map_err(|err| StorageError::Keychain(err.to_string()))?;

        match entry.get_password() {
            Ok(existing) if !existing.is_empty() => Ok(existing),
            Ok(_) | Err(keyring::Error::NoEntry) => {
                let key = generate_secret_token().ok_or_else(|| {
                    StorageError::Keychain("OS random generator unavailable".to_string())
                })?;
                entry
                    .set_password(&key)
                    .map_err(|err| StorageError::Keychain(err.to_string()))?;
                Ok(key)
            }
            Err(err) => Err(StorageError::Keychain(err.to_string())),
        }
    }

    fn delete_key(&self, slot: &str) -> Result<(), StorageError> {
        let entry = keyring::Entry::new(&self.service, slot)
            .map_err(|err| StorageError::Keychain(err.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(StorageError::Keychain(err.to_string())),
        }
    }
}

/// In-memory key store for deterministic tests without touching the host OS keychain.
#[derive(Default)]
pub struct MemoryKeyStore {
    keys: Mutex<HashMap<String, String>>,
}

impl VaultKeyStore for MemoryKeyStore {
    fn load_or_create_key(&self, slot: &str) -> Result<String, StorageError> {
        let mut guard = self.keys.lock().unwrap();
        if let Some(existing) = guard.get(slot) {
            return Ok(existing.clone());
        }
        let key = generate_secret_token()
            .ok_or_else(|| StorageError::Keychain("OS random generator unavailable".to_string()))?;
        guard.insert(slot.to_string(), key.clone());
        Ok(key)
    }

    fn delete_key(&self, slot: &str) -> Result<(), StorageError> {
        self.keys.lock().unwrap().remove(slot);
        Ok(())
    }
}
