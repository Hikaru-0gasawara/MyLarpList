//! Where the keys of the Sources are kept: the Windows credential vault, never the database.
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("The Windows key vault could not be used.")]
    Unavailable,
}

pub trait Vault: Send + Sync {
    fn get(&self, source: &str) -> Result<Option<String>, VaultError>;
    fn set(&self, source: &str, secret: &str) -> Result<(), VaultError>;
    fn remove(&self, source: &str) -> Result<(), VaultError>;
}

const SERVICE: &str = "MyLarpList";

/// A pure function of the data folder and the Source, so two data folders never share a key.
pub fn credential_name(data_dir: &Path, source: &str) -> String {
    format!("{SERVICE}:{}:{source}", data_dir.display())
}

pub struct WindowsVault {
    data_dir: std::path::PathBuf,
}

impl WindowsVault {
    pub fn new(data_dir: &Path) -> Self {
        WindowsVault { data_dir: data_dir.to_path_buf() }
    }

    fn entry(&self, source: &str) -> Result<keyring::Entry, VaultError> {
        keyring::Entry::new(SERVICE, &credential_name(&self.data_dir, source)).map_err(|_| VaultError::Unavailable)
    }
}

impl Vault for WindowsVault {
    fn get(&self, source: &str) -> Result<Option<String>, VaultError> {
        match self.entry(source)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(VaultError::Unavailable),
        }
    }

    fn set(&self, source: &str, secret: &str) -> Result<(), VaultError> {
        self.entry(source)?.set_password(secret).map_err(|_| VaultError::Unavailable)
    }

    fn remove(&self, source: &str) -> Result<(), VaultError> {
        match self.entry(source)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(VaultError::Unavailable),
        }
    }
}

/// For tests: keeps keys in memory.
#[derive(Default)]
pub struct MemoryVault(Mutex<HashMap<String, String>>);

impl Vault for MemoryVault {
    fn get(&self, source: &str) -> Result<Option<String>, VaultError> {
        Ok(self.0.lock().unwrap().get(source).cloned())
    }

    fn set(&self, source: &str, secret: &str) -> Result<(), VaultError> {
        self.0.lock().unwrap().insert(source.into(), secret.into());
        Ok(())
    }

    fn remove(&self, source: &str) -> Result<(), VaultError> {
        self.0.lock().unwrap().remove(source);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_vault_sets_gets_and_removes() {
        let v = MemoryVault::default();
        assert_eq!(v.get("tmdb").unwrap(), None);
        v.set("tmdb", "secret").unwrap();
        assert_eq!(v.get("tmdb").unwrap().as_deref(), Some("secret"));
        v.remove("tmdb").unwrap();
        assert_eq!(v.get("tmdb").unwrap(), None);
        v.remove("tmdb").unwrap();
    }

    #[test]
    fn vault_names_differ_between_data_folders() {
        let a = credential_name(Path::new("C:/one"), "tmdb");
        let b = credential_name(Path::new("C:/two"), "tmdb");
        assert_ne!(a, b);
        assert_ne!(a, credential_name(Path::new("C:/one"), "mdblist"));
    }
}
