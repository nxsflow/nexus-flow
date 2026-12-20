//! A further device joins the developer's account on the seam (RFC 0001, "Joining a further
//! device"): the counterparts of `nxs device join --request`, `nxs device pair` and `nxs device
//! join --answer`. Requesting and completing run on the new device, which has no engine yet;
//! pairing runs on an engine of a device of the account.

use std::path::Path;

use nexus_flow_store::device_account;
use nexus_flow_store::device_join::{self, DevicePaired, Joining};
#[cfg(not(target_arch = "wasm32"))]
use nexus_flow_store::device_join::{RelayRequest, RelayWait};
use nexus_flow_store::space_move::{self, Moved, Own};

use crate::engine::{Engine, Error, Options};

impl Engine {
    /// Opens this device's database for pairing, for the repository at or above `repository`,
    /// in the data directory from the environment, and returns its invitation. A device whose
    /// database already belongs to an account is refused, and nothing changes.
    pub async fn device_join_request(repository: &Path) -> Result<Joining, Error> {
        Self::device_join_request_with(repository, Options::from_env()?).await
    }

    /// [`Engine::device_join_request`], in the data directory and with the keys `options` names.
    pub async fn device_join_request_with(
        repository: &Path,
        options: Options,
    ) -> Result<Joining, Error> {
        Ok(device_join::request(repository, &options.data, options.keys).await?)
    }

    /// Opens this device's database for pairing as [`Engine::device_join_request`] does, but
    /// leaves an account it holds (`nxs device join --request --leave-account`; RFC 0001,
    /// "Sync"): a new database is opened for pairing beside it, in `device-<n>/`, which `nxs`
    /// opens from then on, and the old one stays on the device untouched.
    pub async fn device_join_leave_account(repository: &Path) -> Result<Joining, Error> {
        Self::device_join_leave_account_with(repository, Options::from_env()?).await
    }

    /// [`Engine::device_join_leave_account`], in the data directory and with the keys `options`
    /// names.
    pub async fn device_join_leave_account_with(
        repository: &Path,
        options: Options,
    ) -> Result<Joining, Error> {
        Ok(device_join::request_beside(repository, &options.data, options.keys).await?)
    }

    /// Completes this device's pairing with the `answer` [`Engine::device_pair`] gave on a device
    /// of the account, in the data directory from the environment, and returns its invitation,
    /// which now carries the account's certificate. An answer that is not this device's changes
    /// nothing, and the device still waits to be paired.
    pub async fn device_join_complete(repository: &Path, answer: &str) -> Result<Joining, Error> {
        Self::device_join_complete_with(repository, Options::from_env()?, answer).await
    }

    /// [`Engine::device_join_complete`], in the data directory and with the keys `options` names.
    pub async fn device_join_complete_with(
        repository: &Path,
        options: Options,
        answer: &str,
    ) -> Result<Joining, Error> {
        Ok(device_join::complete(repository, &options.data, options.keys, answer).await?)
    }

    /// Pairs the device of `invitation` into this device's account, and returns the answer it
    /// completes its pairing with. NoCentralDB adds it, as admin, to every space where this
    /// device is an admin.
    pub async fn device_pair(&self, invitation: &str) -> Result<DevicePaired, Error> {
        Ok(device_join::pair(&self.opened, invitation).await?)
    }

    /// Pairs the waiting device of `invitation` into this device's account and sends it the answer
    /// through the relay this engine syncs through (RFC 0012, "Leg 2: the pairing"). NoCentralDB
    /// adds it, as admin, to every space where this device is an admin, and this device writes its
    /// records there with its own role.
    pub async fn device_pair_through_relay(&self, invitation: &str) -> Result<DevicePaired, Error> {
        Ok(device_join::pair_through_relay(&self.opened, invitation).await?)
    }

    /// Tells the relay this engine syncs through that this device, waiting to be paired, waits for
    /// an answer from the account `identity` (RFC 0012, "Leg 2: the pairing", `join=nxs`). The
    /// wait is open when this returns; [`RelayWait::completed`] waits for the pairing, and dropping
    /// it withdraws the wait. Native only.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn device_wait_for_pairing(&self, identity: &str) -> Result<RelayWait, Error> {
        Ok(device_join::wait_for_pairing(&self.opened, identity).await?)
    }

    /// Posts this device's invitation, waiting to be paired, to the pairing mailbox of the account
    /// `identity` at the relay this engine syncs through, for a device of the account to accept
    /// with two typed words (RFC 0001, "Pairing through the relay"; RFC 0012, "Neither is a device
    /// yet"). The request is open when this returns; [`RelayRequest::completed`] waits for the
    /// pairing, and dropping it withdraws the request. Native only.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn device_request_pairing(&self, identity: &str) -> Result<RelayRequest, Error> {
        Ok(nexus_flow_store::device_join::request_pairing(&self.opened, identity).await?)
    }

    /// Writes this device's own records in the spaces it was paired into that hold none of it,
    /// with the role another device of its account holds there (decided by the owner, NXS-451);
    /// how many it wrote.
    pub async fn device_write_own_records(&self) -> Result<usize, Error> {
        Ok(device_join::write_own_records(&self.opened).await?)
    }

    /// Writes the records of the other devices of this device's account in the spaces where this
    /// device holds a role and they hold none, with that role: the devices NoCentralDB adds to a
    /// space this device created, such as the repository space it moved into the account (RFC
    /// 0012, "When the device already holds an account"); how many it wrote.
    pub async fn device_write_account_records(&self) -> Result<usize, Error> {
        Ok(device_join::write_account_records(&self.opened).await?)
    }

    /// The identity of the account this device's database holds, in the data directory and with
    /// the keys `options` names, outside any repository; `None` when the device has no database
    /// yet or waits to be paired. It never creates a database.
    pub async fn device_account_with(options: Options) -> Result<Option<String>, Error> {
        Ok(device_account::identity(&options.data, options.keys).await?)
    }

    /// Opens this device's database, creating it and its account when there is none, and gives
    /// the account's identity: what `nxs sign-in` does when manufakt.io's backend knows no
    /// account for the person and the device holds none (RFC 0001, "Sync").
    pub async fn device_account_create_with(options: Options) -> Result<Option<String>, Error> {
        Ok(device_account::create(&options.data, options.keys).await?)
    }

    /// Whether every space of the account this device's database holds is fresh, for the
    /// repository at or above `repository`, in the data directory and with the keys `options`
    /// names (RFC 0012, "When the device already holds an account"): the device is its only
    /// member, no relay can have confirmed a change of it, and it holds only what `nxs init` wrote.
    /// [`Own::Fresh`] also when the device holds no account. It opens the database off the network
    /// and never creates one.
    pub async fn device_own_with(repository: &Path, options: Options) -> Result<Own, Error> {
        Ok(space_move::own(repository, &options.data, options.keys).await?)
    }

    /// Creates the repository space of the repository at or above `repository` again under the
    /// account this device was just paired into beside its old one, as `nxs init` does, and writes
    /// the new id into `nexus-flow.toml` in place of the old one (RFC 0012, "When the device
    /// already holds an account"). The old database stays on the device, untouched.
    pub async fn device_move_space_with(
        repository: &Path,
        options: Options,
    ) -> Result<Moved, Error> {
        Ok(space_move::move_into_account(repository, &options.data, options.keys).await?)
    }
}
