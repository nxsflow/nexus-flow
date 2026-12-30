//! The mark of the rules on what comes back to the owner in the space (RFC 0004, "The mark in the
//! space"; NXS-439). The file marks the rules with the HTML comment `<!-- nexus-flow: owner-rules
//! -->`, which the rich text cannot hold; the body holds a `nexusFlowOwnerRules` node instead,
//! which the vocabulary of `genesisText.body` declares (`model/genesis.ts`). NoCentralDB writes
//! the node from its empty block tag, in a first document and in an anchored edit, and renders it
//! as that tag (NOC-903).
//!
//! [`into_space`] gives each line that is the mark, as the merge gate reads one (outside a fenced
//! code block, apart from surrounding whitespace), as the tag on a block of its own; [`out_of_space`]
//! gives each line that is the tag as the mark, exactly, so a reader of the Markdown never sees the
//! tag.

use std::collections::BTreeSet;
use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};

/// The node that carries the mark in the body.
const NODE: &str = "nexusFlowOwnerRules";
/// The mark, as the file holds it.
const MARK: &str = "<!-- nexus-flow: owner-rules -->";
/// The node as NoCentralDB writes it from Markdown and renders it.
const TAG: &str = "<nexusFlowOwnerRules></nexusFlowOwnerRules>";

/// Whether `text`, an HTML block's text, is the mark alone: the one HTML GENESIS may hold, as the
/// body holds it as a node of its own.
pub(crate) fn is_mark(text: &str) -> bool {
    text.trim() == MARK
}

/// The node names the vocabulary of `genesisText.body` declares.
pub(crate) fn nodes() -> BTreeSet<String> {
    BTreeSet::from([NODE.to_owned()])
}

/// `markdown` with each line that is the mark as the node's tag, on a block of its own.
pub(crate) fn into_space(markdown: &str) -> String {
    let lines = lines(markdown, MARK);
    let mut out = String::with_capacity(markdown.len());
    for (i, (line, marked)) in lines.iter().enumerate() {
        if !marked {
            out.push_str(line);
            continue;
        }
        if i > 0 && !lines[i - 1].0.trim().is_empty() {
            out.push('\n');
        }
        out.push_str(&line.replacen(MARK, TAG, 1));
        if !line.ends_with('\n') {
            out.push('\n');
        }
        if lines
            .get(i + 1)
            .is_some_and(|(next, _)| !next.trim().is_empty())
        {
            out.push('\n');
        }
    }
    out
}

/// `markdown`, as NoCentralDB renders the body, with each line that is the node's tag as the
/// mark, exactly.
pub(crate) fn out_of_space(markdown: &str) -> String {
    lines(markdown, TAG)
        .into_iter()
        .map(|(line, marked)| match marked {
            true => line.replacen(TAG, MARK, 1),
            false => line.to_owned(),
        })
        .collect()
}

/// Each line of `markdown`, its line ending included, and whether it reads exactly `text`, apart
/// from surrounding whitespace, outside a fenced code block.
fn lines<'a>(markdown: &'a str, text: &str) -> Vec<(&'a str, bool)> {
    let fences = fences(markdown);
    let mut start = 0;
    markdown
        .split_inclusive('\n')
        .map(|line| {
            let at = start;
            start += line.len();
            let marked = line.trim() == text && !fences.iter().any(|f| f.contains(&at));
            (line, marked)
        })
        .collect()
}

/// The byte ranges of the fenced code blocks of `markdown`, their fences included.
fn fences(markdown: &str) -> Vec<Range<usize>> {
    Parser::new(markdown)
        .into_offset_iter()
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| range)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_becomes_the_tag_on_a_block_of_its_own_and_comes_back() {
        let file = format!("Back to me.\n{MARK}\n- A rule.\n");
        let space = into_space(&file);
        assert_eq!(space, format!("Back to me.\n\n{TAG}\n\n- A rule.\n"));
        assert_eq!(
            out_of_space(&space),
            format!("Back to me.\n\n{MARK}\n\n- A rule.\n")
        );
    }

    #[test]
    fn a_mark_or_a_tag_in_a_fenced_code_block_stays() {
        for text in [MARK, TAG] {
            let file = format!("```\n{text}\n```\n");
            assert_eq!(into_space(&file), file);
            assert_eq!(out_of_space(&file), file);
        }
    }
}
