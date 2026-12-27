use crate::api::{Error, Result};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

// The marker is a local reference. Only the OS keyring holds the bearer key.
#[derive(Serialize, Deserialize)]
struct Binding {
    account_id: u64,
    slot: [u8; 16],
}

pub struct Credentials {
    scope: String,
    marker: PathBuf,
    legacy: PathBuf,
}

impl Credentials {
    pub fn new(dir: &Path, name: Option<&str>, base: &str) -> Result<Self> {
        let dir = dir.canonicalize().map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Error::auth("No saved key. Run tdt auth login."),
            _ => e.into(),
        })?;
        let connection = Sha256::digest(format!("{}\n{base}", name.unwrap_or("")));
        // Hash the resolved path without lossy Unicode conversion. A copied
        // directory must never refer back to the original directory's key.
        let scope = Sha256::new()
            .chain_update(connection)
            .chain_update(dir.as_os_str().as_encoded_bytes())
            .finalize();
        Ok(Self {
            scope: format!("{scope:x}"),
            marker: dir.join(format!("{scope:x}.login")),
            legacy: dir.join(format!("{connection:x}.saved")),
        })
    }

    // Serialize changes to this connection, including the remote logout.
    // Drop the handle to release the lock. The file itself stays in place.
    pub fn lock(&self) -> Result<File> {
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.marker.with_extension("lock"))?;
        file.try_lock().map_err(|_| {
            Error::auth("Cannot lock this login. Check directory access or retry after other credential changes finish.")
        })?;
        Ok(file)
    }

    fn binding(&self) -> Result<Option<Binding>> {
        match fs::read(&self.marker) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| {
                Error::auth(
                    "Invalid saved login. Check this configuration directory before signing in.",
                )
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn slot_name(&self, binding: &Binding) -> String {
        let id = Sha256::new()
            .chain_update(&self.scope)
            .chain_update(binding.account_id.to_be_bytes())
            .chain_update(binding.slot)
            .finalize();
        format!("{id:x}")
    }

    fn entry(&self, binding: &Binding) -> Result<Entry> {
        Entry::new("the-devils-cli-v2", &self.slot_name(binding)).map_err(key_error)
    }

    pub fn key(&self) -> Result<String> {
        let Some(binding) = self.binding()? else {
            if self.legacy.try_exists()? {
                return Err(Error::auth(
                    "Older saved keys may be shared across configurations. Revoke the old key in TDT's CLI keys page and run tdt auth login with a fresh key.",
                ));
            }
            return Err(Error::auth("No saved key. Run tdt auth login."));
        };
        self.entry(&binding)?.get_password().map_err(key_error)
    }

    fn for_login(&self, account_id: u64) -> Result<Binding> {
        if let Some(binding) = self.binding()? {
            if binding.account_id != account_id {
                return Err(Error::auth(
                    "This connection belongs to a different account. Choose another host name or run tdt auth logout first.",
                ));
            }
            return Ok(binding);
        }
        let mut slot = [0; 16];
        getrandom::fill(&mut slot)
            .map_err(|_| Error::auth("Cannot allocate a new credential ID."))?;
        Ok(Binding { account_id, slot })
    }

    pub fn save(&self, account_id: u64, key: &str) -> Result<()> {
        let _lock = self.lock()?;
        let binding = self.for_login(account_id)?;
        let entry = self.entry(&binding)?;
        // Never adopt or delete the legacy keyring entry. Other configurations
        // may still refer to it. Only retire this directory's old marker.
        remove_if_present(&self.legacy)?;
        if self.marker.try_exists()? {
            return entry.set_password(key).map_err(key_error);
        }
        let mut marker = tempfile::NamedTempFile::new_in(self.marker.parent().unwrap())?;
        marker.write_all(&serde_json::to_vec(&binding).unwrap())?;
        entry.set_password(key).map_err(key_error)?;
        if let Err(e) = marker.persist_noclobber(&self.marker) {
            let _ = entry.delete_credential();
            return Err(e.error.into());
        }
        Ok(())
    }

    // The caller holds the lock from lookup through revocation and removal.
    pub fn forget(&self) -> Result<()> {
        if let Some(binding) = self.binding()? {
            match self.entry(&binding)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(key_error(e)),
            }
            fs::remove_file(&self.marker)?;
        }
        remove_if_present(&self.legacy)
    }
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn key_error(error: keyring::Error) -> Error {
    match error {
        keyring::Error::NoEntry => Error::auth("Saved key missing. Run tdt auth login."),
        _ => Error::auth(
            "Cannot access secure credential storage. Unlock the OS credential store or use TDT_HOST and TDT_KEY. See tdt help setup.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://example.org/game";

    #[test]
    fn copying_a_config_cannot_copy_its_keyring_identity() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        for name in [None, Some("home")] {
            let first = Credentials::new(a.path(), name, URL).unwrap();
            let other = Credentials::new(b.path(), name, URL).unwrap();
            let login = first.for_login(7).unwrap();
            fs::write(&first.marker, serde_json::to_vec(&login).unwrap()).unwrap();
            fs::copy(
                &first.marker,
                b.path().join(first.marker.file_name().unwrap()),
            )
            .unwrap();
            assert!(other.binding().unwrap().is_none());
            // Even the same marker bytes under another filename cannot select the first key.
            assert_ne!(first.slot_name(&login), other.slot_name(&login));
            let same = Credentials::new(&a.path().join("."), name, URL).unwrap();
            assert_eq!(
                first.slot_name(&login),
                same.slot_name(&same.for_login(7).unwrap())
            );
        }
    }

    #[test]
    fn connection_name_url_account_and_login_lifetime_are_bound() {
        let dir = tempfile::tempdir().unwrap();
        let host = Credentials::new(dir.path(), Some("home"), URL).unwrap();
        let login = host.for_login(7).unwrap();
        let slot = host.slot_name(&login);
        for (name, base) in [
            (None, URL),
            (Some("other"), URL),
            (Some("home"), "https://example.org/game2"),
        ] {
            let other = Credentials::new(dir.path(), name, base).unwrap();
            assert_ne!(slot, other.slot_name(&login));
        }
        fs::write(&host.marker, serde_json::to_vec(&login).unwrap()).unwrap();
        assert!(host.for_login(8).is_err());
        assert_eq!(slot, host.slot_name(&host.for_login(7).unwrap()));
        fs::remove_file(&host.marker).unwrap();
        assert_ne!(slot, host.slot_name(&host.for_login(7).unwrap()));
    }

    #[test]
    fn credential_mutations_are_exclusive_per_connection() {
        let dir = tempfile::tempdir().unwrap();
        let a = Credentials::new(dir.path(), Some("home"), URL).unwrap();
        let b = Credentials::new(dir.path(), Some("home"), URL).unwrap();
        let lock = a.lock().unwrap();
        assert!(b.lock().is_err());
        drop(lock);
        assert!(b.lock().is_ok());
    }

    #[test]
    fn legacy_and_invalid_markers_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let credentials = Credentials::new(dir.path(), Some("home"), URL).unwrap();
        let old = format!("{:x}.saved", Sha256::digest(format!("home\n{URL}")));
        fs::write(dir.path().join(old), []).unwrap();
        let err = credentials.key().unwrap_err();
        assert_eq!(err.code, 3);
        assert!(err.message.contains("Revoke"));
        fs::write(&credentials.marker, b"invalid").unwrap();
        assert!(credentials.key().is_err());
        assert!(credentials.for_login(1).is_err());
    }
}
