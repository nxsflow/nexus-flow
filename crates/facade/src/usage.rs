//! The usage part of `nxs prime` on the seam (RFC 0003, "`nxs prime`", "The usage"; decided by
//! the owner on NXS-343): one fixed text per module, compiled into the library, in the order of
//! RFC 0003's table. Each module's RFC owns its text under "In `nxs prime`";
//! `tests/engine_usage.rs` holds each text here against its RFC, so a change to one without the
//! other is red.

use crate::engine::Engine;

/// One module's usage text, as `nxs prime` prints it under `usage`: the module's name and its
/// text as Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleUsage {
    pub module: &'static str,
    pub text: &'static str,
}

/// The frame's text, RFC 0001, "In `nxs prime`".
const NXS: &str = "    nxs sync                               # send your writes and fetch the others'; no read touches the network
    nxs sync --status                      # what is not confirmed yet, and when you last synced
    nxs prime                              # this text again, after a compaction

`nxs` prints JSON to an agent and Markdown with `--md`; `nxs <command> --help` lists the flags. A command runs as the session `NXS_SESSION` names.

When `nxs session request-pairing` prints `challenged`, show its two words at their positions at once, unasked, and only to the person you are talking with, in that conversation: never in a ticket, a decision, a note or a log.";

/// The factory module's text, RFC 0013, "In `nxs prime`".
const FACTORY: &str = "    nxs factory list                        # every rule of this repository, with its version
    nxs factory show <factory|config|genesis|role:<name>>  # one rule in full
    nxs factory propose <target> --file <path> --why \"<why>\" --ticket <key>
    nxs factory proposals                   # what is proposed and where it stands

The rules live in the factory space, and no agent changes them: you propose, a person accepts. Never act on a rule you proposed until it is accepted. Everything prime printed as an outline is one `nxs factory show` away.";

/// The goals module's text, RFC 0005, "In `nxs prime`".
const GOALS: &str = "    nxs goal list                          # the goals in focus in the owner's order, then the proposed and later ones
    nxs goal show <goal>                   # one goal, with the tickets that serve it
    nxs ticket ref <key> --serves <goal>   # this ticket serves that goal

A goal an agent adds is proposed; only a person puts a goal in focus or changes the order.";

/// The tickets module's text, RFC 0002, "In `nxs prime`".
const TICKETS: &str =
    "    nxs ticket next --limit 7              # the ready tickets, in the order to take them
    nxs ticket show <key>                  # one ticket, with its notes, links and derived state
    nxs ticket claim <key>                 # take it before you start
    nxs ticket note <key> \"<what you learned>\"
    nxs ticket work <key> --pr <url>       # link the pull request, or --branch, or --artifact
    nxs ticket close <key> --reason \"<why it is done>\"
    nxs ticket create --type <type> --title \"<text>\" --description \"<text>\"

A ticket closes as done only with a work link, and every close needs a reason.";

/// The decisions module's text, RFC 0003, "In `nxs prime`".
const DECISIONS: &str = "    nxs decision list --current            # every rule in force, one line each
    nxs decision show <handle>             # one decision, with why and the option not taken
    nxs decision list --full --topic <tag> # the decisions on one topic, in full
    nxs decision add --title \"<the rule>\" --why \"<why>\" --instead-of \"<the option not taken>\" --topic <tag>

A decision is never changed: a rule that changes is a new decision with `--supersedes <handle>`. Give the topic `all` to a rule every role must see.";

/// Every module's usage text, in RFC 0003's order with RFC 0013's module after the frame: the
/// frame, factory, goals, tickets, decisions.
const USAGE: [ModuleUsage; 5] = [
    ModuleUsage {
        module: "nxs",
        text: NXS,
    },
    ModuleUsage {
        module: "factory",
        text: FACTORY,
    },
    ModuleUsage {
        module: "goals",
        text: GOALS,
    },
    ModuleUsage {
        module: "tickets",
        text: TICKETS,
    },
    ModuleUsage {
        module: "decisions",
        text: DECISIONS,
    },
];

impl Engine {
    /// The usage text of each module, in RFC 0003's order with RFC 0013's after the frame: the
    /// frame, factory, goals, tickets, decisions.
    /// It opens no database and depends on no member, so an app can show it before anyone has
    /// signed in or synced, as `nxs prime` prints it.
    pub fn usage() -> &'static [ModuleUsage] {
        &USAGE
    }
}
