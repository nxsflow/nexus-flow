//! The merge of a second copy of the project into the account's existing space (RFC 0012, "When a
//! second copy of the project merges"; NXS-554). A device ran `nxs init` before it was in the
//! person's account, so its own account holds a space of the project, with tickets of its own.
//! Once the setup paired it into the person's account beside that database (`device-<n>/`), the
//! copy's objects are copied into the account's space of the same origin, and `nexus-flow.toml`
//! names that space from then on:
//!
//! - [`mergeable`] says, before the setup pairs, whether the copy may merge at all: the device is
//!   its only member, it is the one space of the device's own account and the one
//!   `nexus-flow.toml` names, it was not moved from v1, and it has an origin.
//! - [`candidates`] lists, once paired, the account's spaces the copy may merge into: same origin
//!   key, created by the person's account (every admin of it is of the account), and the device's
//!   role there `owner` or `developer`.
//! - [`plan`] counts what [`run`] copies, and the keys the space already holds.
//! - [`run`] copies the objects as new objects, one change each with its `spaceMergeRecord`, then
//!   writes the links through the map from old ids to new ones, and marks the merge complete
//!   before it rewrites `nexus-flow.toml`. A merge that stopped is carried on by [`run`] again: it
//!   rebuilds the map from the records. The old database is opened off the network and never
//!   written; the account's database is opened off the network, so nothing of a merge reaches the
//!   relay before it is complete.
//! - [`unfinished`] finds a merge that stopped, for the next `nxs sync`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nocentraldb::{Db, MemberId, Object, ObjectId, Reference, Role, Space, SpaceModel, Value};

use crate::clock::{self, Instant};
use crate::config::Config;
use crate::data_dir::DataDir;
use crate::factory;
use crate::id::SpaceId;
use crate::members::{own, MemberError};
use crate::model;
use crate::open::{open_db, open_device_at, DeviceKeys, InitError};
use crate::opened::{self, Opened};
use crate::origin::{self, Origin};
use crate::repo_root::RepoRoot;
use crate::space_merge_guard::{MERGE, RECORDS};
use crate::sync::{self, Behind, SpaceBehind, SyncError};
use crate::tickets::time;
use crate::write::WriteError;

/// The page size of a read through an index, NoCentralDB's largest.
const PAGE: usize = 1000;

/// How long the list of the account's spaces must stay the same, once every space in it is caught
/// up, before [`catch_up`] ends: the relay hands a paired device the account's spaces one by one,
/// as the account's devices add it to each. It is a quiet period, not a signal: NoCentralDB tells
/// an app no list of the account's spaces to wait for, since only the account space records them
/// and the SDK does not let the app read it (NXS-627).
const SETTLE: Duration = Duration::from_secs(2);

/// How often [`catch_up`] looks at the list again while it settles.
const LOOK: Duration = Duration::from_millis(250);

/// The collection of the role records, and the roles that create tickets.
const MEMBERS: &str = "spaceMember";
const WRITING_ROLES: [&str; 2] = ["owner", "developer"];

/// Why a merge cannot be planned or run.
#[derive(Debug)]
pub enum MergeError {
    /// A database or the repository could not be opened.
    Init(InitError),
    /// NoCentralDB refused or failed a read or a write.
    Database(String),
    /// The store refused a write of the merge.
    Write(WriteError),
    /// There is nothing to merge, or the space named is not one to merge into.
    NotMergeable(String),
    /// The merge stopped after the number of changes a test asked for; the next run carries it on.
    Stopped,
    /// The sync that brings the account's spaces in did not finish.
    Sync(SyncError),
    /// The device's records in the account's spaces could not be written.
    Member(MemberError),
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MergeError::Init(e) => e.fmt(f),
            MergeError::Database(message) => write!(f, "the merge: {message}"),
            MergeError::Write(e) => e.fmt(f),
            MergeError::NotMergeable(message) => f.write_str(message),
            MergeError::Stopped => {
                f.write_str("the merge stopped before it was complete: run nxs sync to carry it on")
            }
            MergeError::Sync(e) => e.fmt(f),
            MergeError::Member(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MergeError {}

impl From<InitError> for MergeError {
    fn from(e: InitError) -> Self {
        MergeError::Init(e)
    }
}

impl From<SyncError> for MergeError {
    fn from(e: SyncError) -> Self {
        MergeError::Sync(e)
    }
}

impl From<MemberError> for MergeError {
    fn from(e: MemberError) -> Self {
        MergeError::Member(e)
    }
}

impl From<nocentraldb::Error> for MergeError {
    fn from(e: nocentraldb::Error) -> Self {
        MergeError::Database(e.to_string())
    }
}

impl From<WriteError> for MergeError {
    fn from(e: WriteError) -> Self {
        MergeError::Write(e)
    }
}

impl From<crate::config::ConfigError> for MergeError {
    fn from(e: crate::config::ConfigError) -> Self {
        MergeError::Init(e.into())
    }
}

impl From<crate::repo_root::RootError> for MergeError {
    fn from(e: crate::repo_root::RootError) -> Self {
        MergeError::Init(e.into())
    }
}

/// A space of the person's account the copy may merge into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub space: String,
    pub host: String,
    pub org: String,
    pub repo: String,
    /// How many tickets it holds.
    pub tickets: usize,
    /// When a ticket of it last changed, RFC 3339; `None` when it holds none.
    pub updated: Option<String>,
}

/// What a merge copies, counted before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The copy's space id.
    pub old: String,
    /// The id of the space it merges into.
    pub into: String,
    pub tickets: usize,
    /// The decisions it copies: those whose handle the space does not hold yet.
    pub decisions: usize,
    pub notes: usize,
    /// How many copied keys the space already holds.
    pub shared_keys: usize,
    /// How many objects it copies in all.
    pub objects: usize,
}

/// A merge that completed, with what it copied, and the name of the repository's root folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub plan: Plan,
    pub name: String,
}

/// One object of the copy, in the order the merge copies it.
struct Source {
    collection: &'static str,
    object: Object,
}

/// The copy: the device's old database, its space and its member there.
struct Copy {
    db: Db,
    space: Space,
    id: SpaceId,
    member: MemberId,
}

/// Whether the copy the device's database holds may merge (RFC 0012, "When it runs"), for the
/// repository at or above `dir`, asked before the setup pairs: the database holds an account
/// whose one space is the one `nexus-flow.toml` names, beside the factory space it names, the
/// device is the only member of both, it was not
/// moved from v1, and it has an origin, recorded or the checkout's. Gives that origin; `None`
/// when the copy may not merge. It opens the database off the network and never creates one.
pub async fn mergeable(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Option<Origin>, InitError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    if !data.device().exists() {
        return Ok(None);
    }
    let root = match RepoRoot::find(dir) {
        Ok(root) => root,
        Err(_) => return Ok(None),
    };
    let named = Config::read(&root)?.repository;
    let db = open_db(data, keys, None).await?;
    if db.account().identity().is_none() {
        return Ok(None);
    }
    let mut spaces: Vec<SpaceId> = db
        .spaces()
        .list()
        .await?
        .into_iter()
        .map(|info| SpaceId(info.id))
        .collect();
    spaces.sort();
    let Some(id) = spaces.iter().find(|s| s.to_string() == named) else {
        return Ok(None);
    };
    let space = db.spaces().get(id.0).await?;
    // `nxs init` creates the repository's factory space with it (RFC 0013): the copy holds both.
    let own = factory::record::with_factory(&db, &space).await?;
    if spaces != own {
        return Ok(None);
    }
    for id in &own {
        if !db.spaces().get(id.0).await?.status().current().only_member {
            return Ok(None);
        }
    }
    if moved_from_v1(&root, &db, &space, &named).await? {
        return Ok(None);
    }
    match origin::read_in(&db, &space).await? {
        Some(origin) => Ok(Some(origin)),
        None => Ok(origin::of_checkout(root.path())),
    }
}

/// Whether the copy was moved from v1 (RFC 0008): the checkout's marker names it, or one of its
/// tickets carries a v1 id. A move writes into one space, and its catch-up finds its records there.
async fn moved_from_v1(
    root: &RepoRoot,
    db: &Db,
    space: &Space,
    id: &str,
) -> Result<bool, nocentraldb::Error> {
    let marker = root.path().join(".nxs").join("migrated.toml");
    if std::fs::read_to_string(marker).is_ok_and(|text| text.contains(id)) {
        return Ok(true);
    }
    let tickets = all(db, space, "ticketsTicket", "byUpdatedAt", Vec::new()).await?;
    Ok(tickets
        .iter()
        .any(|t| t.get::<&str>("v1Id").ok().flatten().is_some()))
}

/// The database the device left behind when it paired beside it: the one before the newest. `None`
/// when the device never paired beside a database.
fn left_behind(data: &DataDir) -> Option<PathBuf> {
    let newest = data.device();
    let n: u64 = newest
        .file_name()?
        .to_str()?
        .strip_prefix("device-")?
        .parse()
        .ok()?;
    Some(match n {
        0..=2 => data.root().join("device"),
        n => data.root().join(format!("device-{}", n - 1)),
    })
}

/// Opens the copy: the space `nexus-flow.toml` names, in the database the device left behind.
async fn copy(root: &RepoRoot, data: &DataDir, keys: &DeviceKeys) -> Result<Copy, MergeError> {
    let named = Config::read(root)?.repository;
    let old = left_behind(data).ok_or_else(|| {
        MergeError::NotMergeable(
            "this device was not paired beside a copy of its own, so there is nothing to merge"
                .to_owned(),
        )
    })?;
    let db = open_device_at(keys.clone(), &old).await?;
    let id: SpaceId = named
        .parse()
        .map_err(|_| MergeError::NotMergeable(format!("{named} is no space id")))?;
    let space = db.spaces().get(id.0).await.map_err(|_| {
        MergeError::NotMergeable(format!(
            "the database this device left behind holds no space {named}, so there is nothing to merge"
        ))
    })?;
    let member = db.member();
    Ok(Copy {
        db,
        space,
        id,
        member,
    })
}

/// The copy's origin: the one it records, else the checkout's.
async fn copy_origin(root: &RepoRoot, copy: &Copy) -> Result<Option<Origin>, MergeError> {
    Ok(match origin::read_in(&copy.db, &copy.space).await? {
        Some(origin) => Some(origin),
        None => origin::of_checkout(root.path()),
    })
}

/// The spaces of the person's account the copy at or above `dir` may merge into (RFC 0012, "Which
/// space it merges into"), read from the device's database as it is now, the one paired into the
/// account, off the network.
pub async fn candidates(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Vec<Candidate>, MergeError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let root = RepoRoot::find(dir)?;
    let copy = copy(&root, data, &keys).await?;
    let Some(origin) = copy_origin(&root, &copy).await? else {
        return Ok(Vec::new());
    };
    let db = open_db(data, keys, None).await?;
    Ok(of_origin(&db, &origin).await?.0)
}

/// The repository spaces `db` holds whose origin has `origin`'s key, in two lists: those the
/// person's account created (every admin of it is of the account) where the device's role reads
/// `owner` or `developer`, the candidates; and those another account created, a teammate's.
pub(crate) async fn of_origin(
    db: &Db,
    origin: &Origin,
) -> Result<(Vec<Candidate>, Vec<Candidate>), nocentraldb::Error> {
    let Some(own) = db.account().fingerprint() else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut found = Vec::new();
    let mut others = Vec::new();
    for info in db.spaces().list().await? {
        if info.joining || info.role.is_none() {
            continue;
        }
        let Ok(space) = db.spaces().get(info.id).await else {
            continue;
        };
        if !is_repository(db, &space).await? {
            continue;
        }
        let Some(theirs) = origin::read_in(db, &space).await? else {
            continue;
        };
        if theirs.key() != origin.key() {
            continue;
        }
        let admins: Vec<_> = space
            .members()
            .list()
            .await?
            .into_iter()
            .filter(|m| m.role == Some(Role::Admin))
            .collect();
        let accounts = !admins.is_empty()
            && admins
                .iter()
                .all(|m| m.account == own || m.linked_to == Some(own));
        let tickets = all(db, &space, "ticketsTicket", "byUpdatedAt", Vec::new()).await?;
        let candidate = Candidate {
            space: info.id.to_string(),
            host: theirs.host,
            org: theirs.org,
            repo: theirs.repo,
            updated: tickets
                .first()
                .and_then(|t| t.get::<&str>("updatedAt").ok().flatten())
                .map(str::to_owned),
            tickets: tickets.len(),
        };
        match accounts {
            true if writes(db, &space, db.member()).await? => found.push(candidate),
            true => {}
            false => others.push(candidate),
        }
    }
    Ok((found, others))
}

/// Whether `space`'s marker names a repository space.
async fn is_repository(db: &Db, space: &Space) -> Result<bool, nocentraldb::Error> {
    let markers = all(db, space, "spaceKind", "byKind", Vec::new()).await?;
    Ok(!markers.is_empty()
        && markers
            .iter()
            .all(|m| m.get::<&str>("kind").ok().flatten() == Some("repository")))
}

/// Whether `member`'s role record in `space` reads a role that creates tickets.
async fn writes(db: &Db, space: &Space, member: MemberId) -> Result<bool, nocentraldb::Error> {
    Ok(record(db, space, member)
        .await?
        .and_then(|r| r.get::<&str>("role").ok().flatten().map(str::to_owned))
        .is_some_and(|role| WRITING_ROLES.contains(&role.as_str())))
}

/// `member`'s role record in `space`.
async fn record(
    db: &Db,
    space: &Space,
    member: MemberId,
) -> Result<Option<Object>, nocentraldb::Error> {
    Ok(all(
        db,
        space,
        MEMBERS,
        "byMember",
        vec![Value::from(member.to_string())],
    )
    .await?
    .into_iter()
    .next())
}

/// Every object of `collection` in `space` that `index` finds with its equality prefix `equal`.
async fn all(
    db: &Db,
    space: &Space,
    collection: &str,
    index: &str,
    equal: Vec<Value>,
) -> Result<Vec<Object>, nocentraldb::Error> {
    let query = db.index(collection, index)?.equal(equal).take(PAGE);
    let mut page = space.find(query.clone()).await?;
    let mut objects = std::mem::take(&mut page.items);
    while let (true, Some(cursor)) = (page.has_more, page.cursor.take()) {
        page = space.find(query.clone().after(cursor)).await?;
        objects.append(&mut page.items);
    }
    Ok(objects.into_iter().filter(|o| !o.deleted()).collect())
}

/// Every object of the copy the merge copies, in the order it copies them: tickets by key, their
/// notes, work links and references, then decisions with their topics, subjects and
/// supersessions, then daily notes with their items and goals. A link of an object that must take
/// it at its create points to an object copied before it.
async fn sources(copy: &Copy) -> Result<Vec<Source>, nocentraldb::Error> {
    let (db, space) = (&copy.db, &copy.space);
    let mut out = Vec::new();
    let mut tickets = all(db, space, "ticketsTicket", "byUpdatedAt", Vec::new()).await?;
    tickets.sort_by_key(|t| key_order(t.get::<&str>("key").ok().flatten().unwrap_or_default()));
    let ids: Vec<ObjectId> = tickets.iter().map(Object::id).collect();
    out.extend(tickets.into_iter().map(|object| Source {
        collection: "ticketsTicket",
        object,
    }));
    for collection in ["ticketsNote", "ticketsWork", "ticketsReference"] {
        for ticket in &ids {
            let found = all(
                db,
                space,
                collection,
                "byTicket",
                vec![Value::from(*ticket)],
            )
            .await?;
            out.extend(
                found
                    .into_iter()
                    .map(|object| Source { collection, object }),
            );
        }
    }
    let mut decisions = all(db, space, "decisionsDecision", "byDate", Vec::new()).await?;
    decisions.reverse();
    let ids: Vec<ObjectId> = decisions.iter().map(Object::id).collect();
    out.extend(decisions.into_iter().map(|object| Source {
        collection: "decisionsDecision",
        object,
    }));
    for collection in ["decisionsTopic", "decisionsSubject"] {
        for decision in &ids {
            let found = all(
                db,
                space,
                collection,
                "byDecision",
                vec![Value::from(*decision)],
            )
            .await?;
            out.extend(
                found
                    .into_iter()
                    .map(|object| Source { collection, object }),
            );
        }
    }
    let mut supersessions = all(db, space, "decisionsSupersession", "byDate", Vec::new()).await?;
    supersessions.reverse();
    out.extend(supersessions.into_iter().map(|object| Source {
        collection: "decisionsSupersession",
        object,
    }));
    let mut notes = all(db, space, "statusNote", "byDate", Vec::new()).await?;
    notes.reverse();
    let ids: Vec<ObjectId> = notes.iter().map(Object::id).collect();
    out.extend(notes.into_iter().map(|object| Source {
        collection: "statusNote",
        object,
    }));
    for collection in ["statusItem", "statusGoal"] {
        for note in &ids {
            let found = all(db, space, collection, "byNote", vec![Value::from(*note)]).await?;
            out.extend(
                found
                    .into_iter()
                    .map(|object| Source { collection, object }),
            );
        }
    }
    Ok(out)
}

/// The order of a key `<tag>.<number>`: by tag, then by number.
fn key_order(key: &str) -> (String, u64, String) {
    match key.split_once('.') {
        Some((tag, n)) => (
            tag.to_owned(),
            n.parse().unwrap_or(u64::MAX),
            key.to_owned(),
        ),
        None => (key.to_owned(), u64::MAX, key.to_owned()),
    }
}

/// The merge's view of the copy and the space it merges into, before anything is written.
struct Prepared {
    copy: Copy,
    sources: Vec<Source>,
    /// For each decision of the copy whose handle the space already holds, the space's decision.
    known: BTreeMap<ObjectId, ObjectId>,
    shared_keys: usize,
}

/// Reads the copy and checks `into` against the candidates.
async fn prepare(
    root: &RepoRoot,
    data: &DataDir,
    keys: &DeviceKeys,
    target: &Opened,
    into: &SpaceId,
) -> Result<Prepared, MergeError> {
    let copy = copy(root, data, keys).await?;
    let sources = sources(&copy).await?;
    let mut known = BTreeMap::new();
    let mut shared_keys = 0;
    for source in &sources {
        match source.collection {
            "decisionsDecision" => {
                let handle = text(&source.object, "handle");
                if let Some(handle) = handle {
                    let found = target
                        .find(
                            into,
                            "decisionsDecision",
                            "byHandle",
                            vec![Value::from(handle)],
                        )
                        .await?;
                    if let Some(theirs) = found.iter().find(|o| !o.deleted()) {
                        known.insert(source.object.id(), theirs.id());
                    }
                }
            }
            "ticketsTicket" => {
                if let Some(key) = text(&source.object, "key") {
                    let found = target
                        .find(into, "ticketsTicket", "byKey", vec![Value::from(key)])
                        .await?;
                    if found.iter().any(|o| !o.deleted()) {
                        shared_keys += 1;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(Prepared {
        copy,
        sources,
        known,
        shared_keys,
    })
}

impl Prepared {
    /// Whether `source` is copied: not a decision the space holds, nor a topic or subject of one.
    fn copies(&self, source: &Source) -> bool {
        match source.collection {
            "decisionsDecision" => !self.known.contains_key(&source.object.id()),
            "decisionsTopic" | "decisionsSubject" => source
                .object
                .get::<ObjectId>("decision")
                .ok()
                .flatten()
                .is_none_or(|d| !self.known.contains_key(&d)),
            "decisionsSupersession" => ["decision", "supersedes"].iter().all(|field| {
                source
                    .object
                    .get::<ObjectId>(field)
                    .ok()
                    .flatten()
                    .is_none_or(|d| !self.known.contains_key(&d))
            }),
            _ => true,
        }
    }

    fn plan(&self, into: &SpaceId) -> Plan {
        let copied: Vec<&Source> = self.sources.iter().filter(|s| self.copies(s)).collect();
        let count = |collection: &str| copied.iter().filter(|s| s.collection == collection).count();
        Plan {
            old: self.copy.id.0.to_string(),
            into: into.0.to_string(),
            tickets: count("ticketsTicket"),
            decisions: count("decisionsDecision"),
            notes: count("ticketsNote"),
            shared_keys: self.shared_keys,
            objects: copied.len(),
        }
    }
}

/// What a merge of the copy at or above `dir` into the space `into` copies, counted before it runs
/// (RFC 0012, "What the person sees and confirms").
pub async fn plan(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    into: &str,
) -> Result<Plan, MergeError> {
    let root = RepoRoot::find(dir)?;
    let into = parse(into)?;
    check_candidate(dir, data, &keys, &into).await?;
    let target = opened::space_offline(into, data, keys.clone()).await?;
    let prepared = prepare(&root, data, &keys, &target, &into).await?;
    Ok(prepared.plan(&into))
}

/// Refuses `into` unless it is one of the [`candidates`].
async fn check_candidate(
    dir: &Path,
    data: &DataDir,
    keys: &DeviceKeys,
    into: &SpaceId,
) -> Result<(), MergeError> {
    let wanted = into.0.to_string();
    if candidates(dir, data, keys.clone())
        .await?
        .iter()
        .any(|c| c.space == wanted)
    {
        Ok(())
    } else {
        Err(MergeError::NotMergeable(format!(
            "{wanted} is no space of your account with this repository's origin that this device may write, so nothing was merged into it"
        )))
    }
}

/// Syncs the device's database, paired into the person's account beside its own, until the
/// account's spaces are in it and caught up, then writes the device's own records there and waits
/// until the relay confirmed them (RFC 0012, "The order of the setup"). `opened` is the device's
/// engine on the repository, whose `nexus-flow.toml` still names the copy, which this database
/// does not hold: that space is closed, and every space of nexus-flow's model the database lists
/// is opened instead. A space the device is still joining has no model yet, and may be the
/// account space, of another model: the catch-up waits until it opened, and never opens it while
/// it joins (NXS-621). With `timeout`, a wait that outlasts it ends in [`SyncError::TimedOut`].
/// Gives how many records it wrote.
///
/// It takes the account's spaces as complete once their list stayed the same for [`SETTLE`], since
/// NoCentralDB gives an app no signal that the device now holds all of them (NXS-627). A space a
/// device of the account adds this device to later, such as one the pairing device had not synced
/// yet when it paired, is missed: the setup then merges into the spaces it saw, and the next
/// `nxs sync` finds the late space.
pub async fn catch_up(opened: &mut Opened, timeout: Option<Duration>) -> Result<usize, MergeError> {
    let start = Instant::now();
    let left = || timeout.map(|t| t.saturating_sub(start.elapsed()));
    let unheld: Vec<SpaceId> = opened
        .spaces()
        .iter()
        .filter(|(_, space)| space.is_none())
        .map(|(id, _)| *id)
        .collect();
    for id in &unheld {
        opened.close(id);
    }
    let mut settled = Instant::now();
    loop {
        let mut opened_more = false;
        let mut joining = Vec::new();
        for info in opened.db().spaces().list().await? {
            let id = SpaceId(info.id);
            if info.joining {
                joining.push(id);
                continue;
            }
            if info.model != Some(SpaceModel::Ours) || opened.held(&id).is_some() {
                continue;
            }
            opened.open_by_id(id).await?;
            opened_more = true;
        }
        if opened_more || !joining.is_empty() {
            settled = Instant::now();
        }
        sync::wait(opened, left()).await?;
        if !opened_more && joining.is_empty() && settled.elapsed() >= SETTLE {
            break;
        }
        if left().is_some_and(|l| l.is_zero()) {
            if !joining.is_empty() {
                return Err(MergeError::Sync(SyncError::TimedOut(still_joining(
                    opened, joining,
                ))));
            }
            break;
        }
        clock::sleep(LOOK).await;
    }
    let written = own::write(opened).await?;
    if written > 0 {
        sync::wait(opened, left()).await?;
    }
    Ok(written)
}

/// What a catch-up that timed out still waits for: the spaces `joining`, which the device lists
/// with no model until it holds a key that opens their genesis.
fn still_joining(opened: &Opened, joining: Vec<SpaceId>) -> Behind {
    let sync = opened.db().sync().current();
    Behind {
        connection: sync::connection(sync.connection),
        error: sync.error,
        unconfirmed: sync.unconfirmed,
        spaces: joining
            .into_iter()
            .map(|space| SpaceBehind {
                space,
                held: false,
                initial_sync_complete: false,
                behind: 0,
            })
            .collect(),
    }
}

/// Names the account's space `into` in `nexus-flow.toml` in place of the fresh copy at or above
/// `dir`, which nothing of moves (RFC 0012, "When it runs"): the setup no longer creates the space
/// again under the person's account when one of the same origin is there. `into` must be one of
/// the [`candidates`], and the copy fresh: it holds no ticket, decision or daily note.
pub async fn use_space(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    into: &str,
) -> Result<(), MergeError> {
    let root = RepoRoot::find(dir)?;
    let into = parse(into)?;
    check_candidate(dir, data, &keys, &into).await?;
    let target = opened::space_offline(into, data, keys.clone()).await?;
    let prepared = prepare(&root, data, &keys, &target, &into).await?;
    drop(target);
    if prepared.plan(&into).objects > 0 {
        return Err(MergeError::NotMergeable(
            "this copy holds tickets, decisions or notes of its own, so it is merged, not replaced"
                .to_owned(),
        ));
    }
    let old = Config::read(&root)?.repository;
    if old != into.0.to_string() {
        Config::write_repository(&root, &old, &into.0.to_string())?;
    }
    Ok(())
}

fn parse(id: &str) -> Result<SpaceId, MergeError> {
    id.parse()
        .map_err(|_| MergeError::NotMergeable(format!("{id} is no space id")))
}

/// Merges the copy at or above `dir` into the space `into`, or carries on a merge of it that
/// stopped, and writes `into` into `nexus-flow.toml` once the merge is complete (RFC 0012, "What
/// moves", "Nothing is lost if it stops").
pub async fn run(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    into: &str,
) -> Result<Merged, MergeError> {
    run_with(dir, data, keys, into, None).await
}

/// [`run`], stopping with [`MergeError::Stopped`] after `stop` changes when it is given: how the
/// tests stop a merge half way.
pub async fn run_with(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    into: &str,
    stop: Option<usize>,
) -> Result<Merged, MergeError> {
    let root = RepoRoot::find(dir)?;
    let into = parse(into)?;
    let target = opened::space_offline(into, data, keys.clone()).await?;
    let old = Config::read(&root)?.repository;
    let existing = merge_of(&target, &into, &old).await?;
    if existing.is_none() {
        check_candidate(dir, data, &keys, &into).await?;
    }
    let prepared = prepare(&root, data, &keys, &target, &into).await?;
    let plan = prepared.plan(&into);
    let me = target.db().member();
    let mut changes = Changes { left: stop };
    let merge = match existing {
        Some((merge, _)) => merge,
        None => start(&target, &into, &prepared, &plan, me).await?,
    };
    changes.count()?;
    let state = target
        .get(&into, MERGE, merge)
        .await?
        .and_then(|m| text(&m, "state"));
    if state.as_deref() != Some("complete") {
        let mut map = records(&target, &into, merge).await?;
        map.extend(prepared.known.iter().map(|(old, new)| (*old, *new)));
        let rewrite = Rewrite {
            old: prepared.copy.member.to_string(),
            new: me.to_string(),
        };
        for source in prepared.sources.iter().filter(|s| prepared.copies(s)) {
            if map.contains_key(&source.object.id()) {
                continue;
            }
            let id = copy_one(&target, &into, merge, source, &map, &rewrite).await?;
            map.insert(source.object.id(), id);
            changes.count()?;
        }
        set_state(&target, &into, merge, "linking", false).await?;
        changes.count()?;
        for source in prepared.sources.iter().filter(|s| prepared.copies(s)) {
            if write_once(source.collection) {
                continue;
            }
            if link(&target, &into, source, &map).await? {
                changes.count()?;
            }
        }
        set_state(&target, &into, merge, "complete", true).await?;
    }
    drop(target);
    if Config::read(&root)?.repository == old && old != into.0.to_string() {
        Config::write_repository(&root, &old, &into.0.to_string())?;
    }
    let name = root
        .path()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Merged { plan, name })
}

/// How many changes a merge may still write before a test stops it.
struct Changes {
    left: Option<usize>,
}

impl Changes {
    fn count(&mut self) -> Result<(), MergeError> {
        match &mut self.left {
            Some(0) => Err(MergeError::Stopped),
            Some(n) => {
                *n -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// The newest merge of the copy `old` in `into`, with its state.
async fn merge_of(
    target: &Opened,
    into: &SpaceId,
    old: &str,
) -> Result<Option<(ObjectId, Option<String>)>, MergeError> {
    let merges = target
        .find(into, MERGE, "byFrom", vec![Value::from(old)])
        .await?;
    Ok(merges
        .iter()
        .rfind(|m| !m.deleted())
        .map(|m| (m.id(), text(m, "state"))))
}

/// The first change of a merge: the `spaceMerge` in `copying`, and the device's tag in the space
/// set to the copy's when no current member holds it.
async fn start(
    target: &Opened,
    into: &SpaceId,
    prepared: &Prepared,
    plan: &Plan,
    me: MemberId,
) -> Result<ObjectId, MergeError> {
    let Some((_, Some(space))) = target.spaces().iter().find(|(id, _)| id == into) else {
        return Err(MergeError::NotMergeable(format!(
            "this device holds none of the space {into} yet: sync it first"
        )));
    };
    let copy_tag = record(
        &prepared.copy.db,
        &prepared.copy.space,
        prepared.copy.member,
    )
    .await?
    .and_then(|r| text(&r, "tag"));
    let mine = record(target.db(), space, me).await?.map(|r| r.id());
    let current: BTreeSet<String> = space
        .members()
        .list()
        .await?
        .into_iter()
        .filter(|m| !m.is_self)
        .map(|m| m.id.to_string())
        .collect();
    let held = all(target.db(), space, MEMBERS, "byTag", Vec::new()).await?;
    let adopt = copy_tag.filter(|tag| {
        !held.iter().any(|r| {
            text(r, "tag").as_deref() == Some(tag.as_str())
                && text(r, "member").is_some_and(|m| current.contains(&m))
        })
    });
    let now = time::now();
    let objects = i64::try_from(plan.objects).unwrap_or(i64::MAX);
    let mut merge = None;
    target
        .write_as_merge(into, |w| {
            merge = Some(w.create(
                MERGE,
                [
                    ("from", Value::from(plan.old.as_str())),
                    ("member", Value::from(me.to_string())),
                    ("startedAt", Value::from(now.as_str())),
                    ("state", Value::from("copying")),
                    ("objects", Value::from(objects)),
                ],
            )?);
            if let (Some(tag), Some(mine)) = (&adopt, mine) {
                w.update(MEMBERS, mine, [("tag", Value::from(tag.as_str()))])?;
            }
            Ok(())
        })
        .await?;
    merge.ok_or_else(|| MergeError::Database("the merge was not created".to_owned()))
}

/// The map from the copy's ids to the new ones, from the records of `merge`.
async fn records(
    target: &Opened,
    into: &SpaceId,
    merge: ObjectId,
) -> Result<BTreeMap<ObjectId, ObjectId>, MergeError> {
    let found = target
        .find(into, RECORDS, "bySource", vec![Value::from(merge)])
        .await?;
    Ok(found
        .iter()
        .filter_map(|r| {
            let source = text(r, "source")?.parse().ok()?;
            let target = text(r, "target")?.parse().ok()?;
            Some((source, target))
        })
        .collect())
}

/// Sets the merge's `state`, and its `endedAt` when `ended`.
async fn set_state(
    target: &Opened,
    into: &SpaceId,
    merge: ObjectId,
    state: &str,
    ended: bool,
) -> Result<(), MergeError> {
    let now = time::now();
    target
        .write_as_merge(into, |w| {
            let mut values = vec![("state", Value::from(state))];
            if ended {
                values.push(("endedAt", Value::from(now.as_str())));
            }
            w.update(MERGE, merge, values)
        })
        .await?;
    Ok(())
}

/// The member ids a copied object's authors are rewritten from and to.
struct Rewrite {
    old: String,
    new: String,
}

impl Rewrite {
    fn text(&self, field: &str, value: &str) -> String {
        match field {
            "createdBy" | "updatedBy" | "author" if value == self.old => self.new.clone(),
            "assignee" if value.strip_prefix("member:") == Some(self.old.as_str()) => {
                format!("member:{}", self.new)
            }
            _ => value.to_owned(),
        }
    }
}

/// Whether `collection` is write-once, so its object takes its links at its create.
fn write_once(collection: &str) -> bool {
    crate::write_once::WRITE_ONCE
        .iter()
        .any(|table| table.contains(&collection))
}

/// One change: `source` created in `into` with every field but its links, which a write-once
/// object takes here when their targets are already copied, and its record.
async fn copy_one(
    target: &Opened,
    into: &SpaceId,
    merge: ObjectId,
    source: &Source,
    map: &BTreeMap<ObjectId, ObjectId>,
    rewrite: &Rewrite,
) -> Result<ObjectId, MergeError> {
    let mut values: Vec<(String, Value)> = Vec::new();
    for (field, kind) in fields(source.collection) {
        let object = &source.object;
        let value = match kind.as_str() {
            "ncdb/string" | "ncdb/choice" => object
                .get::<&str>(&field)?
                .map(|v| Value::from(rewrite.text(&field, v))),
            "ncdb/int" => object.get::<i64>(&field)?.map(Value::from),
            "ncdb/set" => object
                .get::<&[Value]>(&field)?
                .filter(|l| !l.is_empty())
                .map(|l| Value::add(l.to_vec())),
            "ncdb/ref" => object.get::<Reference>(&field)?.map(Value::from),
            "ncdb/link" if write_once(source.collection) => object
                .get::<ObjectId>(&field)?
                .and_then(|id| map.get(&id).copied())
                .map(Value::from),
            "ncdb/links" if write_once(source.collection) => mapped(object, &field, map)?
                .filter(|l| !l.is_empty())
                .map(Value::add),
            _ => None,
        };
        if let Some(value) = value {
            values.push((field, value));
        }
    }
    let mut created = None;
    let old_id = source.object.id().to_string();
    target
        .write_as_merge(into, |w| {
            let id = w.create(
                source.collection,
                values.iter().map(|(f, v)| (f.as_str(), v.clone())),
            )?;
            w.create(
                RECORDS,
                [
                    ("merge", Value::from(merge)),
                    ("collection", Value::from(source.collection)),
                    ("source", Value::from(old_id.as_str())),
                    ("target", Value::from(id.to_string())),
                ],
            )?;
            created = Some(id);
            Ok(())
        })
        .await?;
    created.ok_or_else(|| MergeError::Database("the copy was not created".to_owned()))
}

/// The elements of the links field `field` of `object` mapped to the new ids; one whose target was
/// not copied is left out.
fn mapped(
    object: &Object,
    field: &str,
    map: &BTreeMap<ObjectId, ObjectId>,
) -> Result<Option<Vec<ObjectId>>, nocentraldb::Error> {
    Ok(object.get::<&[Value]>(field)?.map(|list| {
        list.iter()
            .filter_map(|v| ObjectId::try_from(v).ok())
            .filter_map(|id| map.get(&id).copied())
            .collect()
    }))
}

/// One change, when `source` has links: writes them on its copy through `map`. A set of links
/// merges add-wins and a single link is set to the same value, so this runs again safely. `false`
/// when there was nothing to write.
async fn link(
    target: &Opened,
    into: &SpaceId,
    source: &Source,
    map: &BTreeMap<ObjectId, ObjectId>,
) -> Result<bool, MergeError> {
    let Some(&new) = map.get(&source.object.id()) else {
        return Ok(false);
    };
    let mut values: Vec<(String, Value)> = Vec::new();
    for (field, kind) in fields(source.collection) {
        let value = match kind.as_str() {
            "ncdb/link" => source
                .object
                .get::<ObjectId>(&field)?
                .and_then(|id| map.get(&id).copied())
                .map(Value::from),
            "ncdb/links" => mapped(&source.object, &field, map)?
                .filter(|l| !l.is_empty())
                .map(Value::add),
            _ => None,
        };
        if let Some(value) = value {
            values.push((field, value));
        }
    }
    if values.is_empty() {
        return Ok(false);
    }
    target
        .write(into, |w| {
            w.update(
                source.collection,
                new,
                values.iter().map(|(f, v)| (f.as_str(), v.clone())),
            )
        })
        .await?;
    Ok(true)
}

/// The fields of `collection` with their types, from the model's lock.
fn fields(collection: &str) -> Vec<(String, String)> {
    let lock: serde_json::Value = serde_json::from_str(model::LOCK).unwrap_or_default();
    lock["collections"][collection]["fields"]
        .as_object()
        .map(|fields| {
            fields
                .iter()
                .filter_map(|(name, field)| {
                    Some((name.clone(), field["type"].as_str()?.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The text field `name` of `object`, when it is set.
fn text(object: &Object, name: &str) -> Option<String> {
    object.get::<&str>(name).ok().flatten().map(str::to_owned)
}

/// The space a merge of the copy `nexus-flow.toml` names went into and did not complete, for the
/// repository at or above `dir`: the device's database as it is now does not hold the space the
/// file names, and one of its spaces holds a merge from it. `None` when there is none.
pub async fn unfinished(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Option<String>, MergeError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let Ok(root) = RepoRoot::find(dir) else {
        return Ok(None);
    };
    let named = Config::read(&root)?.repository;
    if left_behind(data).is_none() || !data.device().exists() {
        return Ok(None);
    }
    let db = open_db(data, keys, None).await?;
    Ok(stopped_into(&db, &named).await?)
}

/// The space of `db` that holds a merge of the copy `named`, when `db` does not hold `named`
/// itself: where a merge that did not complete went. `None` when there is none.
pub(crate) async fn stopped_into(
    db: &Db,
    named: &str,
) -> Result<Option<String>, nocentraldb::Error> {
    let mut ids = Vec::new();
    for info in db.spaces().list().await? {
        if info.id.to_string() == named {
            return Ok(None);
        }
        if !info.joining {
            ids.push(info.id);
        }
    }
    for id in ids {
        let Ok(space) = db.spaces().get(id).await else {
            continue;
        };
        if !is_repository(db, &space).await? {
            continue;
        }
        let merges = all(db, &space, MERGE, "byFrom", vec![Value::from(named)]).await?;
        if !merges.is_empty() {
            return Ok(Some(id.to_string()));
        }
    }
    Ok(None)
}

/// Whether the copy `nexus-flow.toml` names at or above `dir` waits to be merged: the device
/// paired beside the database that holds it, and the database it is in now does not hold it
/// (RFC 0012, "The order of the setup"). The next `nxs sync` asks again, or carries on a merge
/// that stopped. Both databases are opened off the network.
pub async fn waiting(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<bool, MergeError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let Ok(root) = RepoRoot::find(dir) else {
        return Ok(false);
    };
    let named = Config::read(&root)?.repository;
    let Some(old) = left_behind(data) else {
        return Ok(false);
    };
    if !data.device().exists() || !old.exists() {
        return Ok(false);
    }
    let db = open_db(data, keys.clone(), None).await?;
    if db
        .spaces()
        .list()
        .await?
        .iter()
        .any(|info| info.id.to_string() == named)
    {
        return Ok(false);
    }
    drop(db);
    let copy = open_device_at(keys, &old).await?;
    let held = copy
        .spaces()
        .list()
        .await?
        .iter()
        .any(|info| info.id.to_string() == named);
    Ok(held)
}
