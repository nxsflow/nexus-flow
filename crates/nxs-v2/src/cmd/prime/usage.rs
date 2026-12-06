//! The usage part of `nxs prime` (RFC 0003, "`nxs prime`", "The usage"): one fixed text per
//! module, compiled into the binary, in the order of RFC 0003's table. Each module's RFC owns its
//! text under "In `nxs prime`"; `tests/prime_usage.rs` holds each text here against its RFC, so
//! a change to one without the other is red.

use serde::Serialize;

use crate::output::Style;

/// One module's usage text: `{module, text}`, the text as Markdown.
#[derive(Debug, Serialize)]
pub struct ModuleUsage {
    pub module: &'static str,
    pub text: &'static str,
}

/// The frame's text, RFC 0001, "In `nxs prime`".
const NXS: &str = "    nxs sync                               # send your writes and fetch the others'; no read touches the network
    nxs sync --status                      # what is not confirmed yet, and when you last synced
    nxs prime                              # this text again, after a compaction

`nxs` prints JSON to an agent and Markdown with `--md`; `nxs <command> --help` lists the flags. A command runs as the session `NXS_SESSION` names.";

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

/// Every module's usage text, in RFC 0003's order: the frame, goals, tickets, decisions.
pub const USAGE: [ModuleUsage; 4] = [
    ModuleUsage {
        module: "nxs",
        text: NXS,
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

/// "# Using nxs", then one H2 per module with its text, and a blank line before the next part.
pub fn markdown(usage: &[ModuleUsage]) -> String {
    let mut text = String::from("# Using nxs\n\n");
    for module in usage {
        text.push_str(&format!("## {}\n\n{}\n\n", module.module, module.text));
    }
    text
}

/// "Using nxs" as a screen's title, then each module's name in bold over its text, and a blank
/// line before the next part.
pub fn pretty(usage: &[ModuleUsage], style: &Style) -> String {
    let mut text = format!("{}\n\n", style.title("Using nxs"));
    for module in usage {
        text.push_str(&format!(
            "{}\n{}\n\n",
            style.key(module.module),
            module.text
        ));
    }
    text
}
