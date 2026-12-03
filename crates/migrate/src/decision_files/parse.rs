//! A decision file as `factory/DECISIONS.md` describes it, read by RFC 0003's mapping
//! ("Migration"): the heading `# <date> · <ticket part> · <title>`, the fields `- Decided by:`,
//! `- Why:`, `- Instead of:`, `- Topics:` and `- Supersedes:`, each read where it first appears,
//! and every other line, other field lines included, as the body, in the order of the file,
//! without the blank lines that open or close it.

/// The fields that become a decision's own fields.
const FIELDS: [&str; 5] = ["Decided by", "Why", "Instead of", "Topics", "Supersedes"];

/// A decision file, read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ParsedFile {
    pub date: String,
    /// The heading's ticket part, as written.
    pub tickets: String,
    pub title: String,
    pub decided_by: String,
    pub why: String,
    pub instead_of: String,
    pub topics: Vec<String>,
    /// The file names `- Supersedes:` lists.
    pub supersedes: Vec<String>,
    /// The lines of the body, the `- Supersedes:` line among them where it stood: [`body`]
    /// leaves it out once every name it lists is resolved.
    lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    Text(String),
    Supersedes(String),
}

/// Why a file could not be read.
pub(super) const NO_HEADING: &str =
    "its first line is not a heading `# YYYY-MM-DD · <ticket> · <title>`";

/// Reads `text`, the content of a decision file.
pub(super) fn parse(text: &str) -> Result<ParsedFile, &'static str> {
    let mut lines = text.lines();
    let (date, tickets, title) = lines.next().and_then(heading).ok_or(NO_HEADING)?;
    let mut file = ParsedFile {
        date: date.to_owned(),
        tickets: tickets.to_owned(),
        title: title.to_owned(),
        ..ParsedFile::default()
    };
    let mut seen: Vec<&str> = Vec::new();
    for line in lines {
        let field = field(line).filter(|(name, _)| FIELDS.contains(name) && !seen.contains(name));
        let Some((name, value)) = field else {
            file.lines.push(Line::Text(line.to_owned()));
            continue;
        };
        seen.push(name);
        match name {
            "Decided by" => file.decided_by = value.to_owned(),
            "Why" => file.why = value.to_owned(),
            "Instead of" => file.instead_of = value.to_owned(),
            "Topics" => file.topics = list(value),
            _ => {
                file.supersedes = list(value);
                file.lines.push(Line::Supersedes(line.to_owned()));
            }
        }
    }
    Ok(file)
}

impl ParsedFile {
    /// The body: every line that is not one of the decision's own fields, and the
    /// `- Supersedes:` line when `keep_supersedes`, without the blank lines that open or close it.
    pub(super) fn body(&self, keep_supersedes: bool) -> String {
        let lines: Vec<&str> = self
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::Text(text) => Some(text.as_str()),
                Line::Supersedes(text) => keep_supersedes.then_some(text.as_str()),
            })
            .collect();
        let blank = |l: &&str| l.trim().is_empty();
        let start = lines.iter().position(|l| !blank(l)).unwrap_or(lines.len());
        let end = lines
            .iter()
            .rposition(|l| !blank(l))
            .map_or(start, |i| i + 1);
        lines[start..end].join("\n")
    }
}

/// `# YYYY-MM-DD · <ticket> · <title>` into its three parts.
fn heading(line: &str) -> Option<(&str, &str, &str)> {
    let rest = line.strip_prefix("# ")?;
    let (date, rest) = rest.split_once(" · ")?;
    let (tickets, title) = rest.split_once(" · ")?;
    Some((date, tickets, title))
}

/// A field line `- Name: value`, its name a capitalised word followed by lowercase words.
fn field(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("- ")?;
    let (name, value) = rest.split_once(':')?;
    let mut words = name.split(' ');
    let mut first = words.next()?.chars();
    let first_ok = first.next().is_some_and(|c| c.is_ascii_uppercase())
        && first.all(|c| c.is_ascii_lowercase());
    let rest_ok = words.all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase()));
    (first_ok && rest_ok).then_some((name, value.trim()))
}

/// A comma-separated list, each item trimmed, empty ones left out.
fn list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{parse, NO_HEADING};

    #[test]
    fn a_second_field_of_one_name_stays_in_the_body() {
        let file = parse("# 2026-11-10 · no ticket · T\n- Why: one\n- Why: two\n").unwrap();
        assert_eq!(file.why, "one");
        assert_eq!(file.body(false), "- Why: two");
    }

    #[test]
    fn a_file_without_a_heading_is_refused() {
        assert_eq!(parse("2026-11-10 · no ticket · T\n"), Err(NO_HEADING));
    }
}
