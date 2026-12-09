//! The topic filter of `nxs prime`'s decisions part (RFC 0003, "`nxs prime`"): the role file's
//! `prime` block names `topics`, and the part holds only the decisions in force with one of them
//! or with `all`. `decision_topics` lists them as they were applied: sorted, without repeats, then
//! `all`.

use crate::output::Style;

/// The topics a block's `topics` apply: sorted, without repeats, then `all`; `None` without
/// topics, when the part holds every decision in force.
pub fn applied(topics: &[String]) -> Option<Vec<String>> {
    if topics.is_empty() {
        return None;
    }
    let mut applied: Vec<String> = topics.iter().filter(|t| *t != "all").cloned().collect();
    applied.sort();
    applied.dedup();
    applied.push("all".to_owned());
    Some(applied)
}

/// The line that says the part is filtered: "Only the topics review, rfc and all; `nxs decision
/// list --current` prints every decision in force."
pub fn markdown(topics: &[String]) -> String {
    format!(
        "Only the topics {}; `nxs decision list --current` prints every decision in force.\n",
        listed(topics)
    )
}

/// The same line for a person, dimmed and without the Markdown's backticks.
pub fn pretty(topics: &[String], style: &Style) -> String {
    let line = format!(
        "Only the topics {}; nxs decision list --current prints every decision in force.",
        listed(topics)
    );
    format!("{}\n", style.dim(&line))
}

/// `a`, `a and b`, `a, b and c`.
fn listed(topics: &[String]) -> String {
    match topics {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn the_applied_topics_are_sorted_unique_then_all() {
        assert_eq!(applied(&[]), None);
        assert_eq!(
            applied(&owned(&["tickets", "rfc", "review", "rfc", "all"])),
            Some(owned(&["review", "rfc", "tickets", "all"]))
        );
        assert_eq!(applied(&owned(&["all"])), Some(owned(&["all"])));
    }

    #[test]
    fn the_line_lists_the_topics_with_and_before_the_last() {
        assert_eq!(
            markdown(&owned(&["review", "rfc", "tickets", "all"])),
            "Only the topics review, rfc, tickets and all; `nxs decision list --current` prints every decision in force.\n"
        );
        assert_eq!(
            markdown(&owned(&["review", "all"])),
            "Only the topics review and all; `nxs decision list --current` prints every decision in force.\n"
        );
        assert_eq!(
            markdown(&owned(&["all"])),
            "Only the topics all; `nxs decision list --current` prints every decision in force.\n"
        );
    }
}
