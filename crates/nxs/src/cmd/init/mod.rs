//! `nxs init` (RFC 0001, "Creating and finding a space"): gives the repository its space through
//! the seam's `init`, which ends with the factory's install and GENESIS's create (RFC 0006, RFC
//! 0004), and prints what it did to the space, followed by the two installs' reports as `nxs
//! factory install` and `nxs genesis create` print them (NEX-243). It names the identity of the
//! device's account, which a relay's allowlist admits it by (NXS-294), and the files only v1
//! writes into the tree, in a checkout of a v1 repository without `.nxs/` (NXS-290), and what it
//! did to `AGENTS.md` and `CLAUDE.md` (NXS-338).

use std::path::Path;

use nexus_flow_facade::install::agents_md::{AgentsMd, ClaudeMd};
use nexus_flow_facade::{init_with, DataDirError, Init as Report, Options, SyncMode};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::factory::{Install, SpaceInstall};
use crate::cmd::genesis::{refused_unless_written, Create};
use crate::error::CliError;
use crate::output::{Format, Render, Style};
use crate::Outcome;

pub(crate) mod checklist;

use checklist::{short, Mark, Row};

/// What `nxs init` prints.
#[derive(Debug, Serialize)]
pub struct Init {
    /// The repository space's id, as `nexus-flow.toml` names it.
    space: String,
    /// Whether this run created the space; `false` when the file already named one.
    created: bool,
    /// Whether this device holds the space; `false` until `nxs sync` gets a space the file names
    /// that this device never held.
    held: bool,
    /// How the space syncs: `island` while no relay is set, `relay` once one is.
    sync: &'static str,
    /// Whether the root holds a v1 workspace, `.nxs/`, which was left as it was.
    v1_workspace: bool,
    /// The files only v1 writes into the tree that the root holds, as paths relative to it
    /// (RFC 0008); empty in a repository that never used v1.
    v1_markers: Vec<String>,
    /// The identity of the device's account, 64 lowercase hex digits, by which a relay's
    /// allowlist admits it; `null` while the device waits to be paired.
    account_identity: Option<String>,
    /// What `nxs init` did to `AGENTS.md`: `added` the `nxs prime` line, or found it `present`.
    agents_md: &'static str,
    /// What `nxs init` did to `CLAUDE.md`: `added` `@AGENTS.md`, `created` the file with it, or
    /// found it `present`.
    claude_md: &'static str,
    /// What the factory's install into the factory space did, as `nxs factory install` prints
    /// it; empty when the factory space is not held yet.
    factory_space: SpaceInstall,
    /// What the factory's install into `factory/` did, which `nxs prime` reads until it reads the
    /// factory space.
    factory: Install,
    /// What GENESIS's create did, as `nxs genesis create` prints it.
    genesis: Create,
}

/// Runs `nxs init` in `dir`, printed in `format`. A GENESIS git still tracks is not written: the
/// record goes to stdout as always, the error naming GENESIS to stderr, and the exit code is 1,
/// as with `nxs genesis create`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    format: Format,
) -> Outcome {
    let report = match options()
        .map_err(CliError::from)
        .and_then(|options| block_on(init_with(dir, options)).map_err(CliError::from))
    {
        Ok(report) => report,
        Err(e) => return e.outcome(format),
    };
    let stdout = format.render(&Init::from(&report)).into_bytes();
    refused_unless_written(&report.genesis, stdout, format)
}

impl From<&Report> for Init {
    fn from(report: &Report) -> Self {
        Init {
            space: report.space.clone(),
            created: report.created,
            held: report.held,
            sync: match report.sync {
                SyncMode::Island => "island",
                SyncMode::Relay => "relay",
            },
            v1_workspace: report.v1_workspace,
            v1_markers: report.v1_markers.clone(),
            account_identity: report.account_identity.clone(),
            agents_md: match report.agents_md {
                AgentsMd::Added => "added",
                AgentsMd::Present => "present",
            },
            claude_md: match report.claude_md {
                ClaudeMd::Added => "added",
                ClaudeMd::Created => "created",
                ClaudeMd::Present => "present",
            },
            factory_space: SpaceInstall::from(&report.factory_space),
            factory: Install::from(&report.factory),
            genesis: Create::from(&report.genesis),
        }
    }
}

impl Render for Init {
    fn markdown(&self) -> String {
        let space = &self.space;
        let mut lines = Vec::new();
        if self.created {
            lines.push(format!(
                "created the repository space `{space}` and recorded it in `nexus-flow.toml`; commit the file"
            ));
        } else if self.held {
            lines.push(format!(
                "`nexus-flow.toml` already names the repository space `{space}`; nothing was created"
            ));
        } else {
            lines.push(format!(
                "`nexus-flow.toml` names the repository space `{space}`, which this device does not hold yet; `nxs sync` gets it once this device is in an account that holds it"
            ));
        }
        lines.push(match self.sync {
            "relay" => "the space syncs through the relay set on this device; `nxs sync` waits until nothing is behind or unconfirmed".to_owned(),
            _ => "no relay is set, so the space stays on this device in island mode; `nxs sync --relay <url>` connects it".to_owned(),
        });
        if let Some(identity) = &self.account_identity {
            lines.push(format!(
                "the account's identity is `{identity}`; a relay's allowlist admits the account by it"
            ));
        }
        lines.push(
            match self.agents_md {
                "added" => "added the line asking for `nxs prime` to `AGENTS.md`; commit it",
                _ => "`AGENTS.md` already asks for `nxs prime`",
            }
            .to_owned(),
        );
        lines.push(match self.claude_md {
            "added" => "added `@AGENTS.md` to `CLAUDE.md`, so Claude Code reads `AGENTS.md`; commit it",
            "created" => "created `CLAUDE.md` with `@AGENTS.md`, so Claude Code reads `AGENTS.md`; commit it",
            _ => "`CLAUDE.md` already imports `AGENTS.md`",
        }
        .to_owned());
        if self.v1_workspace {
            lines.push(
                "the v1 data in `.nxs/` was not moved into the space and is left as it was"
                    .to_owned(),
            );
        } else if !self.v1_markers.is_empty() {
            let markers: Vec<String> = self.v1_markers.iter().map(|m| format!("`{m}`")).collect();
            lines.push(format!(
                "this repository was used with v1 ({}), but its v1 workspace `.nxs/` is not in this checkout; run `nxs migrate` where `.nxs/` is",
                markers.join(", ")
            ));
        }
        if self.created {
            lines.push(
                "this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device"
                    .to_owned(),
            );
        }
        let mut text: String = lines.iter().map(|line| format!("- {line}\n")).collect();
        text.push_str(&self.factory_space.summary());
        text.push_str(&self.factory.summary());
        text.push_str(&self.genesis.summary());
        text
    }

    /// The checklist (NXS-332, card B7): the space, its sync, the factory, GENESIS, `AGENTS.md`,
    /// `CLAUDE.md`, CODEOWNERS, v1 and the only admin, then the account's identity.
    fn pretty(&self, style: &Style) -> String {
        let mut text = "nexus-flow is set up in this repository\n\n".to_owned();
        text.push_str(&checklist::print(&self.rows(style), style));
        if let Some(identity) = &self.account_identity {
            text.push_str(&format!(
                "\n  account identity  {}  {}\n",
                short(identity, 6, 2, style),
                style.dim("(for a relay's allowlist)")
            ));
        }
        text
    }
}

impl Init {
    /// The lines of the checklist.
    fn rows(&self, style: &Style) -> Vec<Row> {
        let space = short(&self.space, 4, 4, style);
        let mut rows = vec![if self.created {
            Row::new(
                Mark::Done,
                "space",
                format!("{space} (created, in nexus-flow.toml)"),
            )
            .then("commit nexus-flow.toml")
        } else if self.held {
            Row::new(
                Mark::Done,
                "space",
                format!("{space} (already in nexus-flow.toml)"),
            )
        } else {
            Row::new(
                Mark::Open,
                "space",
                format!("{space} (in nexus-flow.toml; this device does not hold it yet)"),
            )
            .then("nxs sync")
        }];
        rows.push(match self.sync {
            "relay" => Row::new(Mark::Done, "sync", "relay set on this device"),
            _ => {
                Row::new(Mark::Open, "sync", "island — no relay set").then("nxs sync --relay <url>")
            }
        });
        rows.push(self.factory_space.row());
        rows.push(self.factory.row());
        rows.push(self.genesis.row());
        rows.push(match self.agents_md {
            "added" => {
                Row::new(Mark::Done, "AGENTS.md", "nxs prime line added").then("commit AGENTS.md")
            }
            _ => Row::new(Mark::Done, "AGENTS.md", "asks for nxs prime"),
        });
        rows.push(match self.claude_md {
            "present" => Row::new(Mark::Done, "CLAUDE.md", "imports AGENTS.md"),
            done => Row::new(
                Mark::Done,
                "CLAUDE.md",
                format!("imports AGENTS.md ({done})"),
            )
            .then("commit CLAUDE.md"),
        });
        rows.push(checklist::codeowners(self.codeowners(), "factory/"));
        if self.v1_workspace {
            rows.push(Row::new(Mark::Warning, "v1", ".nxs/ was left as it was"));
        } else if !self.v1_markers.is_empty() {
            rows.push(
                Row::new(
                    Mark::Warning,
                    "v1",
                    "used with v1, but .nxs/ is not in this checkout",
                )
                .then("nxs migrate where .nxs/ is")
                .listing(self.v1_markers.clone()),
            );
        }
        if self.created {
            rows.push(Row::new(
                Mark::Warning,
                "admin",
                "this device is the space's only admin — add a second admin device",
            ));
        }
        rows
    }

    /// The CODEOWNERS file, and the factory's and GENESIS's paths it leaves uncovered.
    fn codeowners(&self) -> Option<(&str, Vec<String>)> {
        let (file, factory) = self.factory.codeowners()?;
        let mut uncovered = factory.to_vec();
        if let Some((_, genesis)) = self.genesis.codeowners() {
            for path in genesis {
                if !uncovered.contains(path) {
                    uncovered.push(path.clone());
                }
            }
        }
        Some((file, uncovered))
    }
}
