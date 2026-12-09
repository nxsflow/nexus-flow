//! What `nxs` knows of where it prints (NXS-330): whether stdout is a terminal, whether colour is
//! wanted there, and the terminal's width, `COLUMNS` when it is set, else what the terminal
//! reports, else [`DEFAULT_WIDTH`]. `main.rs` reads them from the process; a test names them. Only whether stdout is a terminal chooses the format; no other environment variable does.

use std::ffi::OsString;

/// The width of a terminal whose width is not known.
pub const DEFAULT_WIDTH: usize = 100;

/// Where `nxs` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminal {
    /// stdout is a terminal, so a person reads it.
    pub stdout: bool,
    /// Colour is on.
    pub color: bool,
    /// The terminal's width in columns.
    pub width: usize,
}

impl Terminal {
    /// stdout is not a terminal: an agent's tool or a pipe reads it.
    pub const NONE: Terminal = Terminal {
        stdout: false,
        color: false,
        width: DEFAULT_WIDTH,
    };

    /// A terminal when `stdout` is one, `width` columns wide, or [`DEFAULT_WIDTH`] when that is
    /// not known; `env` reads the process's environment. Colour is off when `NO_COLOR` is set or
    /// `TERM` is `dumb`.
    pub fn new(
        stdout: bool,
        width: Option<usize>,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Terminal {
        let no_color = env("NO_COLOR").is_some() || env("TERM").is_some_and(|t| t == "dumb");
        Terminal {
            stdout,
            color: stdout && !no_color,
            width: width.unwrap_or(DEFAULT_WIDTH),
        }
    }

    /// The terminal's width: `COLUMNS` when `env` sets it to a positive number, otherwise
    /// `measured`, what the terminal reports.
    pub fn width(env: impl Fn(&str) -> Option<OsString>, measured: Option<usize>) -> Option<usize> {
        env("COLUMNS")
            .and_then(|c| c.to_str()?.trim().parse::<usize>().ok())
            .filter(|&w| w > 0)
            .or(measured)
            .filter(|&w| w > 0)
    }
}
