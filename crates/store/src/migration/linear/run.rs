//! An import's own member (NXS-427), as the move's migration member (RFC 0008, "The migration
//! member", "The run's own relay"): the import writes as a member of its own, with role
//! `migration` and the tag the owner chose, which syncs with the device through a relay on
//! loopback in this process. [`begin`] adds it; [`ImportRun::end`] waits until the device holds
//! every imported ticket as the member wrote it, then removes the member, so its tag is free and
//! the next holder continues its numbering.

use std::collections::BTreeSet;
use std::fmt;
use std::thread;
use std::time::{Duration, Instant};

use ncdb_relay_server::local::TestRelay;

use crate::data_dir::DataDir;
use crate::device::RelayUrl;
use crate::migration::linear::{held, HeldTicket, LinearError};
use crate::migration::member::{self, MigrationMember};
use crate::migration::run::{settle, through_relay, RunError, WAIT};
use crate::open::DeviceKeys;
use crate::opened::Opened;
use crate::sync;

/// Why an import's member could not be added, could not write, or could not be removed.
#[derive(Debug)]
pub enum ImportRunError {
    Run(RunError),
    Linear(LinearError),
}

impl fmt::Display for ImportRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportRunError::Run(e) => e.fmt(f),
            ImportRunError::Linear(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ImportRunError {}

impl From<RunError> for ImportRunError {
    fn from(e: RunError) -> Self {
        ImportRunError::Run(e)
    }
}

impl From<LinearError> for ImportRunError {
    fn from(e: LinearError) -> Self {
        ImportRunError::Linear(e)
    }
}

impl From<member::MigrationMemberError> for ImportRunError {
    fn from(e: member::MigrationMemberError) -> Self {
        ImportRunError::Run(RunError::Member(e))
    }
}

/// An import under way: the device and the import member, both syncing through the import's
/// relay.
pub struct ImportRun {
    writer: Opened,
    device: Opened,
    member: MigrationMember,
    /// Dropped last, once neither database is open on it.
    relay: TestRelay,
}

impl ImportRun {
    /// The import member's database, open on the repository space: what the import writes
    /// through.
    pub fn writer(&self) -> &Opened {
        &self.writer
    }

    /// The import member.
    pub fn member(&self) -> &MigrationMember {
        &self.member
    }

    /// Ends the import: waits until the relay confirmed every change the member wrote and the
    /// device holds the tickets of `identifiers` as the member holds them, then removes the
    /// member and stops the relay. A device that does not hold them in time fails the import and
    /// keeps the member and its database, and the next import of the same source discards it.
    pub async fn end(self, identifiers: &[String]) -> Result<(), ImportRunError> {
        self.end_within(identifiers, WAIT).await
    }

    /// [`ImportRun::end`], waiting at most `wait` for the device to receive.
    async fn end_within(
        self,
        identifiers: &[String],
        wait: Duration,
    ) -> Result<(), ImportRunError> {
        let ImportRun {
            mut writer,
            mut device,
            member,
            relay,
        } = self;
        settle(&mut writer).await?;
        let written = held(&writer, identifiers, &[], &member.tag).await?.tickets;
        drop(writer);
        let received = receive(&mut device, identifiers, &member.tag, &written, wait).await;
        // A device that did not receive keeps the member: its database holds the only copy of
        // what it wrote, which the next import of the source discards and writes again (NXS-478).
        let removed = match received {
            Ok(()) => member::remove(&device, &member).await,
            Err(e) => {
                drop(device);
                drop(relay);
                return Err(e);
            }
        };
        drop(device);
        drop(relay);
        Ok(removed?)
    }
}

/// Waits, at most `wait`, until the device has folded what the relay holds and holds `written`.
async fn receive(
    device: &mut Opened,
    identifiers: &[String],
    tag: &str,
    written: &std::collections::BTreeMap<String, HeldTicket>,
    wait: Duration,
) -> Result<(), ImportRunError> {
    let deadline = Instant::now() + wait;
    loop {
        let behind = sync::behind(device).await.map_err(RunError::from)?;
        let holds = held(device, identifiers, &[], tag).await?.tickets == *written;
        match behind {
            None if holds => return Ok(()),
            Some(behind) if Instant::now() >= deadline => {
                return Err(RunError::TimedOut(Some(behind)).into())
            }
            _ if Instant::now() >= deadline => return Err(RunError::TimedOut(None).into()),
            _ => thread::sleep(sync::POLL),
        }
    }
}

/// Begins an import named `name` for the repository at or above `dir`, as the device whose
/// database is in `data`, through a member with the tag `tag`. `source` names what is imported,
/// such as `linear:NXS`: a member an earlier import of it left behind, killed before it ended, is
/// discarded first.
pub async fn begin(
    dir: &std::path::Path,
    data: &DataDir,
    keys: DeviceKeys,
    name: &str,
    source: &str,
    tag: &str,
) -> Result<ImportRun, ImportRunError> {
    let (relay, url, mut device) = through_relay(dir, data, keys).await?;
    member::discard_orphans(&device, source, &BTreeSet::new()).await?;
    let member = member::create_tagged(&device, name, source, Some(tag)).await?;
    match writer(&mut device, &member, &url).await {
        Ok(writer) => Ok(ImportRun {
            writer,
            device,
            member,
            relay,
        }),
        Err(e) => {
            let _ = member::remove(&device, &member).await;
            Err(e)
        }
    }
}

/// Syncs the device's copy of the space to the relay, and opens the member on it once it holds
/// the space.
async fn writer(
    device: &mut Opened,
    member: &MigrationMember,
    url: &RelayUrl,
) -> Result<Opened, ImportRunError> {
    settle(device).await?;
    let mut writer = member::open(device, member, url).await?;
    settle(&mut writer).await?;
    Ok(writer)
}

#[cfg(test)]
mod tests;
