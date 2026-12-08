//! `focus` (RFC 0005, "Ranking"), derived on read and never stored: the walk over epics and
//! dependencies in the repository space, from the tickets that serve each goal in focus.
//!
//! A ticket is `direct` when it serves a goal in focus. It is `inherited` when it is not `direct`,
//! but its epic is `direct` or `inherited`, or it is an unresolved dependency of a ticket that is,
//! to any depth. It is `none` otherwise. A ticket in focus ranks by one goal: the first in the
//! order among those it serves or inherits. The walk takes the goals in their order and, from the
//! tickets that serve each, reaches every ticket no earlier goal reached; so each ticket gets the
//! first goal that reaches it, and a cycle of links ends the walk instead of repeating it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;

/// What a ticket's focus is derived from: its epic, and the dependencies that are not resolved
/// for certain.
pub(crate) struct Links<T> {
    pub parent: Option<T>,
    pub unresolved: Vec<T>,
}

/// A ticket's focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Focus {
    Direct,
    Inherited,
    None,
}

impl Focus {
    /// The focus as a ticket's JSON prints it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Focus::Direct => "direct",
            Focus::Inherited => "inherited",
            Focus::None => "none",
        }
    }
}

/// The focus of each ticket of `tickets`, and for one in focus the index of its goal in
/// `serving`, which lists, for each goal in focus in its order, the tickets that serve it. A
/// ticket `serving` names that `tickets` does not hold is left out of the walk.
pub(crate) fn walk<T: Copy + Eq + Hash>(
    tickets: &HashMap<T, Links<T>>,
    serving: &[Vec<T>],
) -> HashMap<T, (Focus, Option<usize>)> {
    let mut reaches: HashMap<T, Vec<T>> = HashMap::new();
    for (&id, links) in tickets {
        if let Some(parent) = links.parent {
            reaches.entry(parent).or_default().push(id);
        }
        reaches.entry(id).or_default().extend(&links.unresolved);
    }
    let direct: HashSet<T> = serving.iter().flatten().copied().collect();
    let mut goal_of: HashMap<T, usize> = HashMap::new();
    for (goal, served) in serving.iter().enumerate() {
        let mut queue: VecDeque<T> = served.iter().copied().collect();
        while let Some(id) = queue.pop_front() {
            if !tickets.contains_key(&id) || goal_of.contains_key(&id) {
                continue;
            }
            goal_of.insert(id, goal);
            queue.extend(reaches.get(&id).into_iter().flatten().copied());
        }
    }
    tickets
        .keys()
        .map(|&id| {
            let goal = goal_of.get(&id).copied();
            let focus = match goal {
                Some(_) if direct.contains(&id) => Focus::Direct,
                Some(_) => Focus::Inherited,
                None => Focus::None,
            };
            (id, (focus, goal))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(parent: Option<u32>, unresolved: &[u32]) -> Links<u32> {
        Links {
            parent,
            unresolved: unresolved.to_vec(),
        }
    }

    #[test]
    fn a_goal_reaches_the_children_and_the_unresolved_dependencies_to_any_depth() {
        let tickets = HashMap::from([
            (1, links(None, &[2])),
            (2, links(None, &[3])),
            (3, links(None, &[])),
            (4, links(Some(1), &[])),
            (5, links(Some(4), &[])),
            (6, links(None, &[])),
        ]);

        let walked = walk(&tickets, &[vec![1]]);

        assert_eq!(walked[&1], (Focus::Direct, Some(0)));
        for id in [2, 3, 4, 5] {
            assert_eq!(walked[&id], (Focus::Inherited, Some(0)), "{id}");
        }
        assert_eq!(walked[&6], (Focus::None, None));
    }

    #[test]
    fn a_ticket_takes_the_first_goal_that_reaches_it_and_stays_direct() {
        let tickets = HashMap::from([(1, links(None, &[2])), (2, links(None, &[]))]);

        let walked = walk(&tickets, &[vec![1], vec![2]]);

        assert_eq!(walked[&2], (Focus::Direct, Some(0)));
    }

    #[test]
    fn a_cycle_of_links_ends_the_walk() {
        let tickets = HashMap::from([(1, links(None, &[2])), (2, links(None, &[1]))]);

        let walked = walk(&tickets, &[vec![2]]);

        assert_eq!(walked[&1], (Focus::Inherited, Some(0)));
    }

    #[test]
    fn a_ticket_the_walk_does_not_hold_is_left_out() {
        let tickets = HashMap::from([(1, links(None, &[]))]);

        let walked = walk(&tickets, &[vec![9]]);

        assert_eq!(walked.len(), 1);
        assert_eq!(walked[&1], (Focus::None, None));
    }
}
