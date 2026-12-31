//! The coordination space as a board command reads it: its id, the held space, its repository
//! records, the member the database runs as with its kind, and the people its thread names.
//!
//! **No role session.** A role session is not a member of the coordination space: it reads the
//! board through copies its pm writes (RFC 0014, "How a role session reads the board"), which the
//! board's first step does not build, and writes nothing. [`Board::of`] refuses one with
//! `board_read_only` before anything is read.

use std::collections::HashMap;

use nocentraldb::{MemberId, ObjectId, Space};

use super::{BoardError, Person};
use crate::id::SpaceId;
use crate::members::{self, record, MemberKind};
use crate::opened::Opened;
use crate::requests::repositories::{self, Record};
use crate::requests::side::refuse_role_session;
use crate::requests::{CoordinationError, Repository, RequestError};

/// The open coordination space, held, with its records and members.
pub(super) struct Board<'a> {
    pub(super) id: SpaceId,
    pub(super) space: &'a Space,
    pub(super) records: Vec<Record>,
    /// Every member of the space with its kind, by its member id as text.
    members: HashMap<String, (MemberId, MemberKind, bool)>,
}

impl Board<'_> {
    /// The open coordination space, which must be held.
    pub(super) async fn of(opened: &Opened) -> Result<Board<'_>, BoardError> {
        match refuse_role_session(opened).await {
            Err(RequestError::RoleSession { .. }) => return Err(BoardError::ReadOnly),
            other => other?,
        }
        let id = repositories::coordination(opened)?;
        let space = opened
            .spaces()
            .iter()
            .find(|(open, _)| *open == id)
            .and_then(|(_, space)| space.as_ref())
            .ok_or(CoordinationError::NotHeld { space: id })?;
        let records = repositories::all(opened, &id).await?;
        let members = space
            .members()
            .list()
            .await?
            .into_iter()
            .map(|m| (m.id.to_string(), (m.id, members::kind(m.kind), m.is_self)))
            .collect();
        Ok(Board {
            id,
            space,
            records,
            members,
        })
    }

    /// The member the database runs as, and its kind.
    pub(super) fn me(&self) -> Result<(String, MemberKind), BoardError> {
        self.members
            .iter()
            .find(|(_, (_, _, is_self))| *is_self)
            .map(|(id, (_, kind, _))| (id.clone(), *kind))
            .ok_or_else(|| BoardError::Database {
                message: "this database's member is not a member of the coordination space"
                    .to_owned(),
            })
    }

    /// The object ids of the records of the repository whose space is `space`.
    pub(super) fn records_of(&self, space: &str) -> Vec<ObjectId> {
        self.records
            .iter()
            .filter(|r| r.repository.space == space)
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
                ticket_link: None,
            })
    }

    /// The member `id` as its tag and role in the coordination space name it.
    pub(super) async fn person(&self, opened: &Opened, id: &str) -> Person {
        let mut person = Person {
            kind: "member".to_owned(),
            name: None,
            role: None,
            member_kind: None,
        };
        if let Some((member, kind, _)) = self.members.get(id) {
            person.member_kind = Some(*kind);
            if let Ok(Some(record)) = record::read(opened.db(), self.space, *member).await {
                person.name = record.tag;
                person.role = record.role;
            }
        }
        person
    }
}
