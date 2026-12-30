//! The device member's database, open on the spaces a caller reads (RFC 0001, "Reading and
//! writing", "The library seam"): what `Engine::open` and `Engine::open_space` hold.
//!
//! A repository opens on the spaces its `nexus-flow.toml` names, and has a checkout: the root
//! and the base branch "on main" is checked against. A space opened by id has a checkout only
//! when the caller names one, and without it every "on main" value is `null` ("Derived state").
//!
//! The database is the device member's, or a running session's when the caller names one
//! (RFC 0001, "Reading and writing": the member a command runs as); an open opened as the device
//! reopens as a session with [`Opened::as_session`].
//!
//! A space's kind comes from its marker (`crate::space_marker`), which the store reads for every
//! open space it holds, so a space opened by id alone has its kind too. A space without a
//! marker, created before the marker existed, takes its kind from `nexus-flow.toml`: the space it
//! names as `repository` or `coordination`, in the repository opened or the checkout named. A
//! space of neither, such as an unmarked one opened by id without a checkout, is of no known
//! kind, and every write checks [`Opened::check_write`] first, so it takes no write, refused with
//! `space_kind_unknown`.
//!
//! A named space the database does not hold yet, such as on a device added but not yet synced,
//! is open as not held: no read touches the network, so a read answers from what the database
//! holds, which is nothing of that space.

use std::fmt;
use std::path::{Path, PathBuf};

use nocentraldb::{Db, ErrorCode, Space, SpaceModel};

use crate::config::Config;
use crate::data_dir::DataDir;
use crate::device::RelayUrl;
use crate::id::{SessionId, SpaceId};
use crate::member_select::{RunAs, SessionFiles};
#[cfg(not(target_arch = "wasm32"))]
use crate::open::open_db;
use crate::open::{
    open_device, open_in, open_member, open_member_through, DeviceKeys, InitError, Network,
};
use crate::repo_root::RepoRoot;
use crate::space_kind::{self, SpaceKind, WrongSpace};
use crate::space_marker::{self, Marked};
use crate::token_relay::TokenRelay;

/// The local git a caller reads "on main" from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    /// The repository's root, the folder that holds `nexus-flow.toml`.
    pub path: PathBuf,
    /// The team's base branch, from `[git] base`.
    pub base: String,
}

/// A member's database, open on some spaces.
pub struct Opened {
    /// Kept open for as long as the spaces are: sync runs only while a database is open
    /// (RFC 0001, "Sync").
    db: Db,
    /// The data directory it lives in, which holds the device's settings; `None` for a database
    /// in memory (`crate::memory`), which has none.
    data: Option<DataDir>,
    session: Option<SessionId>,
    /// Where the device member's keys live, for [`Opened::reopen`]; `None` for a session's
    /// database and for a database the store opened for another member.
    keys: Option<DeviceKeys>,
    /// The relay it syncs through; `None` in island mode or when opened off the network.
    relay: Option<RelayUrl>,
    /// The token-gated relay it syncs through instead, when a caller gave one
    /// ([`Opened::with_relay`]).
    token: Option<TokenRelay>,
    spaces: Vec<(SpaceId, Option<Space>)>,
    /// The kinds `nexus-flow.toml` names, for the spaces it names.
    kinds: Vec<(SpaceId, SpaceKind)>,
    /// What the markers of each held space say of its kind.
    marked: Vec<(SpaceId, Marked)>,
    /// The coordinations a session's database holds, when there are two or more and its
    /// checkout's `nexus-flow.toml` names none: none of them is opened (NXS-643).
    unnamed_coordinations: Vec<SpaceId>,
    checkout: Option<Checkout>,
    /// The hold of the database's write lock its open took, freed when it is closed (NXS-668,
    /// `crate::database_lock`); `None` when the lock is off, or the process opened for reading.
    #[cfg(not(target_arch = "wasm32"))]
    lock: Option<crate::database_lock::Held>,
}

impl Opened {
    /// Where the device member's keys live; `None` for a session's member.
    pub fn device_keys(&self) -> Option<&DeviceKeys> {
        self.keys.as_ref()
    }

    /// The session whose member's database is open; `None` for the device's member.
    pub fn session(&self) -> Option<&SessionId> {
        self.session.as_ref()
    }

    /// The same spaces and checkout, opened on the running session `session`'s database in
    /// `data` instead. A session that is not running fails, and nothing is created.
    pub async fn as_session(self, data: &DataDir, session: SessionId) -> Result<Opened, InitError> {
        let ids = self.spaces.into_iter().map(|(id, _)| id).collect();
        let kinds = self.kinds;
        let checkout = self.checkout;
        drop(self.db);
        let (db, relay) =
            open_member(data, RunAs::Session(session.clone()), Network::Relay).await?;
        let member = Member {
            db,
            data,
            session: Some(session),
            keys: None,
            relay,
        };
        open(member, ids, kinds, checkout).await
    }

    /// Whether the space `id` is held: `None` when it is not one of the open spaces, `Some(false)`
    /// when it is but the database holds none of it yet.
    pub fn held(&self, id: &SpaceId) -> Option<bool> {
        self.spaces
            .iter()
            .find(|(open, _)| open == id)
            .map(|(_, space)| space.is_some())
    }

    /// The kind of the open space `id`: the one its marker names, or, for a space without a
    /// marker, the one `nexus-flow.toml` names; `None` when neither names it, or its markers
    /// disagree.
    pub fn kind(&self, id: &SpaceId) -> Option<SpaceKind> {
        self.held(id)?;
        match self.marked.iter().find(|(held, _)| held == id) {
            Some(&(_, Marked::Kind(kind))) => return Some(kind),
            Some((_, Marked::Conflict)) => return None,
            Some((_, Marked::None)) | None => {}
        }
        self.kinds
            .iter()
            .find(|(named, _)| named == id)
            .map(|&(_, kind)| kind)
    }

    /// The open space `nexus-flow.toml` names as being of the kind `kind`, if it names one.
    pub fn named_as(&self, kind: SpaceKind) -> Option<SpaceId> {
        self.kinds
            .iter()
            .find(|&&(_, named)| named == kind)
            .map(|&(id, _)| id)
    }

    /// Whether `collection` may be written into the open space `id` (RFC 0001, "The model"):
    /// every write checks this first.
    pub fn check_write(&self, id: &SpaceId, collection: &str) -> Result<(), WrongSpace> {
        space_kind::check(collection, self.kind(id))
    }

    /// The checkout "on main" is read from; `None` when there is none, so "on main" is `null`.
    pub fn checkout(&self) -> Option<&Checkout> {
        self.checkout.as_ref()
    }

    /// Whether a write on it is refused: the lock is on and this process does not hold it on the
    /// database, as after an open for reading or once it let go (NXS-668, `crate::database_lock`).
    pub(crate) fn refuses_writes(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::database_lock::is_enabled()
                && self
                    .database()
                    .is_some_and(|database| !crate::database_lock::holds(&database))
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// Lets go of the hold of the write lock its open took, as a handle that stays open does
    /// before it waits (NXS-668); a write on it is refused from then on while the lock is on.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn let_go(&mut self) {
        self.lock = None;
    }

    /// The path of its database: the device's, or the session's; `None` in memory.
    #[cfg(not(target_arch = "wasm32"))]
    fn database(&self) -> Option<PathBuf> {
        let data = self.data.as_ref()?;
        Some(match &self.session {
            Some(session) => SessionFiles::of(data, session).database,
            None => data.device(),
        })
    }

    /// The open database, for sync (`crate::sync`).
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// The data directory the database lives in; `None` for a database in memory.
    pub(crate) fn data(&self) -> Option<&DataDir> {
        self.data.as_ref()
    }

    /// The data directory the database lives in, which a database in memory has not.
    pub(crate) fn data_dir(&self) -> Result<&DataDir, InitError> {
        self.data.as_ref().ok_or_else(|| InitError::Database {
            message: "a database in memory has no data directory".to_owned(),
        })
    }

    /// The files of the session whose member's database this is; `None` for the device's member
    /// and for a database in memory.
    pub(crate) fn session_files(&self) -> Option<SessionFiles> {
        Some(SessionFiles::of(
            self.data.as_ref()?,
            self.session.as_ref()?,
        ))
    }

    /// The relay the database syncs through; `None` when it syncs with none.
    pub(crate) fn relay(&self) -> Option<&RelayUrl> {
        self.relay.as_ref()
    }

    /// The token-gated relay the database syncs through, when a caller gave one.
    pub(crate) fn token(&self) -> Option<&TokenRelay> {
        self.token.as_ref()
    }

    /// The same spaces and checkout, opened again on the same member's database, syncing through
    /// the token-gated relay `token` (RFC 0001, "The library seam", `Engine::with_relay`). A
    /// database the store opened for another member cannot be opened again, and fails.
    pub async fn with_relay(self, token: TokenRelay) -> Result<Opened, InitError> {
        let ids = self.spaces.iter().map(|(id, _)| *id).collect();
        let (kinds, checkout, relay) = (self.kinds, self.checkout, self.relay);
        let (session, keys) = (self.session, self.keys);
        let data = self.data.ok_or_else(|| InitError::Database {
            message: "this database cannot be opened again on another relay".to_owned(),
        })?;
        drop(self.db);
        let db = match (&session, &keys) {
            (Some(session), _) => {
                let run_as = RunAs::Session(session.clone());
                open_member_through(&data, run_as, Network::Relay, Some(&token))
                    .await?
                    .0
            }
            (None, Some(keys)) => open_device(&data, keys.clone(), None, Some(&token)).await?,
            (None, None) => {
                return Err(InitError::Database {
                    message: "this database cannot be opened again on another relay".to_owned(),
                })
            }
        };
        let member = Member {
            db,
            data: &data,
            session,
            keys,
            relay,
        };
        let mut opened = open(member, ids, kinds, checkout).await?;
        opened.token = Some(token);
        Ok(opened)
    }

    /// The open spaces, each with what the database holds of it.
    pub(crate) fn spaces(&self) -> &[(SpaceId, Option<Space>)] {
        &self.spaces
    }

    /// Opens the space `id` beside the others as the repository's coordination space, as
    /// `nexus-flow.toml` will name it once a create or a join has written it; a space already
    /// open stays as it is.
    pub(crate) async fn open_coordination(&mut self, id: SpaceId) -> Result<(), InitError> {
        if self.held(&id).is_none() {
            let space = get(&self.db, id).await?;
            self.spaces.push((id, space));
            self.kinds.push((id, SpaceKind::Coordination));
            self.mark().await?;
        }
        Ok(())
    }

    /// Opens the space `id` beside the others, by id alone: its kind comes from its marker once
    /// the database holds it. A space already open stays as it is, and a space of another model,
    /// such as the account space, is not opened (NXS-621).
    pub(crate) async fn open_by_id(&mut self, id: SpaceId) -> Result<(), InitError> {
        if self.held(&id).is_none() {
            if let Lookup::Ours(space) = look_up(&self.db, id).await? {
                self.spaces.push((id, space));
                self.mark().await?;
            }
        }
        Ok(())
    }

    /// Moves the open space `id` first, so the reads that take the repository space answer from
    /// it (NXS-551): a browser database reads whichever of its spaces a page asks for.
    pub(crate) fn read_first(&mut self, id: &SpaceId) {
        if let Some(at) = self.spaces.iter().position(|(open, _)| open == id) {
            let space = self.spaces.remove(at);
            self.spaces.insert(0, space);
        }
    }

    /// Closes the open space `id`, as a leave does once `nexus-flow.toml` no longer names it.
    pub(crate) fn close(&mut self, id: &SpaceId) {
        self.spaces.retain(|(open, _)| open != id);
        self.kinds.retain(|(named, _)| named != id);
        self.marked.retain(|(held, _)| held != id);
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// The same spaces and checkout, open on the database `db` of another member, which syncs
    /// through `relay`: what a run of the move writes through as its migration member
    /// (`crate::migration::run`).
    pub(crate) async fn beside(
        &self,
        db: Db,
        relay: Option<RelayUrl>,
    ) -> Result<Opened, InitError> {
        let member = Member {
            db,
            data: self.data_dir()?,
            session: None,
            keys: None,
            relay,
        };
        let ids = self.spaces.iter().map(|(id, _)| *id).collect();
        open(member, ids, self.kinds.clone(), self.checkout.clone()).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// A second handle of the same member's database, opened now under the database's write lock,
    /// which the returned hold keeps (NXS-668, `crate::database_lock`): how a handle that stays open to
    /// sync writes. It syncs through the same relay or token, on the spaces `nexus-flow.toml` names
    /// now for a repository, so it sees what other processes wrote and created since this handle
    /// opened; otherwise on the same spaces. `None` for a database the store opened for another
    /// member or in memory, which cannot be opened again.
    pub async fn fresh(&self) -> Result<Option<(Opened, crate::database_lock::Held)>, InitError> {
        let Some(data) = &self.data else {
            return Ok(None);
        };
        let run_as = match (&self.session, &self.keys) {
            (Some(session), _) => RunAs::Session(session.clone()),
            (None, Some(keys)) => RunAs::Device(keys.clone()),
            (None, None) => return Ok(None),
        };
        let database = match &run_as {
            RunAs::Session(session) => SessionFiles::of(data, session).database,
            RunAs::Device(_) => data.device(),
        };
        let held = crate::database_lock::hold(&database)?;
        let (session, keys) = member_of(&run_as);
        let token = self.token.as_ref();
        let (db, relay) = match (&run_as, token) {
            (RunAs::Device(keys), Some(token)) => (
                open_device(data, keys.clone(), None, Some(token)).await?,
                self.relay.clone(),
            ),
            _ => open_member_through(data, run_as, Network::Relay, token).await?,
        };
        let (ids, kinds) = match &self.checkout {
            Some(checkout) => {
                let root = RepoRoot::find(&checkout.path)?;
                let config = Config::read(&root)?;
                let kinds = named_kinds(&config, &root)?;
                (kinds.iter().map(|(id, _)| *id).collect(), kinds)
            }
            None => (
                self.spaces.iter().map(|(id, _)| *id).collect(),
                self.kinds.clone(),
            ),
        };
        let member = Member {
            db,
            data,
            session,
            keys,
            relay,
        };
        let mut opened = open(member, ids, kinds, self.checkout.clone()).await?;
        opened.token = self.token.clone();
        Ok(Some((opened, held)))
    }

    /// Looks again for the open spaces the database did not hold, which sync may have brought. One
    /// that turns out to be of another model, such as the account space, which a device lists
    /// with no model while it joins it, is closed (NXS-621).
    pub(crate) async fn refresh(&mut self) -> Result<(), InitError> {
        let mut another = Vec::new();
        for (id, space) in &mut self.spaces {
            if space.is_none() {
                match look_up(&self.db, *id).await? {
                    Lookup::Ours(found) => *space = found,
                    Lookup::Another => another.push(*id),
                }
            }
        }
        for id in &another {
            self.close(id);
        }
        self.mark().await
    }

    /// Opens the member's database again, on the same spaces and through the same relay, and
    /// drops the database it replaces. Returns `false`, and changes nothing, for a database the
    /// store opened for another member, which it cannot open again.
    ///
    /// A stop-gap for NoCentralDB's NXS-320, which `crate::sync::wait` calls: a database opened
    /// while another handle of the same files syncs can count changes as unconfirmed that the
    /// relay confirmed, until it is opened again. It is removed with NXS-320's fix.
    pub async fn reopen(&mut self) -> Result<bool, InitError> {
        let Some(data) = &self.data else {
            return Ok(false);
        };
        let db = match (&self.session, &self.keys) {
            (Some(session), _) => {
                let run_as = RunAs::Session(session.clone());
                let token = self.token.as_ref();
                open_member_through(data, run_as, Network::Relay, token)
                    .await?
                    .0
            }
            (None, Some(keys)) => {
                let (relay, token) = (self.relay.as_ref(), self.token.as_ref());
                open_device(data, keys.clone(), relay, token).await?
            }
            (None, None) => return Ok(false),
        };
        let mut spaces = Vec::with_capacity(self.spaces.len());
        for (id, _) in &self.spaces {
            spaces.push((*id, get(&db, *id).await?));
        }
        self.spaces = spaces;
        self.db = db;
        self.mark().await?;
        Ok(true)
    }
}

impl Opened {
    /// The coordinations a session's database holds when its checkout's `nexus-flow.toml` names
    /// none and there are two or more, so none was opened (NXS-643); empty otherwise.
    pub fn unnamed_coordinations(&self) -> &[SpaceId] {
        &self.unnamed_coordinations
    }

    /// pm's session in a checkout whose `nexus-flow.toml` names no coordination, such as one
    /// committed before the coordination existed (NXS-643): when its database holds exactly one
    /// coordination space, by the space's markers, that space is opened as the coordination. Its
    /// membership there came from an admin of that coordination, at pairing or with `nxs member
    /// add`. Two or more are kept, unopened, for the refusal that names them; none changes nothing.
    /// A device, and a file that names a coordination, keep what the file says.
    async fn held_coordination(&mut self) -> Result<(), InitError> {
        if self.session.is_none() || self.named_as(SpaceKind::Coordination).is_some() {
            return Ok(());
        }
        let mut held = Vec::new();
        for info in self.db.spaces().list().await? {
            let id = SpaceId(info.id);
            let ours = info.model == Some(SpaceModel::Ours) && info.role.is_some();
            if !ours || self.spaces.iter().any(|(open, _)| *open == id) {
                continue;
            }
            let Some(space) = get(&self.db, id).await? else {
                continue;
            };
            if space_marker::read_held(self, &space).await? == Marked::Kind(SpaceKind::Coordination)
            {
                held.push((id, space));
            }
        }
        if held.len() > 1 {
            self.unnamed_coordinations = held.into_iter().map(|(id, _)| id).collect();
            return Ok(());
        }
        if let Some((id, space)) = held.pop() {
            self.spaces.push((id, Some(space)));
            self.kinds.push((id, SpaceKind::Coordination));
            self.mark().await?;
        }
        Ok(())
    }

    /// Reads the markers of every held space.
    async fn mark(&mut self) -> Result<(), InitError> {
        let mut marked = Vec::with_capacity(self.spaces.len());
        for (id, space) in &self.spaces {
            if space.is_some() {
                marked.push((*id, space_marker::read(self, id).await?));
            }
        }
        self.marked = marked;
        Ok(())
    }
}

impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opened")
            .field("session", &self.session)
            .field("relay", &self.relay)
            .field("spaces", &self.spaces)
            .field("kinds", &self.kinds)
            .field("marked", &self.marked)
            .field("checkout", &self.checkout)
            .finish_non_exhaustive()
    }
}

/// Opens the device member's database for the repository at or above `dir`, on the spaces its
/// `nexus-flow.toml` names. Outside a repository the error says to run `nxs init`, and nothing
/// is created.
pub async fn repository(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<Opened, InitError> {
    repository_as(dir, data, RunAs::Device(keys)).await
}

/// [`repository`], on the database of the member `run_as` names.
pub async fn repository_as(dir: &Path, data: &DataDir, run_as: RunAs) -> Result<Opened, InitError> {
    repository_on(dir, data, run_as, Network::Relay).await
}

/// [`repository_as`], on the network `network` allows.
pub(crate) async fn repository_on(
    dir: &Path,
    data: &DataDir,
    run_as: RunAs,
    network: Network,
) -> Result<Opened, InitError> {
    let root = RepoRoot::find(dir)?;
    let config = Config::read(&root)?;
    let kinds = named_kinds(&config, &root)?;
    let (session, keys) = member_of(&run_as);
    let (db, relay) = open_in(&root, data, run_as, network).await?;
    let member = Member {
        db,
        data,
        session,
        keys,
        relay,
    };
    on_repository(member, &root, config, kinds).await
}

#[cfg(not(target_arch = "wasm32"))]
/// [`repository`], syncing through `relay` instead of the relay the device's settings name, such
/// as a run's own relay on loopback (`crate::migration::run`).
pub(crate) async fn repository_through(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    relay: RelayUrl,
) -> Result<Opened, InitError> {
    let root = RepoRoot::find(dir)?;
    let config = Config::read(&root)?;
    let kinds = named_kinds(&config, &root)?;
    root.check_data_dir(data)?;
    let db = open_db(data, keys.clone(), Some(&relay)).await?;
    let member = Member {
        db,
        data,
        session: None,
        keys: Some(keys),
        relay: Some(relay),
    };
    on_repository(member, &root, config, kinds).await
}

/// `member`'s database open on the spaces `config` names, `kinds`, with the checkout at `root`.
async fn on_repository(
    member: Member<'_>,
    root: &RepoRoot,
    config: Config,
    kinds: Vec<(SpaceId, SpaceKind)>,
) -> Result<Opened, InitError> {
    let ids = kinds.iter().map(|&(id, _)| id).collect();
    let named = config.repository.clone();
    let checkout = Checkout {
        path: root.path().to_path_buf(),
        base: config.base,
    };
    let mut opened = open(member, ids, kinds, Some(checkout)).await?;
    opened.held_coordination().await?;
    // A copy whose merge stopped is named until the merge completes, and the database does not
    // hold it: nothing reads or writes before `nxs sync` carried the merge on (RFC 0012, "Nothing
    // is lost if it stops").
    let unheld = named
        .parse::<SpaceId>()
        .is_ok_and(|id| opened.held(&id) == Some(false));
    if unheld {
        if let Some(into) = crate::space_merge::stopped_into(opened.db(), &named).await? {
            return Err(InitError::MergeUnfinished { space: named, into });
        }
    }
    Ok(opened)
}

/// The browser's database `db` (`crate::memory`), in memory or on OPFS, syncing through `token`,
/// open on no space yet and without a checkout: it has no data directory and no settings, and its
/// keys are the SDK's, in memory or in IndexedDB.
pub(crate) fn in_memory(db: Db, token: TokenRelay) -> Opened {
    Opened {
        db,
        data: None,
        session: None,
        keys: None,
        relay: None,
        token: Some(token),
        spaces: Vec::new(),
        kinds: Vec::new(),
        marked: Vec::new(),
        unnamed_coordinations: Vec::new(),
        checkout: None,
        #[cfg(not(target_arch = "wasm32"))]
        lock: None,
    }
}

/// The device member's database `db`, which has just created the space `id`, open on that space
/// alone, without a checkout: what `crate::space::init` writes the device's own record through
/// before `nexus-flow.toml` names the space. Its kind comes from the marker its creation wrote.
pub(crate) async fn created(
    db: Db,
    relay: Option<RelayUrl>,
    data: &DataDir,
    id: SpaceId,
) -> Result<Opened, InitError> {
    let member = Member {
        db,
        data,
        session: None,
        keys: None,
        relay,
    };
    open(member, vec![id], Vec::new(), None).await
}

/// Opens the device member's database on the space `id`. With `git`, the checkout is the
/// repository at or above it, whose `nexus-flow.toml` gives the base branch; without it there
/// is none, and "on main" is `null`.
pub async fn space(
    id: SpaceId,
    git: Option<&Path>,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Opened, InitError> {
    space_as(id, git, data, RunAs::Device(keys)).await
}

/// [`space`], on the database of the member `run_as` names.
pub async fn space_as(
    id: SpaceId,
    git: Option<&Path>,
    data: &DataDir,
    run_as: RunAs,
) -> Result<Opened, InitError> {
    let (session, keys) = member_of(&run_as);
    let ((db, relay), kinds, checkout) = match git {
        Some(dir) => {
            let root = RepoRoot::find(dir)?;
            let config = Config::read(&root)?;
            let kinds = named_kinds(&config, &root)?;
            let db = open_in(&root, data, run_as, Network::Relay).await?;
            let checkout = Checkout {
                path: root.path().to_path_buf(),
                base: config.base,
            };
            (db, kinds, Some(checkout))
        }
        None => (
            open_member(data, run_as, Network::Relay).await?,
            Vec::new(),
            None,
        ),
    };
    let member = Member {
        db,
        data,
        session,
        keys,
        relay,
    };
    open(member, vec![id], kinds, checkout).await
}

/// The database of the member `run_as` names, syncing through the relay its settings name, open
/// on no space and without a checkout: pm's session in a checkout whose `nexus-flow.toml` names no
/// space yet, before manufakt.io's page creates or picks it (RFC 0012, "A cloud session starts a
/// project").
pub async fn member_only(data: &DataDir, run_as: RunAs) -> Result<Opened, InitError> {
    let (session, keys) = member_of(&run_as);
    let (db, relay) = open_member(data, run_as, Network::Relay).await?;
    let member = Member {
        db,
        data,
        session,
        keys,
        relay,
    };
    open(member, Vec::new(), Vec::new(), None).await
}

/// The device member's database, syncing through the relay its settings name, open on no space
/// and without a checkout: what brings the account's spaces in for a checkout whose
/// `nexus-flow.toml` names none (RFC 0012, "The space, found or created"), since
/// `crate::space_merge::catch_up` opens every space of nexus-flow's model the database holds.
pub async fn device(data: &DataDir, keys: DeviceKeys) -> Result<Opened, InitError> {
    member_only(data, RunAs::Device(keys)).await
}

/// The device member's database open on the space `id` alone, off the network and without a
/// checkout: how the merge writes into the account's space, so that nothing of it reaches the relay
/// before it is complete (RFC 0012, "Nothing is lost if it stops").
pub(crate) async fn space_offline(
    id: SpaceId,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Opened, InitError> {
    let run_as = RunAs::Device(keys);
    let (session, keys) = member_of(&run_as);
    let (db, _) = open_member(data, run_as, Network::Offline).await?;
    let member = Member {
        db,
        data,
        session,
        keys,
        relay: None,
    };
    open(member, vec![id], Vec::new(), None).await
}

/// The session `run_as` names, or the device's keys.
fn member_of(run_as: &RunAs) -> (Option<SessionId>, Option<DeviceKeys>) {
    match run_as {
        RunAs::Device(keys) => (None, Some(keys.clone())),
        RunAs::Session(session) => (Some(session.clone()), None),
    }
}

/// The spaces `config` names, with their kinds: the repository space first.
fn named_kinds(config: &Config, root: &RepoRoot) -> Result<Vec<(SpaceId, SpaceKind)>, InitError> {
    let mut kinds = vec![(parse(&config.repository, root)?, SpaceKind::Repository)];
    if let Some(coordination) = &config.coordination {
        kinds.push((parse(coordination, root)?, SpaceKind::Coordination));
    }
    Ok(kinds)
}

/// A member's database as it was opened.
struct Member<'a> {
    db: Db,
    data: &'a DataDir,
    session: Option<SessionId>,
    keys: Option<DeviceKeys>,
    relay: Option<RelayUrl>,
}

async fn open(
    member: Member<'_>,
    ids: Vec<SpaceId>,
    kinds: Vec<(SpaceId, SpaceKind)>,
    checkout: Option<Checkout>,
) -> Result<Opened, InitError> {
    let mut spaces = Vec::with_capacity(ids.len());
    for id in ids {
        spaces.push((id, get(&member.db, id).await?));
    }
    let mut opened = Opened {
        db: member.db,
        data: Some(member.data.clone()),
        session: member.session,
        keys: member.keys,
        relay: member.relay,
        token: None,
        spaces,
        kinds,
        marked: Vec::new(),
        unnamed_coordinations: Vec::new(),
        checkout,
        #[cfg(not(target_arch = "wasm32"))]
        lock: None,
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        opened.lock = opened
            .database()
            .and_then(|database| crate::database_lock::adopt(&database));
    }
    opened.mark().await?;
    Ok(opened)
}

/// The space `id`, or `None` while the database holds none of it.
/// What the database holds of a space it did not hold when it was opened by id.
enum Lookup {
    /// A space of the lock's model, or one the database holds none of yet.
    Ours(Option<Space>),
    /// A space of another model, which the store never opens.
    Another,
}

/// What the database `db` holds of the space `id`: [`Lookup::Another`] for a space of another
/// model, which a device lists with no model while it joins it.
async fn look_up(db: &Db, id: SpaceId) -> Result<Lookup, InitError> {
    match db.spaces().get(id.0).await {
        Err(e) if e.code() == ErrorCode::SpaceOfAnotherModel => Ok(Lookup::Another),
        found => Ok(Lookup::Ours(held(found)?)),
    }
}

async fn get(db: &Db, id: SpaceId) -> Result<Option<Space>, InitError> {
    held(db.spaces().get(id.0).await)
}

/// The space `found`, or `None` when the database holds none of it.
fn held(found: Result<Space, nocentraldb::Error>) -> Result<Option<Space>, InitError> {
    match found {
        Ok(space) => Ok(Some(space)),
        Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn parse(text: &str, root: &RepoRoot) -> Result<SpaceId, InitError> {
    text.parse().map_err(|error| InitError::SpaceId {
        file: root.config_file(),
        error,
    })
}
