//! The owner's board in the browser package (NXS-651; RFC 0014, "The browser package"): what
//! `board(spaceId, filter?)`, `boardEntry`, `boardForTicket`, the five writes `boardDone`,
//! `boardReply`, `boardPriority`, `boardReopen` and `boardClose`, `repositories`, and
//! `goals`/`goal` answer, in the shapes of the RFC's interfaces.
//!
//! Each reads or writes the coordination space the page names: the engine reads from that space
//! first ([`Engine::read_space`]), so the seam's board, repositories and goals are that space's.
//! A space that is no coordination space has no board, no repository records and no goals: its
//! reads answer an empty list or `null`, and a write is refused as the seam refuses one without a
//! coordination space. A refusal of the board's rejects with the package's kebab-case `kind` and
//! RFC 0014's code verbatim as `code` ([`crate::board_refusal`]). The writes are a person's device's, as the browser is one, and run the
//! seam's checks, the same as `nxs needs-owner`'s.
//!
//! `entryLink` opens an entry on the relay's own site: it is built from the relay URL the page
//! gave `sync`, since a database in the browser reaches its relay through the page, and is `null`
//! before a sync.

use nexus_flow_facade::{
    entry_link, BoardDetail, BoardEntry, BoardError, BoardFilter, BoardReply, Engine, Error, Goal,
    GoalError, GoalFilter, Member, SpaceId, SpaceKind,
};
use serde::{Deserialize, Serialize};

use crate::{author, member, Person};

/// The filter `board(spaceId, filter?)` takes, as `nxs needs-owner list`'s flags: `held` adds the
/// held entries, `repository` keeps the entries of the repository of that name, and `all` gives
/// every entry of every state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BoardQuery {
    pub held: bool,
    pub repository: Option<String>,
    pub all: bool,
}

/// A write of the owner's page: `boardDone`, `boardReply`, `boardPriority`, `boardReopen` or
/// `boardClose`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardWrite {
    Done {
        comment: Option<String>,
    },
    Reply {
        body: String,
    },
    Priority {
        priority: i64,
        reason: Option<String>,
    },
    Reopen {
        reason: String,
    },
    Close {
        reason: String,
    },
}

/// The goal an entry serves, as `BoardEntry.goal` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryGoalItem {
    pub key: String,
    pub title: String,
    pub position: Option<u32>,
    pub target_date: Option<String>,
    pub space: &'static str,
    pub source: &'static str,
}

/// Why an entry is held, as `BoardEntry.held` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeldItem {
    pub reason: &'static str,
    pub entries: Vec<String>,
}

/// An item of an entry's thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadItem {
    pub kind: &'static str,
    pub body: String,
    pub side: &'static str,
    pub author: Person,
    pub at: String,
}

/// An entry as the RFC's `BoardEntry` has it. `thread` and `check` are there only from
/// `boardEntry`; `check` is `null` until the board checks PRs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardItem {
    pub key: String,
    pub kind: &'static str,
    /// The posting repository, by its record's name.
    pub repository: String,
    pub pr: Option<i64>,
    pub head: Option<String>,
    pub first_head: Option<String>,
    pub changed: bool,
    pub ticket: Option<String>,
    pub ticket_priority: Option<i64>,
    pub url: Option<String>,
    pub link: Option<String>,
    pub entry_link: Option<String>,
    pub summary: String,
    pub goal: Option<EntryGoalItem>,
    pub priority: i64,
    pub state: &'static str,
    pub turn: Option<&'static str>,
    pub shown: bool,
    pub held: Option<HeldItem>,
    pub code: bool,
    pub expedite: bool,
    pub waiting_since: Option<String>,
    pub replies: u32,
    pub chat: Option<String>,
    pub created_at: String,
    pub created_by: Person,
    pub state_at: Option<String>,
    pub state_by: Option<Person>,
    pub conflict: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<Vec<ThreadItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<Option<()>>,
}

/// A repository record of a coordination space, as `repositories(spaceId)` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryItem {
    pub name: String,
    pub left: bool,
    pub ticket_link: Option<String>,
}

/// A moved goal's target, as RFC 0013's `Goal.movedTo` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MovedTo {
    pub key: Option<String>,
    pub title: Option<String>,
}

/// Where a moved goal came from, as RFC 0013's `Goal.movedFrom` has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MovedFrom {
    pub repository: String,
    pub key: String,
}

/// A goal as RFC 0013's `Goal` has it, with RFC 0014's `targetDate`, in the shape #616 (NXS-641)
/// gives it too. Until the store holds goal moves and contributors (NXS-640), `consumer`,
/// `movedTo` and `movedFrom` read `null` and `contributors` `[]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalItem {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub reached_when: Option<String>,
    pub target_date: Option<String>,
    pub status: &'static str,
    pub position: Option<u32>,
    pub status_at: Option<String>,
    pub status_by: Option<Person>,
    pub status_comment: Option<String>,
    pub owner: Option<Person>,
    pub consumer: Option<String>,
    pub contributors: Vec<String>,
    pub moved_to: Option<MovedTo>,
    pub moved_from: Option<MovedFrom>,
    pub conflict: bool,
}

/// A person of the board, as the tickets' board names one.
fn person(person: &nexus_flow_facade::Person) -> Person {
    Person {
        kind: match person.kind.as_str() {
            "member" => "member",
            "text" => "text",
            _ => "person",
        },
        name: person.name.clone(),
        role: person.role.clone(),
    }
}

fn thread_item(reply: &BoardReply) -> ThreadItem {
    ThreadItem {
        kind: reply.kind.as_str(),
        body: reply.body.clone(),
        side: reply.side.as_str(),
        author: person(&reply.author),
        at: reply.at.clone(),
    }
}

/// `entry` as `BoardEntry` has it, with its link on the relay `relay`'s site.
pub fn board_item(entry: &BoardEntry, relay: Option<&str>) -> BoardItem {
    BoardItem {
        key: entry.key.clone(),
        kind: entry.kind.as_str(),
        repository: entry.repository.name.clone(),
        pr: entry.pr,
        head: entry.head.clone(),
        first_head: entry.first_head.clone(),
        changed: entry.changed,
        ticket: entry.ticket.clone(),
        ticket_priority: entry.ticket_priority,
        url: entry.url.clone(),
        link: entry.link.clone(),
        entry_link: entry_link(relay, &entry.space, &entry.key),
        summary: entry.summary.clone(),
        goal: entry.goal.as_ref().map(|g| EntryGoalItem {
            key: g.key.clone(),
            title: g.title.clone(),
            position: g.position,
            target_date: g.target_date.clone(),
            space: g.space.as_str(),
            source: g.source.as_str(),
        }),
        priority: entry.priority,
        state: entry.state.as_str(),
        turn: entry.turn.map(|t| t.as_str()),
        shown: entry.shown,
        held: entry.held.as_ref().map(|h| HeldItem {
            reason: h.reason.as_str(),
            entries: h.entries.clone(),
        }),
        code: entry.code,
        expedite: entry.expedite,
        waiting_since: entry.waiting_since.clone(),
        replies: entry.replies,
        chat: entry.chat.clone(),
        created_at: entry.created_at.clone(),
        created_by: person(&entry.created_by),
        state_at: entry.state_at.clone(),
        state_by: entry.state_by.as_ref().map(person),
        conflict: entry.conflict,
        thread: None,
        check: None,
    }
}

/// `detail` as `boardEntry` answers it: the entry with its thread, and no check yet.
pub fn detailed_item(detail: &BoardDetail, relay: Option<&str>) -> BoardItem {
    BoardItem {
        thread: Some(detail.thread.iter().map(thread_item).collect()),
        check: Some(None),
        ..board_item(&detail.entry, relay)
    }
}

/// `goal` as RFC 0013's `Goal` has it, with `members` the space's members, which name who set its
/// status.
pub fn goal_item(goal: &Goal, members: &[Member]) -> GoalItem {
    GoalItem {
        key: goal.key.clone(),
        title: goal.title.clone(),
        description: goal.description.clone(),
        reached_when: goal.reached_when.clone(),
        target_date: goal.target_date.clone(),
        status: goal.status.as_str(),
        position: goal.position,
        status_at: goal.status_at.clone(),
        status_by: goal.status_by.as_deref().map(|id| member(id, members)),
        status_comment: goal.status_comment.clone(),
        owner: goal.owner.as_deref().map(|owner| author(owner, members)),
        consumer: None,
        contributors: Vec::new(),
        moved_to: None,
        moved_from: None,
        conflict: goal.conflict.unwrap_or(false),
    }
}

/// Makes the engine read from `space` first, and says whether it is a coordination space the
/// database holds.
async fn coordination(engine: &mut Engine, space: SpaceId) -> Result<bool, Error> {
    engine.read_space(space).await?;
    let kind = engine
        .listed_spaces()
        .await?
        .into_iter()
        .find(|listed| listed.space == space)
        .and_then(|listed| listed.kind);
    Ok(kind == Some(SpaceKind::Coordination))
}

/// What `board(spaceId, filter)` answers: the entries `filter` names in the board's order, as a
/// person's device sees them; none for a space that is no coordination space.
pub async fn board_of(
    engine: &mut Engine,
    space: SpaceId,
    filter: &BoardQuery,
    relay: Option<&str>,
) -> Result<Vec<BoardItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(Vec::new());
    }
    let seam = BoardFilter {
        held: filter.held,
        mine: false,
        all: filter.all,
        repository: filter.repository.clone(),
    };
    let entries = engine.board(None, &seam).await?;
    Ok(entries.iter().map(|e| board_item(e, relay)).collect())
}

/// What `boardEntry(spaceId, key)` answers: the entry with its thread, or `None` for one the
/// board does not hold and for a space that is no coordination space.
pub async fn board_entry_of(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
    relay: Option<&str>,
) -> Result<Option<BoardItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(None);
    }
    match engine.board_entry(key).await {
        Ok(detail) => Ok(Some(detailed_item(&detail, relay))),
        Err(Error::Board(BoardError::EntryNotFound { .. })) => Ok(None),
        Err(error) => Err(error),
    }
}

/// What `boardForTicket(spaceId, repository, ticket)` answers: the open entries that name the
/// ticket `ticket` of the repository named `repository`, in the board's order.
pub async fn board_for_ticket_of(
    engine: &mut Engine,
    space: SpaceId,
    repository: &str,
    ticket: &str,
    relay: Option<&str>,
) -> Result<Vec<BoardItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(Vec::new());
    }
    let entries = engine.board_for_ticket(repository, ticket).await?;
    Ok(entries.iter().map(|e| board_item(e, relay)).collect())
}

/// Runs `write` on the entry `key` of the coordination space `space` as a person's device, and
/// answers the entry as it now is, without its thread.
pub async fn board_write(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
    write: BoardWrite,
    relay: Option<&str>,
) -> Result<BoardItem, Error> {
    engine.read_space(space).await?;
    let detail = match write {
        BoardWrite::Done { comment } => engine.board_done(None, key, comment.as_deref()).await,
        BoardWrite::Reply { body } => engine.board_reply(None, key, &body).await,
        BoardWrite::Priority { priority, reason } => {
            engine
                .board_priority(None, key, priority, reason.as_deref())
                .await
        }
        BoardWrite::Reopen { reason } => engine.board_reopen(None, key, &reason).await,
        BoardWrite::Close { reason } => engine.board_close(None, key, &reason).await,
    }?;
    Ok(board_item(&detail.entry, relay))
}

/// What `repositories(spaceId)` answers: the repository records of the coordination space, in
/// name order, as `nxs repository list`; none for a space that is no coordination space.
pub async fn repositories_of(
    engine: &mut Engine,
    space: SpaceId,
) -> Result<Vec<RepositoryItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(Vec::new());
    }
    Ok(engine
        .repositories()
        .await?
        .into_iter()
        .map(|r| RepositoryItem {
            name: r.name,
            left: r.left,
            ticket_link: r.ticket_link,
        })
        .collect())
}

/// What `goals(spaceId)` answers: every goal of the coordination space as `nxs goal list --all`
/// gives them, the goals in focus in their order first, then the others by status and when it was
/// set; none for a space that is no coordination space, since a repository space holds no goals
/// until NXS-640.
pub async fn goals_of(engine: &mut Engine, space: SpaceId) -> Result<Vec<GoalItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(Vec::new());
    }
    let all = GoalFilter {
        all: true,
        ..GoalFilter::default()
    };
    let goals = engine.goals(&all).await?;
    let members = engine.members().await?;
    Ok(goals.iter().map(|g| goal_item(g, &members)).collect())
}

/// What `goal(spaceId, key)` answers: the goal, or `None` for one the space does not hold.
pub async fn goal_of(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
) -> Result<Option<GoalItem>, Error> {
    if !coordination(engine, space).await? {
        return Ok(None);
    }
    let goal = match engine.goal(key).await {
        Ok(detail) => detail.goal,
        Err(Error::Goal(GoalError::GoalNotFound { .. })) => return Ok(None),
        Err(error) => return Err(error),
    };
    let members = engine.members().await?;
    Ok(Some(goal_item(&goal, &members)))
}
