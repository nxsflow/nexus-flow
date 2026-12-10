//! A run of the move, written through its migration member over the run's own relay (RFC 0008,
//! "The migration member", "The run's own relay"; decided by the owner, NXS-278).
//!
//! [`begin`] starts a relay on loopback inside this process, NoCentralDB's in-process relay from
//! `ncdb-relay-server`, with its store in memory and admitting only the device's account. It opens
//! the device's database on that relay instead of the one the device's settings name, creates the
//! run's migration member (`crate::migration::member`), and waits until the device's copy of the
//! repository space, the member's addition included, is on the relay and the member holds the
//! space. It then writes the run's `migrationRun` as the member, which [`Run::writer`] is open as:
//! every change the replay writes through it is signed by the migration member.
//!
//! [`Run::end`] waits until the relay has confirmed every change the member wrote and the device
//! holds the run's records and the run's state as the member wrote it, removes the member, and
//! stops the relay, which keeps nothing. No change leaves the machine: the device's usual relay is
//! never reached, and the move's changes reach it when the device next syncs. Nothing records a
//! sync in the device's settings.

use std::fmt;
use std::future::Future;
use std::io;
use std::ops::{Deref, DerefMut};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use ncdb_relay_server::local::{Options, TestRelay};

use crate::data_dir::DataDir;
use crate::device::RelayUrl;
use crate::migration::member::{self, MigrationMember, MigrationMemberError};
use crate::migration::replay::{self, ReplayError, RunStart};
use crate::open::{open_db, DeviceKeys, InitError};
use crate::opened::{self, Opened};
use crate::sync::{self, Behind};

/// How long a run waits for the device and the member to sync through its relay. Both are in this
/// process, so a run that waits longer is stuck.
const WAIT: Duration = Duration::from_secs(120);

/// What a run records as it starts (RFC 0008, "The migration run"); the member is the run's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begin {
    /// The run's name, the folder of its migration member under `<data dir>/migration/`.
    pub name: String,
    /// The v1 workspace's identity: its stream id, else its `replica_uuid`.
    pub workspace: String,
    /// The `replica_uuid` and `prefix` of the replica the run reads.
    pub replica: String,
    /// RFC 3339.
    pub started_at: String,
    /// How many ops the run will replay.
    pub ops: i64,
}

/// Why a run could not begin or end.
#[derive(Debug)]
pub enum RunError {
    /// A database could not be opened, or the device belongs to no account.
    Open(InitError),
    /// The run's relay could not start.
    Relay(io::Error),
    /// The migration member could not be created, opened or removed.
    Member(MigrationMemberError),
    /// The run's `migrationRun` could not be written, or its records not read.
    Replay(ReplayError),
    /// The device or the member did not sync through the run's relay in time: what was still
    /// behind, or `None` when the device was not behind but did not hold every record of the run.
    TimedOut(Option<Behind>),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Open(e) => e.fmt(f),
            RunError::Relay(e) => write!(f, "the run's relay on loopback could not start: {e}"),
            RunError::Member(e) => e.fmt(f),
            RunError::Replay(e) => e.fmt(f),
            RunError::TimedOut(Some(behind)) => {
                write!(f, "the run's relay on loopback did not sync in time: {behind}")
            }
            RunError::TimedOut(None) => f.write_str(
                "the device did not receive every record of the run from its relay on loopback in time",
            ),
        }
    }
}

impl std::error::Error for RunError {}

impl From<InitError> for RunError {
    fn from(e: InitError) -> Self {
        RunError::Open(e)
    }
}

impl From<MigrationMemberError> for RunError {
    fn from(e: MigrationMemberError) -> Self {
        RunError::Member(e)
    }
}

impl From<ReplayError> for RunError {
    fn from(e: ReplayError) -> Self {
        RunError::Replay(e)
    }
}

/// A run under way: the device and its migration member, both syncing through the run's relay.
pub struct Run {
    writer: Syncing,
    device: Syncing,
    member: MigrationMember,
    run: String,
    url: RelayUrl,
    /// Dropped last, once neither database is open on it.
    relay: TestRelay,
}

impl Run {
    /// The migration member's database, open on the repository space: what the replay writes
    /// through.
    pub fn writer(&self) -> &Opened {
        &self.writer
    }

    /// The run's migration member.
    pub fn member(&self) -> &MigrationMember {
        &self.member
    }

    /// The object id of the run's `migrationRun`, which its records link.
    pub fn run(&self) -> &str {
        &self.run
    }

    /// The URL of the run's relay: `ws://` and a loopback address.
    pub fn relay(&self) -> &str {
        self.url.as_str()
    }

    /// Ends the run: the device syncs the member's changes back, removes the member and deletes
    /// its folder, and the relay stops.
    pub async fn end(self) -> Result<(), RunError> {
        let Run {
            mut writer,
            mut device,
            member,
            run,
            url: _,
            relay,
        } = self;
        settle(&mut writer).await?;
        let written = written(&writer, &run).await?;
        drop(writer);
        received(&mut device, &run, &written, WAIT).await?;
        let removed = member::remove(&device, &member).await;
        drop(device);
        drop(relay);
        Ok(removed?)
    }
}

/// What the migration member wrote for a run, which the device holds once it holds as much.
#[derive(Debug)]
struct Written {
    /// How many records of the run the member wrote.
    records: usize,
    /// The run's state as the member wrote it last: the change that ends the run is one of its
    /// own, which the device can hear of after the records.
    state: Option<String>,
}

/// What the member, open as `writer`, wrote for the run `run`.
async fn written(writer: &Opened, run: &str) -> Result<Written, RunError> {
    Ok(Written {
        records: replay::records(writer, run).await?.len(),
        state: crate::migration::undo::run(writer, run)
            .await?
            .map(|r| r.state),
    })
}

/// Waits, at most `wait`, until the device has folded what the run's relay holds and holds what
/// the member wrote for the run `run`: its records, and its state.
async fn received(
    device: &mut Opened,
    run: &str,
    written: &Written,
    wait: Duration,
) -> Result<(), RunError> {
    let deadline = Instant::now() + wait;
    loop {
        let behind = sync::behind(device).await?;
        let held = replay::records(device, run).await?.len();
        let state = crate::migration::undo::run(device, run)
            .await?
            .map(|r| r.state);
        match behind {
            None if held == written.records && state == written.state => return Ok(()),
            Some(behind) if Instant::now() >= deadline => {
                return Err(RunError::TimedOut(Some(behind)))
            }
            _ if Instant::now() >= deadline => return Err(RunError::TimedOut(None)),
            _ => thread::sleep(sync::POLL),
        }
    }
}

/// Begins the run `begin` names for the repository at or above `dir`, as the device whose
/// database is in `data`.
pub async fn begin(
    dir: &std::path::Path,
    data: &DataDir,
    keys: DeviceKeys,
    begin: Begin,
) -> Result<Run, RunError> {
    let (relay, url, device) = through_relay(dir, data, keys).await?;
    let member = member::create(&device, &begin.name, &begin.workspace).await?;
    let start = RunStart {
        workspace: begin.workspace,
        replica: begin.replica,
        member: member.member.clone(),
        started_at: begin.started_at,
        ops: begin.ops,
    };
    started(relay, url, device, member, Started::New(start)).await
}

/// What a run carried on after it stopped records (RFC 0008, "A second run, and a run that
/// stopped").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryOn {
    /// The name of the new migration member's folder under `<data dir>/migration/`.
    pub name: String,
    /// The object id of the run's `migrationRun`.
    pub run: String,
    /// The migration member the run wrote through before it stopped.
    pub stopped: String,
    /// The v1 workspace's identity, as the run records it, which the new member's folder names.
    pub workspace: String,
}

/// Carries on the run `carry` names, which stopped, for the repository at or above `dir`, as the
/// device whose database is in `data`. The migration member of the stopped run went with its
/// process: the device discards it, with the changes it wrote that never reached the device, and
/// adds a new one with its tag, so the keys the run mints continue its numbering. The run then
/// names the new member.
pub async fn carry_on(
    dir: &std::path::Path,
    data: &DataDir,
    keys: DeviceKeys,
    carry: CarryOn,
) -> Result<Run, RunError> {
    let (relay, url, device) = through_relay(dir, data, keys).await?;
    let tag = member::discard(&device, &carry.stopped).await?;
    let member =
        member::create_tagged(&device, &carry.name, &carry.workspace, tag.as_deref()).await?;
    started(relay, url, device, member, Started::Carried(carry.run)).await
}

/// A run's relay on loopback, admitting only the device's account, and the device's database
/// open on it.
async fn through_relay(
    dir: &std::path::Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<(TestRelay, RelayUrl, Opened), RunError> {
    let identity = {
        let db = open_db(data, keys.clone(), None).await?;
        db.account().identity().ok_or_else(|| InitError::Database {
            message: "the device belongs to no account".to_owned(),
        })?
    };
    let relay =
        TestRelay::start(Options::new().allow_identity(&identity)).map_err(RunError::Relay)?;
    let url: RelayUrl = relay
        .url()
        .parse()
        .map_err(|e| RunError::Relay(io::Error::other(e)))?;
    let device = opened::repository_through(dir, data, keys, url.clone()).await?;
    Ok((relay, url, device))
}

/// Whether the run is new, or one carried on, by its object id.
enum Started {
    New(RunStart),
    Carried(String),
}

/// Syncs the device's copy of the space to the run's relay, opens the member on it once it holds
/// the space, writes the run, or its new member, as the member, and waits until the device holds
/// that change. A failure removes the member.
async fn started(
    relay: TestRelay,
    url: RelayUrl,
    mut device: Opened,
    member: MigrationMember,
    run: Started,
) -> Result<Run, RunError> {
    match writer(&mut device, &member, &url, run).await {
        Ok((writer, run)) => Ok(Run {
            writer: Syncing(writer),
            device: Syncing(device),
            member,
            run,
            url,
            relay,
        }),
        Err(e) => {
            let _ = member::remove(&device, &member).await;
            Err(e)
        }
    }
}

async fn writer(
    device: &mut Opened,
    member: &MigrationMember,
    url: &RelayUrl,
    run: Started,
) -> Result<(Opened, String), RunError> {
    settle(device).await?;
    let mut writer = member::open(device, member, url).await?;
    settle(&mut writer).await?;
    let run = match run {
        Started::New(start) => replay::start_run(&writer, start).await?,
        Started::Carried(run) => {
            replay::set_member(&writer, &run, &member.member).await?;
            run
        }
    };
    settle(&mut writer).await?;
    hold(device, &run, &member.member).await?;
    Ok((writer, run))
}

/// Waits until the device holds the run `run` with `member` as its member, as the member wrote it
/// (NXS-389): the device's database is on disk, so a run that stops at any point after this
/// returns, a process killed included, is one the next run finds and carries on.
async fn hold(device: &mut Opened, run: &str, member: &str) -> Result<(), RunError> {
    let deadline = Instant::now() + WAIT;
    loop {
        let behind = sync::behind(device).await?;
        let held = crate::migration::undo::run(device, run).await?;
        match behind {
            None if held.is_some_and(|r| r.member == member) => return Ok(()),
            Some(behind) if Instant::now() >= deadline => {
                return Err(RunError::TimedOut(Some(behind)))
            }
            _ if Instant::now() >= deadline => return Err(RunError::TimedOut(None)),
            _ => thread::sleep(sync::POLL),
        }
    }
}

/// Waits until `opened` holds its spaces, has folded what the run's relay holds and the relay has
/// confirmed its changes.
async fn settle(opened: &mut Opened) -> Result<(), RunError> {
    let deadline = Instant::now() + WAIT;
    loop {
        match sync::behind(opened).await? {
            None => return Ok(()),
            Some(behind) if Instant::now() >= deadline => {
                return Err(RunError::TimedOut(Some(behind)))
            }
            Some(_) => thread::sleep(sync::POLL),
        }
    }
}

/// A database of a run, which pauses its sync when it is dropped.
///
/// Stop-gap until NoCentralDB closes a database before `drop` returns (NXS-390, NOC-889). The
/// SDK's sync thread holds the database for a moment after the last handle is dropped, and may
/// still write what the run's relay sent it. The device's database is opened again in this
/// process right after a run, and a write there that meets such a late write fails with "database
/// is locked". A paused database records nothing more (`SyncReport::pause`), so the drop leaves no
/// write behind. Remove it with NXS-390.
struct Syncing(Opened);

impl Deref for Syncing {
    type Target = Opened;

    fn deref(&self) -> &Opened {
        &self.0
    }
}

impl DerefMut for Syncing {
    fn deref_mut(&mut self) -> &mut Opened {
        &mut self.0
    }
}

impl Drop for Syncing {
    fn drop(&mut self) {
        pause(&self.0);
    }
}

/// Pauses `opened`'s sync: from its return on, the SDK records nothing more that a relay sends.
/// The pause takes the database's lock and awaits nothing else, so it is done in one poll.
fn pause(opened: &Opened) {
    let sync = opened.db().sync();
    let paused = pin!(sync.pause()).poll(&mut Context::from_waker(Waker::noop()));
    debug_assert!(matches!(paused, Poll::Ready(())), "a pause awaits nothing");
}

#[cfg(test)]
mod tests;
