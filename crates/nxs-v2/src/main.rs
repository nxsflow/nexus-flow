//! v2's `nxs` binary on the library seam (RFC 0001), built as `nxs-v2` until the cut-over (NEX-194)
//! names it `nxs`.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use nexus_flow_seam::Options;
use nxs_v2::Terminal;

fn main() {
    let dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let stdout = std::io::stdout().is_terminal();
    let terminal = Terminal::new(stdout, width(), |name| std::env::var_os(name));
    let outcome = nxs_v2::run_in(terminal, std::env::args_os(), &dir, Options::from_env);
    let _ = std::io::stdout().write_all(&outcome.stdout);
    let _ = std::io::stderr().write_all(&outcome.stderr);
    std::process::exit(outcome.code);
}

/// The terminal's width as the shell gives it in `COLUMNS`, when it does.
fn width() -> Option<usize> {
    std::env::var("COLUMNS")
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|&w| w > 0)
}
