//! The device's own account, outside any repository (RFC 0001, "Sync", **Using manufakt.io's
//! relay.**): `nxs sign-in` compares the identity manufakt.io's backend knows for the person with
//! the identity of the account the device's database holds, and creates the device's account
//! only when the backend knows none and the device holds none. [`identity`] never creates a
//! database; [`create`] opens the device's database, which draws its account on first open.

use crate::data_dir::DataDir;
use crate::open::{open_db, DeviceKeys, InitError};

/// The identity of the account the device's database holds, 64 lowercase hex digits; `None`
/// when the device has no database yet, or its database waits to be paired.
pub async fn identity(data: &DataDir, keys: DeviceKeys) -> Result<Option<String>, InitError> {
    if !data.device().exists() {
        return Ok(None);
    }
    create(data, keys).await
}

/// Opens the device's database, creating it and its account when there is none, and gives the
/// identity of the account it holds; `None` when it waits to be paired.
pub async fn create(data: &DataDir, keys: DeviceKeys) -> Result<Option<String>, InitError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let db = open_db(data, keys, None).await?;
    Ok(db.account().identity())
}
