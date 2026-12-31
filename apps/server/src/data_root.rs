//! The data root and its lock (OrdinServer.md Internal Logic 2; *Data Model* › files).

use std::fs::{DirBuilder, File, OpenOptions, TryLockError};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::error::{ServerError, SERVER_ALREADY_RUNNING, SERVER_DATA_ROOT_UNWRITABLE};

/// `<data dir>/run`, mode `0700`.
pub fn run_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("run")
}

/// `<data dir>/logs`.
pub fn logs_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

/// `<data dir>/run/control.sock`.
pub fn control_socket(data_dir: &Path) -> PathBuf {
    run_dir(data_dir).join("control.sock")
}

/// `<data dir>/run/restored`: when a backup was last restored (RFC 3339 time).
#[cfg(feature = "team-profile")]
pub fn restored_mark(data_dir: &Path) -> PathBuf {
    run_dir(data_dir).join("restored")
}

/// Creates the data root, `run/` (mode `0700`) and `logs/`; refuses a root not owned by the running
/// user or not writable.
// spec: ordin-desktop/components/OrdinServer#SERVER_DATA_ROOT_UNWRITABLE
pub fn prepare(data_dir: &Path) -> Result<(), ServerError> {
    let refused = || unwritable(data_dir);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir)
        .map_err(|_| refused())?;
    let meta = std::fs::metadata(data_dir).map_err(|_| refused())?;
    if !meta.is_dir() || meta.uid() != nix::unistd::geteuid().as_raw() {
        return Err(refused());
    }
    // Writable: a probe file is made and removed (the mode alone misses read-only mounts).
    let probe = data_dir.join(".ordin-write-check");
    File::create(&probe).map_err(|_| refused())?;
    let _ = std::fs::remove_file(&probe);

    let run = run_dir(data_dir);
    DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&run)
        .map_err(|_| refused())?;
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700))
        .map_err(|_| refused())?;
    DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(logs_dir(data_dir))
        .map_err(|_| refused())?;
    Ok(())
}

/// The exclusive lock on `<data dir>/ordin.lock`, held for as long as the returned file lives.
pub fn lock(data_dir: &Path) -> Result<File, ServerError> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join("ordin.lock"))
        .map_err(|_| unwritable(data_dir))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(ServerError::named(
            SERVER_ALREADY_RUNNING,
            "An ordin server already runs on this data directory.",
        )),
        Err(TryLockError::Error(_)) => Err(unwritable(data_dir)),
    }
}

fn unwritable(data_dir: &Path) -> ServerError {
    ServerError::named(
        SERVER_DATA_ROOT_UNWRITABLE,
        format!("{} cannot be written by this user.", data_dir.display()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ordin-root-{}-{}",
            std::process::id(),
            ordin_types::id::ServerProfileId::new()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn prepare_creates_run_and_logs() {
        let root = temp().join("data");
        prepare(&root).unwrap();
        let mode = std::fs::metadata(run_dir(&root))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(logs_dir(&root).is_dir());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn a_held_lock_is_already_running() {
        let root = temp();
        prepare(&root).unwrap();
        let held = lock(&root).unwrap();
        let e = lock(&root).unwrap_err();
        assert_eq!(
            e.line(),
            "error[SERVER_ALREADY_RUNNING]: An ordin server already runs on this data directory."
        );
        drop(held);
        lock(&root).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_read_only_root_is_unwritable() {
        let root = temp();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o500)).unwrap();
        let outcome = prepare(&root);
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        let e = outcome.unwrap_err();
        assert_eq!(e.code, SERVER_DATA_ROOT_UNWRITABLE);
        assert!(e.message.ends_with(" cannot be written by this user."));
        let _ = std::fs::remove_dir_all(root);
    }
}
