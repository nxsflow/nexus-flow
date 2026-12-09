use super::*;
use crate::fragments;

fn fragment(kind: &str, tickets: &str, summary: &str, body: &str) -> Fragment {
    let introduced = if kind == "fix" {
        "introduced: cycle\n"
    } else {
        ""
    };
    fragments::parse(&format!(
        "---\ntype: {kind}\ntickets: [{tickets}]\n{introduced}---\n{summary}\n\n{body}"
    ))
    .unwrap()
}

#[test]
fn the_notes_group_by_type_in_a_fixed_order_and_leave_internal_out() {
    let fragments = vec![
        fragment("internal", "NXS-1", "Plumbing.", ""),
        fragment("security", "NXS-2", "A dependency upgrade.", ""),
        fragment(
            "fix",
            "NXS-3",
            "Sync no longer hangs.",
            "## Symptom\nS.\n\n## When\nW.\n\n## Cause\nC.\n\n## Fix\nF.\n",
        ),
        fragment(
            "feature",
            "NXS-4, NXS-5",
            "Tickets can be searched.",
            "## Problem\nP.\n\n## Use\n`nxs ticket search`.\n",
        ),
        fragment(
            "breaking",
            "NXS-6",
            "A flag is renamed.",
            "## Problem\nP.\n\n## Use\nU.\n\n## Migration\nM.\n",
        ),
        fragment("deprecation", "NXS-7", "`--old` goes.", ""),
    ];

    let notes = render(Some("v0.700.0-alpha.1"), &fragments);

    assert_eq!(
        notes,
        "Alpha, not on any update channel. Previous alpha: v0.700.0-alpha.1.\n\
         \n\
         ## Breaking\n\
         \n\
         ### NXS-6\n\
         \n\
         A flag is renamed.\n\
         \n\
         #### Problem\n\nP.\n\n#### Use\n\nU.\n\n#### Migration\n\nM.\n\
         \n\
         ## Features\n\
         \n\
         ### NXS-4, NXS-5\n\
         \n\
         Tickets can be searched.\n\
         \n\
         #### Problem\n\nP.\n\n#### Use\n\n`nxs ticket search`.\n\
         \n\
         ## Fixes\n\
         \n\
         ### NXS-3\n\
         \n\
         Sync no longer hangs.\n\
         \n\
         #### Symptom\n\nS.\n\n#### When\n\nW.\n\n#### Cause\n\nC.\n\n#### Fix\n\nF.\n\
         \n\
         ## Deprecations\n\
         \n\
         ### NXS-7\n\
         \n\
         `--old` goes.\n\
         \n\
         ## Security\n\
         \n\
         ### NXS-2\n\
         \n\
         A dependency upgrade.\n"
    );
}

#[test]
fn the_first_alpha_names_no_previous_and_a_type_without_fragments_has_no_heading() {
    let fragments = vec![
        fragment("feature", "NXS-9", "B.", "## Problem\nP.\n\n## Use\nU.\n"),
        fragment("feature", "NXS-8", "A.", "## Problem\nP.\n\n## Use\nU.\n"),
    ];

    let notes = render(None, &fragments);

    assert!(
        notes.starts_with(
            "Alpha, not on any update channel. Previous alpha: none.\n\n## Features\n"
        ),
        "{notes}"
    );
    assert!(!notes.contains("## Fixes"), "{notes}");
    // The fragments keep the order they are given in (next-version sorts them by path).
    assert!(notes.find("NXS-9").unwrap() < notes.find("NXS-8").unwrap());
}
