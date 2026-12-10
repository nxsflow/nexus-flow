//! The tickets part of `nxs prime` (RFC 0003, "`nxs prime`", "The tickets"): the role file's
//! `prime` block chooses it, and it prints what the ticket command it names prints, from the
//! local copy. `tickets: next` is `{kind: "next", limit, next}`, with `next` what
//! `nxs ticket next --limit <limit>` prints; `tickets: own` is `{kind: "own", ticket}`, with
//! `ticket` what `nxs ticket show <ticket_key>` prints, or `null` when the role record names no
//! ticket or the local copy does not hold it. In Markdown the part stands under "# Next tickets"
//! or "# Your ticket", and on the screen under "Next tickets" or "Your ticket"; when `own` finds
//! no ticket, the line under the heading says why.

use nexus_flow_facade::{Engine, PrimeTickets, SessionRole};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::ticket::lanes;
use crate::cmd::ticket::list::Next;
use crate::cmd::ticket::record::Record;
use crate::error::CliError;
use crate::output::{Render, Style};

/// The tickets part.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Tickets {
    /// `tickets: next`.
    Next {
        /// The limit applied: the block's, or 7.
        limit: u8,
        /// What `nxs ticket next --limit <limit>` prints.
        next: Next,
    },
    /// `tickets: own`.
    Own {
        /// What `nxs ticket show <ticket_key>` prints; `None` when there is no ticket to show.
        ticket: Option<Box<Record>>,
        /// Why there is no ticket to show, read only when `ticket` is `None`; not in JSON.
        #[serde(skip)]
        absent: Absent,
    },
}

/// Why `tickets: own` shows no ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Absent {
    /// The role record names no ticket.
    NotNamed,
    /// The record names a ticket the local copy does not hold yet.
    NotInCopy,
}

impl Tickets {
    /// The part from the local copy, for the block's `tickets` and the session's role record:
    /// `next` as `nxs ticket next --limit <limit>` reads it, `own` as `nxs ticket show
    /// <ticket_key>` does. It does not sync.
    pub fn read(
        engine: &Engine,
        chosen: PrimeTickets,
        role: &SessionRole,
    ) -> Result<Tickets, CliError> {
        Ok(match chosen {
            PrimeTickets::Next { limit } => Tickets::Next {
                limit,
                next: lanes::next_limited(engine, usize::from(limit))?,
            },
            PrimeTickets::Own => match (&role.ticket, &role.ticket_key) {
                (None, _) => Tickets::Own {
                    ticket: None,
                    absent: Absent::NotNamed,
                },
                (Some(_), None) => Tickets::Own {
                    ticket: None,
                    absent: Absent::NotInCopy,
                },
                (Some(_), Some(key)) => Tickets::Own {
                    ticket: Some(Box::new(block_on(engine.ticket(key))?.into())),
                    absent: Absent::NotInCopy,
                },
            },
        })
    }

    /// The part in Markdown: "# Next tickets" over what `nxs ticket next --md` prints, or
    /// "# Your ticket" over what `nxs ticket show --md` prints, or the line that says why there
    /// is none.
    pub fn markdown(&self) -> String {
        match self {
            Tickets::Next { next, .. } => format!("# Next tickets\n\n{}", next.markdown()),
            Tickets::Own {
                ticket: Some(ticket),
                ..
            } => format!("# Your ticket\n\n{}", ticket.markdown()),
            Tickets::Own {
                ticket: None,
                absent,
            } => format!("# Your ticket\n\n{}\n", absent.line("`nxs sync`")),
        }
    }

    /// The part for a person: "Next tickets" over the `nxs ticket next` screen, or "Your
    /// ticket" over the `nxs ticket show` screen, or the line that says why there is none,
    /// dimmed and without the Markdown's backticks.
    pub fn pretty(&self, style: &Style) -> String {
        match self {
            Tickets::Next { next, .. } => format!("Next tickets\n{}", next.pretty(style)),
            Tickets::Own {
                ticket: Some(ticket),
                ..
            } => format!("Your ticket\n{}", ticket.pretty(style)),
            Tickets::Own {
                ticket: None,
                absent,
            } => format!("Your ticket\n{}\n", style.dim(&absent.line("nxs sync"))),
        }
    }
}

impl Absent {
    /// The line that says why, with `sync` naming the command that fetches the ticket.
    fn line(self, sync: &str) -> String {
        match self {
            Absent::NotNamed => "The role record names no ticket.".to_owned(),
            Absent::NotInCopy => {
                format!("The ticket is not in the local copy yet; {sync} fetches it.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::ticket::list::Listed;

    fn plain() -> Style {
        Style {
            color: false,
            width: 80,
            verbose: false,
            now: 0,
        }
    }

    #[test]
    fn next_shows_the_ticket_next_screen_under_its_heading() {
        let next = Next(Listed::All(Vec::new()));
        let screen_of_next = next.pretty(&plain());
        let part = Tickets::Next { limit: 7, next };

        assert_eq!(
            part.pretty(&plain()),
            format!("Next tickets\n{screen_of_next}")
        );
        assert_eq!(
            part.markdown(),
            format!(
                "# Next tickets\n\n{}",
                Next(Listed::All(Vec::new())).markdown()
            )
        );
    }

    #[test]
    fn own_without_a_ticket_says_why_under_its_heading() {
        let own = |absent| Tickets::Own {
            ticket: None,
            absent,
        };

        assert_eq!(
            own(Absent::NotNamed).pretty(&plain()),
            "Your ticket\nThe role record names no ticket.\n"
        );
        assert_eq!(
            own(Absent::NotInCopy).pretty(&plain()),
            "Your ticket\nThe ticket is not in the local copy yet; nxs sync fetches it.\n"
        );
        assert_eq!(
            own(Absent::NotNamed).markdown(),
            "# Your ticket\n\nThe role record names no ticket.\n"
        );
        assert_eq!(
            own(Absent::NotInCopy).markdown(),
            "# Your ticket\n\nThe ticket is not in the local copy yet; `nxs sync` fetches it.\n"
        );
    }

    #[test]
    fn own_without_a_ticket_is_null_in_json() {
        let part = Tickets::Own {
            ticket: None,
            absent: Absent::NotInCopy,
        };

        assert_eq!(
            serde_json::to_string(&part).unwrap(),
            r#"{"kind":"own","ticket":null}"#
        );
    }
}
