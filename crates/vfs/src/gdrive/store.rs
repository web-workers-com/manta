//! Where refresh tokens are kept: the system's password store (service
//! [`KEYCHAIN_SERVICE`], account = the Google email).
//! Tests use [`MemoryStore`] and never touch the real Keychain.

use std::collections::HashMap;
use std::sync::Mutex;

use manta_core::{VfsError, VfsResult};

use crate::password_store;

/// Keychain service name of Manta's Google Drive refresh tokens.
pub const KEYCHAIN_SERVICE: &str = "manta-gdrive";

/// Persistent storage of refresh tokens, keyed by account email.
pub trait TokenStore: Send + Sync {
    fn load(&self, email: &str) -> VfsResult<Option<String>>;
    fn save(&self, email: &str, refresh_token: &str) -> VfsResult<()>;
    fn delete(&self, email: &str) -> VfsResult<()>;
}

/// The system's password store ([`crate::password_store`]): without one
/// (a Linux session that runs none) nothing is stored, and the next start
/// asks to sign in again.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeychainStore;

impl TokenStore for KeychainStore {
    fn load(&self, email: &str) -> VfsResult<Option<String>> {
        password_store::get(KEYCHAIN_SERVICE, email).map_err(|e| {
            VfsError::Auth(format!(
                "cannot read the Google Drive sign-in from the {}: {e}",
                password_store::NAME
            ))
        })
    }

    fn save(&self, email: &str, refresh_token: &str) -> VfsResult<()> {
        let label = format!("Manta: Google Drive ({email})");
        password_store::set(KEYCHAIN_SERVICE, email, &label, refresh_token).map_err(|e| {
            VfsError::Other(format!(
                "cannot store the Google Drive sign-in in the {}: {e}",
                password_store::NAME
            ))
        })
    }

    fn delete(&self, email: &str) -> VfsResult<()> {
        password_store::delete(KEYCHAIN_SERVICE, email).map_err(|e| {
            VfsError::Other(format!(
                "cannot remove the Google Drive sign-in from the {}: {e}",
                password_store::NAME
            ))
        })
    }
}

/// In-memory store (tests, the self-test binary).
#[derive(Debug, Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl MemoryStore {
    pub fn new() -> MemoryStore {
        MemoryStore::default()
    }
}

impl TokenStore for MemoryStore {
    fn load(&self, email: &str) -> VfsResult<Option<String>> {
        Ok(self.0.lock().unwrap().get(email).cloned())
    }
    fn save(&self, email: &str, refresh_token: &str) -> VfsResult<()> {
        self.0
            .lock()
            .unwrap()
            .insert(email.to_string(), refresh_token.to_string());
        Ok(())
    }
    fn delete(&self, email: &str) -> VfsResult<()> {
        self.0.lock().unwrap().remove(email);
        Ok(())
    }
}
