//! The side a caller acts for (RFC 0009, "Addressed to a repository"): the coordination space,
//! held, its repository records, and the records of the repository acted for, whose `space` is
//! that repository's.

use nocentraldb::{MemberId, ObjectId, Space};

use super::repositories::{self, Record};
use super::{CoordinationError, Repository, RequestError};
use crate::config::Config;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::repo_root::RepoRoot;
use crate::space_kind::SpaceKind;

/// The coordination space as a request command reads it: its id, the held space and every
/// repository record, in name order.
pub(super) struct Group<'a> {
    pub(super) id: SpaceId,
    pub(super) space: &'a Space,
    pub(super) records: Vec<Record>,
}

impl Group<'_> {
    /// The open coordination space, which must be held, with its records.
    pub(super) async fn of(opened: &Opened) -> Result<Group<'_>, RequestError> {
        let id = repositories::coordination(opened)?;
        let space = opened
            .spaces()
            .iter()
            .find(|(open, _)| *open == id)
            .and_then(|(_, space)| space.as_ref())
            .ok_or(CoordinationError::NotHeld { space: id })?;
        let records = repositories::all(opened, &id).await?;
        Ok(Group { id, space, records })
    }

    /// The object ids of the records of the repository `own`, found by its space.
    pub(super) fn own(&self, own: &Repository) -> Vec<ObjectId> {
        self.records
            .iter()
            .filter(|r| r.repository.space == own.space)
            .map(|r| r.id)
            .collect()
    }

    /// The repository of the record `id`; an empty one when the copy holds no such record.
    pub(super) fn repository(&self, id: Option<ObjectId>) -> Repository {
        self.records
            .iter()
            .find(|r| Some(r.id) == id)
            .map(|r| r.repository.clone())
            .unwrap_or(Repository {
                name: String::new(),
                space: String::new(),
                left: false,
            })
    }

    /// The member the database runs as in the coordination space.
    pub(super) async fn me(&self) -> Result<MemberId, RequestError> {
        self.space
            .members()
            .list()
            .await?
            .into_iter()
            .find(|m| m.is_self)
            .map(|m| m.id)
            .ok_or_else(|| RequestError::Database {
                message: "this database's member is not a member of the coordination space"
                    .to_owned(),
            })
    }
}

/// The record of the checkout's repository, the one `nexus-flow.toml` names, in the open
/// coordination space: what `nxs` acts for.
pub async fn own_repository(opened: &Opened) -> Result<Repository, RequestError> {
    let space = match opened.checkout() {
        Some(checkout) => {
            let root = RepoRoot::find(&checkout.path)
                .map_err(|e| CoordinationError::File(crate::coordination::JoinError::Root(e)))?;
            Config::read(&root)
                .map_err(|e| CoordinationError::File(crate::coordination::JoinError::Config(e)))?
                .repository
        }
        None => opened
            .spaces()
            .iter()
            .find(|(id, _)| opened.kind(id) == Some(SpaceKind::Repository))
            .map(|(id, _)| id.to_string())
            .ok_or(CoordinationError::NoCheckout)?,
    };
    let group = Group::of(opened).await?;
    group
        .records
        .into_iter()
        .find(|r| r.repository.space == space)
        .map(|r| r.repository)
        .ok_or(RequestError::NotInGroup { space })
}
