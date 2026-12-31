//! The blocks of a rendering, and the three-way merge of a change from git onto the body
//! (RFC 0004, "From git into the space"). A rendering separates its top-level blocks with a blank
//! line, and a list is one block; the blocks are read with the CommonMark reading the rendering
//! writes for (GitHub's tables, strikethrough and task lists), so a blank line inside a fenced
//! code block splits nothing.
//!
//! The merge works on three lists of blocks: the old file's (at the body's `commit`), the body's,
//! and the new file's. Between two blocks all three still hold unchanged, a region the change from
//! git left alone keeps the body's blocks; a region the body already holds as the new file has it
//! is left alone too; any other region takes the new file's blocks, so a block edited in the space
//! and changed differently on the base branch takes the base branch's form.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser};

/// The top-level blocks of `markdown`, each without the newlines around it.
pub(crate) fn blocks(markdown: &str) -> Vec<String> {
    ranges(markdown)
        .into_iter()
        .map(|r| markdown[r].to_owned())
        .collect()
}

/// Where each top-level block of `markdown` stands in it, without the newlines around it.
pub(crate) fn ranges(markdown: &str) -> Vec<Range<usize>> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    start = range.start;
                }
                depth += 1;
            }
            Event::End(_) => {
                depth -= 1;
                if depth == 0 {
                    push(&mut out, markdown, start..range.end);
                }
            }
            _ if depth == 0 => push(&mut out, markdown, range),
            _ => {}
        }
    }
    out
}

fn push(out: &mut Vec<Range<usize>>, markdown: &str, range: Range<usize>) {
    let text = &markdown[range.clone()];
    let start = range.start + (text.len() - text.trim_start_matches('\n').len());
    let end = range.end - (text.len() - text.trim_end_matches('\n').len());
    if start < end {
        out.push(start..end);
    }
}

/// One region of the body to replace: the body's blocks `start..end` become `blocks`. `clean`
/// when the body still holds the region as the old side had it; otherwise the body changed it
/// too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) blocks: Vec<String>,
    pub(crate) clean: bool,
}

/// The regions of `body` the change from `old` to `new` rewrites, in document order.
pub(crate) fn merge(old: &[String], body: &[String], new: &[String]) -> Vec<Hunk> {
    let to_new = matches(old, new);
    let to_body = matches(old, body);
    // The blocks of `old` all three still hold, with where they stand in `new` and `body`.
    let mut stable: Vec<(usize, usize, usize)> = Vec::new();
    for (o, n) in to_new {
        if let Some(&(_, b)) = to_body.iter().find(|(ob, _)| *ob == o) {
            if stable.last().is_none_or(|&(_, ln, lb)| n > ln && b > lb) {
                stable.push((o, n, b));
            }
        }
    }
    let mut hunks = Vec::new();
    let mut previous = (0, 0, 0);
    let ends = stable
        .iter()
        .map(|&(o, n, b)| ((o, n, b), (o + 1, n + 1, b + 1)))
        .chain(std::iter::once((
            (old.len(), new.len(), body.len()),
            (0, 0, 0),
        )));
    for ((o, n, b), next) in ends {
        let (old_region, new_region, body_region) = (
            &old[previous.0..o],
            &new[previous.1..n],
            &body[previous.2..b],
        );
        if old_region != new_region && body_region != new_region {
            hunks.push(Hunk {
                start: previous.2,
                end: b,
                blocks: new_region.to_vec(),
                clean: body_region == old_region,
            });
        }
        previous = next;
    }
    hunks
}

/// The pairs of positions of a longest common subsequence of `a` and `b`, in order.
pub(crate) fn matches(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let mut lengths = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lengths[i][j] = if a[i] == b[j] {
                lengths[i + 1][j + 1] + 1
            } else {
                lengths[i + 1][j].max(lengths[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if lengths[i + 1][j] >= lengths[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// One anchored edit: the Markdown `quote`, which occurs exactly once in the body, becomes
/// `replacement`; or, with no quote, `replacement` is appended to an empty body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    Replace { quote: String, replacement: String },
    Append { markdown: String },
}

/// The anchored edits that apply `hunks` to `body`, in the order they are to be written, each
/// quote occurring exactly once in the body as the edits before it left it.
pub(crate) fn edits(body: &[String], hunks: &[Hunk]) -> Vec<Edit> {
    let mut current: Vec<String> = body.to_vec();
    let mut out = Vec::new();
    // From the end, so the positions of the hunks before stay as they are.
    for hunk in hunks.iter().rev() {
        let (mut start, mut end) = (hunk.start, hunk.end);
        let mut replacement = hunk.blocks.clone();
        if current.is_empty() {
            out.push(Edit::Append {
                markdown: replacement.join("\n\n"),
            });
            current = replacement;
            continue;
        }
        // A quote holds at least one block, and a replacement keeps the blocks around it, so a
        // pure insertion or deletion quotes its neighbour.
        loop {
            let unique = start < end && {
                let quote = current[start..end].join("\n\n");
                current.join("\n\n").matches(&quote).count() == 1
            };
            if unique && !replacement.is_empty() {
                break;
            }
            if start > 0 {
                start -= 1;
                replacement.insert(0, current[start].clone());
            } else if end < current.len() {
                replacement.push(current[end].clone());
                end += 1;
            } else {
                break;
            }
        }
        out.push(Edit::Replace {
            quote: current[start..end].join("\n\n"),
            replacement: replacement.join("\n\n"),
        });
        current.splice(start..end, replacement);
    }
    out
}

/// The planned edits as one anchored edit at the version read.
pub(crate) fn anchored(
    reading: &nocentraldb::RichTextReading,
    planned: &[Edit],
) -> nocentraldb::RichTextEdit {
    planned.iter().fold(
        nocentraldb::RichTextEdit::at(reading.version()),
        |edit, step| match step {
            Edit::Replace { quote, replacement } => {
                edit.replace(quote.as_str(), replacement.as_str())
            }
            Edit::Append { markdown } => edit.append(markdown.as_str()),
        },
    )
}

/// The anchored edit that turns the body read into `markdown`, block by block; `None` when the
/// two have the same blocks.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn rewrite(
    reading: &nocentraldb::RichTextReading,
    markdown: &str,
) -> Option<nocentraldb::RichTextEdit> {
    let planned = plan(reading.markdown(), markdown);
    (!planned.is_empty()).then(|| anchored(reading, &planned))
}

/// The anchored edits, block by block, that turn the body `current` into `markdown`.
pub(crate) fn plan(current: &str, markdown: &str) -> Vec<Edit> {
    let body = blocks(current);
    edits(&body, &merge(&body, &body, &blocks(markdown)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(blocks: &[&str]) -> Vec<String> {
        blocks.iter().map(|b| (*b).to_owned()).collect()
    }

    #[test]
    fn a_fenced_code_block_with_a_blank_line_is_one_block() {
        let md = "# A\n\n```\nx\n\ny\n```\n\n- one\n- two\n\nEnd.";
        assert_eq!(
            blocks(md),
            v(&["# A", "```\nx\n\ny\n```", "- one\n- two", "End."])
        );
    }

    #[test]
    fn a_change_from_git_replaces_only_its_block() {
        let old = v(&["A", "B", "C"]);
        let new = v(&["A", "B2", "C"]);
        let hunks = merge(&old, &old, &new);
        assert_eq!(
            hunks,
            vec![Hunk {
                start: 1,
                end: 2,
                clean: true,
                blocks: v(&["B2"])
            }]
        );
        assert_eq!(
            edits(&old, &hunks),
            vec![Edit::Replace {
                quote: "B".into(),
                replacement: "B2".into()
            }]
        );
    }

    #[test]
    fn an_edit_in_the_space_and_a_change_of_another_block_both_stay() {
        let old = v(&["A", "B", "C", "D"]);
        let body = v(&["A", "B", "C-space", "D"]);
        let new = v(&["A-git", "B", "C", "D"]);
        let hunks = merge(&old, &body, &new);
        assert_eq!(
            hunks,
            vec![Hunk {
                start: 0,
                end: 1,
                clean: true,
                blocks: v(&["A-git"])
            }]
        );
    }

    #[test]
    fn a_change_the_body_already_holds_is_not_written_twice() {
        let old = v(&["A", "B", "C"]);
        let new = v(&["A", "B", "New", "C"]);
        assert_eq!(merge(&old, &new, &new), vec![]);
    }

    #[test]
    fn a_conflict_takes_the_base_branch_form() {
        let old = v(&["A", "B", "C"]);
        let body = v(&["A", "B-space", "C"]);
        let new = v(&["A", "B-git", "C"]);
        assert_eq!(
            merge(&old, &body, &new),
            vec![Hunk {
                start: 1,
                end: 2,
                clean: false,
                blocks: v(&["B-git"])
            }]
        );
    }

    #[test]
    fn an_insertion_quotes_its_neighbour() {
        let old = v(&["A", "C"]);
        let new = v(&["A", "B", "C"]);
        let hunks = merge(&old, &old, &new);
        assert_eq!(
            edits(&old, &hunks),
            vec![Edit::Replace {
                quote: "A".into(),
                replacement: "A\n\nB".into()
            }]
        );
    }

    #[test]
    fn a_quote_that_occurs_twice_takes_a_neighbour() {
        let old = v(&["Same", "X", "Same"]);
        let new = v(&["Same", "X", "Other"]);
        let hunks = merge(&old, &old, &new);
        assert_eq!(
            edits(&old, &hunks),
            vec![Edit::Replace {
                quote: "X\n\nSame".into(),
                replacement: "X\n\nOther".into()
            }]
        );
    }

    #[test]
    fn a_deletion_keeps_its_neighbour() {
        let old = v(&["A", "B", "C"]);
        let new = v(&["A", "C"]);
        let hunks = merge(&old, &old, &new);
        assert_eq!(
            edits(&old, &hunks),
            vec![Edit::Replace {
                quote: "A\n\nB".into(),
                replacement: "A".into()
            }]
        );
    }
}
