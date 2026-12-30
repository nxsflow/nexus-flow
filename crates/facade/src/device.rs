//! A further device joins the developer's account on the seam (RFC 0001, "Joining a further
//! device"): the counterparts of `nxs device join --request`, `nxs device pair` and `nxs device
//! join --answer`. Requesting and completing run on the new device, which has no engine yet;
//! pairing runs on an engine of a device of the account.

use std::path::Path;
use std::time::Duration;

use nexus_flow_store::device_account;
use nexus_flow_store::device_join::{self, DevicePaired, Joining};
#[cfg(not(target_arch = "wasm32"))]
use nexus_flow_store::device_join::{RelayRequest, RelayWait};
use nexus_flow_store::origin::Origin;
use nexus_flow_store::repo_root::{RepoRoot, RootError};
use nexus_flow_store::space_find::{self, Found};
use nexus_flow_store::space_merge::{self, Candidate, Merged, Plan};
use nexus_flow_store::space_move::{self, Moved, Own};
use nexus_flow_store::{opened, space::InitError};

use crate::engine::{Engine, Error, Options};
use crate::install::agents_md;
use crate::install::factory::{self, Defaults};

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
    /// `identity` at the relay this engine syncs through, for a device of the account to challenge
    /// and accept with two typed words (RFC 0001, "Pairing through the relay"; RFC 0012, "Neither
    /// is a device yet"). The request is open when this returns; [`RelayRequest::challenged`]
    /// gives the two words to show, [`RelayRequest::completed`] waits for the pairing, and
    /// dropping it withdraws the request. Native only.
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

    /// Waits, at most `timeout`, until each open space where this device holds a role holds
    /// another device of its account (NXS-672): NoCentralDB adds them to a space this device
    /// created once the account space reached this device, which [`Engine::sync`] does not wait
    /// for. It waits for one other device in each space, not for all of them. Gives whether one
    /// came in time. It writes nothing. The engine lets go of the database's write lock first, as
    /// a wait on the network holds none (NXS-668, [`write_lock`](crate::write_lock)), and takes no
    /// write after it: [`Engine::device_write_account_records`] is called on an engine opened
    /// afresh.
    pub async fn device_wait_for_account_devices(
        &mut self,
        timeout: Duration,
    ) -> Result<bool, Error> {
        #[cfg(not(target_arch = "wasm32"))]
        self.opened.let_go();
        Ok(device_join::wait_for_account_devices(&self.opened, timeout).await?)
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

    /// Whether the account this device's database holds holds the repository space
    /// `nexus-flow.toml` names, for the repository at or above `repository` (NXS-670): only such a
    /// space moves into the person's account, and a device that joined an account without it
    /// cannot sync the checkout. `false` without a database, an account or a `nexus-flow.toml`.
    /// It opens the database off the network and never creates one.
    pub async fn device_holds_named_space_with(
        repository: &Path,
        options: Options,
    ) -> Result<bool, Error> {
        Ok(space_move::holds_named(repository, &options.data, options.keys).await?)
    }

    /// Creates the repository space of the repository at or above `repository` again under the
    /// account this device was just paired into beside its old one, as `nxs init` does, and writes
    /// the new id into `nexus-flow.toml` in place of the old one (RFC 0012, "When the device
    /// already holds an account"). The old database stays on the device, untouched. The new
    /// factory space is empty: `nxs sync`'s setup installs the shipped defaults into it once the
    /// account's other devices are in the space.
    pub async fn device_move_space_with(
        repository: &Path,
        options: Options,
    ) -> Result<Moved, Error> {
        Ok(space_move::move_into_account(repository, &options.data, options.keys).await?)
    }

    /// Whether the copy of the project this device's own account holds may merge into a space of
    /// the person's account once the device is paired, for the repository at or above
    /// `repository` (RFC 0012, "When it runs"): the device's account holds that one space, the one
    /// `nexus-flow.toml` names, the device is its only member, it was not moved from v1, and it has
    /// an origin, recorded or the checkout's. Gives that origin; `None` when it may not. It opens
    /// the database off the network and never creates one.
    pub async fn device_may_merge_with(
        repository: &Path,
        options: Options,
    ) -> Result<Option<Origin>, Error> {
        Ok(space_merge::mergeable(repository, &options.data, options.keys).await?)
    }

    /// Syncs this device's database, just paired into the person's account beside its own, until
    /// the account's spaces are in it and caught up, and writes the device's own records there
    /// (RFC 0012, "The order of the setup"). The engine is the device's on the repository, whose
    /// `nexus-flow.toml` still names the copy: that space is closed, and every space of the
    /// database is opened in its place. Gives how many records it wrote.
    pub async fn device_catch_up(&mut self, timeout: Option<Duration>) -> Result<usize, Error> {
        Ok(space_merge::catch_up(&mut self.opened, timeout).await?)
    }

    /// The spaces of the person's account the copy at or above `repository` may merge into (RFC
    /// 0012, "Which space it merges into"): same origin, created by the person's account, and the
    /// device's role there `owner` or `developer`. Read off the network.
    pub async fn device_merge_candidates_with(
        repository: &Path,
        options: Options,
    ) -> Result<Vec<Candidate>, Error> {
        Ok(space_merge::candidates(repository, &options.data, options.keys).await?)
    }

    /// What a merge of the copy at or above `repository` into the space `into` copies, counted
    /// before anything is written (RFC 0012, "What the person sees").
    pub async fn device_merge_plan_with(
        repository: &Path,
        options: Options,
        into: &str,
    ) -> Result<Plan, Error> {
        Ok(space_merge::plan(repository, &options.data, options.keys, into).await?)
    }

    /// Merges the copy at or above `repository` into the space `into`, or carries on a merge of
    /// it that stopped, off the network, and names `into` in `nexus-flow.toml` once the merge is
    /// complete (RFC 0012, "What moves", "Nothing is lost if it stops"). The old database is never
    /// written.
    pub async fn device_merge_with(
        repository: &Path,
        options: Options,
        into: &str,
    ) -> Result<Merged, Error> {
        Ok(space_merge::run(repository, &options.data, options.keys, into).await?)
    }

    /// The space a merge of the copy at or above `repository` went into and did not complete:
    /// what the next `nxs sync` carries on. `None` when there is none.
    pub async fn device_merge_unfinished_with(
        repository: &Path,
        options: Options,
    ) -> Result<Option<String>, Error> {
        Ok(space_merge::unfinished(repository, &options.data, options.keys).await?)
    }

    /// Names the account's space `into` in `nexus-flow.toml` in place of the fresh copy at or
    /// above `repository`, of which nothing moves (RFC 0012, "When it runs").
    pub async fn device_use_space_with(
        repository: &Path,
        options: Options,
        into: &str,
    ) -> Result<(), Error> {
        Ok(space_merge::use_space(repository, &options.data, options.keys, into).await?)
    }

    /// Whether the copy `nexus-flow.toml` names at or above `repository` waits to be merged: the
    /// device paired beside the database that holds it, and its database now does not hold it. The
    /// next `nxs sync` merges it, or carries on a merge that stopped.
    pub async fn device_merge_waiting_with(
        repository: &Path,
        options: Options,
    ) -> Result<bool, Error> {
        Ok(space_merge::waiting(repository, &options.data, options.keys).await?)
    }

    /// Opens this device's database on no space, without a checkout, syncing through the relay
    /// its settings name, in the data directory and with the keys `options` names: what
    /// [`Engine::device_catch_up`] brings the account's spaces into for a checkout whose
    /// `nexus-flow.toml` names none (RFC 0012, "The space, found or created").
    pub async fn open_device_with(options: Options) -> Result<Self, Error> {
        let opened = opened::device(&options.data, options.keys.clone()).await?;
        Ok(Engine::new(opened, options))
    }

    /// The spaces this device's database holds for the checkout at or above `repository`, whose
    /// `nexus-flow.toml` names none, by the checkout's origin (RFC 0012, "The space, found or
    /// created"): the candidates to join, else a teammate's spaces of that origin, else none. Read
    /// off the network, once the account's spaces are caught up.
    pub async fn device_find_space_with(
        repository: &Path,
        options: Options,
    ) -> Result<Found, Error> {
        Ok(space_find::find(repository, &options.data, options.keys).await?)
    }

    /// Names the candidate `space` in a new `nexus-flow.toml` for the checkout at or above
    /// `repository`, then writes what `nxs init` writes outside the space: the factory's install
    /// and the `nxs prime` line in `AGENTS.md` with its import in `CLAUDE.md`, each leaving a file
    /// that holds it as it is. GENESIS reaches `factory/GENESIS.md` through the copy every sync
    /// runs (RFC 0004). A space that is no candidate is refused, and nothing is written.
    pub async fn device_join_space_with(
        repository: &Path,
        options: Options,
        space: &str,
    ) -> Result<(), Error> {
        space_find::join(repository, &options.data, options.keys, space).await?;
        let root =
            RepoRoot::find(repository).map_err(|e: RootError| Error::Open(InitError::from(e)))?;
        factory::install(root.path(), &Defaults::embedded(), false).map_err(Error::Install)?;
        agents_md::write(root.path()).map_err(Error::Install)?;
        Ok(())
    }
}
