//! nexus-flow repo automation. Invoked as `cargo xtask <...>` (alias in
//! `.cargo/config.toml`). Houses the version + changelog tooling so the core workflow
//! stays single-toolchain (Rust only). Spec §4.

mod alpha_notes;
mod cache;
mod changelog;
mod changes;
mod channels;
#[cfg(test)]
mod ci_workflow_tests;
mod commit_back;
mod commit_roles;
mod cut;
mod decisions;
mod deps;
mod draft_notes;
mod facade;
mod fragments;
mod macos_tests;
mod metadata;
mod next_version;
mod platforms;
mod promotion_check;
mod release_index;
#[cfg(test)]
mod release_ring_tests;
#[cfg(test)]
mod release_test_repo;
#[cfg(test)]
mod release_trigger_tests;
mod release_version;
#[cfg(test)]
mod release_workflow_tests;
#[cfg(test)]
mod retired_crates_tests;
mod rfc_index;
mod runners;
mod sdk_boundary;
#[cfg(test)]
mod sdk_pin;
mod set_version;
mod truth;
mod verify_tag;
mod version;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "xtask",
    about = "nexus-flow repo automation (version + changelog)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Version source-of-truth tooling (workspace version + Cargo.lock).
    #[command(subcommand)]
    Version(VersionCmd),
    /// Write a full version (`X.Y.Z`, `X.Y.Z-alpha.N`, `X.Y.Z-beta.N`) into the build checkout:
    /// `[workspace.package]` and the workspace members in `Cargo.lock`, without cargo or the
    /// network. CI runs it with the version from the tag; nothing it writes is committed.
    SetVersion {
        version: String,
        /// Leave `Cargo.lock` as it is.
        #[arg(long)]
        no_lock: bool,
    },
    /// Print the next alpha (or beta) tag of a commit, from its fragments, its workspace version,
    /// the last release in the release index, and the tags; or `skip: <reason>`.
    NextVersion {
        /// The next beta instead of the next alpha.
        #[arg(long)]
        beta: bool,
        /// Print the whole answer as JSON.
        #[arg(long)]
        json: bool,
        /// Print the raw notes of the alpha, every fragment since the previous alpha, as Markdown
        /// (NXS-358). Refused when the alpha is skipped.
        #[arg(long, conflicts_with_all = ["beta", "json"])]
        notes: bool,
        /// The commit to compute for; every file is read as it stands there.
        #[arg(long, default_value = "HEAD")]
        head: String,
        /// The release index, as it stands at the head.
        #[arg(long, default_value = "release-notes/index.json")]
        index: String,
    },
    /// Draft the curated notes of a version, `release-notes/X.Y.Z.md`, from its fragments: the
    /// skeleton for its first beta, the changes since the beta before for a later one, and the
    /// fixed bugs of the stable with `--stable` (NXS-359).
    DraftNotes(draft_notes::Args),
    /// Write back to a checkout of `main` what a published beta or stable changes there
    /// (NXS-360): its entry in `release-notes/index.json`, and for a stable its notes as tagged and
    /// the removal of the fragments it shipped. Stages what it wrote and commits nothing.
    CommitBack {
        /// The published tag, `vX.Y.Z-beta.N` or `vX.Y.Z`.
        #[arg(long)]
        tag: String,
        /// The day it was published, `YYYY-MM-DD`.
        #[arg(long)]
        date: String,
        /// The branch the checkout stands on, `<remote>/<branch>`.
        #[arg(long, default_value = "origin/main")]
        main: String,
    },
    /// Cut `release/X.Y` (NXS-360): create it at the notes PR's merge commit for `X.Y.0`, or set
    /// a patch version on its head, in a worktree of its own, and print the next steps.
    Cut {
        /// The version, `X.Y.Z`.
        version: String,
        /// Where a new `release/X.Y` starts (default `HEAD`); for a patch, the branch head.
        #[arg(long)]
        from: Option<String>,
        /// Push the branch to the remote.
        #[arg(long)]
        push: bool,
        #[arg(long, default_value = "origin")]
        remote: String,
        /// The `Role:` trailer of the version commit.
        #[arg(long, default_value = "pm")]
        role: String,
    },
    /// The promotion conditions of a stable `X.Y.Z` (NXS-360), as a Markdown table: the soak of
    /// its latest beta, no open regression, the same product code since that beta, the audit, the
    /// notes approved. Fails when a mechanical condition fails. `PROMOTION_CHECK_GH` and
    /// `PROMOTION_CHECK_AUDIT` name commands run instead of gh and `cargo deny check advisories`.
    PromotionCheck {
        /// The version, `X.Y.Z`.
        version: String,
        /// Now, `YYYY-MM-DDTHH:MM:SSZ` (default: the clock).
        #[arg(long)]
        now: Option<String>,
        #[arg(long, default_value = "origin")]
        remote: String,
    },
    /// Whether a pushed beta or stable tag may be published (NXS-360): its shape and version,
    /// that it is on `release/X.Y`, and for a stable a beta before it, the branch head, only notes
    /// and fragments changed since that beta, no fragment left, and the notes file. `release.yml`
    /// runs it before it builds anything.
    VerifyTag {
        /// The pushed tag, `vX.Y.Z` or `vX.Y.Z-beta.N`.
        #[arg(long)]
        tag: String,
        /// The tagged commit.
        #[arg(long)]
        commit: String,
        /// The remote whose `release/X.Y` is read as `<remote>/release/X.Y`.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Print `{stage, version, last_beta}` as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The release-notes.json feed.
    #[command(subcommand)]
    Changelog(ChangelogCmd),
    /// Change fragments under `changes/`: their schema and the `changes` PR check (NXS-357).
    #[command(subcommand)]
    Changes(ChangesCmd),
    /// Shipped-platform tooling (single source of truth for the 4 platform keys).
    #[command(subcommand)]
    Platforms(PlatformsCmd),
    /// Promotion-channel tooling (single source of truth for the stable|beta|alpha ring).
    #[command(subcommand)]
    Channels(ChannelsCmd),
    /// Facade-contract tooling: the cargo-semver-checks gate on crates/facade (nexus-flow-aye.14).
    #[command(subcommand)]
    Facade(FacadeCmd),
    /// Runner-routing guard: keep the org's self-hosted Mac off every job a pull request can
    /// reach (nexus-flow-6j6v.2sb1).
    #[command(subcommand)]
    Runners(RunnersCmd),
    /// macOS test-coverage guard: keep every `cfg(target_os = "macos")` test inside a package the
    /// macOS lane runs (nexus-flow-6j6v.fb1d).
    #[command(subcommand, name = "macos-tests")]
    MacosTests(MacosTestsCmd),
    /// Actions-cache housekeeping: decide which cache entries no future run can reach
    /// (nexus-flow-6j6v.gapx).
    #[command(subcommand)]
    Cache(CacheCmd),
    /// Dependency vulnerability gate: the expiry of recorded advisory exceptions, and npm audit
    /// with its exceptions (nexus-flow-6j6v.2dn0; docs/runbooks/dependency-vulnerabilities.md).
    #[command(subcommand)]
    Deps(DepsCmd),
    /// The SDK boundary (NEX-89, RFC 0001): only the storage crate `nexus-flow-store` may depend on
    /// NoCentralDB's SDK, in any dependency kind.
    #[command(subcommand, name = "sdk-boundary")]
    SdkBoundary(SdkBoundaryCmd),
    /// The commit-role gate (NEX-37): fail when a commit in `<base>..<head>` carries no
    /// `Role: <role>` trailer naming the session role that made it. Merge commits, commits an
    /// excluded ref reaches, and commits authored before the rule landed on the base are left out.
    CommitRoles {
        /// The base branch, e.g. `origin/main`. Its commits are not checked.
        base: String,
        /// The tip of the pull request.
        #[arg(long, default_value = "HEAD")]
        head: String,
        /// Leave out the commits this ref reaches, e.g. `origin/release/0.225`. Repeatable.
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// The software factory's decision log in `factory/decisions/` (`factory/FACTORY.md`): print it
    /// in full, as an index or filtered, or check every file (`--check`, CI gate, fail-closed).
    Decisions {
        /// One line per decision: date, ticket, title, and what superseded it.
        #[arg(long)]
        index: bool,
        /// Leave out superseded decisions.
        #[arg(long)]
        current: bool,
        /// Only decisions about this ticket, e.g. `NEX-22`.
        #[arg(long)]
        ticket: Option<String>,
        /// Only decisions with this topic, e.g. `tracker`.
        #[arg(long)]
        topic: Option<String>,
        /// Only decisions made on or after this date (`YYYY-MM-DD`).
        #[arg(long)]
        since: Option<String>,
        /// Check every file in the folder (the gate) and print nothing else.
        #[arg(long)]
        check: bool,
        /// Read another folder (for tests).
        #[arg(long, default_value = "factory/decisions")]
        dir: PathBuf,
    },
    /// The index of the RFCs in `docs/rfc/` (NEX-85): number, title and status of each, read from
    /// the RFC files. No table is stored, so nothing can go stale.
    #[command(name = "rfc-index")]
    RfcIndex {
        /// Print a Markdown table instead of one line per RFC.
        #[arg(long)]
        md: bool,
        /// Check the RFC files and print nothing else: fail when two share a number, or a heading
        /// or `Status:` line is wrong (CI gate).
        #[arg(long, conflicts_with = "md")]
        check: bool,
        /// Read another folder (for tests).
        #[arg(long, default_value = "docs/rfc")]
        dir: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
enum SdkBoundaryCmd {
    /// Fail when a workspace crate other than `nexus-flow-store` lists the SDK (CI gate,
    /// fail-closed).
    Check,
}

#[derive(Subcommand, Debug)]
enum DepsCmd {
    /// The whole gate: `cargo deny check`, the deny.toml exceptions, and npm audit for every
    /// shipped npm package. Runs every check and names every failure (CI gate, fail-closed).
    Audit,
    /// Assert every `[advisories] ignore` entry in deny.toml starts its reason with
    /// `expires YYYY-MM-DD:`, has not expired, and names its board item (CI gate, fail-closed).
    Exceptions,
    /// Run `npm audit --omit=dev` for one npm package and fail on any advisory not recorded in its
    /// `npm-audit.toml` (CI gate, fail-closed).
    NpmAudit { dir: PathBuf },
}

#[derive(Subcommand, Debug)]
enum CacheCmd {
    /// Read the repository's cache entries and the refs it can still reach, and print the
    /// entries no run can read any more — one id per line on stdout, the reasoning on stderr.
    /// Decides only; `cache-sweep.yml` does the deleting.
    Sweep {
        /// NDJSON cache entries, one per line, as `gh api --paginate .../actions/caches
        /// -q '.actions_caches[]'` emits them. `-` reads stdin.
        #[arg(long)]
        caches: PathBuf,
        /// Newline-separated branch names that still exist. Must contain the default branch.
        #[arg(long)]
        branches: PathBuf,
        /// Newline-separated numbers of the pull requests still open. May legitimately be empty.
        #[arg(long)]
        open_prs: PathBuf,
        /// The newest release tag, whose cache is kept. Omitted, NO tag scope is swept.
        #[arg(long)]
        keep_tag: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum MacosTestsCmd {
    /// Assert every macOS-gated test lives in a package `ci.yml`'s macOS lane runs (CI gate,
    /// fail-closed).
    Check,
}

#[derive(Subcommand, Debug)]
enum RunnersCmd {
    /// Assert no job reachable from a `pull_request`/`pull_request_target` run routes to a runner
    /// this repo cannot prove is GitHub-hosted (CI gate, fail-closed).
    Check,
}

#[derive(Subcommand, Debug)]
enum PlatformsCmd {
    /// Assert every consumer agrees with `release/platforms` (CI gate, fail-closed).
    Check,
}

#[derive(Subcommand, Debug)]
enum ChannelsCmd {
    /// Assert every consumer agrees with `release/channels` (CI gate, fail-closed).
    Check,
}

#[derive(Subcommand, Debug)]
enum FacadeCmd {
    /// Diff the public API of crates/facade against the baseline release tag and fail-closed on a
    /// patch bump that breaks it (cargo-semver-checks; nexus-flow-aye.14). Report-only when the
    /// workspace version is not bumped yet.
    SemverCheck,
    /// Print the resolved baseline tag + bump axis (the documented comparison point).
    Baseline,
}

#[derive(Subcommand, Debug)]
enum VersionCmd {
    /// Bump the workspace version + Cargo.lock atomically (rejects non-plain-SemVer), after
    /// checking the `changes/*.md` fragments; it no longer folds them into the feed.
    Set { version: String },
    /// Verify version files agree; in CI tag mode enforce `tag == v<version>`.
    Check {
        /// Release tag to match against the workspace version (CI release-tag mode).
        /// Defaults to `$GITHUB_REF_NAME` when the ref type is a tag.
        #[arg(long)]
        tag: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum ChangesCmd {
    /// PR gate: every fragment follows the schema, and a PR that touches what ships adds a new
    /// fragment unless it carries the `skip-changes` label.
    Check {
        /// Base ref to diff against (e.g. `origin/main`).
        base: String,
        /// The PR's labels, comma-separated.
        #[arg(long, default_value = "")]
        labels: String,
    },
    /// Check every fragment in `changes/` against the schema.
    Validate,
}

#[derive(Subcommand, Debug)]
enum ChangelogCmd {
    /// Render the notes for a version from the feed (inherits from the more-stable ring).
    Show {
        version: String,
        channel: String,
        lang: String,
    },
    /// Render the stable aggregate of beta items in `(prev, version]` for `lang`.
    Aggregate {
        prev: String,
        version: String,
        lang: String,
    },
    /// Print the most recent stable version below `version` (empty if none).
    PrevStable { version: String },
    /// Lift `version` into the stable ring as an aggregate since the previous stable.
    Promote { version: String },
    /// Fail-closed guard (tnce): assert the beta ring has a feed entry for `version`. promote.yml's
    /// pre-flight, run before any GitHub/AWS/feed mutation so a missing entry fails early, never
    /// half-way. Read-only.
    AssertBeta { version: String },
    /// Render the consolidated migration guide for a major version in `lang` (markdown).
    MigrationGuide { major: u64, lang: String },
    /// Re-derive every entry's stored `notes` from its own `items`, and report which entries were
    /// out of step. `notes` is what `show` — and so the GitHub release body — serves verbatim, so
    /// an entry whose prose was corrected in `items` alone still ships the old text. `--check`
    /// reports without writing.
    Rerender {
        #[arg(long)]
        check: bool,
    },
}

/// The workspace root is the current working directory: `cargo xtask` runs from the repo
/// root, and CI checks out there too.
fn workspace_root() -> PathBuf {
    PathBuf::from(".")
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = workspace_root();
    match cli.command {
        Command::Version(VersionCmd::Set { version }) => {
            // Check the fragments BEFORE mutating any manifest, so a malformed fragment or a
            // facade break on a patch bump can't leave the version half-bumped on disk. The
            // fragments stay in changes/: the release notes are drafted from them (NXS-359), and
            // nothing folds them into release-notes.json any more (NXS-357).
            changes::before_version_set(&root, &version)?;
            version::set(&root, &version)?;
            println!("version set to {version}");
        }
        Command::Version(VersionCmd::Check { tag }) => {
            let tag = tag.or_else(env_release_tag);
            version::check(&root, &version::CheckOpts { tag })?;
            println!("version check ok");
        }
        Command::SetVersion { version, no_lock } => {
            set_version::set(&root, &version, !no_lock)?;
            println!("version set to {version}");
        }
        Command::NextVersion {
            beta,
            json,
            notes,
            head,
            index,
        } => {
            let stage = if beta {
                next_version::Stage::Beta
            } else {
                next_version::Stage::Alpha
            };
            let opts = next_version::Opts { stage, head, index };
            if notes {
                print!("{}", next_version::notes(&root, &opts)?);
                return Ok(());
            }
            let answer = next_version::compute(&root, &opts)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&answer)?);
            } else if let Some(tag) = &answer.tag {
                println!("{tag}");
            } else {
                println!("skip: {}", answer.reason.as_deref().unwrap_or_default());
            }
        }
        Command::DraftNotes(args) => draft_notes::run(&root, &args)?,
        Command::CommitBack { tag, date, main } => {
            let opts = commit_back::Opts { tag, date, main };
            let did = commit_back::commit_back(&root, &opts)
                .map_err(|e| anyhow::anyhow!("commit-back: {e:#}"))?;
            for line in did {
                println!("commit-back: {line}");
            }
        }
        Command::Cut {
            version,
            from,
            push,
            remote,
            role,
        } => {
            let opts = cut::Opts {
                version,
                from,
                push,
                remote,
                role,
            };
            let done = cut::cut(&root, &opts).map_err(|e| anyhow::anyhow!("cut: {e:#}"))?;
            println!(
                "cut: {} {} at {}",
                done.branch,
                if done.created { "created" } else { "used" },
                &done.start[..12]
            );
            if done.committed {
                println!(
                    "cut: committed \"Set the version to {} on {}\"",
                    opts.version, done.branch
                );
            } else {
                println!("cut: the manifests already say {}, no commit", opts.version);
            }
            println!("{}", done.next_steps);
        }
        Command::PromotionCheck {
            version,
            now,
            remote,
        } => {
            let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
            let mut overrides: Vec<String> = ["PROMOTION_CHECK_GH", "PROMOTION_CHECK_AUDIT"]
                .into_iter()
                .filter(|n| env(n).is_some())
                .map(str::to_owned)
                .collect();
            if now.is_some() {
                overrides.push("--now".to_owned());
            }
            let opts = promotion_check::Opts {
                version,
                now: now.unwrap_or_else(promotion_check::now_utc),
                remote,
                gh: env("PROMOTION_CHECK_GH").unwrap_or_else(|| "gh".to_owned()),
                audit: env("PROMOTION_CHECK_AUDIT"),
                overrides,
            };
            promotion_check::run(&root, &opts)
                .map_err(|e| anyhow::anyhow!("promotion-check: {e:#}"))?;
        }
        Command::VerifyTag {
            tag,
            commit,
            remote,
            json,
        } => {
            let opts = verify_tag::Opts {
                tag: tag.clone(),
                commit,
                remote,
            };
            let ok = verify_tag::verify(&root, &opts)
                .map_err(|e| anyhow::anyhow!("verify-tag: {e:#}"))?;
            if json {
                println!("{}", serde_json::to_string(&ok)?);
            } else {
                println!(
                    "verify-tag: {tag} may be published ({} of {})",
                    ok.stage, ok.version
                );
            }
        }
        Command::Changelog(cmd) => run_changelog(&root, cmd)?,
        Command::Changes(ChangesCmd::Check { base, labels }) => {
            let labels: Vec<String> = labels
                .split(',')
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            changes::check(&root, &base, &labels)?;
            println!("changes check ok");
        }
        Command::Changes(ChangesCmd::Validate) => {
            let n = changes::validate(&root)?;
            println!("changes: {n} fragment(s) follow the schema");
        }
        Command::Platforms(PlatformsCmd::Check) => {
            platforms::check(&root)?;
            println!("platforms check ok");
        }
        Command::Channels(ChannelsCmd::Check) => {
            channels::check(&root)?;
            println!("channels check ok");
        }
        Command::Facade(FacadeCmd::SemverCheck) => {
            facade::semver_check(&root)?;
            println!("facade semver-check ok");
        }
        Command::Facade(FacadeCmd::Baseline) => {
            facade::print_baseline(&root)?;
        }
        Command::Runners(RunnersCmd::Check) => {
            runners::check(&root)?;
            println!("runners check ok");
        }
        Command::MacosTests(MacosTestsCmd::Check) => {
            let inventory = macos_tests::check(&root)?;
            println!("macos-tests check ok — {inventory}");
        }
        Command::Decisions {
            index,
            current,
            ticket,
            topic,
            since,
            check,
            dir,
        } => {
            let filter = decisions::Filter {
                index,
                current,
                ticket,
                topic,
                since,
            };
            decisions::run(&root.join(dir), &filter, check)?;
        }
        Command::RfcIndex { md, check, dir } => {
            if check {
                rfc_index::check(&root.join(dir))?;
                println!(
                    "rfc-index check: every RFC file has its own number and a well-formed heading"
                );
            } else {
                print!("{}", rfc_index::index(&root.join(dir), md)?);
            }
        }
        Command::CommitRoles {
            base,
            head,
            exclude,
        } => commit_roles::run(&root, &base, &head, &exclude)?,
        Command::SdkBoundary(SdkBoundaryCmd::Check) => {
            sdk_boundary::run(&root)?;
            println!(
                "sdk-boundary check: only {} depends on the SDK",
                sdk_boundary::STORE
            );
        }
        Command::Deps(DepsCmd::Audit) => {
            println!("{}", deps::audit(&root)?);
        }
        Command::Deps(DepsCmd::Exceptions) => {
            let n = deps::check_exceptions(&root)?;
            println!("deps exceptions ok — {n} recorded, none expired");
        }
        Command::Deps(DepsCmd::NpmAudit { dir }) => {
            println!("{}", deps::npm_audit(&dir)?);
        }
        Command::Cache(CacheCmd::Sweep {
            caches,
            branches,
            open_prs,
            keep_tag,
        }) => cache::run_sweep(&caches, &branches, &open_prs, keep_tag)?,
    }
    Ok(())
}

fn run_changelog(root: &std::path::Path, cmd: ChangelogCmd) -> Result<()> {
    use changelog::{Channel, Lang};
    match cmd {
        ChangelogCmd::Show {
            version,
            channel,
            lang,
        } => {
            let out = changelog::show(
                root,
                &version,
                Channel::parse(&channel)?,
                Lang::parse(&lang)?,
            )?;
            println!("{out}");
        }
        ChangelogCmd::Aggregate {
            prev,
            version,
            lang,
        } => {
            let out = changelog::aggregate(root, &prev, &version, Lang::parse(&lang)?)?;
            println!("{out}");
        }
        ChangelogCmd::PrevStable { version } => {
            if let Some(prev) = changelog::prev_stable(root, &version)? {
                println!("{prev}");
            }
        }
        ChangelogCmd::Promote { version } => {
            changelog::promote(root, &version)?;
            println!("promoted {version} to stable");
        }
        ChangelogCmd::AssertBeta { version } => {
            changelog::assert_beta_entry(root, &version)?;
            println!("beta feed entry present for {version}");
        }
        ChangelogCmd::Rerender { check } => {
            let drifted = changelog::rerender(root, check)?;
            if drifted.is_empty() {
                println!("changelog rerender: every entry's notes match its items");
            } else if check {
                anyhow::bail!(
                    "these feed entries' `notes` no longer render from their `items`: {}. \
                     Run `cargo xtask changelog rerender` to re-derive them.",
                    drifted.join(", ")
                );
            } else {
                println!(
                    "changelog rerender: re-derived {} entr{} ({})",
                    drifted.len(),
                    if drifted.len() == 1 { "y" } else { "ies" },
                    drifted.join(", ")
                );
            }
        }
        ChangelogCmd::MigrationGuide { major, lang } => {
            let out = changelog::migration_guide(root, major, Lang::parse(&lang)?)?;
            println!("{out}");
        }
    }
    Ok(())
}

/// `$GITHUB_REF_NAME` when `$GITHUB_REF_TYPE == tag`, else `None`. Lets the workflow call
/// `cargo xtask version check` with no args and still get tag==version enforcement on
/// release tags (spec §9). Tag data is read from env, never interpolated into a shell.
fn env_release_tag() -> Option<String> {
    if std::env::var("GITHUB_REF_TYPE").ok().as_deref() == Some("tag") {
        std::env::var("GITHUB_REF_NAME")
            .ok()
            .filter(|s| !s.is_empty())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tag-mode CI gate hinges on this: a tag ref yields the tag name, anything else
    /// yields `None` (so a branch push gets consistency-only checking, not tag==version).
    #[test]
    fn env_release_tag_only_fires_on_tag_ref_type() {
        // No other test reads GITHUB_REF_*, so mutating it here is isolated.
        std::env::set_var("GITHUB_REF_TYPE", "tag");
        std::env::set_var("GITHUB_REF_NAME", "v1.2.3");
        assert_eq!(env_release_tag(), Some("v1.2.3".to_string()));

        std::env::set_var("GITHUB_REF_TYPE", "branch");
        assert_eq!(env_release_tag(), None);

        // Tag ref type but empty name → None (no spurious empty tag).
        std::env::set_var("GITHUB_REF_TYPE", "tag");
        std::env::set_var("GITHUB_REF_NAME", "");
        assert_eq!(env_release_tag(), None);

        std::env::remove_var("GITHUB_REF_TYPE");
        std::env::remove_var("GITHUB_REF_NAME");
        assert_eq!(env_release_tag(), None);
    }

    /// The alpha workflow (NXS-358) calls `cargo xtask set-version <v>` in its build checkout
    /// and `cargo xtask next-version --json` for the alpha (NXS-356).
    #[test]
    fn set_version_and_next_version_take_their_arguments() {
        let cli =
            Cli::try_parse_from(["xtask", "set-version", "0.700.0-alpha.1", "--no-lock"]).unwrap();
        match cli.command {
            Command::SetVersion { version, no_lock } => {
                assert_eq!((version.as_str(), no_lock), ("0.700.0-alpha.1", true));
            }
            other => panic!("parsed as {other:?}"),
        }

        let cli = Cli::try_parse_from(["xtask", "next-version"]).unwrap();
        match cli.command {
            Command::NextVersion {
                beta,
                json,
                head,
                index,
                ..
            } => {
                assert!(!beta && !json);
                assert_eq!(
                    (head.as_str(), index.as_str()),
                    ("HEAD", "release-notes/index.json")
                );
            }
            other => panic!("parsed as {other:?}"),
        }

        let cli = Cli::try_parse_from([
            "xtask",
            "next-version",
            "--beta",
            "--json",
            "--head",
            "abc",
            "--index",
            "i.json",
        ])
        .unwrap();
        match cli.command {
            Command::NextVersion {
                beta,
                json,
                head,
                index,
                ..
            } => {
                assert!(beta && json);
                assert_eq!((head.as_str(), index.as_str()), ("abc", "i.json"));
            }
            other => panic!("parsed as {other:?}"),
        }
    }

    /// The alpha workflow (NXS-358) calls `cargo xtask next-version --notes` for the body of the
    /// prerelease; the notes are an alpha's alone and are not JSON.
    #[test]
    fn next_version_takes_notes_and_refuses_it_with_beta_or_json() {
        let cli =
            Cli::try_parse_from(["xtask", "next-version", "--notes", "--head", "abc"]).unwrap();
        match cli.command {
            Command::NextVersion { notes, head, .. } => {
                assert!(notes);
                assert_eq!(head, "abc");
            }
            other => panic!("parsed as {other:?}"),
        }
        assert!(Cli::try_parse_from(["xtask", "next-version", "--notes", "--beta"]).is_err());
        assert!(Cli::try_parse_from(["xtask", "next-version", "--notes", "--json"]).is_err());
    }

    /// `pr-checks.yml` calls `cargo xtask commit-roles <base> --head <sha>` (NEX-37); `--exclude`
    /// is repeatable.
    #[test]
    fn commit_roles_takes_a_base_and_a_head() {
        let cli = Cli::try_parse_from([
            "xtask",
            "commit-roles",
            "origin/main",
            "--head",
            "abc",
            "--exclude",
            "origin/release/0.225",
            "--exclude",
            "origin/release/0.224",
        ])
        .unwrap();
        match cli.command {
            Command::CommitRoles {
                base,
                head,
                exclude,
            } => {
                assert_eq!((base.as_str(), head.as_str()), ("origin/main", "abc"));
                assert_eq!(
                    exclude,
                    vec!["origin/release/0.225", "origin/release/0.224"]
                );
            }
            other => panic!("parsed as {other:?}"),
        }
    }
}
