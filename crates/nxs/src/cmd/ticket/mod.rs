//! `nxs ticket` (RFC 0002, "Commands, JSON and the seam"): one noun and a verb. `create` writes a
//! ticket through `Engine::ticket_create`, `update` changes one through `Engine::ticket_update`,
//! `claim`, `close` and `reopen` move one through its lifecycle ([`lifecycle`]), `archive` and
//! `unarchive` hide and show tickets with v1's cascades and print v1's batch result
//! ([`archive`]), `work` links work to one through `Engine::ticket_work`, `ref` refers from one
//! out of its space through `Engine::ticket_ref`, `show` reads one through `Engine::ticket`, and
//! each of them prints the ticket as one record ([`record`]); `branch` prints its branch name through
//! `Engine::ticket_branch` ([`branch`]); `history` prints its history through
//! `Engine::ticket_history` ([`history`]); `note` adds a note through
//! `Engine::ticket_note` and prints the note as `show` lists it; `list` lists tickets through
//! `Engine::tickets`, each with the first keys of the record, `mentioned-by` lists the tickets
//! that mention one the same way ([`mentioned_by`]), v1's lanes `next`, `ready`, `blocked`,
//! `deferred`, `closed`, `archived` and `recap` print them the same way ([`lanes`]), and so does
//! `search` through `Engine::ticket_search` ([`search`]).

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Options};

use crate::error::{CliError, Kind};
use crate::output::Format;
use crate::Outcome;

mod archive;
mod branch;
mod create;
mod history;
pub(crate) mod lanes;
mod lifecycle;
pub(crate) mod list;
mod mentioned_by;
mod note;
pub(crate) mod record;
mod ref_;
mod search;
mod show;
mod update;
mod work;

/// The verbs of `nxs ticket`.
#[derive(Debug, Subcommand)]
pub enum TicketCommand {
    /// Create a ticket and mint its key; `-` reads the whole ticket as JSON from stdin.
    Create(Box<create::CreateArgs>),
    /// Change a ticket's fields with --set and its relations with the add and remove flags, in
    /// one change; `-` reads the fields to set as JSON from stdin.
    Update(Box<update::UpdateArgs>),
    /// Take a ticket: set it in_progress, held by the member nxs runs as or by --assignee.
    Claim(lifecycle::ClaimArgs),
    /// Close a ticket with a reason and a resolution, done by default; done needs a work link,
    /// replaced the ticket that carries the work on.
    Close(lifecycle::CloseArgs),
    /// Open a closed ticket again, with the reason as a note; its work links stay.
    Reopen(lifecycle::ReopenArgs),
    /// Archive closed tickets: each with its whole subtree, only when all of it is closed.
    Archive(archive::ArchiveArgs),
    /// Unarchive archived tickets: each with the archived tickets above it, not its children.
    Unarchive(archive::ArchiveArgs),
    /// Add a note to a ticket; `-` reads its text from stdin. A note is never changed.
    Note(note::NoteArgs),
    /// List tickets, narrowed by the filters given, in key order or ranked, whole or by pages.
    List(Box<list::ListArgs>),
    /// The tickets that mention one, by key or object id, archived ones included, narrowed by
    /// v1's filters of mention by.
    MentionedBy(Box<mentioned_by::MentionedByArgs>),
    /// Show one ticket, by key or object id.
    Show(show::ShowArgs),
    /// Print a ticket's branch name: its key, a hyphen, and a slug of its title.
    Branch(branch::BranchArgs),
    /// A ticket's history: a moved ticket's v1 ops from its migration records, oldest first;
    /// the changes made in v2 wait for R6.
    History(history::HistoryArgs),
    /// The work to take up now: the claimed tickets that can close, each started epic with its
    /// open children, then the ready rest, in the order of priority, type, due date and key.
    Next(Box<lanes::NextArgs>),
    /// The open tickets nothing blocks or defers, in the next order.
    Ready(lanes::AtArgs),
    /// The open tickets an unresolved dependency or a cycle blocks, in the next order.
    Blocked(lanes::SortArgs),
    /// The open, unblocked tickets deferred to a later time, the soonest first.
    Deferred(lanes::AtArgs),
    /// The closed tickets that are not archived, the newest close first.
    Closed(lanes::SortArgs),
    /// The archived tickets, of any status, the newest archive first.
    Archived(lanes::SortArgs),
    /// The newest closes, archived tickets included: the ten newest unless --limit says
    /// otherwise.
    Recap(lanes::RecapArgs),
    /// Link a PR, a branch or an artifact to a ticket, or update the link with the same URL or
    /// branch.
    Work(work::WorkArgs),
    /// Name a goal a ticket serves, or cite another repository's ticket from it, or remove the
    /// reference.
    Ref(ref_::RefArgs),
    /// Find the tickets whose title, description, design, acceptance criteria or notes hold a
    /// text, ignoring case: the ready and claimed ones first, then the blocked, the deferred and
    /// the closed ones.
    Search(search::SearchArgs),
}

/// Runs `nxs ticket <verb>` in `dir`, with `stdin` for what `create`, `update`, `close` and
/// `note` read from it.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: TicketCommand,
    format: Format,
    stdin: &mut dyn Read,
) -> Outcome {
    let printed = match command {
        TicketCommand::Create(args) => create::run(dir, options, *args, stdin).map(|c| match c {
            create::Created::Key(key) => format!("{key}\n"),
            create::Created::Ticket(record) => format.render(&*record),
        }),
        TicketCommand::Update(args) => {
            update::run(dir, options, *args, stdin).map(|r| format.render(&r))
        }
        TicketCommand::Claim(args) => {
            lifecycle::claim(dir, options, args).map(|r| format.render(&r))
        }
        TicketCommand::Close(args) => {
            lifecycle::close(dir, options, args, stdin).map(|r| format.render(&r))
        }
        TicketCommand::Reopen(args) => {
            lifecycle::reopen(dir, options, args).map(|r| format.render(&r))
        }
        TicketCommand::Archive(args) => {
            archive::archive(dir, options, args).map(|p| format.render(&p))
        }
        TicketCommand::Unarchive(args) => {
            archive::unarchive(dir, options, args).map(|p| format.render(&p))
        }
        TicketCommand::Note(args) => {
            note::run(dir, options, args, stdin).map(|n| format.render(&n))
        }
        TicketCommand::List(args) => list::run(dir, options, *args).map(|l| format.render(&l)),
        TicketCommand::MentionedBy(args) => {
            mentioned_by::run(dir, options, *args).map(|l| format.render(&l))
        }
        TicketCommand::Show(args) => show::run(dir, options, args).map(|r| format.render(&r)),
        TicketCommand::Branch(args) => branch::run(dir, options, args).map(|b| format.render(&b)),
        TicketCommand::History(args) => history::run(dir, options, args).map(|h| format.render(&h)),
        TicketCommand::Next(args) => lanes::run(dir, options, lanes::Lane::Next(*args))
            .map(|l| format.render(&list::Next(l))),
        TicketCommand::Ready(args) => lane(dir, options, lanes::Lane::Ready(args), format),
        TicketCommand::Blocked(args) => lane(dir, options, lanes::Lane::Blocked(args), format),
        TicketCommand::Deferred(args) => lane(dir, options, lanes::Lane::Deferred(args), format),
        TicketCommand::Closed(args) => lane(dir, options, lanes::Lane::Closed(args), format),
        TicketCommand::Archived(args) => lane(dir, options, lanes::Lane::Archived(args), format),
        TicketCommand::Recap(args) => lane(dir, options, lanes::Lane::Recap(args), format),
        TicketCommand::Work(args) => work::run(dir, options, args).map(|r| format.render(&r)),
        TicketCommand::Ref(args) => ref_::run(dir, options, args).map(|r| format.render(&r)),
        TicketCommand::Search(args) => search::run(dir, options, args).map(|l| format.render(&l)),
    };
    match printed {
        Ok(stdout) => Outcome {
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
            code: 0,
        },
        Err(e) => e.outcome(format),
    }
}

/// The lane `lane`, rendered in `format`.
fn lane(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    lane: lanes::Lane,
    format: Format,
) -> Result<String, CliError> {
    lanes::run(dir, options, lane).map(|l| format.render(&l))
}

/// All of stdin, as UTF-8 text.
fn read_stdin(stdin: &mut dyn Read) -> Result<String, CliError> {
    let mut text = String::new();
    stdin.read_to_string(&mut text).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("stdin cannot be read as UTF-8 text: {e}"),
    })?;
    Ok(text)
}
