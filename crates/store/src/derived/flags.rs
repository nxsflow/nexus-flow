//! A ticket's `flags` (RFC 0002, "Derived state"): each a string, in the order the RFC lists
//! them, so every reader prints the same list.

/// What a ticket is flagged for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    /// It is in a dependency cycle.
    pub cycle: bool,
    /// It is `in_progress` and its assignee is a member that is no longer one.
    pub holder_gone: bool,
}

impl Flags {
    /// The flags, in the RFC's order.
    pub(crate) fn list(self) -> Vec<String> {
        [(self.cycle, "cycle"), (self.holder_gone, "holder_gone")]
            .into_iter()
            .filter(|(set, _)| *set)
            .map(|(_, flag)| flag.to_owned())
            .collect()
    }
}
