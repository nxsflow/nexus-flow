//! What a ticket is written from and read as (RFC 0002, "The ticket", "Commands, JSON and the
//! seam"): [`NewTicket`] holds what the writer of `nxs ticket create` gives, [`Ticket`] a ticket
//! as `nxs ticket show` prints it, its fields the record's JSON keys; [`NewNote`] what the
//! writer of `nxs ticket note` gives; [`TicketClose`] what the writer of `nxs ticket close` gives.

/// A ticket to create, as the writer gives it. The key, `createdBy`, `updatedBy` and the
/// timestamps are not here: `create` writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTicket {
    /// One of `epic`, `bug`, `feature`, `chore`, `decision` and `question`.
    pub kind: String,
    /// One line.
    pub title: String,
    pub description: String,
    /// `P0` to `P4`, or the ordinal `0` to `4`; not set when `None`.
    pub priority: Option<String>,
    pub design: Option<String>,
    /// The acceptance criteria, `--dod`.
    pub completion_criterion: Option<String>,
    /// RFC 3339.
    pub due: Option<String>,
    /// RFC 3339.
    pub defer_until: Option<String>,
    /// The epic it belongs to, by key or object id.
    pub parent: Option<String>,
    /// The tickets that block it, each by key or object id.
    pub depends_on: Vec<String>,
    pub labels: Vec<String>,
    /// `member:<member id>` or `account:<account fingerprint>`.
    pub assignee: Option<String>,
}

/// A change to a ticket, as the writer of `nxs ticket update` gives it: the fields `--set` names,
/// each with its value, and the keys and labels the relation flags add and remove. An empty value
/// clears an optional field. The fields `nxs` writes itself are not settable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketUpdate {
    /// `(field, value)`, in the order given; the field by its JSON name or an alias of `create`'s
    /// flags (`defer`, `dod`).
    pub set: Vec<(String, String)>,
    /// Tickets it comes to depend on, each by key or object id.
    pub add_dep: Vec<String>,
    pub remove_dep: Vec<String>,
    /// Tickets it comes to contribute to.
    pub add_contributes: Vec<String>,
    pub remove_contributes: Vec<String>,
    /// Tickets it comes to mention.
    pub add_mention: Vec<String>,
    pub remove_mention: Vec<String>,
    pub add_label: Vec<String>,
    pub remove_label: Vec<String>,
}

/// A close, as the writer of `nxs ticket close` gives it (RFC 0002, "Statuses, closing and
/// reopening"): a reason for every close, and a resolution, `done` when `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketClose {
    /// Why it is closed, kept as its closing comment; never blank.
    pub reason: String,
    /// `done`, `canceled` or `replaced`; `done` when `None`.
    pub resolution: Option<String>,
    /// For `replaced`: the ticket that carries the work on, by key or object id.
    pub replaced_by: Option<String>,
}

/// A work link to add to a ticket, or to update, as the writer of `nxs ticket work` gives it
/// (RFC 0002, "Work links"): exactly one of a PR, a branch alone, or an artifact.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewWork {
    /// The PR's URL.
    pub pr: Option<String>,
    /// The branch name: of the PR, or the branch linked alone.
    pub branch: Option<String>,
    /// The artifact's URL.
    pub artifact: Option<String>,
    /// For a PR: `open`, `merged` or `closed`.
    pub state: Option<String>,
    /// For a PR: the commit on the base branch, as hex digits.
    pub commit: Option<String>,
}

/// A reference to add to a ticket, or to remove from it, as the writer of `nxs ticket ref` gives
/// it (RFC 0002, "References out of the space").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewReference {
    /// `cites` or `serves`.
    pub kind: String,
    /// For `cites`, `<space id>/<object id>`, or a key of a ticket in another space the member
    /// holds; for `serves`, a goal's key or object id in the coordination space.
    pub target: String,
    /// The target's readable name; `nxs` writes one itself when the target resolves and none is
    /// given.
    pub label: Option<String>,
    /// Remove the ticket's reference of this kind to this target instead of adding it.
    pub remove: bool,
}

/// A ticket as `nxs ticket show` prints it (RFC 0002, "Commands, JSON and the seam"). Of the
/// derived state, `ready`, `blocked`, `deferred`, `done`, `on_main` and the flags are computed on
/// read, and so are `focus`, `dependents` and each reference's state; the other reverse edges are
/// empty until later tickets write and read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// The object id, 32 lowercase hex digits.
    pub id: String,
    /// The key as `nxs` shows it: with `~` and the first digits of the object id when another
    /// ticket holds the same key.
    pub key: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub resolution: Option<String>,
    /// The ordinal 0 to 4.
    pub priority: Option<i64>,
    pub assignee: Option<Holder>,
    /// The parent epic's key.
    pub parent: Option<String>,
    /// In byte order.
    pub labels: Vec<String>,
    pub due: Option<String>,
    pub defer_until: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub closed_at: Option<String>,
    pub archived_at: Option<String>,
    /// The request it serves or waits for (RFC 0009).
    pub request: Option<TicketRequest>,
    pub derived: Derived,
    pub description: String,
    pub design: String,
    pub completion_criterion: String,
    pub closing_comment: Option<String>,
    /// The key of the ticket that replaced it.
    pub replaced_by: Option<String>,
    /// The keys of the tickets it replaced.
    pub replaces: Vec<String>,
    /// The tickets it depends on, in key order.
    pub deps: Vec<Edge>,
    /// The tickets that depend on it.
    pub dependents: Vec<Edge>,
    /// The keys of its children, in key order.
    pub children: Vec<String>,
    pub contributes_to: Vec<String>,
    pub mentions: Vec<String>,
    pub mentioned_by: Vec<String>,
    /// Oldest first.
    pub notes: Vec<Note>,
    pub work: Vec<WorkLink>,
    pub references: Vec<Reference>,
}

/// Who holds a ticket (RFC 0002, "Who holds a ticket").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// `member`, `person` or `text`.
    pub kind: String,
    /// The member id, the account fingerprint, or the text as written.
    pub id: String,
    /// The member's role from its `spaceMember` record, `owner` for the owner's account, `None`
    /// for text and for anyone else.
    pub role: Option<String>,
}

/// The request a ticket serves or waits for (RFC 0009, "From a request to tickets"). A reader
/// that does not hold the request, such as a role session, knows only its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketRequest {
    /// The request's object id.
    pub id: String,
    /// Its key; `None` for a reader that does not hold it.
    pub key: Option<String>,
    /// `serves` when the request is addressed to the ticket's repository, `waits` otherwise;
    /// `None` for a reader that does not hold it.
    pub relation: Option<String>,
    /// Its status; `None` for a reader that does not hold it.
    pub status: Option<String>,
}

/// A ticket's derived state (RFC 0002, "Derived state"), computed on read; `None` while it is
/// not known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Derived {
    pub ready: Option<bool>,
    pub blocked: Option<bool>,
    pub deferred: Option<bool>,
    pub done: Option<bool>,
    pub on_main: Option<bool>,
    /// Its focus (RFC 0005, "Ranking"); `None` for a reader without a copy of the coordination
    /// space.
    pub focus: Option<Focus>,
    /// The goal in focus it ranks by: the first in the order among those it serves or inherits.
    pub focus_goal: Option<FocusGoal>,
    pub flags: Vec<String>,
}

/// Whether a ticket serves a goal in focus (RFC 0005, "Ranking").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Focus {
    /// It serves a goal in focus.
    Direct,
    /// Its epic is in focus, or it is an unresolved dependency of a ticket in focus.
    Inherited,
    /// Neither.
    None,
}

impl Focus {
    /// The focus as a ticket's JSON prints it: `direct`, `inherited` or `none`.
    pub fn as_str(self) -> &'static str {
        match self {
            Focus::Direct => "direct",
            Focus::Inherited => "inherited",
            Focus::None => "none",
        }
    }
}

/// The goal in focus a ticket ranks by (RFC 0005, "Ranking").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusGoal {
    pub id: String,
    pub key: String,
    pub title: String,
    pub position: i64,
}

/// Another ticket, as `deps` and `dependents` list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub key: String,
    pub status: String,
    pub done: Option<bool>,
    pub on_main: Option<bool>,
}

/// A note to add to a ticket, as the writer gives it. `createdAt` and `createdBy` are not here:
/// `note` writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewNote {
    /// The ticket, by key or object id.
    pub ticket: String,
    /// The text, Markdown.
    pub body: String,
    /// The object id of the note it answers, a note of the same ticket.
    pub reply_to: Option<String>,
}

/// A note on a ticket (RFC 0002, "Notes"), as `show` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: String,
    pub body: String,
    pub reply_to: Option<String>,
    pub created_at: Option<String>,
    pub created_by: Option<String>,
}

/// A PR, branch or artifact linked to a ticket (RFC 0002, "Work links").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkLink {
    pub kind: String,
    pub url: Option<String>,
    pub branch: Option<String>,
    pub state: Option<String>,
    pub commit: Option<String>,
    pub on_main: Option<bool>,
    pub created_at: Option<String>,
}

/// A reference from a ticket out of its space (RFC 0002, "References out of the space").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub kind: String,
    pub space: String,
    pub id: String,
    pub label: Option<String>,
    pub state: String,
    /// What a reference to a goal adds, for the kinds `serves` and `proposed`; `None` for a
    /// reference to a ticket (RFC 0005, "Public surfaces this RFC brings").
    pub goal: Option<GoalReference>,
}

/// What a reference to a goal shows beside its state (RFC 0005, "A ticket serves a goal").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalReference {
    /// The goal's status, `None` for a reader who cannot resolve the goal.
    pub status: Option<String>,
    /// Whether the goal's space is the coordination space `nexus-flow.toml` names; a goal of any
    /// other coordination space never counts for focus.
    pub current: bool,
}

/// What `nxs ticket list` and the lanes ask for (RFC 0002, "Commands, JSON and the seam"): the
/// lane, the filters, which combine, the order and the page. A deleted ticket is never listed,
/// and an archived one only in the lanes `archived` and `recap`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketQuery {
    /// The lane: `next`, `ready`, `blocked`, `deferred`, `closed`, `archived` or `recap`; `None`
    /// is `list`, every unarchived ticket.
    pub lane: Option<String>,
    /// The time `ready`, `deferred` and `next` are read at, RFC 3339; now when `None`.
    pub now: Option<String>,
    /// For `recap`: only the tickets closed at this time or later, RFC 3339.
    pub since: Option<String>,
    /// Only this status: `open`, `in_progress` or `closed`; every status when `None`.
    pub status: Option<String>,
    /// Only these types, as alternatives; every type when empty.
    pub types: Vec<String>,
    /// Only the children of this epic, by key or object id (`--in`).
    pub within: Option<String>,
    /// Only the tickets carrying this label.
    pub label: Option<String>,
    /// Only the tickets that mention this one, by key or object id (`nxs ticket mentioned-by`);
    /// without a lane, archived tickets are listed too, as v1's `mention by` listed them.
    pub mentioning: Option<String>,
    /// Only the tickets this identity holds, as the ticket stores it, such as `member:<id>`.
    pub assignee: Option<String>,
    /// Only the tickets whose `focus` is `direct` or `inherited`, in the order of their goals
    /// (RFC 0005, "Ranking"); refused for a reader without a copy of the coordination space.
    pub focus: bool,
    /// Only the tickets with a `serves` reference to this goal, by key or object id in the
    /// coordination space.
    pub goal: Option<String>,
    /// Only the owner's queue: the questions whose status is `open`, and the tickets whose status
    /// is `open` and that the owner's account holds (RFC 0002, "Questions to the owner"; `open` as
    /// v1's status filter reads it, the owner, NEX-256).
    pub owner: bool,
    /// The order: for `list`, `id`, key order, when `None`, or `rank`, the order of `next`; for
    /// a lane, the sorts v1 took for it, its default when `None`.
    pub sort: Option<String>,
    /// At most this many tickets.
    pub limit: Option<usize>,
    /// Hand out a token for the page after this one; needs a `limit` of at least 1.
    pub paginate: bool,
    /// The token a previous page handed out; needs `paginate`.
    pub token: Option<String>,
    /// Also give each ticket the fields a board shows from `show`, as `show` reads them: its
    /// `description`, `design`, `completion_criterion`, `closing_comment`, `deps`, `dependents`,
    /// `contributes_to` and `notes`, from the same walk over the space's tickets (NXS-526). The other fields `show`
    /// adds stay empty.
    pub details: bool,
}

/// One page of what a [`TicketQuery`] lists, as v1's `NextPage` is (the owner, NEX-256).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NextPage {
    /// The tickets of the page, in the query's order, each with the fields of `list` and its
    /// derived state; the fields `show` adds are empty but for those the query's `details` asks
    /// for.
    pub items: Vec<Ticket>,
    /// How many tickets the whole list holds.
    pub total: usize,
    /// The position of the page's first ticket in the whole list: `0` for every first page, and
    /// for every answer that does not paginate.
    pub start: usize,
    /// The token of the next page; `None` on the last page and without `paginate`.
    pub next_token: Option<String>,
    /// The token given no longer answered, because the list changed since or the token is none
    /// this query handed out, so this is the first page of the list as it is now.
    pub restarted: bool,
}
