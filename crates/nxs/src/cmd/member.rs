//! `nxs member add <invitation> --role <role> [--ticket <ref>] [--tag <tag>] [--fingerprint
//! <fingerprint>]`, `nxs member remove <member>`, `nxs member retag <member> <tag>`, `nxs member
//! pair <request>`, `nxs member list` and `nxs member requests` (RFC 0001, "Members", "The role record", "Adding another
//! developer's device", "Starting pm", "Public surfaces this RFC brings"; RFC 0002, "Ticket ids"),
//! through the seam's `Engine::member_add`, `member_remove`, `member_retag`, `member_pair` and
//! `members`.
//!
//! `list` prints every current member of the repository space, in member-id order, as an object
//! with `member`, `kind`, `role`, `ticket`, `parent`, `tag`, `tag_shared`, `account` and
//! `account_identity`; `add`, `remove` and `retag` print the member they changed as the same
//! object. `account_identity` is the 64 hex digits a relay's allowlist admits the account by, on
//! the members of this device's own account, and `null` on another's (NXS-294). A ticket is written
//! `<space id>/<object id>`. `add` with the invitation of a member already in the repository
//! space, with the same role, adds it to the spaces it is missing from, with its tag (NXS-652).
//! `pair` pairs a pm session into this device's account as an agent and
//! prints `response`, which pm completes its pairing with; pm joins no space by it.

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::{DataDirError, Engine, Member, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

mod pretty;
pub mod requests;

/// The verbs of `nxs member`.
#[derive(Debug, Subcommand)]
pub enum MemberCommand {
    /// Add a member from its invitation, with its role record. A member already in the
    /// repository space with the same role is added to the spaces it is missing from, such as a
    /// coordination space joined after pm was added.
    Add(AddArgs),
    /// Remove a member, by its id, from the repository's spaces.
    Remove(RemoveArgs),
    /// Give a member, by its id, a new ticket tag; keys already written keep theirs.
    Retag(RetagArgs),
    /// Pair a pm session into this device's account as an agent, and print the response.
    Pair(PairArgs),
    /// List the repository space's members with their role records.
    List,
    /// Show the account's pairing requests, and accept or decline one in a terminal.
    Requests(requests::RequestsArgs),
}

/// The arguments of `nxs member add`.
#[derive(Debug, Args)]
pub struct AddArgs {
    /// The invitation the new member printed (`ncdb-invite-…`).
    invitation: String,
    /// The member's role: owner, developer, app, migration, or a session's role (pm, coder, …),
    /// which names its file factory/roles/<role>.md.
    #[arg(long)]
    role: String,
    /// The ticket a session was started on, as <space id>/<object id>.
    #[arg(long, value_name = "ref")]
    ticket: Option<String>,
    /// The member's ticket tag, a letter then a letter or a digit; a free one when left out.
    #[arg(long)]
    tag: Option<String>,
    /// The fingerprint of the invitation's account, which you compared with the other developer
    /// by a second channel; needed to add a member of an account this device does not know.
    #[arg(long)]
    fingerprint: Option<String>,
}

/// The arguments of `nxs member remove`.
#[derive(Debug, Args)]
pub struct RemoveArgs {
    /// The member's id, 64 hex digits, as `nxs member list` prints it.
    member: String,
}

/// The arguments of `nxs member retag`.
#[derive(Debug, Args)]
pub struct RetagArgs {
    /// The member's id, 64 hex digits, as `nxs member list` prints it.
    member: String,
    /// The new tag, a letter then a letter or a digit.
    tag: String,
}

/// The arguments of `nxs member pair`.
#[derive(Debug, Args)]
pub struct PairArgs {
    /// The pairing request pm's session printed (`ncdb-invite-…`).
    request: String,
}

/// A member as `nxs member` prints it.
#[derive(Debug, Serialize)]
pub struct Row {
    member: String,
    kind: &'static str,
    role: Option<String>,
    ticket: Option<String>,
    parent: Option<String>,
    tag: Option<String>,
    tag_shared: bool,
    account: String,
    account_identity: Option<String>,
    /// The key of the member's ticket, such as `NXS-323`, when this repository's space holds it;
    /// only the pretty view shows it.
    #[serde(skip)]
    ticket_key: Option<String>,
}

/// A member `add`, `remove` or `retag` changed, and which of them changed it.
#[derive(Debug, Serialize)]
pub struct Changed {
    #[serde(flatten)]
    row: Row,
    /// For `remove` run as pm: whether the broker revoked the session grant pm confirmed for
    /// the member (RFC 0011; NXS-463); absent when pm holds none for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    session_revoked: Option<bool>,
    /// For `add` with a role that gets an ad-hoc space: the copies of the rules pm wrote there,
    /// or why it wrote none and what to run (RFC 0013, "How a role session reads its rules").
    #[serde(skip_serializing_if = "Option::is_none")]
    copies: Option<SessionCopies>,
    #[serde(skip)]
    verb: Verb,
}

/// The copies `nxs member add` writes into the space of the session it added. A copy that fails
/// leaves the session added, and says what to run.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum SessionCopies {
    Written {
        written: Vec<crate::cmd::factory_copies::Copy>,
    },
    Refused {
        error: Refusal,
        run: &'static str,
    },
}

/// Why `nxs member add` wrote no copies, as an error prints it.
#[derive(Debug, Serialize)]
pub struct Refusal {
    kind: &'static str,
    msg: String,
}

/// What to run once a refused copy can be written.
const REFRESH: &str = "nxs factory copies --refresh";

/// The copies of the session `member` that `engine` writes once it added it; `None` when the
/// session got no ad-hoc space.
fn session_copies(engine: &Engine, member: &str) -> Option<SessionCopies> {
    match block_on(engine.factory_session_copies(member)) {
        Ok(None) => None,
        Ok(Some(written)) => Some(SessionCopies::Written {
            written: written.into_iter().map(Into::into).collect(),
        }),
        Err(e) => {
            let e = CliError::from(e);
            Some(SessionCopies::Refused {
                error: Refusal {
                    kind: e.kind.as_str(),
                    msg: e.msg,
                },
                run: REFRESH,
            })
        }
    }
}

/// The verb that changed a member.
#[derive(Debug, Clone, Copy)]
enum Verb {
    Add,
    Remove,
    Retag,
}

impl Verb {
    fn with(self, row: Row) -> Changed {
        Changed {
            row,
            session_revoked: None,
            copies: None,
            verb: self,
        }
    }
}

/// What `nxs member` prints: one member for `add`, `remove` and `retag`, every member for
/// `list`, and the response for `pair`.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    One(Changed),
    All(Vec<Row>),
    Paired { response: String },
    Requests(requests::Printed),
}

/// Runs `nxs member <verb>` in `dir`; `requests` asks the person through `ask`, and follows the
/// requests through the relay function `host` serves on a device signed in to manufakt.io.
pub fn run(
    dir: &Path,
    host: &std::sync::Arc<dyn crate::manufaktio::Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: MemberCommand,
    ask: crate::cmd::session::Ask<'_>,
) -> Result<Printed, CliError> {
    if let MemberCommand::Requests(args) = command {
        return requests::run(dir, host, options, args, ask).map(Printed::Requests);
    }
    // A session's engine opens without the device's options; pm's session reads its own folder
    // through them to revoke the session grant of a member it removes.
    let in_session = std::env::var_os("NXS_SESSION").is_some_and(|v| !v.is_empty());
    let (engine, options_for_revocation) = if in_session {
        let options = options().ok();
        (block_on(Engine::open(dir))?, options)
    } else {
        (crate::run_as::engine(dir, options)?, None)
    };
    Ok(match command {
        MemberCommand::Add(args) => {
            let added = block_on(engine.member_add(
                &args.invitation,
                &args.role,
                args.ticket.as_deref(),
                args.tag.as_deref(),
                args.fingerprint.as_deref(),
            ))?;
            let copies = session_copies(&engine, &added.member);
            Printed::One(Changed {
                copies,
                ..Verb::Add.with(added.into())
            })
        }
        MemberCommand::Remove(args) => {
            let removed = block_on(engine.member_remove(&args.member))?;
            // The removal stands whatever the broker answers: a revocation that fails is reported.
            let session_revoked = options_for_revocation.as_ref().and_then(|options| {
                crate::cmd::sign_in_grant::revoke_member(host.as_ref(), options, &args.member)
            });
            Printed::One(Changed {
                session_revoked,
                ..Verb::Remove.with(removed.into())
            })
        }
        MemberCommand::Retag(args) => Printed::One(
            Verb::Retag.with(block_on(engine.member_retag(&args.member, &args.tag))?.into()),
        ),
        MemberCommand::Pair(args) => Printed::Paired {
            response: block_on(engine.member_pair(&args.request))?,
        },
        MemberCommand::Requests(_) => unreachable!("answered above"),
        MemberCommand::List => Printed::All(
            block_on(engine.members())?
                .into_iter()
                .map(|member| Row::from(member).keyed(&engine))
                .collect(),
        ),
    })
}

impl Row {
    /// The row with the key of its ticket, when the repository's space holds the ticket.
    fn keyed(mut self, engine: &Engine) -> Row {
        let object = self.ticket.as_deref().and_then(|t| t.rsplit('/').next());
        self.ticket_key = object
            .and_then(|object| block_on(engine.ticket(object)).ok())
            .map(|ticket| ticket.key);
        self
    }
}

impl From<Member> for Row {
    fn from(member: Member) -> Self {
        Row {
            member: member.member,
            kind: member.kind.as_str(),
            role: member.role,
            ticket: member.ticket.map(|t| t.to_string()),
            parent: member.parent,
            tag: member.tag,
            tag_shared: member.tag_shared,
            account: member.account,
            account_identity: member.account_identity,
            ticket_key: None,
        }
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        let rows = match self {
            Printed::One(changed) => std::slice::from_ref(&changed.row),
            Printed::All(rows) => rows.as_slice(),
            Printed::Requests(requests) => return requests.markdown(),
            Printed::Paired { response } => {
                return format!(
                    "- response `{response}`\n\nHand the response to pm, which completes its pairing with `nxs session complete-pairing`.\n"
                )
            }
        };
        let mut text = String::from(
            "| member | kind | role | ticket | parent | tag | tag_shared | account | account_identity |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        for row in rows {
            let cell = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_owned());
            text.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                row.member,
                row.kind,
                cell(&row.role),
                cell(&row.ticket),
                cell(&row.parent),
                cell(&row.tag),
                row.tag_shared,
                row.account,
                cell(&row.account_identity)
            ));
        }
        if let Printed::One(changed) = self {
            text.push_str(match changed.session_revoked {
                Some(true) => "\n- the session grant pm confirmed for this member is revoked\n",
                Some(false) => "\n- the session grant pm confirmed for this member could not be revoked at the broker; it ends with pm's grant, or the person revokes it on the broker's agents page\n",
                None if matches!(changed.verb, Verb::Remove)
                    && matches!(changed.row.kind, "agent" | "subAgent") =>
                {
                    "\n- nothing was revoked at the broker: this pm holds no session grant for the member, so the session's sign-in lasts until 12 hours without a refresh or until pm's grant ends\n"
                }
                None => "",
            });
            match &changed.copies {
                Some(SessionCopies::Written { written }) => text.push_str(&format!(
                    "\n- pm wrote {} copies of the rules into the session's space\n",
                    written.len()
                )),
                Some(SessionCopies::Refused { error, run }) => text.push_str(&format!(
                    "\n- no copies of the rules were written into the session's space: {}; run {run} once it can\n",
                    error.msg
                )),
                None => {}
            }
        }
        text
    }

    fn pretty(&self, style: &Style) -> String {
        pretty::printed(self, style)
    }
}

#[cfg(test)]
mod tests;
