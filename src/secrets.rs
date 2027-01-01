//! The passwords and tokens. The tablet has no store for keys, so they lie in a file beside the
//! database that only its owner reads. The Paper models encrypt the partition both are on; of the
//! older ones that is not known, and there you are asked before the first one is kept
//! ([`crate::device`]).

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sync_engine::{SecretError, SecretSlot, SecretStore};

/// Whether you said that they may lie here unencrypted.
pub(crate) const MAY_KEEP: &str = "secrets-may-stay.json";

/// By account, then by slot.
type Kept = BTreeMap<String, BTreeMap<String, String>>;

pub struct FileSecrets {
    path: PathBuf,
    /// Held while the file is read or written.
    turn: Mutex<()>,
}

impl FileSecrets {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join("secrets.json"),
            turn: Mutex::new(()),
        }
    }

    /// Whether nothing was kept yet.
    pub fn is_empty(&self) -> bool {
        let _turn = self.turn.lock().expect("secrets lock poisoned");
        self.read().is_ok_and(|kept| kept.is_empty())
    }

    /// A file that cannot be read is an error: taken for an empty one, the next password would
    /// replace all the others.
    fn read(&self) -> Result<Kept, SecretError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(backend),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Kept::new()),
            Err(err) => Err(backend(err)),
        }
    }

    /// Written beside it and then put in its place: whoever pulls the plug finds the old file or
    /// the new one.
    fn write(&self, kept: &Kept) -> Result<(), SecretError> {
        let beside = self.path.with_extension("json.new");
        let mut file = for_the_owner(&beside).map_err(backend)?;
        file.write_all(&serde_json::to_vec(kept).map_err(backend)?)
            .and_then(|()| file.sync_all())
            .map_err(backend)?;
        drop(file);
        std::fs::rename(&beside, &self.path).map_err(backend)
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<(), SecretError> {
        let _turn = self.turn.lock().expect("secrets lock poisoned");
        let mut kept = self.read()?;
        let before = kept.clone();
        change(&mut kept);
        if kept == before {
            return Ok(());
        }
        self.write(&kept)
    }
}

/// `path`, empty, for its owner alone from the moment it is there.
fn for_the_owner(path: &Path) -> std::io::Result<File> {
    // One that an interrupted write left behind may be open to others.
    match std::fs::remove_file(path) {
        Err(err) if err.kind() != ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn backend(err: impl std::fmt::Display) -> SecretError {
    SecretError::Backend(err.to_string())
}

impl SecretStore for FileSecrets {
    fn store(&self, account_id: &str, slot: SecretSlot, value: &str) -> Result<(), SecretError> {
        self.change(|kept| {
            let of_account = kept.entry(account_id.to_owned()).or_default();
            of_account.insert(slot.wire_name().to_owned(), value.to_owned());
        })
    }

    fn retrieve(&self, account_id: &str, slot: SecretSlot) -> Result<String, SecretError> {
        let _turn = self.turn.lock().expect("secrets lock poisoned");
        let mut kept = self.read()?;
        kept.get_mut(account_id)
            .and_then(|of_account| of_account.remove(slot.wire_name()))
            .ok_or(SecretError::NotFound)
    }

    fn delete(&self, account_id: &str, slot: SecretSlot) -> Result<(), SecretError> {
        self.change(|kept| {
            if let Some(of_account) = kept.get_mut(account_id) {
                of_account.remove(slot.wire_name());
            }
            kept.retain(|_, of_account| !of_account.is_empty());
        })
    }

    fn delete_all(&self, account_id: &str) -> Result<(), SecretError> {
        self.change(|kept| {
            kept.remove(account_id);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_there_for_the_next_who_opens() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = FileSecrets::in_dir(dir.path());
        secrets.store("a", SecretSlot::Password, "one").unwrap();
        secrets.store("a", SecretSlot::ApiToken, "two").unwrap();
        secrets.store("b", SecretSlot::Password, "three").unwrap();
        secrets.store("a", SecretSlot::Password, "four").unwrap();

        let again = FileSecrets::in_dir(dir.path());
        let read = |account, slot| again.retrieve(account, slot).unwrap();
        assert_eq!(read("a", SecretSlot::Password), "four");
        assert_eq!(read("a", SecretSlot::ApiToken), "two");
        assert_eq!(read("b", SecretSlot::Password), "three");
    }

    #[test]
    fn what_was_deleted_is_gone_and_the_rest_stays() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = FileSecrets::in_dir(dir.path());
        let gone =
            |account, slot| matches!(secrets.retrieve(account, slot), Err(SecretError::NotFound));
        // Nothing there yet: that is no error.
        secrets.delete("a", SecretSlot::Password).unwrap();
        secrets.delete_all("a").unwrap();
        assert!(gone("a", SecretSlot::Password));

        secrets.store("a", SecretSlot::Password, "one").unwrap();
        secrets.store("a", SecretSlot::ApiToken, "two").unwrap();
        secrets.store("b", SecretSlot::Password, "three").unwrap();
        secrets.delete("a", SecretSlot::Password).unwrap();
        assert!(gone("a", SecretSlot::Password));
        assert!(!gone("a", SecretSlot::ApiToken));
        secrets.delete_all("a").unwrap();
        assert!(gone("a", SecretSlot::ApiToken));
        assert!(!gone("b", SecretSlot::Password));
    }

    #[test]
    fn a_damaged_file_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.json");
        std::fs::write(&path, "{\"a\":{\"pass").unwrap();
        let secrets = FileSecrets::in_dir(dir.path());
        let stored = secrets.store("b", SecretSlot::Password, "new");
        assert!(matches!(stored, Err(SecretError::Backend(_))));
        let read = secrets.retrieve("a", SecretSlot::Password);
        assert!(matches!(read, Err(SecretError::Backend(_))));
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"a\":{\"pass");
    }

    #[cfg(unix)]
    #[test]
    fn only_its_owner_reads_the_file() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        // Left behind by a write that was interrupted.
        let beside = dir.path().join("secrets.json.new");
        std::fs::write(&beside, "").unwrap();
        std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o644)).unwrap();
        let secrets = FileSecrets::in_dir(dir.path());
        secrets.store("a", SecretSlot::Password, "one").unwrap();
        let file = std::fs::metadata(dir.path().join("secrets.json")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }
}
