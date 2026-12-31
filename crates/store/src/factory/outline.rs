//! A text's outline (RFC 0013, "`nxs prime`", "Modes"): its headings of levels 1 to 3, each with
//! the first sentence of the first paragraph under it. Nothing in it is chosen by a model: the
//! same text always gives the same outline.
//!
//! A heading's paragraph is the first paragraph after it and before the next heading, outside a
//! list or a quote; a heading with none has no sentence. A paragraph's text drops the Markdown's
//! emphasis and links but keeps code in backticks, and a line break is a space. Its first sentence
//! ends at the first `.`, `!` or `?` followed by a space or the paragraph's end; a paragraph with
//! no such end is its own first sentence.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// One heading of an outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 1, 2 or 3.
    pub level: u8,
    pub heading: String,
    /// The first sentence of the paragraph under it; `None` when it has none.
    pub sentence: Option<String>,
}

/// The outline of `markdown`.
pub fn outline(markdown: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut heading: Option<(u8, String)> = None;
    let mut paragraph: Option<String> = None;
    // Whether the last heading seen is one of the outline's and still waits for its paragraph.
    let mut waiting = false;
    let mut nested = 0usize;
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                waiting = false;
                heading = Some((depth(level), String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, text)) = heading.take() {
                    if level <= 3 {
                        entries.push(Entry {
                            level,
                            heading: text.trim().to_owned(),
                            sentence: None,
                        });
                        waiting = true;
                    }
                }
            }
            Event::Start(Tag::List(_) | Tag::BlockQuote(_) | Tag::FootnoteDefinition(_)) => {
                nested += 1
            }
            Event::End(TagEnd::List(_) | TagEnd::BlockQuote(_) | TagEnd::FootnoteDefinition) => {
                nested = nested.saturating_sub(1)
            }
            Event::Start(Tag::Paragraph) if waiting && nested == 0 => {
                paragraph = Some(String::new());
            }
            Event::End(TagEnd::Paragraph) => {
                if let Some(text) = paragraph.take() {
                    waiting = false;
                    if let Some(last) = entries.last_mut() {
                        last.sentence = Some(first_sentence(text.trim()));
                    }
                }
            }
            Event::Text(text) => push(&mut heading, &mut paragraph, &text),
            Event::Code(code) => push(&mut heading, &mut paragraph, &format!("`{code}`")),
            Event::SoftBreak | Event::HardBreak => push(&mut heading, &mut paragraph, " "),
            _ => {}
        }
    }
    entries
}

/// `entries` as a Markdown list: one item per heading, `heading: sentence` or the heading alone,
/// indented two spaces per level below the outline's highest.
pub fn render(entries: &[Entry]) -> String {
    let top = entries.iter().map(|e| e.level).min().unwrap_or(1);
    entries
        .iter()
        .map(|entry| {
            let indent = "  ".repeat(usize::from(entry.level - top));
            match &entry.sentence {
                Some(sentence) => format!("{indent}- {}: {sentence}\n", entry.heading),
                None => format!("{indent}- {}\n", entry.heading),
            }
        })
        .collect()
}

fn depth(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Adds `text` to the heading being read, else to the paragraph being read.
fn push(heading: &mut Option<(u8, String)>, paragraph: &mut Option<String>, text: &str) {
    if let Some((_, heading)) = heading {
        heading.push_str(text);
    } else if let Some(paragraph) = paragraph {
        paragraph.push_str(text);
    }
}

/// The first sentence of `text`.
fn first_sentence(text: &str) -> String {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, (at, c)) in chars.iter().enumerate() {
        if matches!(c, '.' | '!' | '?') {
            let ends = match chars.get(i + 1) {
                None => true,
                Some((_, next)) => next.is_whitespace(),
            };
            if ends {
                return text[..at + c.len_utf8()].to_owned();
            }
        }
    }
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_headings_to_level_three_with_the_first_sentence_under_each() {
        let text = "# Top\n\nOne. Two.\n\n## Mid\n\nA `code` and *em* line\nwrapped! Next.\n\n\
                    #### Deep\n\nNot taken.\n\n### Low\n\n- a list\n\nAfter the list.\n";
        assert_eq!(
            outline(text),
            vec![
                Entry {
                    level: 1,
                    heading: "Top".to_owned(),
                    sentence: Some("One.".to_owned()),
                },
                Entry {
                    level: 2,
                    heading: "Mid".to_owned(),
                    sentence: Some("A `code` and em line wrapped!".to_owned()),
                },
                Entry {
                    level: 3,
                    heading: "Low".to_owned(),
                    sentence: Some("After the list.".to_owned()),
                },
            ]
        );
    }

    #[test]
    fn a_paragraph_under_a_deeper_heading_is_not_its_parents() {
        let text = "## Parent\n\n#### Child\n\nThe child's.\n";
        assert_eq!(outline(text)[0].sentence, None);
    }

    #[test]
    fn a_sentence_ends_only_before_a_space_or_the_end() {
        assert_eq!(
            first_sentence("Version 1.2 is out. Then"),
            "Version 1.2 is out."
        );
        assert_eq!(first_sentence("No end here"), "No end here");
    }

    #[test]
    fn render_indents_below_the_highest_level() {
        let entries = outline("## A\n\nFirst.\n\n### B\n\n## C\n");
        assert_eq!(render(&entries), "- A: First.\n  - B\n- C\n");
    }
}
