//! The move's lock on a data directory (NXS-389): one run of `nxs migrate` at a time on a device.
//!
//! [`take`] locks `<data dir>/migration/.lock` exclusively, and waits while another run holds it,
//! after running `waiting` once so that the caller can say why it waits. A run takes it before it
//! reads the runs for its plan and holds it until it ends; an undo takes it too. A check, which
//! writes nothing, takes none. The migration members of runs that stopped are discarded under it,
//! where no other run of this device can be between creating its member and holding its run.
//!
//! [`MoveLock`] unlocks explicitly when dropped, before its file closes: an flock lives as long as
//! the last descriptor of its open file description, and a child process forked during the run,
//! such as `git` or a v1 binary's `--version`, holds a copy until it execs. The OS releases it when
//! the process dies, so a killed run never leaves it held.

use std::fs::TryLockError;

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

impl Drop for MoveLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Takes the move's lock on `data`; `waiting` runs once when another run holds it.
pub fn take(data: &DataDir, waiting: impl FnOnce()) -> Result<MoveLock, InitError> {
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
        .map_err(|error| InitError::DataDir {
            path: path.clone(),
            error,
        })?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            waiting();
            file.lock()
                .map_err(|error| InitError::DataDir { path, error })?;
        }
        Err(TryLockError::Error(error)) => return Err(InitError::DataDir { path, error }),
    }
    Ok(MoveLock(file))
}

#[cfg(test)]
mod tests;
