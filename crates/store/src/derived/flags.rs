//! A ticket's `flags` (RFC 0002, "Derived state"): each a string, in the order the RFC lists
//! them, so every reader prints the same list.

use crate::tickets::time;
use crate::tickets::WorkLink;

/// What a ticket is flagged for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    /// It is in a dependency cycle.
    pub cycle: bool,
    /// It is `in_progress` and its assignee is a member that is no longer one.
    pub holder_gone: bool,
    /// A PR linked to it was closed without merge after its last close.
    pub pr_closed_unmerged: bool,
    /// The request it waits for blocks it (RFC 0009).
    pub waits_for_request: bool,
}

impl Flags {
    /// The flags, in the RFC's order.
    pub(crate) fn list(self) -> Vec<String> {
        [
            (self.cycle, "cycle"),
            (self.holder_gone, "holder_gone"),
            (self.pr_closed_unmerged, "pr_closed_unmerged"),
            (self.waits_for_request, "waits_for_request"),
        ]
        .into_iter()
        .filter(|(set, _)| *set)
        .map(|(_, flag)| flag.to_owned())
        .collect()
    }
}

/// Whether a PR of `work` was closed without merge after the ticket's last close, at `closed_at`;
/// `state_at` holds, beside each link of `work`, the instant its state was last set. A closed PR
/// counts as closed after the last close when the ticket is not `closed`, has no `closedAt`, or
/// was closed before the link's `stateAt`, or, for a link written before `stateAt` existed,
/// before the PR was linked (NEX-255).
pub(crate) fn pr_closed_unmerged(
    closed: bool,
    closed_at: Option<&str>,
    work: &[WorkLink],
    state_at: &[Option<String>],
) -> bool {
    let closed_at = closed_at.filter(|_| closed).and_then(time::seconds);
    work.iter()
        .zip(state_at)
        .filter(|(l, _)| l.kind == "pr" && l.state.as_deref() == Some("closed"))
        .any(|(l, state_at)| match closed_at {
            None => true,
            Some(close) => state_at
                .as_deref()
                .or(l.created_at.as_deref())
                .and_then(time::seconds)
                .is_some_and(|set| set > close),
        })
}
