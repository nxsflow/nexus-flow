//! nexus-flow's browser package for manufakt.io (NXS-398, slice (b)): built with `wasm-pack build
//! crates/browser --target web` and loaded in a Dedicated Worker, where the browser is the
//! device. It opens a member database in memory with a fresh identity, gives its invitation and
//! account fingerprint for `nxs member add <invitation> --role app --fingerprint <fingerprint>`,
//! syncs every space it holds through manufakt.io's token-gated relay, and reads the tickets of
//! any of them (NXS-551). It writes nothing but the factory's changes a person makes
//! (`factoryAccept`, `factoryDecline` and `factoryEdit`, NXS-641) and the repository spaces it
//! creates.
//!
//! This module holds what the bindings (`wasm`, on wasm32 only) answer, so it is tested
//! natively: the board [`board`] shapes from the tickets the seam lists, each ticket with the
//! fields manufakt.io's board shows ([`Item`], NXS-526) and its [`state`],
//! the relay URL with its token ([`relay_url`]), the error a promise rejects with
//! ([`failure`]), and what `sync` reports after each turn the space is not caught up yet
//! ([`Turns`], NXS-509), and the signed hand-off of the invitation to `nxs` on the loopback
//! ([`hand_over_message`], NXS-564). Every value of the board comes from the seam; the state
//! reads the derived state the store computed and computes none of its own.

use nexus_flow_facade::{
    AccountRequest, Behind, BoardError, CaughtUpError, DatabaseKind, Engine, Error,
    FactoryProposalError, FactoryReadError, GoalFilter, Holder, InitError, KeyError, ListedSpace,
    Member, PairingError, PairingSpaceRole, RecoveryError, RequestError, SpaceId, SpaceKind,
    StorageReason, Ticket, TicketError, TicketQuery,
};
use serde::Serialize;

mod decisions;
mod factory;
mod goals;
mod hand_over;
mod on_change;
mod one_page;
mod owners_board;
mod pairing_end;
mod requests;
mod session_account;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use decisions::{decision, decisions, Decision, DecisionItem, DecisionsFilter};
pub use factory::{
    factory_accept, factory_decline, factory_edit, factory_history, factory_install, factory_part,
    factory_parts, factory_proposal, factory_proposals, FactoryChange, FactoryInstall, FactoryPart,
    FactoryProposal, InstalledPart, LastChange,
};
pub use goals::{goal, goals, Goal, MovedTo};
pub use hand_over::{hand_over_message, loopback_blocked, loopback_url, HandOverAnswer};
pub use on_change::{changed, snapshot, Snapshot, CHANGES};
pub use one_page::{
    checked_origin, create_repository_space, find_repository_spaces, repository_space_failure,
    FoundSpace, FoundSpaces,
};
pub use owners_board::{
    board_entry_of, board_for_ticket_of, board_item, board_of, board_write, detailed_item,
    repositories_of, BoardItem, BoardQuery, BoardWrite, EntryGoalItem, HeldItem, RepositoryItem,
    ThreadItem,
};
pub use pairing_end::{end_pairing, ended_unaccepted, replaced_at_open, PairingEnd};
pub use requests::{
    request_of, request_write, requests_of, RequestDetailItem, RequestItem, RequestQuery,
    RequestWrite,
};
pub use session_account::{sign_session_account, SessionAccount};

/// What `tickets()` answers: the epics as projects, each with its tickets, and the tickets of no
/// listed epic. An epic is what Linear called a project (RFC 0002, "Types"). The projects, each
/// project's tickets and the tickets of no epic are in the order `nxs ticket list --sort rank`
/// gives, the `next` order ([`read`]), and each ticket carries its [`Item::rank`] in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub unassigned: Vec<Item>,
}

/// An epic, with its child tickets in the `next` order: the epic's own ticket as an [`Item`]
/// shows it, its keys flattened beside `tickets`, ranked among the other items. Its `state` is the
/// epic's own, not one derived from its tickets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    #[serde(flatten)]
    pub epic: Item,
    pub tickets: Vec<Item>,
}

/// A ticket as the board shows it (NXS-526), read-only: its fields as the seam's ticket holds
/// them, `status` and `resolution` as `nxs ticket list --json` gives them, and its [`state`].
/// Every key is there, with `null` or empty when unset, but `resolution`, which an unresolved
/// ticket leaves out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub key: String,
    pub title: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    pub state: &'static str,
    /// Its position in the `next` order (status, claimed work first; the goal in focus; priority,
    /// an unset one after P4; type; due date; key), as `nxs ticket list --sort rank` lists every
    /// unarchived ticket of the space, 0 first. It counts across the whole space, epics
    /// included, so a page sorts the tickets of several projects into one lane by it; within a
    /// project the numbers rise but can skip.
    pub rank: usize,
    /// Markdown.
    pub description: String,
    pub design: String,
    /// The acceptance criteria.
    pub completion_criterion: String,
    /// Why it was closed; `None` while it never was.
    pub closing_comment: Option<String>,
    /// In byte order.
    pub labels: Vec<String>,
    /// The ordinal 0 (P0) to 4 (P4).
    pub priority: Option<i64>,
    pub assignee: Option<Person>,
    /// The key of its epic.
    pub parent: Option<String>,
    /// The times, RFC 3339.
    pub due: Option<String>,
    pub defer_until: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub closed_at: Option<String>,
    /// The tickets it depends on, in key order, then those it contributes to.
    pub deps: Vec<Link>,
    /// The tickets that depend on it, in key order, then those that contribute to it, in the
    /// order the seam listed them.
    pub dependents: Vec<Link>,
    /// Oldest first.
    pub notes: Vec<Remark>,
    /// The goals it serves, in the order of its references, a moved goal followed to where it
    /// went (RFC 0013, "The browser package").
    pub goals: Vec<GoalLink>,
}

/// A goal a ticket serves, as its board shows it: the goal's key, title and status as the space
/// that holds it reads them; `key` and `title` `None`, and `status` `unknown`, for a goal the
/// database does not hold. The ticket's stored reference is never rewritten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalLink {
    pub key: Option<String>,
    pub title: Option<String>,
    /// The goal's status, or `unknown`.
    pub status: String,
    /// `repository` or `coordination`: the kind of space that holds the goal.
    pub space: &'static str,
    /// The repository goal a moved goal came through; `None` for a goal that did not move.
    pub moved_from: Option<MovedFrom>,
}

/// Where a goal came from: the repository's name as the coordination records it, and the
/// repository goal's key; each `None` where the database does not hold what names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MovedFrom {
    pub repository: Option<String>,
    pub key: Option<String>,
}

/// Who holds a ticket or wrote a note, by name, never by a member id or an account
/// fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    /// `member`, `person` or `text`.
    pub kind: &'static str,
    /// A member's tag, such as `ka`, or the text v1 kept as written; `None` for a person, and
    /// for a member with no tag or no longer one of the space.
    pub name: Option<String>,
    /// The member's role, such as `coder`, `owner` for the owner's account; `None` for text and
    /// for anyone else.
    pub role: Option<String>,
    /// For a member: `device` for a person's device, `agent` or `subAgent`; `None` for a person,
    /// for text and for a member no longer one of the space (NXS-676).
    #[serde(rename = "memberKind")]
    pub member_kind: Option<&'static str>,
}

/// An edge between two tickets: the other ticket's key, and the edge's kind, `dependsOn` (it
/// blocks) or `contributesTo` (it does not).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub key: String,
    pub kind: &'static str,
}

/// A note on a ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Remark {
    /// `None` when the note names no author.
    pub author: Option<Person>,
    /// RFC 3339.
    pub created_at: Option<String>,
    /// Markdown.
    pub text: String,
}

/// The board of the space `engine` reads, as `tickets()` answers it; empty while the engine
/// holds no space. Its tickets come in the order `nxs ticket list --sort rank` gives, the `next`
/// order of the store's `by_rank`: status, claimed work first (`in_progress`, `open`, `closed`);
/// the position of the goal in focus; priority, an unset one after P4; type (`epic`, `bug`,
/// `question`, `decision`, `feature`, `chore`); due date, the soonest first; then the key. It
/// leaves out the tiers `nxs ticket next` puts on top of that order, which hold only the
/// tickets its lane holds (decision NXS-547).
pub async fn read(engine: &Engine) -> Result<Board, Error> {
    let query = TicketQuery {
        details: true,
        sort: Some(RANK.to_owned()),
        ..TicketQuery::default()
    };
    let tickets = match engine.tickets(query).await {
        Ok(page) => page.items,
        Err(Error::Ticket(TicketError::NotHeld { .. })) => return Ok(Board::default()),
        Err(error) => return Err(error),
    };
    let members = engine.members().await?;
    Ok(board(tickets, &members))
}

/// The board of the space `space`, as `tickets(spaceId)` answers it (NXS-551): the engine reads
/// from that space from now on, and [`read`] gives its board; empty for a space the database
/// does not hold.
pub async fn read_of(engine: &mut Engine, space: SpaceId) -> Result<Board, Error> {
    engine.read_space(space).await?;
    let query = TicketQuery {
        details: true,
        sort: Some(RANK.to_owned()),
        ..TicketQuery::default()
    };
    let tickets = match engine.tickets(query).await {
        Ok(page) => page.items,
        Err(Error::Ticket(TicketError::NotHeld { .. })) => return Ok(Board::default()),
        Err(error) => return Err(error),
    };
    let members = engine.members().await?;
    let held = goals_served(engine, &tickets).await?;
    let space_kinds: Vec<(String, &'static str)> = engine
        .listed_spaces()
        .await?
        .into_iter()
        .filter_map(|l| {
            let kind = match l.kind? {
                SpaceKind::Repository => "repository",
                SpaceKind::Coordination => "coordination",
                _ => return None,
            };
            Some((l.space.to_string(), kind))
        })
        .collect();
    engine.read_space(space).await?;
    let mut board = board(tickets.clone(), &members);
    for item in board
        .projects
        .iter_mut()
        .flat_map(|p| std::iter::once(&mut p.epic).chain(p.tickets.iter_mut()))
        .chain(board.unassigned.iter_mut())
    {
        let Some(ticket) = tickets.iter().find(|t| t.id == item.id) else {
            continue;
        };
        let served = ticket.references.iter().filter(|r| r.kind == SERVES);
        for (link, reference) in item.goals.iter_mut().zip(served) {
            match goal_link(&held, &reference.space, &reference.id) {
                Some(found) => *link = found,
                None => {
                    if let Some(kind) = space_kinds
                        .iter()
                        .find(|(space, _)| *space == reference.space)
                        .map(|(_, kind)| *kind)
                    {
                        link.space = kind;
                    }
                }
            }
        }
    }
    Ok(board)
}

/// A goal a ticket may serve, as `goals_served` reads it from the space that holds it.
struct HeldGoal {
    space: String,
    id: String,
    key: String,
    title: String,
    status: String,
    kind: &'static str,
    /// Where a moved goal went: the coordination space's id and the goal's object id.
    moved_to: Option<(String, String)>,
    moved_from: Option<MovedFrom>,
}

/// The goals of each repository or coordination space the database holds that `tickets` serve,
/// and of each coordination space a moved one went to (RFC 0013, "The browser package"). The
/// engine reads from the last of those spaces afterwards.
async fn goals_served(engine: &mut Engine, tickets: &[Ticket]) -> Result<Vec<HeldGoal>, Error> {
    let mut spaces: Vec<String> = tickets
        .iter()
        .flat_map(|t| t.references.iter())
        .filter(|r| r.kind == SERVES)
        .map(|r| r.space.clone())
        .collect();
    spaces.sort();
    spaces.dedup();
    let listed = engine.listed_spaces().await?;
    let mut out: Vec<HeldGoal> = Vec::new();
    let mut read: Vec<String> = Vec::new();
    while let Some(space) = spaces.pop() {
        if read.contains(&space) {
            continue;
        }
        read.push(space.clone());
        let Ok(id) = space.parse::<SpaceId>() else {
            continue;
        };
        let kind = listed.iter().find(|l| l.space == id).and_then(|l| l.kind);
        let Some(scope) = goals::goal_scope(kind) else {
            continue;
        };
        engine.read_space(id).await?;
        let all = GoalFilter {
            all: true,
            scope,
            ..GoalFilter::default()
        };
        let Ok(goals) = engine.goals(&all).await else {
            continue;
        };
        for g in goals {
            let moved_to = g.moved_to.map(|to| (to.space, to.id));
            if let Some((to, _)) = &moved_to {
                spaces.push(to.clone());
            }
            out.push(HeldGoal {
                space: space.clone(),
                id: g.id,
                key: g.key,
                title: g.title,
                status: g.status.as_str().to_owned(),
                kind: g.space.as_str(),
                moved_to,
                moved_from: g.moved_from.map(|from| MovedFrom {
                    repository: from.repository,
                    key: from.key,
                }),
            });
        }
    }
    Ok(out)
}

/// The link to the goal `space`/`id` of `held`, a moved goal followed through `movedTo`; `None`
/// for a goal the database does not hold.
fn goal_link(held: &[HeldGoal], space: &str, id: &str) -> Option<GoalLink> {
    let find = |space: &str, id: &str| held.iter().find(|h| h.space == space && h.id == id);
    let goal = find(space, id)?;
    let link = |g: &HeldGoal| GoalLink {
        key: Some(g.key.clone()),
        title: Some(g.title.clone()),
        status: g.status.clone(),
        space: g.kind,
        moved_from: g.moved_from.clone(),
    };
    match &goal.moved_to {
        Some((to_space, to_id)) => Some(match find(to_space, to_id) {
            Some(to) => link(to),
            None => GoalLink {
                key: None,
                title: None,
                status: UNKNOWN.to_owned(),
                space: "coordination",
                moved_from: Some(MovedFrom {
                    repository: None,
                    key: Some(goal.key.clone()),
                }),
            },
        }),
        None => Some(link(goal)),
    }
}

/// The board of `tickets`, in the order the seam listed them, each ticket ranked by its position
/// in that list, with `members` the space's current members, which name the holders and
/// authors.
pub fn board(tickets: Vec<Ticket>, members: &[Member]) -> Board {
    let mut projects: Vec<Project> = tickets
        .iter()
        .enumerate()
        .filter(|(_, t)| t.kind == EPIC)
        .map(|(rank, t)| Project {
            epic: item(t, rank, &tickets, members),
            tickets: Vec::new(),
        })
        .collect();
    let mut unassigned = Vec::new();
    for (rank, ticket) in tickets.iter().enumerate().filter(|(_, t)| t.kind != EPIC) {
        let item = item(ticket, rank, &tickets, members);
        let epic = ticket
            .parent
            .as_deref()
            .and_then(|parent| projects.iter_mut().find(|p| p.epic.key == parent));
        match epic {
            Some(project) => project.tickets.push(item),
            None => unassigned.push(item),
        }
    }
    Board {
        projects,
        unassigned,
    }
}

const EPIC: &str = "epic";

/// The sort of `nxs ticket list --sort rank`.
const RANK: &str = "rank";

const DEPENDS_ON: &str = "dependsOn";

const CONTRIBUTES_TO: &str = "contributesTo";

/// The kind of a reference from a ticket to the goal it serves (RFC 0005).
const SERVES: &str = "serves";

/// A goal link's status for a goal the database does not hold.
const UNKNOWN: &str = "unknown";

/// `ticket` as the board shows it, at `rank` among `tickets`, every ticket listed.
fn item(ticket: &Ticket, rank: usize, tickets: &[Ticket], members: &[Member]) -> Item {
    let link = |key: &str, kind| Link {
        key: key.to_owned(),
        kind,
    };
    let deps = ticket
        .deps
        .iter()
        .map(|e| link(&e.key, DEPENDS_ON))
        .chain(
            ticket
                .contributes_to
                .iter()
                .map(|k| link(k, CONTRIBUTES_TO)),
        )
        .collect();
    let contributors = tickets
        .iter()
        .filter(|t| t.contributes_to.contains(&ticket.key))
        .map(|t| link(&t.key, CONTRIBUTES_TO));
    let dependents = ticket
        .dependents
        .iter()
        .map(|e| link(&e.key, DEPENDS_ON))
        .chain(contributors)
        .collect();
    Item {
        id: ticket.id.clone(),
        key: ticket.key.clone(),
        title: ticket.title.clone(),
        status: ticket.status.clone(),
        resolution: ticket.resolution.clone(),
        state: state(ticket),
        rank,
        description: ticket.description.clone(),
        design: ticket.design.clone(),
        completion_criterion: ticket.completion_criterion.clone(),
        closing_comment: ticket.closing_comment.clone(),
        labels: ticket.labels.clone(),
        priority: ticket.priority,
        assignee: ticket.assignee.as_ref().map(|h| holder(h, members)),
        parent: ticket.parent.clone(),
        due: ticket.due.clone(),
        defer_until: ticket.defer_until.clone(),
        created_at: ticket.created_at.clone(),
        updated_at: ticket.updated_at.clone(),
        closed_at: ticket.closed_at.clone(),
        deps,
        dependents,
        goals: ticket
            .references
            .iter()
            .filter(|r| r.kind == SERVES)
            .map(|_| GoalLink {
                key: None,
                title: None,
                status: UNKNOWN.to_owned(),
                space: "coordination",
                moved_from: None,
            })
            .collect(),
        notes: ticket
            .notes
            .iter()
            .map(|n| Remark {
                author: n.created_by.as_deref().map(|by| author(by, members)),
                created_at: n.created_at.clone(),
                text: n.body.clone(),
            })
            .collect(),
    }
}

/// The holder `holder` by name.
fn holder(holder: &Holder, members: &[Member]) -> Person {
    match holder.kind.as_str() {
        "member" => member(&holder.id, members),
        "text" => Person {
            kind: "text",
            name: Some(holder.id.clone()),
            role: None,
            member_kind: None,
        },
        _ => Person {
            kind: "person",
            name: None,
            role: holder.role.clone(),
            member_kind: None,
        },
    }
}

/// The member `id` by its tag and role, without either when it is no longer one of `members`.
pub(crate) fn member(id: &str, members: &[Member]) -> Person {
    let found = members.iter().find(|m| m.member == id);
    Person {
        kind: "member",
        name: found.and_then(|m| m.tag.clone()),
        role: found.and_then(|m| m.role.clone()),
        member_kind: found.map(|m| m.kind.as_str()),
    }
}

/// The author of a note by name: `by` is the member id the note was written as, or, for a note
/// moved from v1, its author as v1 kept it.
pub(crate) fn author(by: &str, members: &[Member]) -> Person {
    let id = by.strip_prefix("member:").unwrap_or(by);
    let member_id = id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if member_id {
        member(id, members)
    } else if by.starts_with("account:") {
        Person {
            kind: "person",
            name: None,
            role: None,
            member_kind: None,
        }
    } else {
        Person {
            kind: "text",
            name: Some(by.to_owned()),
            role: None,
            member_kind: None,
        }
    }
}

/// One word for where `ticket` stands, read from its status, its resolution and the derived
/// state the store computed (RFC 0002, "Derived state"): `in_progress`; a closed one `on_main`,
/// `done`, `canceled` or `replaced`; an open one `blocked`, `deferred`, `ready`, or `open` while
/// its readiness is not known, as for a dependency done when no checkout tells whether it is on
/// main. In the browser there is no checkout, so a done ticket is `done`, never `on_main`.
pub fn state(ticket: &Ticket) -> &'static str {
    let derived = &ticket.derived;
    match (ticket.status.as_str(), ticket.resolution.as_deref()) {
        ("in_progress", _) => "in_progress",
        ("closed", Some("canceled")) => "canceled",
        ("closed", Some("replaced")) => "replaced",
        ("closed", _) if derived.on_main == Some(true) => "on_main",
        ("closed", _) => "done",
        _ if derived.blocked == Some(true) => "blocked",
        _ if derived.deferred == Some(true) => "deferred",
        _ if derived.ready == Some(true) => "ready",
        _ => "open",
    }
}

/// A space `spaces()` lists (NXS-522, NXS-551, NXS-553): its id, the relay the engine syncs
/// through, its kind, its name and its repository's origin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub space_id: String,
    /// The relay URL the page last gave `sync`, without the token `relayToken` gives; `None`
    /// while the engine has not synced. The database syncs every space through that one relay.
    pub relay_url: Option<String>,
    /// `repository`, `coordination` or `ad-hoc`, as the space's marker names it; `None` for a
    /// space whose kind is not known.
    pub kind: Option<&'static str>,
    /// Whether it is the account's default coordination space, which holds the repositories in
    /// no group (NXS-651; RFC 0014, "The browser package"); `false` for every other space.
    pub is_default: bool,
    /// A repository space's name, as a coordination space the database holds records it; `None`
    /// for every other space, and for a repository space no held coordination space names.
    pub name: Option<String>,
    /// A repository space's origin (RFC 0012, "The repository's origin in the space"): its host,
    /// in lower case, such as `github.com`; `None` for a space without an origin, every other
    /// kind of space included. `host`, `org` and `repo` are all set or all `None`.
    pub host: Option<String>,
    /// Every path segment of the origin but the last, such as `nxsflow` or `group/subgroup`.
    pub org: Option<String>,
    /// The repository's name, without `.git`.
    pub repo: Option<String>,
}

/// What `spaces()` answers: each space of `held`, in that order, with the relay `relay`, and
/// `default` the account's default coordination space marked `isDefault`.
pub fn spaces(held: &[ListedSpace], relay: Option<&str>, default: Option<SpaceId>) -> Vec<Held> {
    held.iter()
        .map(|listed| Held {
            space_id: listed.space.to_string(),
            relay_url: relay.map(str::to_owned),
            kind: listed.kind.map(SpaceKind::name),
            is_default: Some(listed.space) == default,
            name: listed.name.clone(),
            host: listed.origin.as_ref().map(|o| o.host.clone()),
            org: listed.origin.as_ref().map(|o| o.org.clone()),
            repo: listed.origin.as_ref().map(|o| o.repo.clone()),
        })
        .collect()
}

/// What `exists(name)` resolves with (NXS-586): `None`, shown as `null`, where the browser holds
/// no database under the name; else `account` for a database that created or recovered its
/// account, `paired` for one opened for pairing that a device of the account paired, and
/// `waiting` for one opened for pairing that holds no account yet.
pub fn database_kind(kind: Option<DatabaseKind>) -> Option<&'static str> {
    kind.map(|kind| match kind {
        DatabaseKind::Account => "account",
        DatabaseKind::Paired => "paired",
        DatabaseKind::Waiting => "waiting",
    })
}

/// `url` with the relay token `token` in its query string as `access_token`, as manufakt.io's
/// relay takes it (RFC 0011, "Agent sessions on manufakt.io's relay").
pub fn relay_url(url: &str, token: &str) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}access_token={}", encode(token))
}

/// `text` percent-encoded but for the unreserved characters of RFC 3986.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// What a promise rejects with: `{ kind, message }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    /// `pairing-refused` when the member is not, or no longer, a member of the space;
    /// `relay` when the relay cannot be used, its token could not be had, or a sync timed out,
    /// also the catch-up on the account's spaces a pairing waits for (NXS-630);
    /// `not-admitted` when a sync ended because the relay did not admit a space this database
    /// created, as one `createRepositorySpace` created, since the relay options' `admission` gave
    /// no admission it takes, or none was given (NXS-607);
    /// for `openPersistent` (NXS-522), `storage-unavailable` when the browser offers no OPFS, as
    /// a private window of Firefox or Safari, `storage-failed` when the database's storage failed,
    /// most often because another tab holds it, and `storage-lost` when the browser dropped its
    /// files while it kept its keys, so the device must be paired again under a new name;
    /// for `openForPairing` (NXS-579), `not-for-pairing` when the database created or recovered
    /// its account, which `openPersistent` reopens;
    /// for the pairing calls (NXS-535), `not-allowed` when the database does not allow the call,
    /// as a second wait or request while one is open, `pairing-expired` when a wait lapsed or was
    /// withdrawn, or the other device no longer waits, its message saying which, `no-mailbox` when the relay holds no
    /// pairing mailbox for the account, `invalid` for an identity or invitation that is not one,
    /// and `invalid-certificate` for an answer or mailbox record that does not hold for the
    /// account; for a request by two typed words (RFC 0012, "manufakt.io's constraints for the
    /// page", point 4; NXS-578), `pairing-lapsed` when it lapsed after 10 minutes,
    /// `pairing-withdrawn` when the side that asked withdrew it, `pairing-answered` when another
    /// device of the account answered it, as NoCentralDB names why a request ended (NXS-625),
    /// `pairing-not-waiting` when another device challenged it or this device did not, or the
    /// scanned device waits for no answer from this account, `pairing-declined` when it was declined, also after
    /// the third wrong pair of words, and `wrong-word` when a typed word does not match, which
    /// [`Rejection`] carries with its position and the tries left; for `handOver` (NXS-564), `loopback-blocked` when the browser blocked the request
    /// to the loopback or the person denied the permission, and `invalid` for a `mac` that is no
    /// key; for the factory's reads and writes (NXS-641), `invalid` for a target, status, filter
    /// or text they refuse, `conflict` when an accept's merge collides, `not-open` for a proposal
    /// that is no longer open, `not-found` for a key no proposal holds, and `not-allowed` where
    /// only a person may write; for the board's reads and writes (NXS-651), RFC 0014's code of
    /// the refusal in kebab case, such as `board-transition-not-allowed` or `entry-not-found`,
    /// with the code itself in [`Failure::code`]; `other` for anything else.
    pub kind: &'static str,
    /// What went wrong, for a person; never a key.
    pub message: String,
    /// For a refusal of the board's (NXS-651), RFC 0014's code verbatim, as `nxs needs-owner`
    /// prints it, such as `board_transition_not_allowed`; left out for every other failure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
}

/// The board's refusal with RFC 0014's code `code`: its kebab-case `kind`, and the code itself.
pub fn board_refusal(code: &'static str, message: String) -> Failure {
    let kind = match code {
        "board_change_needs_a_person" => "board-change-needs-a-person",
        "board_not_your_entry" => "board-not-your-entry",
        "board_read_only" => "board-read-only",
        "goal_required" => "goal-required",
        "board_transition_not_allowed" => "board-transition-not-allowed",
        "ticket_link_invalid" => "ticket-link-invalid",
        "kind_missing" => "kind-missing",
        "kind_ambiguous" => "kind-ambiguous",
        "missing" => "missing",
        "not_one_line" => "not-one-line",
        "priority_invalid" => "priority-invalid",
        "pr_invalid" => "pr-invalid",
        "goal_not_found" => "goal-not-found",
        "entry_not_found" => "entry-not-found",
        _ => "other",
    };
    Failure {
        kind,
        message,
        code: Some(code),
    }
}

/// The failure of `error`.
pub fn failure(error: &Error) -> Failure {
    let kind = match error {
        Error::CaughtUp(caught_up) => caught_up_kind(caught_up),
        Error::Sync(_) => "relay",
        Error::Open(InitError::Storage { reason, .. }) => match reason {
            StorageReason::Unavailable => "storage-unavailable",
            StorageReason::Failed => "storage-failed",
            StorageReason::Lost => "storage-lost",
        },
        Error::Open(InitError::NotForPairing) => "not-for-pairing",
        Error::RelayPairing(pairing) => match pairing {
            PairingError::NotAllowed { .. } => "not-allowed",
            PairingError::Expired { .. } => "pairing-expired",
            PairingError::Lapsed => "pairing-lapsed",
            PairingError::Withdrawn => "pairing-withdrawn",
            PairingError::Answered => "pairing-answered",
            PairingError::NotWaiting { .. } => "pairing-not-waiting",
            PairingError::WrongWord { .. } => "wrong-word",
            PairingError::Declined => "pairing-declined",
            PairingError::NoMailbox => "no-mailbox",
            PairingError::Invalid { .. } => "invalid",
            PairingError::Certificate { .. } => "invalid-certificate",
            PairingError::NotCaughtUp(caught_up) => caught_up_kind(caught_up),
            PairingError::NotACoordination { .. } => {
                return Failure {
                    kind: "not-a-coordination-space",
                    message: error.to_string(),
                    code: Some("not_a_coordination_space"),
                }
            }
            PairingError::Database { .. } => "other",
        },
        Error::Recovery(RecoveryError::WrongWord { .. }) => "invalid",
        Error::Board(board) => match board {
            BoardError::Repository(_)
            | BoardError::Key(_)
            | BoardError::Ticket(_)
            | BoardError::WrongSpace(_)
            | BoardError::Database { .. } => "other",
            refused => return board_refusal(refused.code(), error.to_string()),
        },
        Error::Request(request) => match request {
            RequestError::TransitionNotAllowed { .. } => {
                return Failure {
                    kind: "request-transition-not-allowed",
                    message: error.to_string(),
                    code: Some("request_transition_not_allowed"),
                }
            }
            RequestError::RequestNotFound { .. }
            | RequestError::Key(KeyError::KeyNotFound { .. }) => "not-found",
            RequestError::Missing { .. } | RequestError::TitleNotOneLine => "invalid",
            RequestError::RepositoryLeft { .. } | RequestError::ActingRepositoryLeft { .. } => {
                "conflict"
            }
            _ => "other",
        },
        // A version of a part that cannot be rebuilt from its changes (NXS-693): a page tells it
        // apart from any other failure by its code, as nxs names it.
        Error::Factory(FactoryReadError::HistoryBroken { .. })
        | Error::FactoryProposal(FactoryProposalError::Read(FactoryReadError::HistoryBroken {
            ..
        })) => {
            return Failure {
                kind: "factory-history-broken",
                message: error.to_string(),
                code: Some("factory_history_broken"),
            }
        }
        _ => "other",
    };
    Failure {
        kind,
        message: error.to_string(),
        code: None,
    }
}

/// The kind of a catch-up that did not end, also one before a pairing (NXS-630).
fn caught_up_kind(error: &CaughtUpError) -> &'static str {
    match error {
        CaughtUpError::Removed { .. } => "pairing-refused",
        CaughtUpError::NotAdmitted { .. } => "not-admitted",
        CaughtUpError::Relay { .. } | CaughtUpError::TimedOut(_) => "relay",
        CaughtUpError::Open(_) => "other",
    }
}

/// What a pairing call by two typed words rejects with (NXS-578): the failure's `kind` and
/// `message`, and for `wrong-word` the `position` of the word that did not match, when NoCentralDB
/// named which, and `triesLeft`, how many pairs of words the request still takes; never a word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rejection {
    pub kind: &'static str,
    pub message: String,
    /// The code of a refusal that has one, such as `not_a_coordination_space`, as `nxs` names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tries_left: Option<u8>,
    /// For `request-transition-not-allowed` (NXS-676): the request's status, the transition
    /// asked for, and whether RFC 0009's table has the row but gives it to the other side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transition: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_side: Option<bool>,
    /// For `factory-version-moved` (NXS-693): the version the part is at now, `null` while it has
    /// no text; left out for any other failure. Boxed, as no other rejection carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_version: Option<Box<Option<String>>>,
}

impl From<Failure> for Rejection {
    fn from(failure: Failure) -> Rejection {
        Rejection {
            kind: failure.kind,
            message: failure.message,
            code: failure.code,
            position: None,
            tries_left: None,
            status: None,
            transition: None,
            by_side: None,
            current_version: None,
        }
    }
}

/// The rejection of `error`: its failure, with the position and the tries left of a wrong word.
pub fn rejection(error: &Error) -> Rejection {
    let Failure {
        kind,
        message,
        code,
    } = failure(error);
    let (position, tries_left) = match error {
        Error::RelayPairing(PairingError::WrongWord {
            position,
            tries_left,
            ..
        }) => (*position, Some(*tries_left)),
        _ => (None, None),
    };
    let (status, transition, by_side) = match error {
        Error::Request(RequestError::TransitionNotAllowed {
            status,
            transition,
            by_side,
            ..
        }) => (
            Some(status.as_str()),
            Some(transition.as_str()),
            Some(*by_side),
        ),
        _ => (None, None, None),
    };
    Rejection {
        kind,
        message,
        code,
        position,
        tries_left,
        status,
        transition,
        by_side,
        current_version: None,
    }
}

/// What `invitationFingerprint(invitation)` gives (NXS-685): the fingerprint of a scanned
/// invitation as twelve blocks of five digits and as its 32 words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScannedFingerprint {
    pub fingerprint: String,
    pub words: Vec<String>,
}

/// The fingerprint of the scanned invitation `text`, as the device that shows it gives it in
/// `engine.invitation()`. It needs no database; a text that is no invitation is `invalid`.
pub fn invitation_fingerprint(text: &str) -> Result<ScannedFingerprint, Failure> {
    let read = nexus_flow_facade::invitation_fingerprint(text)
        .map_err(|e| failure(&nexus_flow_facade::Error::RelayPairing(e)))?;
    Ok(ScannedFingerprint {
        fingerprint: read.fingerprint,
        words: read.words,
    })
}

/// The words `fingerprintWordsMatch` takes (NXS-540): a list of `{ position, word }`, each
/// position a whole number counted from 1, in the order given. Anything else is `invalid`; how
/// many words and which positions are allowed the database checks itself.
pub fn typed_words(value: &serde_json::Value) -> Result<Vec<(usize, String)>, Failure> {
    let invalid = || Failure {
        kind: "invalid",
        message: "the words are not a list of { position, word }".to_owned(),
        code: None,
    };
    let list = value.as_array().ok_or_else(invalid)?;
    list.iter()
        .map(|typed| {
            let position = typed.get("position").and_then(serde_json::Value::as_u64);
            let word = typed.get("word").and_then(serde_json::Value::as_str);
            match (position.and_then(|p| usize::try_from(p).ok()), word) {
                (Some(position), Some(word)) => Ok((position, word.to_owned())),
                _ => Err(invalid()),
            }
        })
        .collect()
}

/// The spaces `IncomingPairingRequest.accept` adds an agent to, from its options
/// `{ spaces: [{ space, role }] }` (RFC 0012, "A cloud session starts a project"; NoCentralDB
/// NOC-1004): each space id with its NoCentralDB role, `reader`, `writer` or `admin`, in the order
/// given, and `writer` where no role is named, as NoCentralDB has it. No options, or options
/// without `spaces`, name none: the accept of a device's request, or of an agent added to no
/// space. Anything else is `invalid`; which spaces may be named NoCentralDB checks itself.
pub fn accept_spaces(
    options: &serde_json::Value,
) -> Result<Vec<(SpaceId, PairingSpaceRole)>, Failure> {
    let invalid = |message: &str| Failure {
        kind: "invalid",
        message: message.to_owned(),
        code: None,
    };
    let spaces = match options {
        serde_json::Value::Null => return Ok(Vec::new()),
        serde_json::Value::Object(options) => match options.get("spaces") {
            None | Some(serde_json::Value::Null) => return Ok(Vec::new()),
            Some(spaces) => spaces,
        },
        _ => return Err(invalid("the options are not { spaces }")),
    };
    let spaces = spaces
        .as_array()
        .ok_or_else(|| invalid("spaces is not a list of { space, role }"))?;
    spaces
        .iter()
        .map(|named| {
            let space = named
                .get("space")
                .and_then(serde_json::Value::as_str)
                .and_then(|id| id.parse::<SpaceId>().ok())
                .ok_or_else(|| invalid("a space of spaces is no space id"))?;
            let role = match named.get("role") {
                None | Some(serde_json::Value::Null) => PairingSpaceRole::Writer,
                Some(role) => role
                    .as_str()
                    .and_then(PairingSpaceRole::named)
                    .ok_or_else(|| invalid("a role of spaces is not reader, writer or admin"))?,
            };
            Ok((space, role))
        })
        .collect()
}

/// What `engine.addSession` resolves with (RFC 0012): the session's member id, and the spaces it
/// joined, the repository space first, then pm's ad-hoc space, then the repository's factory space,
/// where pm reads its rules (RFC 0013), then, with `coordination`, the coordination space and its
/// factory space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedSession {
    pub member_id: String,
    pub spaces: Vec<String>,
}

/// `engine.addSession(request, answers, { spaceId, role: "pm", sessionName, coordination? })` (RFC 0012, "The
/// browser package's calls for the one page"; NoCentralDB NOC-1004): accepts the pm session's
/// `request`, which this engine challenged, with the two typed `answers`, adding it to the space
/// `spaceId` as admin and to pm's ad-hoc space as reader, and then writes its `pm` role record in
/// both, with `added` and `sessionName`, as `nxs` writes them. With `coordination`, the
/// repository's coordination space, the same accept adds it there as writer, with the role record
/// and the same tag, and to the coordination's factory space as reader (NXS-659); a space that is
/// no coordination space rejects with `not-a-coordination-space` and its code, before anything is
/// answered. pm's ad-hoc space is one this device
/// left empty after a request that did not complete, or a new one. A wrong word rejects with
/// `wrong-word`, its position and the tries left, and leaves the request open; options that are not
/// `{ spaceId, role: "pm", sessionName }` reject as `invalid` before anything is answered.
pub async fn add_session(
    engine: &Engine,
    request: &AccountRequest,
    answers: [&str; 2],
    options: &serde_json::Value,
) -> Result<AddedSession, Rejection> {
    let invalid = |message: &str| {
        Rejection::from(Failure {
            kind: "invalid",
            message: message.to_owned(),
            code: None,
        })
    };
    let field = |name: &str| options.get(name).and_then(serde_json::Value::as_str);
    let space: SpaceId = field("spaceId")
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| invalid("spaceId is no space id"))?;
    if field("role") != Some("pm") {
        return Err(invalid("role is pm: only a pm session is added this way"));
    }
    let session_name = field("sessionName")
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| invalid("sessionName is the name the session's sign-in showed"))?;
    let coordination = match options.get("coordination") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .and_then(|id| id.parse::<SpaceId>().ok())
                .ok_or_else(|| invalid("coordination is no space id"))?,
        ),
    };
    let added = engine
        .add_session_with(request, answers, space, coordination, session_name)
        .await
        .map_err(|e| rejection(&e))?;
    Ok(AddedSession {
        member_id: added.member,
        spaces: added.spaces.iter().map(ToString::to_string).collect(),
    })
}

/// A failure of the package itself, such as a call after `close()`.
pub fn other(message: &str) -> Failure {
    Failure {
        kind: "other",
        message: message.to_owned(),
        code: None,
    }
}

/// What `sync`'s `onStatus` callback gets after each turn the space is not caught up yet: what
/// the seam's wait reported as still behind, so the page can show why the sync waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The space the sync waits for; `null` when the report names none.
    pub space_id: Option<String>,
    /// The relay connection: `connected`, `connecting`, `offline`, `paused` or `none`.
    pub connection: &'static str,
    /// The SDK's sync error at the end of this turn, by its code; never content. The SDK clears
    /// it on each new connection, and some of its connections end without any code, such as one
    /// whose download of a large entry failed: the connection then cycles with `error` null.
    pub error: Option<String>,
    /// Whether the database holds any of the space yet: it does once the membership arrived.
    pub held: bool,
    /// Whether a pull reached the relay's head since the database opened.
    pub initial_sync_complete: bool,
    /// How many relay positions of the space the member heard of but has not folded.
    pub behind: u64,
    /// This member's changes the relay has not confirmed.
    pub unconfirmed: u64,
    /// The last error any turn of this sync reported, kept while later turns report none.
    pub last_error: Option<String>,
    /// In how many turns of this sync `last_error` was reported since another error replaced it.
    pub error_turns: u32,
}

/// The turns of one sync: makes each turn's [`Status`], counting an error that comes back.
#[derive(Debug, Default)]
pub struct Turns {
    last_error: Option<String>,
    error_turns: u32,
}

impl Turns {
    /// The status of a turn that ended with `behind` still to wait for.
    pub fn turn(&mut self, behind: &Behind) -> Status {
        if let Some(error) = &behind.error {
            if self.last_error.as_ref() == Some(error) {
                self.error_turns += 1;
            } else {
                self.last_error = Some(error.clone());
                self.error_turns = 1;
            }
        }
        let space = behind.spaces.first();
        Status {
            space_id: space.map(|s| s.space.to_string()),
            connection: behind.connection,
            error: behind.error.clone(),
            held: space.is_some_and(|s| s.held),
            initial_sync_complete: space.is_some_and(|s| s.initial_sync_complete),
            behind: space.map_or(0, |s| s.behind),
            unconfirmed: behind.unconfirmed,
            last_error: self.last_error.clone(),
            error_turns: self.error_turns,
        }
    }
}
