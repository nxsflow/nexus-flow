//! Which kind of space each collection belongs in (RFC 0001, "The model", **One model, both kinds
//! of space.**). nexus-flow's one model declares every collection of every module, so NoCentralDB
//! would let any of them be written into any space; the store refuses a write of a collection
//! into a space of a kind the table does not name for it. The module RFCs say which kind each
//! collection belongs in: tickets, decisions, status notes, the move's runs and records and GENESIS in
//! the repository space (RFC 0002, RFC 0003, RFC 0007, RFC 0008, RFC 0004), goals in the repository
//! space and the coordination space (RFC 0005, RFC 0013 "Goals"), a goal's contributors, requests, the board and the
//! default coordination's record in the coordination space (RFC 0005, RFC 0009, RFC 0014), and
//! in an ad-hoc space only copies of requests and `spaceMember` records (RFC 0009, "Members and
//! roles"). `spaceMember`, the frame's own, goes into each space nexus-flow uses, the ad-hoc space
//! pm writes a session's record into too (decided by the owner, NXS-225). `spaceKind`, the marker
//! that names a space's kind, goes into every kind of space, and `spaceOrigin`, the repository's
//! origin, into the repository space only (RFC 0012). The factory space holds the rules
//! (RFC 0013, "The factory space"): `factoryText`, `factoryRole` and `factoryChange` go into it
//! alone, refused elsewhere with `not_a_factory_space`, and GENESIS goes into it beside the copy in
//! the repository space, which stays until the switch retires it. `factoryProposal` and
//! `spaceFactory` go into the repository and coordination spaces, `spaceCoordination` into the
//! repository space, and `factoryCopy` into the ad-hoc space, refused elsewhere with
//! `not_a_factory_space` as well. A factory space refuses every other
//! module's collection with the code of the kind it needs.
//!
//! The store knows a space's kind from its marker (`crate::space_marker`), or, for a space
//! without one, from `nexus-flow.toml`. A space whose kind it does not know, such as an unmarked
//! one opened by id without a checkout that names it, takes no write. A refusal carries one code per kind the write needs
//! ([`WrongSpace::code`]).

use std::fmt;

use crate::model::Module;

/// The kinds of space nexus-flow writes into. A crate outside the store matches it with a
/// wildcard arm: a new kind is no breaking change of the facade, which re-exports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpaceKind {
    /// A repository's own space, which `nexus-flow.toml` names as `[space] repository`.
    Repository,
    /// A group's coordination space, which `nexus-flow.toml` names as `[space] coordination`.
    Coordination,
    /// The ad-hoc space pm gives a role session, with copies of requests and the session's
    /// `spaceMember` record (RFC 0009, "Members and roles").
    AdHoc,
    /// The factory space a repository or coordination space owns, which holds its rules and their
    /// history (RFC 0013, "The factory space").
    Factory,
}

impl SpaceKind {
    /// Every kind of space.
    pub const ALL: [SpaceKind; 4] = [
        SpaceKind::Repository,
        SpaceKind::Coordination,
        SpaceKind::AdHoc,
        SpaceKind::Factory,
    ];

    /// The kind's name, as messages and the `spaceKind` marker write it.
    pub fn name(self) -> &'static str {
        match self {
            SpaceKind::Repository => "repository",
            SpaceKind::Coordination => "coordination",
            SpaceKind::AdHoc => "ad-hoc",
            SpaceKind::Factory => "factory",
        }
    }
}

/// Every collection of the model, with the kinds of space it may be written into.
pub const KINDS: &[(&str, &[SpaceKind])] = &[
    ("spaceMember", &SpaceKind::ALL),
    ("spaceKind", &SpaceKind::ALL),
    ("spaceOrigin", &[SpaceKind::Repository]),
    (
        "spaceFactory",
        &[SpaceKind::Repository, SpaceKind::Coordination],
    ),
    ("spaceCoordination", &[SpaceKind::Repository]),
    ("spaceMerge", &[SpaceKind::Repository]),
    ("spaceMergeRecord", &[SpaceKind::Repository]),
    ("ticketsTicket", &[SpaceKind::Repository]),
    ("ticketsNote", &[SpaceKind::Repository]),
    ("ticketsWork", &[SpaceKind::Repository]),
    ("ticketsReference", &[SpaceKind::Repository]),
    ("decisionsDecision", &[SpaceKind::Repository]),
    ("decisionsTopic", &[SpaceKind::Repository]),
    ("decisionsSubject", &[SpaceKind::Repository]),
    ("decisionsSupersession", &[SpaceKind::Repository]),
    (
        "goalsGoal",
        &[SpaceKind::Repository, SpaceKind::Coordination],
    ),
    ("goalsContributor", &[SpaceKind::Coordination]),
    ("requestsRepository", &[SpaceKind::Coordination]),
    (
        "requestsRequest",
        &[SpaceKind::Coordination, SpaceKind::AdHoc],
    ),
    ("requestsComment", &[SpaceKind::Coordination]),
    ("migrationRun", &[SpaceKind::Repository]),
    ("migrationRecord", &[SpaceKind::Repository]),
    ("statusNote", &[SpaceKind::Repository]),
    ("statusItem", &[SpaceKind::Repository]),
    ("statusGoal", &[SpaceKind::Repository]),
    ("genesisText", &[SpaceKind::Repository, SpaceKind::Factory]),
    ("factoryText", &[SpaceKind::Factory]),
    ("factoryRole", &[SpaceKind::Factory]),
    (
        "factoryProposal",
        &[SpaceKind::Repository, SpaceKind::Coordination],
    ),
    ("factoryChange", &[SpaceKind::Factory]),
    ("factoryCopy", &[SpaceKind::AdHoc]),
    ("boardEntry", &[SpaceKind::Coordination]),
    ("boardReply", &[SpaceKind::Coordination]),
    ("coordinationDefault", &[SpaceKind::Coordination]),
];

/// Why a write was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrongSpace {
    /// The collection the write was for.
    pub collection: String,
    /// The kind of the space written into; `None` when the store does not know it.
    pub space: Option<SpaceKind>,
    /// The kinds the collection belongs in; empty for a collection the table does not name.
    pub belongs_in: Vec<SpaceKind>,
}

impl WrongSpace {
    /// The error code of this refusal, one per kind the write needs (RFC 0001, decided by the
    /// owner, NXS-225): `not_a_ticket_space` for a ticket collection (RFC 0002),
    /// `not_a_repository_space` for every other collection of the repository space (RFC 0007),
    /// `not_a_coordination_space` for a collection of the coordination space,
    /// `not_a_factory_space` for a collection of the factory space alone and for `factoryCopy`,
    /// the factory's copy in an ad-hoc space (RFC 0013), and
    /// `space_kind_unknown` for a space whose kind the store cannot read. `None` for a collection
    /// the table does not name, which is no wrong-kind refusal.
    pub fn code(&self) -> Option<&'static str> {
        if self.belongs_in.is_empty() {
            return None;
        }
        if self.space.is_none() {
            return Some("space_kind_unknown");
        }
        if self.belongs_in.contains(&SpaceKind::Repository) {
            if module_of(&self.collection) == Some(Module::Tickets) {
                return Some("not_a_ticket_space");
            }
            return Some("not_a_repository_space");
        }
        // The factory's own collections, the copies a role session reads included, are refused
        // elsewhere with one code (RFC 0013, "The factory space").
        if self.belongs_in == [SpaceKind::Factory]
            || module_of(&self.collection) == Some(Module::Factory)
        {
            return Some("not_a_factory_space");
        }
        Some("not_a_coordination_space")
    }
}

fn module_of(collection: &str) -> Option<Module> {
    Module::ALL
        .into_iter()
        .find(|&module| crate::model::is_collection_name(collection, module))
}

impl fmt::Display for WrongSpace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let collection = &self.collection;
        if self.belongs_in.is_empty() {
            return write!(
                f,
                "{collection} is not a collection of nexus-flow's model, so it is written into no space"
            );
        }
        let kinds: Vec<String> = self
            .belongs_in
            .iter()
            .map(|kind| format!("a {} space", kind.name()))
            .collect();
        let kinds = kinds.join(" or ");
        match self.space {
            Some(space) => write!(
                f,
                "{collection} belongs in {kinds}, not in a {} space",
                space.name()
            ),
            None => write!(
                f,
                "{collection} belongs in {kinds}, and the kind of this space is not known: it holds no spaceKind marker that names one, and no nexus-flow.toml read names it"
            ),
        }
    }
}

impl std::error::Error for WrongSpace {}

/// Whether `collection` may be written into a space of kind `space`, by [`KINDS`].
pub fn check(collection: &str, space: Option<SpaceKind>) -> Result<(), WrongSpace> {
    check_in(KINDS, collection, space)
}

/// Whether `collection` may be written into a space of kind `space`, by `table`.
pub fn check_in(
    table: &[(&str, &[SpaceKind])],
    collection: &str,
    space: Option<SpaceKind>,
) -> Result<(), WrongSpace> {
    let Some(&(_, kinds)) = table.iter().find(|(name, _)| *name == collection) else {
        return Err(WrongSpace {
            collection: collection.to_owned(),
            space,
            belongs_in: Vec::new(),
        });
    };
    let allowed = space.is_some_and(|space| kinds.contains(&space));
    if allowed {
        Ok(())
    } else {
        Err(WrongSpace {
            collection: collection.to_owned(),
            space,
            belongs_in: kinds.to_vec(),
        })
    }
}
