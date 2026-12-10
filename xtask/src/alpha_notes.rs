//! The raw notes of an alpha (NXS-358): every fragment since the previous alpha, as the body of
//! its GitHub prerelease. A header line says that an alpha is on no update channel and names the
//! previous alpha; then one `## <group>` per type that has fragments, in the order below, each
//! fragment under `### <tickets>` with its summary and its sections. `internal` fragments are left
//! out: a reader of the notes does not see them.

use crate::fragments::{Fragment, Kind};

/// The groups of the notes, in the order they are printed.
const GROUPS: [(Kind, &str); 5] = [
    (Kind::Breaking, "Breaking"),
    (Kind::Feature, "Features"),
    (Kind::Fix, "Fixes"),
    (Kind::Deprecation, "Deprecations"),
    (Kind::Security, "Security"),
];

/// The notes of an alpha whose previous alpha is `previous`, from its `fragments`, which keep the
/// order they are given in within their group.
pub fn render(previous: Option<&str>, fragments: &[Fragment]) -> String {
    let mut blocks = vec![format!(
        "Alpha, not on any update channel. Previous alpha: {}.",
        previous.unwrap_or("none")
    )];
    for (kind, title) in GROUPS {
        let mut group = fragments.iter().filter(|f| f.kind == kind).peekable();
        if group.peek().is_none() {
            continue;
        }
        blocks.push(format!("## {title}"));
        for fragment in group {
            blocks.push(format!("### {}", fragment.tickets.join(", ")));
            blocks.push(fragment.summary.trim().to_owned());
            for (section, body) in &fragment.sections {
                blocks.push(format!("#### {}", section.heading()));
                blocks.push(body.trim().to_owned());
            }
        }
    }
    let mut notes = blocks.join("\n\n");
    notes.push('\n');
    notes
}

#[cfg(test)]
#[path = "alpha_notes_tests.rs"]
mod tests;
