//! The terminal in raw mode while the setup reads keys one by one (RFC 0012, "Which endpoints a
//! build offers"): no line editing, no echo, and Ctrl-C as a byte rather than a signal, so `nxs`
//! puts the terminal back before it ends. Only the process's own stdin is put in raw mode, and
//! only on unix, the platforms `nxs` is released for.

/// The terminal's settings from before raw mode, put back when this is dropped.
pub struct Raw {
    #[cfg(unix)]
    saved: rustix::termios::Termios,
}

impl Raw {
    /// Puts the process's stdin in raw mode; `None` when it is no terminal.
    #[cfg(unix)]
    pub fn enter() -> Option<Raw> {
        use rustix::termios::{
            tcgetattr, tcsetattr, LocalModes, OptionalActions, SpecialCodeIndex,
        };
        let stdin = std::io::stdin();
        let saved = tcgetattr(&stdin).ok()?;
        let mut raw = saved.clone();
        raw.local_modes
            .remove(LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG);
        raw.special_codes[SpecialCodeIndex::VMIN] = 1;
        raw.special_codes[SpecialCodeIndex::VTIME] = 0;
        tcsetattr(&stdin, OptionalActions::Now, &raw).ok()?;
        Some(Raw { saved })
    }

    /// Raw mode is not offered on this platform.
    #[cfg(not(unix))]
    pub fn enter() -> Option<Raw> {
        None
    }

    /// What puts the terminal back, for a thread that ends the process.
    pub fn restorer(&self) -> impl Fn() + Send + 'static {
        #[cfg(unix)]
        let saved = self.saved.clone();
        move || {
            #[cfg(unix)]
            let _ = rustix::termios::tcsetattr(
                std::io::stdin(),
                rustix::termios::OptionalActions::Now,
                &saved,
            );
        }
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        (self.restorer())();
    }
}
