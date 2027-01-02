//! v2's `nxs` on the library seam (RFC 0001, "Reading and writing", "Public surfaces this RFC
//! brings"): [`run`] parses a command line, runs it through the seam and returns what the process
//! prints and its exit code, so that a test runs `nxs` in its own process with the options it
//! names. `main.rs` calls it with the environment's options.
//!
//! Output is JSON when stdout is not a terminal or with `--json`, Markdown with `--md`, and the
//! pretty format for a person when stdout is a terminal (`output`, NXS-330); an error is v1's
//! error object, or its pretty layout on stderr (`error`). A command that succeeds with a
//! warning, such as `nxs decision add` writing a handle taken already, prints it on stderr:
//! `warning: <text>`, or a yellow `! <text>` in the pretty format.
//!
//! A command that runs until it is stopped, such as `nxs request watch`, writes its lines as they
//! come to the writer [`run_to`] takes; `main.rs` passes the process's stdout. [`run`] and its
//! siblings collect those lines into the outcome's stdout, ahead of what the command prints at
//! its end.

use std::ffi::OsString;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use nexus_flow_facade::{DataDirError, Options};

mod account_check;
mod block_on;
mod cmd;
mod error;
pub mod http;
pub mod interrupt;
pub mod manufaktio;
mod output;
mod retired;
mod run_as;
pub mod self_update;
mod terminal;
mod unpaired;
mod v1_notice;

pub use output::Style;
pub use terminal::Terminal;

use error::CliError;
use output::Format;

/// What a run of `nxs` prints, and its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub code: i32,
}

#[derive(Parser)]
#[command(name = "nxs", version, about = "nexus-flow v2")]
struct Cli {
    /// Print Markdown, in a terminal too.
    #[arg(long, global = true, conflicts_with = "json")]
    md: bool,
    /// Print JSON, in a terminal too.
    #[arg(long, global = true)]
    json: bool,
    /// Show the fields the terminal view hides: object ids, account fields, file lists.
    #[arg(short, long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print this device's account identity, or confirm that an agent session joined it.
    #[command(subcommand)]
    Account(cmd::account::AccountCommand),
    /// Write a decision with its topics, tickets and the decisions it supersedes.
    #[command(subcommand)]
    Decision(cmd::decision::DecisionCommand),
    /// Join a new device to the developer's account, or pair one from a device of it.
    #[command(subcommand)]
    Device(cmd::device::DeviceCommand),
    /// Create the repository space and nexus-flow.toml, or name the space the file holds.
    Init,
    /// Add, remove and list the members of the repository's spaces, with their role records.
    #[command(subcommand)]
    Member(cmd::member::MemberCommand),
    /// List the repositories of the coordination space, or set this repository's ticket link.
    #[command(subcommand)]
    Repository(cmd::repository::RepositoryCommand),
    /// Post what needs the owner to the board, read it, reply, and mark an entry done.
    #[command(subcommand)]
    NeedsOwner(cmd::needs_owner::NeedsOwnerCommand),
    /// Ask another repository of the group for work, list and show requests, and comment on one.
    #[command(subcommand)]
    Request(cmd::request::RequestCommand),
    /// Create, join or leave the repository's coordination space.
    #[command(subcommand)]
    Space(cmd::space::SpaceCommand),
    /// Start a role session's member, or end the session NXS_SESSION names.
    #[command(subcommand)]
    Session(cmd::session::SessionCommand),
    /// Sync the member's database with its relay, report its sync state, or set its relay:
    /// the session's NXS_SESSION names, otherwise this device's.
    Sync(cmd::sync::SyncArgs),
    /// Move this repository's v1 workspace into its space, check what the move would do, or undo
    /// it on this replica.
    #[command(after_long_help = cmd::migrate::HELP)]
    Migrate(cmd::migrate::MigrateArgs),
    /// Install the factory's shipped defaults under factory/.
    #[command(subcommand)]
    Factory(cmd::factory::FactoryCommand),
    /// Print what a session reads before it starts: the index of the decisions in force.
    Prime,
    /// Read the merge gate's rules from the base commit, or decide who merges a pull request.
    MergeGate(cmd::merge_gate::MergeGateArgs),
    /// Add a goal to the coordination space, change its status, or edit it.
    #[command(subcommand)]
    Goal(cmd::goal::GoalCommand),
    /// Gather the facts of the repository's status note from the local copy.
    #[command(subcommand)]
    Status(cmd::status::StatusCommand),
    /// Create a ticket, change one, link work to one, add a note to one, or show one.
    #[command(subcommand)]
    Ticket(cmd::ticket::TicketCommand),
    /// Write the repository's GENESIS from the template, only where none exists.
    #[command(subcommand)]
    Genesis(cmd::genesis::GenesisCommand),
    /// Sign this device in to manufakt.io through the system browser, for its relay.
    SignIn(cmd::sign_in::SignInArgs),
    /// Sign this device out of manufakt.io; its account and database stay as they are.
    SignOut,
    /// Update nxs to the newest verified release on its channel, beta or stable, or check for one.
    SelfUpdate(cmd::self_update::SelfUpdateArgs),
    /// Print the release notes of the installed version, or of the version given.
    ReleaseNotes(cmd::release_notes::ReleaseNotesArgs),
}

/// Runs `nxs` with `args`, the program's name first, in the folder `dir`, with stdout not a
/// terminal. `options` gives the data directory and the device's keys; it is called only by a
/// command that opens the database. A command that reads stdin, such as `nxs ticket create -`,
/// reads the process's, which is locked only while it reads, so no other command waits on it.
pub fn run<I, T>(
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_in(Terminal::NONE, args, dir, options)
}

/// [`run`], printing to `terminal`.
pub fn run_in<I, T>(
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let host = manufaktio::SystemHost::shared();
    collected(|out| {
        run_on(
            host,
            terminal,
            args,
            dir,
            options,
            Stdin::process(&mut std::io::stdin()),
            out,
        )
    })
}

/// [`run`], with `host` as the machine `nxs sign-in` and the relay function on manufakt.io use:
/// the stages, the system browser and the key store (NXS-403).
pub fn run_hosted<I, T>(
    host: Arc<dyn manufaktio::Host>,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    collected(|out| {
        run_on(
            host,
            Terminal::NONE,
            args,
            dir,
            options,
            Stdin::process(&mut std::io::stdin()),
            out,
        )
    })
}

/// [`run_hosted`], writing the lines of a command that runs until it is stopped to `out` as they
/// come, instead of into the outcome, such as those of `nxs session request-pairing`.
pub fn run_hosted_to<I, T>(
    host: Arc<dyn manufaktio::Host>,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    out: &mut dyn Write,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_on(
        host,
        Terminal::NONE,
        args,
        dir,
        options,
        Stdin::process(&mut std::io::stdin()),
        out,
    )
}

/// [`run_in`], writing the lines of a command that runs until it is stopped to `out` as they
/// come, instead of into the outcome.
pub fn run_to<I, T>(
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    out: &mut dyn Write,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let host = manufaktio::SystemHost::shared();
    run_on(
        host,
        terminal,
        args,
        dir,
        options,
        Stdin::process(&mut std::io::stdin()),
        out,
    )
}

/// [`run`], with `stdin` as what a command reads from stdin.
pub fn run_with_stdin<I, T>(
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    stdin: &mut dyn Read,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let host = manufaktio::SystemHost::shared();
    collected(|out| {
        let stdin = Stdin {
            read: stdin,
            terminal: false,
            process: false,
        };
        run_on(host, Terminal::NONE, args, dir, options, stdin, out)
    })
}

/// [`run_in`], with `stdin` as what a command reads from stdin, such as the answer to the
/// question `nxs session end --discard-refused` asks in a terminal.
pub fn run_in_with_stdin<I, T>(
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    stdin: &mut dyn Read,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let host = manufaktio::SystemHost::shared();
    collected(|out| {
        let stdin = Stdin::simulated(stdin, terminal);
        run_on(host, terminal, args, dir, options, stdin, out)
    })
}

/// [`run_in_with_stdin`], writing the questions a command asks to `out` as they come, so a test
/// can answer each one, such as the two words `nxs member requests` asks for.
pub fn run_in_with_io<I, T>(
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let host = manufaktio::SystemHost::shared();
    run_hosted_in_with_io(host, terminal, args, dir, options, stdin, out)
}

/// [`run_in_with_io`], with `host` as the machine the relay function on manufakt.io uses, so a
/// test can answer the questions of a device signed in to a fake stage (NXS-516).
pub fn run_hosted_in_with_io<I, T>(
    host: Arc<dyn manufaktio::Host>,
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let stdin = Stdin::simulated(stdin, terminal);
    run_on(host, terminal, args, dir, options, stdin, out)
}

/// Where a command reads what a person types, and whether that is a terminal.
struct Stdin<'a> {
    read: &'a mut dyn Read,
    terminal: bool,
    /// Whether it is the process's own stdin, which a thread may read while the command waits.
    process: bool,
}

impl<'a> Stdin<'a> {
    /// The process's stdin.
    fn process(read: &'a mut std::io::Stdin) -> Stdin<'a> {
        Stdin {
            terminal: read.is_terminal(),
            process: true,
            read,
        }
    }

    /// A test's stdin, which stands for a terminal when `terminal` prints to one.
    fn simulated(read: &'a mut dyn Read, terminal: Terminal) -> Stdin<'a> {
        Stdin {
            read,
            terminal: terminal.stdout,
            process: false,
        }
    }
}

/// Runs `run` with a writer for the lines of a command that runs until it is stopped, and puts
/// those lines ahead of the outcome's stdout.
fn collected(run: impl FnOnce(&mut dyn Write) -> Outcome) -> Outcome {
    let mut lines = Vec::new();
    let mut outcome = run(&mut lines);
    lines.append(&mut outcome.stdout);
    outcome.stdout = lines;
    outcome
}

/// [`run_to`], with `stdin` as what a command reads from stdin.
fn run_on<I, T>(
    host: Arc<dyn manufaktio::Host>,
    terminal: Terminal,
    args: I,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    stdin: Stdin<'_>,
    out: &mut dyn Write,
) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    if let Some(e) = args.first().and_then(|argv0| retired::check(argv0)) {
        return e.outcome(requested(&args, terminal));
    }
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(e) => return parse_error(e, &args, terminal),
    };
    let format = choose(cli.md, cli.json, cli.verbose, terminal);
    // A person can be asked only in a terminal, and `--json` asks for output a tool reads.
    let ask = cmd::session::Ask {
        person: terminal.stdout && !cli.json,
        typed: stdin.terminal,
        screen: terminal.stdout,
        color: terminal.color,
        process: stdin.process,
        stdin: stdin.read,
        out,
    };
    let mut outcome = dispatch(host, cli.command, dir, options, format, ask);
    if let Some(notice) = v1_notice::check(dir) {
        outcome.stderr.extend_from_slice(notice.as_bytes());
    }
    if let Format::Pretty(_) = format {
        // What a command prints for a person holds text from the space: whatever path it took,
        // its control characters reach the terminal escaped (NXS-709).
        outcome.stdout = safe(&outcome.stdout);
        outcome.stderr = safe(&outcome.stderr);
    }
    outcome
}

/// `bytes` with [`output::terminal_safe`] applied, what is no UTF-8 replaced first.
fn safe(bytes: &[u8]) -> Vec<u8> {
    output::terminal_safe(&String::from_utf8_lossy(bytes)).into_bytes()
}

/// Whether `command` opens the database without its write lock (NXS-668): a command that only
/// reads, and one that keeps the database open to sync or to watch, which writes only on a fresh
/// handle under the lock. Every other command takes the lock before it opens, so a command not
/// named here waits for another writer rather than write beside it.
fn opens_for_reading(command: &Command) -> bool {
    use cmd::decision::DecisionCommand as D;
    use cmd::factory::FactoryCommand as F;
    use cmd::goal::GoalCommand as G;
    use cmd::member::MemberCommand as M;
    use cmd::needs_owner::NeedsOwnerCommand as N;
    use cmd::repository::RepositoryCommand as R;
    use cmd::request::RequestCommand as Q;
    use cmd::status::StatusCommand as St;
    use cmd::ticket::TicketCommand as T;
    match command {
        Command::Ticket(c) => matches!(
            c,
            T::List { .. }
                | T::MentionedBy { .. }
                | T::Show { .. }
                | T::Branch { .. }
                | T::History { .. }
                | T::Next { .. }
                | T::Ready { .. }
                | T::Blocked { .. }
                | T::Deferred { .. }
                | T::Closed { .. }
                | T::Archived { .. }
                | T::Recap { .. }
                | T::Search { .. }
        ),
        Command::Goal(c) => matches!(c, G::List { .. } | G::Show { .. }),
        Command::Request(c) => matches!(c, Q::List { .. } | Q::Show { .. } | Q::Watch { .. }),
        Command::NeedsOwner(c) => matches!(c, N::List { .. } | N::Show { .. } | N::Watch { .. }),
        Command::Decision(c) => matches!(c, D::List { .. } | D::Show { .. }),
        Command::Status(c) => matches!(
            c,
            St::Draft { .. } | St::List { .. } | St::Show { .. } | St::Waiting { .. }
        ),
        Command::Member(c) => matches!(c, M::List),
        Command::Repository(c) => matches!(c, R::List),
        Command::Factory(c) => matches!(
            c,
            F::List | F::Show { .. } | F::History { .. } | F::Proposals { .. } | F::Proposal { .. }
        ),
        Command::Sync(args) => args.opens_for_reading(),
        Command::Prime => true,
        _ => false,
    }
}

/// Runs a parsed command and returns what it prints, before any notice is added.
fn dispatch(
    host: Arc<dyn manufaktio::Host>,
    command: Command,
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    format: Format,
    ask: cmd::session::Ask<'_>,
) -> Outcome {
    let cmd::session::Ask {
        person,
        typed,
        screen,
        color,
        process,
        stdin,
        out,
    } = ask;
    if opens_for_reading(&command) {
        nexus_flow_facade::write_lock::reading();
    }
    let result = match command {
        Command::Ticket(command) => return cmd::ticket::run(dir, options, command, format, stdin),
        Command::Goal(command) => return cmd::goal::run(dir, options, command, format, stdin),
        Command::Request(command) => {
            return cmd::request::run(dir, &host, options, command, format, stdin, out)
        }
        Command::NeedsOwner(command) => {
            return cmd::needs_owner::run(dir, &host, options, command, format, out)
        }
        Command::Decision(command) => return cmd::decision::run(dir, options, command, format),
        Command::Status(command) => return cmd::status::run(dir, options, command, format, stdin),
        Command::Init => return cmd::init::run(dir, options, format),
        Command::Account(cmd::account::AccountCommand::Identity) => {
            cmd::account::identity(dir, options).map(|r| (format.render(&r), 0))
        }
        Command::Account(cmd::account::AccountCommand::ConfirmSession) => {
            let ask = cmd::session::Ask {
                person,
                typed,
                screen,
                color,
                process,
                stdin,
                out,
            };
            cmd::account::confirm_session::run(dir, options, ask).map(|r| (format.render(&r), 0))
        }
        Command::Member(command) => {
            let ask = cmd::session::Ask {
                person,
                typed,
                screen,
                color,
                process,
                stdin,
                out,
            };
            cmd::member::run(dir, &host, options, command, ask).map(|r| (format.render(&r), 0))
        }
        Command::Device(command) => {
            cmd::device::run(dir, options, command).map(|r| (format.render(&r), 0))
        }
        Command::Session(cmd::session::SessionCommand::RequestPairing { timeout, stage }) => {
            return match options().map_err(CliError::from).and_then(|options| {
                cmd::session::request_pairing::run(
                    dir,
                    host,
                    options,
                    (timeout, stage),
                    (format, out),
                )
            }) {
                Ok(()) => Outcome {
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    code: 0,
                },
                Err(e) => e.outcome(format),
            };
        }
        Command::Session(command) => {
            let ask = cmd::session::Ask {
                person,
                typed,
                screen,
                color,
                process,
                stdin,
                out,
            };
            cmd::session::run(dir, host, options, command, ask).map(|r| (format.render(&r), 0))
        }
        Command::Sync(args) => {
            let ask = cmd::session::Ask {
                person,
                typed,
                screen,
                color,
                process,
                stdin,
                out,
            };
            return match cmd::sync::run(dir, host, options, args, ask) {
                // The person cancelled the setup: nothing is written and no JSON is printed, as
                // Ctrl-C ends it (RFC 0012, "Which endpoints a build offers").
                Ok(None) => Outcome {
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    code: 130,
                },
                Ok(Some(status)) => Outcome {
                    stdout: format.render(&status).into_bytes(),
                    stderr: status.warnings(format),
                    code: 0,
                },
                Err(e) => e.outcome(format),
            };
        }
        Command::SignIn(args) => {
            cmd::sign_in::run(dir, host, options, args).map(|r| (format.render(&r), 0))
        }
        Command::SignOut => {
            return match cmd::sign_out::run(dir, host, options) {
                Ok(signed_out) => Outcome {
                    stdout: format.render(&signed_out).into_bytes(),
                    stderr: signed_out.warnings(format),
                    code: 0,
                },
                Err(e) => e.outcome(format),
            };
        }
        Command::Prime => cmd::prime::run(dir, options).map(|r| (format.render(&r), 0)),
        Command::MergeGate(args) => cmd::merge_gate::run(dir, args, format),
        Command::Genesis(command) => return cmd::genesis::run(dir, options, command, format),
        Command::ReleaseNotes(args) => return cmd::release_notes::run(args, format),
        Command::SelfUpdate(args) => cmd::self_update::run(args).map(|r| (format.render(&r), 0)),
        Command::Factory(command) => {
            return cmd::factory::run(dir, options, command, format, stdin)
        }
        Command::Migrate(args) => return cmd::migrate::run(dir, options, args, format),
        Command::Repository(command) => {
            cmd::repository::run(dir, options, command, format).map(|r| (r, 0))
        }
        Command::Space(command) => {
            cmd::space::run(dir, options, command).map(|r| (format.render(&r), 0))
        }
    };
    match result {
        Ok((stdout, code)) => Outcome {
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
            code,
        },
        Err(e) => e.outcome(format),
    }
}

/// Help and the version are printed as clap writes them; any other parse error is a usage
/// error, printed as every other error is.
fn parse_error(e: clap::Error, args: &[OsString], terminal: Terminal) -> Outcome {
    use clap::error::ErrorKind;
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        return Outcome {
            stdout: e.render().to_string().into_bytes(),
            stderr: Vec::new(),
            code: 0,
        };
    }
    CliError::usage(&e).outcome(requested(args, terminal))
}

/// The format `nxs` prints in: Markdown with `--md`, JSON with `--json`, and otherwise the pretty
/// format when stdout is a terminal and JSON when it is not. Nothing else decides.
fn choose(md: bool, json: bool, verbose: bool, terminal: Terminal) -> Format {
    if md {
        Format::Md
    } else if json || !terminal.stdout {
        Format::Json
    } else {
        Format::Pretty(Style::new(terminal, verbose))
    }
}

/// The format of an error printed before the command line is parsed, chosen as [`choose`] does
/// from the arguments as they are written.
fn requested(args: &[OsString], terminal: Terminal) -> Format {
    let given = |flags: &[&str]| args.iter().skip(1).any(|a| flags.iter().any(|f| a == f));
    choose(
        given(&["--md"]),
        given(&["--json"]),
        given(&["-v", "--verbose"]),
        terminal,
    )
}
