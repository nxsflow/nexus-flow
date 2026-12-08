//! `ready(now)`, `blocked` and `deferred(now)` (RFC 0002, "Derived state"), from what the walk
//! over `dependsOn` found and whether the request the ticket waits for blocks it (RFC 0009, "A
//! request blocks the tickets that wait for it"). Each is `None`, not known, when it turns on a dependency whose
//! resolution is not known: a done one, for a caller without a checkout. The values combine as
//! three-valued logic, so a ticket that some dependency blocks for certain is blocked, whatever
//! the others are.

/// What a ticket's readiness is derived from.
pub(crate) struct Facts<'a> {
    /// `status` is `open`.
    pub open: bool,
    /// `archivedAt` is set.
    pub archived: bool,
    /// It is in a dependency cycle.
    pub cycle: bool,
    /// Whether each dependency the local copy holds is resolved.
    pub deps: &'a [Option<bool>],
    /// The request it names blocks it ([`super::request_block`]).
    pub request: bool,
    /// `deferUntil` is set and after now.
    pub later: bool,
}

/// A ticket's `ready`, `blocked` and `deferred`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Readiness {
    pub ready: Option<bool>,
    pub blocked: Option<bool>,
    pub deferred: Option<bool>,
}

impl Readiness {
    pub(crate) fn of(facts: &Facts) -> Readiness {
        let active = Some(facts.open && !facts.archived);
        let mut unresolved = Some(facts.cycle || facts.request);
        for resolved in facts.deps {
            unresolved = or(unresolved, not(*resolved));
        }
        let blocked = and(active, unresolved);
        Readiness {
            ready: and(and(active, not(unresolved)), Some(!facts.later)),
            blocked,
            deferred: and(and(active, not(blocked)), Some(facts.later)),
        }
    }
}

/// Whether a dependency is resolved: deleted, closed as `done` and on main, or closed as
/// `canceled` or `replaced`. `on_main` is the dependency's, `None` when not known.
pub(crate) fn resolved(
    deleted: bool,
    status: Option<&str>,
    resolution: Option<&str>,
    on_main: Option<bool>,
) -> Option<bool> {
    match (status, resolution) {
        _ if deleted => Some(true),
        (Some("closed"), Some("done")) => on_main,
        (Some("closed"), Some("canceled" | "replaced")) => Some(true),
        _ => Some(false),
    }
}

fn not(a: Option<bool>) -> Option<bool> {
    a.map(|a| !a)
}

fn and(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn or(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    not(and(not(a), not(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(
        deps: &[Option<bool>],
        cycle: bool,
        later: bool,
    ) -> (Option<bool>, Option<bool>, Option<bool>) {
        let r = Readiness::of(&Facts {
            open: true,
            archived: false,
            cycle,
            deps,
            request: false,
            later,
        });
        (r.ready, r.blocked, r.deferred)
    }

    const T: Option<bool> = Some(true);
    const F: Option<bool> = Some(false);

    #[test]
    fn an_unknown_dependency_makes_readiness_unknown_unless_another_blocks_for_certain() {
        assert_eq!(of(&[T, None], false, false), (None, None, F));
        assert_eq!(of(&[None, F], false, false), (F, T, F));
        assert_eq!(
            of(&[None], true, false),
            (F, T, F),
            "a cycle blocks for certain"
        );
        assert_eq!(of(&[T, T], false, false), (T, F, F));
    }

    #[test]
    fn a_blocking_request_blocks_for_certain() {
        let r = Readiness::of(&Facts {
            open: true,
            archived: false,
            cycle: false,
            deps: &[None],
            request: true,
            later: false,
        });
        assert_eq!((r.ready, r.blocked, r.deferred), (F, T, F));
    }

    #[test]
    fn a_later_defer_defers_only_what_is_not_blocked() {
        assert_eq!(of(&[], false, true), (F, F, T));
        assert_eq!(of(&[F], false, true), (F, T, F));
        assert_eq!(of(&[None], false, true), (F, None, None));
    }
}
