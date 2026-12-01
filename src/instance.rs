//! Owns the desktop instance for a data directory for the lifetime of the GUI.
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::Path,
};

pub fn acquire(dir: &Path) -> Result<Option<File>, String> {
    lock(dir).map_err(|error| format!("Cannot acquire the WebsiteBlocker desktop lock: {error}"))
}

fn lock(dir: &Path) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("desktop.lock"))?;
    // Keep the lock file in place. The OS releases ownership when its handle closes,
    // even after an abrupt exit, without a race over removing and recreating the file.
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}
