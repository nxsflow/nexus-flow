//! v2's `nxs` binary on the library seam (RFC 0001).

use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

use nexus_flow_facade::Options;
use nxs::Terminal;

/// How long a command that writes waits for another that writes the same database (NXS-668).
const WRITE_LOCK_WAIT: Duration = Duration::from_secs(60);

fn main() {
    nexus_flow_facade::write_lock::enable(WRITE_LOCK_WAIT, |database| {
        eprintln!(
            "nxs: waiting for another nxs command that writes {} (at most {}s)",
            database.display(),
            WRITE_LOCK_WAIT.as_secs()
        );
    });
    let dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let stdout = std::io::stdout().is_terminal();
    let env = |name: &str| std::env::var_os(name);
    let measured = terminal_size::terminal_size().map(|(w, _)| usize::from(w.0));
    let terminal = Terminal::new(stdout, Terminal::width(env, measured), env);
    let mut lines = std::io::stdout();
    let outcome = nxs::run_to(
        terminal,
        std::env::args_os(),
        &dir,
        Options::from_env,
        &mut lines,
    );
    let _ = std::io::stdout().write_all(&outcome.stdout);
    let _ = std::io::stderr().write_all(&outcome.stderr);
    std::process::exit(outcome.code);
}
