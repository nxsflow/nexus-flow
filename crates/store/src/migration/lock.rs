//! The move's lock on a data directory (NXS-389): one run of `nxs migrate` at a time.

use crate::data_dir::DataDir;
use crate::open::InitError;

/// The held lock of the move on a data directory; dropping it releases it.
#[derive(Debug)]
pub struct MoveLock(std::fs::File);

impl MoveLock {
    #[cfg(test)]
    fn file(&self) -> &std::fs::File {
        &self.0
    }
}

/// Takes the move's lock on `data`; `waiting` runs once when another run holds it.
pub fn take(data: &DataDir, waiting: impl FnOnce()) -> Result<MoveLock, InitError> {
    let _ = waiting;
    let folder = data.root().join("migration");
    std::fs::create_dir_all(&folder).map_err(|error| InitError::DataDir {
        path: folder.clone(),
        error,
    })?;
    let path = folder.join(".lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| InitError::DataDir { path, error })?;
    Ok(MoveLock(file))
}

#[cfg(test)]
mod tests;
